// One ray tree for all parts that always move together. Every build group brings a finished tree per part; here the
// upper nodes of those trees are sorted anew, across parts and groups, and everything below them stays as it is. A
// ray then enters one tree where it had to look into several that overlap. Until the better trees of
// geometry/better.ts are there: those are built from all triangles of a set at once.
import type { GroupUpload, Vec3 } from '../contracts';
import { COMES, PIECE_OF } from '../departure';
import { MOVES_WITH, XRAY_ROLE } from '../generated/abi';
import { belowOf, noteBelow } from './below';
import { packNode, slotsOf, WIDE_NODE_WORDS } from './wide';

/** Role of what shows only when one looks inside. */
export const XRAY_ONLY = 3;
/** Roles come first in the marks of a triangle, then what stays with the mechanics and the pieces in which the body leaves. */
export const ROLES = 4;
/** The mark of a piece; -1 is what stays. */
export const markOf = (piece: number): number => 1 << (ROLES + 1 + piece);
/** What a triangle of a part is marked with, so that a ray can pass it by: its role and the piece it leaves with. */
export const marksOf = (part: number): number => (1 << XRAY_ROLE[part]) | markOf(PIECE_OF[part]);

/** What leaves together of the parts of one tree, or stays. */
export interface TreePiece { piece: number; /** One of its parts, for the matrix. */ part: number; roles: number; min: Vec3; max: Vec3 }

/** Parts that share one tree. */
export interface TreeSet {
  /** The first of them, for all. */
  part: number;
  /** The roles among them, one bit each. What shows only when one looks inside, or only without the body, has a tree of
   *  its own. */
  roles: number;
  pieces: TreePiece[];
  /** Where their triangles are: the range `range` of the group `group`. */
  members: { group: number; range: number }[];
  triangles: number;
  /** Box around them in the rest pose. */
  min: Vec3;
  max: Vec3;
}

/** A set with the place of its tree on the graphics card. */
export interface Tree { part: number; pieces: readonly TreePiece[]; triangles: number; root: number }

/** All sets, the largest first. */
export function treeSets(groups: readonly Pick<GroupUpload, 'ranges'>[]): TreeSet[] {
  const sets = new Map<string, TreeSet>();
  groups.forEach((g, group) => g.ranges.forEach(({ part, indexCount, min, max }, range) => {
    const key = `${MOVES_WITH[part]} ${XRAY_ROLE[part] === XRAY_ONLY} ${COMES.has(part)}`;
    const set = sets.get(key) ?? { part, roles: 0, pieces: [], members: [], triangles: 0, min: [Infinity, Infinity, Infinity], max: [-Infinity, -Infinity, -Infinity] };
    sets.set(key, set);
    set.members.push({ group, range });
    set.roles |= 1 << XRAY_ROLE[part];
    let own = set.pieces.find((p) => p.piece === PIECE_OF[part]);
    if (!own) set.pieces.push(own = { piece: PIECE_OF[part], part, roles: 0, min: [Infinity, Infinity, Infinity], max: [-Infinity, -Infinity, -Infinity] });
    own.roles |= 1 << XRAY_ROLE[part];
    set.triangles += indexCount / 3;
    for (const box of [set, own]) for (let a = 0; a < 3; a++) { box.min[a] = Math.min(box.min[a], min[a]); box.max[a] = Math.max(box.max[a], max[a]); }
  }));
  return [...sets.values()].sort((a, b) => b.triangles - a.triangles);
}

/** What has to be added to the references of a range's nodes, which count from the start of their group. */
export interface Shift { node: number; triangle: number }

const WIDTH = 8;
/** Trees are opened from the top until this many pieces lie on the table. */
const PIECES = 128;

interface Piece { words: Uint32Array; shift: Shift; /** What lies below it (below.ts). */ note: number; node: number; lo: number[]; hi: number[] }

const area = ({ lo, hi }: { lo: readonly number[]; hi: readonly number[] }): number => {
  const [x, y, z] = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
  return x * y + y * z + z * x;
};
const around = (pieces: readonly { lo: readonly number[]; hi: readonly number[] }[]) => ({
  lo: [0, 1, 2].map((a) => Math.min(...pieces.map((p) => p.lo[a]))),
  hi: [0, 1, 2].map((a) => Math.max(...pieces.map((p) => p.hi[a]))),
});

/** The children of a node with their boxes, or null when triangles hang on it. */
function childrenOf(piece: Piece): Piece[] | null {
  const { words, node } = piece;
  const at = node * WIDE_NODE_WORDS;
  const bytes = new Uint8Array(words.buffer, words.byteOffset + at * 4, WIDE_NODE_WORDS * 4);
  const floats = new Float32Array(words.buffer, words.byteOffset + at * 4, 3);
  const inner = bytes[15];
  const children: Piece[] = [];
  for (let s = 0; s < WIDTH; s++) {
    if (bytes[24 + s] === 0) continue;
    if (!(inner & (1 << s))) return null;
    const edge = (from: number) => [0, 1, 2].map((a) => floats[a] + bytes[from + a * 8 + s] * 2 ** (bytes[12 + a] - 127));
    children.push({ ...piece, node: words[at + 4] + children.length, lo: edge(32), hi: edge(56) });
  }
  return children;
}

