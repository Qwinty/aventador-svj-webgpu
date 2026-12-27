// The geometry module as the workers see it.
import type { SceneGeometry } from '../contracts';
import { ABI_VERSION, NODE_STRIDE, RANGE_STRIDE, VERTEX_STRIDE, type BuildGroupName } from '../generated/abi';

/** Where a function returns a header, that is its address; see crates/svj-wasm/src/lib.rs. */
export interface Wasm {
  memory: WebAssembly.Memory;
  svj_abi_version(): number;
  svj_build_group(id: number): number;
  svj_group_mesh(id: number): number;
  svj_body_stage(k: number): number;
  /** Something of the body long before its stages; see there. */
  svj_body_sketch(k: number): number;
  svj_body_mesh(): number;
  svj_body_room(what: number, vertices: number, indices: number): number;
  /** Cuts what lies in the room for the sides; see there. */
  svj_body_skins(): number;
  /** The part id with which share `k` of `of` begins. */
  svj_body_share(k: number, of: number): number;
  svj_body_pack(from: number, to: number): number;
  svj_tree_room(triangles: number): number;
  /** Zero: more is to be done. */
  svj_tree_step(pieces: number): number;
  svj_tree_finish(): number;
}

export async function start(module: WebAssembly.Module): Promise<Wasm> {
  const wasm = (await WebAssembly.instantiate(module)).exports as unknown as Wasm;
  if (wasm.svj_abi_version() !== ABI_VERSION) throw new Error('svj_wasm.wasm does not match generated/abi.ts');
  return wasm;
}

/** Copies a packed group out of the module's memory. */
export function readPacked(wasm: Wasm, header: number, name: BuildGroupName): SceneGeometry {
  const h = new Uint32Array(wasm.memory.buffer, header, 8);
  const slice = (i: number, stride: number) => wasm.memory.buffer.slice(h[i], h[i] + h[i + 1] * stride) as ArrayBuffer;
  const ranges = slice(6, RANGE_STRIDE);
  const f = new Float32Array(ranges);
  const u = new Uint32Array(ranges);
  return {
    vertices: new Uint8Array(slice(0, VERTEX_STRIDE)),
    vertexCount: h[1],
    indices: new Uint32Array(slice(2, 4)),
    nodes: new Uint8Array(slice(4, NODE_STRIDE)),
    ranges: Array.from({ length: h[7] }, (_, k) => {
      const r = (k * RANGE_STRIDE) / 4;
      return {
        group: name,
        min: [f[r], f[r + 1], f[r + 2]],
        part: u[r + 3],
        max: [f[r + 4], f[r + 5], f[r + 6]],
        firstIndex: u[r + 7],
        indexCount: u[r + 8],
        firstNode: u[r + 9],
        nodeCount: u[r + 10],
      };
    }),
  };
}
