// The page's half of the better ray trees: which are missing, and a few workers that build them one after the other
// without disturbing the picture or the sound.
import type { BetterTree, GroupUpload } from '../contracts';
import { XRAY_ROLE, type BuildGroupName } from '../generated/abi';
import { treeSets, XRAY_ONLY } from '../gpu/join';
import type { BetterJob } from './better';

/** Smaller sets, in triangles, share one job. */
const SMALL = 60_000;
/** On a computer with few threads one has to do. */
const WORKERS = navigator.hardwareConcurrency >= 6 ? 2 : 1;

/** Jobs for all sets that have no better tree yet, the largest first: the renderer has room for them in this order. */
export function betterJobs(names: readonly BuildGroupName[], groups: readonly GroupUpload[], have: readonly BetterTree[]): BetterJob['sets'][] {
  const firstOfAll: number[] = [];
  groups.reduce((n, g, i) => { firstOfAll[i] = n; return n + g.indices.length / 3; }, 0);
  const sets = treeSets(groups)
    .filter(({ part }) => XRAY_ROLE[part] !== XRAY_ONLY && !have.some((t) => t.part === part))
    .map(({ part, members, triangles }) => ({
      part, triangles,
      pieces: members.map(({ group, range }) => {
        const { firstIndex, indexCount } = groups[group].ranges[range];
        return { group: names[group], first: firstIndex / 3, firstOfAll: firstOfAll[group] + firstIndex / 3, count: indexCount / 3 };
      }),
    }));
  const small = sets.filter((s) => s.triangles < SMALL);
  return [...sets.filter((s) => s.triangles >= SMALL).map((s) => [s]), ...(small.length > 0 ? [small] : [])];
}

/** Tells the workers to rest when frames come late. */
export class Pace {
  readonly late = new Int32Array(new SharedArrayBuffer(4));
  private readonly recent: number[] = [];

  /** Once per frame of the screen, with the milliseconds since the last one. */
  frame(ms: number): void {
    const usual = this.recent.toSorted((a, b) => a - b)[this.recent.length >> 1] ?? ms;
    if (ms > usual * 1.5 + 4) Atomics.add(this.late, 0, 1);
    this.recent.push(ms);
    if (this.recent.length > 31) this.recent.shift();
  }
}

/** Resolves when all jobs are through; a set whose job fails keeps its first tree. What a job made is in the browser's store
 * before `onTree` hears of it, and it hears of them in the order of the jobs, whichever is finished first. */
export async function improve(jobs: BetterJob['sets'][], shared: Omit<BetterJob, 'sets'>, startWorker: (name: string) => Worker, onTree: (tree: BetterTree) => void): Promise<void> {
  const waiting = [...jobs];
  let handedOver: Promise<void> = Promise.resolve();
  const work = async () => {
    for (let sets; (sets = waiting.shift());) {
      // A new one each time: a wasm module never gives memory back.
      const worker = startWorker('better trees');
      const trees = new Promise<BetterTree[]>((resolve, reject) => {
        worker.onmessage = ({ data }: MessageEvent<BetterTree[]>) => resolve(data);
        worker.onerror = (e) => reject(new Error(`better ray trees: ${e.message}`));
        worker.postMessage({ ...shared, sets: sets! } satisfies BetterJob);
      }).catch((error: unknown) => { console.error(error); return []; }).finally(() => worker.terminate());
      handedOver = handedOver.then(async () => (await trees).forEach(onTree));
      await trees;
    }
  };
  await Promise.all(Array.from({ length: WORKERS }, work));
  await handedOver;
}
