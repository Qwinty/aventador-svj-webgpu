// What the picture may cost: the levels, the knobs a visitor can turn, and the numbers the renderer gets. Data, no logic.
import type { Place } from './place';

/** For the renderer. `HIGH_QUALITY` is the picture that captures, benches and critics see: it never changes with a setting. */
export interface Quality {
  /** Inner resolution as a share of the screen's, 0.5 .. 1.5. */
  scale: number;
  /** Of the lamps: asked by rays in every frame, or known to every corner of the car (`gpu/shares.ts`). */
  shadows: 'off' | 'baked' | 'rays';
  /** The car mirrored in itself: 0 not at all, 1 with fewer shadow rays in the image, 2 all. Fewer mirror rays make the engine flicker. */
  reflections: 0 | 1 | 2;
  /** Whether the floor shows the car. */
  mirror: boolean;
  /** Surfaces shaded per pixel: up to 4 at edges, or 1, another in each frame. */
  surfaces: 1 | 4;
  /** Whether the car hides lamps from its panes. */
  glassSight: boolean;
  /** Path tracing while nothing moves. */
  stills: boolean;
  /** Small renderer: this share of `scale` while the body is on its way. */
  leaving?: number;
}

export const HIGH_QUALITY: Quality = { scale: 1, shadows: 'rays', reflections: 2, mirror: true, surfaces: 4, glassSight: true, stills: true };

/** What a visitor can set by hand: what saves time and can be seen. What was tried and left out: docs/areas/picture.md. */
export interface Knobs {
  /** Percent of the screen's pixels along each side. Above 100 everything becomes finer: edges, shadows, reflections. */
  resolution: 50 | 67 | 75 | 85 | 100 | 150;
  shadows: 'off' | 'soft' | 'full';
  reflections: 'off' | 'soft' | 'full';
  floor: 'off' | 'on';
  edges: 'off' | 'on';
  stills: 'off' | 'on';
}

type Offer<T> = { label: string; values: readonly T[]; words: readonly string[] };
/** In the order of the panel. */
export const KNOBS: { readonly [K in keyof Knobs]: Offer<Knobs[K]> } = {
  resolution: { label: 'Resolution, %', values: [50, 67, 75, 85, 100, 150], words: ['50', '67', '75', '85', '100', '150'] },
  reflections: { label: 'Reflections on the car', values: ['off', 'soft', 'full'], words: ['Off', 'Soft', 'Full'] },
  shadows: { label: 'Shadows', values: ['off', 'soft', 'full'], words: ['Off', 'Soft', 'Full'] },
  floor: { label: 'Reflection in the floor', values: ['off', 'on'], words: ['Off', 'On'] },
  edges: { label: 'Fine edges', values: ['off', 'on'], words: ['Off', 'On'] },
  stills: { label: 'Path tracing at rest', values: ['off', 'on'], words: ['Off', 'On'] },
};

export type Level = 'low' | 'medium' | 'high' | 'ultra';
export interface LevelOf {
  label: string;
  knobs: Knobs;
  /** Frames have no more pixels than this, */
  mostPixels: number;
  /** but at least this share of the screen's along each side. */
  leastScale: number;
}
/** Cheapest first. */
export const LEVELS: Readonly<Record<Level, LevelOf>> = {
  low: { label: 'Low', mostPixels: 1.17e6, leastScale: 0, knobs: { resolution: 75, shadows: 'soft', reflections: 'off', floor: 'on', edges: 'off', stills: 'off' } },
  medium: { label: 'Medium', mostPixels: 1.12e6, leastScale: 0, knobs: { resolution: 75, shadows: 'full', reflections: 'soft', floor: 'on', edges: 'on', stills: 'on' } },
  // Screens of up to 2560x1440 get every pixel of their own.
  high: { label: 'High', mostPixels: 3.7e6, leastScale: 0, knobs: { resolution: 100, shadows: 'full', reflections: 'full', floor: 'on', edges: 'on', stills: 'on' } },
  ultra: { label: 'Ultra', mostPixels: 4.7e6, leastScale: 1, knobs: { resolution: 150, shadows: 'full', reflections: 'full', floor: 'on', edges: 'on', stills: 'on' } },
};

export const HIGH = LEVELS.high.knobs;

export const qualityOf = (k: Knobs): Quality => ({
  scale: k.resolution / 100,
  shadows: ({ off: 'off', soft: 'baked', full: 'rays' } as const)[k.shadows],
  reflections: { off: 0, soft: 1, full: 2 }[k.reflections] as Quality['reflections'],
  mirror: k.floor === 'on',
  surfaces: k.edges === 'on' ? 4 : 1,
  glassSight: k.reflections === 'full',
  stills: k.stills === 'on',
});

/** Inner resolutions that Auto walks through, finest first. */
export const SCALES = [1.4, 1.3, 1.2, 1.1, 1, 0.92, 0.85, 0.77, 0.7, 0.65, 0.6, 0.55, 0.5] as const;

/** GPU time of a frame on the RTX 3060 of the laptop in the view after the entrance, ms: `fixed`, then per million pixels of
 * the frame and of the screen; `dearest`: how many times as much the cabin or the engine bay takes. */
export interface CostOf { fixed: number; inner: number; screen: number; dearest: number }
export const COST: Readonly<Record<Level, CostOf>> = {
  low: { fixed: 4.2, inner: 2.5, screen: 0.4, dearest: 1.04 },
  medium: { fixed: 5.9, inner: 5.3, screen: 0.4, dearest: 1.076 },
  high: { fixed: 7.9, inner: 4.3, screen: 0.4, dearest: 1.17 },
  ultra: { fixed: 8.9, inner: 3.9, screen: 0.4, dearest: 1.26 },
};
/** What Auto and the panel know of a renderer. The one for phones: small.ts. */
export interface Tables {
  /** What a visitor can set by hand, in the order of the panel. */
  knobs: readonly (keyof Knobs)[];
  levels: Readonly<Record<Level, LevelOf>>;
  scales: readonly number[];
  cost: Readonly<Record<Level, CostOf>>;
  /** After the graphics card has failed: nothing above this. */
  most?: { level: Level; scale: number };
  /** For a renderer whose levels are only sizes: down to this scale it goes for the wanted frame rate, further down only for
   * the least one. */
  enough: number | null;
  leaving?: number;
  /** How many times as much as at the entrance a frame takes at places nobody has been to yet, where that is more than `dearest`. */
  dear?: Partial<Record<Place, number>>;
  /** Before anything was measured; null: by the kind of card. */
  slowness: number | null;
  /** The card lowers its clock when it has time left, so that frames take as long as they may: see `inTime`. */
  clocked: boolean;
}
export const BIG: Tables = { knobs: Object.keys(KNOBS) as (keyof Knobs)[], levels: LEVELS, scales: SCALES, cost: COST, enough: null, slowness: null, clocked: false };

/** How many times as long frames take until the better ray trees are there. */
export const PLAIN_TREES = 1.18;
