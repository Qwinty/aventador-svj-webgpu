// Top level of the BVH. Every part can move, so its boxes are renewed on the CPU every frame. The shape of the tree
// hangs on where the parts sit on the body, on a coarse grid: opening a door gives another tree, rocking and
// spinning wheels hardly ever do. It must not hang on earlier frames, because a blocked shadow ray keeps a little
// light by the first obstacle it finds, and which that is hangs on the tree.
import { CASING } from '../departure';
import { markOf, XRAY_ONLY, type Tree, type TreePiece } from './join';
import { PartId } from '../generated/abi';
import { writeInverseRows } from './math';

const INSTANCE_WORDS = 16;
const NODE_WORDS = 8;
/** `TOP_NODE_BITS` in bvh.wgsl. */
const MOST_NODES = 1 << 11;
/** Steps in which the tree notices that a part has moved on the body, in metres. */
const GRID = 0.1;

const rolesOf = (pieces: readonly TreePiece[]): number => pieces.reduce((bits, p) => bits | p.roles, 0);
const piecesOf = (pieces: readonly TreePiece[]): number => pieces.reduce((bits, p) => bits | markOf(p.piece), 0);
const has = (bits: number, piece: number): boolean => piece >= 0 && ((bits >> piece) & 1) === 1;

export class Tlas {
  readonly nodes: Float32Array<ArrayBuffer>;
  readonly instances: Float32Array<ArrayBuffer>;
  /** Live nodes after the last build; zero when nothing is visible. */
  nodeCount = 0;
  instanceCount = 0;
  private readonly nodesU32: Uint32Array;
  private readonly instancesU32: Uint32Array;
  private readonly lo: Float32Array;
  private readonly hi: Float32Array;
  /** Middle of every part on the body, in whole steps of the grid. */
  private readonly places: Float32Array;
  private readonly body = new Float32Array(12);
  /** Half the size of every instance. */
  private readonly halves: Float32Array;
  private builtFor = '';

  constructor(private readonly trees: readonly Tree[]) {
    // Each piece may be on its own way.
    const pieces = trees.flatMap((t) => t.pieces);
    const n = Math.max(1, pieces.length);
    if (2 * n > MOST_NODES) throw new Error(`The upper tree may get ${2 * n} nodes; rays remember only ${MOST_NODES}.`);
    this.nodes = new Float32Array(2 * n * NODE_WORDS);
    this.nodesU32 = new Uint32Array(this.nodes.buffer);
    this.instances = new Float32Array(n * INSTANCE_WORDS);
    this.instancesU32 = new Uint32Array(this.instances.buffer);
    this.lo = new Float32Array(n * 3);
    this.hi = new Float32Array(n * 3);
    this.places = new Float32Array(n * 3);
    this.halves = new Float32Array(n * 3);
  }

