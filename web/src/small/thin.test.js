import { beforeAll, expect, test } from 'bun:test';
import { MaterialId, PART_COUNT } from '../generated/abi';
import { octDecode, octEncode } from './octahedral';
import { BOX_LOW, BOX_SIZE, kindOf, materialOf, partOf } from './box';
import { divided, keyOf, thin, thinningReady, weld } from './thin';

/** A sheet of N by N squares, 1 m wide, every square with corners of its own; `height` bends it. */
function sheet(n, { height = () => 0, material = () => 5, part = 7 } = {}) {
  const vertices = new Uint32Array(n * n * 4 * 8);
  const f = new Float32Array(vertices.buffer);
  const triangles = [];
  for (let j = 0; j < n; j++) for (let i = 0; i < n; i++) {
    const first = (j * n + i) * 4;
    [[0, 0], [1, 0], [1, 1], [0, 1]].forEach(([a, b], k) => {
      const [x, z] = [(i + a) / n, (j + b) / n];
      f.set([x, height(x, z), z], (first + k) * 8);
      // Octahedral (0, 1, 0).
      vertices[(first + k) * 8 + 3] = 32767 << 16;
      vertices[(first + k) * 8 + 7] = material(i, j) | (part << 16);
    });
    triangles.push(first, first + 2, first + 1, first, first + 3, first + 2);
  }
  return { vertices, triangles: Uint32Array.from(triangles) };
}
const place = (mesh, k) => [0, 1, 2].map((c) => (mesh.places[k * 4 + c] / 65535) * BOX_SIZE + BOX_LOW[c]);

beforeAll(thinningReady);

test('corners shared by squares become one', () => {
  const { vertices, triangles } = sheet(10);
  expect(weld(vertices, triangles).positions.length / 3).toBe(11 * 11);
});

test('a flat sheet needs few triangles and keeps its size, normal, material and part', () => {
  const { vertices, triangles } = sheet(32);
  const mesh = thin(weld(vertices, triangles), 0.0008);
  expect(mesh.indices.length / 3).toBeLessThan(20);
  const all = Array.from(mesh.normals, (_, k) => place(mesh, k));
  for (const c of [0, 2]) {
    expect(Math.min(...all.map((p) => p[c]))).toBeCloseTo(0, 3);
    expect(Math.max(...all.map((p) => p[c]))).toBeCloseTo(1, 3);
  }
  expect(new Set(mesh.normals)).toEqual(new Set([32767 << 16]));
  expect(new Set(Array.from(mesh.normals, (_, k) => mesh.places[k * 4 + 3]))).toEqual(new Set([kindOf(5, 7)]));
});

test('the border between two materials stays where it is', () => {
  const { vertices, triangles } = sheet(32, { material: (i) => (i < 11 ? 5 : 6) });
  const mesh = thin(weld(vertices, triangles), 0.004);
  for (let k = 0; k < mesh.indices.length; k += 3) {
    const corners = [...mesh.indices.subarray(k, k + 3)];
    const materials = new Set(corners.map((i) => materialOf(mesh.places[i * 4 + 3])));
    expect(materials.size).toBe(1);
    for (const i of corners) {
      const x = place(mesh, i)[0];
      if (materials.has(5)) expect(x).toBeLessThan(11 / 32 + 1e-3);
      else expect(x).toBeGreaterThan(11 / 32 - 1e-3);
    }
  }
});

test('a wave higher than the error stays, a lower one goes', () => {
  const count = (h) => {
    const { vertices, triangles } = sheet(32, { height: (x) => h * Math.sin(x * 12) });
    return thin(weld(vertices, triangles), 0.0008).indices.length;
  };
  expect(count(0.05)).toBeGreaterThan(4 * count(0.0001));
});

test('what is smaller than the error leaves nothing', () => {
  const { vertices, triangles } = sheet(2);
  const f = new Float32Array(vertices.buffer);
  for (let k = 0; k < vertices.length; k += 8) for (let c = 0; c < 3; c++) f[k + c] *= 0.0005;
  expect(thin(weld(vertices, triangles), 0.004)).toBeNull();
});

