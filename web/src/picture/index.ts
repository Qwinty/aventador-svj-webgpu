// The picture's settings at work: what the visitor asked for, what this machine can hold, and when to draw.
import { AIM_FPS, choose, finest, guess, inTime, Measure, nearest, settled, slownessOf, stepBelow, toMeasure, type Choice, type Machine } from './auto';
import { Follow, knownFrom, type Drawn, type Known } from './follow';
import { BIG, bigFor, EVEN, KNOBS, PARTS, PLAIN_TREES, qualityOf, shapeOf, type Knobs, type Level, type Quality, type Shape, type Tables } from './levels';
import { Pacer, type FrameLimit } from './pacing';
import { settingsFrom, withAddress, type Mode, type PictureSettings } from './settings';

const SETTINGS = 'svj.picture';
const MEASURED = 'svj.picture.measured';
/** Where Auto stays after the graphics card has failed twice in one visit. */
const STEP = 'svj.picture.step';
/** What was found at each place around the car. */
const PLACES = 'svj.picture.places';
/** After a change the first frames pay for new textures. */
const SETTLE_S = 0.4;
/** No setting draws frames with more pixels than this, a little over 3840x2160: they would fill the memory of most cards. */
const MOST_PIXELS = 9e6;
/** A window whose pixels differ by less than this is the same: a phone turned over, a browser with its bars. */
const SAME_SCREEN = 0.03;
/** The shown frame rate is the mean over this long. */
const READ_OUT_S = 0.5;

/** One finished real-time frame. */
export interface Finished extends Omit<Drawn, 'dt'> {
  /** What the graphics card spent on it: from its own clock, or from sending it off to its end. */
  ms: number;
  /** From the end of the last frame to the end of this one. */
  between: number;
  /** What each pass of it took, if the card has a clock. */
  passes?: Readonly<Record<string, number>>;
}

/** A browser that blocks storage refuses even to be asked. */
function read(key: string): unknown {
  try { return JSON.parse(localStorage.getItem(key) ?? 'null'); } catch { return null; }
}
function write(key: string, value: unknown): void {
  try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* for this visit only */ }
}

/** How slow this very machine was found to be earlier, and at what, or null. No `shape`: only a level set by hand was seen. */
function measuredBefore({ card, build }: Machine): { slowness: number; shape: Shape | null } | null {
  const kept = read(MEASURED) as { card?: unknown; build?: unknown; slowness?: unknown; shape?: unknown } | null;
  const isAbove0 = (n: unknown): n is number => typeof n === 'number' && Number.isFinite(n) && n > 0;
  if (kept?.card !== card || kept.build !== build || !isAbove0(kept.slowness)) return null;
  const shape = (kept.shape ?? {}) as Partial<Record<keyof Shape, unknown>>;
  return { slowness: kept.slowness, shape: PARTS.every((part) => isAbove0(shape[part])) ? shape as Shape : null };
}

/** Where Auto is to stay on this very machine. */
function stepBefore({ card, build }: Machine, { mixes }: Tables): Tables['most'] {
  const kept = read(STEP) as { card?: unknown; build?: unknown; mix?: unknown; scale?: unknown } | null;
  return kept?.card === card && kept.build === build && typeof kept.mix === 'string' && Object.hasOwn(mixes, kept.mix) && typeof kept.scale === 'number' && kept.scale > 0
    ? { mix: kept.mix, scale: kept.scale } : undefined;
}

/** The screen it was found on, and the rate that was wanted. */
interface Found { card: string; build: string; pixels: number; aim: number; places: Known }
function placesBefore({ card, build }: Machine): Found | null {
  const kept = read(PLACES) as Partial<Record<keyof Found, unknown>> | null;
  return kept?.card === card && kept.build === build && typeof kept.pixels === 'number' && typeof kept.aim === 'number'
    ? { card, build, pixels: kept.pixels, aim: kept.aim, places: knownFrom(kept.places) } : null;
}

/** What the visitor has set, before there is a renderer. */
export const modeFor = (query: URLSearchParams): Mode => withAddress(settingsFrom(read(SETTINGS)), query).mode;

export class Picture {
  readonly pacer = new Pacer();
  settings: PictureSettings;
  /** Of the last half second. */
  private fps = 0;
  private frameMs = 0;
  private slowness: number;
  /** What a new card is measured with, until it is. */
  private first: Choice | null = null;
  /** Every visit measures its entrance: all entrances show the same view, so only they can be compared. */
  private measure: Measure | null = new Measure();
  private measured: boolean;
  private follow!: Follow;
  private found: Found | null;
  private settling = 0;
  private lastFinished = 0;
  private count = { since: 0, frames: 0, ms: 0 };
  private readonly listeners: (() => void)[] = [];

