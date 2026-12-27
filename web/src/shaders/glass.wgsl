enable primitive_index;
// Windows and lamp lenses of the real-time renderer, drawn over the shaded opaque image. Every layer multiplies what
// is behind it and adds its own light, so no sorting is needed.
struct GlassTargets { @location(0) added: vec4f, @location(1) passed: vec4f }
/// What the nearest pane sees of the lamps, at half size; see glass_sight.wgsl. A single texel in the mirror pass.
@group(1) @binding(0) var glass_sight: texture_2d<f32>;
/// What the pane lies over, see `shown_of`.
@group(1) @binding(1) var opaque_depth: texture_depth_multisampled_2d;

/// How much of a pixel shows a pane, `near` being its depth there: the seats that show its part and nothing that stands before it.
/// While parts are half there panes are drawn over all four samples (`glassPass` in realtime.ts), for these do not count alike then.
fn shown_of(part: u32, pixel: vec2u, near: f32) -> f32 {
  if ((frame.tlas_flags & 2u) == 0u) { return 1.0; }
  let shows = seats_of(part);
  let first = first_seat(pixel);
  var shown = 0.0;
  for (var j = 0u; j < 4u; j++) {
    if (((shows >> j) & 1u) == 1u && near > textureLoad(opaque_depth, pixel, (j - first) & 3u)) { shown += frame.seats[j]; }
  }
  return shown;
}

fn sight_at(pixel: vec2f, t: f32, p: vec3f) -> vec3f {
  let limit = vec2i(textureDimensions(glass_sight)) - 1;
  if (limit.x == 0) { return vec3f(1.0); }
  let q = pixel * 0.5 - 0.5;
  let base = vec2i(floor(q));
  let f = q - floor(q);
  var sum = vec4f(1e-4);
  var behind = false;
  for (var k = 0; k < 4; k++) {
    let o = vec2i(k & 1, k >> 1);
    let c = textureLoad(glass_sight, clamp(base + o, vec2i(0), limit), 0);
    let w = mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y));
    sum += vec4f(c.rgb, 1.0) * w * select(0.0, 1.0, abs(c.w - t) < 0.02 * t);
    behind = behind || (c.w > 0.0 && c.w < 0.98 * t);
  }
  // A window seen through another one is seen from inside the car, where the car hides the lamps from it.
  if (sum.w < 1e-3 && behind && all(abs(p - vec3f(0.0, 0.85, 0.2)) < vec3f(0.95, 0.40, 1.3))) { return vec3f(0.0); }
  return sum.rgb / sum.w;
}

@fragment
fn shade_glass(
  @builtin(position) position: vec4f,
  @location(0) @interpolate(flat, first) first_and_pass: u32,
  @builtin(primitive_index) primitive: u32,
) -> GlassTargets {
  // One pipeline for both views (see `glass_vertex`), because the browser keeps only 6 MB of them.
  // The mirror pass looks from under the floor, at half size.
  let mirrored = (first_and_pass & 0x80000000u) != 0u;
  let flip = select(vec3f(1.0), vec3f(1.0, -1.0, 1.0), mirrored);
  let size = select(1.0, 2.0, mirrored);
  let d = camera_ray(position.xy * size) * flip;
  let hit = hit_triangle((first_and_pass & 0x7fffffffu) + primitive, frame.eye * flip, d);
  let s = surface_at(hit.triangle, hit.u, hit.v, d, frame.pixel_angle * hit.t * size);
  if (mirrored && s.p.y < 0.0) { discard; }
  take_turn(vec2u(position.xy));
  dust_shows = !mirrored;
  let light = layer_light(s, d, sight_at(position.xy, hit.t, s.p));
  // Panes are not sorted, but a back face always has a front face before it.
  let added = light.added * select(vec3f(1.0), light.passed * light.passed * light.passed, s.back == 1u);
  let there = shown_of(s.part, vec2u(position.xy), frame.view_projection[3].z * position.w);
  let passed = mix(vec3f(1.0), light.passed, there);
  // The mirror also needs to know how far from the floor the glass is.
  return GlassTargets(vec4f(added * there, 1.0), vec4f(passed, 1.0 - select(0.0, (hit.t - frame.eye.y / max(d.y, 1e-4)) / GLASS_FAR, mirrored)));
}
