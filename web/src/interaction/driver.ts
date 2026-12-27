// The driver's foot and hands, for a car that stands in neutral. No DOM here, so driver.test.js can
// run it against the real engine model.
import type { SharedState } from '../shared';
import { Spring } from './spring';

export const ENGINE = { off: 0, cranking: 1, running: 2, stopping: 3 } as const;

/** Seconds for the foot to go down: a tap is a blip, a hold is a roar. */
const PRESS_S = 0.09;
/** The on-screen pedal sets the position directly; this only takes the steps out. */
const FOLLOW_S = 0.045;
const RELEASE_S = 0.055;

/** A press moves the pedal this much at once. */
const HEAD_START_S = 0.012;

/** Road-wheel angle at full lock, radians: the range svj-sim solves and tests. */
export const STEER_LOCK = 0.55;
/** About one second from centre to lock. */
const STEER_RATE = 5;

export class Driver {
  /** Where the foot is now, 0..1. */
  throttle = 0;
  /** Everything that presses the pedal, and how far. */
  private readonly presses = new Map<string, { level: number; direct: boolean }>();
  /** Everything that turns the wheel: 1 left, -1 right. */
  private readonly turns = new Map<string, number>();
  private readonly wheel = new Spring(STEER_RATE);

  constructor(private readonly shared: SharedState) {}

  /** `direct`: the source places the pedal itself, like a finger sliding on it. */
  press(source: string, level = 1, direct = false): void {
    this.presses.set(source, { level, direct });
    // Heard with the next block of sound instead of after the next frame.
    this.pushPedal(HEAD_START_S);
  }
  turn(source: string, side: 1 | -1): void { this.turns.set(source, side); }

  release(source: string): void {
    this.presses.delete(source);
    this.turns.delete(source);
  }

  /** Let go of everything; the pedal is up at once, because a hidden tab draws no more frames. */
  releaseAll(): void {
    this.presses.clear();
    this.turns.clear();
    this.throttle = 0;
    this.shared.setControl('throttle', 0);
  }

  private pushPedal(dt: number): void {
    let goal = 0;
    let time = PRESS_S;
    for (const { level, direct } of this.presses.values()) {
      goal = Math.max(goal, level);
      if (direct) time = FOLLOW_S;
    }
    if (goal === 0) time = RELEASE_S;
    if (this.throttle !== goal) {
      const next = this.throttle + (goal - this.throttle) * (1 - Math.exp(-dt / time));
      this.throttle = Math.abs(goal - next) < 0.004 ? goal : next;
      this.shared.setControl('throttle', this.throttle);
    }
  }

  update(dt: number): void {
    this.pushPedal(dt);
    let side = 0;
    for (const s of this.turns.values()) side += s;
    this.wheel.goal = Math.sign(side) * STEER_LOCK;
    if (this.wheel.update(dt)) this.shared.setControl('steer', this.wheel.value);
  }
}
