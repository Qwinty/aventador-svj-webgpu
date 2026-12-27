// `bun test` in web/. What the panel makes of the numbers, without a browser.
import { expect, test } from 'bun:test';
import { CYCLE } from './engine';
import { layoutOf } from './layout';
import { columnsOf, FFT, firingHz, HIGHEST, levelAt, LOWEST, markAt, MARKS, placeOf, Scope, SWEEP } from './signal';
import { telemetrySwitch } from './switch';
import { BLOCK } from './tape';

const RATE = 48_000;

test('the marks of the spectrum stand at the firing order, half and twice it', () => {
  // Twelve cylinders in two turns: 850 rpm fire 85 times a second, 8,500 rpm 850 times.
  expect(firingHz(850)).toBeCloseTo(85);
  expect(firingHz(8500)).toBeCloseTo(850);
  expect(MARKS.map(({ times }) => times)).toEqual([0.5, 1, 2]);
  // All of them stay on the axis from idle to the limiter.
  for (const rpm of [800, 8700]) for (const { times } of MARKS) {
    expect(markAt(rpm, times)).toBe(placeOf(firingHz(rpm) * times));
  }
  // The starter's 420 rpm: 21 Hz is not on it, and no line may stand beside the plot.
  expect(markAt(420, 0.5)).toBeNull();
  expect(markAt(420, 1)).toBeGreaterThan(0);
});

test('the axis is logarithmic, and a tone stands where the axis says', () => {
  expect(placeOf(LOWEST)).toBe(0);
  expect(placeOf(HIGHEST)).toBeCloseTo(1);
  expect(placeOf(200) - placeOf(100)).toBeCloseTo(placeOf(8000) - placeOf(4000));
  for (const rate of [44_100, RATE]) for (const width of [139, 276]) {
    const columns = columnsOf(width, rate);
    for (const hz of [42, 85, 440, 850, 1700, 9000]) {
      const levels = new Float32Array(FFT / 2).fill(-100);
      levels[Math.round((hz * FFT) / rate)] = -10;
      let [loudest, at] = [-Infinity, 0];
      for (let c = 0; c < width; c++) if (levelAt(levels, columns, c) > loudest) [loudest, at] = [levelAt(levels, columns, c), c];
      // Within the width of a bin, which is many columns at the low end.
      const bin = placeOf(hz + rate / FFT) - placeOf(hz);
      expect(Math.abs(at / (width - 1) - placeOf(hz))).toBeLessThan(bin + 1.5 / width);
    }
  }
});

/** The scope over a sound that is the same in every cycle of the crank. */
function scopeAt(rpm, seconds) {
  const scope = new Scope();
  const step = ((rpm / 60) * 2 * Math.PI) / RATE;
  let done = 0;
  const wave = (sample) => { const turn = (sample * step) % CYCLE; return Math.sin(turn * 1.5) + 0.5 * Math.sin(turn * 3 + 1); };
  const begins = [];
  while (done < seconds * RATE) {
    const [from, end] = [done, ((done + BLOCK) * step) % CYCLE];
    scope.take({ sample: (i) => wave(from + i), value: () => end });
    done += BLOCK;
    if (done > RATE / 2) begins.push(scope.begin());
  }
  return { scope, begins, step, done };
}

test('every sweep of the scope begins where cylinder 1 fires', () => {
  for (const rpm of [850, 4000, 8500]) {
    const { begins, step, done } = scopeAt(rpm, 1.5);
    for (const begin of begins) {
      const turn = (begin * step) % CYCLE;
      // One sample of the crank and no more.
      expect(Math.min(turn, CYCLE - turn)).toBeLessThan(1.01 * step);
    }
    expect(done - begins.at(-1)).toBeGreaterThanOrEqual(SWEEP);
  }
});

test('all of the panel stands inside it, whatever the page can spare', () => {
  const rooms = [[1880, 648], [1240, 244], [326, 262], [250, 178], [640, 330], [326, 1000]];
  for (const [width, height] of rooms) {
    const l = layoutOf({ width, height }, false);
    expect(l.width).toBeLessThanOrEqual(width);
    const boxes = [...l.cells, l.crank, l.scope, l.spectrum];
    for (const { x, y, w, h } of boxes) {
      expect(w).toBeGreaterThan(20);
      expect(h).toBeGreaterThan(12);
      expect(x).toBeGreaterThanOrEqual(0);
      expect(y).toBeGreaterThanOrEqual(0);
      expect(x + w).toBeLessThanOrEqual(l.width);
      expect(y + h).toBeLessThanOrEqual(l.height);
    }
    for (const [i, a] of boxes.entries()) for (const b of boxes.slice(i + 1)) {
      expect(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y).toBe(true);
    }
  }
});

test('off: nothing is loaded or made; on: once; off again: closed', async () => {
  const log = [];
  const controls = { telemetry: false, setTelemetry(on) { this.telemetry = on; }, say: (text) => log.push(text) };
  let isBroken = false;
  const load = async () => {
    log.push('load');
    if (isBroken) throw new Error('no network');
    return { createTelemetry: () => (log.push('create'), { changed: () => log.push('changed'), close: () => log.push('close') }) };
  };
  const settle = () => new Promise((resolve) => setTimeout(resolve));
  const changed = telemetrySwitch({}, controls, {}, load);
  for (let i = 0; i < 5; i++) changed();
  await settle();
  expect(log).toEqual([]);

  // On and off again before it has come.
  controls.telemetry = true;
  changed();
  controls.telemetry = false;
  changed();
  await settle();
  expect(log.splice(0)).toEqual(['load']);

  controls.telemetry = true;
  changed();
  changed();
  await settle();
  changed();
  controls.telemetry = false;
  changed();
  changed();
  expect(log.splice(0)).toEqual(['load', 'create', 'changed', 'close']);

  // One that does not come switches itself off and says so.
  isBroken = true;
  controls.telemetry = true;
  const { error } = console;
  console.error = () => {};
  changed();
  await settle();
  console.error = error;
  expect(controls.telemetry).toBe(false);
  expect(log).toEqual(['load', 'Telemetry could not be loaded.']);
});
