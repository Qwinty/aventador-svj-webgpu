// The thinned car in the browser's store, for later visits. Reading and writing only in a worker, like the file format they use.
import { readArrays, writeArrays } from '../geometry/cache';
import type { Arrived } from './geometry';
import type { SmallMesh } from './thin';

/** Of `openCache`: a place of its own, or each renderer would throw away what the other has kept. */
export const SMALL_FOLDER = 'small geometry';
/** The car, and what shows only when one looks inside. */
export type SmallFile = 'car' | 'internals';
type About = Omit<Arrived, 'fine' | 'coarse'> & { has: [fine: boolean, coarse: boolean] };

/** What the file says about the pieces, and all their arrays in words. */
export function pack(pieces: readonly Arrived[]): { info: About[]; arrays: Uint32Array<ArrayBuffer>[] } {
  const words = ({ places, normals, indices }: SmallMesh) => [new Uint32Array(places.buffer, places.byteOffset, places.length / 2), normals, indices];
  return {
    info: pieces.map(({ fine, coarse, ...about }) => ({ ...about, has: [fine !== null, coarse !== null] })),
    arrays: pieces.flatMap(({ fine, coarse }) => [fine, coarse].flatMap((m) => (m ? words(m) : []))),
  };
}

export function unpack(info: readonly About[], arrays: readonly Uint32Array<ArrayBuffer>[]): Arrived[] {
  let at = 0;
  const mesh = (there: boolean): SmallMesh | null => {
    if (!there) return null;
    const [places, normals, indices] = arrays.slice(at, at += 3);
    return { places: new Uint16Array(places.buffer, places.byteOffset, places.length * 2), normals, indices };
  };
  return info.map(({ has, ...about }) => ({ ...about, fine: mesh(has[0]), coarse: mesh(has[1]) }));
}

/** Copied to the worker that keeps the car in one message, unless a single piece is larger. */
const HANDFUL_BYTES = 1 << 20;
const bytesOf = (mesh: SmallMesh | null) => (mesh ? mesh.places.byteLength + mesh.normals.byteLength + mesh.indices.byteLength : 0);
/** Cuts the car into handfuls of so many bytes at `most`. */
export function handfuls(car: readonly Arrived[], most = HANDFUL_BYTES): Arrived[][] {
  const all: Arrived[][] = [];
  let room = 0;
  for (const piece of car) {
    const bytes = bytesOf(piece.fine) + bytesOf(piece.coarse);
    if (all.length === 0 || bytes > room) {
      all.push([]);
      room = most;
    }
    all.at(-1)!.push(piece);
    room -= bytes;
  }
  return all;
}

export async function readCar(folder: FileSystemDirectoryHandle, name: SmallFile): Promise<Arrived[] | null> {
  const file = await readArrays<About[]>(folder, name);
  return file && unpack(file.info, file.arrays);
}

export function writeCar(folder: FileSystemDirectoryHandle, name: SmallFile, pieces: readonly Arrived[]): Promise<void> {
  const { info, arrays } = pack(pieces);
  return writeArrays(folder, name, info, arrays);
}
