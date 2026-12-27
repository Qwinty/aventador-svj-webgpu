// Auto at work: each place around the car keeps the level that was found for it, and only what stays too slow, or has long had
// time left, changes it. Knows neither page nor renderer: times in, decisions out.
import { AIM_FPS, budget, expected, LEAST_FPS, median, rungs, slownessOf, type Choice, type Slowness } from './auto';
import { BIG, type Tables } from './levels';
import { ENTRANCE, isPlace, type Place } from './place';

/** What was found at a place: a level that holds there, and how slow the machine was with it. */
export interface Found extends Choice { slowness: Slowness }
export type Known = Partial<Record<Place, Found>>;

/** One drawn frame. */
export interface Drawn {
  ms: number;
  /** Seconds since the last one. */
  dt: number;
  /** Nothing else was going on that costs time. */
  counts: boolean;
  /** The page itself is changing the picture, so this frame says nothing about the ones after it. */
  passing: boolean;
  /** Null while it cannot be told. */
  place: Place | null;
  /** The camera is moving: nobody sees a finer picture come. */
  moving: boolean;
  /** The page leads it, to a view somebody asked for. */
  led: boolean;
}

/** So long frames must have been too slow before the picture gets coarser, and so long fast enough before it gets finer. */
const DOWN_S = 1.5;
/** The same where even the least rate is missed. */
const DOWN_AT_LEAST_S = 0.7;
const UP_S = 8;
const LONGEST_UP_S = 120;
/** A step up that has to be taken back within this time doubles the next wait. */
const REGRET_S = 30;
/** Between two changes while the camera stands, and before any finer picture that does not come with another view. */
const APART_S = 10;
/** Above this share of the wanted rate's budget frames are too slow. The least rate allows nothing on top. */
const TOO_MUCH = 1.08;
/** Whatever a level is chosen for may take this much of the least rate's budget: right at its edge every second frame is late. */
const EASY = 0.9;
/** A finer picture must leave this much of it. */
const FITS = 0.9;
/** Frames after which a median says something, and the seconds it is taken from. */
const FEWEST = 8;
const RECENT_S = 0.75;
/** So long at a place before what is found there is noted, and before it counts as reached: it may lie on the way to another. */
const NOTES_S = 1;
const ARRIVES_S = 0.2;
/** For so long after somebody was there first in this visit a place is still being found out. */
const NEW_S = 10;
/** So many times as slow as it was found at the same place the whole machine must be, to be hot or busy. Closer than that lie two
 * views of one place. Below the other share it was busy when it was found. */
const BUSY = 1.2;
/** Up to here a place begins with the very level it had: views of one place lie this far apart, too. */
const ALIKE = 1.12;
const WAS_BUSY = 0.85;
/** After a longer gap than this the page was away. */
const AWAY_S = 0.5;

export class Follow {
  /** In force. */
  choice: Choice;
  private readonly all: readonly Choice[];
  private since = Infinity;
  private sinceUp = Infinity;
  private wait = UP_S;
  private slow = 0;
  private fast = 0;
  private there = 0;
  private arriving = 0;
  private recent: { ms: number; dt: number }[] = [];
  /** How many times as slow the machine is now as it was when this place was found out. */
  private load = 1;
  /** Of this visit: what was in force at a place, under which load, and when somebody was there first. */
  private readonly last = new Map<Place, { choice: Choice; load: number }>();
  private readonly first = new Map<Place, number>();
  private clock = 0;
  /** Places whose level was worked out from another one and has not been in force yet. */
  private readonly untried = new Set<Place>();
  /** A finer picture that waits for the camera to move. */
  private goal: Choice | null = null;

  /** What was found at each place. */
  readonly known: Known;
  /** Since somebody set it back, something was found out that is worth keeping. */
  hasNews = false;

  /** `slowness`: what the entrance showed. `isSame`: `known` was found out with as many pixels and for the same rate. */
  constructor(private readonly slowness: Slowness, isLow: boolean, private readonly pixels: number, private readonly fps = AIM_FPS,
    private readonly tables: Tables = BIG, known: Known = {}, isSame = true, public place: Place = ENTRANCE) {
    this.all = rungs(isLow, pixels, tables);
    this.known = isSame ? { ...known } : Object.fromEntries(Object.entries(known).map(([at, { slowness: slow }]) => [at, { ...this.finest(this.all, (c) => this.expected(slow, c)), slowness: slow }]));
    this.choice = this.wanted(place);
  }

