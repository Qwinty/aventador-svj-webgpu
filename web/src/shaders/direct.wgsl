// Noise-free direct lighting for the real-time renderer. It evaluates the same BSDF as the path
// tracer: wide lobes by a fixed quadrature over the softboxes, narrow ones by an analytic blur of
// the softbox profile around the mirror direction.

/// Below this roughness a lobe is narrower than the spacing of the quadrature points.
const NARROW = 0.11;

/// Angular half-width that makes the smoothstep blur match a GGX lobe of roughness `alpha`.
fn lobe_sigma(alpha: f32, spread: f32) -> f32 { return 1.9 * alpha + 1.2 * spread; }

/// Threads mirror a thin cone round themselves: neither a few points nor a blurred ray finds what it meets. See `cloth_light`.
fn is_thread(l: Lobe) -> bool { return l.alpha.y >= 0.9 && l.alpha.x < 0.25; }

fn widened(l: Lobe) -> Lobe {
  var w = l;
  // Every point stands for a patch of light about eight degrees wide.
  w.alpha = sqrt(l.alpha * l.alpha + 0.0042);
  return w;
}

/// Which share of the light points this pixel starts with. Neighbours differ: were they to change over
/// together, whole surfaces would pulse.
var<private> light_turn = 0u;
/// For pixels of a checkerboard: every 2x2 of one colour runs through four numbers.
/// The first bit changes from one to the next in every direction: a coarser pattern shows as stripes when the
/// surface moves in step with it.
fn take_turn(p: vec2u) { light_turn = (p.x & 1u) + 2u * (((p.x + 4096u - p.y) >> 1u) & 1u); }

/// Added to the squared roughness of whatever meets the walls: one row of points stands for their whole height of 2.6 metres.
const WALL_TALL = 0.0066;
/// How far, as a share of its stretch of the strip, a point there is drawn out along it. Seen from the car the points
/// lie up to 45 degrees apart, and paint would mirror each as a spot.
const STRIP_DRAWN = 0.7;

/// The light point after `k`; with `whole_strips` none of the strips' points is left out.
fn next_of_all(k: u32, stride: u32, turn: u32, whole_strips: bool) -> u32 {
  if (!whole_strips || k >= STRIPS_TO) { return next_point(k, stride); }
  if (k < STRIPS_FROM) { return min(k + stride, STRIPS_FROM); }
  return select(k + 1u, STRIPS_TO + turn, k + 1u == STRIPS_TO);
}

/// The part of `wide_light` that the flakes of paint give: they shine along the mirrored ray, the pigment to all sides, and
/// what blocks the one need not block the other.
var<private> flake_glow = vec3f(0.0);
/// The glow below the floor in them, all of it.
var<private> flake_floor = vec3f(0.0);

/// What a matt surface gets of the glow below the floor, against its emission times pi. The field is so even that hardly more counts
/// than how far the surface looks down: fitted over points and normals of the car and its raised doors, eight in ten within
/// 9 % (gpu/glow.test.js; fit again when that lamp changes).
const GLOW_FIT = vec4f(1.181, -0.471, 0.526, 0.012);
fn glow_on(p: vec3f, n: vec3f) -> f32 {
  let below = 0.5 - 0.5 * n.y;
  return below * (GLOW_FIT.x + p.y * (GLOW_FIT.y + GLOW_FIT.z * below) + GLOW_FIT.w * dot(p.xz, p.xz));
}

