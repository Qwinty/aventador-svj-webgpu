// How long every build group takes in the wasm module, and a hash of what comes out:
//   node scripts/geometry.mjs [FILE.wasm] [group,group]
// For changes that must not alter the car: compare the last column before and after. Where the time goes:
//   node --cpu-prof --cpu-prof-dir OUT scripts/geometry.mjs FILE.wasm body
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';

const NAMES = ['test_rig', 'wheels', 'brakes', 'suspension', 'body', 'engine_bay', 'monocoque', 'cutaway', 'cockpit', 'internals'];
/** Bytes of a vertex, an index, a node and a range. */
const STRIDES = [32, 4, 32, 48];
const [file = new URL('../public/wasm/svj_wasm.wasm', import.meta.url), only] = process.argv.slice(2);
const module = new WebAssembly.Module(readFileSync(file));
for (const [id, name] of NAMES.entries()) {
  if (only && !only.split(',').includes(name)) continue;
  const { exports } = new WebAssembly.Instance(module);
  const start = performance.now();
  const header = exports.svj_build_group(id);
  const ms = performance.now() - start;
  const h = new Uint32Array(exports.memory.buffer, header, 8);
  const hash = createHash('sha256');
  STRIDES.forEach((stride, i) => hash.update(new Uint8Array(exports.memory.buffer, h[i * 2], h[i * 2 + 1] * stride)));
  const mb = exports.memory.buffer.byteLength / 2 ** 20;
  console.log(`${name.padEnd(11)} ${ms.toFixed(0).padStart(6)} ms  ${mb.toFixed(0).padStart(5)} MB  ${String(h[3] / 3).padStart(8)} triangles  ${hash.digest('hex').slice(0, 16)}`);
  if (name !== 'body' || !exports.svj_body_stage) continue;
  const stages = [];
  for (let k = 0, before = performance.now(), at; (at = exports.svj_body_stage(k)) !== 0; k++, before = performance.now()) {
    const [text, length] = new Uint32Array(exports.memory.buffer, at + 16, 2);
    stages.push(`${new TextDecoder().decode(new Uint8Array(exports.memory.buffer, text, length))} ${(performance.now() - before).toFixed(0)}`);
  }
  console.log(`  its stages, ms: ${stages.join(', ')}`);
}
