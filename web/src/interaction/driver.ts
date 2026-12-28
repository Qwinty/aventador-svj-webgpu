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

/** With gas and brake together the left foot holds the engine at its revs instead of stalling it: from here on it presses, and at the
 *  second with all its might. */
const HOLDS_RPM = [4500, 7000] as const;
/** The right foot is on the gas from this much on. */
const ON_GAS = 0.2;

/** Road-wheel angle at full lock, radians: the range svj-sim solves and tests. */
export const STEER_LOCK = 0.55;
/** About one second from centre to lock. */
const STEER_RATE = 5;

export class Driver {
  /** Where the foot is now, 0..1. */
  throttle = 0;
  /** And the left one, on the brake. */
  brake = 0;
  /** Everything that presses the pedal, and how far. */
  private readonly presses = new Map<string, { level: number; direct: boolean }>();
  private readonly brakes = new Map<string, number>();
  /** Everything that turns the wheel: 1 left, -1 right. */
  private readonly turns = new Map<string, number>();
  private readonly wheel = new Spring(STEER_RATE);
  /** The furthest the control unit follows the right foot: less while the engine is too hot. */
  private power = 1;
  /** The lift holds the brake, and no foot changes that. */
  private held = false;

  constructor(private readonly shared: SharedState) {}

  /** `direct`: the source places the pedal itself, like a finger sliding on it. */
  press(source: string, level = 1, direct = false): void {
    this.presses.set(source, { level, direct });
    // Heard with the next block of sound instead of after the next frame.
    this.pushPedal(HEAD_START_S);
  }
  pressBrake(source: string, level = 1): void { this.brakes.set(source, level); }
  turn(source: string, side: 1 | -1): void { this.turns.set(source, side); }

  release(source: string): void {
    this.presses.delete(source);
    this.brakes.delete(source);
    this.turns.delete(source);
  }

  /** Let go of everything; the pedals are up at once, because a hidden tab draws no more frames. */
  releaseAll(): void {
    this.presses.clear();
    this.brakes.clear();
    this.turns.clear();
    this.throttle = 0;
    this.shared.setControl('throttle', 0);
    this.brake = 0;
    if (!this.held) this.shared.setControl('brake', 0);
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
    }
    const taken = Math.fround(Math.min(this.throttle, this.power));
    if (this.shared.getControl('throttle') !== taken) this.shared.setControl('throttle', taken);
  }

  /** `grip`: what hot discs have left of the pedal's force. */
  private pushBrake(dt: number, grip: number): void {
    const { shared } = this;
    let goal = Math.max(0, ...this.brakes.values());
    if (goal > 0 && this.throttle > ON_GAS && shared.snapshot('gear') !== 0) {
      const [from, to] = HOLDS_RPM;
      goal *= Math.min(1, Math.max(0, (shared.snapshot('rpm') - from) / (to - from)));
    }
    const next = this.brake + (goal - this.brake) * (1 - Math.exp(-dt / PRESS_S));
    this.brake = Math.abs(goal - next) < 0.004 ? goal : next;
    if (shared.getControl('brake') !== Math.fround(this.brake * grip)) shared.setControl('brake', this.brake * grip);
  }

  /** The page has to name all of them, or hot brakes and a hot engine would do nothing; tests may leave them out. */
  update(dt: number, grip: number, held: boolean, power: number): void;
  update(dt: number, grip = 1, held = false, power = 1): void {
    this.held = held;
    this.power = power;
    this.pushPedal(dt);
    if (!held) this.pushBrake(dt, grip);
    let side = 0;
    for (const s of this.turns.values()) side += s;
    this.wheel.goal = Math.sign(side) * STEER_LOCK;
    if (this.wheel.update(dt)) this.shared.setControl('steer', this.wheel.value);
  }
}
