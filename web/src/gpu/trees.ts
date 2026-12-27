// The ray trees on the graphics card: one per set of parts that move together. A visit begins with those the geometry
// comes with, joined at the top (join.ts), or with the better ones an earlier visit kept (geometry/better.ts). Better
// ones that are finished later take the place of the old, set by set and a slice per frame.
import type { BetterTree, GroupUpload } from '../contracts';
import { belowOf, MOST_NODES, MOST_TRIANGLES, noteBelow } from './below';
import type { Gpu } from './device';
import { joinTrees, treeSets, type Shift, type Tree, type TreeSet } from './join';
import { source } from './shaders';
import { TRIANGLE_WORDS, WIDE_NODE_WORDS } from './wide';

/** Triangle records the graphics card fills in one go: 1 MB of ids. */
const CHUNK = 1 << 18;
/** What one frame uploads of a new tree: 1.3 MB of nodes, or one chunk of triangles. */
const NODES_PER_FRAME = 1 << 14;
/** Room for a better tree, as triangle entries per triangle. Split ones have up to 1.25; what does not fit waits for the
 * next visit, which knows the true sizes. */
const GROWTH = 1.3;
/** Left over for what comes when somebody looks inside: about 1.14 million triangles. */
const INSIDE: Placed = { nodes: { at: 0, size: 180_000 }, triangles: { at: 0, size: 1_250_000 } };
const WORKGROUP = 64;
/** Pieces of a later group, two for each part. All of them are 13 MB of nodes and a few milliseconds of the graphics card. */
const UPLOADS_AT_ONCE = 100;

/** Free places in a buffer. */
export class Room {
  private free: { at: number; size: number }[];
  constructor(size: number) { this.free = [{ at: 0, size }]; }

  /** The first place that is large enough, or null. */
  take(size: number): number | null {
    const place = this.free.find((f) => f.size >= size);
    if (!place) return null;
    const { at } = place;
    place.at += size;
    place.size -= size;
    return at;
  }

  give(at: number, size: number): void {
    this.free = [...this.free, { at, size }].filter((f) => f.size > 0).sort((a, b) => a.at - b.at)
      .reduce<{ at: number; size: number }[]>((all, f) => {
        const last = all.at(-1);
        if (last && last.at + last.size === f.at) last.size += f.size; else all.push({ ...f });
        return all;
      }, []);
  }
}

interface Block { at: number; size: number }
interface Placed { nodes: Block; triangles: Block }

/** Where everything lies at first. In front a gap: the first better tree has to find room while the one it replaces is
 * still in use, and leaves its room to the next. `from`: what lies before all of them already. */
export function layOut(sets: readonly TreeSet[], groups: readonly Pick<GroupUpload, 'nodes' | 'order' | 'ranges'>[], better: ReadonlyMap<number, BetterTree>, mayImprove: (set: TreeSet) => boolean, most: Placed, from = { nodes: 0, triangles: 0 }) {
  /** Nodes of a range, which lie side by side in its group. */
  const nodesOf = (group: number, range: number): Block => {
    const { ranges, nodes } = groups[group];
    const at = ranges[range].root;
    return { at, size: (ranges[range + 1]?.root ?? nodes.length / WIDE_NODE_WORDS) - at };
  };
  const sizes = sets.map((set) => {
    const kept = better.get(set.part);
    return kept ? { nodes: kept.nodes.length / WIDE_NODE_WORDS, triangles: kept.order.length }
      : { nodes: set.members.reduce((n, m) => n + nodesOf(m.group, m.range).size, 0), triangles: set.triangles };
  });
  const sum = { nodes: sizes.reduce((n, s) => n + s.nodes, 0), triangles: sizes.reduce((n, s) => n + s.triangles, 0) };
  const gap = { nodes: 0, triangles: 0 };
  let grown = 0;
  sets.forEach((set, i) => {
    if (better.has(set.part) || !mayImprove(set)) return;
    gap.nodes = Math.max(gap.nodes, sizes[i].nodes);
    gap.triangles = Math.max(gap.triangles, Math.ceil(set.triangles * GROWTH) + grown);
    grown += Math.ceil(set.triangles * (GROWTH - 1));
  });
  if (gap.nodes + sum.nodes > most.nodes.size || gap.triangles + sum.triangles > most.triangles.size) gap.nodes = gap.triangles = 0;

  let [node, triangle] = [from.nodes + gap.nodes, from.triangles + gap.triangles];
  const blocks = sets.map((set, i): Placed => {
    const block = { nodes: { at: node, size: sizes[i].nodes }, triangles: { at: triangle, size: sizes[i].triangles } };
    node += sizes[i].nodes;
    triangle += sizes[i].triangles;
    return block;
  });
  /** Per group and range: what its references have to be shifted by. */
  const shifts: Shift[][] = groups.map(() => []);
  sets.forEach((set, i) => {
    if (better.has(set.part)) return;
    let [n, t] = [blocks[i].nodes.at, blocks[i].triangles.at];
    for (const { group, range } of set.members) {
      const own = nodesOf(group, range);
      const { firstIndex, indexCount } = groups[group].ranges[range];
      shifts[group][range] = { node: n - own.at, triangle: t - firstIndex / 3 };
      n += own.size;
      t += indexCount / 3;
    }
  });
  return { gap, blocks, shifts, nodesOf, end: { nodes: node, triangles: triangle } };
}

