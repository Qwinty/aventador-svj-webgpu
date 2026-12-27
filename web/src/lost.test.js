import { expect, test } from 'bun:test';
import { looked, Losses, unlessLost } from './lost';

const tab = () => {
  const kept = new Map();
  return { getItem: (k) => kept.get(k) ?? null, setItem: (k, v) => kept.set(k, v), removeItem: (k) => kept.delete(k) };
};

test('the page starts once more by itself, never twice', () => {
  const losses = new Losses(tab());
  expect([losses.another(), losses.another(), losses.another()]).toEqual([true, false, false]);
});

test('that holds across the start the page makes by itself, and only that one', () => {
  const store = tab();
  let reloads = 0;
  const first = new Losses(store);
  expect(first.another() && first.reload({ reload: () => { reloads++; } })).toBe(true);
  expect(reloads).toBe(1);
  // The same visit, begun anew.
  expect(new Losses(store).another()).toBe(false);
  // Reloaded by hand.
  expect(new Losses(store).another()).toBe(true);
});

test('without a store the page does not reload itself: it could go on for ever', () => {
  const losses = new Losses(null);
  expect(losses.another()).toBe(true);
  expect(losses.reload({ reload() { throw new Error('reloaded'); } })).toBe(false);
});

test('a hidden page waits until somebody looks at it', async () => {
  const page = Object.assign(new EventTarget(), { visibilityState: 'hidden' });
  let seen = false;
  const done = looked(page).then(() => { seen = true; });
  page.dispatchEvent(new Event('visibilitychange'));
  await Promise.resolve();
  expect(seen).toBe(false);
  page.visibilityState = 'visible';
  page.dispatchEvent(new Event('visibilitychange'));
  await done;
  expect(seen).toBe(true);
});

test('what fails because the card has stopped is no error of its own, all else is', async () => {
  const failed = Promise.reject(new Error('mapping'));
  const open = unlessLost(failed, Promise.resolve({ lost: new Promise((resolve) => setTimeout(resolve, 20)) }));
  expect(await Promise.race([open.then(() => 'done', () => 'failed'), new Promise((resolve) => setTimeout(resolve, 500, 'open'))])).toBe('open');
  expect(unlessLost(failed, Promise.resolve({ lost: new Promise(() => {}) }))).rejects.toThrow('mapping');
  expect(unlessLost(failed, Promise.reject(new Error('no card')))).rejects.toThrow('mapping');
});
