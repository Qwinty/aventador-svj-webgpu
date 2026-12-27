import { expect, test } from 'bun:test';
import { PIECE_OF } from '../departure';
import { MOVES_WITH, PartId, XRAY_ROLE } from '../generated/abi';
import { belowOf, noteBelow, noteTree, readBelow } from './below';
import { joinTrees, treeSets } from './join';
import { layOut, Room } from './trees';
import { packNode, slotsOf, WIDE_NODE_WORDS } from './wide';

let seed = 11;
const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;

/** A tree of two levels: a root with `width` inner children, each with one triangle. */
function tree(first, triangle, width, centre) {
  const words = new Uint32Array((width + 1) * WIDE_NODE_WORDS);
  const bytes = new Uint8Array(words.buffer);
  const leaves = Array.from({ length: width }, () => { const c = centre.map((v) => v + random() - 0.5); return { lo: c.map((v) => v - 0.05), hi: c.map((v) => v + 0.05) }; });
  const slots = new Int8Array(8);
  const [lo, hi] = [leaves.flatMap((l) => l.lo), leaves.flatMap((l) => l.hi)];
  slotsOf(width, lo, hi, slots);
  packNode(words, 0, width, lo, hi, slots);
  words[4] = first + 1;
  const order = [...Array(width).keys()].sort((p, q) => slots[p] - slots[q]);
  order.forEach((k, i) => {
    bytes[15] |= 1 << slots[k];
    bytes[24 + slots[k]] = (1 << 5) | (24 + slots[k]);
    const at = (i + 1) * WIDE_NODE_WORDS;
    const only = new Int8Array(8).fill(-1);
    slotsOf(1, leaves[k].lo, leaves[k].hi, only);
    packNode(words, at, 1, leaves[k].lo, leaves[k].hi, only);
    words[at + 4] = 0xdead;
    words[at + 5] = triangle + i;
    bytes[at * 4 + 24 + only[0]] = 1 << 5;
  });
  const box = { min: [0, 1, 2].map((a) => Math.min(...leaves.map((l) => l.lo[a]))), max: [0, 1, 2].map((a) => Math.max(...leaves.map((l) => l.hi[a]))) };
  return { words, box, boxes: order.map((k) => leaves[k]) };
}
function group(parts) {
  const nodes = [];
  const ranges = [];
  const boxes = [];
  for (const [part, width] of parts) {
    const root = nodes.length / WIDE_NODE_WORDS;
    const t = tree(root, boxes.length, width, [random() * 2, random(), random() * 4]);
    ranges.push({ part, root, firstIndex: boxes.length * 3, indexCount: width * 3, ...t.box });
    nodes.push(...t.words);
    boxes.push(...t.boxes.map((b) => ({ ...b, part })));
  }
  return { upload: { nodes: Uint32Array.from(nodes), order: Uint32Array.from(boxes.keys()), indices: new Uint32Array(boxes.length * 3), ranges }, boxes };
}

test('joined trees hold every triangle once, inside every box on the way', () => {
  const made = [
    group([[PartId.ShellStatic, 8], [PartId.DoorL, 5], [PartId.GlazingStatic, 7]]),
    group([[PartId.EngineBayTrim, 6], [PartId.InteriorStatic, 8]]),
    group([[PartId.ShellStatic, 3], [PartId.LampStatic, 1]]),
  ];
  const groups = made.map((m) => m.upload);
  const sets = treeSets(groups);
  const plan = layOut(sets, groups, new Map(), () => true, { nodes: { size: 1e6 }, triangles: { size: 1e6 } });
  // What `Trees` uploads.
  const all = Array(plan.end.nodes * WIDE_NODE_WORDS).fill(0);
  const places = [];
  groups.forEach((g, i) => g.ranges.forEach((r, k) => {
    const shift = plan.shifts[i][k];
    const { at, size } = plan.nodesOf(i, k);
    for (let n = at; n < at + size; n++) {
      const copy = g.nodes.slice(n * WIDE_NODE_WORDS, (n + 1) * WIDE_NODE_WORDS);
      copy[4] += shift.node;
      copy[5] += shift.triangle;
      noteBelow(copy, 0, belowOf(r.part));
      copy.forEach((w, q) => { all[(n + shift.node) * WIDE_NODE_WORDS + q] = w; });
    }
    for (let t = r.firstIndex / 3; t < (r.firstIndex + r.indexCount) / 3; t++) places[t + shift.triangle] = made[i].boxes[t];
  }));
  const trees = sets.map((set) => {
    const { root, nodes } = joinTrees(set, groups, (i, k) => plan.shifts[i][k], all.length / WIDE_NODE_WORDS);
    all.push(...nodes);
    return { ...set, root };
  });
  const words = Uint32Array.from(all);
  const bytes = new Uint8Array(words.buffer);
  const floats = new Float32Array(words.buffer);
  const boxes = places;
  const seen = new Map();
  /** Returns what lies below, which the node has to know. */
  const visit = (tree, node, above) => {
    const at = node * WIDE_NODE_WORDS;
    let inner = 0;
    let below = 0;
    for (let s = 0; s < 8; s++) {
      const kind = bytes[at * 4 + 24 + s];
      if (kind === 0) continue;
      const edge = (from) => [0, 1, 2].map((a) => floats[at + a] + bytes[at * 4 + from + a * 8 + s] * 2 ** (bytes[at * 4 + 12 + a] - 127));
      const path = [...above, [edge(32), edge(56)]];
      if (bytes[at * 4 + 15] & (1 << s)) { below |= visit(tree, (words[at + 4] & 0x3fffff) + inner++, path); continue; }
      const t = (words[at + 5] & 0xffffff) + (kind & 31);
      below |= belowOf(boxes[t].part);
      expect(seen.has(t)).toBe(false);
      seen.set(t, tree);
      for (const [lo, hi] of path) for (let a = 0; a < 3; a++) { expect(boxes[t].lo[a]).toBeGreaterThan(lo[a] - 1e-6); expect(boxes[t].hi[a]).toBeLessThan(hi[a] + 1e-6); }
      expect(MOVES_WITH[boxes[t].part]).toBe(MOVES_WITH[tree.part]);
      expect(tree.roles & (1 << XRAY_ROLE[boxes[t].part])).not.toBe(0);
    }
    expect(readBelow(words, at)).toBe(below);
    return below;
  };
  for (const t of trees) visit(t, t.root, [[t.min, t.max]]);
  expect(seen.size).toBe(38);
  // The door, and everything else.
  expect(trees.length).toBe(2);
});