/** Shifts the references of nodes in place; `note`: what lies below them, where they do not know it yet (below.ts). */
function shiftNodes(nodes: Uint32Array, { node, triangle }: Shift, note: number): void {
  for (let i = 0; i < nodes.length; i += WIDE_NODE_WORDS) {
    nodes[i + 4] += node;
    nodes[i + 5] += triangle;
    noteBelow(nodes, i, note);
  }
}

export class Trees {
  /** One per set, the largest first. Only `root` ever changes, until `extend` brings more of them. */
  list: Tree[];
  nodes: GPUBuffer;
  triangles: GPUBuffer;
  /** By part, as the trees. */
  private readonly blocks = new Map<number, Placed>();
  private readonly room: { nodes: Room; triangles: Room };
  private readonly ids: GPUBuffer;
  private readonly fillSize: GPUBuffer;
  private fillBindings: GPUBindGroup;
  private readonly waiting: BetterTree[] = [];
  private current: { tree: BetterTree; to: Placed; nodes: number; ids: number } | null = null;
  private readonly uploads: (() => void)[] = [];

  static compile(gpu: Gpu): Promise<GPUComputePipeline> {
    return gpu.device.createComputePipelineAsync({ label: 'fill triangles', layout: 'auto', compute: { module: gpu.module('fill triangles', source('fillTriangles')), entryPoint: 'fill_triangles' } });
  }

  /** `vertices` and `indices` have to be written before `upload`. */
  constructor(private readonly gpu: Gpu, private readonly fill: GPUComputePipeline, geometry: { groups: readonly GroupUpload[]; better: readonly BetterTree[]; mayImprove(set: TreeSet): boolean }, vertices: GPUBuffer, indices: GPUBuffer, private readonly roles: GPUBuffer) {
    const { groups } = geometry;
    const { STORAGE, UNIFORM, COPY_SRC } = GPUBufferUsage;
    const sets = treeSets(groups);
    const better = new Map(geometry.better.map((t) => [t.part, t]));
    const { maxBufferSize, maxStorageBufferBindingSize } = gpu.device.limits;
    const bytes = Math.min(maxBufferSize, maxStorageBufferBindingSize);
    const plan = layOut(sets, groups, better, geometry.mayImprove, {
      nodes: { at: 0, size: Math.min(MOST_NODES, Math.floor(bytes / (WIDE_NODE_WORDS * 4))) - INSIDE.nodes.size },
      triangles: { at: 0, size: Math.min(MOST_TRIANGLES, Math.floor(bytes / (TRIANGLE_WORDS * 4))) - INSIDE.triangles.size },
    });
    this.room = { nodes: new Room(plan.gap.nodes), triangles: new Room(plan.gap.triangles) };

    const { list, upper, end } = this.arrange(sets, groups, plan, better, 0);
    this.list = list;
    this.nodes = gpu.buffer('blas', end * WIDE_NODE_WORDS * 4, STORAGE | COPY_SRC);
    this.triangles = gpu.buffer('blas triangles', plan.end.triangles * TRIANGLE_WORDS * 4, STORAGE | COPY_SRC);
    this.writeUpper(upper, plan.end.nodes);
    this.ids = gpu.buffer('blas ids', CHUNK * 4, STORAGE);
    this.fillSize = gpu.buffer('blas fill', 16, UNIFORM);
    this.fillBindings = this.bindFill(vertices, indices);
  }

