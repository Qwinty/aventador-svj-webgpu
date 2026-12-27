import { expect, test } from 'bun:test';
import { cameraFrame, movement, stray, travel } from './math';

const turned = (angle, x, y, z) => new Float32Array([Math.cos(angle), Math.sin(angle), 0, 0, -Math.sin(angle), Math.cos(angle), 0, 0, 0, 0, 1, 0, x, y, z, 1]);
const pair = (a, b) => new Float32Array([...a, ...b]);
const box = [[-1, 0, -2.4], [1, 1.1, 2.5]];

test('a part that rides on the body does not stray from it', () => {
  const last = pair(turned(0, 0, 0, 0), turned(0, 0, 0, 0));
  const now = pair(turned(0.0007, 0, 0.0004, 0), turned(0.0007, 0, 0.0004, 0));
  const body = movement(last, now, 0);
  expect(stray(last, now, 0, null, ...box)).toBeGreaterThan(5e-4);
  expect(stray(last, now, 16, body, ...box)).toBeLessThan(1e-6);
});

test('a door that opens while the body rocks strays from it', () => {
  const last = pair(turned(0, 0, 0, 0), turned(0.1, 0, 0, 0));
  const now = pair(turned(0.0007, 0, 0, 0), turned(0.1107, 0, 0, 0));
  expect(stray(last, now, 16, movement(last, now, 0), ...box)).toBeCloseTo(0.01 * Math.hypot(1, 1.1), 4);
});

test('points move over the picture by as many pixels as the camera turns', () => {
  const camera = (target) => cameraFrame({ eye: [0, 1, 10], target, up: [0, 1, 0], fovYDeg: 22 }, 1920, 1080);
  const [last, now] = [camera([0, 1, 0]), camera([0.02, 1, 0])];
  const behind = [0, 1, 12];
  expect(travel(last, last, [[1, 1, 0]])).toBe(0);
  expect(travel(last, now, [[0, 1, 0], behind])).toBeCloseTo(0.002 / last.pixelAngle, 2);
  expect(travel(last, now, [behind])).toBe(0);
});
