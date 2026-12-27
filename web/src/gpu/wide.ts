// Turns the packer's binary BVHs into compressed 8-wide ones (after Ylitie, Karras and Laine 2017) and says in which
// order their leaves need the triangles. A ray then touches a third of the memory it would otherwise.
import type { SceneGeometry } from '../contracts';
import { VERTEX_STRIDE } from '../generated/abi';

export const WIDE_NODE_WORDS = 20;
/** A triangle on the graphics card: first corner and its number, then the two edges, three vec4; see fill_triangles.wgsl. */
export const TRIANGLE_WORDS = 8;
const WIDTH = 8;
/** A leaf slot counts its triangles in three unary bits. */
const MAX_LEAF = 3;

export interface WideBvh {
  nodes: Uint32Array<ArrayBuffer>;
  /** The triangle at every place in the leaves. */
  order: Uint32Array<ArrayBuffer>;
  /** Root node of every geometry range. */
  roots: Uint32Array;
}

function grown(a: Uint32Array<ArrayBuffer>, words: number): Uint32Array<ArrayBuffer> {
  if (words <= a.length) return a;
  const b = new Uint32Array(Math.max(words, Math.ceil(a.length * 1.6)));
  b.set(a);
  return b;
}

const least = [0, 0, 0];
const most = [0, 0, 0];
/** Fills `least` and `most` with the box around `count` children. */
function around(count: number, lo: ArrayLike<number>, hi: ArrayLike<number>): void {
  least.fill(Infinity);
  most.fill(-Infinity);
  for (let k = 0; k < count; k++) {
    for (let a = 0; a < 3; a++) {
      if (lo[k * 3 + a] < least[a]) least[a] = lo[k * 3 + a];
      if (hi[k * 3 + a] > most[a]) most[a] = hi[k * 3 + a];
    }
  }
}

/** Children sit in the slot that faces their corner, so a ray's octant alone gives the visiting order. */
export function slotsOf(count: number, lo: ArrayLike<number>, hi: ArrayLike<number>, slots: Int8Array): void {
  around(count, lo, hi);
  slots.fill(-1);
  let taken = 0;
  for (let n = 0; n < count; n++) {
    let best = Infinity;
    let bestChild = 0;
    let bestSlot = 0;
    for (let k = 0; k < count; k++) {
      if (slots[k] >= 0) continue;
      const x = lo[k * 3] + hi[k * 3] - least[0] - most[0];
      const y = lo[k * 3 + 1] + hi[k * 3 + 1] - least[1] - most[1];
      const z = lo[k * 3 + 2] + hi[k * 3 + 2] - least[2] - most[2];
      for (let s = 0; s < WIDTH; s++) {
        if (taken & (1 << s)) continue;
        const cost = (s & 4 ? -x : x) + (s & 2 ? -y : y) + (s & 1 ? -z : z);
        if (cost < best) { best = cost; bestChild = k; bestSlot = s; }
      }
    }
    slots[bestChild] = bestSlot;
    taken |= 1 << bestSlot;
  }
}

/** Writes origin, scale and the children's boxes of the node that starts at word `at`. */
export function packNode(words: Uint32Array<ArrayBuffer>, at: number, count: number, lo: ArrayLike<number>, hi: ArrayLike<number>, slots: Int8Array): void {
  around(count, lo, hi);
  const floats = new Float32Array(words.buffer, at * 4, 3);
  const bytes = new Uint8Array(words.buffer, at * 4, WIDE_NODE_WORDS * 4);
  for (let a = 0; a < 3; a++) {
    floats[a] = least[a];
    const exponent = Math.max(-100, Math.ceil(Math.log2(Math.max((most[a] - least[a]) * 1.0001, 1e-12) / 255)));
    const scale = 2 ** exponent;
    bytes[12 + a] = exponent + 127;
    for (let k = 0; k < count; k++) {
      bytes[32 + a * 8 + slots[k]] = Math.max(0, Math.floor((lo[k * 3 + a] - least[a]) / scale - 1e-3));
      bytes[56 + a * 8 + slots[k]] = Math.min(255, Math.ceil((hi[k * 3 + a] - least[a]) / scale + 1e-3));
    }
  }
}

