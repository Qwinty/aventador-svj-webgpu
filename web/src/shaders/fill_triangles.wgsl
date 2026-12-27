// The triangles of the ray trees, copied out of the vertices in the order of the leaves; see gpu/trees.ts.
struct Fill { first: u32, count: u32 }
struct FillVertex { x: f32, y: f32, z: f32, normal: u32, tangent: u32, u: f32, v: f32, material_part: u32 }
/// `WideTriangle` in common.wgsl, with its `TRIANGLE_STEPS` and `TRIANGLE_REACH`.
struct FillTriangle { lower: vec3u, id: u32, upper: vec3u, kind: u32 }

@group(0) @binding(0) var<uniform> fill: Fill;
@group(0) @binding(1) var<storage, read> fill_vertices: array<FillVertex>;
@group(0) @binding(2) var<storage, read> fill_indices: array<u32>;
@group(0) @binding(3) var<storage, read> ids: array<u32>;
@group(0) @binding(4) var<storage, read_write> triangles_out: array<FillTriangle>;
/// What the triangles of a part are marked with (`marksOf` in gpu/join.ts), one word per part behind the roles and the
/// shares of dissolve.wgsl.
@group(0) @binding(5) var<storage, read> part_marks: array<u32>;

/// A corner on the grid.
fn corner(i: u32) -> vec3u {
  let v = fill_indices[i];
  let p = vec3f(fill_vertices[v].x, fill_vertices[v].y, fill_vertices[v].z);
  return vec3u(clamp(round((p + 4.0) * 262144.0), vec3f(0.0), vec3f(2097151.0)));
}

/// All x, all y, all z.
fn axes(a: vec3u, b: vec3u, c: vec3u) -> array<vec3u, 3> {
  return array<vec3u, 3>(vec3u(a.x, b.x, c.x), vec3u(a.y, b.y, c.y), vec3u(a.z, b.z, c.z));
}

@compute @workgroup_size(64)
fn fill_triangles(@builtin(global_invocation_id) at: vec3u) {
  if (at.x >= fill.count) { return; }
  let id = ids[at.x];
  // Its first corner speaks for all of it, and must agree with the `glass()` entries of `define_material`.
  let material_part = fill_vertices[fill_indices[id * 3u]].material_part;
  let material = material_part & 0xffffu;
  let glass = material == MAT_WINDOW_GLASS || material == MAT_WINDOW_GLASS_TINTED || material == MAT_DOOR_GLASS || material == MAT_ENGINE_GLASS || material == MAT_LAMP_LENS_CLEAR || material == MAT_LAMP_LENS_RED;
  let all = axes(corner(id * 3u), corner(id * 3u + 1u), corner(id * 3u + 2u));
  let mark = select(0u, 1u, glass) | part_marks[2u * PART_COUNT + (material_part >> 16u)];
  triangles_out[fill.first + at.x] = FillTriangle(all[0] | (all[2] << vec3u(21u)), id, all[1] | ((all[2] >> vec3u(11u)) << vec3u(21u)), mark);
}
