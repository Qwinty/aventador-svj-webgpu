// Another paint for the car. It does not switch: a front of wet lacquer runs over the body, and behind it lies the new
// paint. `repaint` in bsdf_materials.wgsl draws it. A third paint chosen meanwhile gets a front of its own behind the
// first, so nothing on the car ever jumps.
import { PAINT_FRONTS, type PaintPreset, type Repaint, type ViewSettings } from '../contracts';

const FRONT_S = 1.9;
/** With reduced motion the whole body fades at once. */
const FADE_S = 0.3;

/** Off at once, as an answer to the click, and a little slower towards the tail. More of that, and the part of the car
 *  one looks at is done in half the time. */
const travelled = (t: number): number => 1 - (1 - Math.min(1, t)) ** 1.25;

export class PaintChange {
  /** What lies on the car under all fronts. */
  private under: PaintPreset;
  /** Oldest first; `t` runs from 0 to 1. */
  private fronts: { to: PaintPreset; t: number }[] = [];
  /** Chosen while as many fronts as can be drawn were on their way. */
  private waiting: PaintPreset | null = null;

  constructor(private readonly view: Pick<ViewSettings, 'paint'>, private readonly setView: (patch: Partial<ViewSettings>) => void) {
    this.under = view.paint;
  }

  start(to: PaintPreset): void {
    if (to === this.view.paint) return;
    // Others may have set another paint at once, without a front.
    if (this.fronts.length === 0) this.under = this.view.paint;
    if (this.fronts.length < PAINT_FRONTS) {
      this.fronts.push({ to, t: 0 });
      this.waiting = null;
    } else this.waiting = to;
    this.setView({ paint: to, repaint: this.now(false) });
  }

  /** Once per frame. */
  update(dt: number, plain: boolean): void {
    if (this.fronts.length === 0) return;
    for (const front of this.fronts) front.t += dt / (plain ? FADE_S : FRONT_S);
    while (this.fronts.length > 0 && this.fronts[0].t >= 1) this.under = this.fronts.shift()!.to;
    const { waiting } = this;
    if (waiting && this.fronts.length < PAINT_FRONTS) {
      this.waiting = null;
      if (waiting !== (this.fronts.at(-1)?.to ?? this.under)) this.fronts.push({ to: waiting, t: 0 });
    }
    this.setView({ repaint: this.now(plain) });
  }

  private now(plain: boolean): Repaint | undefined {
    if (this.fronts.length === 0) return undefined;
    return { from: this.under, plain, fronts: this.fronts.map(({ to, t }) => ({ to, at: plain ? Math.min(1, t) : travelled(t) })) };
  }
}
