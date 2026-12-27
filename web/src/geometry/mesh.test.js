import { expect, test } from 'bun:test';
import { BuildGroup, VERTEX_STRIDE } from '../generated/abi';

const wasmFile = Bun.file(new URL('../../public/wasm/svj_wasm.wasm', import.meta.url));

/** Corners as they are, and every triangle as one line; sorted, because only the packed group is sorted by part and tree. */
async function group(call) {
  const { instance: { exports: wasm } } = await WebAssembly.instantiate(await wasmFile.arrayBuffer());
  const header = wasm[call](BuildGroup.brakes);
  const [v, vertices, i, indices] = new Uint32Array(wasm.memory.buffer, header, 4);
  const triangles = new Uint32Array(wasm.memory.buffer.slice(i, i + indices * 4));
  return {
    corners: Bun.hash(new Uint8Array(wasm.memory.buffer, v, vertices * VERTEX_STRIDE)),
    vertices,
    triangles: Array.from({ length: indices / 3 }, (_, k) => triangles.subarray(k * 3, k * 3 + 3).join(' ')).sort(),
  };
}

test('a group without its ray tree is the same mesh', async () => {
  const [plain, packed] = [await group('svj_group_mesh'), await group('svj_build_group')];
  expect(plain.vertices).toBeGreaterThan(10_000);
  expect(plain.vertices).toBe(packed.vertices);
  expect(plain.corners).toBe(packed.corners);
  expect(Bun.hash(plain.triangles.join('\n'))).toBe(Bun.hash(packed.triangles.join('\n')));
});
