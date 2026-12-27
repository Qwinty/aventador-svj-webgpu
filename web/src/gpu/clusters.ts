// Cuts every part into runs of neighbouring triangles, small enough to be left out of a picture one by one.
// The index buffer already follows the leaves of the packer's binary BVH, so each of its subtrees is such a run
// and brings its box along.
import type { SceneGeometry } from '../contracts';

/** Least corner and first triangle, then greatest corner and the count with the part in the upper half. */
export const CLUSTER_WORDS = 8;
export const CLUSTER_TRIANGLES = 512;

/** Runs of glass alone are left out: glass is drawn part by part. */
export function cutClusters({ nodes, ranges }: SceneGeometry, isGlass: (triangle: number) => boolean): Uint32Array<ArrayBuffer> {
  const words = new Uint32Array(nodes.buffer, nodes.byteOffset, nodes.byteLength / 4);
  const out: number[] = [];
  for (const { part, firstNode, firstIndex, indexCount } of ranges) {
    const start = firstIndex / 3;
    /** First triangle below a node: that of its leftmost leaf. */
    const firstOf = (node: number): number => {
      let at = (firstNode + node) * 8;
      while (words[at + 7] === 0) at = (firstNode + words[at + 3]) * 8;
      return words[at + 3];
    };
    const visit = (node: number, first: number, count: number): void => {
      const at = (firstNode + node) * 8;
      if (count > CLUSTER_TRIANGLES && words[at + 7] === 0) {
        const left = words[at + 3];
        const cut = firstOf(left + 1);
        visit(left, first, cut - first);
        visit(left + 1, cut, first + count - cut);
        return;
      }
      let opaque = false;
      for (let t = first; t < first + count && !opaque; t++) opaque = !isGlass(start + t);
      if (opaque) out.push(...words.subarray(at, at + 3), start + first, ...words.subarray(at + 4, at + 7), count | (part << 16));
    };
    visit(0, 0, indexCount / 3);
  }
  return Uint32Array.from(out);
}