/// The looks of a glossy lobe: points on the half sphere of facets that the eye sees, before it is stretched by the roughness
/// (`lobe_sample`). Across, and the height as a share of what is to be seen.
const GLOW_GLINTS = array<vec3f, 2>(vec3f(0.7071, 0.7071, 0.70), vec3f(-0.7071, -0.7071, 0.35));
/// Paint shows its flakes on wide smooth panels. There each look drew the end of the field as an edge of its own: patches on
/// door and flank, too yellow where the two looks met it head on. With this many it is one soft fall, as path traced.
const FLAKE_GLINTS = array<vec3f, 16>(
  vec3f(1.0000, 0.0000, 0.0312), vec3f(-0.7374, 0.6755, 0.0938), vec3f(0.0874, -0.9962, 0.1562), vec3f(0.6084, 0.7936, 0.2188),
  vec3f(-0.9847, -0.1742, 0.2812), vec3f(0.8438, -0.5367, 0.3438), vec3f(-0.2596, 0.9657, 0.4062), vec3f(-0.4609, -0.8874, 0.4688),
  vec3f(0.9393, 0.3430, 0.5312), vec3f(-0.9243, 0.3816, 0.5938), vec3f(0.4238, -0.9057, 0.6562), vec3f(0.2993, 0.9542, 0.7188),
  vec3f(-0.8652, -0.5014, 0.7812), vec3f(0.9767, -0.2147, 0.8438), vec3f(-0.5751, 0.8181, 0.9062), vec3f(-0.1285, -0.9917, 0.9688));

/// The glow along `d`, against its emission: `light_profile` of that lamp alone, which lies level.
fn glow_along(p: vec3f, d: vec3f) -> f32 {
  if (d.y > -1e-3) { return 0.0; }
  let l = &frame.lights[FLOOR_GLOW];
  let at = p.xz - (*l).center.xz - d.xz * ((p.y - (*l).center.y) / d.y);
  let q = min(abs(at) / vec2f((*l).half_u, (*l).half_v), vec2f(1.0));
  let inside = smoothstep(vec2f(0.0), vec2f((*l).soft_u, (*l).soft_v), 1.0 - q);
  return inside.x * inside.y * exp(-(*l).sag * dot(q, q));
}
/// Down the slope of a surface, and across it.
fn slope_of(n: vec3f) -> mat2x3f {
  let across = normalize(cross(n, vec3f(0.0, 1.0, 0.0)) + vec3f(1e-5, 0.0, 0.0));
  return mat2x3f(across, cross(n, across));
}
/// The glow below the floor, which stands for what a pale floor throws back, on all wide lobes. Its field of 10 by 16 metres
/// reaches from under the car to the horizon: as four points, like the other lamps, it gave doors, sills and diffuser a third of
/// their light, for those points stand far away to all sides. Matt surfaces have a formula, glossy lobes read the field itself.
fn glow_light(m: Material, p: vec3f, ng: vec3f, v: vec3f, coat_v: f32) -> vec3f {
  var sum = m.diffuse * glow_on(p, m.n);
  var glossy = vec3f(0.0);
  // Gloss that looks or mirrors upwards meets none, and in the cabin nobody sees whether it has any (0.4 ms from the seats).
  if (ng.y < 0.9 && !in_cabin_light(p)) {
    // Paint has its flakes in the second lobe and nothing in the first.
    for (var j = select(0u, 1u, ONLY_PAINT); j < 2u; j++) {
      var l = m.a;
      if (j == 1u) { l = m.b; }
      if (l.f90 <= 0.0 || (min(l.alpha.x, l.alpha.y) < NARROW && !is_thread(l)) || reflect(-v, l.n).y > max(l.alpha.x, l.alpha.y)) { continue; }
      let axes = mat3x3f(l.t, cross(l.n, l.t), l.n);
      let vv = v * axes;
      if (vv.z <= 0.0) { continue; }
      let stretched = vec3f(vv.xy * l.alpha, vv.z);
      let lv = length(stretched);
      let w = stretched / lv;
      glossy = vec3f(0.0);
      for (var k = 0u; k < select(2u, 16u, ONLY_PAINT); k++) {
        var look = FLAKE_GLINTS[k];
        if (!ONLY_PAINT) { look = GLOW_GLINTS[k]; }
        let z = look.z * (1.0 + w.z) - w.z;
        let c = vec3f(look.xy * sqrt(saturate1(1.0 - z * z)), z) + w;
        let h = normalize(vec3f(c.xy * l.alpha, max(c.z, 1e-6)));
        let i = reflect(-vv, h);
        let d = axes * i;
        if (i.z <= 0.0 || dot(d, ng) <= 0.0) { continue; }
        let x = 1.0 - saturate1(dot(vv, h));
        let x5 = x * x * x * x * x;
        var f = mix(l.f0, vec3f(l.f90), x5) * (select(0.5, 1.0 / 16.0, ONLY_PAINT) * glow_along(p, d) * i.z * (vv.z + lv) / (i.z * lv + vv.z * length(vec3f(l.alpha * i.xy, i.z))));
        if (m.kind == KIND_PAINT) { f *= flake_depth(m, h.z, 0.0); }
        glossy += f;
      }
      sum += glossy;
    }
  }
  // The lacquer, by the way in and out along the mirrored ray for all of them.
  let emission = frame.lights[FLOOR_GLOW].emission * (reach(FLOOR_GLOW, p) * glow_share) * through_coat(m, coat_v, coat_v);
  // Half of the flakes' part takes its shade from the mirror image, half from the shadow rays: under the nose the one sees too
  // much of the car and crawls, the other too little (path traced 21 levels, by the one 8, by the other 46, by both 26).
  if (ONLY_PAINT) { flake_floor = glossy * emission; flake_glow += flake_floor * 0.5; }
  return sum * emission;
}

