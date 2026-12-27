import { expect, test } from 'bun:test';
import { CAMERAS } from '../generated/abi';
import { bezier } from '../curve';
import { arrivalAt, ARRIVAL_S, RETURN_S, startCamera } from './arrival';
import { DARK, DARK_S, LENS, noseCamera, outOfTheDark } from './dark';

const preset = CAMERAS.find((c) => c.name === 'cam_front_34');
const END = { eye: preset.eye, target: preset.target, up: [0, 1, 0], fovYDeg: preset.fovYDeg };
const apart = (a, b) => Math.hypot(...a.map((v, i) => v - b[i]));

const start = startCamera(16 / 9);
test('begins on the loading picture in the dark, ends in the view and light of the page', () => {
  const first = arrivalAt(0, start, END);
  expect(apart(first.camera.eye, start.eye)).toBeLessThan(1e-9);
  expect(first.camera.fovYDeg).toBeCloseTo(start.fovYDeg, 9);
  expect(first.hall).toEqual(Array(8).fill(0));
  const last = arrivalAt(1, start, END);
  expect(last.camera).toEqual(END);
  expect(last.hall).toEqual(Array(8).fill(1));
});

test('camera and light move without a jump, outside the car and above the floor', () => {
  for (const seconds of [ARRIVAL_S, RETURN_S]) {
    let [last, speed] = [arrivalAt(0, start, END), 0];
    for (let t = 1 / 60; t < seconds + 0.05; t += 1 / 60) {
      const now = arrivalAt(t / seconds, start, END);
      const far = apart(now.camera.eye, now.camera.target);
      // Travel as the eye sees it: as a share of the distance.
      const step = (apart(now.camera.eye, last.camera.eye) / far) * 60 * seconds;
      expect(Math.abs(step - speed)).toBeLessThan(0.45 * (ARRIVAL_S / seconds));
      now.hall.forEach((gain, k) => {
        expect(gain).toBeGreaterThanOrEqual(last.hall[k]);
        expect(gain - last.hall[k]).toBeLessThan(0.09 * (ARRIVAL_S / seconds));
      });
      expect(now.camera.eye[1]).toBeGreaterThan(0.3);
      expect(now.camera.eye[2]).toBeGreaterThan(2.7);
      [last, speed] = [now, step];
    }
  }
});

test('a narrow window keeps the width of the picture', () => {
  const wide = startCamera(2);
  const tall = startCamera(0.75);
  expect(wide.fovYDeg).toBeCloseTo(21, 9);
  expect(Math.tan((tall.fovYDeg * Math.PI) / 360) / Math.tan((wide.fovYDeg * Math.PI) / 360)).toBeCloseTo(2, 9);
});

test('bezier agrees with the browser', () => {
  const ease = bezier(0.25, 0.1, 0.25, 1);
  expect(ease(0.5)).toBeCloseTo(0.8024, 3);
  expect([ease(-1), ease(0), ease(1), ease(2)]).toEqual([0, 0, 1, 1]);
});

test('from the dark: begins and ends exactly, round the car in one move, and no lamp ever goes down', () => {
  const end = { eye: [3.5973, 0.8229, 5.9382], target: [-0.2341, 0.1027, 0.2579], up: [0, 1, 0], fovYDeg: 50 };
  const start = noseCamera(0.46);
  const [first, last] = [outOfTheDark(0, start, end), outOfTheDark(DARK_S, start, end)];
  expect(apart(first.camera.eye, start.eye)).toBeLessThan(1e-9);
  expect([first.camera.fovYDeg, first.hall]).toEqual([start.fovYDeg, [...DARK]]);
  expect(last).toEqual({ camera: end, hall: Array(8).fill(1) });
  let [before, speed] = [first, 0];
  for (let t = 0; t < DARK_S + 0.1; t += 1 / 60) {
    const now = outOfTheDark(t, start, end);
    const step = apart(now.camera.eye, before.camera.eye) * 60;
    expect(Math.abs(step - speed)).toBeLessThan(0.5);
    expect(Math.hypot(now.camera.eye[0], now.camera.eye[2])).toBeGreaterThan(5.2);
    now.hall.forEach((gain, k) => { expect(gain).toBeGreaterThanOrEqual(before.hall[k]); });
    [before, speed] = [now, step];
  }
});

test('straight ahead the car fills the short side of any window alike', () => {
  const half = (aspect) => Math.tan((noseCamera(aspect).fovYDeg * Math.PI) / 360);
  expect(half(0.5) * 0.5).toBeCloseTo(LENS, 9);
  expect(half(2)).toBeCloseTo(LENS, 9);
});
