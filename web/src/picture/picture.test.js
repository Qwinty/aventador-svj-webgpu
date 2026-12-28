import { expect, test } from 'bun:test';
import { AIM_FPS, budget, choose, expected, finest, guess, isTooSlow, lossOf, Measure, nearest, rungs, settled, slownessOf, stepBelow } from './auto';
import { BIG, bigFor, COMPUTER_FPS, EVEN, HIGH, HIGH_QUALITY, KNOBS, LEVELS, qualityOf, shapeOf } from './levels';
import { Pacer, refreshesPerFrame } from './pacing';
import { SMALL, SMALL_COMPUTER } from './small';
import { DEFAULTS, settingsFrom, withAddress } from './settings';

const FULL_HD = 1920 * 1080;
/** The same every time, evenly spread over 0 .. 1. */
const noise = (i) => (i * 0.61803399) % 1;

test('the level High is the picture that captures see', () => {
  expect(qualityOf(HIGH)).toEqual(HIGH_QUALITY);
});

test('every level uses values that are on offer', () => {
  for (const { knobs } of Object.values(LEVELS)) {
    for (const [name, { values, words }] of Object.entries(KNOBS)) {
      expect(values).toContain(knobs[name]);
      expect(words.length).toBe(values.length);
    }
  }
});

test('a limit of 24 frames leaves room for more', () => {
  expect(lossOf(choose(1.6, FULL_HD, 24), FULL_HD)).toBeLessThan(lossOf(choose(1.6, FULL_HD), FULL_HD));
});

test('a large screen is drawn coarser below Ultra', () => {
  const pixels = 3840 * 2160;
  expect(finest('high', pixels)).toBeLessThan(0.7);
  expect(finest('ultra', pixels)).toBe(1);
  expect(finest('ultra', FULL_HD)).toBe(1.5);
  expect(finest('high', FULL_HD)).toBe(1);
});

test('measuring gives back how slow a machine is, whatever spoils single frames', () => {
  const measure = new Measure();
  const choice = { mix: 'medium', scale: finest('medium', FULL_HD) };
  const ms = expected(2, choice, FULL_HD);
  for (let i = 0; !measure.ready; i++) {
    measure.add(300, false);
    measure.add(i % 6 === 0 ? ms * 4 : ms * (0.97 + 0.06 * noise(i)), true);
  }
  expect(slownessOf(measure.ms, choice, FULL_HD)).toBeCloseTo(2, 0);
});

test('a measurement is kept, unless the machine was clearly busy during it', () => {
  expect(settled(null, 1.3)).toBe(1.3);
  expect(settled(1.0, 0.9)).toBe(1.0);
  expect(settled(1.0, 1.6)).toBe(1.0);
  expect(settled(1.6, 1.0)).toBe(1.0);
});

test('the first test tells cards apart by what they do: only the integrated ones are too slow', () => {
  // RTX 3060 Laptop, Radeon 780M, Vega, 2026-12-28.
  expect([0.68, 6.1, 9.02].map(isTooSlow)).toEqual([false, true, true]);
  expect(guess(0.68)).toBeCloseTo(1);
  expect(guess(6.1)).toBeCloseTo(3.1, 0);
  expect(guess(null)).toBeGreaterThan(2);
});

test('a frame limit gives even steps of the screen and is never exceeded by more than a hair', () => {
  expect(refreshesPerFrame(60, 24)).toBe(3);
  expect(refreshesPerFrame(120, 24)).toBe(5);
  expect(refreshesPerFrame(144, 24)).toBe(6);
  expect(refreshesPerFrame(75, 24)).toBe(3);
  expect(refreshesPerFrame(59.94, 30)).toBe(2);
  expect(refreshesPerFrame(165, 60)).toBe(3);
  expect(refreshesPerFrame(60, null)).toBe(1);
});

