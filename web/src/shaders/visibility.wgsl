enable primitive_index;
// Raster stage of the real-time renderer. It writes only which triangle covers each of the four MSAA
// samples; all shading happens afterwards, once per pixel and surface.
override MIRRORED: bool = false;
/// Which triangles to draw.
override KEEP: u32 = 0u;
const OPAQUE = 0u;
/// The casings of engine and gearbox, as the glass they turn to.
const CASING = 1u;
const PANE = 2u;

/// Number of every triangle in the culled index buffer; see cull.wgsl.
@group(1) @binding(0) var<storage, read> drawn_triangles: array<u32>;

struct Raster {
  @builtin(position) @invariant clip: vec4f,
  @location(0) @interpolate(flat, first) first_triangle: u32,
  @location(1) height: f32,
}

fn raster(i: u32, first_triangle: u32, keep: u32, mirrored: bool) -> Raster {
  let v = vertices[i];
  // Whole triangles drop out here: collapsed to a point they cost no fragments.
  let pane = materials[v.material_part & 0xffffu].glass > 0.0;
  if (pane != (keep == PANE) || (keep == CASING && roles[v.material_part >> 16u] != ROLE_GLASS_CASING)) { return Raster(vec4f(2.0, 2.0, 0.5, 1.0), first_triangle, 0.0); }
  let world = pose[v.material_part >> 16u] * vec4f(v.x, v.y, v.z, 1.0);
  if (mirrored) { return Raster(frame.mirror_view_projection * world, first_triangle, world.y); }
  return Raster(frame.view_projection * world, first_triangle, world.y);
}
@vertex
fn raster_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) first_triangle: u32) -> Raster {
  return raster(i, first_triangle, KEEP, MIRRORED);
}
/// For `shade_glass`: the highest bit says whether this is the mirror image.
@vertex
fn glass_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) first_triangle: u32) -> Raster {
  return raster(i, first_triangle, PANE, (first_triangle & 0x80000000u) != 0u);
}

@fragment
fn raster_id(in: Raster, @builtin(primitive_index) primitive: u32) -> @location(0) vec2u {
  // Tyres keep their unloaded radius and reach below the floor; the mirror camera would see that part.
  if (MIRRORED && in.height < 0.0) { discard; }
  let id = in.first_triangle + primitive + 1u;
  return vec2u(id & 0xffffu, id >> 16u);
}
@fragment
fn raster_drawn(in: Raster, @builtin(primitive_index) primitive: u32) -> @location(0) vec2u {
  if (MIRRORED && in.height < 0.0) { discard; }
  let id = drawn_triangles[primitive] + 1u;
  return vec2u(id & 0xffffu, id >> 16u);
}

struct Dissolving {
  @builtin(position) @invariant clip: vec4f,
  @location(0) @interpolate(flat, first) first_triangle: u32,
  @location(1) height: f32,
  @location(2) @interpolate(flat, first) seats: u32,
}
@vertex
fn dissolve_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) first_triangle: u32) -> Dissolving {
  let r = raster(i, first_triangle, OPAQUE, MIRRORED);
  return Dissolving(r.clip, r.first_triangle, r.height, seats_of(vertices[i].material_part >> 16u));
}
struct Sampled { @location(0) id: vec2u, @builtin(sample_mask) mask: u32 }
/// While parts are half there: each only in the samples whose seat shows it.
@fragment
fn dissolve_drawn(in: Dissolving, @builtin(primitive_index) primitive: u32) -> Sampled {
  if (MIRRORED && in.height < 0.0) { discard; }
  let id = drawn_triangles[primitive] + 1u;
  return Sampled(vec2u(id & 0xffffu, id >> 16u), (in.seats * 17u) >> first_seat(vec2u(in.clip.xy)));
}

/// The floor plane writes depth but no triangle, so it hides whatever dips below it.
@vertex
fn floor_vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let corner = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
  return frame.view_projection * vec4f(corner.x * 60.0, 0.0, corner.y * 60.0, 1.0);
}
@fragment
fn floor_id() -> @location(0) vec2u { return vec2u(0u); }
