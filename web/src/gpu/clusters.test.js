import { expect, test } from 'bun:test';
import { MaterialId } from '../generated/abi';
import { CLUSTER_TRIANGLES, CLUSTER_WORDS } from './clusters';
import { prepareGroup } from './prepare';

/** A strip of triangles along X under a binary BVH, as the packer leaves it: both children stand side by side. */
function strip(count, glassFrom = count) {
  const vertices = new Float32Array((count + 2) * 8);
  const words = new Uint32Array(vertices.buffer);
  for (let i = 0; i < count + 2; i++) {
    vertices.set([i, i % 2, 0], i * 8);
    words[i * 8 + 7] = i >= glassFrom ? MaterialId.window_glass : MaterialId.body_paint;
  }
  const nodes = [];
  const build = (at, first, n) => {
    nodes[at] = [first, 0, 0, first, first + n + 1, 1, 0, n];
    if (n <= 4) return;
    const left = nodes.length;
    nodes.length += 2;
    nodes[at][3] = left;
    nodes[at][7] = 0;
    build(left, first, Math.floor(n / 3) + 1);
    build(left + 1, first + Math.floor(n / 3) + 1, n - Math.floor(n / 3) - 1);
  };
  build(0, 0, count);
  const packed = new Float32Array(nodes.flat());
  const links = new Uint32Array(packed.buffer);
  for (let i = 3; i < links.length; i += 4) links[i] = packed[i];
  const part = 77;
  return prepareGroup({
    vertices: new Uint8Array(vertices.buffer), vertexCount: count + 2, nodes: new Uint8Array(packed.buffer),
    indices: Uint32Array.from({ length: count * 3 }, (_, i) => Math.floor(i / 3) + (i % 3)),
    ranges: [{ group: 'body', part, min: [0, 0, 0], max: [count + 1, 1, 0], firstIndex: 0, indexCount: count * 3, firstNode: 0, nodeCount: nodes.length }],
  });
}
function read({ clusters }) {
  const boxes = new Float32Array(clusters.buffer);
  return Array.from({ length: clusters.length / CLUSTER_WORDS }, (_, i) => {
    const at = i * CLUSTER_WORDS;
    return { min: [...boxes.slice(at, at + 3)], first: clusters[at + 3], max: [...boxes.slice(at + 4, at + 7)], count: clusters[at + 7] & 0xffff, part: clusters[at + 7] >>> 16 };
  });
}

test('clusters hold every triangle once, in order, inside their boxes', () => {
  const clusters = read(strip(5000));
  let next = 0;
  for (const c of clusters) {
    expect(c.first).toBe(next);
    expect(c.count).toBeGreaterThan(0);
    expect(c.count).toBeLessThanOrEqual(CLUSTER_TRIANGLES);
    expect(c.part).toBe(77);
    expect(c.min[0]).toBeLessThanOrEqual(c.first);
    expect(c.max[0]).toBeGreaterThanOrEqual(c.first + c.count + 1);
    next += c.count;
  }
  expect(next).toBe(5000);
});

test('only clusters of nothing but glass are left out', () => {
  const clusters = read(strip(5000, 2000));
  const last = clusters.at(-1);
  expect(last.first).toBeLessThan(2000);
  expect(last.first + last.count).toBeGreaterThanOrEqual(2000);
});