/// Diffuse, sheen and wide lobes. Every frame uses each `stride`-th quadrature point, later ones the others.
/// Two frames share a set, because a pixel in the middle of a surface is shaded in every second frame only.
/// `threads`: cloth of the bodywork; a constant where the caller knows it, so that its copy of the code does without.
fn wide_light(m: Material, p: vec3f, ng: vec3f, v: vec3f, stride: u32, threads: bool) -> vec3f {
  var wide = m;
  let use_a = m.a.f90 > 0.0 && min(m.a.alpha.x, m.a.alpha.y) >= NARROW;
  wide.a = widened(m.a);
  wide.b = widened(m.b);
  wide.a.f90 = select(0.0, m.a.f90, use_a);
  wide.b.f90 = select(0.0, m.b.f90, min(m.b.alpha.x, m.b.alpha.y) >= NARROW);
  wide.c.f90 = 0.0;
  // Most materials are isotropic with one normal, which takes a fraction of the general formula.
  let even_a = wide.a.f90 <= 0.0 || (wide.a.alpha.x == wide.a.alpha.y && all(wide.a.n == m.n));
  let even_b = wide.b.f90 <= 0.0 || all(wide.b.f0 == vec3f(0.0)) || (wide.b.alpha.x == wide.b.alpha.y && all(wide.b.n == m.n));
  let even = even_a && even_b;
  let nv = dot(m.n, v);
  let a2 = vec2f(square(wide.a.alpha.x), square(wide.b.alpha.x));
  let on = select(vec2f(0.0), vec2f(1.0), vec2f(wide.a.f90, luminance(wide.b.f0)) > vec2f(0.0)) * step(0.0, nv);
  let mask_v = sqrt(a2 + (1.0 - a2) * nv * nv);
  let coat_v = saturate1(dot(m.coat_n, v));
  flake_glow = vec3f(0.0);
  var sum = vec3f(0.0);
  var light = MISS;
  var facing: vec3f;
  var strength = 0.0;
  var strips = 1.0;
  var stretch = vec3f(0.0);
  let points = points_at(p);
  // Four points to a strip are too few to leave any out under the narrow lobes of flakes and threads: it showed in motion.
  let whole_strips = (ONLY_PAINT || threads) && stride == 2u;
  var cloth: Cloth;
  if (threads) { cloth = cloth_of(m, v); }
  let turn = (light_turn + (frame.sample_index >> 1u)) % stride;
  for (var k = turn; k < points; k = next_of_all(k, stride, turn, whole_strips)) {
    // The glow below the floor comes from glow_light.
    if (k >= STRIPS_TO && k < STUDIO_POINTS) { continue; }
    // The lamps in the cabin, like whole strips, are not left to turns.
    let share = select(f32(stride), 1.0, k >= LAMP_POINTS || (whole_strips && k >= STRIPS_FROM && k < STRIPS_TO));
    let point = light_points[point_for(k, p)];
    if (point.light != light) {
      light = point.light;
      facing = light_normal(frame.lights[light]);
      strength = 0.0;
      if (light != FLOOR_GLOW) { strength = reach(light, p); }
      strips = edge_share(light, p);
      if (threads) { cloth_patch(&cloth, light); }
      if (ONLY_PAINT) {
        let l = frame.lights[light];
        stretch = select(vec3f(0.0), l.axis_u * (l.half_u * STRIP_DRAWN / f32(LIGHT_GRIDS[1].x)), light >= 1u && light <= 6u);
      }
    }
    if (strength <= 0.0) { continue; }
    let to = point.position - p;
    let d2 = dot(to, to);
    let i = to * inverseSqrt(d2);
    let light_cos = -dot(i, facing);
    if (light_cos <= 0.0 || dot(ng, i) <= 0.0) { continue; }
    let arriving = point.radiance_area * (light_cos / d2) * strength * share;
    if (threads) {
      sum += cloth_light(m, cloth, to, d2) * through_coat(m, coat_v, saturate1(dot(m.coat_n, i))) * arriving * strips;
      continue;
    }
    if (!even) {
      sum += base_eval(wide, v, i, vec4f(0.0)).f * arriving * strips;
      continue;
    }
    let ni = dot(m.n, i);
    if (ni <= 0.0) { continue; }
    let h = normalize(v + i);
    let nh = dot(m.n, h);
    let x = 1.0 - saturate1(dot(v, h));
    let x5 = x * x * x * x * x;
    let tall = select(0.0, WALL_TALL, m.kind == KIND_PAINT && (light == WALL_LEFT || light == WALL_RIGHT));
    let blurred = a2 + tall;
    var e = nh * nh * (blurred - 1.0) + 1.0;
    var peak = blurred;
    if (ONLY_PAINT) {
      // The lobe widened along the strip: how far the half vector moves on the surface from its middle to its end.
      let aside = stretch - i * dot(stretch, i);
      let turned = (aside - h * dot(aside, h)) * inverseSqrt(d2 * dot(v + i, v + i));
      let along = turned - m.n * dot(turned, m.n);
      let wider = blurred + dot(along, along);
      e -= square(dot(h, along)) / wider;
      peak *= sqrt(blurred / wider);
    }
    var depth = vec3f(1.0);
    if (m.kind == KIND_PAINT) { depth = flake_depth(m, nh, tall); }
    let mask_i = sqrt(a2 + (1.0 - a2) * ni * ni);
    let g = on * peak / (PI * e * e) * 0.5 / max(ni * mask_v + nv * mask_i, vec2f(1e-7));
    // The flakes tell where a strip stands: they get it from `strips_at`.
    let matt = (m.diffuse / PI + mix(wide.a.f0, vec3f(wide.a.f90), x5) * g.x) * strips;
    let glow = mix(wide.b.f0, vec3f(wide.b.f90), x5) * depth * (g.y * select(strips, 1.0, m.kind == KIND_PAINT));
    let lit = ni * through_coat(m, coat_v, saturate1(dot(m.coat_n, i))) * arriving;
    sum += (matt + glow) * lit;
    // Nap and pile; `charlie` has the cosine in it.
    if (!ONLY_PAINT && m.sheen > 0.0) { sum += charlie(m.sheen, m.n, v, i) / ni * strips * lit; }
    if (ONLY_PAINT) { flake_glow += glow * lit; }
  }
  return sum + glow_light(m, p, ng, v, coat_v);
}