  private bindFill(vertices: GPUBuffer, indices: GPUBuffer): GPUBindGroup {
    return this.gpu.bind('fill triangles', this.fill.getBindGroupLayout(0), [this.fillSize, vertices, indices, this.ids, this.triangles, this.roles]);
  }

  /** Lines up the uploads for sets that lie as `plan` says. `before`: triangles of earlier groups. The upper nodes go behind
   *  everything else, up to `end`. */
  private arrange(sets: readonly TreeSet[], groups: readonly GroupUpload[], plan: ReturnType<typeof layOut>, better: ReadonlyMap<number, BetterTree>, before: number) {
    // Triangles are counted through all groups.
    const firstTriangle: number[] = [];
    groups.reduce((n, g, i) => { firstTriangle[i] = n; return n + g.indices.length / 3; }, before);
    const upper: Uint32Array<ArrayBuffer>[] = [];
    let end = plan.end.nodes;
    const list = sets.map((set, i): Tree => {
      const { part, pieces, triangles: count } = set;
      const { nodes, triangles } = plan.blocks[i];
      this.blocks.set(part, plan.blocks[i]);
      const kept = better.get(part);
      if (kept) {
        this.uploads.push(() => this.writeNodes(kept.nodes, nodes.at, { node: nodes.at, triangle: triangles.at }), () => this.writeTriangles(kept.order, triangles.at));
        return { part, pieces, triangles: count, root: nodes.at };
      }
      const joined = joinTrees(set, groups, (group, range) => plan.shifts[group][range], end);
      upper.push(joined.nodes);
      end += joined.nodes.length / WIDE_NODE_WORDS;
      for (const { group, range } of set.members) {
        const own = plan.nodesOf(group, range);
        const { part: only, firstIndex, indexCount } = groups[group].ranges[range];
        const shift = plan.shifts[group][range];
        const ids = groups[group].order.subarray(firstIndex / 3, (firstIndex + indexCount) / 3);
        this.uploads.push(
          () => this.writeNodes(groups[group].nodes.subarray(own.at * WIDE_NODE_WORDS, (own.at + own.size) * WIDE_NODE_WORDS), own.at + shift.node, shift, belowOf(only)),
          () => this.writeTriangles(ids.map((id) => id + firstTriangle[group]), firstIndex / 3 + shift.triangle));
      }
      return { part, pieces, triangles: count, root: joined.root };
    });
    return { list, upper, end };
  }

  private writeUpper(upper: readonly Uint32Array<ArrayBuffer>[], at: number): void {
    for (const nodes of upper) { this.writeNodes(nodes, at, { node: 0, triangle: 0 }); at += nodes.length / WIDE_NODE_WORDS; }
  }

  /** Trees of a group that came later, behind all others; its corners and triangles have to be in the buffers already.
   *  `before`: the triangles of the groups before it. Every `turn` a frame may be drawn, with the bindings that `rebind`
   *  makes. Rays do not meet the new trees before the returned function has put them on the list. */
  async extend(group: GroupUpload, before: number, vertices: GPUBuffer, indices: GPUBuffer, rebind: () => void, turn: () => Promise<void>): Promise<() => void> {
    const { STORAGE, COPY_SRC } = GPUBufferUsage;
    const none = { at: 0, size: 0 };
    const sets = treeSets([group]);
    const from = { nodes: this.nodes.size / (WIDE_NODE_WORDS * 4), triangles: this.triangles.size / (TRIANGLE_WORDS * 4) };
    const plan = layOut(sets, [group], new Map(), () => false, { nodes: none, triangles: none }, from);
    const { list, upper, end } = this.arrange(sets, [group], plan, new Map(), before);
    this.nodes = this.gpu.longer('blas', this.nodes, (end - from.nodes) * WIDE_NODE_WORDS * 4, STORAGE | COPY_SRC);
    this.writeUpper(upper, plan.end.nodes);
    rebind();
    await turn();
    this.triangles = this.gpu.longer('blas triangles', this.triangles, (plan.end.triangles - from.triangles) * TRIANGLE_WORDS * 4, STORAGE | COPY_SRC);
    this.fillBindings = this.bindFill(vertices, indices);
    rebind();
    await turn();
    // A hundred small parts, two pieces each: many of them in each turn.
    let count = 0;
    await this.upload(() => (++count % UPLOADS_AT_ONCE === 0 ? turn() : Promise.resolve()));
    return () => { this.list = [...this.list, ...list].sort((a, b) => b.triangles - a.triangles); };
  }

