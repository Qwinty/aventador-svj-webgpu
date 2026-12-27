// Brings one build group to the point where it only has to be copied to the GPU: from the cache, or built in
// its own wasm instance.
import type { BetterTree, GroupUpload } from '../contracts';
import { BuildGroup, type BuildGroupName } from '../generated/abi';
import { prepareGroup } from '../gpu/prepare';
import { buildBetter, type BetterJob } from './better';
import { buildBody, helpWithBody, type BodyHelp } from './body';
import { copyOf, readBetter, readGroup, readMesh, writeGroup } from './cache';
import { readPacked, start } from './wasm';

export interface Job {
  module: WebAssembly.Module;
  name: BuildGroupName;
  cache: FileSystemDirectoryHandle | null;
  /** Post each stage of the body as soon as it stands. */
  stages: boolean;
  /** A group that shows only later. It is seen to that the cache has it, and the page gets no more of it than its mesh, for the
   *  drawing of the loading screen. */
  along?: BuildGroupName;
}

export type Mesh = Pick<GroupUpload, 'vertices' | 'indices'>;
/** Both at once, for they are drawn as one. */
export interface Built extends GroupUpload { along: Mesh | null }

async function build({ module, name, stages }: Job): Promise<GroupUpload> {
  if (name === 'body') return buildBody(module, stages ? (stage) => self.postMessage(stage, { transfer: [stage.vertices.buffer, stage.indices.buffer] }) : undefined);
  const wasm = await start(module);
  return prepareGroup(readPacked(wasm, wasm.svj_build_group(BuildGroup[name]), name));
}

/** Asks for the better trees an earlier visit has kept. */
export interface KeptJob { kept: FileSystemDirectoryHandle }

const postTrees = (trees: BetterTree[]): void => {
  self.postMessage(trees, { transfer: [...new Set(trees.flatMap((t) => [t.nodes.buffer, t.order.buffer]))] });
};

// A failure in here reaches `onerror` on the page.
self.onunhandledrejection = (e) => reportError(e.reason);

self.onmessage = async ({ data: job }: MessageEvent<Job | BodyHelp | BetterJob | KeptJob>) => {
  if ('sets' in job) return postTrees(await buildBetter(job));
  if ('kept' in job) return postTrees(await readBetter(job.kept));
  if (!('cache' in job)) return helpWithBody(job);
  const { cache, name } = job;
  const kept = cache && await readGroup(cache, name);
  const group = kept ?? await build(job);
  let along = job.along && cache ? await readMesh(cache, job.along).catch(() => null) : null;
  const later = job.along && !along ? await build({ ...job, name: job.along }) : null;
  if (later) along = { vertices: later.vertices.slice(), indices: later.indices.slice() };
  // The originals leave with the message, and the page should not wait for the disk.
  const copy = cache && !kept ? copyOf(group) : null;
  const buffers = new Set([group.vertices, group.indices, group.nodes, group.order, group.clusters, ...(along ? [along.vertices, along.indices] : [])].map((a) => a.buffer));
  self.postMessage({ ...group, along } satisfies Built, { transfer: [...buffers] });
  if (copy) await writeGroup(cache!, name, copy);
  if (cache && later) await writeGroup(cache, job.along!, later);
  self.postMessage(kept ? 'read' : 'built');
  self.close();
};
