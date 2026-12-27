// What lies below a node of a ray tree, noted in the node itself: which pieces of the body, or what stays, and whether
// anything there is not a casing. A ray that passes some of it by turns round at the first node with nothing else below
// it. The note takes the upper bits of the two references of a node, which need no more than 22 and 24 (bvh.wgsl).
import { CASING, PIECE_OF } from '../departure';
import { XRAY_ROLE } from '../generated/abi';
import { WIDE_NODE_WORDS } from './wide';

const NODE_BITS = 22;
const TRIANGLE_BITS = 24;
/** Bits of the note that fit beside the reference to the nodes; the others go beside the one to the triangles. */
const FIRST = 32 - NODE_BITS;
/** Behind one bit for what stays and one for each piece. */
const NO_CASING = 1 << 16;

export const MOST_NODES = 2 ** NODE_BITS;
export const MOST_TRIANGLES = 2 ** TRIANGLE_BITS;

/** The note for triangles of one part. */
export const belowOf = (part: number): number => (1 << (PIECE_OF[part] + 1)) | (XRAY_ROLE[part] === CASING ? 0 : NO_CASING);

/** Adds `note` to the node that starts at word `at`. */
export function noteBelow(words: Uint32Array, at: number, note: number): void {
  words[at + 4] |= note << NODE_BITS;
  words[at + 5] |= (note >>> FIRST) << TRIANGLE_BITS;
}
export const readBelow = (words: Uint32Array, at: number): number => (words[at + 4] >>> NODE_BITS) | ((words[at + 5] >>> TRIANGLE_BITS) << FIRST);

/** Notes for a whole tree, from the leaves up: children come after their parent. `noteAt`: the note of the triangle at a
 *  place in the leaves. */
export function noteTree(nodes: Uint32Array<ArrayBuffer>, noteAt: (place: number) => number): void {
  const bytes = new Uint8Array(nodes.buffer, nodes.byteOffset, nodes.byteLength);
  for (let at = nodes.length - WIDE_NODE_WORDS; at >= 0; at -= WIDE_NODE_WORDS) {
    const inner = bytes[at * 4 + 15];
    let child = nodes[at + 4] * WIDE_NODE_WORDS;
    let note = 0;
    for (let s = 0; s < 8; s++) {
      if (inner & (1 << s)) {
        note |= readBelow(nodes, child);
        child += WIDE_NODE_WORDS;
        continue;
      }
      const slot = bytes[at * 4 + 24 + s];
      // Its triangles are counted in three unary bits.
      for (let place = nodes[at + 5] + (slot & 31), n = slot >> 5; n; n >>= 1, place++) note |= noteAt(place);
    }
    noteBelow(nodes, at, note);
  }
}
