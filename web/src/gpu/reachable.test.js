import { expect, test } from 'bun:test';
import { reachable } from './reachable';

test('only what an entry point needs stays, in its order', () => {
  const shared = `// fn commented() {}
const A = 1.0; /* const B = 2.0; */
struct Used { a: f32, b: array<f32, 2> }
struct Unused { a: f32 }
fn helper(u: Used) -> f32 { if (u.a > A) { return 1.0; } return A; }
fn lonely() -> f32 { return A; }
@group(0) @binding(0) var<storage, read> used: array<Used>;
@group(0) @binding(1) var<storage, read> unused: array<Unused>;`;
  const own = `override SIZE: f32 = 1.0;
@compute @workgroup_size(8, 8) fn go(@builtin(global_invocation_id) id: vec3u) { _ = helper(used[id.x]); }`;
  const code = reachable([shared, own]);
  for (const name of ['const A', 'struct Used', 'fn helper', 'read> used', 'override SIZE', '@compute @workgroup_size(8, 8) fn go']) expect(code).toContain(name);
  for (const name of ['Unused', 'lonely', 'read> unused', 'commented', 'const B']) expect(code).not.toContain(name);
  expect(code.indexOf('struct Used')).toBeLessThan(code.indexOf('fn helper'));
});
