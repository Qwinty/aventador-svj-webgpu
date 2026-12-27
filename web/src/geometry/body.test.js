// Three workers share the body; joined, their work must be what one worker makes alone.
import { expect, test } from 'bun:test';
import { MaterialId } from '../generated/abi';
import { prepareGroup } from '../gpu/prepare';
import { buildStage, join, readMesh, writeMesh } from './body';

const wasmFile = Bun.file(new URL('../../public/wasm/svj_wasm.wasm', import.meta.url));
const start = async () => (await WebAssembly.instantiate(await wasmFile.arrayBuffer())).instance.exports;
const [SHELL, FRONT, SIDES, TRUNK, REAR, BAY] = [0, 1, 2, 3, 4, 5];
const hashes = ({ vertices, indices }) => [Bun.hash(vertices), Bun.hash(indices)];

const NODE_BYTES = 32;
const VERTEX_WORDS = 8;

/** Rows of triangles over shared vertices, one part and one leaf each. In every row the last corner is glass although
 * the triangle is not, so `prepareGroup` has to add a vertex. */
function rows(parts) {
  const vertices = new Float32Array(parts * 5 * VERTEX_WORDS);
  const words = new Uint32Array(vertices.buffer);
  const nodes = new Float32Array(parts * VERTEX_WORDS);
  const links = new Uint32Array(nodes.buffer);
  const indices = [];
  for (let p = 0; p < parts; p++) {
    for (let i = 0; i < 5; i++) {
      vertices.set([i * 0.1, i % 2, p], (p * 5 + i) * VERTEX_WORDS);
      words[(p * 5 + i) * VERTEX_WORDS + 7] = (i === 4 ? MaterialId.window_glass : MaterialId.body_paint) | (p << 16);
    }
    for (let t = 0; t < 3; t++) indices.push(p * 5 + t, p * 5 + t + 1, p * 5 + t + 2);
    nodes.set([0, 0, p], p * VERTEX_WORDS);
    nodes.set([0.4, 1, p], p * VERTEX_WORDS + 4);
    links[p * VERTEX_WORDS + 7] = 3;
  }
  /** What the packer leaves of the parts `from..to`. */
  return (from, to) => ({
    vertices: new Uint8Array(vertices.buffer.slice(0)),
    vertexCount: parts * 5,
    indices: Uint32Array.from(indices.slice(from * 9, to * 9)),
    nodes: new Uint8Array(nodes.buffer.slice(from * NODE_BYTES, to * NODE_BYTES)),
    ranges: Array.from({ length: to - from }, (_, k) => ({ group: 'body', part: from + k, min: [0, 0, from + k], max: [0.4, 1, from + k], firstIndex: k * 9, indexCount: 9, firstNode: k, nodeCount: 1 })),
  });
}

test('shares joined equal the whole', () => {
  const packed = rows(7);
  const [first, ...others] = [packed(0, 2), packed(2, 5), packed(5, 7)];
  const prepared = others.map((share) => {
    const b = prepareGroup(share);
    const own = b.vertices.slice(share.vertexCount * VERTEX_WORDS);
    expect(own.length).toBe(share.ranges.length * VERTEX_WORDS);
    return { ...b, vertices: own };
  });
  expect(join([prepareGroup(first), ...prepared], first.vertexCount)).toEqual(prepareGroup(packed(0, 7)));
});

test('sides and rear built elsewhere on the shell give the same body', async () => {
  const [first, second, third, alone] = await Promise.all([start(), start(), start(), start()]);
  first.svj_body_stage(SHELL);
  const shell = readMesh(first, first.svj_body_mesh());
  writeMesh(second, 'mesh', shell);
  writeMesh(third, 'mesh', shell);
  first.svj_body_stage(FRONT);
  first.svj_body_stage(TRUNK);
  writeMesh(first, 'sides', buildStage(second, SIDES));
  const { vertices } = buildStage(third, REAR);
  writeMesh(first, 'rear', { vertices, indices: readMesh(third, third.svj_body_mesh()).indices });
  first.svj_body_stage(BAY);

  for (let k = SHELL; k <= BAY; k++) alone.svj_body_stage(k);
  expect(hashes(readMesh(first, first.svj_body_mesh()))).toEqual(hashes(readMesh(alone, alone.svj_body_mesh())));
}, 60_000);
