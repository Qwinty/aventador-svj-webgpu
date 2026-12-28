import { expect, test } from 'bun:test';
import { Turning } from './turning';

/** Shows wheels that turn at `speed` radians per second and returns what was read last. */
const watch = (turning, speed, frames, fps, from = 0) => {
  let read;
  for (let i = 0; i <= frames; i++) read = turning.read(Array(4).fill(from + (speed * i) / fps), 1 / fps);
  return read;
};

test('the speed is the same at 30 and at 60 pictures a second, forwards and backwards', () => {
  for (const speed of [3, 80, -80]) for (const fps of [30, 60]) for (const read of watch(new Turning(), speed, 40, fps)) expect(read).toBeCloseTo(speed, 6);
});

test('wheels that stand have a speed of exactly nothing, also after they have turned', () => {
  const turning = new Turning();
  expect(watch(turning, 0, 5, 60, 12.3)).toEqual([0, 0, 0, 0]);
  watch(turning, 50, 20, 60);
  expect(watch(turning, 0, 5, 60, 7)).toEqual([0, 0, 0, 0]);
});

test('steps of the sound thread come out as an even speed', () => {
  // Every third picture shows no new angle, the next one two steps at once.
  const turning = new Turning();
  const shown = [0, 1, 1, 3, 4, 4, 6, 7, 7, 9, 10, 10];
  const speeds = Array.from({ length: 10 }, (_, k) => shown.map((v) => v + k * 12)).flat().map((v) => turning.read(Array(4).fill(v), 1 / 60)[0]).slice(60);
  for (const speed of speeds) expect(Math.abs(speed - 60)).toBeLessThan(20);
});

test('angles that start again do not count as a jump', () => {
  const turning = new Turning();
  watch(turning, 60, 30, 60, 500);
  expect(turning.read(Array(4).fill(1), 1 / 60)[0]).toBeCloseTo(60, 6);
});
