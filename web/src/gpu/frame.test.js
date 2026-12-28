import { expect, test } from 'bun:test';
import { Lamps } from './frame';

test('reversing lamps: for a few pictures after each switch, and only then, the gear stands a quarter beside', () => {
  const lamps = new Lamps(true);
  const run = (gear, n) => Array.from({ length: n }, () => lamps.gear(gear));
  expect(run(0, 40).concat(run(3, 40)).every(Number.isInteger)).toBe(true);
  for (const gear of [-1, 0, -1, 2]) {
    const seen = run(gear, 40);
    expect(seen.map(Math.round).every((g) => g === gear)).toBe(true);
    expect(seen.filter((g) => !Number.isInteger(g)).length).toBe(24);
    expect(seen.slice(24).every((g) => g === gear)).toBe(true);
    // The lamps go by the sign.
    expect(seen.every((g) => g < 0 === gear < 0)).toBe(true);
  }
});
