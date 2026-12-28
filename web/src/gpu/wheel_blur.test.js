import { expect, test } from 'bun:test';
import { PartId } from '../generated/abi';
import { axesOf, blurred, PITCH, placed, SHUTTER, sway, windowsOf } from './wheel_blur';

const HUBS = [[0.86, 0.322, 1.35], [-0.86, 0.322, 1.35], [0.84, 0.346, -1.35], [-0.84, 0.346, -1.35]];
const dot = (a, b) => a.reduce((sum, v, i) => sum + v * b[i], 0);

/** A pose in which every wheel is turned about its axle, steered about the upright through its middle, and raised. */
const poseOf = (spin, steer = 0, lift = 0) => {
  const pose = new Float32Array(256 * 16);
  HUBS.forEach((hub, i) => {
    const [c, s, k, n] = [Math.cos(spin), Math.sin(spin), Math.cos(steer), Math.sin(steer)];
    // Steering after spin, by columns.
    const turn = [[k, 0, -n], [n * s, c, k * s], [n * c, -s, k * c]];
    const moved = [0, 1, 2].map((r) => hub[r] + (r === 1 ? lift : 0) - turn[0][r] * hub[0] - turn[1][r] * hub[1] - turn[2][r] * hub[2]);
    pose.set([...turn[0], 0, ...turn[1], 0, ...turn[2], 0, ...moved, 1], (PartId.WheelSpin + i) * 16);
  });
  return pose;
};
const spinOf = (pose, wheel) => {
  const m = (PartId.WheelSpin + wheel) * 16;
  const { axes: [, up, across] } = axesOf(pose, wheel);
  const b = [pose[m + 4], pose[m + 5], pose[m + 6]];
  return Math.atan2(dot(b, across), dot(b, up));
};

test('the angle is what a wheel turns while the shutter is open, whatever the frame rate, and either way round', () => {
  expect(windowsOf(12)[0]).toBeCloseTo(12 * SHUTTER, 9);
  expect(windowsOf(-12)).toEqual(windowsOf(12));
  expect(windowsOf(0)).toEqual([0, 0, 0]);
});

test('no angle grows without end: spokes and tyre stop at one pitch, the cap at a whole turn', () => {
  const [spokes, tyre, cap] = windowsOf(1e4);
  expect([spokes, tyre]).toEqual([PITCH, PITCH]);
  expect(cap).toBeCloseTo(2 * Math.PI, 9);
});

test('the axle points outwards and does not turn with the wheel', () => {
  for (const spin of [0, 1, 4]) HUBS.forEach((hub, i) => {
    const { hub: at, axes: [out, up, across] } = axesOf(poseOf(spin, 0, 0.13), i);
    [hub[0], hub[1] + 0.13, hub[2]].forEach((v, k) => expect(at[k]).toBeCloseTo(v, 5));
    [Math.sign(hub[0]), 0, 0].forEach((v, k) => expect(out[k]).toBeCloseTo(v, 5));
    expect(up[1]).toBeCloseTo(1, 5);
    for (const [a, b] of [[out, up], [out, across], [up, across]]) expect(dot(a, b)).toBeCloseTo(0, 6);
  });
});

test('the axle goes with the steering, the middle of the wheel stays', () => {
  const { hub, axes: [out] } = axesOf(poseOf(2, 0.5), 0);
  HUBS[0].forEach((v, k) => expect(hub[k]).toBeCloseTo(v, 5));
  [Math.cos(0.5), 0, -Math.sin(0.5)].forEach((v, k) => expect(out[k]).toBeCloseTo(v, 5));
});

test('a wheel that is not there has no axle', () => {
  expect(axesOf(new Float32Array(256 * 16), 0)).toBeNull();
});

test('slow and standing wheels are drawn where they are, and keep their old pictures', () => {
  const pose = poseOf(1);
  const slow = (0.9 * PITCH) / SHUTTER;
  expect(placed(pose, [0, 0, 0, 0], 3)).toBe(pose);
  expect(placed(pose, Array(4).fill(slow), 3)).toBe(pose);
  expect(blurred([0, 0, 0, 0])).toEqual([]);
  expect(blurred(undefined)).toEqual([]);
  expect(blurred([50, 0, 0, -50])).toEqual([PartId.WheelSpin, PartId.WheelSpin + 3]);
});

test('an even disc is drawn at the same places in turn however fast it is, steered or not; axle and middle stay', () => {
  const fast = (2 * PITCH) / SHUTTER;
  const places = (spin, steer) => Array.from({ length: 8 }, (_, frame) => {
    const from = poseOf(spin, steer, 0.1);
    const pose = placed(from, [fast, -fast, fast, fast], frame);
    return [0, 1, 2, 3].map((i) => {
      const [a, b] = [axesOf(from, i), axesOf(pose, i)];
      a.hub.forEach((v, k) => expect(b.hub[k]).toBeCloseTo(v, 5));
      a.axes[0].forEach((v, k) => expect(b.axes[0][k]).toBeCloseTo(v, 5));
      return ((spinOf(pose, i) % PITCH) + PITCH) % PITCH;
    });
  });
  const still = places(0.2, 0);
  // Spread over the pitch.
  const sorted = still.map(([a]) => a / PITCH).sort((a, b) => a - b);
  sorted.slice(1).forEach((v, k) => { expect(v - sorted[k]).toBeGreaterThan(0.05); expect(v - sorted[k]).toBeLessThan(0.25); });
  for (const [spin, steer] of [[1.7, 0], [5, 0.4]]) places(spin, steer).forEach((row, frame) => row.forEach((v, i) => {
    // The first place is on the seam of the pitch.
    const off = Math.abs(v - still[frame][i]);
    expect(Math.min(off, PITCH - off)).toBeLessThan(1e-4);
  }));
});

test('the old picture of a fast wheel lies a little aside along the circle, to either side in turn; slow ones are left alone', () => {
  const at = [0, 1].map((frame) => { const pose = poseOf(1, 0.3); sway(pose, [50, 0, 0, 0], frame); return pose; });
  const [one, other] = at.map((pose) => spinOf(pose, 0) - spinOf(poseOf(1, 0.3), 0));
  expect(one).toBeCloseTo(-other, 5);
  expect(Math.abs(one)).toBeGreaterThan(0.01);
  for (const pose of at) {
    axesOf(pose, 0).hub.forEach((v, k) => expect(v).toBeCloseTo(axesOf(poseOf(1, 0.3), 0).hub[k], 5));
    expect(spinOf(pose, 1)).toBeCloseTo(spinOf(poseOf(1, 0.3), 1), 6);
  }
});