export function buildWide({ vertices, indices, nodes, ranges }: SceneGeometry): WideBvh {
  const box = new Float32Array(nodes.buffer, nodes.byteOffset, nodes.byteLength / 4);
  const link = new Uint32Array(nodes.buffer, nodes.byteOffset, nodes.byteLength / 4);
  const vertex = new Float32Array(vertices.buffer, vertices.byteOffset, vertices.byteLength / 4);
  const stride = VERTEX_STRIDE / 4;

  const triangleCount = indices.length / 3;
  const order = new Uint32Array(triangleCount);
  let out = new Uint32Array(Math.max(1, Math.ceil(triangleCount / 4)) * WIDE_NODE_WORDS);
  let outBytes = new Uint8Array(out.buffer);
  /** What each wide node is made from: a binary node, or `~(triangle * 4 + count - 1)` for part of a leaf. */
  let source = new Uint32Array(1024);
  let nodeCount = 0;
  let written = 0;

  const refs = new Int32Array(WIDTH);
  const slots = new Int8Array(WIDTH);
  const area = new Float64Array(WIDTH);
  const lo = new Float64Array(WIDTH * 3);
  const hi = new Float64Array(WIDTH * 3);
  let firstTriangle = 0;
  let firstNode = 0;

  const isLeaf = (ref: number): boolean => ref < 0 || link[ref * 8 + 7] > 0;
  const leafCount = (ref: number): number => (ref < 0 ? (~ref & 3) + 1 : link[ref * 8 + 7]);
  const leafFirst = (ref: number): number => (ref < 0 ? ~ref >>> 2 : firstTriangle + link[ref * 8 + 3]);

  /** Puts `ref` with its bounds into work slot `k`. */
  const place = (k: number, ref: number): void => {
    refs[k] = ref;
    if (ref >= 0) {
      for (let a = 0; a < 3; a++) {
        lo[k * 3 + a] = box[ref * 8 + a];
        hi[k * 3 + a] = box[ref * 8 + 4 + a];
      }
    } else {
      const first = leafFirst(ref) * 3;
      const last = first + leafCount(ref) * 3;
      for (let a = 0; a < 3; a++) {
        let low = Infinity;
        let high = -Infinity;
        for (let i = first; i < last; i++) {
          const x = vertex[indices[i] * stride + a];
          if (x < low) low = x;
          if (x > high) high = x;
        }
        lo[k * 3 + a] = low;
        hi[k * 3 + a] = high;
      }
    }
    // Only slots that can still be opened compete for expansion.
    const open = !isLeaf(ref) || leafCount(ref) > MAX_LEAF;
    const x = hi[k * 3] - lo[k * 3];
    const y = hi[k * 3 + 1] - lo[k * 3 + 1];
    const z = hi[k * 3 + 2] - lo[k * 3 + 2];
    area[k] = open ? x * y + y * z + z * x : -1;
  };
  const halves = (ref: number): [number, number] => {
    if (!isLeaf(ref)) {
      const left = firstNode + link[ref * 8 + 3];
      return [left, left + 1];
    }
    const [first, count] = [leafFirst(ref), leafCount(ref)];
    const cut = count >> 1;
    return [~(first * 4 + cut - 1), ~((first + cut) * 4 + count - cut - 1)];
  };

  const roots = new Uint32Array(ranges.length);
  ranges.forEach((range, r) => {
    firstTriangle = range.firstIndex / 3;
    firstNode = range.firstNode;
    roots[r] = nodeCount;
    source = grown(source, nodeCount + 1);
    source[nodeCount++] = firstNode;
    for (let node = roots[r]; node < nodeCount; node++) {
      const from = source[node] | 0;
      let count = 0;
      if (isLeaf(from) && leafCount(from) <= MAX_LEAF) {
        place(count++, from);
      } else {
        const [a, b] = halves(from);
        place(count++, a);
        place(count++, b);
      }
      while (count < WIDTH) {
        let best = -1;
        for (let k = 0; k < count; k++) if (area[k] >= 0 && (best < 0 || area[k] > area[best])) best = k;
        if (best < 0) break;
        const [a, b] = halves(refs[best]);
        place(best, a);
        place(count++, b);
      }

      slotsOf(count, lo, hi, slots);

      const at = node * WIDE_NODE_WORDS;
      if (at + WIDE_NODE_WORDS > out.length) {
        out = grown(out, at + WIDE_NODE_WORDS);
        outBytes = new Uint8Array(out.buffer);
      }
      const byte = at * 4;
      packNode(out, at, count, lo, hi, slots);
      let inner = 0;
      out[at + 4] = nodeCount;
      out[at + 5] = written;
      let local = 0;
      // Children are stored in slot order: their address is the number of inner slots below them.
      for (let s = 0; s < WIDTH; s++) {
        const k = slots.indexOf(s);
        if (k < 0) continue;
        const ref = refs[k];
        if (isLeaf(ref) && leafCount(ref) <= MAX_LEAF) {
          const n = leafCount(ref);
          outBytes[byte + 24 + s] = (((1 << n) - 1) << 5) | local;
          const first = leafFirst(ref);
          for (let i = 0; i < n; i++) {
            order[written] = first + i;
            written++;
            local++;
          }
        } else {
          inner |= 1 << s;
          outBytes[byte + 24 + s] = (1 << 5) | (24 + s);
          source = grown(source, nodeCount + 1);
          source[nodeCount++] = ref;
        }
      }
      outBytes[byte + 15] = inner;
    }
  });
  return { nodes: out.slice(0, Math.max(1, nodeCount) * WIDE_NODE_WORDS), order, roots };
}
