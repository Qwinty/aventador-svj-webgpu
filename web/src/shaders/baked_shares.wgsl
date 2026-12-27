// What the big renderer keeps of a corner instead of asking shadow rays: which share of the light arrives, so that its own
// lamps and materials stay as they are. Two words: the share, those of the lamps in the cabin and how free the corner is
// downwards, 0 only when it sees nothing at all; then the sky (`sky_seen`). Comes after baked.wgsl and sky_bits.wgsl.

/// Whether a lamp mirrored from `d` arrives. What the surface itself hides is left out: such a mirror ray does not exist.
fn clear(i: u32, n: vec3f, d: vec3f) -> bool {
  let o = d / (abs(d.x) + abs(d.y) + abs(d.z));
  let cell = min(vec2u((o.xz * 0.5 + 0.5) * f32(NEAREST)), vec2u(NEAREST - 1u));
  let four = nearest[cell.x + cell.y * NEAREST];
  var sum = vec2f(0.0);
  for (var j = 0u; j < 4u; j++) {
    let k = (four >> (8u * j)) & 255u;
    let to = side_direction(k);
    sum += vec2f(sees(i, k), 1.0) * (square(max(dot(d, to) - 0.80, 0.0)) + 1e-6) * step(0.05, dot(n, to));
  }
  return sum.x >= sum.y * 0.5;
}
@compute @workgroup_size(64) fn bake_shares(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= corners.count) { return; }
  let i = corners.first + id.x;
  let at = standing(i);
  // How many sides see it, and those below it: those that do and all that could.
  var open = 0.0;
  var below = vec2f(0.0);
  for (var k = 0u; k < SIDES; k++) {
    let to = side_direction(k);
    open += sees(i, k) / f32(SIDES);
    if (to.y < 0.0) { below += vec2f(sees(i, k), 1.0) * max(dot(at.n, to), 0.0); }
  }
  var sky = 0u;
  if (open > 0.0) { for (var k = 0u; k < SKY.x * SKY.y; k++) { sky |= select(0u, 1u << k, clear(i, at.n, sky_direction(k))); } }
  // Of the studio, of the panel in the cabin and of its lamps, all without shade; and what arrives of the studio.
  var all = vec3f(0.0);
  var arriving = 0.0;
  let points = points_at(at.p);
  // The wheels have a light of their own: what matters is how much of that arrives.
  let c = corner_at(i);
  light_as(c.material, c.part >= PART_WHEEL_SPIN && c.part < PART_UPRIGHT, at.p, at.n);
  for (var k = 0u; k < points; k++) {
    let point = light_points[point_for(k, at.p)];
    let l = frame.lights[point.light];
    let to = point.position - at.p;
    let d2 = dot(to, to);
    let d = to * inverseSqrt(d2);
    let facing = vec2f(-dot(d, light_normal(l)), dot(at.n, d));
    if (min(facing.x, facing.y) <= 0.0) { continue; }
    let e = luminance(point.radiance_area) * facing.x * facing.y / d2
      * edge_share(point.light, at.p) * reach(point.light, at.p);
    if (k < STUDIO_POINTS) {
      all.x += e;
      arriving += e * arrives(i, d);
    } else if (k < LAMP_POINTS) { all.y += e; } else { all.z += e; }
  }
  let sum = max(all.x + all.y + all.z, 1e-9);
  baked_out[i * 2u] = pack4x8unorm(vec4f(select(saturate(open * 2.0), arriving / max(all.x, 1e-9), all.x > 1e-6), sqrt(all.yz / sum), select(0.0, max(below.x / max(below.y, 1e-3), 0.01), open > 0.0)));
  baked_out[i * 2u + 1u] = sky;
}
