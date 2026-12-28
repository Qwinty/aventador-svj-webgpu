import { expect, test } from 'bun:test';
import { canTrace, chooseRenderer } from './choose';

/** The RTX 3060 of the laptop as Chrome shows it. */
const STRONG = { maxStorageBufferBindingSize: 2147483644, maxBufferSize: 4294967296, maxStorageBuffersPerShaderStage: 16 };
const card = (limits = {}, features = ['primitive-index']) => ({ features: new Set(features), limits: { ...STRONG, ...limits }, info: { vendor: 'v', architecture: 'a', device: '', description: `card ${limits.name ?? ''}` } });
const WEAK = card({ maxStorageBufferBindingSize: 128 << 20 });

/** A browser. Each call is a visit: which renderer draws in the end, and how often the page has started for it. */
const browser = () => {
  const store = new Map();
  const kept = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v) };
  /** `ms`: what the test of the card shows. `tests` counts them. */
  const visit = async (found, { touched = false, query = '', keeps = true, ms = 0.7, mode = 'auto', build = 'one' } = {}) => {
    for (let starts = 1; starts < 4; starts++) {
      let anew = false;
      const chosen = await chooseRenderer(new URLSearchParams(query), { ask: () => Promise.resolve(found), test: () => { visit.tests++; return ms === null ? Promise.reject(new Error('no')) : Promise.resolve(ms); }, store: keeps ? kept : null, touched, mode, build, restart: () => { anew = true; } });
      await Promise.race([chosen.card(), new Promise((resolve) => setTimeout(resolve, 5))]);
      await chosen.tested();
      await new Promise((resolve) => setTimeout(resolve, 0));
      visit.last = chosen;
      if (!anew) return { small: chosen.small, starts };
    }
    throw new Error('starts for ever');
  };
  visit.tests = 0;
  return visit;
};

test('one thing a card cannot do is enough for the small renderer', () => {
  expect(canTrace(card())).toBe(true);
  for (const found of [WEAK, card({ maxBufferSize: 256 << 20 }), card({ maxStorageBuffersPerShaderStage: 10 }), card({}, [])]) expect(canTrace(found)).toBe(false);
});

test('a strong computer starts before its card is even asked', async () => {
  const chosen = await chooseRenderer(new URLSearchParams(), { ask() { throw new Error('asked too soon'); }, test() { throw new Error('tested too soon'); }, store: { getItem: () => null, setItem() {} }, touched: false, mode: 'auto', build: 'one', restart() {} });
  expect(chosen.small).toBe(false);
});

test('a weak computer starts anew once, ever', async () => {
  const visit = browser();
  expect(await visit(WEAK)).toEqual({ small: true, starts: 2 });
  expect(await visit(WEAK)).toEqual({ small: true, starts: 1 });
  // Another card in the same computer.
  expect(await visit(card())).toEqual({ small: false, starts: 2 });
  expect(await visit(card())).toEqual({ small: false, starts: 1 });
});

test('a phone is asked first and starts once', async () => {
  expect(await browser()(WEAK, { touched: true })).toEqual({ small: true, starts: 1 });
  expect(await browser()(card(), { touched: true })).toEqual({ small: false, starts: 1 });
});

test('where nothing can be kept the card is waited for', async () => {
  expect(await browser()(WEAK, { keeps: false })).toEqual({ small: true, starts: 1 });
});

test('the address decides over the card', async () => {
  expect(await browser()(card(), { query: 'renderer=small' })).toEqual({ small: true, starts: 1 });
  expect(await browser()(WEAK, { query: 'renderer=big' })).toEqual({ small: false, starts: 1 });
});

test('without any card the big one is asked, which says what is wrong', async () => {
  expect(await browser()(null)).toEqual({ small: false, starts: 1 });
});

test('a computer that could trace, but too slowly, gets the light picture; it is tested once for each card and page', async () => {
  const visit = browser();
  expect(await visit(card(), { ms: 9 })).toEqual({ small: true, starts: 2 });
  expect(visit.last.light).toBe(true);
  expect(await visit(card(), { ms: 9 })).toEqual({ small: true, starts: 1 });
  expect(visit.tests).toBe(1);
  expect(await visit(card({ name: 'new' }), { ms: 0.7 })).toEqual({ small: false, starts: 2 });
  expect(await visit(card({ name: 'new' }), { ms: 0.7, build: 'two' })).toEqual({ small: false, starts: 1 });
  expect(visit.tests).toBe(3);
});

test('whoever chooses a level above Low there gets the big renderer, and with Auto the light one again', async () => {
  const visit = browser();
  await visit(card(), { ms: 9 });
  expect(visit.last.leaves('low')).toBe(false);
  expect(visit.last.leaves('custom')).toBe(false);
  expect(visit.last.leaves('high')).toBe(true);
  expect(await visit(card(), { mode: 'high' })).toEqual({ small: false, starts: 1 });
  // Turning a single setting of it is no reason to go.
  expect(visit.last.leaves('custom')).toBe(false);
  expect(await visit(card(), { mode: 'custom' })).toEqual({ small: false, starts: 1 });
  expect(visit.last.leaves('auto')).toBe(true);
  expect(await visit(card())).toEqual({ small: true, starts: 1 });
});

test('a fast computer keeps the big renderer whatever is chosen, and so does one whose test fails', async () => {
  for (const ms of [0.7, null]) {
    const visit = browser();
    expect(await visit(card(), { ms })).toEqual({ small: false, starts: 1 });
    for (const mode of ['auto', 'low', 'high', 'custom']) expect(visit.last.leaves(mode)).toBe(false);
  }
});

test('a phone that can trace but is slow is told so before anything is built', async () => {
  const visit = browser();
  expect(await visit(card(), { touched: true, ms: 9 })).toEqual({ small: true, starts: 1 });
  expect(visit.last.light).toBe(false);
  expect(visit.last.leaves('high')).toBe(false);
});