/** Gaps between drawn frames, in refreshes, on a screen whose times tremble. */
function gaps(hz, limit, late = () => false) {
  const pacer = new Pacer();
  pacer.limit = limit;
  const drawn = [];
  for (let i = 0; i < 600; i++) {
    const now = 1000 + (i * 1000) / hz + 0.8 * (noise(i) - 0.5);
    if (pacer.refresh(now) && !late(i)) {
      pacer.done(now);
      drawn.push(i);
    }
  }
  return { pacer, steps: drawn.slice(40).map((n, k) => n - drawn[k + 39]) };
}

test('at 24 every picture stays equally long', () => {
  for (const [hz, step] of [[60, 3], [120, 5], [144, 6], [240, 10]]) {
    const { pacer, steps } = gaps(hz, 24);
    expect(new Set(steps)).toEqual(new Set([step]));
    expect(pacer.fps).toBeCloseTo(hz / step, 0);
  }
});

test('a late frame is not made up for', () => {
  const { steps } = gaps(60, 30, (i) => i === 300);
  expect(Math.min(...steps)).toBe(2);
});

test('nonsense from the store or the address becomes the usual settings', () => {
  for (const raw of [null, 7, 'x', [], { mode: 'extreme', knobs: 3, limit: '24' }, { mode: 'toString' }]) expect(settingsFrom(raw)).toEqual(DEFAULTS);
  const kept = settingsFrom({ mode: 'custom', knobs: { ...HIGH, shadows: 'off', resolution: 99 }, limit: 30, lensBlur: false, showFps: 'yes' });
  expect(kept).toEqual({ mode: 'custom', knobs: { ...HIGH, shadows: 'off' }, limit: 30, lensBlur: false, showFps: false });
  expect(settingsFrom({ showFps: true }).showFps).toBe(true);
  expect(withAddress(kept, new URLSearchParams('picture=ultra&fps=24'))).toEqual({ ...kept, mode: 'ultra', limit: 24 });
  expect(withAddress(kept, new URLSearchParams('picture=best&fps=1'))).toEqual(kept);
});

/** From a very fast card to a very slow one. */
const CARDS = Array.from({ length: 45 }, (_, i) => 0.2 * 1.1 ** i);

test('the faster the card, the more beautiful the picture; the laptop gets all settings of High, a faster card all of its pixels, too', () => {
  for (const soft of [null, true, false]) {
    const losses = rungs(soft, FULL_HD).map((c) => lossOf(c, FULL_HD));
    expect(losses).toEqual(losses.toSorted((a, b) => a - b));
  }
  let last = -Infinity;
  for (const slowness of CARDS) {
    const loss = lossOf(choose(slowness, FULL_HD), FULL_HD);
    expect(loss).toBeGreaterThanOrEqual(last);
    last = loss;
  }
  expect(choose(1, FULL_HD).mix).toBe('high');
  expect(choose(0.75, FULL_HD)).toEqual({ mix: 'high', scale: 1 });
  expect(choose(0.4, FULL_HD).mix).toBe('ultra');
});

test('what was chosen holds 40 frames in the dearest view, and 60 if it is finer than High', () => {
  for (const pixels of [FULL_HD, 2560 * 1440, 3840 * 2160]) {
    for (const slowness of CARDS) {
      const choice = choose(slowness, pixels);
      const ms = expected(slowness, choice, pixels) * BIG.mixes[choice.mix].cost.dearest;
      if (ms > budget(COMPUTER_FPS)) expect(choice).toEqual(rungs(null, pixels).at(-1));
      if (choice.mix === 'ultra') expect(ms).toBeLessThanOrEqual(budget(AIM_FPS));
    }
  }
});

test('every setting is chosen by itself: in between lie pictures that are no level', () => {
  const mixes = new Set(CARDS.map((slowness) => choose(slowness, FULL_HD).mix));
  for (const level of Object.keys(LEVELS)) mixes.delete(level);
  expect(mixes.size).toBeGreaterThanOrEqual(3);
});

