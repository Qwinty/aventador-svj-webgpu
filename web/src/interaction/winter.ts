// The hall turns to winter, and back. One way of five seconds that runs in both directions, so whoever changes their mind anywhere gets
// the same way back, twice as fast. `web/src/winter` draws what this file says; it is only loaded when somebody asks. No DOM here.
import type { CameraState, Vec3, ViewSettings, WinterAmounts } from '../contracts';

export const COMES_S = 5;
export const LEAVES_S = 2.5;
/** With reduced motion, and where the page was opened in winter: down into the dark, and up again as something else. */
const [PLAIN_S, OPENS_S] = [0.25, 0.45];

const clamp = (x: number) => Math.min(1, Math.max(0, x));
const smooth = (x: number) => { const t = clamp(x); return t * t * (3 - 2 * t); };
const between = (t: number, from: number, to: number) => clamp((t - from) / (to - from));

/** How far the light of the hall is up at these seconds. The tyres change while it is darkest. */
const LIGHT: readonly (readonly [number, number])[] = [[0, 1], [1, 0.16], [1.35, 0], [1.6, 0], [2.6, 0.18], [4, 0.45], [COMES_S, 1]];
const [LANDS, ICED] = [1.05, 2.55];

export interface Season { amounts: Pick<WinterAmounts, 'ice' | 'tree' | 'bulbs' | 'snow' | 'studs' | 'star'>; light: number }

/** What there is of winter `t` seconds after it began to come. */
export function winterAt(t: number): Season {
  const k = Math.max(1, LIGHT.findIndex(([at]) => at >= t));
  const [[t0, a], [t1, b]] = [LIGHT[k - 1], LIGHT[k]];
  const falls = between(t, 0.1, LANDS);
  return {
    amounts: {
      // It sinks more slowly the nearer it is to the floor, and is gone once the ice has left it.
      star: t <= 0.1 ? -1 : t < LANDS ? 1 - falls * (1.35 - 0.35 * falls) : -between(t, LANDS, LANDS + 0.5),
      // The flake cracks the floor where it lands, and from there it goes faster and faster.
      ice: t <= LANDS ? 0 : 0.055 + 0.945 * between(t, LANDS, ICED) ** 1.8,
      studs: between(t, 1.35, 1.6),
      bulbs: between(t, 2.5, 4),
      tree: smooth(between(t, 2.5, 4.05)),
      snow: smooth(between(t, 3.7, COMES_S)),
    },
    light: a + (b - a) * smooth((t - t0) / (t1 - t0)),
  };
}
const NOTHING = winterAt(0);
const ALL = winterAt(COMES_S);

/** Strength of each lamp of the hall where the light is all the way down, in the order of `DARK` (dark.ts): the walls keep a last edge
 *  on the body. */
const DOWN = [0.03, 0.05, 0.05, 0.16, 0.16, 0.08, 0.12, 0.12];
const mean = (values: readonly number[]) => values.reduce((a, b) => a + b, 0) / values.length;
export const hallIn = (light: number): number[] => DOWN.map((low) => low + (1 - low) * light);

/** Where the first flake may land (x, z): before the car beside a front wheel, and round it for whoever stands elsewhere. */
const PLACES = [[1.4, 2.75], [-1.4, 2.75], [1.75, 0], [-1.75, 0], [1.4, -2.7], [-1.4, -2.7], [0, 3.4], [0, -3.1]] as const;
/** The nearest of them that is well inside the picture. */
export function landing({ eye, target, up, fovYDeg }: CameraState, aspect: number): readonly [number, number] {
  const minus = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
  const cross = (a: Vec3, b: Vec3): Vec3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const unit = (a: Vec3): Vec3 => { const long = Math.hypot(...a); return [a[0] / long, a[1] / long, a[2] / long]; };
  const forward = unit(minus(target, eye));
  const right = unit(cross(forward, up));
  const high = cross(right, forward);
  const half = Math.tan((fovYDeg * Math.PI) / 360);
  let best: readonly [number, number] = PLACES[0];
  let least = Infinity;
  for (const place of PLACES) {
    const to = minus([place[0], 0.1, place[1]], eye);
    const ahead = dot(to, forward);
    const [x, y] = [dot(to, right) / (ahead * half * aspect), dot(to, high) / (ahead * half)];
    if (ahead > 0 && ahead < least && Math.abs(x) < 0.8 && Math.abs(y) < 0.85) [best, least] = [place, ahead];
  }
  return best;
}

