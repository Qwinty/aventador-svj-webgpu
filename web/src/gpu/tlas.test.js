import { expect, test } from 'bun:test';
import { PART_COUNT, XRAY_ROLE } from '../generated/abi';
import { PIECE_OF } from '../departure';
import { markOf } from './join';
import { outOfView } from './math';
import { Tlas } from './tlas';

let seed = 7;
const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
const between = (a, b) => a + (b - a) * random();

const ranges = Array.from({ length: PART_COUNT }, (_, part) => {
  const c = [between(-1, 1), between(0, 1), between(-2.5, 2.5)];
  const h = [0, 1, 2].map(() => between(0.02, 0.4));
  return { part, root: part * 10, min: c.map((v, a) => v - h[a]), max: c.map((v, a) => v + h[a]) };
});
const trees = ranges.map(({ part, root, min, max }) => ({ part, root, pieces: [{ piece: PIECE_OF[part], part, roles: 1 << XRAY_ROLE[part], min, max }] }));

/** Every part turned about Y and moved. */
function poses(turn, shift) {
  const pose = new Float32Array(PART_COUNT * 16);
  for (let p = 0; p < PART_COUNT; p++) {
    const [c, s] = [Math.cos(turn * p), Math.sin(turn * p)];
    pose.set([c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, shift * p, shift, 0, 1], p * 16);
  }
  return pose;
}
const corners = ({ min, max }) => Array.from({ length: 8 }, (_, k) => [k & 1 ? max[0] : min[0], k & 2 ? max[1] : min[1], k & 4 ? max[2] : min[2]]);
const placed = (pose, m, p) => [0, 1, 2].map((a) => pose[m + a] * p[0] + pose[m + 4 + a] * p[1] + pose[m + 8 + a] * p[2] + pose[m + 12 + a]);

/** Follows the tree from its root and checks that each box holds everything below it. */
function check(tlas, pose) {
  const u32 = new Uint32Array(tlas.nodes.buffer);
  const info = new Uint32Array(tlas.instances.buffer);
  const seen = new Set();
  const visit = (node, above) => {
    const at = node * 8;
    const boxes = [...above, [tlas.nodes.slice(at, at + 3), tlas.nodes.slice(at + 4, at + 7)]];
    if (u32[at + 7] === 0) { visit(u32[at + 3], boxes); visit(u32[at + 3] + 1, boxes); return; }
    const part = info[u32[at + 3] * 16 + 13];
    seen.add(part);
    for (const corner of corners(ranges[part])) {
      const p = placed(pose, part * 16, corner);
      for (const [lo, hi] of boxes) for (let a = 0; a < 3; a++) { expect(p[a]).toBeGreaterThan(lo[a] - 1e-5); expect(p[a]).toBeLessThan(hi[a] + 1e-5); }
    }
  };
  visit(0, []);
  expect(seen.size).toBe(tlas.instanceCount);
}

test('the tree holds every part while parts move a little, a lot, and back', () => {
  const tlas = new Tlas(trees);
  for (const [turn, shift] of [[0, 0], [0, 0.0001], [0.001, 0.0002], [0.3, 0.02], [0, 0]]) {
    const pose = poses(turn, shift);
    tlas.build(pose, 0, true);
    check(tlas, pose);
  }
});

test('the tree is the same whatever was drawn before', () => {
  const [used, fresh] = [new Tlas(trees), new Tlas(trees)];
  for (const [turn, shift] of [[0, 0], [0.3, 0.02], [0.301, 0.0201]]) used.build(poses(turn, shift), 0, true);
  fresh.build(poses(0.301, 0.0201), 0, true);
  expect(used.nodes).toEqual(fresh.nodes);
});

test('looking inside brings other parts into the same tree and takes the casings out', () => {
  const tlas = new Tlas(trees);
  const pose = poses(0, 0);
  const counts = [[0, true], [1, true], [1, false], [0, true]].map(([inside, seeThrough]) => { tlas.build(pose, inside, seeThrough); check(tlas, pose); return tlas.instanceCount; });
  expect(counts[1]).toBeGreaterThan(counts[2]);
  expect(counts[3]).toBe(counts[0]);
});

