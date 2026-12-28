import { expect, test } from 'bun:test';
import { Inside } from './inside';

/** Two triangles. */
const PARTS = { indices: new Uint32Array(6) };
/** A renderer whose `extend` ends when told to. */
function slow() {
  const { promise, resolve, reject } = Promise.withResolvers();
  const got = [];
  return { got, resolve, reject, extend: (group) => { got.push(group); return promise; } };
}
const settle = () => new Promise((resolve) => { setTimeout(resolve); });

test('it is brought once, however often somebody asks, and ready only when the card has it', async () => {
  const card = slow();
  let built = 0;
  const inside = new Inside(Promise.resolve({ inside: async () => { built++; return PARTS; } }), () => card);
  void inside.load();
  const second = inside.load();
  await settle();
  expect([built, card.got, inside.ready, inside.triangles]).toEqual([1, [PARTS], false, null]);
  card.resolve();
  await second;
  expect([inside.ready, inside.triangles]).toEqual([true, 2]);
});

test('after a failure the next one who asks starts anew', async () => {
  const card = slow();
  let fails = true;
  const inside = new Inside(Promise.resolve({ inside: async () => { if (fails) throw new Error('no'); return PARTS; } }), () => card);
  await expect(inside.load()).rejects.toThrow('no');
  expect(inside.ready).toBe(false);
  fails = false;
  card.resolve();
  await inside.load();
  expect(inside.ready).toBe(true);
});

test('a new graphics card gets it only if the old one had it or was about to', async () => {
  const [old, next] = [slow(), slow()];
  const source = Promise.resolve({ inside: async () => PARTS });
  const unasked = new Inside(source, () => old);
  await unasked.restart(source, next);
  expect([next.got, unasked.ready]).toEqual([[], false]);

  const inside = new Inside(source, () => old);
  void inside.load();
  await settle();
  const restarted = inside.restart(source, next);
  // What the old card says no longer counts.
  old.resolve();
  await settle();
  expect([next.got, inside.ready]).toEqual([[PARTS], false]);
  next.resolve();
  await restarted;
  expect(inside.ready).toBe(true);
});

test('a renderer with an inside of its own is not given any, and tells how much it was', async () => {
  let [fails, asked] = [true, 0];
  const inside = new Inside(null, () => ({ bringInside: async () => { asked++; if (fails) throw new Error('no'); return 7; } }));
  await expect(inside.load()).rejects.toThrow('no');
  expect([inside.ready, inside.triangles]).toEqual([false, null]);
  fails = false;
  await Promise.all([inside.load(), inside.load()]);
  expect([inside.ready, inside.triangles, asked]).toEqual([true, 7, 2]);
});
