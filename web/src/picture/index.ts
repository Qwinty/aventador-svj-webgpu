// The picture's settings at work: what the visitor asked for, what this machine can hold, and when to draw.
import { AIM_FPS, choose, finest, guess, inTime, Measure, settled, slownessOf, stepBelow, type Machine } from './auto';
import { Follow, knownFrom, type Drawn, type Known } from './follow';
import { BIG, qualityOf, type Knobs, type Level, type Quality, type Tables } from './levels';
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
}

/** A browser that blocks storage refuses even to be asked. */
function read(key: string): unknown {
  try { return JSON.parse(localStorage.getItem(key) ?? 'null'); } catch { return null; }
}
function write(key: string, value: unknown): void {
  try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* for this visit only */ }
}

/** How slow this very machine was found to be earlier, or null. */
function measuredBefore({ card, build }: Machine): number | null {
  const kept = read(MEASURED) as { card?: unknown; build?: unknown; slowness?: unknown } | null;
  return kept?.card === card && kept.build === build && typeof kept.slowness === 'number' && kept.slowness > 0 ? kept.slowness : null;
}

/** Where Auto is to stay on this very machine. */
function stepBefore({ card, build }: Machine, { levels }: Tables): Tables['most'] {
  const kept = read(STEP) as { card?: unknown; build?: unknown; level?: unknown; scale?: unknown } | null;
  return kept?.card === card && kept.build === build && typeof kept.level === 'string' && Object.hasOwn(levels, kept.level) && typeof kept.scale === 'number' && kept.scale > 0
    ? { level: kept.level as Level, scale: kept.scale } : undefined;
}

/** The screen it was found on, and the rate that was wanted. */
interface Found { card: string; build: string; pixels: number; aim: number; places: Known }
function placesBefore({ card, build }: Machine): Found | null {
  const kept = read(PLACES) as Partial<Record<keyof Found, unknown>> | null;
  return kept?.card === card && kept.build === build && typeof kept.pixels === 'number' && typeof kept.aim === 'number'
    ? { card, build, pixels: kept.pixels, aim: kept.aim, places: knownFrom(kept.places) } : null;
}

export class Picture {
  readonly pacer = new Pacer();
  settings: PictureSettings;
  /** Of the last half second. */
  private fps = 0;
  private frameMs = 0;
  private slowness: number;
  /** Every visit measures its entrance: all entrances show the same view, so only they can be compared. */
  private measure: Measure | null = new Measure();
  private measured: boolean;
  private follow!: Follow;
  private found: Found | null;
  private settling = 0;
  private lastFinished = 0;
  private count = { since: 0, frames: 0, ms: 0 };
  private readonly listeners: (() => void)[] = [];

  /** `apply` gives the renderer its numbers; it is called at once. `traces`: how many times as long as later frames take now. */
  constructor(private machine: Machine, private traces: number, private readonly apply: (quality: Quality) => void, query: URLSearchParams, public tables = BIG) {
    this.settings = withAddress(settingsFrom(read(SETTINGS)), query);
    const most = stepBefore(machine, tables);
    if (most) this.stayBelow(most);
    const before = measuredBefore(machine);
    this.found = placesBefore(machine);
    this.slowness = before ?? guess(machine.card, tables);
    this.measured = before !== null;
    this.renew();
  }

  onChange(listener: () => void): void { this.listeners.push(listener); }

  /** What Auto has chosen, or what is set. */
  get level(): Level | 'custom' { return this.settings.mode === 'auto' ? this.follow.choice.level : this.settings.mode; }
  get measuring(): boolean { return !this.measured; }
  /** The numbers behind it, for the single knobs. */
  get knobs(): Knobs { return this.settings.mode === 'custom' ? this.settings.knobs : this.tables.levels[this.level as Level].knobs; }
  /** Inner resolution as a share of the screen's. */
  get scale(): number { return this.quality().scale; }

  /** Frames per second, 0 while the picture rests, and what the graphics card needed for one of them. */
  reading(now: number): { fps: number; ms: number } {
    return now - this.lastFinished > 1000 ? { fps: 0, ms: 0 } : { fps: this.fps, ms: this.frameMs };
  }

  /** The graphics card has failed: from now on Auto, one step below what it was drawing. What the visitor has set stays in the store. */
  lower(): void {
    this.stayBelow(stepBelow({ level: this.level === 'custom' ? 'high' : this.level, scale: this.scale }, this.tables));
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
  improved(): void { this.traces = 1; }

  /** Once per finished real-time frame. */
  finished({ ms: took, between, ...frame }: Finished, now: number): void {
    const { tables } = this;
    const ms = tables.clocked ? inTime(took, between, this.aim) : took;
    const later = ms / this.traces;
    const dt = (now - this.lastFinished) / 1000;
    this.lastFinished = now;
    this.settling = Math.max(0, this.settling - dt);
    this.readOut(took, now);
    const counts = frame.counts && this.settling === 0;
    if (this.measure) {
      this.measure.add(later, counts);
      const found = this.measure.ms;
      if (found !== null) {
        const now = slownessOf(found, { level: this.level === 'custom' ? 'high' : this.level, scale: this.scale }, this.machine.pixels, tables);
        const kept = settled(this.measured ? this.slowness : null, now);
        // Single knobs say little about the levels.
        if (this.level !== 'custom') write(MEASURED, { card: this.machine.card, build: this.machine.build, slowness: kept });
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
    const level = this.level as Level;
    const { levels, leaving } = this.tables;
    // What is set by hand stays as it is.
    return { ...qualityOf(levels[level].knobs), ...(mode === 'auto' ? { scale: this.follow.choice.scale, leaving } : { scale: finest(level, this.machine.pixels, this.tables) }) };
  }

  /** Pictures a second to aim for. */
  private get aim(): number { return Math.min(AIM_FPS, this.settings.limit ?? AIM_FPS); }

  /** Decides anew. */
  private renew(): void {
    const { slowness, aim, tables, found, machine: { pixels } } = this;
    this.pacer.limit = this.settings.limit;
    const isLow = tables.enough === null && choose(slowness, pixels, aim, tables).level === 'low';
    // On another screen, or for another rate, the machine is still as slow as it was found to be.
    const isSame = found !== null && found.aim === aim && Math.abs(found.pixels / pixels - 1) < SAME_SCREEN;
    this.follow = new Follow(slowness, isLow, pixels, aim, tables, found?.places, isSame, this.follow?.place);
    this.hand();
  }

  private hand(): void {
    this.settling = SETTLE_S;
    this.apply(this.quality());
    for (const listener of this.listeners) listener();
  }
}
