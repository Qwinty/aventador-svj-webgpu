// The gear levers: paddles, the key R on the console, the page's own buttons and keys. They only ask; whether a gear goes in is for the
// engine model to say (`requests` in svj-audio/src/drivetrain.rs). No DOM here; `controls.ts` runs it.
import type { SharedState } from '../shared';

export const TOP_GEAR = 7;
export const REVERSE = -1;
/** With no shift under way for this long after it was asked, the engine model has refused. */
const ANSWERS_S = 0.3;

export const PADDLE_ENDS = 'The paddles stop at neutral. Reverse has a key of its own: R on the centre console.';
export const LEAVES_REVERSE = 'Reverse is in. For neutral press R again, or pull the right paddle.';
export const FROM_NEUTRAL = 'Reverse goes in from neutral only. Shift down to N first.';
export const tooFast = (gear: number): string => `The wheels still turn too fast for ${gear === REVERSE ? 'reverse' : `gear ${gear}`}. Wait until they slow down.`;

export class Gears {
  /** Where the presses so far lead. Null: nothing is asked for. */
  private goal: number | null = null;
  /** The next gear on the way there, asked for and not in yet. */
  private asked: number | null = null;
  private waited = 0;

  constructor(private readonly shared: SharedState) {}

  /** -1 reverse, 0 neutral. */
  get gear(): number { return this.shared.snapshot('gear'); }
  /** The gear that is in once everything asked for is done: fast presses count from there. */
  private get next(): number { return this.goal ?? this.gear; }

  /** One up or down, R to 7th. */
  shift(by: 1 | -1): void { this.lead(Math.min(TOP_GEAR, Math.max(REVERSE, this.next + by))); }

  /** Paddles know no reverse, as in the car: the right one leaves it, the left one ends at neutral. What there is to say about it. */
  pull(by: 1 | -1): string | null {
    if (by === -1 && this.next <= 0) return this.next === 0 ? PADDLE_ENDS : LEAVES_REVERSE;
    this.shift(by);
    return null;
  }

  /** The key R: in from neutral, and out again. What there is to say about it. */
  pressReverse(): string | null {
    if (this.next > 0) return FROM_NEUTRAL;
    this.lead(this.next === REVERSE ? 0 : REVERSE);
    return null;
  }

  forget(): void { [this.goal, this.asked] = [null, null]; }

  private lead(goal: number): void {
    this.goal = goal;
    this.update(0);
  }

  /** Asks for one gear after the other. What there is to say when one was refused. */
  update(dt: number): string | null {
    const { gear, shared } = this;
    if (this.asked !== null && this.asked !== gear) {
      this.waited = shared.snapshot('shift_progress') < 1 ? 0 : this.waited + dt;
      if (this.waited < ANSWERS_S) return null;
      const refused = this.goal === gear ? null : tooFast(this.asked);
      this.forget();
      return refused;
    }
    this.asked = null;
    if (this.goal === gear) this.goal = null;
    if (this.goal === null) return null;
    this.asked = gear + Math.sign(this.goal - gear);
    this.waited = 0;
    shared.bumpControl(this.asked > gear ? 'shift_up_count' : 'shift_down_count');
    return null;
  }
}
