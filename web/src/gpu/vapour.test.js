import { expect, test } from 'bun:test';
import { CLOUDS, condensed, exhaustFlow, HAZE, MAX_PUFFS, PUFF_FLOATS, TAILPIPE, Vapour } from './vapour';

const idle = { rpm: 850, throttle: 0.0068, exhaustTempK: 372, engineRunning: true };
const cold = { ...idle, rpm: 1100, throttle: 0.012, exhaustTempK: 308 };
const blip = { rpm: 5500, throttle: 1, exhaustTempK: 400, engineRunning: true };
const pull = { rpm: 8500, throttle: 1, exhaustTempK: 640, engineRunning: true };
const off = { rpm: 0, throttle: 0, exhaustTempK: 372, engineRunning: false };

/** Total optical mass in the air after `seconds` of `drive`. */
const seen = (v) => {
  const out = new Float32Array(MAX_PUFFS * PUFF_FLOATS);
  const n = v.pack(out, [0, 1, -8]);
  return Array.from({ length: n }, (_, i) => out[i * PUFF_FLOATS + 7]).reduce((a, b) => a + b, 0);
};
const play = (v, from, seconds, drive) => {
  for (let t = from; t <= from + seconds + 1e-9; t += 1 / 60) v.update(t, drive);
  return from + seconds;
};

test('gas leaves slowly at idle and fast on a rev', () => {
  expect(exhaustFlow(idle).speed).toBeWithin(1, 5);
  expect(exhaustFlow(blip).speed).toBeWithin(35, 150);
  expect(exhaustFlow({ ...blip, throttle: 0.0068 }).mass).toBeLessThan(exhaustFlow(blip).mass / 10);
});

test('much from a cold pipe and on revs, next to nothing at warm idle', () => {
  const amount = (drive) => { const v = new Vapour(); play(v, 0, 2, drive); return seen(v); };
  expect(condensed(cold.exhaustTempK)).toBe(1);
  expect(amount(cold)).toBeGreaterThan(6 * amount(idle));
  // A warm rev shows, but stays below the cold start.
  for (const look of [HAZE, CLOUDS]) {
    const v = new Vapour(look);
    play(v, 0, 2, blip);
    expect(seen(v)).toBeGreaterThan(amount(idle));
    expect(seen(v)).toBeLessThan(amount(cold));
  }
});

test('leaves backwards, spreads and is gone two seconds after the engine stops', () => {
  const v = new Vapour(CLOUDS);
  const t = play(v, 0, 0.6, blip);
  for (const q of v.puffs) {
    expect(q.p[2]).toBeLessThan(TAILPIPE[2] + 0.07);
    expect(q.p[1]).toBeGreaterThan(0);
    expect(Math.hypot(q.p[0], q.p[2] - TAILPIPE[2])).toBeLessThan(6);
  }
  expect(Math.max(...v.puffs.map((q) => q.radius))).toBeGreaterThan(0.2);
  play(v, t, 2, off);
  expect(v.puffs.length).toBe(0);
});

test('the same run looks the same every time', () => {
  const v = new Vapour();
  const [first, second] = [0, 1].map((k) => { play(v, 0, 1, blip); const out = new Float32Array(MAX_PUFFS * PUFF_FLOATS); v.pack(out, [0, 1, -8]); return out; });
  expect(first.some((x) => x !== 0)).toBe(true);
  expect(second).toEqual(first);
});

test('a clock that jumps leaves no old puffs', () => {
  const v = new Vapour();
  play(v, 0, 0.5, blip);
  v.update(100, blip);
  expect(v.puffs.length).toBe(0);
  play(v, 100, 0.5, blip);
  v.update(3, blip);
  expect(v.puffs.length).toBe(0);
});

test('every number handed to the shader stays finite while puffs die and the stream changes speed', () => {
  const v = new Vapour();
  const out = new Float32Array(MAX_PUFFS * PUFF_FLOATS);
  let t = 0;
  for (const drive of [cold, idle, blip, idle, off]) {
    t = play(v, t, 2.5, drive);
    const n = v.pack(out, [0, 1, -8]);
    expect(out.subarray(0, n * PUFF_FLOATS).every(Number.isFinite)).toBe(true);
  }
});

test('at high revs the puffs are round, so nothing draws their clouds out to streaks, and none is dropped for lack of room', () => {
  for (const look of [HAZE, CLOUDS]) {
    const v = new Vapour(look);
    const out = new Float32Array(MAX_PUFFS * PUFF_FLOATS);
    for (let t = 0; t < 4; t += 1 / 60) {
      v.update(t, pull);
      const n = v.pack(out, [0, 1, -8]);
      expect(n).toBeLessThan(MAX_PUFFS);
      for (let i = 0; i < n; i++) expect(Math.hypot(...out.subarray(i * PUFF_FLOATS + 4, i * PUFF_FLOATS + 7))).toBe(0);
    }
  }
});

test('the haze of a warm rev is gone half a metre behind the tips', () => {
  const v = new Vapour(HAZE);
  play(v, 0, 2, pull);
  const out = new Float32Array(MAX_PUFFS * PUFF_FLOATS);
  const n = v.pack(out, [0, 1, -8]);
  let far = 0;
  for (let i = 0; i < n; i++) if (out[i * PUFF_FLOATS + 2] < TAILPIPE[2] - 0.5) far += out[i * PUFF_FLOATS + 7];
  expect(far).toBeLessThan(0.05 * seen(v));
});
