import { expect, test } from 'bun:test';
import { cameraFrame, openingOf } from './math';

// 36 mm of sensor behind this field of view: 50 mm, focused far away.
const camera = cameraFrame({ eye: [0, 1, 4], target: [0, 1, 0], up: [0, 1, 0], fovYDeg: (Math.atan(10.125 / 50) * 360) / Math.PI }, 1920, 1080);

test('a 50 mm lens at f/2 opens 25 mm wide', () => {
  const [radius, focus] = openingOf({ fNumber: 2, focus: 1e9 }, camera);
  expect(radius * 2).toBeCloseTo(0.025, 6);
  expect(focus).toBe(1e9);
});

test('a point beside the middle is sharp in its plane, not at its distance', () => {
  expect(openingOf({ fNumber: 2, focus: [3, 2, 1] }, camera)[1]).toBeCloseTo(3, 9);
});

test('without a lens there is no opening', () => {
  expect(openingOf(undefined, camera)).toEqual([0, 0]);
});