  /** Whether `choice` has changed. */
  frame({ ms, dt, counts, passing, place, moving, led }: Drawn): boolean {
    this.clock += dt;
    this.since += dt;
    this.sinceUp += dt;
    this.arriving = place && place !== this.place ? this.arriving + dt : 0;
    if (place && this.arriving >= ARRIVES_S) return this.arrive(place, led || place === 'seat' || this.place === 'seat');
    if (this.goal && moving && this.since >= APART_S) return this.go(this.goal);
    if (passing || place !== this.place || dt > AWAY_S) {
      this.forget();
      return false;
    }
    if (!counts || !(ms > 0)) return false;
    this.recent.push({ ms, dt });
    this.there += dt;
    if (!this.first.has(place)) this.first.set(place, this.clock);
    while (this.recent.length > FEWEST && this.recent.reduce((sum, f) => sum + f.dt, 0) > RECENT_S) this.recent.shift();
    if (this.recent.length < FEWEST) return false;
    const now = median(this.recent.map((f) => f.ms));
    if (this.there >= NOTES_S) this.note(now);
    const at = this.rank(this.choice);
    this.slow = now > this.most(this.choice) ? this.slow + dt : 0;
    if (this.slow >= (this.isLeast(this.choice) ? DOWN_AT_LEAST_S : DOWN_S) && (moving || this.since >= APART_S) && at < this.all.length - 1) {
      if (this.sinceUp < REGRET_S) this.wait = Math.min(LONGEST_UP_S, this.wait * 2);
      const coarser = this.finest(this.all.slice(at + 1), (c) => this.at(now, c));
      this.note(now, coarser);
      return this.go(coarser);
    }
    const finer = this.finer(now, at);
    this.fast = finer ? this.fast + dt : 0;
    if (finer && this.fast >= this.wait && moving && this.since >= APART_S) {
      this.sinceUp = 0;
      return this.go(finer);
    }
    return false;
  }

  private arrive(place: Place, led: boolean): boolean {
    this.place = place;
    this.arriving = 0;
    this.goal = null;
    this.forget();
    const wanted = this.wanted(place);
    const step = this.rank(wanted) - this.rank(this.choice);
    if (step > 0) return this.go(wanted);
    if (step < 0) {
      this.goal = wanted;
      // Whoever goes elsewhere sees another picture anyway.
      if (led) this.since = Infinity;
    }
    return false;
  }

  /** The level to begin with at a place: the one it had, as long as the machine is no slower than that allows. */
  private wanted(place: Place): Choice {
    const { known, all, load } = this;
    const found = known[place];
    if (!found) {
      const slowness = Math.max(this.slowness, known[ENTRANCE]?.slowness ?? 0) * (load > BUSY ? load : 1);
      return this.finest(all, (c) => this.expected(slowness, c) * this.dear(place, c));
    }
    const last = this.last.get(place);
    // What a load has made coarser is so no longer than the load lasts.
    const had = last && last.load < load * BUSY ? last.choice : all[this.rank(found)];
    if (load <= ALIKE) return had;
    const ms = (c: Choice) => this.expected(found.slowness * load, c);
    return ms(had) <= this.limit(had) ? had : this.finest(all.slice(this.rank(had)), ms);
  }

  /** How many times as much as at the entrance a place takes that nobody has been to yet. On the careful side. */
  private dear(place: Place, { level }: Choice): number {
    const { cost, dear } = this.tables;
    return place === ENTRANCE ? 1 : Math.max(cost[level].dearest, dear?.[place] ?? 1);
  }

