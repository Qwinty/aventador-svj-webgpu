// Which renderer this device gets. Part of the page itself, so it stays tiny: the small renderer is loaded only when chosen.

import type { BuildGroupName } from '../generated/abi';
import { isTooSlow } from '../picture/auto';
import type { Mode } from '../picture/settings';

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
/** What the test of a card has shown. */
const TESTED = 'svj.tested';
/** Whether an earlier visit has found a graphics card here. */
export const metBefore = (store: Pick<Storage, 'getItem'> | null): boolean => (store?.getItem(KEPT) ?? null) !== null;

type Which = 'big' | 'small';
export interface Page {
  /** Asks for the graphics card. That alone holds up the page for some 30 ms. */
  ask(): Promise<GPUAdapter | null>;
  /** How long it takes for a small task, ms (`probe.ts`): with a card of its own, beside whatever else goes on. Null: whoever takes
   *  pictures wants the big one however slow it is. */
  test: (() => Promise<number>) | null;
  /** Null where nothing can be kept. */
  store: Pick<Storage, 'getItem' | 'setItem'> | null;
  /** Nothing but fingers to point with. */
  touched: boolean;
  /** What the visitor has set. */
  mode: Mode;
  /** Of the page: another one tests anew. */
  build: string;
  /** Starts the page anew. */
  restart(): void;
}
export interface Chosen {
  small: boolean;
  /** Call it once, when all that needs no card is on its way. Stays open if the guess was wrong: the page is about to start anew,
   *  and nothing may complain meanwhile. */
  card(): Promise<GPUAdapter | null>;
  /** What the test has shown, null if there was none. Known only after `card`. */
  tested(): Promise<number | null>;
  /** The big renderer could draw here too, only too slowly. Known only after `card`. */
  readonly light: boolean;
  /** Whether this setting is for the other renderer: it is what the page gets when it starts anew. */
  leaves(mode: Mode): boolean;
}

/** `?renderer=small` or `big` decides. Else the graphics card does, on a phone as on a computer: by what it can do and how fast it does it,
 *  never by its name. Its answer takes a third of a second and the test of a new one half a second, in which a strong computer could have
 *  begun to build the car: so it gets what the last visit got, or the big one the first time, and the page starts anew if that turns out to
 *  be wrong. Something that is only touched is asked first. Without a card the big renderer says what is wrong.
 *  On a computer that is too slow for the big one a visitor gets it all the same by choosing a level above Low. */
export async function chooseRenderer(query: URLSearchParams, { ask, test, store, touched, mode: atStart, build, restart }: Page): Promise<Chosen> {
  const asked = query.get('renderer');
  const kept = store?.getItem(KEPT);
  let found: GPUAdapter | null = null;
  let ms: number | null = null;
  let testing: Promise<number | null> = Promise.resolve(null);
  /** Whether the next start will know. */
  const keep = (key: string, value: string): boolean => {
    try { if (store?.getItem(key) !== value) store?.setItem(key, value); } catch { /* full: asked again next time */ }
    return store?.getItem(key) === value;
  };
  const nameOf = ({ info }: GPUAdapter) => `${build} ${info.vendor} ${info.architecture} ${info.device} ${info.description}`;
  const begin = async (card: GPUAdapter): Promise<number | null> => {
    const [name, before] = (store?.getItem(TESTED) ?? '').split('\n');
    ms = name === nameOf(card) && Number(before) > 0 ? Number(before) : null;
    if (ms !== null || !test) return ms;
    try {
      ms = await test();
      keep(TESTED, `${nameOf(card)}\n${ms}`);
    } catch (error) { console.warn('The graphics card could not be tested', error); }
    return ms;
  };
  const rightFor = (mode: Mode): Which => {
    if (!found || !canTrace(found)) return found ? 'small' : 'big';
    if (ms === null || !isTooSlow(ms)) return 'big';
    if (touched || mode === 'auto' || mode === 'low') return 'small';
    // Single settings are those of the renderer they were made with.
    return mode === 'custom' && store?.getItem(KEPT) === 'small' ? 'small' : 'big';
  };
  const chosen = (small: boolean, card: Chosen['card']): Chosen => ({
    small, card,
    tested: () => testing,
    get light() { return small && !touched && !asked && found !== null && canTrace(found); },
    leaves: (mode) => !asked && !touched && ms !== null && (rightFor(mode) === 'small') !== small && keep(KEPT, rightFor(mode)),
  });
  const meet = async () => {
    found = await ask();
    if (found && canTrace(found)) testing = begin(found);
    return found;
  };
  if (asked) return chosen(asked === 'small', asked === 'small' ? ask : meet);

  const guess: Which | null = kept === 'big' || kept === 'small' ? kept : touched || !store ? null : 'big';
  if (guess === null) {
    const card = await meet();
    await testing;
    const right = rightFor(atStart);
    if (card) keep(KEPT, right);
    return chosen(right === 'small', () => Promise.resolve(card));
  }
  return chosen(guess === 'small', async () => {
    const card = await meet();
    if (!card) return card;
    /** A page that cannot remember it would start anew for ever. */
    const isWrong = () => {
      const right = rightFor(atStart);
      return keep(KEPT, right) && right !== guess;
    };
    if (ms === null && test && canTrace(card)) {
      // Nobody waits for the test: the few it is bad news for lose half a second, once.
      void testing.then(() => { if (isWrong()) restart(); });
      return card;
    }
    if (!isWrong()) return card;
    restart();
    return new Promise<never>(() => {});
  });
}
