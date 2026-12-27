// Lays the nearest casing over the shaded machinery, as clear glass. The raster stage only says which triangle is
// nearest in each pixel; edges are smoothed by the blending of frames.
@group(1) @binding(0) var casing_ids: texture_2d<u32>;
@group(1) @binding(1) var casing_depth: texture_depth_2d;
@group(1) @binding(2) var opaque_depth: texture_depth_multisampled_2d;
@group(1) @binding(3) var opaque: texture_2d<f32>;
@group(1) @binding(4) var out_color: texture_storage_2d<rgba16float, write>;

fn lay_over(behind: vec3f, p: vec2u) -> vec3f {
  let id = textureLoad(casing_ids, p, 0).xy;
  let packed = id.x | (id.y << 16u);
  if (packed == 0u) { return behind; }
  let depth = textureLoad(casing_depth, p, 0);
  var shown = 0.0;
  let first = first_seat(p);
  for (var j = 0u; j < 4u; j++) { shown += select(0.0, frame.seats[j], depth > textureLoad(opaque_depth, p, (j - first) & 3u)); }
  if (shown == 0.0) { return behind; }
  let d = camera_ray(vec2f(p) + 0.5);
  let hit = hit_triangle(packed - 1u, frame.eye, d);
  let s = surface_at(hit.triangle, hit.u, hit.v, d, frame.pixel_angle * hit.t);
  let look = casing_look(s, dot(s.n, -d));
  let r = reflect(d, s.n);
  var added = look.glow;
  if (dot(r, s.ng) > 0.0) { added += look.fresnel * lights_blurred(s.p, r, lobe_sigma(0.0, s.spread)); }
  return mix(behind, behind * look.transmit * (1.0 - look.fresnel) + added, shown * frame.inside);
}

@compute @workgroup_size(8, 8)
fn lay_casings(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= vec2u(frame.resolution))) { return; }
  let machinery = textureLoad(opaque, id.xy, 0);
  textureStore(out_color, id.xy, vec4f(lay_over(machinery.rgb, id.xy), machinery.a));
}
