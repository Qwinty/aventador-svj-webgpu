// What the page does when the graphics card stops under it: a driver that restarts, a computer that wakes up, too little memory.
import type { PageRenderer } from './gpu';

/** Stands in for the renderer while there is no graphics card: draws nothing, knows nothing. */
export const ABSENT: PageRenderer = {
  adapterDescription: '',
  resize() {},
  frame() {},
  show: () => false,
  rests: false,
  stir() {},
  setQuality() {},
  complete: Promise.resolve(),
  live: false,
  improve() {},
  extend: () => new Promise(() => {}),
  prepareWinter: () => new Promise(() => {}),
  improving: false,
  baking: true,
  restart() {},
  finished: () => Promise.resolve(),
  readPixels: () => Promise.reject(new Error('There is no picture: the graphics card has stopped.')),
  pick: () => Promise.resolve(null),
  look: (points) => Promise.resolve(points.map(() => null)),
  depths: (points) => Promise.resolve({ aheads: points.map(() => 0), camera: null }),
  lensReady: false,
  stats: () => ({ gpuMs: null, allocatedBytes: 0, spp: 0 }),
};

/** Resolves once somebody looks at the page: a hidden one starts nothing, the card may have been taken away because of that. */
export const looked = (page: Document): Promise<void> => new Promise((resolve) => {
  const look = () => {
    if (page.visibilityState !== 'visible') return;
    page.removeEventListener('visibilitychange', look);
    resolve();
  };
  page.addEventListener('visibilitychange', look);
  look();
});

/** Of this tab, for the one start that the page makes by itself. */
const MARK = 'svj.lost';

/** How often the card has stopped during this visit. Once the page starts again by itself, then no more: something is wrong that
 *  another start does not cure. */
export class Losses {
  count: number;

  /** `store`: outlives a reload in the same tab. */
  constructor(private readonly store: Pick<Storage, 'getItem' | 'setItem' | 'removeItem'> | null) {
    // A visit that begins right after the page has reloaded itself is still the same one. Reloaded by hand it is another.
    this.count = this.store?.getItem(MARK) ? 1 : 0;
    this.store?.removeItem(MARK);
  }

  /** Whether the page may try again. */
  another(): boolean { return ++this.count === 1; }

  /** Starts the page from the beginning. False: it could not tell its next start that it is the second one. */
  reload(place: Pick<Location, 'reload'>): boolean {
    if (!this.store) return false;
    this.store.setItem(MARK, '1');
    place.reload();
    return true;
  }
}

/** Calls that fail because the card has stopped can do so a moment before it says that it has. */
const SAYS_SO_MS = 300;
/** `work`; but it stays open should the card stop meanwhile: `lost` tells whoever minds the card. */
export const unlessLost = <T>(work: Promise<T>, card: Promise<{ lost: Promise<void> }>): Promise<T> => work.catch((error: unknown) => new Promise<never>((_, reject) => {
  const timer = setTimeout(() => reject(error), SAYS_SO_MS);
  card.then(({ lost }) => lost).then(() => clearTimeout(timer), () => { /* that is `error` */ });
}));
/** What was asked of a card that stopped before it could answer. */
export const orNone = <T>(answer: Promise<T>, none: T): Promise<T> => answer.catch((error: unknown) => {
  // The second name when the whole graphics process of the browser has gone. A wrong call has it too, but tells `uncapturederror`.
  if (error instanceof DOMException && ['AbortError', 'OperationError'].includes(error.name)) return none;
  throw error;
});