  /** `apply` gives the renderer its numbers; it is called at once. `isPlain`: the better ray trees are still to come. `tested`: what the first
   * test of the card has shown, ms. */
  constructor(private machine: Machine, private isPlain: boolean, private readonly apply: (quality: Quality) => void, query: URLSearchParams, public tables = BIG, tested: number | null = null) {
    this.settings = withAddress(settingsFrom(read(SETTINGS)), query);
    const before = measuredBefore(machine);
    if (before?.shape) this.shaped(before.shape);
    const most = stepBefore(machine, tables);
    if (most) this.stayBelow(most);
    this.found = placesBefore(machine);
    this.slowness = before?.slowness ?? guess(tested, tables);
    this.measured = before !== null && (before.shape !== null || tables.enough !== null);
    this.renew();
  }

  onChange(listener: () => void): void { this.listeners.push(listener); }

  /** Only the big renderer has parts to tell apart. */
  private shaped(shape: Shape): void {
    if (this.tables.enough === null) this.tables = { ...bigFor(shape), most: this.tables.most };
  }

  /** What is drawn now. Single knobs count as High. */
  private get drawn(): Choice {
    const { mode } = this.settings;
    if (mode === 'auto') return this.first ?? this.follow.choice;
    return { mix: mode === 'custom' ? 'high' : mode, scale: this.scale };
  }
  /** The level that comes closest to what Auto has chosen. */
  get near(): Level { return this.tables.isLight ? 'low' : nearest(this.first ?? this.follow.choice, this.machine.pixels, this.tables); }
  get measuring(): boolean { return !this.measured; }
  /** The numbers behind it, for the single knobs. */
  get knobs(): Knobs {
    const { mode, knobs } = this.settings;
    if (mode === 'custom') return knobs;
    if (mode !== 'auto') return this.tables.levels[mode].knobs;
    const { mix, scale } = this.drawn;
    const off = (percent: number) => Math.abs(percent / 100 - scale);
    return { ...this.tables.mixes[mix].knobs, resolution: KNOBS.resolution.values.reduce((a, b) => (off(b) < off(a) ? b : a)) };
  }
  /** Inner resolution as a share of the screen's. */
  get scale(): number { return this.quality().scale; }

  /** Frames per second, 0 while the picture rests, and what the graphics card needed for one of them. */
  reading(now: number): { fps: number; ms: number } {
    return now - this.lastFinished > 1000 ? { fps: 0, ms: 0 } : { fps: this.fps, ms: this.frameMs };
  }

  /** The graphics card has failed: from now on Auto, one step below what it was drawing. What the visitor has set stays in the store. */
  lower(): void {
    this.stayBelow(stepBelow(this.drawn, this.machine.pixels, this.tables));
    this.renew();
  }
  /** It has failed again: the next visit begins there, too, unless the visitor sets something else. */
  rememberStep(): void { write(STEP, { card: this.machine.card, build: this.machine.build, ...this.tables.most }); }
  private stayBelow(most: NonNullable<Tables['most']>): void {
    this.settings = { ...this.settings, mode: 'auto' };
    this.tables = { ...this.tables, most };
  }

  setMode(mode: Mode): void { this.pick({ mode, knobs: this.knobs }); }
  setKnob(patch: Partial<Knobs>): void { this.pick({ mode: 'custom', knobs: { ...this.knobs, ...patch } }); }
  /** Whoever chooses knows better than what was remembered. */
  private pick(patch: Partial<PictureSettings>): void {
    if (this.tables.most) {
      this.tables = { ...this.tables, most: undefined };
      write(STEP, null);
    }
    this.change(patch);
  }
  setLimit(limit: FrameLimit): void { this.change({ limit }); }
  /** It costs a millisecond at most and that only in close-ups, so nothing is decided anew. */
  setLensBlur(lensBlur: boolean): void {
    this.set({ lensBlur });
    for (const listener of this.listeners) listener();
  }
  setShowFps(showFps: boolean): void {
    this.set({ showFps });
    for (const listener of this.listeners) listener();
  }
  /** Whether pictures at rest are path traced, so that a lens can be offered. */
  get stills(): boolean { return this.knobs.stills === 'on'; }

  private set(patch: Partial<PictureSettings>): void {
    this.settings = { ...this.settings, ...patch };
    // Only this: the rest may be in force for this visit alone.
    write(SETTINGS, { ...settingsFrom(read(SETTINGS)), ...patch });
  }
  private change(patch: Partial<PictureSettings>): void {
    this.set(patch);
    this.renew();
  }

