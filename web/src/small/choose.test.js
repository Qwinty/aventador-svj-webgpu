import { expect, test } from 'bun:test';
import { canTrace, chooseRenderer } from './choose';

/** The RTX 3060 of the laptop as Chrome shows it. */
const STRONG = { maxStorageBufferBindingSize: 2147483644, maxBufferSize: 4294967296, maxStorageBuffersPerShaderStage: 16 };
const card = (limits = {}, features = ['primitive-index']) => ({ features: new Set(features), limits: { ...STRONG, ...limits } });
const WEAK = card({ maxStorageBufferBindingSize: 128 << 20 });

/** A browser. Each call is a visit: which renderer draws in the end, and how often the page has started for it. */
const browser = () => {
  const store = new Map();
  const kept = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v) };
  return async (found, { touched = false, query = '', keeps = true } = {}) => {
    for (let starts = 1; starts < 4; starts++) {
      let anew = false;
      const chosen = await chooseRenderer(new URLSearchParams(query), { ask: () => Promise.resolve(found), store: keeps ? kept : null, touched, restart: () => { anew = true; } });
      const opened = await Promise.race([chosen.card().then(() => true), new Promise((resolve) => setTimeout(resolve, 5, false))]);
      expect(opened).toBe(!anew);
      if (!anew) return { small: chosen.small, starts };
    }
    throw new Error('starts for ever');
  };
};

test('one thing a card cannot do is enough for the small renderer', () => {
  expect(canTrace(card())).toBe(true);
  for (const found of [WEAK, card({ maxBufferSize: 256 << 20 }), card({ maxStorageBuffersPerShaderStage: 10 }), card({}, [])]) expect(canTrace(found)).toBe(false);
});

test('a strong computer starts before its card is even asked', async () => {
  const chosen = await chooseRenderer(new URLSearchParams(), { ask() { throw new Error('asked too soon'); }, store: { getItem: () => null, setItem() {} }, touched: false, restart() {} });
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
