import { expect, test } from 'bun:test';
import { ControlField, PartId } from '../generated/abi';
import { createPoseSolver } from '../pose';
import { SharedState } from '../shared';
import { returning } from './shares';

const wasm = Bun.file(new URL('../../public/wasm/svj_wasm.wasm', import.meta.url));
const solve = await createPoseSolver(await WebAssembly.compile(await wasm.arrayBuffer()));
const posed = (deck) => {
  const words = new SharedState().refresh().slice();
  new Float32Array(words.buffer)[ControlField.engine_deck.at] = deck;
  return solve(words).slice();
};
const cover = (pose) => [...pose.subarray(PartId.EngineDeck * 16, PartId.EngineDeck * 16 + 16)];

// Baked as the point it has shrunk to, it came back black.
test('light is baked for a cover that is off where it will lie again, and it throws no shade', () => {
  const [on, off] = [posed(0), posed(1)];
  expect(cover(off).slice(0, 3).every((v) => Math.abs(v) < 0.01)).toBe(true);
  const baked = returning(off);
  cover(on).slice(0, 15).forEach((v, i) => expect(cover(baked)[i]).toBeCloseTo(v, 5));
  expect(cover(baked)[15]).toBe(0);
  // All else stays as it is.
  baked.set(cover(off), PartId.EngineDeck * 16);
  expect(baked).toEqual(off);
});

test('a cover that is on the car or in the air is baked as it is', () => {
  for (const deck of [0, 0.1, 0.9]) {
    const pose = posed(deck);
    expect(returning(pose)).toBe(pose);
  }
});
