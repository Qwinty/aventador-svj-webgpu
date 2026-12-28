import { expect, test } from 'bun:test';
import { FRAME_WORDS, Lamps, SHARES_AT, writeFrame } from './frame';

test('reversing lamps: for a few pictures after each switch, and only then, the gear stands a quarter beside', () => {
  const lamps = new Lamps(true);
  const run = (gear, n) => Array.from({ length: n }, () => lamps.gear(gear, 0));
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

test('brake lights: the picture forgets the old lamps when the pedal goes down and when it comes up, not while it is held', () => {
  const lamps = new Lamps(true);
  const forgets = (brake, n) => Array.from({ length: n }, () => lamps.gear(3, brake)).filter((g) => !Number.isInteger(g)).length;
  expect(forgets(0, 40)).toBe(0);
  expect(forgets(0.3, 40)).toBe(24);
  expect(forgets(1, 40)).toBe(0);
  expect(forgets(0, 40)).toBe(24);
});

test('the braking bit leaves the temperatures of both discs alone, and they leave it alone', () => {
  const camera = { viewProjection: new Float32Array(16), mirrorViewProjection: new Float32Array(16), eye: [0, 1, 5], pixelAngle: 0, right: [1, 0, 0], up: [0, 1, 0], forward: [0, 0, -1] };
  const view = { paint: 'verde_ermes', floor: 'gloss_black_epoxy', light: 'blades', aov: 'beauty', headlights: 0, dust: 0, airflow: false, highlightParts: [] };
  const lamps = new Lamps(true);
  const discs = (discsK, brake) => {
    const words = new Float32Array(FRAME_WORDS);
    const { light } = writeFrame(words, { view, live: { rpm: 0, gear: 0, speedKmh: 0, exhaustTempK: 300, overrunFlash: 0, driveMode: 0, heat: 0, cabinLight: 0, discsK, brake }, timeS: 0 }, camera, 8, 8, lamps);
    const word = new Uint32Array(words.buffer)[SHARES_AT + 7];
    // As `disc_kelvin` and `is_braking` in the shaders read it.
    return { front: (word & 0x7fff) / 16, rear: ((word >>> 16) & 0x7fff) / 16, braking: word >>> 31, light };
  };
  for (const k of [[1300, 900], [900, 1300], [5000, 5000]]) {
    const [off, on] = [discs(k, 0), discs(k, 0.5)];
    expect([off.braking, on.braking]).toEqual([0, 1]);
    expect([on.front, on.rear]).toEqual([off.front, off.rear]);
    if (k[0] < 2000) expect([off.front, off.rear]).toEqual(k);
    // The table of materials is filled anew.
    expect(on.light).not.toBe(off.light);
  }
});