test('a card that is slow at rays alone gives up rays, one that is slow at pixels gives up pixels', () => {
  const rays = choose(1.3, FULL_HD, AIM_FPS, bigFor({ ...EVEN, rays: 2.4 }));
  const pixels = choose(1.3, FULL_HD, AIM_FPS, bigFor({ ...EVEN, rays: 0.4 }));
  const [ofRays, ofPixels] = [rays, pixels].map(({ mix }) => BIG.mixes[mix].knobs);
  expect(ofRays.shadows).toBe('soft');
  expect(ofPixels.shadows).toBe('full');
  expect(ofPixels.reflections).toBe('full');
});

test('the passes of a frame show what a card is slow at', () => {
  // The laptop at half size, by part: 2026-12-28.
  const passes = { visibility: 4.26, 'find floor': 1.67, shadows: 1.82, 'mirror rays': 2.6 };
  for (const part of Object.values(shapeOf(passes, FULL_HD / 4e6))) expect(part).toBeCloseTo(1, 1);
  const slow = shapeOf({ ...passes, shadows: 2 * 1.82, 'mirror rays': 2 * 2.6 }, FULL_HD / 4e6);
  expect(slow.rays / slow.base).toBeCloseTo(2, 1);
  expect(shapeOf({}, 1)).toEqual(EVEN);
});

test('Auto says which level it comes closest to', () => {
  for (const level of Object.keys(LEVELS)) expect(nearest({ mix: level, scale: finest(level, FULL_HD) }, FULL_HD)).toBe(level);
  const near = CARDS.map((slowness) => nearest(choose(slowness, FULL_HD), FULL_HD));
  expect([...new Set(near)]).toEqual(['ultra', 'high', 'medium', 'low']);
});

/** The canvas of a OnePlus in landscape. */
const PHONE = 2632 * 907;
test('a phone gives up size for 60 frames, but not below what still looks good unless 30 are at stake', () => {
  let last = 1;
  for (let slowness = 0.2; slowness < 8; slowness *= 1.1) {
    const { scale, mix } = choose(slowness, PHONE, AIM_FPS, SMALL);
    const ms = expected(slowness, { mix, scale }, PHONE, SMALL);
    expect(scale).toBeLessThanOrEqual(last);
    last = scale;
    if (scale > SMALL.enough) expect(ms).toBeLessThanOrEqual(budget(AIM_FPS));
    else if (scale > SMALL.scales.at(-1)) expect(ms).toBeLessThanOrEqual(budget(SMALL.least));
  }
  expect(last).toBeLessThan(SMALL.enough);
});

test('on a computer the light picture keeps all pixels while 40 frames hold', () => {
  // A Vega takes 17.6 ms at the front and 26.8 over the engine, 2026-12-28.
  const slowness = slownessOf(17.6, { mix: 'ultra', scale: 1 }, FULL_HD, SMALL_COMPUTER);
  expect(choose(slowness, FULL_HD, AIM_FPS, SMALL_COMPUTER).scale).toBe(1);
  expect(choose(slowness * 1.5, FULL_HD, AIM_FPS, SMALL_COMPUTER).scale).toBeGreaterThan(0.6);
});

test('after the graphics card has failed Auto stays one step below what was drawn, however fast the card is', () => {
  const next = (tables, choice, slowness = 0.3) => choose(slowness, FULL_HD, AIM_FPS, { ...tables, most: stepBelow(choice, FULL_HD, tables) });
  for (const choice of [{ mix: 'ultra', scale: 1.4 }, { mix: 'high', scale: 1 }, { mix: 'low', scale: 0.7 }]) {
    const lower = next(BIG, choice);
    expect(lower.mix).not.toBe('ultra');
    expect(expected(1, lower, FULL_HD)).toBeLessThan(0.93 * expected(1, choice, FULL_HD));
  }
  // Where levels are only sizes the size goes down.
  expect(next(SMALL, { mix: 'ultra', scale: 1 }, 0.2).scale).toBeCloseTo(0.75);
});
