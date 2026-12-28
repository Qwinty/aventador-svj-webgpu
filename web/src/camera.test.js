import { expect, test } from 'bun:test';
import { OrbitCamera } from './camera';
import { CAMERAS } from './generated/abi';
import { VIEWS } from './interaction/director';
import { CUT_STEP, CUT_TURN } from './gpu/temporal';

const views = Object.entries(VIEWS).filter(([, { view }]) => view).map(([name, { view }]) => [name, view]);
const camera = () => new OrbitCamera({ addEventListener() {}, clientHeight: 1080 });
const forward = ({ eye, target }) => {
  const d = target.map((v, i) => v - eye[i]);
  return d.map((v) => v / Math.hypot(...d));
};
const step = (a, b) => ({
  turn: forward(a).reduce((s, v, i) => s + v * forward(b)[i], 0),
  way: Math.hypot(...a.eye.map((v, i) => v - b.eye[i])),
});

test('no flight between two views is so fast that the picture has to start anew, at 30 frames a second', () => {
  const tooFast = [];
  for (const [from, a] of views) {
    for (const [to, b] of views) {
      const c = camera();
      c.flyTo(a);
      let last = c.update(100);
      c.glideTo(b);
      for (let i = 0; i < 60; i++) {
        const now = c.update(1 / 30);
        const { turn, way } = step(last, now);
        if (turn <= CUT_TURN || way >= CUT_STEP) tooFast.push(`${from} to ${to}, frame ${i}: cosine ${turn.toFixed(3)}, ${way.toFixed(2)} m`);
        last = now;
      }
      const direct = camera();
      direct.flyTo(b);
      direct.update(100).eye.forEach((v, i) => expect(last.eye[i]).toBeCloseTo(v, 3));
    }
  }
  expect(tooFast).toEqual([]);
});

test('a flight starts from rest, and another one in the middle of it goes on at the same speed', () => {
  const c = camera();
  c.flyTo(VIEWS.front34.view);
  let last = c.update(100);
  c.glideTo(VIEWS.rear34.view);
  let now = c.update(1 / 60);
  expect(step(last, now).way).toBeLessThan(0.02);
  for (let i = 0; i < 25; i++) [last, now] = [now, c.update(1 / 60)];
  const before = step(last, now).way;
  c.glideTo(VIEWS.side.view);
  const after = step(now, c.update(1 / 60)).way;
  expect(after / before).toBeGreaterThan(0.9);
  expect(after / before).toBeLessThan(1.1);
});

/** How far right of the middle a point is, as a share of the picture's width (16:9). */
const across = ({ eye, target, fovYDeg }, p) => {
  const f = forward({ eye, target });
  const right = [-f[2], 0, f[0]].map((v) => v / Math.hypot(f[2], f[0]));
  const to = p.map((v, i) => v - eye[i]);
  const dot = (a, b) => a.reduce((s, v, i) => s + v * b[i], 0);
  return dot(to, right) / dot(to, f) / Math.tan((fovYDeg * Math.PI) / 360) / (16 / 9) / 2;
};
/** The corners of the splitter, the wing and the sides. */
const OUTLINE = [[0.95, 0.15, 2.4], [0.5, 0.15, 2.55], [1.04, 0.5, 1.35], [1.04, 0.5, -1.4], [0.9, 0.6, -2.25], [0.75, 1.08, -2.28]].flatMap(([x, y, z]) => [[x, y, z], [-x, y, z]]);
const offCentre = (view) => { const x = OUTLINE.map((p) => across(view, p)); return (Math.min(...x) + Math.max(...x)) / 2; };

test('the page opens where the fixed camera stands, and the car stays in the middle while it is turned', () => {
  const c = camera();
  c.flyTo(VIEWS.front34.view);
  const open = c.update(100);
  const fixed = CAMERAS.find(({ name }) => name === 'cam_front_34');
  open.eye.forEach((v, i) => expect(v).toBeCloseTo(fixed.eye[i], 3));
  open.target.forEach((v, i) => expect(v).toBeCloseTo(VIEWS.front34.view.target[i], 3));
  const off = [];
  for (let i = 0; i < 24; i++) {
    off.push(Math.abs(offCentre(c.update(100))));
    c.turn(Math.PI / 12, 0, 1);
  }
  // These few points stand for the car to about 2 %; without the shift it would be 6 % off here.
  expect(offCentre(fixed)).toBeLessThan(-0.05);
  expect(off[0]).toBeLessThan(0.015);
  expect(Math.max(...off)).toBeLessThan(0.05);
});

test('a hand moves the picture with it, never under the floor or far from the car, and one step leads back', () => {
  const c = camera();
  c.glideTo(VIEWS.side.view);
  const before = c.update(100);
  c.update(100);
  const [height, fov] = [1080, (before.fovYDeg * Math.PI) / 360];
  c.pan(0, 108, height);
  const after = c.update(100);
  // The car follows by a tenth of the picture, so the camera went up by that much.
  const tall = 2 * Math.tan(fov) * Math.hypot(...before.target.map((v, i) => v - before.eye[i]));
  expect(after.target[1] - before.target[1]).toBeCloseTo(tall / 10, 1);
  expect(c.panned).toBe(true);
  expect(forward(after)[2]).toBeCloseTo(forward(before)[2], 3);
  for (let i = 0; i < 100; i++) c.pan(0, -500, height);
  const low = c.update(100);
  expect(low.eye[1]).toBeGreaterThan(0.02);
  expect(low.target[1]).toBeGreaterThan(0.04);
  for (let i = 0; i < 100; i++) c.pan(900, 0, height);
  expect(Math.hypot(...c.update(100).target)).toBeLessThan(3.2);
  c.recentre();
  c.update(100).target.forEach((v, i) => expect(v).toBeCloseTo(before.target[i], 3));
  expect(c.panned).toBe(false);
});

test('two fingers at rest change nothing, and a lifted car takes a near camera along once', () => {
  const c = camera();
  c.glideTo(VIEWS.wheel.view);
  c.update(100);
  const before = c.update(100);
  c.pinch(before, 1, 0, 0, 1080);
  c.update(100).eye.forEach((v, i) => expect(v).toBeCloseTo(before.eye[i], 3));
  c.carry(0.15, 1);
  expect(c.update(100).eye[1] - before.eye[1]).toBeCloseTo(0.15, 3);
  expect(c.panned).toBe(false);
});
