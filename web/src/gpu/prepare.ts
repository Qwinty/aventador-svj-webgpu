// The renderer's share of the loading work: turns one packed build group into what the GPU reads. Runs in the
// group's worker, except `placed`, which only shifts references during the upload. The ray trees go another way, trees.ts.
import type { GroupUpload, SceneGeometry } from '../contracts';
import { MaterialId, VERTEX_STRIDE } from '../generated/abi';
import { CLUSTER_WORDS, cutClusters } from './clusters';
import { buildWide } from './wide';

const VERTEX_WORDS = VERTEX_STRIDE / 4;
/** Must agree with the `glass()` entries of `define_material` and with fill_triangles.wgsl. */
export const GLASS_MATERIALS = new Set<number>([MaterialId.window_glass, MaterialId.window_glass_tinted, MaterialId.door_glass, MaterialId.engine_glass, MaterialId.lamp_lens_clear, MaterialId.lamp_lens_red]);

/** The raster stage hides glass vertex by vertex, so a triangle needs one answer for all three corners:
 * the material of its first corner, as everywhere else. Corners that disagree get a copy of their own. */
function splitMixedGlass(geometry: SceneGeometry): SceneGeometry {
  const source = new Uint32Array(geometry.vertices.buffer, geometry.vertices.byteOffset, geometry.vertices.byteLength / 4);
  const { indices } = geometry;
  const isGlass = (i: number) => GLASS_MATERIALS.has(source[indices[i] * VERTEX_WORDS + 7] & 0xffff);
  const copies: number[] = [];
  let fixed = indices;
  for (let i = 0; i < indices.length; i += 3) {
    const glass = isGlass(i);
    for (const corner of [i + 1, i + 2]) {
      if (isGlass(corner) === glass) continue;
      if (fixed === indices) fixed = indices.slice();
      fixed[corner] = geometry.vertexCount + copies.length / VERTEX_WORDS;
      const at = indices[corner] * VERTEX_WORDS;
      copies.push(...source.subarray(at, at + 7), source[indices[i] * VERTEX_WORDS + 7]);
    }
  }
  if (copies.length === 0) return geometry;
  const words = new Uint32Array(source.length + copies.length);
  words.set(source);
  words.set(copies, source.length);
  return { ...geometry, vertices: new Uint8Array(words.buffer), indices: fixed, vertexCount: words.length / VERTEX_WORDS };
}

export function prepareGroup(packed: SceneGeometry): GroupUpload {
  const geometry = splitMixedGlass(packed);
  const { nodes, order, roots } = buildWide(geometry);
  const { indices } = geometry;
  const vertices = new Uint32Array(geometry.vertices.buffer, geometry.vertices.byteOffset, geometry.vertices.byteLength / 4);
  const isGlass = (triangle: number) => GLASS_MATERIALS.has(vertices[indices[triangle * 3] * VERTEX_WORDS + 7] & 0xffff);
  const ranges = geometry.ranges.map((range, r) => {
    const { firstIndex, indexCount } = range;
    let glassTriangles = 0;
    for (let i = firstIndex; i < firstIndex + indexCount; i += 3) if (isGlass(i / 3)) glassTriangles++;
    return { ...range, root: roots[r], glassTriangles };
  });
  let hasScreen = false;
  for (let i = 7; i < vertices.length && !hasScreen; i += VERTEX_WORDS) hasScreen = (vertices[i] & 0xffff) === MaterialId.tft_screen;
  return { vertices, indices, nodes, order, clusters: cutClusters(geometry, isGlass), ranges, hasScreen };
}

/** Gives the memory of uploaded groups back at once: half a gigabyte would otherwise wait for the garbage collector. */
export function release(groups: readonly GroupUpload[]): void {
  const buffers = new Set(groups.flatMap((g) => [g.vertices, g.indices, g.nodes, g.order, g.clusters].map((a) => a.buffer)));
  for (const buffer of buffers) buffer.transfer(0);
}

interface Piece {
  array: 'vertices' | 'indices' | 'clusters';
  /** Bytes into the buffer of that name. */
  offset: number;
  data: Uint32Array<ArrayBuffer>;
}

/** Lays the groups one behind the other. References are shifted in place, one array per step. */
export function* placed(groups: readonly GroupUpload[]): Generator<Piece> {
  let [vertex, triangle, cluster] = [0, 0, 0];
  for (const { vertices, indices, clusters } of groups) {
    yield { array: 'vertices', offset: vertex * VERTEX_STRIDE, data: vertices };
    for (let i = 0; i < indices.length; i++) indices[i] += vertex;
    yield { array: 'indices', offset: triangle * 12, data: indices };
    for (let i = 3; i < clusters.length; i += CLUSTER_WORDS) clusters[i] += triangle;
    yield { array: 'clusters', offset: cluster * CLUSTER_WORDS * 4, data: clusters };
    vertex += vertices.length / VERTEX_WORDS;
    triangle += indices.length / 3;
    cluster += clusters.length / CLUSTER_WORDS;
  }
}
