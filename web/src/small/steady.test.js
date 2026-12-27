import { expect, test } from 'bun:test';
import { cameraFrame } from '../gpu/math';
import { Steady } from './steady';

const camera = cameraFrame({ eye: [5, 1, 5], target: [0, 0.4, 0], up: [0, 1, 0], fovYDeg: 24 }, 1580, 542);
const frame = (steady, words = [1, 2], restless = false) => steady.begin(camera, [new Float32Array(words)], restless, 1580, 542, 1 / 0.6);

test('a picture rests only while nothing it depends on changes', () => {
  const steady = new Steady();
  const after = (...how) => { frame(steady, ...how); return steady.still; };
  expect([after(), after(), after()]).toEqual([0, 1, 2]);
  expect([after([1, 3]), after([1, 3])]).toEqual([0, 1]);
  expect([after([1, 3], true), after([1, 3])]).toEqual([0, 1]);
});

test('nothing is taken from before a cut, and a picture at rest gets finished', () => {
  const steady = new Steady();
  const keeps = () => frame(steady).past[16];
  expect(keeps()).toBe(0);
  expect(keeps()).toBeGreaterThan(0);
  steady.forget();
  expect(keeps()).toBe(0);
  for (let i = 0; i < 200; i++) frame(steady);
  expect(steady.adds).toBe(false);
});

test('every quarter of the pixel gets its share of the frames at rest', () => {
  const steady = new Steady();
  const quarters = [0, 0, 0, 0];
  for (let i = 0; i < 64; i++) {
    const [x, y] = frame(steady).jitter;
    quarters[(x < 0 ? 0 : 1) + (y < 0 ? 0 : 2)]++;
  }
  for (const n of quarters) expect(Math.abs(n - 16)).toBeLessThanOrEqual(2);
});

test('while only light grows the last picture counts more, until the camera moves', () => {
  const steady = new Steady();
  const moved = cameraFrame({ eye: [5, 1, 5.1], target: [0, 0.4, 0], up: [0, 1, 0], fovYDeg: 24 }, 1580, 542);
  const keeps = (view, level, lightOnly) => steady.begin(view, [new Float32Array([level])], false, 1580, 542, 1 / 0.6, lightOnly).past[16];
  keeps(camera, 0, true);
  const calm = keeps(camera, 1, true);
  expect(calm).toBeGreaterThan(keeps(camera, 2, false));
  expect(keeps(moved, 3, true)).toBe(keeps(moved, 4, false));
});
