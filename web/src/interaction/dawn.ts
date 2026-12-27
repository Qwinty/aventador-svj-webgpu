// The light on the start screen of an upright phone: as far as the car has come, so far the lamps of the hall are up, one after
// another. It is the light of the live picture itself (`view.hall`), so nothing takes its place later. No DOM here.
import { creep, type Reached } from '../ui/way';
import { DARK } from './dark';

const clamp = (x: number) => Math.min(1, Math.max(0, x));
const smooth = (x: number) => x * x * (3 - 2 * x);

/** Both walls and the glow of the floor: the small renderer has a quick shader for them alone (`FEW` in small.wgsl). */
const FEW: readonly number[] = [3, 4, 7];

/** The light follows the loading this softly, seconds. */
const FOLLOWS_S = 0.6;
/** As the line of `progress.ts`: it never quite reaches a step that has not come. */
const SHORT_OF = 0.06;
/** Once everything is there the rest of the way takes so long, and so much more for all of it. */
const [LAST_S, WHOLE_S] = [0.6, 1.4];
/** A lamp whose shader comes late catches up with the others in so long. */
const CATCHES_UP_S = 1.2;
/** A step longer than this was a standstill of the page: the light goes on from where it was. */
const LONGEST_S = 0.1;

/** How far the light is, 0 .. 1: always on its way to the next step, slower and slower while that keeps us waiting. */
export class Dawn {
  at = 0;
  /** Its own clock, seconds: it runs only while pictures are drawn. */
  private clock = 0;
  private walk = { from: 0, to: 0, seconds: 1, begun: 0 };
  private end: { from: number; begun: number; seconds: number } | null = null;
  /** Since when each lamp can be shaded, by that clock. */
  private readonly since: number[] = DARK.map(() => Infinity);
  private readonly risen = Promise.withResolvers<void>();
  /** Resolves with the very picture that has all of the light: it may be the last one that is drawn. */
  readonly up = this.risen.promise;

  /** What shades these lamps is there; before that they stay off, however far the loading is. */
  lit(which: 'few' | 'all'): void {
    DARK.forEach((_, k) => { if (which === 'all' || FEW.includes(k)) this.since[k] = Math.min(this.since[k], this.clock); });
  }
  /** All of the light is there. */
  get isUp(): boolean { return this.at === 1 && this.since.every((since) => this.clock - since >= CATCHES_UP_S); }

  /** `view.hall` for the next picture. */
  hall(dt: number): number[] {
    const at = this.step(dt);
    if (this.isUp) this.risen.resolve();
    return hallAt(at).map((gain, k) => gain * smooth(clamp((this.clock - this.since[k]) / CATCHES_UP_S)) ** 2);
  }

  reached({ share, next, seconds }: Pick<Reached, 'share' | 'next' | 'seconds'>): void {
    const from = this.goal();
    const to = share + (next - share) * (1 - SHORT_OF);
    if (to > from) this.walk = { from, to, seconds: Math.max(0.25, seconds), begun: this.clock };
  }
  /** Everything is there. */
  whole(): void { this.end ??= { from: this.at, begun: this.clock, seconds: LAST_S + WHOLE_S * (1 - this.at) }; }

  private goal(): number {
    const { from, to, seconds, begun } = this.walk;
    return from + (to - from) * creep((this.clock - begun) / seconds);
  }

  step(dt: number): number {
    const passed = Math.min(LONGEST_S, dt);
    this.clock += passed;
    const { end } = this;
    if (end) this.at = end.from + (1 - end.from) * smooth(clamp((this.clock - end.begun) / end.seconds));
    else this.at += (this.goal() - this.at) * (1 - Math.exp(-passed / FOLLOWS_S));
    return this.at;
  }
}

/** When each lamp begins and has finished to come up, as shares of the loading; in the order of `DARK`. From the edges
 *  inwards and upwards: the glow of the floor draws bonnet edge and splitter, the walls the corners, the front fill the crease of the
 *  bonnet, badge and intakes, those above the flanks the line over each wheel, the one overhead the frame of the windscreen. The first is on its way as soon as it can be shaded. */
const COMES: readonly (readonly [number, number])[] = [[0.56, 0.92], [0.44, 0.86], [0.44, 0.86], [0.2, 0.64], [0.2, 0.64], [0.32, 0.78], [0.5, 0.92], [-0.12, 0.44]];

/** `view.hall` when the light is so far. */
export const hallAt = (dawn: number): number[] => DARK.map((gain, k) => gain * smooth(clamp((dawn - COMES[k][0]) / (COMES[k][1] - COMES[k][0]))) ** 2);
