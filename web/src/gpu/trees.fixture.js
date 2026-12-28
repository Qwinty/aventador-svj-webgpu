// Small ray trees for tests.
import { packNode, slotsOf, WIDE_NODE_WORDS } from './wide';

let seed = 11;
/** Always the same numbers. */
export const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;

/** A tree of two levels: a root with `width` inner children, each with one triangle. */
export function tree(first, triangle, width, centre) {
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
export function group(parts) {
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
