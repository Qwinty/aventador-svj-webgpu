// The body takes longer than all other groups together, so three workers share it. The first builds the shell. From that the
// second builds the sides and the third the rear, while the first goes on with front and trunk and puts everything together.
// Then each prepares a third of the parts. The result is the same, byte for byte, as from one worker with
// `svj_build_group`.
import type { GroupUpload } from '../contracts';
import { PART_COUNT, VERTEX_STRIDE } from '../generated/abi';
import { CLUSTER_WORDS } from '../gpu/clusters';
import { prepareGroup } from '../gpu/prepare';
import { WIDE_NODE_WORDS } from '../gpu/wide';
import { readPacked, start, type Wasm } from './wasm';

/** Vertices as 32-byte records and the triangles over them, starting at 0. */
export interface Mesh {
  vertices: Uint32Array<ArrayBuffer>;
  indices: Uint32Array<ArrayBuffer>;
}

/** What one stage added to the body. Later stages may still cut into it. */
export interface BodyStage extends Mesh {
  stage: string;
}

/** Places in `body::Stages::NAMES`. */
const SHELL = 0;
const FRONT = 1;
export const SIDES = 2;
const TRUNK = 3;
const REAR = 4;
const BAY = 5;
const VERTEX_WORDS = VERTEX_STRIDE / 4;

/** A stage from a worker of its own. */
interface Helped extends BodyStage {
  /** Of the rear: all triangles of the shell, which it cuts, and its own. */
  joined?: Uint32Array<ArrayBuffer>;
}

/** Messages to the helpers. First the module, so that they are ready; then a stage on the finished shell, answered with
 * `Helped`; last the parts to prepare, answered with a `GroupUpload`. */
export type BodyHelp = { module: WebAssembly.Module } | { stage: number; shell: Mesh } | { partsOf: Mesh; from: number; to: number };

export function readMesh({ memory: { buffer } }: Wasm, header: number): Mesh {
  const [vertices, vertexCount, indices, indexCount] = new Uint32Array(buffer, header, 4);
  return {
    vertices: new Uint32Array(buffer.slice(vertices, vertices + vertexCount * VERTEX_STRIDE) as ArrayBuffer),
    indices: new Uint32Array(buffer.slice(indices, indices + indexCount * 4) as ArrayBuffer),
  };
}

export function writeMesh(wasm: Wasm, to: 'mesh' | 'sides' | 'rear', { vertices, indices }: Mesh): void {
  const header = wasm.svj_body_room(['mesh', 'sides', 'rear'].indexOf(to), vertices.length / VERTEX_WORDS, indices.length);
  const [verticesAt, , indicesAt] = new Uint32Array(wasm.memory.buffer, header, 4);
  new Uint32Array(wasm.memory.buffer, verticesAt, vertices.length).set(vertices);
  new Uint32Array(wasm.memory.buffer, indicesAt, indices.length).set(indices);
}

export function buildStage(wasm: Wasm, k: number): BodyStage {
  const header = wasm.svj_body_stage(k);
  const [name, length] = new Uint32Array(wasm.memory.buffer, header + 16, 2);
  return { stage: new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, name, length)), ...readMesh(wasm, header) };
}

let helper: Promise<Wasm>;
export async function helpWithBody(job: BodyHelp): Promise<void> {
  if ('module' in job) {
    helper = start(job.module);
    return;
  }
  if ('stage' in job) {
    const wasm = await helper;
    writeMesh(wasm, 'mesh', job.shell);
    const built: Helped = buildStage(wasm, job.stage);
    if (job.stage === REAR) built.joined = readMesh(wasm, wasm.svj_body_mesh()).indices;
    self.postMessage(built, { transfer: [built.vertices.buffer, built.indices.buffer, ...(built.joined ? [built.joined.buffer] : [])] });
    return;
  }
  const wasm = await helper;
  writeMesh(wasm, 'mesh', job.partsOf);
  const { vertices, ...half } = prepareGroup(readPacked(wasm, wasm.svj_body_pack(job.from, job.to), 'body'));
  // The first worker has the vertices, except those that `prepareGroup` added.
  const own = { ...half, vertices: vertices.slice(job.partsOf.vertices.length) } satisfies GroupUpload;
  self.postMessage(own, { transfer: [own.vertices, own.indices, own.nodes, own.order, own.clusters].map((a) => a.buffer) });
  self.close();
}

