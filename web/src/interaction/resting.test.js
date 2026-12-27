import { afterEach, beforeEach, expect, test } from 'bun:test';
import { fromTheDark, playArrival } from './arrival';
import { Dawn } from './dawn';

// The start screen of the upright phone as the loop of main.ts drives it: while it rests nothing is drawn, and then nothing moves on.
const GLOBALS = { matchMedia: () => ({ matches: false }), innerWidth: 360, innerHeight: 800, addEventListener() {}, removeEventListener() {}, localStorage: { setItem() {}, getItem: () => null } };
const old = {};
beforeEach(() => { for (const [name, value] of Object.entries(GLOBALS)) { old[name] = globalThis[name]; globalThis[name] = value; } });
afterEach(() => { for (const name of Object.keys(GLOBALS)) globalThis[name] = old[name]; });

/** Milliseconds: `few`, `all`: when the lamps can be shaded, `whole`: when the car is there. When it asked in, and when drawing stopped. */
async function visit(pictureMs, { few, all, whole }) {
  const dawn = new Dawn();
  const frames = [];
  const camera = { eye: [3.6, 0.8, 5.9], target: [0, 0.1, 0], up: [0, 1, 0], fovYDeg: 50 };
  const app = { camera: { update: () => camera, setFixed() {}, flyTo() {} }, setView() {}, onFrame: (callback) => frames.push(callback) };
  const arriving = playArrival(app, { classList: { add() {}, remove() {}, contains: () => false } }, { finish() {} }, fromTheDark(dawn), new Promise(() => {}));
  let [ms, opened, rested] = [0, Infinity, Infinity];
  dawn.up.then(() => { opened = ms; });
  dawn.reached({ share: 0.97, next: 1, seconds: 1 });
  for (; ms < whole + 30_000; ms += pictureMs) {
    if (ms >= few) dawn.lit('few');
    if (ms >= all) dawn.lit('all');
    if (ms >= whole) dawn.whole();
    if (arriving.rests) rested = Math.min(rested, ms);
    else for (const callback of frames) callback(Math.min(0.1, pictureMs / 1000));
    await null;
  }
  return { opened, rested };
}

const VISITS = {
  'shaders and car together': { few: 2_000, all: 12_000, whole: 12_000 },
  'shaders late': { few: 20_000, all: 40_000, whole: 40_000 },
  // Its light has not changed for longer than it takes to rest.
  'the car long after its light': { few: 1_000, all: 2_000, whole: 40_000 },
};
test.each([16, 33, 60, 150])('at %d ms a picture it always asks in, and only then drawing stops', async (pictureMs) => {
  for (const times of Object.values(VISITS)) {
    const { opened, rested } = await visit(pictureMs, times);
    expect(opened - times.whole).toBeLessThan(5_000);
    expect(rested).toBeGreaterThanOrEqual(opened);
    expect(rested - opened).toBeLessThan(100 * pictureMs);
  }
});