  resized(pixels: number): void {
    if (pixels === this.machine.pixels) return;
    this.machine = { ...this.machine, pixels };
    this.renew();
  }

  /** The frames became cheaper for good. */
  improved(): void { this.isPlain = false; }

  /** Once per finished real-time frame. */
  finished({ ms: took, between, passes, ...frame }: Finished, now: number): void {
    const { tables } = this;
    const ms = tables.clocked ? inTime(took, between, this.aim) : took;
    const later = this.isPlain ? ms / PLAIN_TREES : ms;
    const dt = (now - this.lastFinished) / 1000;
    this.lastFinished = now;
    this.settling = Math.max(0, this.settling - dt);
    this.readOut(took, now);
    const counts = frame.counts && this.settling === 0;
    if (this.measure) {
      this.measure.add(later, counts, passes);
      const found = this.measure.ms;
      if (found !== null) {
        const { drawn, first, machine: { card, build, pixels }, measure: { each } } = this;
        const shape = drawn === first && each ? shapeOf(each, (drawn.scale ** 2 * pixels) / 1e6) : null;
        if (shape) this.shaped(shape);
        const kept = settled(this.measured ? this.slowness : null, slownessOf(found, drawn, pixels, this.tables));
        // Single knobs say little about the mixes.
        if (this.settings.mode !== 'custom') write(MEASURED, { card, build, slowness: kept, shape: shape ?? measuredBefore(this.machine)?.shape ?? (drawn === first ? EVEN : null) });
        this.measure = null;
        // Known from an earlier visit: a better number is for the next one, the level never changes under the visitor.
        if (this.measured) return;
        this.slowness = kept;
        this.measured = true;
        this.renew();
      }
    } else if (this.settings.mode === 'auto') {
      const isChanged = this.follow.frame({ ...frame, ms: later, dt, counts });
      if (this.follow.hasNews) this.keep();
      if (isChanged) this.hand();
    }
  }

  private readOut(ms: number, now: number): void {
    const { count } = this;
    if (now - count.since > 4 * READ_OUT_S * 1000) this.count = { since: now, frames: 0, ms: 0 };
    else {
      count.frames++;
      count.ms += ms;
      if (now - count.since < READ_OUT_S * 1000) return;
      this.fps = (count.frames * 1000) / (now - count.since);
      this.frameMs = count.ms / count.frames;
      this.count = { since: now, frames: 0, ms: 0 };
    }
  }

  private keep(): void {
    const { card, build, pixels } = this.machine;
    this.follow.hasNews = false;
    this.found = { card, build, pixels, aim: this.aim, places: this.follow.known };
    write(PLACES, this.found);
  }

  private quality(): Quality {
    const { mode, knobs } = this.settings;
    if (mode === 'custom') {
      const quality = qualityOf(knobs);
      return { ...quality, scale: Math.min(quality.scale, Math.sqrt(MOST_PIXELS / this.machine.pixels)) };
    }
    const { levels, mixes, leaving } = this.tables;
    // What is set by hand stays as it is.
    if (mode !== 'auto') return { ...qualityOf(levels[mode].knobs), scale: finest(mode, this.machine.pixels, this.tables) };
    const { mix, scale } = this.drawn;
    return { ...qualityOf(mixes[mix].knobs), scale, leaving };
  }

  /** Pictures a second to aim for. */
  private get aim(): number { return Math.min(AIM_FPS, this.settings.limit ?? AIM_FPS); }

  /** Decides anew. */
  private renew(): void {
    const { slowness, aim, tables, found, machine: { pixels } } = this;
    this.pacer.limit = this.settings.limit;
    // What was drawn until now is another picture.
    if (this.measure) this.measure = new Measure();
    // The first frames show what this card is slow at.
    this.first = this.measured || tables.enough !== null || tables.most ? null : toMeasure(slowness, pixels, aim, tables);
    const isSoft = tables.mixes[choose(slowness, pixels, aim, tables).mix].knobs.shadows === 'soft';
    // On another screen, or for another rate, the machine is still as slow as it was found to be.
    const isSame = found !== null && found.aim === aim && Math.abs(found.pixels / pixels - 1) < SAME_SCREEN;
    this.follow = new Follow(slowness, isSoft, pixels, aim, tables, found?.places, isSame, this.follow?.place);
    this.hand();
  }

  private hand(): void {
    this.settling = SETTLE_S;
    this.apply(this.quality());
    for (const listener of this.listeners) listener();
  }
}
