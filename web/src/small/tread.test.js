import { expect, test } from 'bun:test';
import { MaterialId } from '../generated/abi';
import { octDecode, octEncode } from './octahedral';
import { sharpTread } from './tread';

const RADIUS = 0.3;
const EDGE = 0.00045;
/** Rings of a tyre around x, as [x, depth, how far the normal leans along x]; the radius shrinks by the depth. */
function tyre(rings, material = MaterialId.tire_tread) {
  const N = 24;
  const vertices = new Uint32Array(rings.length * N * 8);
  const f = new Float32Array(vertices.buffer);
  rings.forEach(([x, depth, lean], j) => {
    for (let i = 0; i < N; i++) {
      const [c, s] = [Math.cos((i / N) * 2 * Math.PI), Math.sin((i / N) * 2 * Math.PI)];
      const o = (j * N + i) * 8;
      f.set([x, (RADIUS - depth) * c, (RADIUS - depth) * s], o);
      vertices[o + 3] = octEncode(lean, c, s);
      f[o + 5] = depth;
      vertices[o + 7] = material | (7 << 16);
    }
  });
  const triangles = [];
  for (let j = 0; j + 1 < rings.length; j++) for (let i = 0; i < N; i++) {
    const [a, b] = [j * N + i, j * N + ((i + 1) % N)];
    triangles.push(a, b, a + N, b, b + N, a + N);
  }
  return { vertices, triangles: Uint32Array.from(triangles) };
}
/** A block, its rounded edge, the wall of a groove. */
const RINGS = [[0, 0, 0], [0.02, 0, 0], [0.0204, EDGE, 1], [0.021, 0.006, 5]];
const leanOf = (vertices, k) => { const n = new Float32Array(3); octDecode(vertices[k * 8 + 3], 1, n, 0); return n[0]; };

test('the rounded edge gets the height and the normal of its block, the wall keeps its own', () => {
  const { vertices, triangles } = tyre(RINGS);
  const sharp = sharpTread(vertices, triangles);
  const f = new Float32Array(sharp.vertices.buffer);
  const ringTriangles = triangles.length / 3;
  expect(sharp.triangles.length).toBe(triangles.length);
  const radius = (k) => Math.hypot(f[k * 8 + 1], f[k * 8 + 2]);
  for (const k of sharp.triangles.subarray(0, 2 * ringTriangles)) {
    expect(radius(k)).toBeCloseTo(RADIUS, 4);
    expect(leanOf(sharp.vertices, k)).toBeCloseTo(0, 3);
  }
  const wall = [...sharp.triangles.subarray(2 * ringTriangles)];
  expect(Math.min(...wall.map((k) => leanOf(sharp.vertices, k)))).toBeGreaterThan(0.6);
  // The wall reaches up to the block and down to where the groove ended.
  expect(Math.max(...wall.map(radius))).toBeCloseTo(RADIUS, 4);
  expect(Math.min(...wall.map(radius))).toBeCloseTo(RADIUS - 0.006, 4);
});

test('slots become black, main grooves keep the rubber', () => {
  const materials = (depth) => {
    const { vertices, triangles } = tyre([...RINGS.slice(0, 3), [0.021, depth, 5]]);
    const sharp = sharpTread(vertices, triangles);
    return [...new Set(Array.from(sharp.triangles, (k) => sharp.vertices[k * 8 + 7]))];
  };
  const [rubber, black] = [MaterialId.tire_tread, MaterialId.matte_black_cavity].map((m) => m | (7 << 16));
  expect(materials(0.0045)).toEqual([rubber, black]);
  expect(materials(0.006)).toEqual([rubber]);
});

test('other rubber stays as it is', () => {
  const { vertices, triangles } = tyre(RINGS, MaterialId.tire_sidewall);
  expect(sharpTread(vertices, triangles)).toEqual({ vertices, triangles });
});
