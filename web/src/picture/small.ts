// What the picture may cost with the small renderer, the one for phones (src/small). It has one way to draw, so its levels are
// sizes. Yardstick, slowness 1: a OnePlus Ace 2 (Adreno 730); see docs/areas/phone.md.
import type { LevelOf, Tables } from './levels';

const level = (label: string, resolution: LevelOf['knobs']['resolution']): LevelOf => ({
  label, mostPixels: Infinity, leastScale: 0, knobs: { resolution, shadows: 'soft', reflections: 'soft', floor: 'on', edges: 'on', stills: 'off' },
});
// The card's own time in front 3/4 at sizes 1, 0.6 and 0.42 of 2632x903: 19.9, 10.5 and 7.4 ms; open doors take 1.05 times that.
// Taking the last picture along came later: 0.65 ms for a million pixels and 0.1 for the screen, at the same clock.
const cost = { fixed: 5, inner: 6.98, screen: 0, dearest: 1.05 };

export const SMALL: Tables = {
  knobs: ['resolution', 'floor'],
  levels: { low: level('Low', 50), medium: level('Medium', 67), high: level('High', 85), ultra: level('Ultra', 100) },
  scales: [1, 0.92, 0.85, 0.77, 0.7, 0.65, 0.6, 0.55, 0.5, 0.46, 0.42, 0.38, 0.35, 0.32, 0.3],
  cost: { low: cost, medium: cost, high: cost, ultra: cost },
  // Coarser than this the car looks it (Maxim on a OnePlus, 2026-12-25): rather fewer pictures, down to 30 a second.
  enough: 0.6,
  // While the body leaves two surfaces show in most pixels: 7.5 ms and 10.5 for a million. Seven tenths of 0.7 hold 60 there.
  leaving: 0.7,
  // OnePlus, 2026-12-27: 19 ms in the seat, 28 without the body and 34 over the open engine where the closed car takes 10.5.
  dear: { 'shut, near': 1.25, seat: 2, 'deck, far': 2.4, 'deck, near': 3.4, 'bare, far': 2.8, 'bare, near': 2.8 },
  slowness: 1.3,
  clocked: true,
};