/// Integral of (a + (x / alpha)^2)^-2 from 0 to x: the slopes along a thread that light it. Exact near 0 and far out, at most 4 %
/// less between; the exact one has an arc tangent.
fn slopes_up_to(x: vec2f, a: vec2f, alpha: vec2f) -> vec2f {
  return x / (a * a) * inverseSqrt(1.0 + 1.621 / a * square2(x / alpha));
}
/// Both families of threads under the lamps. A thread shows a lamp only where its cone crosses it, a sharp line across the length
/// of a tube. So each light point gives the patch it stands for, integrated along the thread in closed form. Part of the loop in
/// `wide_light` on purpose: with a loop of its own every group of pixels that holds cloth and something else ran both (0.6 ms).
struct Cloth {
  /// Lobe b lies across lobe a. Everything counts along the two: x for the threads of a, y for those of b.
  axes: mat3x3f,
  v: vec3f, mask_v: vec2f,
  /// From the middle of a lamp's patch to its end along the lamp; what it spreads the other way counts as roughness.
  long: vec3f, short: vec2f,
}
fn cloth_of(m: Material, v: vec3f) -> Cloth {
  var c: Cloth;
  c.axes = transpose(mat3x3f(m.a.t, cross(m.a.n, m.a.t), m.a.n));
  c.v = c.axes * v;
  c.v.z = max(c.v.z, 0.02);
  let scale = vec3f(m.a.alpha, 1.0);
  c.mask_v = vec2f(length(scale * c.v), length(scale.yxz * c.v));
  return c;
}
fn cloth_patch(c: ptr<function, Cloth>, light: u32) {
  let l = frame.lights[light];
  let size = vec2f(l.half_u, l.half_v) / vec2f(LIGHT_GRIDS[light]);
  // A bare tube fills little of its patch and runs where the texture has no cells.
  let tube = l.weave.w > 0.0;
  let along_u = select(size.x > size.y, l.weave.x <= 0.0, tube);
  let u = l.axis_u * size.x;
  let w = l.axis_v * size.y;
  (*c).long = (*c).axes * select(w, u, along_u);
  (*c).short = ((*c).axes * select(u, w, along_u)).xy * (0.58 * select(1.0, l.weave.z, tube));
}
fn cloth_light(m: Material, c: Cloth, to: vec3f, d2: f32) -> vec3f {
  let there = c.axes * to;
  let i = there * inverseSqrt(d2);
  if (i.z <= 0.0) { return vec3f(0.0); }
  let h0 = normalize(there - c.long) + c.v;
  let h1 = normalize(there + c.long) + c.v;
  let s0 = h0.xy / max(h0.z, 0.05);
  let s1 = h1.xy / max(h1.z, 0.05);
  let sum_h = i + c.v;
  let per_h2 = 1.0 / dot(sum_h, sum_h);
  let spread = c.short * sqrt(per_h2 / d2);
  let along = sqrt(m.a.alpha.x * m.a.alpha.x + spread * spread);
  let round = m.a.alpha.y;
  // What the slope across the threads leaves of their light.
  let across = 1.0 + square2(sum_h.yx / (sum_h.z * round));
  let low = min(s0, s1);
  let wide = max(abs(s1 - s0), vec2f(0.02));
  let mean = (slopes_up_to(low + wide, across, along) - slopes_up_to(low, across, along)) / wide;
  let scale = vec3f(m.a.alpha, 1.0);
  let mask_i = vec2f(length(scale * i), length(scale.yxz * i));
  let g = mean / (PI * along * round * square(sum_h.z * sum_h.z * per_h2)) * 0.5 * i.z / max(i.z * c.mask_v + c.v.z * mask_i, vec2f(1e-7));
  // Under lacquer no thread is seen flat enough to shine as an edge.
  return m.a.f0 * g.x + m.b.f0 * g.y + m.diffuse * (i.z / PI);
}

