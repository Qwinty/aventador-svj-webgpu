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
