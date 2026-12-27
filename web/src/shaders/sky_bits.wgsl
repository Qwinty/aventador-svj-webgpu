// Which parts of the sky a corner of the car sees: a bit for each of 5 x 6 fields of the upper half (octahedral), written by
// baked_shares.wgsl. A lamp mirrored in polish is one narrow tube: an average of all sides cannot tell whether it is hidden.
const SKY = vec2u(5u, 6u);
fn sky_direction(k: u32) -> vec3f {
  let e = (vec2f(vec2u(k % SKY.x, k / SKY.x)) + 0.5) / vec2f(SKY) * 2.0 - 1.0;
  let o = vec2f(e.x + e.y, e.x - e.y) * 0.5;
  return normalize(vec3f(o.x, 1.0 - abs(o.x) - abs(o.y), o.y));
}
/// Of three corners at once, how free the sky is towards `d`: between the four fields around it.
fn sky_seen(bits: vec3u, d: vec3f) -> vec3f {
  let o = d.xz / (abs(d.x) + max(d.y, 0.0) + abs(d.z));
  let at = clamp((vec2f(o.x + o.y, o.x - o.y) * 0.5 + 0.5) * vec2f(SKY) - 0.5, vec2f(0.0), vec2f(SKY - 1u));
  let base = min(vec2u(at), SKY - 2u);
  let f = at - vec2f(base);
  let k = base.x + base.y * SKY.x;
  let row = mix(vec3f((bits >> vec3u(k)) & vec3u(1u)), vec3f((bits >> vec3u(k + 1u)) & vec3u(1u)), f.x);
  let next = mix(vec3f((bits >> vec3u(k + SKY.x)) & vec3u(1u)), vec3f((bits >> vec3u(k + SKY.x + 1u)) & vec3u(1u)), f.x);
  return mix(row, next, f.y);
}
