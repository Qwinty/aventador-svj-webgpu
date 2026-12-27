// When to draw: on every refresh of the screen, or evenly on every second, third and so on. Knows no page.

/** The frame rates a visitor can hold the picture to. */
export const LIMITS = [24, 30, 60] as const;
export type FrameLimit = (typeof LIMITS)[number] | null;

/** A screen shows a picture only when it refreshes. 24 of them at 60 Hz would stay for two and three refreshes in turns,
 * which looks like stuttering: rather the next lower even step. A step up to 6 % above the limit passes for it (25 at 75 Hz). */
export const refreshesPerFrame = (hz: number, limit: FrameLimit): number =>
  (limit === null ? 1 : Math.max(1, Math.ceil(hz / (limit * 1.06))));

/** Refreshes to look back at. */
const WINDOW = 120;

export class Pacer {
  limit: FrameLimit = null;
  private last = 0;
  private drawn = -Infinity;
  private readonly gaps: number[] = [];

  /** Of the screen. The browser leaves out refreshes when the graphics card is behind: only gaps like the shortest count. */
  get hz(): number {
    if (this.gaps.length < 8) return 60;
    const short = this.gaps.toSorted((a, b) => a - b)[this.gaps.length >> 3];
    const single = this.gaps.filter((gap) => gap < short * 1.4);
    return (1000 * single.length) / single.reduce((sum, gap) => sum + gap, 0);
  }

  /** The frame rate at best. */
  get fps(): number { return this.hz / refreshesPerFrame(this.hz, this.limit); }

  /** Once per refresh; `now` as requestAnimationFrame gives it. Whether a frame is due. Late ones do not pile up. */
  refresh(now: number): boolean {
    const gap = now - this.last;
    this.last = now;
    if (gap > 1 && gap < 200) {
      this.gaps.push(gap);
      if (this.gaps.length > WINDOW) this.gaps.shift();
    }
    return this.limit === null || Math.round(((now - this.drawn) * this.hz) / 1000) >= refreshesPerFrame(this.hz, this.limit);
  }

  /** The frame of this refresh was drawn. */
  done(now: number): void { this.drawn = now; }
}
