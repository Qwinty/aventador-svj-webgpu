// Gives back the room that was kept for better ray trees (`layOut` in trees.ts) once no more of them come: all trees move close
// together into shorter buffers, some of them each frame, and nothing reads those before everything is in them. First the
// nodes, then the triangles: old and new lie side by side meanwhile, and in this order that takes the least room.
import { MOST_NODES, MOST_TRIANGLES } from './below';
import type { Gpu } from './device';
import type { Tree } from './join';
import { TRIANGLE_WORDS, WIDE_NODE_WORDS } from './wide';

export interface Block { at: number; size: number }
export interface Placed { nodes: Block; triangles: Block }
/** Everything of one tree. `upper`: the nodes that join the trees of several parts; empty if there are none. */
export interface Own extends Placed { upper: Block }
/** By tree, not by part: one that shows only inside may have a tree here and another among what comes later. */
export type Owns = ReadonlyMap<Tree, Own>;
export type What = 'nodes' | 'triangles';

export const NODE_BYTES = WIDE_NODE_WORDS * 4;
export const TRIANGLE_BYTES = TRIANGLE_WORDS * 4;
/** What one frame moves: 2.6 MB of nodes, which pass through the page, and 8.4 MB of triangles, which stay on the card. */
const NODES_PER_FRAME = 1 << 15;
const TRIANGLES_PER_FRAME = 1 << 18;

/** Where everything lies without room between: `what` moves, the other stays. */
export function packed(owns: Owns, what: What): { owns: Map<Tree, Own>; size: number } {
  let size = 0;
  const place = (block: Block): Block => {
    const at = size;
    size += block.size;
    return { at, size: block.size };
  };
  const moved = (own: Own): Own => (what === 'nodes' ? { ...own, nodes: place(own.nodes), upper: place(own.upper) } : { ...own, triangles: place(own.triangles) });
  const to = new Map([...owns].map(([tree, own]): [Tree, Own] => [tree, moved(own)]));
  return { owns: to, size };
}

/** Where a node of a tree lies after the move. */
export function movedNode(node: number, from: Own, to: Own): number {
  const block = node >= from.upper.at && node < from.upper.at + from.upper.size ? 'upper' : 'nodes';
  return node + to[block].at - from[block].at;
}

/** Lets nodes of one tree point to where their children and triangles are after the move; their notes (below.ts) stay. A node
 *  without inner children, or without triangles, has a reference that nothing follows: it must not spill into the notes. */
export function repoint(words: Uint32Array, from: Own, to: Own): void {
  const [nodeBits, triangleBits] = [MOST_NODES - 1, MOST_TRIANGLES - 1];
  const shift = to.triangles.at - from.triangles.at;
  for (let i = 0; i < words.length; i += WIDE_NODE_WORDS) {
    const [node, triangle] = [words[i + 4], words[i + 5]];
    words[i + 4] = (node & ~nodeBits) | (movedNode(node & nodeBits, from, to) & nodeBits);
    words[i + 5] = (triangle & ~triangleBits) | (((triangle & triangleBits) + shift) & triangleBits);
  }
}

interface Slice<T> { of: T; from: number; to: number; size: number }
/** Cut into portions of at most `most`, one a frame. */
export function portions<T>(blocks: readonly { of: T; from: Block; to: Block }[], most: number): Slice<T>[][] {
  const all: Slice<T>[][] = [];
  let left = 0;
  for (const { of, from, to } of blocks) {
    for (let done = 0; done < from.size;) {
      if (left === 0) {
        all.push([]);
        left = most;
      }
      const size = Math.min(left, from.size - done);
      all.at(-1)!.push({ of, from: from.at + done, to: to.at + done, size });
      done += size;
      left -= size;
    }
  }
  return all;
}

/** Where one tree lies and where it goes. */
interface Moved { own: Own; to: Own }

export class Move {
  readonly owns: Map<Tree, Own>;
  /** What the trees lie in afterwards. */
  readonly nodes: GPUBuffer;
  triangles: GPUBuffer;
  private readonly read: GPUBuffer;
  private readonly nodeWork: Slice<Moved>[][];
  private readonly triangleWork: Slice<Moved>[][];
  private readonly size: number;
  private isReading = false;
  private isOver = false;

  constructor(private readonly gpu: Gpu, readonly what: What, from: Owns, private readonly old: Record<What, GPUBuffer>) {
    const { owns, size } = packed(from, what);
    this.owns = owns;
    this.size = size;
    const blocks = [...from].map(([tree, own]): Moved => ({ own, to: owns.get(tree)! }));
    this.nodeWork = portions(blocks.flatMap((of) => [{ of, from: of.own.nodes, to: of.to.nodes }, { of, from: of.own.upper, to: of.to.upper }]), NODES_PER_FRAME);
    this.triangleWork = what === 'nodes' ? [] : portions(blocks.map((of) => ({ of, from: of.own.triangles, to: of.to.triangles })), TRIANGLES_PER_FRAME);
    const { STORAGE, COPY_SRC, MAP_READ } = GPUBufferUsage;
    // The references to triangles stand in the nodes, so that those are written anew each time.
    this.nodes = gpu.buffer('blas', what === 'nodes' ? size * NODE_BYTES : old.nodes.size, STORAGE | COPY_SRC);
    this.triangles = old.triangles;
    this.read = gpu.buffer('blas on the way', NODES_PER_FRAME * NODE_BYTES, MAP_READ);
  }

  /** The work of one frame. True once everything is there. */
  step(): boolean {
    const { gpu, old } = this;
    if (this.what === 'triangles' && this.triangles === old.triangles) {
      this.triangles = gpu.buffer('blas triangles', this.size * TRIANGLE_BYTES, GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_SRC);
      return false;
    }
    const triangles = this.triangleWork.shift();
    const nodes = this.isReading ? undefined : this.nodeWork.shift();
    if (!triangles && !nodes) {
      if (this.isReading) return false;
      gpu.release(this.read);
      return true;
    }
    const encoder = gpu.device.createCommandEncoder();
    for (const { from, to, size } of triangles ?? []) encoder.copyBufferToBuffer(old.triangles, from * TRIANGLE_BYTES, this.triangles, to * TRIANGLE_BYTES, size * TRIANGLE_BYTES);
    let bytes = 0;
    for (const { from, size } of nodes ?? []) {
      encoder.copyBufferToBuffer(old.nodes, from * NODE_BYTES, this.read, bytes, size * NODE_BYTES);
      bytes += size * NODE_BYTES;
    }
    gpu.device.queue.submit([encoder.finish()]);
    if (nodes) this.pass(nodes, bytes);
    return false;
  }

  private pass(slices: readonly Slice<Moved>[], bytes: number): void {
    this.isReading = true;
    this.read.mapAsync(GPUMapMode.READ, 0, bytes).then(() => {
      if (this.isOver) return;
      const words = new Uint32Array(this.read.getMappedRange(0, bytes).slice(0));
      this.read.unmap();
      let at = 0;
      for (const { of, to, size } of slices) {
        const own = words.subarray(at, at += size * WIDE_NODE_WORDS);
        repoint(own, of.own, of.to);
        this.gpu.device.queue.writeBuffer(this.nodes, to * NODE_BYTES, own);
      }
      this.isReading = false;
    }).catch((error: unknown) => {
      // Given up, or the graphics card has stopped: neither needs the rest.
      if (!this.isOver) console.warn('the ray trees stay where they are', error);
    });
  }

  /** Everything stays where it was. */
  giveUp(): void {
    this.isOver = true;
    this.gpu.release(this.nodes, this.read, this.triangles === this.old.triangles ? undefined : this.triangles);
  }
}