test('the disc does not replace the wheel it turns with', () => {
  expect(keyOf({ group: 'wheels', part: 40, kind: 'solid' })).not.toBe(keyOf({ group: 'brakes', part: 40, kind: 'solid' }));
});

test('part and material still fit into sixteen bits', () => {
  expect(PART_COUNT).toBeLessThanOrEqual(partOf(0xffff) + 1);
  // The labels of the drive mode, 90 to 96, are materials here too.
  expect(Math.max(...Object.values(MaterialId))).toBeLessThan(90);
  expect(96).toBeLessThanOrEqual(materialOf(0xffff));
});

test('long edges are cut in halves, without a gap and with the area kept', () => {
  const { vertices, triangles } = sheet(32);
  const mesh = divided(thin(weld(vertices, triangles), 0.0008), 0.1);
  const edges = new Set();
  let area = 0;
  for (let i = 0; i < mesh.indices.length; i += 3) {
    const [a, b, c] = mesh.indices.subarray(i, i + 3);
    const [p, q, r] = [a, b, c].map((k) => place(mesh, k));
    area += ((q[2] - p[2]) * (r[0] - p[0]) - (q[0] - p[0]) * (r[2] - p[2])) / 2;
    for (const [s, t] of [[a, b], [b, c], [c, a]]) {
      expect(Math.hypot(...place(mesh, s).map((v, k) => v - place(mesh, t)[k]))).toBeLessThan(0.1005);
      edges.add(`${s} ${t}`);
    }
  }
  expect(Math.abs(area)).toBeCloseTo(1, 2);
  // An edge without its opposite lies on the rim.
  const onRim = (k, c, side) => Math.abs(place(mesh, k)[c] - side) < 0.001;
  for (const key of edges) {
    const [s, t] = key.split(' ').map(Number);
    if (!edges.has(`${t} ${s}`)) expect([0, 2].some((c) => [0, 1].some((side) => onRim(s, c, side) && onRim(t, c, side)))).toBe(true);
  }
  expect(new Set(mesh.normals).size).toBe(1);
});

test('between the corners of large triangles the normals are those of the real surface', () => {
  const HEIGHT = 0.004;
  const normal = (x, z) => [-9 * HEIGHT * Math.cos(9 * x) * Math.sin(7 * z), 1, -7 * HEIGHT * Math.sin(9 * x) * Math.cos(7 * z)];
  const { vertices, triangles } = sheet(64, { height: (x, z) => HEIGHT * Math.sin(9 * x) * Math.sin(7 * z), material: () => MaterialId.alcantara_black });
  const f = new Float32Array(vertices.buffer);
  for (let k = 0; k < vertices.length; k += 8) vertices[k + 3] = octEncode(...normal(f[k], f[k + 2]));
  const mesh = thin(weld(vertices, triangles), 0.0012);
  expect(mesh.indices.length).toBeLessThan(triangles.length / 20);
  const n = new Float32Array(9);
  let [sum, area] = [0, 0];
  for (let i = 0; i < mesh.indices.length; i += 3) {
    const own = [...mesh.indices.subarray(i, i + 3)];
    own.forEach((k, c) => octDecode(mesh.normals[k], 1, n, c * 3));
    const [p, q, r] = own.map((k) => place(mesh, k));
    const size = Math.abs((q[2] - p[2]) * (r[0] - p[0]) - (q[0] - p[0]) * (r[2] - p[2])) / 2;
    const real = normal((p[0] + q[0] + r[0]) / 3, (p[2] + q[2] + r[2]) / 3);
    const l = Math.hypot(...real);
    sum += size * Math.hypot(...real.map((v, c) => v / l - (n[c] + n[c + 3] + n[c + 6]) / 3));
    area += size;
  }
  // With the old normals of the corners that are left it is 0.0166.
  expect(sum / area).toBeLessThan(0.0148);
});
