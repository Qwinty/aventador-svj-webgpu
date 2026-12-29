import { expect, test } from 'bun:test';
import { EXHAUST_AT, FRAME_WORDS, glows, Lamps, SHARES_AT, writeFrame } from './frame';
import { liveKey } from './temporal';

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

const camera = { viewProjection: new Float32Array(16), mirrorViewProjection: new Float32Array(16), eye: [0, 1, 5], pixelAngle: 0, right: [1, 0, 0], up: [0, 1, 0], forward: [0, 0, -1] };
const view = { paint: 'verde_ermes', floor: 'gloss_black_epoxy', light: 'blades', aov: 'beauty', headlights: 0, dust: 0, airflow: false, highlightParts: [] };
const COLD = [293, 293, 293];
const still = { rpm: 0, gear: 0, speedKmh: 0, exhaustTempK: 300, overrunFlash: 0, driveMode: 3, heat: 0.5, cabinLight: 0, discsK: [900, 1300], exhaustK: COLD, brake: 0 };
const frameOf = (live) => {
  const words = new Float32Array(FRAME_WORDS);
  writeFrame(words, { view, live: { ...still, ...live }, timeS: 0 }, camera, 8, 8, new Lamps(true));
  return words;
};

test('the braking bit leaves the temperatures of both discs alone, and they leave it alone', () => {
  const lamps = new Lamps(true);
  const discs = (discsK, brake) => {
    const words = new Float32Array(FRAME_WORDS);
    const { light } = writeFrame(words, { view, live: { ...still, discsK, brake }, timeS: 0 }, camera, 8, 8, lamps);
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

test('each of the three walls of the exhaust arrives by itself and changes no other word', () => {
  // As `exhaust_kelvin` in the shaders reads them.
  const walls = (words) => {
    const word = new Uint32Array(words.buffer)[EXHAUST_AT];
    return [(word & 0xffff) / 16, (word >>> 16) / 16, words[EXHAUST_AT + 1]];
  };
  const cold = frameOf({});
  expect(walls(cold)).toEqual(COLD);
  for (const k of [[1050, 900, 800], [800, 1050, 900], [900, 800, 1050], [1300, 1300, 1300], [293, 1050, 293]]) {
    const words = frameOf({ exhaustK: k });
    expect(walls(words)).toEqual(k);
    words.set(cold.subarray(EXHAUST_AT, EXHAUST_AT + 2), EXHAUST_AT);
    expect(words).toEqual(cold);
  }
  // However hot, the word stays a number: the small renderer compares pictures by them.
  expect(frameOf({ exhaustK: [5000, 5000, 5000] }).every(Number.isFinite)).toBe(true);
});

test('neither gas nor bangs change the picture, and walls only while they glow', () => {
  const same = (a, b) => {
    const [x, y] = [a, b].map((live) => ({ ...still, ...live }));
    const isSame = liveKey(x) === liveKey(y);
    expect(frameOf(a).every((w, i) => Object.is(w, frameOf(b)[i]))).toBe(isSame);
    return isSame;
  };
  for (const exhaustK of [COLD, [1050, 1040, 900]]) {
    expect(same({ exhaustK, overrunFlash: 0 }, { exhaustK, overrunFlash: 0.98 })).toBe(true);
    expect(same({ exhaustK, exhaustTempK: 372 }, { exhaustK, exhaustTempK: 1050 })).toBe(true);
  }
  expect(same({ exhaustK: [700, 650, 500] }, { exhaustK: [400, 390, 380] })).toBe(true);
  expect(same({ exhaustK: [1050, 1040, 900] }, { exhaustK: [1046, 1040, 900] })).toBe(false);
  expect(glows([700, 750, 500])).toBe(false);
  expect(glows([500, 500, 800])).toBe(true);
});
