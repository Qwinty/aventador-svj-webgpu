import { expect, test } from 'bun:test';
import { Quiet } from './quiet';

const DT = 1 / 60;
/** An orbit like OrbitCamera: the picture chases the hand at 9/s. */
function stage() {
  const quiet = new Quiet();
  let goal = 0.7;
  let yaw = goal;
  let changes = 0;
  /** `speed` in pixels per second of a 1080 px high page. */
  const run = (seconds, { speed = 0, held = speed > 0, enabled = true } = {}) => {
    for (let t = 0; t < seconds; t += DT) {
      goal += (speed * DT * 3.2) / 1080;
      yaw += (goal - yaw) * (1 - Math.exp(-9 * DT));
      if (quiet.update(DT, { eye: [8 * Math.sin(yaw), 1, 8 * Math.cos(yaw)], target: [0, 0.4, 0], up: [0, 1, 0], fovYDeg: 22 }, held, enabled)) changes++;
    }
  };
  return { quiet, run, changes: () => changes };
}

test('a drag hides it soon, and it is back soon after the camera rests', () => {
  const { quiet, run } = stage();
  run(1);
  expect(quiet.on).toBe(false);
  run(0.3, { speed: 400 });
  expect(quiet.on).toBe(true);
  run(0.4);
  expect(quiet.on).toBe(true);
  run(1);
  expect(quiet.on).toBe(false);
});

test('a click that slips 3 px hides nothing', () => {
  const { run, changes } = stage();
  run(0.05, { speed: 60 });
  run(2);
  expect(changes()).toBe(0);
});

test('a pause with the hand still on the camera is not the end', () => {
  const { quiet, run } = stage();
  run(0.4, { speed: 400 });
  run(3, { held: true });
  expect(quiet.on).toBe(true);
});

test('short strokes do not make it flicker', () => {
  const { quiet, run, changes } = stage();
  for (let i = 0; i < 6; i++) {
    run(0.25, { speed: 500 });
    run(0.35);
  }
  expect(quiet.on).toBe(true);
  expect(changes()).toBe(1);
});

test('strokes with longer pauses: gone once more at most, then it stays away between them', () => {
  const { run, changes } = stage();
  for (let i = 0; i < 6; i++) {
    run(0.25, { speed: 500 });
    run(0.95);
  }
  expect(changes()).toBeLessThanOrEqual(3);
});

test('switched off it never hides, and switching off brings it back', () => {
  const { quiet, run, changes } = stage();
  run(1, { speed: 400, enabled: false });
  expect(changes()).toBe(0);
  run(0.3, { speed: 400 });
  expect(quiet.on).toBe(true);
  run(0.05, { speed: 400, enabled: false });
  expect(quiet.on).toBe(false);
});