  /** What frames of `now` ms with the choice in force say about this place. `coarser`: what is taken instead from now on. */
  private note(now: number, coarser?: Choice): void {
    const { place, known, load, untried } = this;
    const choice = coarser ?? this.choice;
    const slowness = slownessOf(now, this.choice, this.pixels, this.tables);
    const found = known[place];
    if (!found) {
      // Next time it begins with the finest that these frames leave room for.
      const best = this.all.slice(0, this.rank(choice)).find((c) => this.holds(now, c)) ?? choice;
      if (best !== choice) untried.add(place);
      this.keep(place, best, slowness / (load > BUSY ? load : 1), slowness);
      return;
    }
    const step = this.rank(choice) - this.rank(found);
    // Later on it is the machine that has changed and not what is known of the place.
    const isNew = untried.has(place) || (this.clock - this.first.get(place)! < NEW_S && load <= BUSY);
    if (coarser) untried.delete(place);
    if (step > 0 && untried.has(place)) this.load = slowness / found.slowness;
    // A finer picture under a load says nothing new about how fast the machine is without it.
    else if (step < 0) this.keep(place, choice, Math.min(slowness, found.slowness), slowness);
    else if (slowness < found.slowness * WAS_BUSY || (step > 0 && isNew)) this.keep(place, choice, slowness, slowness);
    else {
      this.load = slowness / found.slowness;
      this.last.set(place, { choice, load: this.load });
    }
  }
  private keep(place: Place, choice: Choice, slowness: Slowness, now: Slowness): void {
    this.known[place] = { ...choice, slowness };
    this.load = now / slowness;
    this.last.set(place, { choice, load: this.load });
    this.hasNews = true;
  }

  /** The next finer choice that holds. Where a place had a better one before a load came it is that; up to `enough` the way is one
   * step, unless the last one had to be taken back. */
  private finer(now: number, at: number): Choice | null {
    const holds = (c: Choice) => this.holds(now, c);
    const finer = this.all.slice(0, at);
    const next = finer.at(-1);
    if (!next || !holds(next)) return null;
    if (this.wait > UP_S) return next;
    const { enough } = this.tables;
    const found = this.known[this.place];
    const before = found && finer.slice(this.rank(found)).find(holds);
    return before ?? (enough === null ? undefined : finer.find((c) => c.scale <= enough && holds(c))) ?? next;
  }

  private holds(now: number, choice: Choice): boolean { return this.at(now, choice) < this.limit(choice) * FITS; }

  /** The first that holds the wanted rate; where size alone counts it need not be coarser than `enough` while the least rate holds. */
  private finest(from: readonly Choice[], ms: (choice: Choice) => number): Choice {
    return from.find((c) => ms(c) <= this.limit(c)) ?? from.at(-1)!;
  }
  /** What a frame may take for a level to be chosen. */
  private limit(choice: Choice): number { return this.isLeast(choice) ? this.least * EASY : budget(this.fps); }
  /** What it may take before it is too much. */
  private most(choice: Choice): number { return this.isLeast(choice) ? this.least : budget(this.fps) * TOO_MUCH; }
  private isLeast({ scale }: Choice): boolean { return this.tables.enough !== null && scale <= this.tables.enough; }
  private get least(): number { return budget(Math.min(LEAST_FPS, this.fps)); }

  private expected(slowness: Slowness, choice: Choice): number { return expected(slowness, choice, this.pixels, this.tables); }

  /** What a frame would take with another choice. Not every place makes a higher level as much dearer as the entrance does. */
  private at(ms: number, choice: Choice): number {
    const { cost } = this.tables;
    const dearer = this.place === ENTRANCE ? 1 : Math.max(1, cost[choice.level].dearest / cost[this.choice.level].dearest);
    return (ms * dearer * this.expected(1, choice)) / this.expected(1, this.choice);
  }

  /** The number of the rung nearest to it. */
  private rank({ level, scale }: Choice): number {
    const off = (c: Choice) => (c.level === level ? 0 : 10) + Math.abs(c.scale - scale);
    return this.all.reduce((best, c, i) => (off(c) < off(this.all[best]) ? i : best), 0);
  }

  private go(choice: Choice): boolean {
    this.choice = choice;
    this.goal = null;
    this.since = 0;
    this.forget();
    return true;
  }

  private forget(): void {
    this.slow = this.fast = this.there = 0;
    this.recent = [];
  }
}

/** What an earlier visit has kept, as far as it can be used. */
export function knownFrom(raw: unknown): Known {
  if (typeof raw !== 'object' || raw === null) return {};
  return Object.fromEntries(Object.entries(raw).filter(([place, found]) => {
    const { level, scale, slowness } = (found ?? {}) as Partial<Record<keyof Found, unknown>>;
    return isPlace(place) && typeof level === 'string' && Object.hasOwn(BIG.levels, level) && [scale, slowness].every((n) => typeof n === 'number' && Number.isFinite(n) && n > 0);
  }));
}
