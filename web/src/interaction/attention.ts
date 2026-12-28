// Which part of the car the visitor is dealing with. Its button shows, and stays long enough to be reached. No DOM here.

/** The cursor may cross a gap between the part and its button. */
const LINGER_S = 0.5;
/** After a press the button waits for the part to arrive and then this long, now offering the way back. */
const AFTER_PRESS_S = 1.6;
/** A tap has no cursor that could leave. */
const AFTER_TAP_S = 8;

export class Attention<T extends string> {
  /** The part whose button shows. */
  target: T | null = null;
  /** Part under the cursor. */
  over: T | null = null;
  /** Part whose button is under the cursor. */
  held: T | null = null;
  /** Part whose button has the keyboard. */
  focused: T | null = null;
  private left = 0;
  private pressed = false;

  /** Pointed at right now, not just remembered. */
  get direct(): T | null { return this.held ?? (this.pressed && this.over !== this.target ? null : this.over) ?? this.focused; }

  /** The part pressed last, for as long as it waits to be taken back. */
  get returning(): T | null { return this.pressed ? this.target : null; }

  tap(target: T | null): void {
    this.pressed = false;
    this.target = target;
    this.left = target ? AFTER_TAP_S : 0;
  }

  /** Its button was pressed: when the part has moved away, what comes to light under the cursor does not count yet. */
  press(target: T): void {
    this.target = target;
    this.pressed = true;
    this.left = AFTER_PRESS_S;
  }

  /** The cursor went on to something else after a press: what is under it counts again. */
  movedOn(): void { this.pressed = false; }

  drop(): void {
    this.over = null;
    this.tap(null);
  }

  /** Whether anything changed. */
  update(dt: number, moving: (target: T) => boolean): boolean {
    const before = this.target;
    const { direct } = this;
    if (direct) {
      if (direct !== before) this.pressed = false;
      this.target = direct;
      this.left = Math.max(this.left, LINGER_S);
    } else if (this.target && !(this.pressed && moving(this.target))) {
      this.left -= dt;
      if (this.left <= 0) {
        this.target = null;
        this.pressed = false;
      }
    }
    return this.target !== before;
  }
}
