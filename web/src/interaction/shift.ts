// The shift from 2nd to 3rd gear that See inside shows in slow motion. Only times and values here, no DOM; `controls.ts` runs it.
import { PartId } from '../generated/abi';
import type { ShownShift } from '../slow';
import { smooth, type View } from './entry';
import type { Held } from './focus';

/** Close to the two sleeves, from the left: tail of the car on the right. */
export const SHIFT_VIEW: View = { eye: [0.36, 0.3205, -0.2], target: [0, 0.1995, -0.25], fovYDeg: 27 };
/** Sharp on the near side of the sleeves; the rods before them and the far side are a little soft. */
export const SHIFT_LENS: Held = { position: [0.048, 0.2105, -0.25], fNumber: 8 };

/** The car stands in neutral: 2nd goes in while the camera comes, 3rd goes out while it leaves. The shift itself takes 50 ms in
 *  CORSA, so it is shown 60 times slower. */
const BEATS = [
  { from: 0, to: 2, seconds: 1.3 },
  { from: 2, to: 2, seconds: 0.8 },
  { from: 2, to: 3, seconds: 3 },
  { from: 3, to: 3, seconds: 1.2 },
  { from: 3, to: 0, seconds: 1.2 },
] as const;
const LAST = BEATS.length - 1;
/** How fast the wheels roll meanwhile, radians per second. So slowly the mirrored light on the teeth stays calm. */
const ROLL = 0.2;

/** What becomes of the two gears, for the words beside them. `old`: 2nd, `next`: 3rd. */
export interface Told { old: 'in' | 'leaves' | 'out'; next: 'out' | 'waits' | 'comes' | 'in' }

/** The sleeves that couple 2nd and 3rd to their shaft are outlined, and with them the gear that they hold. */
export const outlined = ({ old, next }: Told): number[] =>
  [PartId.GearSleeve, PartId.GearSleeve + 1, ...(old === 'in' ? [PartId.GearIdler + 2] : []), ...(next === 'in' ? [PartId.GearIdler + 3] : [])];

/** Shares of the shift at which the words change: when sleeve and gear really part and meet (`svj-core/src/gearbox.rs`). */
const [LEAVES, WAITS, LEFT, COMES, HOLDS] = [0.02, 0.05, 0.34, 0.42, 0.7];

/** Seconds a real shift takes to watch in slow motion: long enough to see one rod pull while the other lets go. */
const WATCH_S = 1.6;

/** Keeps the shown rods behind the real ones, so that a shift of 50 ms can be followed. Shifts that come faster than that are
 *  shown as one, to the gear that is in by then. */
export class SlowShifts {
  private from = 0;
  private to = 0;
  private t = 1;

  /** The gear that is in, and what to show for it. */
  update(dt: number, gear: number): ShownShift {
    this.t = Math.min(1, this.t + dt / WATCH_S);
    if (this.t === 1) {
      this.from = this.to;
      if (gear !== this.to) [this.to, this.t] = [gear, 0];
    }
    return { from: this.from, to: this.to, progress: this.from === this.to ? 1 : this.t, roll: 0 };
  }

  /** Nobody watches: the next look begins with this gear. */
  skip(gear: number): void { [this.from, this.to, this.t] = [gear, gear, 1]; }
}

export class ShiftShow {
  private beat = 0;
  private t = 0;
  on = false;

  start(): void { [this.on, this.beat, this.t] = [true, 0, 0]; }
  stop(): void { this.on = false; }

  /** The camera is on its way home. */
  get leaving(): boolean { return this.beat === LAST; }

  update(dt: number): void {
    if (!this.on) return;
    this.t += dt;
    while (this.t >= BEATS[this.beat].seconds) {
      this.t -= BEATS[this.beat].seconds;
      if (this.beat === LAST) return this.stop();
      this.beat++;
    }
  }

  get shown(): ShownShift | null {
    if (!this.on) return null;
    const { from, to, seconds } = BEATS[this.beat];
    const share = this.t / seconds;
    const roll = this.beat === 0 ? smooth(share) : this.leaving ? 1 - smooth(share) : 1;
    return { from, to, progress: from === to ? 1 : share, roll: ROLL * roll };
  }

  /** Null while the camera travels. */
  get told(): Told | null {
    if (!this.on || this.beat === 0 || this.leaving) return null;
    if (this.beat === 1) return { old: 'in', next: 'out' };
    const at = this.beat === 2 ? this.t / BEATS[2].seconds : 1;
    return {
      old: at < LEAVES ? 'in' : at < LEFT ? 'leaves' : 'out',
      next: at < WAITS ? 'out' : at < COMES ? 'waits' : at < HOLDS ? 'comes' : 'in',
    };
  }
}
