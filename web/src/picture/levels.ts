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

/** What a frame is made of. Cards differ in what they are slow at: an integrated one at pixels, less so at rays. */
export const PARTS = ['base', 'floor', 'rays'] as const;
export type Part = (typeof PARTS)[number];
/** How slow a card is at each part against how slow it is altogether. */
export type Shape = Readonly<Record<Part, number>>;
export const EVEN: Shape = { base: 1, floor: 1, rays: 1 };

/** What each setting adds: [fixed, per million pixels], ms on the same card. Measured 2026-12-28 in 36 mixes, their sum is right
 * to 4 %; on a Radeon 780M and a Vega, with the shape of each, to 14 % (docs/areas/picture.md). */
const ADDS = {
  base: ['base', 2, 1.95], edges: ['base', 0.27, 0.55], floor: ['floor', 1.6, 0.5], rays: ['rays', 2.15, 0.78],
  soft: ['rays', 1.45, 0.3], full: ['rays', 0.73, 0.07],
} as const satisfies Record<string, readonly [Part, number, number]>;
const SCREEN = 0.3;
const DEAREST = 1.35;
function costOf({ shadows, reflections, floor, edges }: Knobs, shape: Shape): CostOf {
  const has = { base: true, edges: edges === 'on', floor: floor === 'on', rays: shadows === 'full', soft: reflections !== 'off', full: reflections === 'full' };
  const cost = { fixed: 0, inner: 0, screen: SCREEN * shape.base, dearest: DEAREST };
  for (const [name, [part, fixed, inner]] of Object.entries(ADDS)) {
    if (!has[name as keyof typeof ADDS]) continue;
    cost.fixed += fixed * shape[part];
    cost.inner += inner * shape[part];
  }
  return cost;
}

/** The passes of the renderer by part; all others are `base`. */
const PASSES: Readonly<Record<Exclude<Part, 'base'>, readonly string[]>> = {
  floor: ['find floor', 'mirror visibility', 'mirror glass', 'mirror plan', 'mirror shading', 'mirror shrink'],
  // Shadows and reflections in one: during the entrance the second are cheaper than later, the first dearer, their sum is right.
  rays: ['shadow plan', 'shadows', 'shadow fill', 'shadow fill plan', 'thin shadows', 'mirror shadows', 'shadow blur', 'remember shadows', 'probes', 'probe hits', 'mirror rays', 'ray hits', 'soften mirror image', 'paint light', 'nearest pane', 'glass sight'],
};
/** What they take with the settings of Medium, the ones a card is measured with: as in `ADDS`. */
const MEASURED: Readonly<Record<Part, readonly [number, number]>> = { base: [3.3, 1.93], floor: [1.44, 0.437], rays: [3.48, 1.77] };
/** Until the better ray trees are there frames take so many times as long. */
export const PLAIN_TREES = 1.18;
/** No card is further from the others than this: beyond it something else went on. */
const ODDEST = 2.5;

/** From the milliseconds of each pass of frames with the settings of Medium, `million` pixels in each. */
export function shapeOf(passes: Readonly<Record<string, number>>, million: number): Shape {
  const took: Record<Part, number> = { base: 0, floor: 0, rays: 0 };
  for (const [label, ms] of Object.entries(passes)) took[PARTS.find((part) => part !== 'base' && PASSES[part].includes(label)) ?? 'base'] += ms;
  const slow = PARTS.map((part) => {
    const [fixed, inner] = MEASURED[part];
    return { part, ms: took[part], usual: fixed + inner * million };
  });
  const all = slow.reduce((sum, s) => sum + s.ms, 0) / slow.reduce((sum, s) => sum + s.usual, 0);
  if (!(all > 0)) return EVEN;
  return Object.fromEntries(slow.map(({ part, ms, usual }) => [part, Math.min(ODDEST, Math.max(1 / ODDEST, ms / usual / all))])) as unknown as Shape;
}

