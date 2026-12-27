// bun web/scripts/raytrees.mjs FILE.wasm FOLDER : the prepared groups as raw files for crates/svj-raytree/examples/lab.rs.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { BuildGroup } from '../src/generated/abi.ts';
import { readPacked } from '../src/geometry/wasm.ts';
import { prepareGroup } from '../src/gpu/prepare.ts';

const [file, folder] = process.argv.slice(2);
const module = new WebAssembly.Module(readFileSync(file));
mkdirSync(folder, { recursive: true });
for (const name of Object.keys(BuildGroup).filter((n) => n !== 'test_rig')) {
  const wasm = new WebAssembly.Instance(module).exports;
  const group = prepareGroup(readPacked(wasm, wasm.svj_build_group(BuildGroup[name]), name));
  // Part, root, first triangle, triangles, box.
  const ranges = new Uint32Array(group.ranges.length * 10);
  const boxes = new Float32Array(ranges.buffer);
  group.ranges.forEach((r, i) => {
    ranges.set([r.part, r.root, r.firstIndex / 3, r.indexCount / 3], i * 10);
    boxes.set([...r.min, ...r.max], i * 10 + 4);
  });
  for (const [what, a] of Object.entries({ vertices: group.vertices, indices: group.indices, nodes: group.nodes, order: group.order, ranges })) {
    writeFileSync(`${folder}/${name}.${what}`, new Uint8Array(a.buffer, a.byteOffset, a.byteLength));
  }
}
