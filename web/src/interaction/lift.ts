// The studio's lift. Up: the wheels hang free and may be driven. Down: first out of gear, then the wheels are braked, then the car
// comes to the floor. No DOM here; `controls.ts` runs it, `svj-core/src/lift.rs` has the way itself.
import { LIFT } from '../generated/abi';
import type { SharedState } from '../shared';

/** Seconds for the whole way. */
const WAY_S = 5;
/** For those who want less motion. */
const PLAIN_S = 1.2;
/** Slower than this the wheels may touch the floor, km/h. */
const STILL_KMH = 0.5;
/** Neutral is asked for again after this long: the engine was busy with a shift, or it read the two paddles one after the other. */
const ASKS_AGAIN_S = 0.4;

/** From this share of the way on the wheels are clear of the floor for good, and may turn. */
const CLEAR = 0.98;

const smooth = (x: number) => { const t = Math.min(1, Math.max(0, x)); return t * t * (3 - 2 * t); };
/** How far the body is up, metres. */
export const raisedBy = (way: number): number => LIFT.rise * smooth((way - LIFT.touch) / (1 - LIFT.touch));

export class Lift {
  /** Up, or on its way there. */
  up = false;
  /** 0 the rams are in the floor .. 1 held up. */
  way = 0;
  private asked = 0;
  /** It holds the brake. */
  braked = false;

  constructor(private readonly shared: SharedState) {}

  get raised(): number { return raisedBy(this.way); }
  /** High enough for the wheels to turn. */
  get free(): boolean { return this.up && this.way > CLEAR; }

  /** Whether it moved. */
  update(dt: number, plain: boolean): boolean {
    const { shared } = this;
    if (this.up || this.way === 0) this.brake(false);
    else if (this.way > CLEAR) {
      const gear = shared.snapshot('gear');
      this.asked -= dt;
      if (gear !== 0 && this.asked <= 0) {
        // Both paddles at once: neutral.
        shared.bumpControl('shift_up_count');
        shared.bumpControl('shift_down_count');
        this.asked = ASKS_AGAIN_S;
      }
      this.brake(true);
      if (gear !== 0 || Math.abs(shared.snapshot('road_speed_kmh')) > STILL_KMH) return false;
    }
    const step = dt / (plain ? PLAIN_S : WAY_S);
    const next = this.up ? Math.min(1, this.way + step) : Math.max(0, this.way - step);
    if (next === this.way) return false;
    this.way = next;
    shared.setControl('lift', next);
    return true;
  }

  private brake(on: boolean): void {
    if (on === this.braked) return;
    this.braked = on;
    this.asked = 0;
    this.shared.setControl('brake', on ? 1 : 0);
  }
}