fn narrow_reflectance(l: Lobe, v: vec3f) -> vec3f {
  let x = 1.0 - saturate1(dot(l.n, v));
  let x5 = x * x * x * x * x;
  let a = max(l.alpha.x, l.alpha.y);
  // Rough lobes lose a little to masking and never reach full grazing reflectance.
  return (l.f0 + max(vec3f(l.f90) - l.f0, vec3f(0.0)) * x5 * (1.0 - min(a * 2.2, 0.9))) * (1.0 - 0.35 * a);
}

/// The bright strips that only nose and tail see, along a lobe of angular half-width `sigma` around `r`. No light point
/// stands where they do.
fn strips_at(p: vec3f, r: vec3f, sigma: f32) -> vec3f {
  let end = ends(p);
  if (end.x + end.y <= 0.0) { return vec3f(0.0); }
  var sum = vec3f(0.0);
  // The one overhead, and the wall this side of the car looks at.
  let wall = select(WALL_RIGHT, WALL_LEFT, r.x > 0.0);
  for (var j = 0u; j < 2u; j++) {
    let k = j * wall;
    let l = frame.lights[k];
    let h = intersect_light(l, p, r);
    if (h.t <= 0.0) { continue; }
    let stretch = vec2f(dot(r, l.axis_u), dot(r, l.axis_v)) / h.cos_light;
    sum += edge_light(k, l, h.q, sigma * h.t * sqrt(1.0 + stretch * stretch) / vec2f(l.half_u, l.half_v), p);
  }
  return sum;
}

