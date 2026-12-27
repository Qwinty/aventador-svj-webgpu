// Better ray trees, built in the background once the page runs: a long triangle may sit in two boxes, so that rays visit
// fewer of them (crates/svj-raytree). They are kept in the browser, and the next visit starts with them. This half runs
// in a worker; what the page does is in improve.ts.
import type { BetterTree } from '../contracts';
import type { BuildGroupName } from '../generated/abi';
import { belowOf, noteTree } from '../gpu/below';
import { GLASS_MATERIALS } from '../gpu/prepare';
import { readMesh, writeBetter } from './cache';
import { start } from './wasm';

/** Triangles of one build group. */
export interface Piece {
  group: BuildGroupName;
  /** The first of them, counted from the start of the group and from the start of all groups. */
  first: number;
  firstOfAll: number;
  count: number;
}

export interface BetterJob {
  module: WebAssembly.Module;
  cache: FileSystemDirectoryHandle;
  /** Go into one file. */
  sets: { part: number; pieces: Piece[] }[];
  /** Goes up by one whenever a frame of the page was late. */
  late: Int32Array<SharedArrayBuffer>;
}

/** Work between two looks at `late`: 10 to 20 ms. */
const STEP = 1 << 17;
/** The worker rests until no frame was late for this long. */
const REST_MS = 250;
/** Of the 24 levels that the stack in bvh.wgsl holds; no tree of the car has more than 14. */
const MOST_LEVELS = 22;
/** Words of a `Triangle` in crates/svj-raytree. */
const TRIANGLE_WORDS = 10;
const VERTEX_WORDS = 8;

export async function buildBetter({ module, cache, sets, late }: BetterJob): Promise<BetterTree[]> {
  const wasm = await start(module);
  const meshes = new Map<BuildGroupName, Awaited<ReturnType<typeof readMesh>>>();
  const trees: BetterTree[] = [];
  let seen = Atomics.load(late, 0);
  for (const { part, pieces } of sets) {
    for (const { group } of pieces) if (!meshes.has(group)) meshes.set(group, await readMesh(cache, group));
    const count = pieces.reduce((n, p) => n + p.count, 0);
    const room = wasm.svj_tree_room(count);
    const floats = new Float32Array(wasm.memory.buffer, room, count * TRIANGLE_WORDS);
    const words = new Uint32Array(wasm.memory.buffer, room, count * TRIANGLE_WORDS);
    const ids = new Uint32Array(count);
    const notes = new Uint32Array(count);
    let n = 0;
    for (const { group, first, firstOfAll, count: own } of pieces) {
      const { vertices, indices } = meshes.get(group)!;
      const positions = new Float32Array(vertices.buffer, vertices.byteOffset, vertices.length);
      for (let t = 0; t < own; t++, n++) {
        const at = n * TRIANGLE_WORDS;
        for (let c = 0; c < 3; c++) {
          const v = indices[(first + t) * 3 + c] * VERTEX_WORDS;
          for (let a = 0; a < 3; a++) floats[at + c * 3 + a] = positions[v + a];
        }
        const materialPart = vertices[indices[(first + t) * 3] * VERTEX_WORDS + 7];
        words[at + 9] = Number(GLASS_MATERIALS.has(materialPart & 0xffff));
        notes[n] = belowOf(materialPart >>> 16);
        ids[n] = firstOfAll + t;
      }
    }
    while (!wasm.svj_tree_step(STEP)) {
      for (let now: number; (now = Atomics.load(late, 0)) !== seen;) {
        seen = now;
        Atomics.wait(late, 0, now, REST_MS);
      }
    }
    // May move the memory, so the view comes after it.
    const header = wasm.svj_tree_finish();
    const [nodes, nodeWords, order, places, levels] = new Uint32Array(wasm.memory.buffer, header, 5);
    if (levels > MOST_LEVELS) continue;
    const own = new Uint32Array(wasm.memory.buffer.slice(nodes, nodes + nodeWords * 4) as ArrayBuffer);
    const at = new Uint32Array(wasm.memory.buffer, order, places);
    noteTree(own, (place) => notes[at[place]]);
    trees.push({ part, triangles: count, nodes: own, order: at.map((k) => ids[k]) as Uint32Array<ArrayBuffer> });
  }
  // Nothing is written twice at once: every set is in one job.
  if (trees.length > 0) await writeBetter(cache, trees);
  return trees;
}