  /** `inside`: how far the casings have turned to glass. `seeThrough` keeps them for the camera all the same; rays that
   *  need not see them run faster without. `gone` and `moved`: pieces of the body, one bit each. The triangles of a gone
   *  one lie in trees with others and are passed by; one that has moved is met where it is now, in a second look into the
   *  same tree that sees nothing else. */
  build(pose: Float32Array, inside: number, seeThrough: boolean, gone = 0, moved = 0): void {
    let n = 0;
    const hidden = (inside > 0 ? 0 : 1 << XRAY_ONLY) | (inside >= 0.5 && !seeThrough ? 1 << CASING : 0);
    // What shows only without the body has an empty matrix on the whole car.
    const absent = (p: TreePiece): boolean => pose[p.part * 16 + 15] === 0;
    // Which instances there are hangs on this alone.
    const key = `${hidden} ${gone} ${moved} ${this.trees.map((t) => t.pieces.map((p) => Number(absent(p))).join('')).join(' ')}`;
    let same = key === this.builtFor;
    writeInverseRows(pose, PartId.SuspensionStatic * 16, this.body, 0);
    const place = (root: number, pieces: readonly TreePiece[], all: readonly TreePiece[]) => {
      const m = pieces[0].part * 16;
      const min = [0, 1, 2].map((a) => Math.min(...pieces.map((p) => p.min[a])));
      const max = [0, 1, 2].map((a) => Math.max(...pieces.map((p) => p.max[a])));
      for (let a = 0; a < 3; a++) {
        let lo = pose[m + 12 + a];
        let hi = lo;
        for (let c = 0; c < 3; c++) {
          const p = pose[m + c * 4 + a] * min[c];
          const q = pose[m + c * 4 + a] * max[c];
          lo += Math.min(p, q);
          hi += Math.max(p, q);
        }
        // Flat parts still need a box with volume.
        this.lo[n * 3 + a] = lo - 1e-5;
        this.hi[n * 3 + a] = hi + 1e-5;
        this.halves[n * 3 + a] = (max[a] - min[a]) * 0.5;
      }
      for (let a = 0; a < 3; a++) {
        let at = this.body[a * 4 + 3];
        for (let c = 0; c < 3; c++) at += this.body[a * 4 + c] * (this.lo[n * 3 + c] + this.hi[n * 3 + c]) * 0.5;
        const step = Math.round(at / GRID) * GRID;
        same &&= Math.fround(step) === this.places[n * 3 + a];
        this.places[n * 3 + a] = step;
      }
      const at = n * INSTANCE_WORDS;
      writeInverseRows(pose, m, this.instances, at);
      this.instancesU32[at + 12] = root;
      this.instancesU32[at + 13] = pieces[0].part;
      this.instancesU32[at + 14] = rolesOf(pieces);
      // Only what the tree has: rays look at the notes of its nodes as soon as anything is to be passed by.
      this.instancesU32[at + 15] = (hidden & rolesOf(all)) | (piecesOf(all) & ~piecesOf(pieces));
      n++;
    };
    for (const { root, pieces } of this.trees) {
      const there = pieces.filter((p) => (p.roles & ~hidden) !== 0 && !has(gone, p.piece) && !absent(p));
      const home = there.filter((p) => !has(moved, p.piece));
      if (home.length > 0) place(root, home, pieces);
      for (const p of there) if (!home.includes(p)) place(root, [p], pieces);
    }
    this.instanceCount = n;
    if (!same) {
      this.builtFor = key;
      this.nodeCount = Math.min(n, 1);
      if (n > 0) this.split(0, Array.from({ length: n }, (_, i) => i));
    }
    this.fit();
  }

  /** Fits every node around what is below it. */
  private fit(): void {
    const { nodes, nodesU32, lo, hi } = this;
    // Children always come after their parent.
    for (let at = (this.nodeCount - 1) * NODE_WORDS; at >= 0; at -= NODE_WORDS) {
      const first = nodesU32[at + 3];
      const leaf = nodesU32[at + 7] > 0;
      const left = first * NODE_WORDS;
      for (let a = 0; a < 3; a++) {
        nodes[at + a] = leaf ? lo[first * 3 + a] : Math.min(nodes[left + a], nodes[left + NODE_WORDS + a]);
        nodes[at + 4 + a] = leaf ? hi[first * 3 + a] : Math.max(nodes[left + 4 + a], nodes[left + NODE_WORDS + 4 + a]);
      }
    }
  }

  /** Decides the shape of the tree; `fit` then gives the nodes their boxes. */
  private split(node: number, ids: number[]): void {
    const at = node * NODE_WORDS;
    if (ids.length === 1) {
      this.nodesU32[at + 3] = ids[0];
      this.nodesU32[at + 7] = 1;
      return;
    }
    let best = { cost: Infinity, order: ids, cut: ids.length >> 1 };
    for (let axis = 0; axis < 3; axis++) {
      const order = [...ids].sort((p, q) => this.places[p * 3 + axis] - this.places[q * 3 + axis]);
      const right = this.sweep(order.toReversed()).reverse();
      const left = this.sweep(order);
      for (let cut = 1; cut < order.length; cut++) {
        const cost = left[cut - 1] * cut + right[cut] * (order.length - cut);
        if (cost < best.cost) best = { cost, order, cut };
      }
    }
    const child = this.nodeCount;
    this.nodeCount += 2;
    this.nodesU32[at + 3] = child;
    this.nodesU32[at + 7] = 0;
    this.split(child, best.order.slice(0, best.cut));
    this.split(child + 1, best.order.slice(best.cut));
  }

  /** Half surface area of the growing prefix of `order`. */
  private sweep(order: readonly number[]): number[] {
    const lo = [Infinity, Infinity, Infinity];
    const hi = [-Infinity, -Infinity, -Infinity];
    return order.map((i) => {
      for (let a = 0; a < 3; a++) {
        lo[a] = Math.min(lo[a], this.places[i * 3 + a] - this.halves[i * 3 + a]);
        hi[a] = Math.max(hi[a], this.places[i * 3 + a] + this.halves[i * 3 + a]);
      }
      const [x, y, z] = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
      return x * y + y * z + z * x;
    });
  }
}