/// How much of `flake_light` comes from the flanks and the strips at nose and tail.
var<private> flake_flank = vec3f(0.0);
/// The representative flake: a small mirror with its own normal. Also what the flanks alone mirror, for all the flakes
/// together: no light point stands for it, so `wide_light` leaves it out. `one`: only that one flake.
fn flake_light(m: Material, p: vec3f, ng: vec3f, v: vec3f, one: bool) -> vec3f {
  flake_flank = vec3f(0.0);
  if (m.kind != KIND_PAINT) { return vec3f(0.0); }
  let r = reflect(-v, m.c.n);
  if (dot(r, ng) <= 0.0) { return vec3f(0.0); }
  let tint = through_coat(m, saturate1(dot(m.coat_n, v)), saturate1(dot(m.coat_n, r)));
  var lit = vec3f(0.0);
  if (m.c.f90 > 0.0) { lit = flake_depth(m, dot(m.n, m.c.n), 0.0) * narrow_reflectance(m.c, v) * lamps_blurred(p, r, lobe_sigma(FLAKE_ALPHA, 0.0)); }
  if (one) { return tint * lit; }
  let wide = lobe_sigma(FLAKE_SPREAD + FLAKE_ALPHA * 0.5, 0.0);
  let all = reflect(-v, m.n);
  let others = narrow_reflectance(m.b, v);
  flake_flank = tint * ((others + m.c.f0) * flank_light(p, all, wide) + others * strips_at(p, all, wide));
  return tint * lit + flake_flank;
}

/// Transmission of view and mirrored light through the lacquer, for narrow lobes under it.
fn under_coat(m: Material, v: vec3f) -> vec3f {
  let c = saturate1(dot(m.coat_n, v));
  return through_coat(m, c, c);
}

/// How strongly a surface answers light from each side: enough of the BSDF to choose shadow rays by.
struct Response { v: vec3f, diffuse: f32, f0: f32, a2: f32 }
const MATTE = Response(vec3f(0.0, 1.0, 0.0), 1.0, 0.0, 1.0);

fn response_of(material: u32, v: vec3f) -> Response {
  let base = materials[material];
  let matte = luminance(base.diffuse) / PI + 0.001;
  if (base.kind == KIND_PAINT) {
    // The pigment alone. Its flakes ask the mirror image what stands in their way (`shade_surface`).
    return Response(v, matte, luminance(base.f0), square(base.alpha.x));
  }
  // The intake covers as they look from a few steps away (`material_body`, KIND_WRINKLE). Weighed as from close up, too many rays went
  // to the lamps their matt colour sees: their shaded folds came out up to 1.8 times too bright, and the satin lost its shape.
  if (material == MAT_MAGNESIUM_WRINKLE_BRONZE) { return Response(v, matte * 0.55, luminance(base.f0) * 1.5, 0.0526); }
  let alpha = max(base.alpha.x, base.alpha.y);
  return Response(v, matte, luminance(base.f0), alpha * alpha + 0.0042);
}

