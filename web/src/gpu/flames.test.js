import { describe, expect, test } from 'bun:test';
import { FLAME_FLOATS, Flames } from './flames';

const DT = 1 / 60;
/** Full throttle at 8,400 rpm, pedal dropped at 0.5 s, revs falling, a bang of `size` every 0.1 s. */
function liftOff(change = {}, size = 0.97) {
  const flames = new Flames();
  const starts = [];
  let flash = 0;
  for (let i = 0; i < 150; i++) {
    const t = i * DT;
    const since = t - 0.5;
    flash *= Math.exp(-DT / 0.055);
    if (i % 6 === 0) flash = Math.max(flash, size);
    const before = flames.flame;
    flames.update(t, { rpm: since < 0 ? 8400 : 8400 - 3000 * since, throttle: since < 0 ? 1 : 0.05, exhaustTempK: 610, overrunFlash: flash, driveMode: 2, ...change });
    if (flames.flame && flames.flame !== before) starts.push({ t, lasts: flames.flame.lasts });
  }
  return starts;
}

describe('exhaust flames', () => {
  test('a hard lift-off in CORSA burns a few times, each for 40 to 120 ms, and never before the pedal is dropped', () => {
    const starts = liftOff();
    expect(starts.length).toBeGreaterThan(1);
    expect(starts.length).toBeLessThan(6);
    for (const { t, lasts } of starts) {
      expect(t).toBeGreaterThanOrEqual(0.5);
      expect(t).toBeLessThan(1.5);
      expect(lasts).toBeGreaterThanOrEqual(0.04);
      expect(lasts).toBeLessThanOrEqual(0.12);
    }
  });

  test('nothing burns in STRADA or SPORT, with a cold exhaust, on the throttle, from low revs or for a weak bang', () => {
    expect(liftOff({ driveMode: 0 })).toEqual([]);
    expect(liftOff({ driveMode: 1 })).toEqual([]);
    expect(liftOff({ exhaustTempK: 420 })).toEqual([]);
    expect(liftOff({ throttle: 1 })).toEqual([]);
    expect(liftOff({ rpm: 5000 })).toEqual([]);
    expect(liftOff({}, 0.85)).toEqual([]);
  });

  test('a flame is written for its pipes and fades out', () => {
    const flames = new Flames();
    const out = new Float32Array(2 * FLAME_FLOATS);
    const drive = { rpm: 8000, throttle: 1, exhaustTempK: 610, overrunFlash: 0, driveMode: 2 };
    flames.update(0, drive);
    flames.update(DT, drive);
    expect(flames.pack(out)).toEqual([0, 0]);
    flames.update(2 * DT, { ...drive, throttle: 0, overrunFlash: 0.98 });
    const first = Math.max(...flames.pack(out));
    expect(first).toBe(1);
    flames.update(4 * DT, { ...drive, throttle: 0, overrunFlash: 0.5 });
    expect(Math.max(...flames.pack(out))).toBeLessThan(first);
    flames.update(14 * DT, { ...drive, throttle: 0, overrunFlash: 0.1 });
    expect(flames.pack(out)).toEqual([0, 0]);
  });
});