/** One tree over parts that leave with the given pieces, with the given roles. */
const tree = (i, ...pieces) => ({ part: i, root: i, pieces: pieces.map(([piece, roles], k) => ({ piece, part: i * 4 + k, roles, min: ranges[i * 4 + k].min, max: ranges[i * 4 + k].max })) });
const [CASING, SOLID, INSIDE] = [2, 4, 8];
const instances = (tlas) => { const w = new Uint32Array(tlas.instances.buffer); return Array.from({ length: tlas.instanceCount }, (_, i) => ({ part: w[i * 16 + 13], hidden: w[i * 16 + 15] })); };

test('a tree of several roles stays as long as rays may meet one of them, and says which are hidden', () => {
  const tlas = new Tlas([tree(0, [-1, CASING]), tree(1, [-1, CASING | SOLID]), tree(2, [-1, INSIDE])]);
  const drawn = (inside, seeThrough) => { tlas.build(poses(0, 0), inside, seeThrough); return instances(tlas).map((i) => i.hidden); };
  expect(drawn(0, true)).toEqual([0, 0]);
  expect(drawn(1, true)).toEqual([0, 0, 0]);
  expect(drawn(1, false)).toEqual([CASING, 0]);
  // Half way the casings go from wall to glass for the rays.
  expect(drawn(0.4, false)).toEqual([0, 0, 0]);
});

test('pieces of a tree: together at home, each for itself once it moves, not at all when gone', () => {
  const tlas = new Tlas([tree(0, [0, SOLID], [-1, SOLID], [1, SOLID]), tree(1, [1, SOLID])]);
  const build = (gone, moved) => { tlas.build(poses(0, 0), 1, true, gone, moved); return instances(tlas); };
  const [stays, a, b] = [-1, 0, 1].map(markOf);
  // A tree says only what is hidden of its own: where that is nothing, rays need not look at the notes in its nodes.
  expect(build(0, 0)).toEqual([{ part: 0, hidden: 0 }, { part: 4, hidden: 0 }]);
  // Piece 0 is on its way: what is left at home has the matrix of a part that is there.
  expect(build(0, 1)).toEqual([{ part: 1, hidden: a }, { part: 0, hidden: stays | b }, { part: 4, hidden: 0 }]);
  expect(build(1, 1)).toEqual([{ part: 1, hidden: a }, { part: 4, hidden: 0 }]);
  expect(build(3, 3)).toEqual([{ part: 1, hidden: a | b }]);
});

test('a part with an empty matrix is not there, and is met again as soon as it has come', () => {
  const tlas = new Tlas([tree(0, [-1, SOLID]), tree(1, [-1, SOLID])]);
  const build = (pose) => { tlas.build(pose, 0, true); return instances(tlas).map((i) => i.part); };
  const without = poses(0, 0);
  without.fill(0, 4 * 16, 5 * 16);
  expect([build(without), build(poses(0, 0)), build(without)]).toEqual([[0], [0, 4], [0]]);
});

test('a box is out of view exactly when all its corners lie beyond one side', () => {
  let hidden = 0;
  for (let i = 0; i < 4000; i++) {
    const view = Float32Array.from({ length: 16 }, () => between(-1, 1));
    const pose = poses(between(0, 3), between(-0.02, 0.02));
    const part = i % PART_COUNT;
    const clip = corners(ranges[part]).map((c) => { const p = placed(pose, part * 16, c); return [0, 1, 3].map((row) => view[row] * p[0] + view[4 + row] * p[1] + view[8 + row] * p[2] + view[12 + row]); });
    const sides = [([x, , w]) => x + w, ([x, , w]) => w - x, ([, y, w]) => y + w, ([, y, w]) => w - y, ([, , w]) => w];
    const far = sides.map((side) => Math.max(...clip.map(side)));
    if (far.some((v) => Math.abs(v) < 1e-5)) continue;
    const expected = far.some((v) => v < 0);
    hidden += expected ? 1 : 0;
    expect(outOfView(view, pose, part * 16, ranges[part].min, ranges[part].max)).toBe(expected);
  }
  expect(hidden).toBeGreaterThan(100);
});