/** From 1 December to 10 January the page offers winter beside its name, by the visitor's own clock. */
export const inSeason = (now: Date): boolean => now.getMonth() === 11 || (now.getMonth() === 0 && now.getDate() <= 10);

export class WinterChange {
  /** Wanted; it may still be on its way. */
  on = false;
  /** While it is being made ready: how far, 0 .. 1. */
  making: number | null = null;
  private ready = false;
  /** Seconds along the way. */
  private at = 0;
  /** A change through the dark: how far, 0 .. 2, and how fast. */
  private dip: { at: number; seconds: number } | null = null;
  /** The next change is such a one. */
  private opens = false;
  /** Of the snow: it hangs still where the visitor wants less motion. */
  private clock = 0;
  private land: readonly [number, number] = PLACES[0];

  constructor(
    private readonly view: Pick<ViewSettings, 'winter' | 'hall'>,
    private readonly setView: (patch: Partial<ViewSettings>) => void,
    private readonly prepare: (progress: (share: number) => void) => Promise<void>,
    private readonly where: () => readonly [number, number],
  ) {}

  /** `opens`: without the long way. Rejects when it cannot be made. */
  async want(on: boolean, opens = false): Promise<void> {
    this.on = on;
    this.opens = on && opens;
    if (!on || this.ready || this.making !== null) return;
    this.making = 0;
    try {
      await this.prepare((share) => { this.making = share; });
      this.ready = true;
    } catch (error) {
      this.on = false;
      throw error;
    } finally { this.making = null; }
  }

  /** Another renderer draws from now on, and it has none of this yet. */
  forget(): void { this.ready = false; }

  /** On its way at the moment. */
  get moving(): boolean { return this.dip !== null || (this.at > 0 && this.at < COMES_S); }

  /** Once per frame. */
  update(dt: number, plain: boolean): void {
    if (!plain) this.clock += dt;
    const { moving, view } = this;
    const goal = this.on && this.ready ? COMES_S : 0;
    if (!moving && this.at === goal) {
      // Not named as a change: the picture under it stays finished.
      if (view.winter && !plain) view.winter = { ...view.winter, clock: this.clock };
      return;
    }
    // The light belongs to the entrance as long as that lasts.
    if (!moving && view.hall) return;
    if (!moving) this.land = this.where();
    if (this.dip || (!moving && (plain || this.opens))) this.through(dt, goal, plain);
    else {
      this.at = goal > this.at ? Math.min(goal, this.at + dt) : Math.max(goal, this.at - (dt * COMES_S) / LEAVES_S);
      this.show(winterAt(this.at));
    }
    if (!this.moving) this.setView({ hall: undefined });
  }

  /** Into the dark, and out of it as what is wanted then. */
  private through(dt: number, goal: number, plain: boolean): void {
    const dip = (this.dip ??= { at: 0, seconds: plain ? PLAIN_S : OPENS_S });
    const step = dt / dip.seconds;
    // Who changes their mind on the way down goes up again.
    if (dip.at < 1 && goal === this.at) dip.at = 2 - dip.at;
    if (dip.at < 1) {
      dip.at = Math.min(1, dip.at + step);
      if (dip.at === 1) this.at = goal;
    } else dip.at = Math.min(2, dip.at + step);
    this.show({ ...(this.at > 0 ? ALL : NOTHING), light: smooth(Math.abs(dip.at - 1)) });
    if (dip.at === 2) {
      this.dip = null;
      this.opens = false;
    }
  }

  private show({ amounts, light }: Season): void {
    const { clock, land } = this;
    this.setView({ winter: this.at > 0 ? { ...amounts, clock, land, hall: mean(hallIn(light)) } : undefined, hall: hallIn(light) });
  }
}
