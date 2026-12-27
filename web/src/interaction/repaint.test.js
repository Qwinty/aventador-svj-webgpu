import { expect, test } from 'bun:test';
import { PaintChange } from './repaint';

const DT = 1 / 60;

/** What lies on the car at a point that every front reaches at `place` of its way, as shares of the paints. */
function seen(view, place) {
  let mix = { [view.repaint?.from ?? view.paint]: 1 };
  for (const { to, at } of view.repaint?.fronts ?? []) {
    const share = Math.min(1, Math.max(0, (at * 1.1 - place) / 0.1));
    mix = Object.fromEntries([...new Set([...Object.keys(mix), to])].map((p) => [p, (mix[p] ?? 0) * (1 - share) + (p === to ? share : 0)]));
  }
  return mix;
}

function run(clicks, plain = false) {
  const view = { paint: 'verde_ermes' };
  const change = new PaintChange(view, (patch) => Object.assign(view, patch));
  const places = [0, 0.3, 0.7, 1];
  let before = places.map((p) => seen(view, p));
  let jump = 0;
  let frames = 0;
  for (; frames < 1200; frames++) {
    for (const [at, paint] of clicks) if (at === frames) change.start(paint);
    change.update(DT, plain);
    const now = places.map((p) => seen(view, p));
    now.forEach((mix, i) => { for (const p of new Set([...Object.keys(mix), ...Object.keys(before[i])])) jump = Math.max(jump, Math.abs((mix[p] ?? 0) - (before[i][p] ?? 0))); });
    before = now;
    if (!view.repaint && frames > Math.max(...clicks.map(([at]) => at))) break;
  }
  return { view, jump, frames };
}

test('a change ends with the new paint and nothing left to draw', () => {
  const { view, frames } = run([[0, 'viola_pasifae']]);
  expect(view).toEqual({ paint: 'viola_pasifae', repaint: undefined });
  expect(frames * DT).toBeLessThan(2);
});

test('no click in between makes the car jump', () => {
  const step = run([[0, 'viola_pasifae']]).jump;
  const hasty = run([[0, 'viola_pasifae'], [20, 'rosso_efesto'], [26, 'verde_ermes'], [30, 'blu_nethuns'], [33, 'rosso_efesto'], [40, 'viola_pasifae']]);
  // Two fronts can be over the same point at once, which then changes a little faster. A jump would be 1.
  expect(hasty.jump).toBeLessThan(2 * step);
  expect(hasty.view.paint).toBe('viola_pasifae');
  expect(hasty.view.repaint).toBeUndefined();
});

test('the last click counts, also when it takes back a paint that was waiting', () => {
  const { view } = run([[0, 'viola_pasifae'], [2, 'rosso_efesto'], [4, 'blu_nethuns'], [6, 'verde_ermes'], [8, 'blu_nethuns']]);
  expect(view).toEqual({ paint: 'blu_nethuns', repaint: undefined });
});

test('a paint that was set at once is what the next front uncovers', () => {
  const view = { paint: 'verde_ermes' };
  const change = new PaintChange(view, (patch) => Object.assign(view, patch));
  view.paint = 'rosso_efesto';
  change.start('blu_nethuns');
  expect(view.repaint.from).toBe('rosso_efesto');
});

test('with reduced motion it is a short even fade', () => {
  const { frames } = run([[0, 'viola_pasifae']], true);
  expect(frames * DT).toBeLessThan(0.35);
});
