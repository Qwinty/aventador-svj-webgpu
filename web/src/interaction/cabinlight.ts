// The lamps in the cabin: on with a door, off a moment after the last one is shut, like the courtesy light it is.
import { smooth } from './entry';

/** Door travel at which the latch lets go. */
const LATCH = 0.004;
const ON_S = 0.6;
/** Real cars keep the light on for a moment, then let it die away. */
const WAIT_S = 1;
const OFF_S = 1.6;

export class CabinLight {
  /** 0..1, for the shared state. */
  level = 0;
  private at = 0;
  private shutFor = WAIT_S;

  /** `doors`: how far each is open. Whether the light changed. */
  update(dt: number, doors: readonly number[]): boolean {
    if (doors.some((d) => d > LATCH)) this.shutFor = 0;
    else this.shutFor += dt;
    this.at = this.shutFor < WAIT_S ? Math.min(1, this.at + dt / ON_S) : Math.max(0, this.at - dt / OFF_S);
    const level = smooth(this.at);
    if (level === this.level) return false;
    this.level = level;
    return true;
  }
}
