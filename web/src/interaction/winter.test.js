import { expect, test } from 'bun:test';
import { COMES_S, hallIn, inSeason, landing, LEAVES_S, winterAt, WinterChange } from './winter';

const DT = 1 / 60;

/** `clicks`: [frame, on]. Everything a renderer would get, frame by frame. */
async function run(clicks, { plain = false, frames = 900, opens = false } = {}) {
  const view = {};
  let named = 0;
  const change = new WinterChange(view, (patch) => { named++; Object.assign(view, patch); }, async (progress) => { progress(0.5); }, () => [1, 2]);
  const seen = [];
  for (let i = 0; i < frames; i++) {
    for (const [at, on] of clicks) if (at === i) await change.want(on, opens);
    named = 0;
    change.update(DT, plain);
    seen.push({ winter: view.winter && { ...view.winter }, hall: view.hall, named: named > 0, moving: change.moving });
  }
  return { seen, view, change };
}
const lasts = (seen) => seen.filter((s) => s.moving).length * DT;

test('it comes in five seconds, all of it, and the light is back', async () => {
  const { seen, view } = await run([[0, true]]);
  expect(Math.abs(lasts(seen) - COMES_S)).toBeLessThan(0.05);
  expect(view.hall).toBeUndefined();
  expect(view.winter).toMatchObject({ ice: 1, tree: 1, bulbs: 1, snow: 1, studs: 1, star: -1, land: [1, 2] });
});

test('it leaves twice as fast and nothing is left', async () => {
  const { seen, view } = await run([[0, true], [400, false]]);
  expect(Math.abs(lasts(seen.slice(400)) - LEAVES_S)).toBeLessThan(0.05);
  expect(view.winter).toBeUndefined();
  expect(view.hall).toBeUndefined();
});

test('no moment of it jumps, wherever one turns round', async () => {
  const step = (a, b) => Math.max(...['ice', 'tree', 'bulbs', 'snow'].map((k) => Math.abs((a.winter?.[k] ?? 0) - (b.winter?.[k] ?? 0))),
    ...(a.hall ?? hallIn(1)).map((gain, k) => Math.abs(gain - (b.hall ?? hallIn(1))[k])));
  for (const back of [20, 70, 100, 170, 230, 290]) {
    const { seen } = await run([[0, true], [back, false], [back + 25, true], [back + 40, false]]);
    for (let i = 1; i < seen.length; i++) expect(step(seen[i - 1], seen[i])).toBeLessThan(0.075);
  }
});

test('the tyres change while it is darkest, before that only the flake is there', () => {
  const darkest = Math.min(...Array.from({ length: 100 }, (_, i) => winterAt((i / 100) * COMES_S).light));
  for (let t = 0; t < COMES_S; t += 0.01) {
    const { amounts, light } = winterAt(t);
    if (amounts.studs > 0 && amounts.studs < 1) expect(light).toBeLessThan(darkest + 0.01);
    if (t < 1) expect(amounts).toMatchObject({ ice: 0, tree: 0, bulbs: 0, snow: 0, studs: 0 });
    if (t > 0.12 && t < 1) expect(amounts.star).toBeGreaterThan(0);
  }
});

test('at rest the snow falls on without the picture being named as changed', async () => {
  const { seen } = await run([[0, true]]);
  const [a, b] = seen.slice(-2);
  expect(b.named).toBe(false);
  expect(b.winter.clock).toBeGreaterThan(a.winter.clock);
});

test('with reduced motion it changes in the dark, quickly, and the snow hangs still', async () => {
  const { seen } = await run([[0, true]], { plain: true });
  expect(lasts(seen)).toBeLessThan(0.7);
  const first = seen.findIndex((s) => s.winter);
  expect(seen[first].winter).toMatchObject({ ice: 1, tree: 1 });
  expect(seen[first].hall).toEqual(hallIn(0));
  expect(seen.at(-1).winter).toEqual(seen.at(-50).winter);
});

test('who opens the page in winter does not wait five seconds, and has the long way back', async () => {
  const { seen } = await run([[0, true], [300, false]], { opens: true });
  expect(lasts(seen.slice(0, 300))).toBeLessThan(1.1);
  expect(Math.abs(lasts(seen.slice(300)) - LEAVES_S)).toBeLessThan(0.05);
});

test('it waits for the light of the entrance', async () => {
  const view = { hall: [0.5] };
  const change = new WinterChange(view, (patch) => Object.assign(view, patch), async () => {}, () => [1, 2]);
  await change.want(true);
  change.update(DT, false);
  expect(view).toEqual({ hall: [0.5] });
  view.hall = undefined;
  change.update(DT, false);
  expect(view.winter).toBeDefined();
});

test('what cannot be made is not wanted any more', async () => {
  const change = new WinterChange({}, () => {}, () => Promise.reject(new Error('no')), () => [1, 2]);
  await expect(change.want(true)).rejects.toThrow('no');
  expect(change).toMatchObject({ on: false, making: null });
});

test('the flake lands before the car, beside the front wheel, where one sees it', () => {
  const at = (eye) => landing({ eye, target: [0, 0.4, 0], up: [0, 1, 0], fovYDeg: 32 }, 16 / 9);
  expect(at([5.6, 1.45, 6.1])).toEqual([1.4, 2.75]);
  expect(at([-5.6, 1.45, 6.1])).toEqual([-1.4, 2.75]);
  expect(at([4, 1.4, -7])[1]).toBeLessThan(0);
});

test('the season by the clock of the visitor', () => {
  for (const day of ['2026-12-01T00:00', '2026-12-31T23:59', '2027-01-10T23:59']) expect(inSeason(new Date(day))).toBe(true);
  for (const day of ['2026-11-30T23:59', '2027-01-11T00:00', '2027-07-01T12:00']) expect(inSeason(new Date(day))).toBe(false);
});
