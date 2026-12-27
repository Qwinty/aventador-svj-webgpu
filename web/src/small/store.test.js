import { expect, test } from 'bun:test';
import { handfuls, pack, unpack } from './store';

const mesh = (n) => ({ places: Uint16Array.from({ length: n * 4 }, (_, i) => i * 7), normals: Uint32Array.from({ length: n }, (_, i) => i + 90), indices: Uint32Array.from([0, 1, n - 1]) });
const plain = (pieces) => pieces.map((p) => ({ ...p, ...Object.fromEntries(['fine', 'coarse'].map((k) => [k, p[k] && Object.fromEntries(Object.entries(p[k]).map(([name, a]) => [name, [...a]]))])) }));

test('a kept car is the one that was built, also where a mesh is missing', () => {
  const pieces = [
    { group: 'wheels', part: 40, kind: 'solid', stage: '', early: false, fine: mesh(5), coarse: mesh(3) },
    { group: 'body', part: 20, kind: 'glass', stage: '', early: false, fine: mesh(4), coarse: null },
    { group: 'body', part: 0, kind: 'solid', stage: '', early: false, fine: null, coarse: null },
  ];
  const { info, arrays } = pack(pieces);
  // As the file gives them back: one behind the other in one piece of memory.
  const all = new Uint32Array(arrays.flatMap((a) => [...a]));
  let at = 0;
  const read = arrays.map((a) => all.subarray(at, at += a.length));
  expect(plain(unpack(JSON.parse(JSON.stringify(info)), read))).toEqual(plain(pieces));
});

test('the car goes to be kept in handfuls: all of it, in its order, a large piece by itself', () => {
  // 24 bytes a corner and three indices, 12: 36, 60, 132, 36.
  const piece = (part, corners) => ({ group: 'wheels', part, kind: 'solid', stage: '', early: false, fine: mesh(corners), coarse: null });
  const car = [piece(0, 2), piece(1, 4), piece(2, 10), piece(3, 2), piece(4, 2)];
  expect(handfuls(car, 100).map((some) => some.map((p) => p.part))).toEqual([[0, 1], [2], [3, 4]]);
});