  /** Uploads what the constructor laid out; `pause` runs between two pieces. */
  async upload(pause: () => Promise<void>): Promise<void> {
    for (const write of this.uploads.splice(0)) {
      write();
      await pause();
    }
  }

  private writeNodes(nodes: Uint32Array<ArrayBuffer>, at: number, shift: Shift, note = 0): void {
    shiftNodes(nodes, shift, note);
    if (nodes.length > 0) this.gpu.device.queue.writeBuffer(this.nodes, at * WIDE_NODE_WORDS * 4, nodes);
  }

  /** The records come from the vertices, which the graphics card has already. */
  private writeTriangles(ids: Uint32Array<ArrayBuffer>, at: number): void {
    const { device } = this.gpu;
    for (let from = 0; from < ids.length; from += CHUNK) {
      const part = ids.subarray(from, from + CHUNK);
      device.queue.writeBuffer(this.ids, 0, part);
      device.queue.writeBuffer(this.fillSize, 0, Uint32Array.of(at + from, part.length));
      const encoder = device.createCommandEncoder();
      const pass = encoder.beginComputePass({ label: 'fill triangles' });
      pass.setPipeline(this.fill);
      pass.setBindGroup(0, this.fillBindings);
      pass.dispatchWorkgroups(Math.ceil(part.length / WORKGROUP));
      pass.end();
      device.queue.submit([encoder.finish()]);
    }
  }

  /** Takes over a tree that was finished in the meantime; they have to come in the order of `treeSets`, which the room is
   * laid out for. It is used once all of it is there. */
  improve(tree: BetterTree): void { this.waiting.push(tree); }
  get improving(): boolean { return this.waiting.length > 0 || this.current !== null; }

  /** One slice of the work, before a frame. The graphics card works in the order it is told to: frames sent earlier still
   * find what they need, whatever is written now. */
  advance(): void {
    this.current ??= this.next();
    if (!this.current) return;
    const { tree, to, nodes, ids } = this.current;
    if (nodes < to.nodes.size) {
      const slice = tree.nodes.subarray(nodes * WIDE_NODE_WORDS, (nodes + NODES_PER_FRAME) * WIDE_NODE_WORDS);
      this.writeNodes(slice, to.nodes.at + nodes, { node: to.nodes.at, triangle: to.triangles.at });
      this.current.nodes += NODES_PER_FRAME;
    } else if (ids < tree.order.length) {
      this.writeTriangles(tree.order.subarray(ids, ids + CHUNK), to.triangles.at + ids);
      this.current.ids += CHUNK;
    } else {
      this.list.find((t) => t.part === tree.part)!.root = to.nodes.at;
      const old = this.blocks.get(tree.part)!;
      this.room.nodes.give(old.nodes.at, old.nodes.size);
      this.room.triangles.give(old.triangles.at, old.triangles.size);
      this.blocks.set(tree.part, to);
      this.current = null;
    }
  }

  private next(): Trees['current'] {
    for (let tree; (tree = this.waiting.shift());) {
      const { part } = tree;
      const [nodes, triangles] = [tree.nodes.length / WIDE_NODE_WORDS, tree.order.length];
      const [n, t] = [this.room.nodes.take(nodes), this.room.triangles.take(triangles)];
      if (this.blocks.has(part) && n !== null && t !== null) return { tree, to: { nodes: { at: n, size: nodes }, triangles: { at: t, size: triangles } }, nodes: 0, ids: 0 };
      if (n !== null) this.room.nodes.give(n, nodes);
      if (t !== null) this.room.triangles.give(t, triangles);
      console.warn(`no room for the better ray tree of ${part} at this visit`);
    }
    return null;
  }
}