/// Gloss at a slant as exact as in `wide_light`: one shade stands for all lamps, so a blocked one that gets too few of the rays
/// here lights the surface all the same (side intake: twice as bright as path traced with a rougher formula).
fn response(r: Response, n: vec3f, i: vec3f) -> f32 {
  let a2 = r.a2;
  let nl = max(dot(n, i), 0.0);
  let h = normalize(i + r.v);
  let nh = max(dot(n, h), 0.0);
  let k = nh * nh * (a2 - 1.0) + 1.0;
  let x = 1.0 - saturate1(dot(r.v, h));
  // Below 2 % at right angles nothing is a mirror at a slant either.
  let f = mix(r.f0, min(50.0 * r.f0, 1.0), x * x * x * x * x);
  let nv = max(dot(n, r.v), 0.0);
  let lobe = f * a2 / (PI * k * k) * 0.5 / max(nl * sqrt(a2 + (1.0 - a2) * nv * nv) + nv * sqrt(a2 + (1.0 - a2) * nl * nl), 1e-4);
  return nl * (r.diffuse + lobe) + 0.02 * r.diffuse;
}

/// Picks quadrature points in proportion to the unoccluded light they add and traces towards them.
fn sampled_visibility(p: vec3f, n: vec3f, ng: vec3f, u: f32, surface: Response, stride: u32) -> f32 {
  let points = points_at(p);
  // A running choice: the newest point replaces the pick with its share of the total so far. One number
  // serves all of them, because what is left of it after each comparison is evenly spread again.
  var left = u;
  var pick = MISS;
  var total = 0.0;
  var light = MISS;
  var facing: vec3f;
  var strength = 0.0;
  // What a quarter of the glow below the floor gives to a matt surface, and to a glossy one. Its four points only take the turns.
  let slope = slope_of(n);
  let glow = vec2f(surface.diffuse * PI * glow_on(p, n), surface.f0 * glow_along(p, reflect(-surface.v, n)))
    * (0.25 * luminance(frame.lights[FLOOR_GLOW].emission) * reach(FLOOR_GLOW, p) * glow_share);
  // Every `stride`-th point: neighbouring pixels, whose results are averaged later, take the others.
  for (var k = u32(u * 16.0) % stride; k < points; k = next_point(k, stride)) {
    let own = point_for(k, p);
    let point = light_points[own];
    if (point.light != light) {
      light = point.light;
      facing = light_normal(frame.lights[light]);
      strength = reach(light, p) * select(1.0, 1.0 / f32(stride), k >= LAMP_POINTS);
    }
    if (strength <= 0.0) { continue; }
    let to = point.position - p;
    let d2 = dot(to, to);
    let i = to * inverseSqrt(d2);
    let light_cos = -dot(i, facing);
    var w = glow.x + glow.y;
    if (light != FLOOR_GLOW) {
      if (light_cos <= 0.0 || dot(ng, i) <= 0.0) { continue; }
      w = luminance(point.radiance_area) * strength * light_cos / d2 * response(surface, n, i);
    }
    if (w <= 0.0) { continue; }
    total += w;
    let q = w / total;
    if (left < q) { pick = own; left /= q; } else { left = (left - q) / max(1.0 - q, 1e-6); }
  }
  if (pick == MISS) { return 0.0; }
  // Anywhere inside the chosen patch, so shadows of long lights stay smooth.
  let point = light_points[pick];
  let l = frame.lights[point.light];
  let across = fract(u * 16.0 * 0.61803399 + 0.5);
  // Never wider than half the light: two columns stand for a bright middle, not for its dim surround.
  var patch_size = min(vec2f(4.0, 2.0) / vec2f(LIGHT_GRIDS[point.light]), vec2f(1.0, 2.0));
  // Across a bare tube only as wide as the tube: beside it nothing shines. Rays spread over its whole cell, two metres, found
  // the way through the narrow pane over the engine where the tube itself is hidden, and lit the bay half as much again.
  patch_size = select(patch_size, 2.0 * l.weave.z / max(l.weave.xy, vec2f(1.0)), l.weave.xy > vec2f(0.0));
  let jitter = (vec2f(saturate1(left), across) - 0.5) * patch_size * vec2f(l.half_u, l.half_v) * 0.9;
  let to = point.position + l.axis_u * jitter.x + l.axis_v * jitter.y - p;
  var distance = length(to);
  var i = to / distance;
  if (point.light == FLOOR_GLOW) {
    // Where its light comes from: spread like the cosine, or like the lobe. The field ends before the horizon.
    let shiny = glow.y / (glow.x + glow.y);
    let aside = slope * vec2f(cos(across * 2.0 * PI), sin(across * 2.0 * PI));
    if (left < shiny) {
      let x = left / shiny * 0.9;
      i = reflect(-surface.v, normalize(n + aside * sqrt(surface.a2 * x / (1.0 - x))));
    } else {
      let x = saturate1((left - shiny) / max(1.0 - shiny, 1e-6));
      i = aside * sqrt(x) + n * sqrt(1.0 - x);
    }
    i.y = -max(abs(i.y), 0.12);
    i = normalize(i + ng * max(0.02 - dot(i, ng), 0.0));
    distance = 12.0;
  }
  let hit = trace(offset_origin(p, ng, i), i, distance, true);
  return select(0.0, luminance(pass_through), hit.triangle == MISS);
}

