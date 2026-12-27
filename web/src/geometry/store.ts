// Gets every build group from its own worker, all at once.
import type { BetterTree, GroupUpload, SceneUpload } from '../contracts';
import { BuildGroup, VERTEX_STRIDE, type BuildGroupName } from '../generated/abi';
import { CLUSTER_WORDS } from '../gpu/clusters';
import { treeSets } from '../gpu/join';
import { WIDE_NODE_WORDS } from '../gpu/wide';
import { openCache } from './cache';
import type { BodyStage } from './body';
import { betterJobs, improve } from './improve';
import type { Built, Job, KeptJob, Mesh } from './worker';
import workerUrl from './worker?worker&url';

export type { BodyStage };

/** The group with what shows only when one looks inside. The worker of `BESIDE` computes it, or finds it in the store. */
export const INSIDE = 'internals' satisfies BuildGroupName;
const BESIDE = 'cutaway' satisfies BuildGroupName;
/** Numbers of the kept trees count through these. */
const CAR = (Object.keys(BuildGroup) as BuildGroupName[]).filter((name) => name !== 'test_rig' && name !== INSIDE);

interface Options {
  /** Keep the result in the browser and use what an earlier visit kept. */
  cached: boolean;
  /** Leave out the better ray trees an earlier visit kept. */
  plainTrees?: boolean;
  /** `along`: what shows only inside, with its casings. */
  onGroupBuilt?: (name: BuildGroupName, group: GroupUpload, along: Mesh | null) => void;
  /** The body takes longest, so it reports each of its stages: what that stage added. Not called when it comes from the cache. */
  onStage?: (stage: BodyStage) => void;
}

/** One entry per group, settled once its worker is finished, writing to the cache included. */
const finished: Promise<'read' | 'built'>[] = [];
export const geometryFinished = () => Promise.all(finished);

/** A worker that starts up right away and waits for its job. */
function startWorker(name: BuildGroupName, job: Promise<Omit<Job, 'name'>>, along?: BuildGroupName, onStage?: (stage: BodyStage) => void): Promise<Built> {
  return new Promise((resolve, reject) => {
    // It closes itself once the cache is written.
    const worker = new Worker(workerUrl, { type: 'module', name });
    finished.push(new Promise((done) => {
      worker.onmessage = ({ data }: MessageEvent<Built | BodyStage | 'read' | 'built'>) => {
        if (typeof data === 'string') done(data);
        else if ('stage' in data) onStage?.(data);
        else resolve(data);
      };
    }));
    worker.onerror = (e) => reject(new Error(`geometry group ${name}: ${e.message}`));
    job.then((shared) => worker.postMessage({ ...shared, name, along } satisfies Job), reject);
  });
}

const startOther = (name: string) => new Worker(workerUrl, { type: 'module', name });

/** Better ray trees from an earlier visit. */
function readKept(kept: FileSystemDirectoryHandle): Promise<BetterTree[]> {
  const worker = startOther('kept trees');
  return new Promise<BetterTree[]>((resolve) => {
    worker.onmessage = ({ data }: MessageEvent<BetterTree[]>) => resolve(data);
    // The page works without them.
    worker.onerror = () => resolve([]);
    worker.postMessage({ kept } satisfies KeptJob);
  }).finally(() => worker.terminate());
}

export interface BuiltScene extends SceneUpload {
  /** Builds the better ray trees that are still missing, in the background; resolves when there are no more. `late` as in `Pace`. */
  improve(late: Int32Array<SharedArrayBuffer>, onTree: (tree: BetterTree) => void): Promise<void>;
  /** What shows only inside, from the store; computed anew in a browser that keeps nothing. Each call brings it again. */
  inside(): Promise<GroupUpload>;
}

export async function buildGeometry(module: Promise<WebAssembly.Module>, wasm: Promise<ArrayBuffer>, names: BuildGroupName[], { cached, plainTrees = false, onGroupBuilt, onStage }: Options): Promise<BuiltScene> {
  // The worker's file name changes with its code, except on the dev server.
  const cache = cached && !import.meta.env.DEV ? wasm.then((bytes) => openCache(bytes, workerUrl)) : null;
  const job = Promise.all([module, cache]).then(([m, folder]) => ({ module: m, cache: folder, stages: onStage !== undefined }));
  // They count triangles through the groups of the whole car.
  const wholeCar = CAR.every((name) => names.includes(name));
  const keptTrees = job.then(({ cache: folder }) => (folder && wholeCar && !plainTrees ? readKept(folder) : []));
  const groups = await Promise.all(names.map(async (name) => {
    const { along, ...group } = await startWorker(name, job, cached && onGroupBuilt && name === BESIDE ? INSIDE : undefined, onStage);
    onGroupBuilt?.(name, group, along);
    return group;
  }));
  const written = geometryFinished();
  const [kept, { module: compiled, cache: store }] = await Promise.all([keptTrees, job]);
  const sets = treeSets(groups);
  const better = kept.filter((t) => sets.some((s) => s.part === t.part && s.triangles === t.triangles));
  const missing = store && wholeCar ? betterJobs(names, groups, better) : [];
  let [vertexCount, triangleCount, nodeCount, clusterCount] = [0, 0, 0, 0];
  const ranges = groups.flatMap((g) => {
    const moved = g.ranges.map((r) => ({ ...r, firstIndex: r.firstIndex + triangleCount * 3, root: r.root + nodeCount }));
    vertexCount += g.vertices.byteLength / VERTEX_STRIDE;
    triangleCount += g.indices.length / 3;
    nodeCount += g.nodes.length / WIDE_NODE_WORDS;
    clusterCount += g.clusters.length / CLUSTER_WORDS;
    return moved;
  });
  return {
    groups, better, improvable: missing.length > 0, ranges, vertexCount, triangleCount, clusterCount,
    async improve(late, onTree) {
      if (missing.length === 0 || !store) return;
      // The workers read the groups from the store.
      await written;
      await improve(missing, { module: compiled, cache: store, late }, startOther, onTree);
    },
    inside: () => written.then(() => startWorker(INSIDE, job)),
  };
}
