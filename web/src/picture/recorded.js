// Machines for the replays. For tests only, never in the page.
import { slownessOf } from './auto';
import { SMALL } from './small';
import recorded from './recorded.json';
import { worldOf } from './replay';

const FULL_HD = 1920 * 1080;
/** The canvas of a OnePlus in landscape. */
const PHONE = 2632 * 907;
const laptop = Object.fromEntries(Object.entries(recorded).map(([view, runs]) => [view, runs.map(({ level: mix, ...run }) => ({ mix, ...run }))]));
const median = (list) => list.toSorted((a, b) => a - b)[list.length >> 1];

/** OnePlus Ace 2, 2026-12-25 and 12-27: the card's own milliseconds at three sizes (docs/areas/phone.md; engine and bare mechanics
 * from one size each). No frame by frame record exists, so they tremble by 8 % here; the display takes another third (`idle`). */
const ONEPLUS = { front34: [19.9, 10.6, 7.3], wheel: [24, 12.8, 8.6], doors: [20.3, 10.9, 7.5], seat: [39.5, 19.1, 11.7], engine: [66, 34, 22], bare: [55, 28, 18.5] };
const phone = Object.fromEntries(Object.entries(ONEPLUS).map(([view, list]) => [view, [1, 0.6, 0.42].map((scale, i) => ({
  mix: 'high', scale, frames: Array.from({ length: 55 }, (_, n) => [list[i] * (0.92 + 0.16 * ((n * 0.61803399) % 1)), 0]),
}))]));

/** `laptop.json`: RTX 3060 Laptop, 1920x1080, tools/auto_record.py. The others are the same frames, so many times as long. */
const entrance = laptop.front34.find((r) => r.mix === 'medium');
const slowness = slownessOf(median(entrance.frames.map(([ms]) => ms)), entrance, FULL_HD);
const times = (factor, more = {}) => {
  const world = worldOf(laptop, FULL_HD);
  return { slowness: slowness * factor, pixels: FULL_HD, world: (...of) => world(...of) * factor, ...more };
};
const phoneTimes = (factor, more = {}) => {
  const world = worldOf(phone, PHONE, SMALL);
  return { slowness: slownessOf(10.6 * factor, { mix: 'medium', scale: 0.6 }, PHONE, SMALL), pixels: PHONE, tables: SMALL, idle: 0.33, leaving: 1.62, leavingSize: SMALL.leaving, seesInside: false, world: (...of) => world(...of) * factor, ...more };
};
export const MACHINES = {
  'laptop, 60 Hz': times(1),
  'laptop, 120 Hz': times(1, { hz: 120 }),
  'faster, 0.75': times(0.75),
  'faster, 0.6': times(0.6, { hz: 120 }),
  'slower, 1.5': times(1.5),
  'slower, 3': times(3),
  'phone, 60 Hz': phoneTimes(1),
  'phone, 120 Hz': phoneTimes(1, { hz: 120 }),
  'slower phone, 1.5': phoneTimes(1.5),
};
