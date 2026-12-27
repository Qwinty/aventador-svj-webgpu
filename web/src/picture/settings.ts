// What the visitor asked for. Comes from the page's address, the browser's store and the panel; whatever comes in from
// outside is checked here and nowhere else.
import { HIGH, KNOBS, LEVELS, type Knobs, type Level } from './levels';
import { LIMITS, type FrameLimit } from './pacing';

export type Mode = 'auto' | Level | 'custom';
export interface PictureSettings {
  mode: Mode;
  /** In force only while `mode` is `custom`. */
  knobs: Knobs;
  limit: FrameLimit;
  /** Close-ups are seen through a real lens. Has a meaning only where pictures at rest are path traced. */
  lensBlur: boolean;
  /** A line with the frame rate on the page itself. */
  showFps: boolean;
}

export const DEFAULTS: PictureSettings = { mode: 'auto', knobs: HIGH, limit: null, lensBlur: true, showFps: false };

const isLevel = (v: unknown): v is Level => typeof v === 'string' && Object.hasOwn(LEVELS, v);
const isMode = (v: unknown): v is Mode => v === 'auto' || v === 'custom' || isLevel(v);

/** Every knob that is missing or has a value that is not on offer is as at High. */
function knobsFrom(raw: unknown): Knobs {
  const given = (typeof raw === 'object' && raw !== null ? raw : {}) as Record<string, unknown>;
  return Object.fromEntries(Object.entries(KNOBS).map(([name, { values }]) =>
    [name, (values as readonly unknown[]).includes(given[name]) ? given[name] : HIGH[name as keyof Knobs]])) as unknown as Knobs;
}

/** From what the store holds. */
export function settingsFrom(raw: unknown): PictureSettings {
  const given = (typeof raw === 'object' && raw !== null ? raw : {}) as Record<string, unknown>;
  return {
    mode: isMode(given.mode) ? given.mode : DEFAULTS.mode,
    knobs: knobsFrom(given.knobs),
    limit: LIMITS.find((l) => l === given.limit) ?? null,
    lensBlur: typeof given.lensBlur === 'boolean' ? given.lensBlur : DEFAULTS.lensBlur,
    showFps: given.showFps === true,
  };
}

/** `?picture=ultra&fps=24` for this visit, over what the store holds. */
export function withAddress(settings: PictureSettings, query: URLSearchParams): PictureSettings {
  const mode = query.get('picture');
  const limit = LIMITS.find((l) => String(l) === query.get('fps'));
  return { ...settings, ...(isMode(mode) ? { mode } : {}), ...(limit ? { limit } : {}) };
}