/** Settings that Auto may choose, at any resolution. */
export interface Mix { knobs: Knobs; cost: CostOf; /** What is missing against High at full size: 0 nothing, see `ADDS_UP`. */ loss: number }
/** How far the picture in motion lies from the best one without a setting: mean difference at the front and at the engine,
 * weighed by eye. The car in the floor is what the whole look rests on: only the visitor turns it off. */
const ADDS_UP = { softShadows: 1.15, noReflections: 0.95, softReflections: 0.12, plainEdges: 0.3 };
/** The same for a picture with fewer pixels. On a large screen each of them is smaller. */
export const coarseness = (scale: number, pixels: number): number => 0.9 * (1 / (scale * (pixels / (1920 * 1080)) ** 0.25) - 1);

/** Every mix by name. Those that are a level go by its name. */
function mixesFor(shape: Shape): Record<string, Mix> {
  const mixes: Record<string, Mix> = {};
  const add = (knobs: Knobs) => {
    const { shadows, reflections, edges } = knobs;
    const level = (['low', 'medium', 'high'] as const).find((l) => (['shadows', 'reflections', 'edges'] as const).every((k) => LEVELS[l].knobs[k] === knobs[k]));
    const loss = (shadows === 'soft' ? ADDS_UP.softShadows : 0) + { off: ADDS_UP.noReflections, soft: ADDS_UP.softReflections, full: 0 }[reflections]
      + (edges === 'off' ? ADDS_UP.plainEdges : 0);
    mixes[level ?? `${shadows} shadows, ${reflections} reflections, edges ${edges}`] = { knobs, cost: costOf(knobs, shape), loss };
  };
  // Whoever has to do without shadow rays does not get a path tracer either.
  for (const [shadows, stills] of [['soft', 'off'], ['full', 'on']] as const) {
    for (const reflections of ['off', 'soft', 'full'] as const) for (const edges of ['off', 'on'] as const) add({ ...HIGH, shadows, reflections, edges, stills });
  }
  mixes.ultra = { ...mixes.high, knobs: LEVELS.ultra.knobs };
  return mixes;
}

/** What Auto and the panel know of a renderer. The one for phones: small.ts. */
export interface Tables {
  /** What a visitor can set by hand, in the order of the panel. */
  knobs: readonly (keyof Knobs)[];
  levels: Readonly<Record<Level, LevelOf>>;
  scales: readonly number[];
  mixes: Readonly<Record<string, Mix>>;
  /** After the graphics card has failed: nothing dearer than this. */
  most?: { mix: string; scale: number };
  /** For a renderer whose levels are only sizes: down to this scale it goes for the wanted frame rate, further down only for
   * `least`. Null: finer than High for the wanted rate, everything else for `least`. */
  enough: number | null;
  /** The frame rate below which the picture goes instead of frames. */
  least: number;
  leaving?: number;
  /** How many times as much as at the entrance a frame takes at places nobody has been to yet, where that is more than `dearest`. */
  dear?: Partial<Record<Place, number>>;
  /** Before anything was measured; null: from the first test of the card. */
  slowness: number | null;
  /** The card lowers its clock when it has time left, so that frames take as long as they may: see `inTime`. */
  clocked: boolean;
  /** The light picture of a computer that is too slow for the big renderer: the levels above Low are drawn by that one. */
  isLight?: true;
}
/** On a computer the most beautiful picture that keeps some 40 frames comes first; more pixels than the screen has only where 60 hold
 * (Maxim, 2026-12-28). */
export const COMPUTER_FPS = 40;
/** The big renderer on a card of this shape. */
export const bigFor = (shape: Shape): Tables => ({
  knobs: Object.keys(KNOBS) as (keyof Knobs)[], levels: LEVELS, scales: SCALES, mixes: mixesFor(shape), enough: null, least: COMPUTER_FPS, slowness: null, clocked: false,
});
export const BIG: Tables = bigFor(EVEN);