/** Cuts `pieces` in two where a ray has the least to do. */
function halves(pieces: readonly Piece[]): [Piece[], Piece[]] {
  let best = { cost: Infinity, order: [...pieces], cut: pieces.length >> 1 };
  for (let a = 0; a < 3; a++) {
    const order = [...pieces].sort((p, q) => p.lo[a] + p.hi[a] - q.lo[a] - q.hi[a]);
    const sweep = (list: readonly Piece[]) => {
      const box = { lo: [Infinity, Infinity, Infinity], hi: [-Infinity, -Infinity, -Infinity] };
      return list.map((p) => {
        for (let k = 0; k < 3; k++) { box.lo[k] = Math.min(box.lo[k], p.lo[k]); box.hi[k] = Math.max(box.hi[k], p.hi[k]); }
        return area(box);
      });
    };
    const left = sweep(order);
    const right = sweep(order.toReversed()).reverse();
    for (let cut = 1; cut < order.length; cut++) {
      const cost = left[cut - 1] * cut + right[cut] * (order.length - cut);
      if (cost < best.cost) best = { cost, order, cut };
    }
  }
  return [best.order.slice(0, best.cut), best.order.slice(best.cut)];
}

/** Root of the tree over all members of a set, and the new nodes it needs, which are to lie from node `at` on. Call it
 * before anything shifts the references in `groups`. */
export function joinTrees(set: TreeSet, groups: readonly Pick<GroupUpload, 'nodes' | 'ranges'>[], shiftOf: (group: number, range: number) => Shift, at: number): { root: number; nodes: Uint32Array<ArrayBuffer> } {
  const table = set.members.map(({ group, range }): Piece => {
    const { part, root, min, max } = groups[group].ranges[range];
    return { words: groups[group].nodes, shift: shiftOf(group, range), note: belowOf(part), node: root, lo: [...min], hi: [...max] };
  });
  if (table.length === 1) return { root: table[0].node + table[0].shift.node, nodes: new Uint32Array(0) };

  const out: number[] = [];
  const reserve = (count: number): number => { const first = out.length / WIDE_NODE_WORDS; for (let i = 0; i < count * WIDE_NODE_WORDS; i++) out.push(0); return first; };
  /** Writes the node `to` with everything in `pieces` below it. */
  const write = (to: number, pieces: readonly Piece[]): void => {
    const below: Piece[][] = [[...pieces]];
    while (below.length < WIDTH) {
      let widest = -1;
      below.forEach((b, i) => { if (b.length > 1 && (widest < 0 || area(around(b)) > area(around(below[widest])))) widest = i; });
      if (widest < 0) break;
      below.splice(widest, 1, ...halves(below[widest]));
    }
    const boxes = below.map(around);
    const lo = boxes.flatMap((b) => b.lo);
    const hi = boxes.flatMap((b) => b.hi);
    const slots = new Int8Array(WIDTH);
    slotsOf(below.length, lo, hi, slots);
    const first = reserve(below.length);
    const node = new Uint32Array(WIDE_NODE_WORDS);
    noteBelow(node, 0, pieces.reduce((all, p) => all | p.note, 0));
    packNode(node, 0, below.length, lo, hi, slots);
    const bytes = new Uint8Array(node.buffer);
    node[4] += at + first;
    let next = first;
    for (let s = 0; s < WIDTH; s++) {
      const k = slots.indexOf(s);
      if (k < 0 || k >= below.length) continue;
      bytes[15] |= 1 << s;
      bytes[24 + s] = (1 << 5) | (24 + s);
      if (below[k].length > 1) {
        write(next, below[k]);
      } else {
        const { words, shift, note, node: from } = below[k][0];
        const copy = words.slice(from * WIDE_NODE_WORDS, (from + 1) * WIDE_NODE_WORDS);
        copy[4] += shift.node;
        copy[5] += shift.triangle;
        noteBelow(copy, 0, note);
        copy.forEach((w, i) => { out[next * WIDE_NODE_WORDS + i] = w; });
      }
      next++;
    }
    node.forEach((w, i) => { out[to * WIDE_NODE_WORDS + i] = w; });
  };

  const closed: Piece[] = [];
  while (table.length > 0 && table.length + closed.length < PIECES) {
    const [widest] = table.splice(table.reduce((best, p, i) => (area(p) > area(table[best]) ? i : best), 0), 1);
    const children = childrenOf(widest);
    if (children) table.push(...children); else closed.push(widest);
  }
  write(reserve(1), [...table, ...closed]);
  return { root: at, nodes: Uint32Array.from(out) };
}
