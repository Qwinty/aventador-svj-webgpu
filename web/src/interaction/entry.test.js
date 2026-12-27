import { expect, test } from 'bun:test';
import { CAMERAS, DRIVER_EYE } from '../generated/abi';
import { slideOver, wayIn } from './entry';

const SEAT = { yaw: 0, pitch: -0.28, fovYDeg: 60 };
const views = CAMERAS.filter((c) => !['cam_cockpit', 'cam_driver', 'cam_doors_open', 'cam_xray'].includes(c.name));
const apart = (a, b) => Math.hypot(...a.map((v, i) => v - b[i]));
const gaze = ({ eye, target }) => target.map((v, i) => v - eye[i]);

for (const side of [1, -1]) {
  test(`the way in is one smooth movement that ends in the seat (side ${side})`, () => {
    for (const view of views) {
      const walk = wayIn(view, side, SEAT, true);
      const start = walk.at(0);
      expect(apart(start.eye, view.eye)).toBeLessThan(0.02);
      expect(start.fovYDeg).toBeCloseTo(view.fovYDeg, 6);
      const end = walk.at(walk.seconds);
      expect(apart(end.eye, [DRIVER_EYE[0] * side, DRIVER_EYE[1], DRIVER_EYE[2]])).toBeLessThan(1e-3);
      expect(gaze(end)[1]).toBeCloseTo(Math.sin(SEAT.pitch), 3);
      let [last, speed] = [start, 0];
      for (let t = 1 / 60; t <= walk.seconds; t += 1 / 60) {
        const now = walk.at(t);
        const step = apart(now.eye, last.eye) * 60;
        // No jumps: the speed itself changes gradually.
        expect(Math.abs(step - speed)).toBeLessThan(1);
        expect(apart(gaze(now).map((v) => v / Math.hypot(...gaze(now))), gaze(last).map((v) => v / Math.hypot(...gaze(last)))) * 60).toBeLessThan(3);
        [last, speed] = [now, step];
      }
    }
  });

  // an unpublished file measures the distance to the real surfaces.
  test(`it goes under the edge of the roof, over the sill and round the car (side ${side})`, () => {
    for (const view of views) {
      const walk = wayIn(view, side, SEAT, true);
      for (let t = 0; t <= walk.seconds; t += 1 / 60) {
        const [x, y, z] = walk.at(t).eye;
        const out = x * side;
        if (t > walk.doorBy && out < 0.66 && out > 0.5) {
          expect(y).toBeGreaterThan(0.6);
          expect(y).toBeLessThan(0.9);
          expect(z).toBeGreaterThan(-0.08);
        }
        if (t < walk.doorBy && y < 1.3) expect(Math.abs(x) > 1.2 || Math.abs(z) > 2.6).toBe(true);
      }
    }
  });
}

test('sliding over ends in the other seat', () => {
  const walk = slideOver(-1, SEAT, { ...SEAT, yaw: 0.16 });
  expect(walk.at(0).eye[0]).toBeCloseTo(DRIVER_EYE[0], 5);
  expect(walk.at(walk.seconds).eye[0]).toBeCloseTo(-DRIVER_EYE[0], 5);
});
