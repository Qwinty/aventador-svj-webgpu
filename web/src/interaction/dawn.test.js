import { expect, test } from 'bun:test';
import { DARK } from './dark';
import { Dawn, hallAt } from './dawn';

/** Steps of a first visit: [seconds, share, next, seconds until then]. The fourth comes seven seconds late. */
const VISIT = [[0, 0, 0.1, 1], [1, 0.08, 0.2, 1.5], [3, 0.25, 0.4, 2], [5, 0.42, 0.7, 2.5], [12, 0.75, 0.9, 1]];
const WHOLE_S = 14;

test('the light never stands still, jumps or falls, also when a step takes long, and is up soon after the car is there', () => {
  const dawn = new Dawn();
  const left = [...VISIT];
  let last = 0;
  let isUp = Infinity;
  for (let i = 0; i < 17 * 60; i++) {
    const t = i / 60;
    while (left[0]?.[0] <= t) { const [, share, next, seconds] = left.shift(); dawn.reached({ share, next, seconds }); }
    if (i === WHOLE_S * 60) dawn.whole();
    const now = dawn.step(1 / 60);
    if (t > 1 && last < 1) expect(now).toBeGreaterThan(last);
    expect((now - last) * 60).toBeLessThan(0.8);
    if (now === 1) isUp = Math.min(isUp, t);
    last = now;
  }
  expect(isUp).toBeLessThan(WHOLE_S + 1);
});

test('after a pause of the page it goes on from where it was', () => {
  const dawn = new Dawn();
  dawn.reached({ share: 0.5, next: 0.9, seconds: 1 });
  const before = dawn.step(0.016);
  expect(dawn.step(9) - before).toBeLessThan(0.12);
});

test('a lamp that cannot be shaded yet stays off, comes up without a jump, and the light is up only with it', () => {
  const dawn = new Dawn();
  dawn.whole();
  let last = dawn.hall(0);
  const pass = (seconds) => {
    for (let i = 0; i < seconds * 60; i++) {
      const now = dawn.hall(1 / 60);
      now.forEach((gain, k) => expect(gain - last[k]).toBeLessThan(0.04));
      last = now;
    }
  };
  pass(3);
  expect(last.every((gain) => gain === 0)).toBe(true);
  dawn.lit('few');
  pass(3);
  expect(last.map((gain) => gain > 0)).toEqual([false, false, false, true, true, false, false, true]);
  expect(dawn.isUp).toBe(false);
  dawn.lit('all');
  pass(3);
  expect(last).toEqual([...DARK]);
  expect(dawn.isUp).toBe(true);
});

test('it ends in the light from which the camera sets off, and begins in none', () => {
  expect(new Dawn().hall(0)).toEqual(DARK.map(() => 0));
  expect(hallAt(1)).toEqual([...DARK]);
});
