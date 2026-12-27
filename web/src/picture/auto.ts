// Which level a machine can hold, and how fine its frames may be. Knows neither page nor renderer: times in, decisions out.
import { BIG, type Level, type Tables } from './levels';

/** What a machine is known by. If one of them changes it is measured again. */
export interface Machine {
  card: string;
  /** Of the canvas. */
  pixels: number;
  build: string;
}
/** How fast it is: 1 as the laptop the costs were measured on, 2 twice as slow. */
export type Slowness = number;
export interface Choice {
  level: Level;
  /** Inner resolution as a share of the screen's. */
  scale: number;
}

/** The frame rate to aim for, and the one below which resolution goes instead of frames. */
export const AIM_FPS = 60;
export const LEAST_FPS = 30;
/** What the graphics card may take of a frame: the browser needs some of it, and no two frames cost the same. */
const SHARE = 0.86;
export const budget = (fps: number): number => (1000 / fps) * SHARE;

/** A level may give up this much of its resolution before the next lower one is taken: that looks better, and a little
 * load during the entrance does not cost a whole level. */
const GIVES = 0.87;

/** What a frame should take, ms. */
export function expected(slowness: Slowness, { level, scale }: Choice, pixels: number, tables = BIG): number {
  const { fixed, inner, screen } = tables.cost[level];
  return slowness * (fixed + (inner * scale * scale + screen) * (pixels / 1e6));
}

/** How slow the machine is, from what frames really took. */
export const slownessOf = (ms: number, choice: Choice, pixels: number, tables = BIG): Slowness => ms / expected(1, choice, pixels, tables);

/** What a frame took on a card that slows down when it has time left: pictures that come in time are not too slow, however
 * long the card says it took. `between`: from the end of the last frame to the end of this one. */
export const inTime = (ms: number, between: number, fps: number): number => (between <= (1000 / fps) * IN_TIME ? Math.min(ms, budget(fps)) : Math.max(ms, between * SHARE));
const IN_TIME = 1.1;

/** Before anything was measured, from what the browser says about the card. On the careful side: a first picture that is
 * too fine stutters, one that is too coarse gets better within the entrance. */
const FAMILIES: readonly (readonly [RegExp, Slowness])[] = [
  [/nvidia.*(lovelace|blackwell)/, 0.7],
  [/nvidia.*ampere/, 1],
  [/nvidia.*turing/, 1.5],
  [/nvidia/, 2.5],
  [/amd.*rdna-[34]/, 1.1],
  [/amd.*rdna/, 1.8],
  [/apple/, 2.5],
  [/intel.*(xe-2|xe-hpg)/, 2.5],
  [/amd|intel/, 6],
  [/qualcomm|arm|img|samsung/, 8],
];
const UNKNOWN = 3;
export const guess = (card: string, tables = BIG): Slowness => tables.slowness ?? FAMILIES.find(([name]) => name.test(card.toLowerCase()))?.[1] ?? UNKNOWN;

/** The highest level that holds the wanted frame rate, a little coarser if need be. If not even the lowest does, that one as fine as `LEAST_FPS` allows. */
export function choose(slowness: Slowness, pixels: number, fps = AIM_FPS, tables = BIG): Choice {
  const ms = (choice: Choice) => expected(slowness, choice, pixels, tables) * tables.cost[choice.level].dearest;
  const all = Object.keys(tables.levels) as Level[];
  const { enough, most: cap } = tables;
  const levels = all.slice(0, cap ? all.indexOf(cap.level) + 1 : all.length).toReversed();
  if (enough !== null) {
    const scales = sizesOf(tables);
    // The levels differ in size alone: the size is what is looked for, the level only its name.
    const holds = (rate: number) => (s: number) => ms({ level: levels[0], scale: s }) <= budget(rate);
    const scale = scales.filter((s) => s >= enough).find(holds(fps)) ?? scales.filter((s) => s <= enough).find(holds(Math.min(LEAST_FPS, fps))) ?? scales.at(-1)!;
    return { level: named(scale, tables), scale };
  }
  for (const level of levels) {
    const least = finest(level, pixels, tables) * GIVES;
    const scale = scalesOf(level, pixels, tables).find((s) => s >= least && ms({ level, scale: s }) <= budget(fps));
    if (scale !== undefined) return { level, scale };
  }
  const level = levels.at(-1)!;
  const most = budget(Math.min(LEAST_FPS, fps));
  const scale = scalesOf(level, pixels, tables).find((s) => ms({ level, scale: s }) <= most) ?? tables.scales.at(-1)!;
  return { level, scale };
}

