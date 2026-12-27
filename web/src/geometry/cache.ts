// Keeps the computed geometry in the browser's private file system for the next visit. The first visit computes
// everything; a new build of the page or of the wasm module starts over.
import type { BetterTree, GroupUpload, UploadRange } from '../contracts';

const FOLDER = 'geometry';
/** Written last, so a file that was cut short is not taken for a whole one. */
const COMPLETE = 0x53564a31;
const ARRAYS = ['vertices', 'indices', 'nodes', 'order', 'clusters'] as const;
/** Files with better trees begin like this. */
const BETTER = 'better-';

/** Missing from TypeScript's page library, because only workers may use it. */
interface SyncFile {
  getSize(): number;
  read(to: ArrayBuffer | Uint32Array, options?: { at: number }): number;
  write(from: Uint8Array | Uint32Array, options: { at: number }): number;
  truncate(size: number): void;
  flush(): void;
  close(): void;
}
const openFile = async (folder: FileSystemDirectoryHandle, name: string, mode: 'read-only' | 'readwrite'): Promise<SyncFile> => {
  const file = await folder.getFileHandle(name, { create: mode === 'readwrite' });
  return (file as unknown as { createSyncAccessHandle(options: { mode: string }): Promise<SyncFile> }).createSyncAccessHandle({ mode });
};

/** Start of a file: `COMPLETE`, the length of the rest of the head, and that as JSON. */
interface Head<T> {
  /** Words of each array; they follow one another. */
  words: number[];
  info: T;
}

/** Worker only. The first `count` arrays of a file, or null when it is not there or cannot be read. */
export async function readArrays<T>(folder: FileSystemDirectoryHandle, name: string, count = Infinity): Promise<{ info: T; arrays: Uint32Array<ArrayBuffer>[] } | null> {
  try {
    const file = await openFile(folder, name, 'read-only');
    try {
      const start = new Uint32Array(2);
      file.read(start, { at: 0 });
      if (start[0] !== COMPLETE) return null;
      const text = new ArrayBuffer(start[1]);
      file.read(text, { at: 8 });
      const { words, info } = JSON.parse(new TextDecoder().decode(text)) as Head<T>;
      // One piece of memory for all of them.
      const wanted = words.slice(0, count);
      const all = new Uint32Array(wanted.reduce((sum, n) => sum + n, 0));
      file.read(all, { at: 8 + start[1] });
      let at = 0;
      return { info, arrays: wanted.map((n) => all.subarray(at, at += n)) };
    } finally {
      file.close();
    }
  } catch {
    return null;
  }
}

/** Worker only. */
export async function writeArrays(folder: FileSystemDirectoryHandle, name: string, info: unknown, arrays: readonly Uint32Array[]): Promise<void> {
  try {
    const text = new TextEncoder().encode(JSON.stringify({ words: arrays.map((a) => a.length), info } satisfies Head<unknown>));
    // Spaces keep the arrays on whole words.
    const headBytes = Math.ceil(text.length / 4) * 4;
    const start = new Uint8Array(8 + headBytes).fill(32);
    start.set(text, 8);
    new Uint32Array(start.buffer, 0, 2).set([COMPLETE, headBytes]);
    const file = await openFile(folder, name, 'readwrite');
    try {
      file.truncate(0);
      let at = start.length;
      for (const a of arrays) at += file.write(a, { at });
      file.flush();
      file.write(start, { at: 0 });
      file.flush();
    } finally {
      file.close();
    }
  } catch {
    // No room: the next visit computes again.
    await folder.removeEntry(name).catch(() => {});
  }
}

/** The folder for geometry made by exactly this module and this worker code; older ones are deleted. */
export async function openCache(wasm: ArrayBuffer, code: string, within = FOLDER): Promise<FileSystemDirectoryHandle | null> {
  try {
    const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', wasm));
    const key = `${[...digest.subarray(0, 12)].map((b) => b.toString(16).padStart(2, '0')).join('')}-${code.replace(/\W+/g, '-')}`;
    const root = await (await navigator.storage.getDirectory()).getDirectoryHandle(within, { create: true });
    for await (const name of root.keys()) if (name !== key) await root.removeEntry(name, { recursive: true }).catch(() => {});
    return await root.getDirectoryHandle(key, { create: true });
  } catch {
    // Private windows and full disks: the page works without.
    return null;
  }
}

type GroupInfo = { ranges: UploadRange[]; hasScreen: boolean };

/** Worker only. */
export async function readGroup(folder: FileSystemDirectoryHandle, name: string): Promise<GroupUpload | null> {
  const file = await readArrays<GroupInfo>(folder, name);
  if (!file) return null;
  const [vertices, indices, nodes, order, clusters] = file.arrays;
  return { vertices, indices, nodes, order, clusters, ...file.info };
}

/** Worker only. Vertices and indices of a kept group. */
export async function readMesh(folder: FileSystemDirectoryHandle, name: string): Promise<Pick<GroupUpload, 'vertices' | 'indices'>> {
  const file = await readArrays<GroupInfo>(folder, name, 2);
  if (!file) throw new Error(`geometry group ${name} is not in the store`);
  return { vertices: file.arrays[0], indices: file.arrays[1] };
}

/** What `writeGroup` needs once the group itself has gone to the page. */
export const copyOf = (group: GroupUpload): GroupUpload => ({ ...group, ...Object.fromEntries(ARRAYS.map((a) => [a, group[a].slice()])) });

/** Worker only. */
export const writeGroup = (folder: FileSystemDirectoryHandle, name: string, group: GroupUpload): Promise<void> =>
  writeArrays(folder, name, { ranges: group.ranges, hasScreen: group.hasScreen } satisfies GroupInfo, ARRAYS.map((a) => group[a]));

/** Worker only. Every better tree that is there. */
export async function readBetter(folder: FileSystemDirectoryHandle): Promise<BetterTree[]> {
  const trees: BetterTree[] = [];
  for await (const name of folder.keys()) {
    const file = name.startsWith(BETTER) ? await readArrays<{ part: number; triangles: number }[]>(folder, name) : null;
    file?.info.forEach((set, i) => trees.push({ ...set, nodes: file.arrays[i * 2], order: file.arrays[i * 2 + 1] }));
  }
  return trees;
}

/** Worker only. */
export const writeBetter = (folder: FileSystemDirectoryHandle, trees: readonly BetterTree[]): Promise<void> =>
  writeArrays(folder, `${BETTER}${trees[0].part}`, trees.map(({ part, triangles }) => ({ part, triangles })), trees.flatMap((t) => [t.nodes, t.order]));
