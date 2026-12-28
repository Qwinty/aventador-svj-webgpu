import { afterEach, beforeEach, expect, test } from 'bun:test';
import { Picture } from './index';
import { ENTRANCE } from './place';

let before;
beforeEach(() => {
  const kept = new Map();
  before = globalThis.localStorage;
  globalThis.localStorage = { getItem: (k) => kept.get(k) ?? null, setItem: (k, v) => kept.set(k, v) };
});
afterEach(() => { globalThis.localStorage = before; });

/** What the card's clock says of a frame with these settings, on a card whose rays are twice as slow as the laptop's. */
const PARTS = { visibility: [3.3, 1.93], 'find floor': [1.44, 0.437], shadows: [1.31, 0.94], 'mirror rays': [2.17, 0.83] };
function passesOf({ scale, shadows, reflections }) {
  const million = (1920 * 1080 * scale ** 2) / 1e6;
  const passes = Object.fromEntries(Object.entries(PARTS).map(([name, [fixed, inner]]) => [name, fixed + inner * million]));
  passes.shadows *= shadows === 'rays' ? 2 : 0.1;
  passes['mirror rays'] *= reflections > 0 ? 2 : 0;
  return passes;
}
/** A visit: `seen` holds what was drawn, first to last. */
function visit(query = '') {
  const seen = [];
  const picture = new Picture({ card: 'a card', pixels: 1920 * 1080, build: 'a page' }, false, (quality) => seen.push(quality), new URLSearchParams(query), undefined, 1);
  let now = 1000;
  const frames = (count) => {
    for (let i = 0; i < count; i++) {
      now += 25;
      const passes = passesOf(seen.at(-1));
      picture.finished({ ms: Object.values(passes).reduce((a, b) => a + b), between: 25, passes, counts: true, passing: false, place: ENTRANCE, moving: false, led: false }, now);
    }
  };
  return { picture, seen, frames };
}
const stored = () => JSON.parse(localStorage.getItem('svj.picture.measured'));

test('a new card is measured with shadows and reflections, then gets what suits it, and the next visit begins with that', () => {
  const { picture, seen, frames } = visit();
  expect(picture.measuring).toBe(true);
  expect(seen[0]).toMatchObject({ shadows: 'rays', reflections: 1, surfaces: 4 });
  frames(60);
  expect(picture.measuring).toBe(false);
  const { shape } = stored();
  expect(shape.rays / shape.base).toBeCloseTo(2, 1);
  const next = visit();
  expect(next.picture.measuring).toBe(false);
  expect(next.seen[0]).toEqual(seen.at(-1));
});

test('a first visit at a level set by hand says nothing about single settings: the first one with Auto still measures them', () => {
  const byHand = visit('picture=low');
  byHand.frames(60);
  expect(stored().shape).toBe(null);
  const auto = visit();
  expect(auto.picture.measuring).toBe(true);
  expect(auto.seen[0]).toMatchObject({ shadows: 'rays', reflections: 1 });
  auto.frames(60);
  expect(stored().shape.rays / stored().shape.base).toBeCloseTo(2, 1);
});

test('frames of a picture that was changed meanwhile do not count', () => {
  const { picture, frames } = visit();
  frames(20);
  picture.setMode('low');
  frames(23);
  picture.setMode('auto');
  frames(60);
  const { shape } = stored();
  expect(shape.rays / shape.base).toBeCloseTo(2, 1);
});
