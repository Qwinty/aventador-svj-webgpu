import { expect, test } from 'bun:test';
import { opposite, turnOutward } from './outward';
import { weld } from './thin';

const encode = (n) => {
  const s = Math.abs(n[0]) + Math.abs(n[1]) + Math.abs(n[2]);
  let [x, y] = [n[0] / s, n[1] / s];
  if (n[2] < 0) [x, y] = [(1 - Math.abs(y)) * (x >= 0 ? 1 : -1), (1 - Math.abs(x)) * (y >= 0 ? 1 : -1)];
  return ((Math.round(x * 32767) & 0xffff) | (Math.round(y * 32767) << 16)) >>> 0;
};
const decode = (bits) => {
  let [x, y] = [((bits << 16) >> 16) / 32767, (bits >> 16) / 32767];
  const z = 1 - Math.abs(x) - Math.abs(y);
  const t = Math.max(-z, 0);
  x += x >= 0 ? -t : t;
  y += y >= 0 ? -t : t;
  const l = Math.hypot(x, y, z);
  return [x / l, y / l, z / l];
};

/** A tube along x, open at both ends, with its triangles and normals outwards or inwards. */
function tube(way, rows = 16, round = 24) {
  const vertices = new Uint32Array(rows * round * 8);
  const f = new Float32Array(vertices.buffer);
  for (let j = 0; j < rows; j++) for (let i = 0; i < round; i++) {
    const [s, c] = [Math.sin((i / round) * 2 * Math.PI), Math.cos((i / round) * 2 * Math.PI)];
    f.set([j * 0.02, c * 0.03, s * 0.03], (j * round + i) * 8);
    vertices[(j * round + i) * 8 + 3] = encode([0, c * way, s * way]);
  }
  const triangles = [];
  for (let j = 0; j + 1 < rows; j++) for (let i = 0; i < round; i++) {
    const [a, b, c, d] = [j * round + i, j * round + ((i + 1) % round), (j + 1) * round + ((i + 1) % round), (j + 1) * round + i];
    for (const t of [[a, b, c], [a, c, d]]) triangles.push(...(way > 0 ? t : [t[0], t[2], t[1]]));
  }
  return weld(vertices, Uint32Array.from(triangles));
}

test('a normal turned round is the opposite one', () => {
  for (const n of [[0, 1, 0], [0, 0, 1], [0, 0, -1], [0.6, 0, 0.8], [-0.48, 0.6, -0.64], [0.3, -0.9, 0.316], [-1, 0, 0]]) {
    decode(opposite(encode(n))).forEach((v, k) => expect(v).toBeCloseTo(-n[k], 2));
  }
});

test('a tube inside out is turned, one that is right stays as it is', () => {
  const right = tube(1);
  const kept = right.indices.slice();
  expect(turnOutward(right)).toBe(0);
  expect(right.indices).toEqual(kept);
  const wrong = tube(-1);
  expect(turnOutward(wrong)).toBe(kept.length / 3);
  expect(turnOutward(wrong)).toBe(0);
  const [, y, z] = decode(wrong.normals[0]);
  expect(y).toBeCloseTo(1, 3);
  expect(z).toBeCloseTo(0, 3);
  expect(wrong.bends[1]).toBeGreaterThan(0);
});

test('a sheet has no inside and is left alone', () => {
  for (const way of [1, -1]) expect(turnOutward(tube(way, 2, 24))).toBe(0);
});
