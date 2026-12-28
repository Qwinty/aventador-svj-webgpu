// The answer to a click when the graphics card is late: a ray against the boxes of the clickable parts.
import { expect, test } from 'bun:test';
import { PART_COUNT, PartId } from '../generated/abi';
import { targetInBoxes } from './boxes';
import { onReverseKey, REVERSE_KEY } from './targets';

const camera = { eye: [5, 1, 0], target: [0, 1, 0], up: [0, 1, 0], fovYDeg: 40 };
const range = (part, min, max) => ({ part, min, max });
const ranges = [range(PartId.DoorL, [0.8, 0.5, -0.5], [1, 1.5, 0.5]), range(PartId.DoorR, [-1, 0.5, -0.5], [-0.8, 1.5, 0.5]), range(PartId.ShellStatic, [-1, 0, -2], [2, 1.2, 2])];
const rest = () => { const pose = new Float32Array(PART_COUNT * 16); for (let i = 0; i < pose.length; i += 16) pose[i] = pose[i + 5] = pose[i + 10] = pose[i + 15] = 1; return pose; };

test('the nearest clickable box answers, everything else does not', () => {
  expect(targetInBoxes({ camera, pose: rest() }, ranges, 0.5, 0.5, 16 / 9)).toBe('doorL');
  expect(targetInBoxes({ camera, pose: rest() }, ranges, 0.05, 0.5, 16 / 9)).toBeNull();
  expect(targetInBoxes({ camera: { ...camera, eye: [0.9, 1, 0], target: [5, 1, 0] }, pose: rest() }, ranges, 0.5, 0.5, 16 / 9)).toBeNull();
});

test('the box moves with its part', () => {
  const pose = rest();
  // Quarter turn about X at the origin: the door now hangs below the axis, in front of nothing at eye height.
  pose.set([1, 0, 0, 0, 0, 0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1], PartId.DoorL * 16);
  expect(targetInBoxes({ camera, pose }, ranges, 0.5, 0.5, 16 / 9)).toBe('doorR');
  // +Y went to +Z, which is on the left when looking along -X.
  expect(targetInBoxes({ camera: { ...camera, eye: [5, 0, 1], target: [0, 0, 1] }, pose }, ranges, 0.5, 0.5, 16 / 9)).toBe('doorL');
});

test('the open engine bay still answers for the cover that is gone', () => {
  const cover = [range(PartId.EngineDeck, [-0.7, 0.85, -1.9], [0.7, 1.08, -0.86])];
  const above = { eye: [-2.6, 2.2, -4.3], target: [0, 0.95, -1.4], up: [0, 1, 0], fovYDeg: 24 };
  const pose = rest();
  // Off the car: a speck inside the engine.
  pose.set([1e-4, 0, 0, 0, 0, 1e-4, 0, 0, 0, 0, 1e-4, 0, 0, 0.33, -0.95, 1], PartId.EngineDeck * 16);
  expect(targetInBoxes({ camera: above, pose }, cover, 0.5, 0.5, 16 / 9)).toBe('deck');
  expect(targetInBoxes({ camera: above, pose }, cover, 0.02, 0.5, 16 / 9)).toBeNull();
});

test('the key R of the console has a box of its own, on the lift too', () => {
  const pose = rest();
  const [x, y, z] = REVERSE_KEY.min.map((v, i) => (v + REVERSE_KEY.max[i]) / 2);
  const seat = (up) => ({ eye: [0.37, 0.98 + up, -0.25], target: [x, y + up, z], up: [0, 1, 0], fovYDeg: 60 });
  expect(targetInBoxes({ camera: seat(0), pose }, ranges, 0.5, 0.5, 16 / 9)).toBe('reverse');
  pose[PartId.InteriorStatic * 16 + 13] = 0.15;
  expect(targetInBoxes({ camera: seat(0.15), pose }, ranges, 0.5, 0.5, 16 / 9)).toBe('reverse');
  expect(targetInBoxes({ camera: seat(0), pose }, ranges, 0.5, 0.5, 16 / 9)).toBeNull();
  expect(onReverseKey(PartId.InteriorStatic, [x, y, z])).toBe(true);
  expect(onReverseKey(PartId.InteriorStatic, [-x, y, z])).toBe(false);
});
