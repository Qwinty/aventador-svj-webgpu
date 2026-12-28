// When the page stops asking for pictures. A finished picture of a car that stands still stays as it is, and the graphics card has
// nothing to do; after a while the page's own loop stops, too, so that the processor can sleep.

/** Longer than anything that runs on the clock of the loop without being drawn: hints, notes, the outline of a tapped part. */
export const LINGERS_MS = 12_000;

/** Whatever a visitor does, and what changes the window. */
export const STIRRERS = ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'wheel', 'keydown', 'keyup', 'click', 'input', 'change', 'focusin', 'focus', 'blur', 'resize'] as const;

export class Rest {
  private since: number | null = null;
  private asleep = false;

  /** `begin` starts the loop again. */
  constructor(private readonly begin: () => void) {}

  /** At the end of each turn of the loop. `finished`: there is nothing left to draw. Whether the loop is to stop. */
  after(now: number, finished: boolean): boolean {
    if (!finished) this.since = null;
    else this.since ??= now;
    this.asleep = this.since !== null && now - this.since > LINGERS_MS;
    return this.asleep;
  }

  /** The visitor did something, though perhaps nothing comes of it. */
  stir(): void {
    this.since = null;
    this.wake();
  }

  /** One turn of the loop and no more, unless there is something to draw: for what changes too slowly to stay awake for. */
  glance(): void {
    if (!this.asleep) return;
    this.asleep = false;
    this.begin();
  }

  /** Something may have changed. */
  wake(): void {
    if (!this.asleep) return;
    this.asleep = false;
    this.since = null;
    this.begin();
  }
}
