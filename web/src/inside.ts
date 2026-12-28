// What shows only when one looks inside: crank train, valves, gears. On most visits a quarter of all ray trees and triangles would
// be on the graphics card for nobody, so they wait in the browser's store and come when somebody is about to look.
import type { BuiltScene } from './geometry/store';
import type { PageRenderer } from './gpu';

type Source = Pick<BuiltScene, 'inside'>;
type Target = Pick<PageRenderer, 'extend' | 'bringInside'>;

export class Inside {
  /** The renderer has it: casings may turn to glass. */
  ready = false;
  private loading: Promise<void> | null = null;
  /** How many triangles came with it; null before. */
  triangles: number | null = null;

  /** `source` is null where nobody can look inside, or the renderer has its own. */
  constructor(private source: Promise<Source> | null, private readonly renderer: () => Target) {}

  /** Resolves when it is on the card. After a failure the next call tries again. */
  load(): Promise<void> {
    if (this.loading) return this.loading;
    const own = this.bring(this.renderer).then(() => { if (this.loading === own) this.ready = true; });
    own.catch(() => { if (this.loading === own) this.loading = null; });
    return (this.loading = own);
  }

  private async bring(to: () => Target): Promise<void> {
    const renderer = to();
    if (renderer.bringInside) {
      this.triangles = await renderer.bringInside();
      return;
    }
    const group = await (await this.source)?.inside();
    if (!group) return;
    // The renderer lets go of them.
    const count = group.indices.length / 3;
    await to().extend?.(group);
    this.triangles = count;
  }

  /** The graphics card has stopped, and `renderer` draws from now on. Brings it what the old one had or waited for. */
  async restart(source: Promise<Source> | null, renderer: Target): Promise<void> {
    this.source = source;
    if (!this.loading) return;
    this.ready = false;
    this.loading = this.bring(() => renderer);
    try {
      await this.loading;
      this.ready = true;
    } catch (error) {
      // The casings close again (`awaitsInside` in controls.ts).
      console.error(error);
      this.loading = null;
    }
  }
}
