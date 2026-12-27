// Reads what gpu/baked.ts has worked out, three words for a corner. The first two hold for each of the eight lamps of the
// studio the root of the light it sends per brightness; the last how open the corner is on average (x) and to which side.
const BAKED_MOST = 4.0;
struct Baked { light: vec3f, open: vec4f }

/// The light on the surface: irradiance, so a matt one shines with `diffuse * light / PI`. It follows `view.hall`.
fn baked_light(a: vec4f, b: vec4f) -> vec3f {
  let l = a * a * BAKED_MOST;
  let m = b * b * BAKED_MOST;
  return l.x * frame.lights[0].emission + l.y * frame.lights[1].emission + l.z * frame.lights[2].emission + l.w * frame.lights[3].emission
    + m.x * frame.lights[4].emission + m.y * frame.lights[5].emission + m.z * frame.lights[6].emission + m.w * frame.lights[7].emission;
}
/// Share of what lies around `r` that a surface with normal `n` gets to see. Compared with a corner that nothing covers:
/// half of the sphere is hidden from that one, too, by its own surface.
fn baked_openness(open: vec4f, n: vec3f, r: vec3f) -> f32 {
  return smoothstep(0.05, 0.75, (open.x + dot(open.yzw, r)) / max(0.5 + 0.75 * dot(n, r), 0.35));
}