/** A worker that helps the first one, one question at a time. */
function startHelper(module: WebAssembly.Module, name: string) {
  const worker = new Worker(self.location.href, { type: 'module', name: `body, ${name}` });
  worker.postMessage({ module } satisfies BodyHelp);
  return <T>(job: BodyHelp, { vertices, indices }: Mesh) => new Promise<T>((resolve, reject) => {
    worker.onmessage = ({ data }: MessageEvent<T>) => resolve(data);
    worker.onerror = (e) => reject(new Error(`body, ${name}: ${e.message}`));
    worker.postMessage(job, [vertices.buffer, indices.buffer]);
  });
}

/** The first worker. */
export async function buildBody(module: WebAssembly.Module, onStage?: (stage: BodyStage) => void): Promise<GroupUpload> {
  const [second, third] = [startHelper(module, 'sides'), startHelper(module, 'rear')];
  const wasm = await start(module);
  const run = (k: number): void => {
    if (onStage) onStage(buildStage(wasm, k));
    else wasm.svj_body_stage(k);
  };
  const stageFrom = (ask: typeof second, stage: number) => {
    const shell = readMesh(wasm, wasm.svj_body_mesh());
    return ask<Helped>({ stage, shell }, shell);
  };

  run(SHELL);
  const helped = Promise.all([stageFrom(second, SIDES), stageFrom(third, REAR)]);
  run(FRONT);
  run(TRUNK);
  const [sides, { joined, ...rear }] = await helped;
  writeMesh(wasm, 'sides', sides);
  writeMesh(wasm, 'rear', { vertices: rear.vertices, indices: joined! });
  onStage?.(sides);
  onStage?.(rear);
  run(BAY);

  const [secondFrom, thirdFrom] = [wasm.svj_body_share(1, 3), wasm.svj_body_share(2, 3)];
  const partsFrom = (ask: typeof second, from: number, to: number) => {
    const partsOf = readMesh(wasm, wasm.svj_body_mesh());
    return ask<GroupUpload>({ partsOf, from, to }, partsOf);
  };
  const others = Promise.all([partsFrom(second, secondFrom, thirdFrom), partsFrom(third, thirdFrom, PART_COUNT)]);
  const packed = readPacked(wasm, wasm.svj_body_pack(0, secondFrom), 'body');
  return join([prepareGroup(packed), ...await others], packed.vertexCount);
}

function concat(arrays: Uint32Array<ArrayBuffer>[]): Uint32Array<ArrayBuffer> {
  const all = new Uint32Array(arrays.reduce((n, a) => n + a.length, 0));
  let at = 0;
  for (const a of arrays) {
    all.set(a, at);
    at += a.length;
  }
  return all;
}

/** Shares of the parts over the same `vertexCount` vertices, as if prepared at once. All but the first bring only the vertices
 * that `prepareGroup` has added, and their references are shifted in place. */
export function join(shares: readonly GroupUpload[], vertexCount: number): GroupUpload {
  /** What lies before the share at hand; `packed` counts the packer's nodes. */
  let [added, triangles, nodes, packed] = [0, 0, 0, 0];
  const ranges = shares.flatMap((share, k) => {
    if (added > 0) for (let i = 0; i < share.indices.length; i++) if (share.indices[i] >= vertexCount) share.indices[i] += added;
    for (let i = 0; i < share.nodes.length; i += WIDE_NODE_WORDS) {
      share.nodes[i + 4] += nodes;
      share.nodes[i + 5] += triangles;
    }
    for (let i = 0; i < share.order.length; i++) share.order[i] += triangles;
    for (let i = 3; i < share.clusters.length; i += CLUSTER_WORDS) share.clusters[i] += triangles;
    const moved = share.ranges.map((r) => ({ ...r, firstIndex: r.firstIndex + triangles * 3, firstNode: r.firstNode + packed, root: r.root + nodes }));
    added += share.vertices.length / VERTEX_WORDS - (k === 0 ? vertexCount : 0);
    triangles += share.indices.length / 3;
    nodes += share.nodes.length / WIDE_NODE_WORDS;
    packed += share.ranges.reduce((n, r) => n + r.nodeCount, 0);
    return moved;
  });
  const all = (name: 'vertices' | 'indices' | 'nodes' | 'order' | 'clusters') => concat(shares.map((s) => s[name]));
  return {
    vertices: added > 0 ? all('vertices') : shares[0].vertices,
    indices: all('indices'),
    nodes: all('nodes'),
    order: all('order'),
    clusters: all('clusters'),
    ranges,
    hasScreen: shares[0].hasScreen,
  };
}
