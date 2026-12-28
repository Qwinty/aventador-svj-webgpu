import { readFileSync } from 'node:fs';
import { expect, test } from 'bun:test';
import { changedBoxes } from './screen_boxes';

const SHADER = readFileSync(new URL('../shaders/screens.wgsl', import.meta.url), 'utf8');
const [WIDTH, HEIGHT] = [256, 128];
const soft = 0.4 / HEIGHT;
const shows = (rpm, gear = 0, speed = 0, mode = 0, heat = 0.62) => ({ rpm, gear, speed, mode, heat });
const within = ([left, top, right, bottom], u, v) => u >= left && u <= right && v >= top && v <= bottom;
const smooth = (from, to, x) => { const t = Math.min(1, Math.max(0, (x - from) / (to - from))); return t * t * (3 - 2 * t); };
const area = (d) => 1 - smooth(-soft, soft, d);
const stroke = (d, w) => 1 - smooth(w - soft, w + soft, d);

/** What of the rev counter depends on the engine speed, as `main_content` has it. */
function counter(u, v, rpm) {
  const [x, y] = [(u - 0.5) * 1.9, v - 0.5 + 0.604];
  const [r, turn] = [Math.hypot(x, y), Math.atan2(x, y) / 2.129 + 0.5];
  if (turn <= -0.012 || turn >= 1.012 || r <= 0.9 || r >= 1.12) return 0;
  const behind = rpm / 10000 - turn;
  const face = area(Math.max(0.966 - r, r - 1.074));
  const needle = r > 0.955 && r < 1.09;
  return (turn < rpm / 10000 ? 1 : 0) * face + (needle ? 7 * stroke(Math.abs(behind) * 2.129 * r, 0.0042) + 0.5 * smooth(0.045, 0, behind) * (behind >= 0 ? 1 : 0) * face : 0);
}
/** The same for a bar in `side_content` that stands at `level`. */
function bar(u, v, level, [left0, leans, right0, rightLeans]) {
  if (u > 0.5) return 0;
  const [x, y] = [(u * 2 - 0.5) * 0.96, v - 0.5];
  const t = (y + 0.42) / 0.42;
  if (t < -0.02 || t > 1.02) return 0;
  const [left, right] = [left0 - leans * t, right0 - rightLeans * t];
  return (t < level ? 1 : 0) * area(Math.max(left + 0.018 - x, x - right + 0.018)) + 3 * area(Math.max(left - x, x - right - 0.02)) * stroke(Math.abs(t - level) * 0.42, 0.008);
}
const pressure = (u, v, rpm) => bar(u, v, 0.24 * smooth(0, 700, rpm) + 0.38 * smooth(700, 4200, rpm), [0.215, 0.315, 0.335, 0.255]);
const temperature = (u, v, level) => bar(u, v, level, [0, 0.264, 0.13, 0.287]);

test('whatever another engine speed changes lies in the boxes, and they are small', () => {
  for (const [a, b] of [[880, 905], [905, 880], [0, 850], [600, 3000], [4900, 5200], [5300, 5350], [8200, 8500], [9950, 10400], [0, 10500]]) {
    const { main, side } = changedBoxes(shows(a), shows(b), HEIGHT);
    for (let j = 0; j < HEIGHT; j++) for (let i = 0; i < WIDTH; i++) {
      const [u, v] = [(i + 0.5) / WIDTH, (j + 0.5) / HEIGHT];
      if (Math.abs(counter(u, v, a) - counter(u, v, b)) > 1e-6 && !main.some((box) => within(box, u, v))) throw new Error(`rev counter ${a} to ${b}: ${u}, ${v} is left out`);
      if (Math.abs(pressure(u, v, a) - pressure(u, v, b)) > 1e-6 && !side.some((box) => within(box, u, v))) throw new Error(`oil pressure ${a} to ${b}: ${u}, ${v} is left out`);
    }
    const share = [...main, ...side].reduce((sum, [left, top, right, bottom]) => sum + (right - left) * (bottom - top), 0);
    if (Math.abs(a - b) < 400) expect(share).toBeLessThan(0.05);
  }
});

test('an engine speed nobody can tell apart draws nothing, but small steps add up', () => {
  let at = shows(900);
  let drawn = 0;
  for (let rpm = 900; rpm <= 1000; rpm += 0.5) {
    const { main, shows: now } = changedBoxes(at, shows(rpm), 512);
    drawn += main.length;
    expect((Math.abs(now.rpm - rpm) / 10000) * 2.129 * 512).toBeLessThanOrEqual(0.25);
    at = now;
  }
  expect(drawn).toBeGreaterThan(20);
  expect(drawn).toBeLessThan(60);
  expect(changedBoxes(at, at, 512)).toEqual({ main: [], side: [], shows: at });
});

test('gear, speed and drive mode have boxes of their own, and never wait for the engine speed', () => {
  const boxes = (now) => changedBoxes(shows(900), now, 512).main.length;
  expect([boxes(shows(900, 1)), boxes(shows(900, 0, 7)), boxes(shows(900, 0, 0, 2))]).toEqual([1, 1, 3]);
  expect(changedBoxes(shows(900), shows(900.1, 3, 80, 1), 512).shows).toEqual(shows(900, 3, 80, 1));
});

test('warmer oil draws its own bar anew, another lamp its place and that of the warning', () => {
  const change = (a, b) => changedBoxes(shows(900, 0, 0, 0, a), shows(900, 0, 0, 0, b), HEIGHT);
  for (const [a, b] of [[0.0625, 0.065], [0.3, 0.2975], [0, 0.7], [0.6, 1]]) {
    const { main, side } = change(a, b);
    expect([main.length, side.length]).toEqual([0, 1]);
    for (let j = 0; j < HEIGHT; j++) for (let i = 0; i < WIDTH; i++) {
      const [u, v] = [(i + 0.5) / WIDTH, (j + 0.5) / HEIGHT];
      if (Math.abs(temperature(u, v, a) - temperature(u, v, b)) > 1e-6 && !within(side[0], u, v)) throw new Error(`oil ${a} to ${b}: ${u}, ${v} is left out`);
    }
  }
  expect([change(0.0625, 2.0625), change(4.5, 6.5), change(6.5, 0.5), change(6.5, 6.5)].map(({ main, side }) => [main.length, side.length])).toEqual([[2, 0], [2, 0], [2, 0], [0, 0]]);
});

test('the measures are those of the shader', () => {
  for (const line of ['array<Word, 50>(', 'if (k < 24u)', 'if (k < 36u)', 'p.x < -0.55 && within(p.y, -0.13, -0.03)', 'abs(p.y + 0.336)', 'b.y - 0.070, (b.x - 0.237', 'vec2f(0.0, -0.604)', '/ 2.129 + 0.5', 'r > 0.955 && r < 1.09)', 'smoothstep(0.045, 0.0, behind)', '* 2.129 * r, 0.0042, soft)', 'within(p.x, -0.26, 0.28) && within(p.y, -0.16, 0.27)',
    'mix(0.0, 0.24, smoothstep(0.0, 700.0, frame.rpm)) + 0.38 * smoothstep(700.0, 4200.0, frame.rpm)', 'select(0.000, 0.215, k == 1), select(-0.264, -0.100, k == 1)', 'select(0.130, 0.335, k == 1), select(-0.157, 0.080, k == 1)']) expect(SHADER).toContain(line);
});
