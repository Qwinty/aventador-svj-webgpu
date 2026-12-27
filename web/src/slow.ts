// Slow motion of everything that turns. At idle the crank does half a turn from one picture to the next, and what the eye makes of that
// is a blur or a crank that turns backwards. Only the picture is slowed: the engine itself, and with it the sound, runs on.
import { INPUT_TURNS, SnapshotField } from './generated/abi';

/** How many times slower. Idle becomes 35 turns a minute, and full revs six turns a second. */
const TIMES = 24;
/** Seconds until it is that slow, and back. */
const EASE_S = 0.8;
/** The angles of crank and gearbox input run over one working cycle. */
const CYCLE = 4 * Math.PI;
/** While a shift is shown the input goes from the speed of the old gear to that of the new one between these shares of it: the old
 *  gear has let go by then, and the new one holds only later (`svj-core/src/gearbox.rs`). */
const SYNCHRONISES = [0.3, 0.66] as const;
/** Farther ahead than this the input goes back by whole cycles. Not at every one: the teeth fit then, the holes in the gears do not. */
const FAR = 2000;

/** A moment of a shift that the page shows while the engine does something else. Gear 0 is neutral. */
export interface ShownShift {
  from: number;
  to: number;
  /** 0 .. 1. */
  progress: number;
  /** How fast the wheels roll for it, radians per second. */
  roll: number;
}

const forwards = (step: number) => ((step % CYCLE) + CYCLE) % CYCLE;

export class SlowMotion {
  on = false;
  /** Shown instead of the gear that is in. */
  shift: ShownShift | null = null;
  /** 0 real speed .. 1 slow. */
  private level = 0;
  /** How far the shown crank, wheels and gearbox input are ahead of the real ones, radians. */
  private readonly ahead = [0, 0, 0, 0, 0, 0];
  private last: readonly number[] = [];

  /** Puts the shown angles into a copy of the shared state. */
  apply(words: Uint32Array<ArrayBuffer>, dt: number): void {
    const f32 = new Float32Array(words.buffer);
    const { shift } = this;
    const at = [SnapshotField.crank_theta.at, ...[0, 1, 2, 3].map((i) => SnapshotField.wheel_angle.at + i), SnapshotField.input_theta.at];
    // The twist of the drive shafts is no turning, so it is not slowed.
    const now = [...at, SnapshotField.shaft_twist.at].map((i) => f32[i]);
    this.level = Math.min(1, Math.max(0, this.level + (this.on ? dt : -dt) / EASE_S));
    if ((this.level > 0 || shift) && this.last.length > 0) {
      const pace = TIMES ** -this.level;
      const [, ...steps] = now.map((angle, i) => angle - this.last[i]);
      const wheels = steps.slice(0, 4).map((step) => step * pace + (shift ? shift.roll * dt : 0));
      const [input, twist] = steps.slice(4);
      const axle = (wheels[2] + wheels[3]) / 2 + twist;
      // What a gear holds turns with the wheels, exactly, or it would slide on its shaft.
      const inGear = (gear: number) => { const turns = INPUT_TURNS[gear]; return turns === undefined ? forwards(input) * pace : axle * turns; };
      const [from, to] = SYNCHRONISES;
      const t = shift ? Math.min(1, Math.max(0, (shift.progress - from) / (to - from))) : 1;
      const share = t * t * (3 - 2 * t);
      const gear = new Int32Array(words.buffer)[SnapshotField.gear.at];
      const geared = shift ? inGear(shift.from) * (1 - share) + inGear(shift.to) * share : inGear(gear);
      // Between two pictures the crank may do more than a whole cycle, so its step comes from the revs.
      const shown = [f32[SnapshotField.rpm.at] / 60 * 2 * Math.PI * dt * pace, ...wheels, geared];
      shown.forEach((step, i) => { this.ahead[i] += step - (now[i] - this.last[i]); });
      this.ahead[0] = forwards(this.ahead[0]);
      if (Math.abs(this.ahead[5]) > FAR) this.ahead[5] %= CYCLE;
    }
    this.last = now;
    at.forEach((i, k) => { if (this.ahead[k] !== 0) f32[i] = k === 0 ? (now[k] + this.ahead[k]) % CYCLE : now[k] + this.ahead[k]; });
  }
}
