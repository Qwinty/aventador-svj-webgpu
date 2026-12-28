// Which level a machine can hold, and how fine its frames may be. Knows neither page nor renderer: times in, decisions out.
import { BIG, coarseness, type Level, type Tables } from './levels';

/** What a machine is known by. If one of them changes it is measured again. */
export interface Machine {
  card: string;
  /** Of the canvas. */
  pixels: number;
  /** Of the page, and which renderer draws: what one has measured says nothing about the other. */
  build: string;
}
/** How fast it is: 1 as the laptop the costs were measured on, 2 twice as slow. */
export type Slowness = number;
export interface Choice {
  /** By its name in `Tables.mixes`. */
  mix: string;
  /** Inner resolution as a share of the screen's. */
  scale: number;
}

/** The frame rate that is worth more than anything finer than High. The least one: `Tables.least`. */
export const AIM_FPS = 60;
/** What the graphics card may take of a frame: the browser needs some of it, and no two frames cost the same. */
const SHARE = 0.86;
export const budget = (fps: number): number => (1000 / fps) * SHARE;
/** Whatever a picture is chosen for may take this much of the least rate's budget: right at its edge every second frame is late. */
const EASY = 0.9;

/** What a frame should take, ms. */
export function expected(slowness: Slowness, { mix, scale }: Choice, pixels: number, tables = BIG): number {
  const { fixed, inner, screen } = tables.mixes[mix].cost;
  return slowness * (fixed + (inner * scale * scale + screen) * (pixels / 1e6));
}

/** How slow the machine is, from what frames really took. */
export const slownessOf = (ms: number, choice: Choice, pixels: number, tables = BIG): Slowness => ms / expected(1, choice, pixels, tables);

/** Whether a picture is worth no more than the least rate: it gets coarser only when that is missed. */
export const takesLeast = ({ mix, scale }: Choice, { enough }: Tables): boolean => (enough === null ? mix !== 'ultra' : scale <= enough);
export const leastOf = (fps: number, { least }: Tables): number => budget(Math.min(least, fps));
/** What a frame may take for this picture to be chosen. */
export const limitOf = (choice: Choice, fps: number, tables: Tables): number => (takesLeast(choice, tables) ? leastOf(fps, tables) * EASY : budget(fps));

/** What a frame took on a card that slows down when it has time left: pictures that come in time are not too slow, however
 * long the card says it took. `between`: from the end of the last frame to the end of this one. */
export const inTime = (ms: number, between: number, fps: number): number => (between <= (1000 / fps) * IN_TIME ? Math.min(ms, budget(fps)) : Math.max(ms, between * SHARE));
const IN_TIME = 1.1;

/** Before the first frame, from the test of the card alone (`small/probe.ts`, ms): the laptop's RTX 3060 takes 0.68, a Radeon 780M 6.1 and is
 * 3.1 times as slow. */
const TESTED_MS = 0.68;
export const guess = (tested: number | null, tables = BIG): Slowness => tables.slowness ?? (tested === null ? UNKNOWN : (tested / TESTED_MS) ** 0.52);
const UNKNOWN = 3;
/** From here on the big renderer keeps some 40 frames only without shadow rays, reflections and half of the pixels: the small one, with all
 * of the pixels, looks better and runs at 60. */
const TOO_SLOW_MS = 3.2;
export const isTooSlow = (tested: number): boolean => tested > TOO_SLOW_MS;

/** The best picture that holds its frame rate even in the dearest view. */
export function choose(slowness: Slowness, pixels: number, fps = AIM_FPS, tables = BIG): Choice {
  const all = rungs(null, pixels, tables);
  return all.find((c) => expected(slowness, c, pixels, tables) * tables.mixes[c.mix].cost.dearest <= limitOf(c, fps, tables)) ?? all.at(-1)!;
}

/** The best one at the entrance with the settings a card is measured with: all parts of a frame are in it. */
export function toMeasure(slowness: Slowness, pixels: number, fps: number, tables: Tables): Choice {
  const all = scalesOf('medium', pixels, tables).map((scale) => ({ mix: 'medium', scale }));
  return all.find((c) => expected(slowness, c, pixels, tables) <= limitOf(c, fps, tables)) ?? all.at(-1)!;
}

/** The scale of a level on this screen: a level may have an upper limit of pixels. */
export function finest(level: Level, pixels: number, tables = BIG): number {
  const { knobs, mostPixels, leastScale } = tables.levels[level];
  return Math.max(leastScale, Math.min(knobs.resolution / 100, Math.sqrt(mostPixels / pixels)));
}

/** What a picture lacks against High at full size. */
export const lossOf = ({ mix, scale }: Choice, pixels: number, tables = BIG): number => tables.mixes[mix].loss + coarseness(scale, pixels);