/** The scale of a level on this screen: a level may have an upper limit of pixels. */
export function finest(level: Level, pixels: number, tables = BIG): number {
  const { knobs, mostPixels, leastScale } = tables.levels[level];
  return Math.min(tables.most?.scale ?? Infinity, Math.max(leastScale, Math.min(knobs.resolution / 100, Math.sqrt(mostPixels / pixels))));
}
/** Of a renderer whose levels are only sizes. */
const sizesOf = ({ scales, most }: Tables): number[] => (most ? [most.scale, ...scales.filter((s) => s < most.scale - 0.01)] : [...scales]);

const COARSER = 0.75;
/** One step below what was drawn: the next level, no finer than before; below the lowest, and where levels are only sizes, a
 * coarser picture. */
export function stepBelow({ level, scale }: Choice, tables = BIG): NonNullable<Tables['most']> {
  const levels = Object.keys(tables.levels) as Level[];
  const lower = tables.enough === null ? levels[levels.indexOf(level) - 1] : undefined;
  return lower ? { level: lower, scale } : { level, scale: Math.max(tables.scales.at(-1)!, scale * COARSER) };
}

/** Where levels differ in size alone the level is only a name. */
function named(scale: number, { levels }: Tables): Level {
  const off = (level: Level) => Math.abs(levels[level].knobs.resolution / 100 - scale);
  return (Object.keys(levels) as Level[]).toReversed().reduce((a, b) => (off(b) < off(a) ? b : a));
}

/** Everything Auto may draw with on this screen, finest first. Low stands alone: its baked light would have to be made anew each
 * time it comes. Of the other levels only as much as looks better than the next lower one. */
export function rungs(isLow: boolean, pixels: number, tables = BIG): Choice[] {
  const { enough, most } = tables;
  if (enough !== null) return sizesOf(tables).map((scale) => ({ level: named(scale, tables), scale }));
  const all = Object.keys(tables.levels) as Level[];
  const levels = isLow ? all.slice(0, 1) : all.slice(1, most ? all.indexOf(most.level) + 1 : all.length).toReversed();
  return levels.flatMap((level) => {
    const least = level === levels.at(-1) ? 0 : finest(level, pixels, tables) * GIVES;
    return scalesOf(level, pixels, tables).filter((s) => s >= least).map((scale) => ({ level, scale }));
  });
}

/** Finest first. */
function scalesOf(level: Level, pixels: number, tables: Tables): number[] {
  if (tables.enough !== null) return sizesOf(tables);
  const top = finest(level, pixels, tables);
  return [top, ...tables.scales.filter((s) => s < top - 0.01)];
}

export const median = (list: readonly number[]): number => list.toSorted((a, b) => a - b)[list.length >> 1];

/** What to keep after another entrance: the first measurement, unless the machine must have been busy during it. The
 * numbers of an idle one lie up to a fifth apart. */
const CLEARLY = 0.85;
export const settled = (before: Slowness | null, now: Slowness): Slowness => (before === null || now < before * CLEARLY ? now : before);

/** Collects what frames took until it is sure enough. */
export class Measure {
  private readonly times: number[] = [];
  /** `counts`: nothing else was going on that costs time. */
  add(ms: number, counts: boolean): void { if (counts && ms > 0) this.times.push(ms); }
  /** Frames after which a median is worth something, and after which it does not get any better. */
  static readonly ENOUGH = 24;
  get ready(): boolean { return this.times.length >= Measure.ENOUGH; }
  get ms(): number | null { return this.ready ? median(this.times) : null; }
}
