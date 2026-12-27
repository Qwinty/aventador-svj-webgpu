// Whether the car stands before the tubes that its glass mirrors (`pane_field`). One ray for 2x2 pixels of the nearest pane, on
// one colour of a checkerboard in turns; a stage of its own, because with the ray loop inside it the glass shader takes four times as long wherever there is glass.
@group(1) @binding(0) var pane_ids: texture_2d<u32>;
@group(1) @binding(1) var pane_depth: texture_depth_2d;
@group(1) @binding(2) var opaque_depth: texture_depth_multisampled_2d;
/// The share of the lamps' light that arrives, and the distance of the pane; zero where there is none
/// or it is not this texel's turn, which `sight_at` leaves out.
@group(1) @binding(3) var out_sight: texture_storage_2d<rgba16float, write>;

/// A mirrored lamp dimmer than this shows nobody whether it should be there.
const LAMP_IN_GLASS = 0.004;

fn sight_of(id: vec2u) -> vec4f {
  let unknown = vec4f(1.0, 1.0, 1.0, 0.0);
  if (((id.x + id.y + frame.sample_index) & 1u) == 1u) { return unknown; }
  let v = textureLoad(pane_ids, id, 0).xy;
  let packed = v.x | (v.y << 16u);
  let behind = vec2i(min(id * 2u + 1u, vec2u(frame.resolution) - 1u));
  if (packed == 0u || textureLoad(opaque_depth, behind, 0) > textureLoad(pane_depth, id, 0)) { return unknown; }
  // Through another part of the four pixels each frame, for a smooth edge.
  let own = hash_u(id.x + id.y * 8192u);
  let u = fract(vec2f(unit_float(own), unit_float(hash_u(own))) + f32(frame.sample_index & 1023u) * vec2f(0.75487767, 0.56984029));
  let d = camera_ray((vec2f(id) + u) * 2.0);
  let hit = hit_triangle(packed - 1u, frame.eye, d);
  let s = surface_at(hit.triangle, hit.u, hit.v, d, frame.pixel_angle * hit.t);
  let r = reflect(d, s.n);
  let lamps = fresnel_coat(dot(s.n, -d)) * pane_field(s.p, s.n, r, 0.0);
  if (dot(r, s.ng) <= 0.0 || luminance(lamps) * frame.exposure < LAMP_IN_GLASS) { return vec4f(1.0, 1.0, 1.0, hit.t); }
  skip_casings();
  let blocked = trace(offset_origin(s.p, s.ng, r), r, 12.0, true).triangle != MISS;
  return vec4f(select(pass_through, vec3f(0.0), blocked), hit.t);
}

@compute @workgroup_size(8, 8)
fn look_from_glass(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_index) own_lane: u32) {
  lane = own_lane;
  if (any(id.xy * 2u >= vec2u(frame.resolution))) { return; }
  textureStore(out_sight, id.xy, sight_of(id.xy));
}
