import { expect, test } from 'bun:test';
import { AIM_FPS, budget, choose, expected, finest, guess, LEAST_FPS, Measure, settled, slownessOf, stepBelow } from './auto';
import { BIG, HIGH, HIGH_QUALITY, KNOBS, LEVELS, qualityOf, SCALES } from './levels';
import { Pacer, refreshesPerFrame } from './pacing';
import { SMALL } from './small';
import { DEFAULTS, settingsFrom, withAddress } from './settings';

const FULL_HD = 1920 * 1080;
const ORDER = Object.keys(LEVELS);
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

test('the laptop the costs were measured on gets Medium, a faster card High, a slower one less, never the reverse', () => {
  // High takes 17.3 ms there in the cabin and at the engine: 60 frames leave 16.7.
  expect(choose(1, FULL_HD).level).toBe('medium');
  expect(choose(0.7, FULL_HD).level).toBe('high');
  let last = ORDER.length;
  for (let slowness = 0.2; slowness < 12; slowness *= 1.1) {
    const at = ORDER.indexOf(choose(slowness, FULL_HD).level);
    expect(at).toBeLessThanOrEqual(last);
    last = at;
  }
  expect(last).toBe(0);
});

test('a little load during the entrance costs resolution, not a level', () => {
  const calm = choose(1, FULL_HD);
  const busy = choose(1.15, FULL_HD);
  expect(busy.level).toBe(calm.level);
  expect(busy.scale).toBeLessThan(calm.scale);
});

test('what was chosen holds 60 frames, or at Low as fine as 30 allow', () => {
  for (let slowness = 0.2; slowness < 12; slowness *= 1.1) {
    const choice = choose(slowness, FULL_HD);
    const ms = expected(slowness, choice, FULL_HD);
    if (choice.level !== 'low') expect(ms).toBeLessThanOrEqual(budget(AIM_FPS));
    else if (choice.scale > SCALES.at(-1)) expect(ms).toBeLessThanOrEqual(budget(LEAST_FPS));
  }
});

test('a limit of 24 frames leaves room for more', () => {
  expect(ORDER.indexOf(choose(1.6, FULL_HD, 24).level)).toBeGreaterThan(ORDER.indexOf(choose(1.6, FULL_HD).level));
});

test('a card four and a half times slower than the laptop still gets 30 frames', () => {
  expect(expected(4.5, choose(4.5, FULL_HD), FULL_HD)).toBeLessThanOrEqual(budget(LEAST_FPS));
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
  const choice = { level: 'medium', scale: finest('medium', FULL_HD) };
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

test('cards are told apart, and an unknown one is taken for a slow one', () => {
  expect(guess('nvidia ampere NVIDIA GeForce RTX 3060 Laptop GPU')).toBe(1);
  expect(guess('nvidia lovelace')).toBeLessThan(1);
  expect(guess('Intel gen-12lp')).toBeGreaterThan(guess('amd rdna-2'));
  expect(guess('')).toBeGreaterThan(1);
});

test('the laptop gets the same level whatever the entrance measured (0.95 to 1.16 in five visits)', () => {
  for (let slowness = 0.95; slowness <= 1.16; slowness += 0.01) expect(choose(slowness, 1920 * 1080).level).toBe('medium');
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

/** The canvas of a OnePlus in landscape. */
const PHONE = 2632 * 907;
test('a phone gives up size for 60 frames, but not below what still looks good unless 30 are at stake', () => {
  let last = 1;
  for (let slowness = 0.2; slowness < 8; slowness *= 1.1) {
    const { scale, level } = choose(slowness, PHONE, AIM_FPS, SMALL);
    const ms = expected(slowness, { level, scale }, PHONE, SMALL);
    expect(scale).toBeLessThanOrEqual(last);
    last = scale;
    if (scale > SMALL.enough) expect(ms).toBeLessThanOrEqual(budget(AIM_FPS));
    else if (scale > SMALL.scales.at(-1)) expect(ms).toBeLessThanOrEqual(budget(LEAST_FPS));
  }
  expect(last).toBeLessThan(SMALL.enough);
});

test('after the graphics card has failed Auto stays one step below what was drawn, however fast the card is', () => {
  const next = (tables, choice, slowness = 0.3) => choose(slowness, FULL_HD, AIM_FPS, { ...tables, most: stepBelow(choice, tables) });
  expect(next(BIG, { level: 'ultra', scale: 1.4 }).level).toBe('high');
  expect(next(BIG, { level: 'high', scale: 1 }).level).toBe('medium');
  const least = next(BIG, { level: 'low', scale: 0.7 });
  expect(least.level).toBe('low');
  expect(least.scale).toBeCloseTo(0.525);
  // Where levels are only sizes the size goes down.
  expect(next(SMALL, { level: 'ultra', scale: 1 }, 0.2).scale).toBeCloseTo(0.75);
});