test('a finished tree learns from its leaves what lies below each node', () => {
  const { words } = tree(0, 0, 6, [0, 0, 0]);
  const parts = [PartId.DoorL, PartId.DoorL, PartId.Tub, PartId.SuspensionStatic, PartId.ShellStatic, PartId.DoorR];
  // The builder counts references below a leaf as nothing.
  for (let at = WIDE_NODE_WORDS; at < words.length; at += WIDE_NODE_WORDS) words[at + 4] = 0;
  const before = words.slice();
  noteTree(words, (place) => belowOf(parts[place]));
  parts.forEach((part, i) => expect(readBelow(words, (i + 1) * WIDE_NODE_WORDS)).toBe(belowOf(part)));
  expect(readBelow(words, 0)).toBe(parts.reduce((all, part) => all | belowOf(part), 0));
  expect(words[4] & 0x3fffff).toBe(before[4]);
  expect(words[5] & 0xffffff).toBe(before[5]);
});

test('a tree knows its pieces with a box for each', () => {
  const box = (part, x) => ({ part, indexCount: 3, min: [x, 0, 0], max: [x + 1, 1, 1] });
  const [set] = treeSets([{ ranges: [box(PartId.ShellStatic, 0), box(PartId.SuspensionStatic, 5), box(PartId.InteriorStatic, 3), box(PartId.GlazingStatic, 8)] }]);
  expect(set.pieces.map(({ piece, part, min, max }) => [piece, part, min[0], max[0]])).toEqual([
    [PIECE_OF[PartId.ShellStatic], PartId.ShellStatic, 0, 4], [-1, PartId.SuspensionStatic, 5, 6], [PIECE_OF[PartId.GlazingStatic], PartId.GlazingStatic, 8, 9]]);
});

test('a better tree finds room beside the one it replaces, set after set', () => {
  const groups = [group([[PartId.ShellStatic, 8], [PartId.DoorL, 5]]), group([[PartId.InteriorStatic, 8], [PartId.DoorR, 4]])].map((m) => m.upload);
  const sets = treeSets(groups);
  const { gap, blocks, end } = layOut(sets, groups, new Map(), () => true, { nodes: { size: 1e6 }, triangles: { size: 1e6 } });
  const room = new Room(gap.triangles);
  const taken = blocks.map((b) => ({ ...b.triangles }));
  sets.forEach((set, i) => {
    const size = Math.floor(set.triangles * 1.25);
    const at = room.take(size);
    expect(at).not.toBe(null);
    expect(at + size).toBeLessThanOrEqual(end.triangles);
    for (const t of taken) expect(at >= t.at + t.size || at + size <= t.at).toBe(true);
    room.give(taken[i].at, taken[i].size);
    taken[i] = { at, size };
  });
  // Nothing to improve: nothing is kept free. No room for a gap: none either.
  expect(layOut(sets, groups, new Map(), () => false, { nodes: { size: 1e6 }, triangles: { size: 1e6 } }).gap).toEqual({ nodes: 0, triangles: 0 });
  expect(layOut(sets, groups, new Map(), () => true, { nodes: { size: 1e6 }, triangles: { size: 30 } }).gap).toEqual({ nodes: 0, triangles: 0 });
});

test('kept trees take the place of those the groups bring', () => {
  const groups = [group([[PartId.ShellStatic, 8], [PartId.DoorL, 5]])].map((m) => m.upload);
  const sets = treeSets(groups);
  const kept = { part: sets[0].part, triangles: sets[0].triangles, nodes: new Uint32Array(3 * WIDE_NODE_WORDS), order: new Uint32Array(11) };
  const { gap, blocks, end } = layOut(sets, groups, new Map([[kept.part, kept]]), ({ part }) => part === sets[1].part, { nodes: { size: 1e6 }, triangles: { size: 1e6 } });
  expect(blocks[0].nodes.size).toBe(3);
  expect(blocks[0].triangles.size).toBe(11);
  expect(gap.triangles).toBeGreaterThan(4);
  expect(end.triangles).toBe(gap.triangles + 11 + sets[1].triangles);
});

test('what comes later lies behind everything that is there', () => {
  const groups = [group([[PartId.Crankshaft, 6], [PartId.Piston, 4]])].map((m) => m.upload);
  const nothing = { nodes: { at: 0, size: 0 }, triangles: { at: 0, size: 0 } };
  const first = layOut(treeSets(groups), groups, new Map(), () => false, nothing);
  const later = layOut(treeSets(groups), groups, new Map(), () => false, nothing, { nodes: 100, triangles: 1000 });
  expect(later.end).toEqual({ nodes: first.end.nodes + 100, triangles: first.end.triangles + 1000 });
  expect(later.shifts[0]).toEqual(first.shifts[0].map(({ node, triangle }) => ({ node: node + 100, triangle: triangle + 1000 })));
});