fn encode_oct(n: vec3f) -> vec2f {
  let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
  return select((1.0 - abs(p.yx)) * select(vec2f(-1.0), vec2f(1.0), p >= vec2f(0.0)), p, n.z >= 0.0);
}

/// Ordered 4x4 pattern: any 4x4 block of pixels holds sixteen evenly spread sample positions.
fn interleaved(p: vec2u) -> f32 {
  let x = p.x & 3u;
  let y = p.y & 3u;
  let bits = (((x ^ y) & 1u) << 3u) | ((y & 1u) << 2u) | ((x ^ y) & 2u) | (y >> 1u);
  return (f32(bits) + 0.5) / 16.0;
}

/// Triangle under a raster sample, with exact barycentrics from the sample's own ray.
fn hit_triangle(tri: u32, o: vec3f, d: vec3f) -> Hit {
  let part = vertices[indices[tri * 3u]].material_part >> 16u;
  let a = to_world(part, vertex_position(indices[tri * 3u]));
  let e1 = to_world(part, vertex_position(indices[tri * 3u + 1u])) - a;
  let e2 = to_world(part, vertex_position(indices[tri * 3u + 2u])) - a;
  let pv = cross(d, e2);
  let det = dot(e1, pv);
  let id = select(0.0, 1.0 / det, abs(det) > 1e-20);
  let tv = o - a;
  let qv = cross(tv, e1);
  // Samples on the rim of an edge-on triangle would extrapolate wildly.
  let u = clamp(dot(tv, pv) * id, 0.0, 1.0);
  let v = clamp(dot(d, qv) * id, 0.0, 1.0 - u);
  return Hit(dot(e1 * u + e2 * v - tv, d), tri, u, v);
}

/// Light a pane of glass adds to what is behind it, and the share of that it lets pass.
struct LayerLight { added: vec3f, passed: vec3f }
/// `sight`: how much of the lamps it mirrors the car leaves in view.
fn layer_light(s: Surface, d: vec3f, sight: vec3f) -> LayerLight {
  let m = material_of(s, false);
  let layer = layer_look(m, s, dot(m.coat_n, -d), s.back == 1u);
  var added = layer.glow;
  let r = reflect(d, m.coat_n);
  if (dot(r, s.ng) > 0.0) {
    let sigma = lobe_sigma(m.coat_alpha, s.spread);
    // Black flags keep the lamps of the hall off the glass, which would show them as grey sheets.
    var lamps = vec3f(0.0);
    if (m.glass <= 0.0) { lamps = lights_blurred(s.p, r, sigma); } else if (s.back == 0u) { lamps = pane_field(s.p, s.n, r, sigma); }
    added += layer.fresnel * sight * lamps;
  }
  return LayerLight(added, layer.transmit * (1.0 - layer.fresnel));
}
