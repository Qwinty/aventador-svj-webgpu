import { expect, test } from 'bun:test';
import { cameraFrame } from '../gpu/math';
import { Focus, Sight, sights } from './focus';

const ASPECT = 16 / 9;
const points = sights(ASPECT);
const camera = (fovYDeg) => ({ eye: [0, 0, 0], target: [0, 0, 1], up: [0, 1, 0], fovYDeg });
const frame = (fov) => cameraFrame(camera(fov), 1920, 1080);
/** Things at a distance that depends on where in the picture they are; null: no car there. */
const sight = (fov, at) => new Sight(frame(fov), points, points.map(([x, y]) => at(x, y) ?? 0));
/** The subject in the middle, with something far behind it on both sides. */
const deep = (near, far = near * 2) => (x) => (Math.abs(x - 0.5) > 0.2 ? far : near);
const fNumber = (s) => s.fNumber(s.subject);

test('the approved close-ups get their f-numbers', () => {
  expect(fNumber(sight(22, deep(0.96, 6)))).toBeCloseTo(4, 1);
  expect(fNumber(sight(13, deep(2.66, 9)))).toBeCloseTo(5.6, 1);
  expect(fNumber(sight(24, deep(3.7, 12)))).toBeCloseTo(2.8, 0);
  expect(fNumber(sight(47, deep(1.8, 6)))).toBeCloseTo(2.8, 0);
});

test('nothing in one plane is blurred, nor what is small in depth beside its distance', () => {
  expect(fNumber(sight(20, () => 2.7))).toBeNull();
  expect(fNumber(sight(22, (x) => 6 + 3 * x))).toBeNull();
});

test('coming nearer opens the lens little by little', () => {
  let last = 0;
  for (let d = 9; d > 1; d *= 0.98) {
    // The car keeps its depth of three metres.
    const n = fNumber(sight(22, (x) => d + 3 * Math.abs(x - 0.5)));
    const opening = n ? 1 / n : 0;
    expect(Math.abs(opening - last)).toBeLessThan(0.06);
    last = opening;
  }
  expect(last).toBeGreaterThan(0.2);
});

test('the subject is what most of the middle shows, not an edge before it or a gap', () => {
  const s = sight(24, (x, y) => (y > 0.56 ? 3 : Math.abs(x - 0.5) < 0.01 ? null : 4));
  expect(s.subject[2]).toBeCloseTo(4, 9);
  // Nothing in the middle: the nearest to it.
  expect(sight(24, (x) => (x < 0.3 ? 5 : null)).subject[2]).toBeCloseTo(5, 9);
  expect(sight(24, () => null).subject).toBeNull();
});

test('the keyboard goes to the next thing and back', () => {
  const s = sight(22, (x) => (x < 0.3 ? 3 : x > 0.7 ? 2 : 1));
  const next = (focus, way) => s.next({ fNumber: 4, focus }, way);
  expect(next(1, 1).position[2]).toBeCloseTo(2, 9);
  expect(next(2, 1).position[2]).toBeCloseTo(3, 9);
  expect(next(2, -1).position[2]).toBeCloseTo(1, 9);
  expect(next(1, -1)).toBeNull();
});

const DT = 1 / 60;
/** A page whose frames pass at once; the time of its movements is that of the clock. */
function page(world = { at: deep(1) }) {
  const focus = new Focus({
    look: (asked) => Promise.resolve(asked.map(([x, y]) => (y < 0 ? null : { part: 1, material: 1, position: [0, 0, world.at(x, y)], distance: 1 }))),
    depths: (asked) => Promise.resolve({ camera: frame(22), aheads: asked.map(([x, y]) => world.at(x, y) ?? 0) }),
  });
  const rings = [];
  focus.onSet = (spot) => rings.push(spot);
  /** `count` frames; every one of them is `more`. */
  const run = async (count, more = {}) => {
    const seen = [];
    for (let i = 0; i < count; i++) {
      focus.update({ on: true, camera: camera(22), aspect: ASPECT, dt: DT, moved: performance.now(), plain: false, ...more });
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
      seen.push(focus.lens);
    }
    return seen;
  };
  return { focus, rings, run };
}
const later = (ms) => new Promise((resolve) => { setTimeout(resolve, ms); });

test('it opens slowly on what lies in the middle, then stays the same to the last bit', async () => {
  const { focus, rings, run } = page();
  const seen = await run(150);
  const openings = seen.map((lens) => (lens ? 1 / lens.fNumber : 0));
  expect(openings[0]).toBe(0);
  for (let i = 1; i < openings.length; i++) {
    expect(openings[i]).toBeGreaterThanOrEqual(openings[i - 1]);
    expect(openings[i] - openings[i - 1]).toBeLessThan(0.012);
  }
  expect(focus.lens.focus).toBeCloseTo(1, 9);
  expect(seen.at(-1)).toEqual(seen.at(-2));
  expect(rings).toEqual([]);
});

test('a click pulls the focus over within half a second, and a movement gives it back', async () => {
  const { focus, rings, run } = page();
  await run(150);
  const { fNumber } = focus.lens;
  await focus.at([0.1, 0.5]);
  expect(rings).toEqual([[0.1, 0.5]]);
  const way = (await run(30, { moved: 0 })).map((lens) => lens.focus);
  expect(way[0]).toBeLessThan(1.1);
  expect(way.at(-1)).toBeCloseTo(2, 1);
  expect(way.every((x, i) => i === 0 || x >= way[i - 1])).toBe(true);
  // Beside the car.
  await focus.at([0.1, -1]);
  await run(60, { moved: 0 });
  expect(focus.lens).toEqual({ fNumber, focus: 2 });
  await run(150, { moved: performance.now() + 3000 });
  expect(rings).toEqual([[0.1, 0.5], null]);
  expect(focus.lens.focus).toBeCloseTo(1, 9);
});

test('things that take turns in the middle do not move the focus, one that stays does', async () => {
  const world = { at: deep(1) };
  const { focus, run } = page(world);
  await run(150);
  for (let i = 0; i < 40; i++) {
    world.at = deep(i % 2 ? 1 : 1.5);
    await run(1);
    expect(focus.lens.focus).toBeCloseTo(1, 9);
  }
  world.at = deep(1.5);
  await run(2);
  await later(130);
  await run(150);
  expect(focus.lens.focus).toBeCloseTo(1.5, 9);
});

test('no slow change with less motion, and nothing at all when it is off', async () => {
  const { focus, run } = page();
  await run(3, { plain: true });
  expect(focus.lens.focus).toBeCloseTo(1, 9);
  const { fNumber } = focus.lens;
  await run(1, { plain: true });
  expect(focus.lens.fNumber).toBe(fNumber);
  await run(1, { on: false });
  expect(focus.lens).toBeUndefined();
});

test('what the page shows is sharp with its own opening; after it the lens is as before', async () => {
  const { focus, run } = page();
  await run(120);
  const before = focus.lens;
  const hold = { position: [0, 0, 0.7], fNumber: 8 };
  const [first] = await run(1, { hold });
  expect(first.focus).toBeGreaterThan(0.9);
  await run(150, { hold });
  expect(focus.lens.fNumber).toBeCloseTo(8, 6);
  expect(focus.lens.focus).toBeCloseTo(0.7, 6);
  await run(150);
  expect(focus.lens).toEqual(before);
});
