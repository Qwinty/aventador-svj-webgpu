import { expect, test } from 'bun:test';

const wasmFile = Bun.file(new URL('../../public/wasm/svj_wasm.wasm', import.meta.url));
const start = async () => (await WebAssembly.instantiate(await wasmFile.arrayBuffer())).instance.exports;
const [SHELL, FRONT, TRUNK, REAR] = [0, 1, 3, 4];

/** Corners and triangles behind a header. */
function read(wasm, header) {
  const [v, vertices, i, indices] = new Uint32Array(wasm.memory.buffer, header, 4);
  return [wasm.memory.buffer.slice(v, v + vertices * 32), wasm.memory.buffer.slice(i, i + indices * 4)];
}

// worker.ts builds the rear in a worker of its own while another one builds front and trunk.
test('the rear of the body needs nothing but the shell', async () => {
  const [usual, alone] = [await start(), await start()];
  usual.svj_body_stage(SHELL);
  const shell = read(usual, usual.svj_body_mesh());
  usual.svj_body_stage(FRONT);
  usual.svj_body_stage(TRUNK);
  const wanted = read(usual, usual.svj_body_stage(REAR)).map((b) => Bun.hash(b));

  const header = alone.svj_body_room(0, shell[0].byteLength / 32, shell[1].byteLength / 4);
  const [v, , i] = new Uint32Array(alone.memory.buffer, header, 4);
  new Uint8Array(alone.memory.buffer).set(new Uint8Array(shell[0]), v);
  new Uint8Array(alone.memory.buffer).set(new Uint8Array(shell[1]), i);
  expect(read(alone, alone.svj_body_stage(REAR)).map((b) => Bun.hash(b))).toEqual(wanted);
}, 60_000);
