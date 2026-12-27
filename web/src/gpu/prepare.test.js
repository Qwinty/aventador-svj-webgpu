// Groups prepared one by one and placed behind each other must give what the whole scene prepared at once gives.
import { expect, test } from 'bun:test';
import { MaterialId } from '../generated/abi';
import { placed, prepareGroup } from './prepare';

const NODE_BYTES = 32;

/** A strip of `count` triangles along X with a binary BVH, as the packer would leave it. */
function strip(count, z, material = MaterialId.body_paint) {
  const vertices = new Float32Array((count + 2) * 8);
  const words = new Uint32Array(vertices.buffer);
  for (let i = 0; i < count + 2; i++) {
    vertices.set([i * 0.1, i % 2, z], i * 8);
    words[i * 8 + 7] = material;
  }
  const nodes = [];
  const build = (at, first, n) => {
    nodes[at] = { min: [first * 0.1, 0, z], max: [(first + n + 1) * 0.1, 1, z], link: first, count: n };
    if (n <= 4) return;
    const left = nodes.length;
    nodes.length += 2;
    Object.assign(nodes[at], { link: left, count: 0 });
    build(left, first, n >> 1);
    build(left + 1, first + (n >> 1), n - (n >> 1));
  };
  build(0, 0, count);
  const packed = new Float32Array(nodes.length * 8);
  const links = new Uint32Array(packed.buffer);
  nodes.forEach((n, i) => { packed.set(n.min, i * 8); links[i * 8 + 3] = n.link; packed.set(n.max, i * 8 + 4); links[i * 8 + 7] = n.count; });
  return {
    vertices: new Uint8Array(vertices.buffer),
    vertexCount: count + 2,
    indices: Uint32Array.from({ length: count * 3 }, (_, i) => Math.floor(i / 3) + (i % 3)),
    nodes: new Uint8Array(packed.buffer),
    ranges: [{ group: 'body', part: 0, min: [0, 0, z], max: [1, 1, z], firstIndex: 0, indexCount: count * 3, firstNode: 0, nodeCount: nodes.length }],
  };
}

const joined = (arrays) => Uint32Array.from(arrays.flatMap((a) => [...a]));
const words = (a) => new Uint32Array(a.buffer, a.byteOffset, a.byteLength / 4);

test('groups placed one behind the other equal the scene prepared as a whole', () => {
  const [a, b] = [strip(50, 0), strip(23, 1)];
  const whole = {
    vertices: new Uint8Array([...a.vertices, ...b.vertices]),
    vertexCount: a.vertexCount + b.vertexCount,
    indices: joined([a.indices, b.indices.map((i) => i + a.vertexCount)]),
    nodes: new Uint8Array([...a.nodes, ...b.nodes]),
    ranges: [a.ranges[0], { ...b.ranges[0], firstIndex: a.indices.length, firstNode: a.nodes.length / NODE_BYTES }],
  };
  const out = { vertices: [], indices: [], clusters: [] };
  for (const { array, offset, data } of placed([prepareGroup(a), prepareGroup(b)])) {
    expect(offset).toBe(joined(out[array]).byteLength);
    out[array].push(data);
  }
  expect(joined(out.vertices)).toEqual(words(whole.vertices));
  expect(joined(out.indices)).toEqual(whole.indices);
  expect(joined(out.clusters)).toEqual(prepareGroup(whole).clusters);
});

test('every triangle has one place in the leaves', () => {
  const { order } = prepareGroup(strip(37, 2));
  expect([...order].sort((p, q) => p - q)).toEqual([...Array(37).keys()]);
});

test('a triangle with glass at its first corner becomes glass at all three', () => {
  const mixed = strip(3, 0);
  words(mixed.vertices)[7] = MaterialId.window_glass;
  const group = prepareGroup(mixed);
  expect(group.vertices.length / 8).toBe(mixed.vertexCount + 2);
  expect([0, 1, 2].map((c) => group.vertices[group.indices[c] * 8 + 7])).toEqual(Array(3).fill(MaterialId.window_glass));
  expect(group.ranges[0].glassTriangles).toBe(1);
});