/** The level a picture comes closest to. */
export function nearest(choice: Choice, pixels: number, tables = BIG): Level {
  if (tables.enough !== null) return named(choice.scale, tables);
  const loss = lossOf(choice, pixels, tables);
  const off = (level: Level) => Math.abs(lossOf({ mix: level, scale: finest(level, pixels, tables) }, pixels, tables) - loss);
  return (Object.keys(tables.levels) as Level[]).reduce((a, b) => (off(b) < off(a) ? b : a));
}

const COARSER = 0.75;
/** One step below what was drawn: the best that takes clearly less of the card; where levels are only sizes, a coarser picture. */
export function stepBelow(choice: Choice, pixels: number, tables = BIG): NonNullable<Tables['most']> {
  if (tables.enough !== null) return { mix: choice.mix, scale: Math.max(tables.scales.at(-1)!, choice.scale * COARSER) };
  const ms = (c: Choice) => expected(1, c, pixels, tables);
  const all = rungs(null, pixels, tables);
  return all.find((c) => c.mix !== 'ultra' && ms(c) <= ms(choice) * COARSER) ?? all.at(-1)!;
}

/** Where levels differ in size alone the level is only a name. */
function named(scale: number, { levels }: Tables): Level {
  const off = (level: Level) => Math.abs(levels[level].knobs.resolution / 100 - scale);
  return (Object.keys(levels) as Level[]).toReversed().reduce((a, b) => (off(b) < off(a) ? b : a));
}

/** Two steps of the ladder lie at least this far apart, or the picture would change for nothing. */
const STEP = 0.94;
/** Everything Auto may draw with on this screen and this card, best first: each step is the best that can be had for its time. Pictures with
 * soft shadows stand alone (`isSoft`), for their shade would have to be baked anew each time they come; null: both. */
export function rungs(isSoft: boolean | null, pixels: number, tables = BIG): Choice[] {
  const { enough, most, mixes, scales } = tables;
  if (enough !== null) return (most ? [most.scale, ...scales.filter((s) => s < most.scale - 0.01)] : scales).map((scale) => ({ mix: named(scale, tables), scale }));
  const ms = (c: Choice) => expected(1, c, pixels, tables);
  const cap = most ? ms(most) * 1.001 : Infinity;
  const all = Object.keys(mixes)
    .filter((mix) => (isSoft === null || (mixes[mix].knobs.shadows === 'soft') === isSoft) && !(most && mix === 'ultra'))
    .flatMap((mix) => scalesOf(mix, pixels, tables).map((scale) => ({ mix, scale })))
    .map((choice) => ({ choice, ms: ms(choice), loss: lossOf(choice, pixels, tables) }))
    .filter((c) => c.ms <= cap)
    .toSorted((a, b) => a.loss - b.loss);
  const least = Math.min(...all.map((c) => c.ms));
  let last = Infinity;
  const steps = all.filter((c) => {
    // The last step is there in any case: below it is nothing.
    if (c.ms > last * STEP && !(c.ms === least && c.ms < last)) return false;
    last = c.ms;
    return true;
  });
  // A card that has failed may have been at the very bottom of the other kind of shadows.
  return (steps.length > 0 ? steps : [{ choice: most! }]).map((c) => c.choice);
}

/** Finest first. Only Ultra is finer than High. */
function scalesOf(mix: string, pixels: number, tables: Tables): number[] {
  const high = finest('high', pixels, tables);
  const top = mix === 'ultra' ? finest('ultra', pixels, tables) : high;
  const least = mix === 'ultra' ? high + 0.01 : 0;
  return [top, ...tables.scales.filter((s) => s < top - 0.01)].filter((s) => s > least);
}

export const median = (list: readonly number[]): number => list.toSorted((a, b) => a - b)[list.length >> 1];

/** What to keep after another entrance: the first measurement, unless the machine must have been busy during it. The
 * numbers of an idle one lie up to a fifth apart. */
const CLEARLY = 0.85;
export const settled = (before: Slowness | null, now: Slowness): Slowness => (before === null || now < before * CLEARLY ? now : before);

/** Collects what frames took until it is sure enough. */
export class Measure {
  private readonly times: number[] = [];
  private readonly passes = new Map<string, number[]>();
  /** `counts`: nothing else was going on that costs time. `passes`: what each of them took, if the card has a clock. */
  add(ms: number, counts: boolean, passes: Readonly<Record<string, number>> = {}): void {
    if (!counts || !(ms > 0)) return;
    this.times.push(ms);
    for (const [label, took] of Object.entries(passes)) this.passes.set(label, [...(this.passes.get(label) ?? []), took]);
  }
  /** Frames after which a median is worth something, and after which it does not get any better. */
  static readonly ENOUGH = 24;
  get ready(): boolean { return this.times.length >= Measure.ENOUGH; }
  get ms(): number | null { return this.ready ? median(this.times) : null; }
  /** Of each pass; null without a clock. */
  get each(): Record<string, number> | null {
    return this.passes.size > 0 ? Object.fromEntries([...this.passes].map(([label, list]) => [label, median(list)])) : null;
  }
}
