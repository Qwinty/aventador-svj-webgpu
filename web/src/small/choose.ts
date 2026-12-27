// Which renderer this device gets. Part of the page itself, so it stays tiny: the small renderer is loaded only when chosen.

import type { BuildGroupName } from '../generated/abi';

/** What the big renderer takes of a graphics card: it binds its whole ray tree at once (374 MB), and its work lists stand beside
 *  the ten buffers of the scene. */
const NEEDS = { maxStorageBufferBindingSize: 400e6, maxBufferSize: 400e6, maxStorageBuffersPerShaderStage: 14 } as const satisfies Partial<Record<keyof GPUSupportedLimits, number>>;

/** What the small one builds of the car. */
export const SMALL_GROUPS: BuildGroupName[] = ['wheels', 'brakes', 'body'];

/** Whether the card can trace rays through the whole car. */
export const canTrace = ({ features, limits }: Pick<GPUAdapter, 'features' | 'limits'>): boolean =>
  features.has('primitive-index') && (Object.keys(NEEDS) as (keyof typeof NEEDS)[]).every((name) => limits[name] >= NEEDS[name]);

/** What the card of the last visit got. */
const KEPT = 'svj.renderer';
/** Whether an earlier visit has found a graphics card here. */
export const metBefore = (store: Pick<Storage, 'getItem'> | null): boolean => (store?.getItem(KEPT) ?? null) !== null;

export interface Page {
  /** Asks for the graphics card. That alone holds up the page for some 30 ms. */
  ask(): Promise<GPUAdapter | null>;
  /** Null where nothing can be kept. */
  store: Pick<Storage, 'getItem' | 'setItem'> | null;
  /** Nothing but fingers to point with. */
  touched: boolean;
  /** Starts the page anew. */
  restart(): void;
}
export interface Chosen {
  small: boolean;
  /** Call it once, when all that needs no card is on its way. Stays open if the guess was wrong: the page is about to start anew,
   *  and nothing may complain meanwhile. */
  card(): Promise<GPUAdapter | null>;
}

/** `?renderer=small` or `big` decides. Else the graphics card does, on a phone as on a computer: by what it can do, never by
 *  its name. Its answer takes a third of a second, in which a strong computer could have begun to build the car: so it gets what the
 *  last visit got, or the big one the first time, and the page starts anew if that turns out to be wrong. Something that is only
 *  touched is asked first. Without a card the big renderer says what is wrong. */
export async function chooseRenderer(query: URLSearchParams, { ask, store, touched, restart }: Page): Promise<Chosen> {
  const asked = query.get('renderer');
  if (asked) return { small: asked === 'small', card: ask };
  const kept = store?.getItem(KEPT);
  /** What it is to get, and whether the next visit will know. */
  const judge = (found: GPUAdapter) => {
    const right = canTrace(found) ? 'big' : 'small';
    try { if (right !== kept) store?.setItem(KEPT, right); } catch { /* full: asked again next time */ }
    return { right, isKept: store?.getItem(KEPT) === right };
  };
  const guess = kept === 'big' || kept === 'small' ? kept : touched || !store ? null : 'big';
  if (guess === null) {
    const found = await ask();
    return { small: found !== null && judge(found).right === 'small', card: () => Promise.resolve(found) };
  }
  return {
    small: guess === 'small',
    async card() {
      const found = await ask();
      if (!found) return found;
      const { right, isKept } = judge(found);
      // A page that cannot remember it would start anew for ever.
      if (right === guess || !isKept) return found;
      restart();
      return new Promise<never>(() => {});
    },
  };
}
