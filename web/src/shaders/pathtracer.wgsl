// Progressive path tracer: one sample per pixel and dispatch, next-event estimation on the softboxes
// combined with BSDF sampling by the power heuristic.
@group(1) @binding(0) var<storage, read_write> accumulator: array<vec4f>;
/// Average first-surface normal, depth, albedo and width of the lens blur as eight half floats; guides the denoiser.
@group(1) @binding(1) var<storage, read_write> guides: array<vec4u>;
/// `lens`: the radius of its opening in metres, 0 for a pinhole; `focus`: how far ahead it is sharp. See `openingOf`.
struct Band { first_row: u32, rows: u32, lens: f32, focus: f32 }
@group(1) @binding(2) var<uniform> band: Band;

const MAX_DEPTH = 9u;
/// Glass that a path only passes through does not use up its bounces.
const MAX_LAYERS = 40u;
/// Panes seen from the seat: the share of the rays that follow the mirror image, and how much of that image is left.
const INSIDE_RAYS = 0.75;
const INSIDE_MIRROR = 0.15;
/// The box of `CABIN` in takeover.ts.
fn in_cabin(p: vec3f) -> bool { return all(p > vec3f(-0.85, 0.25, -0.75)) && all(p < vec3f(0.85, 1.12, 0.95)); }

/// `blur`: how wide the lens spreads a point there, in pixels.
struct Guide { normal: vec3f, depth: f32, albedo: vec3f, blur: f32 }

/// Where on a lamp its bright strip lies, by the outline in `light_profile`: lower and upper corner in [-1,1]².
fn strip_of(l: Light) -> vec4f {
  let end = l.core.x + CORE_FADE;
  return clamp(vec4f(-end, l.core.z - 1.8 * l.core.y, end, l.core.z + l.core.y + CORE_EDGE), vec4f(-1.0), vec4f(1.0));
}
/// The mean brightness of the strip within that outline.
const STRIP_MEAN = 0.4;
/// Which share of each cell of a lamp that consists of tubes can shine at all, by `woven`; 1 where there are none.
fn tubes_of(l: Light) -> vec2f {
  return select(vec2f(1.0), vec2f(min(1.35 * l.weave.z + 0.02, 1.0)), l.weave.xy > vec2f(0.0));
}
/// How bright a lamp is on the whole, against its brightest point (x), and the share of its points that go to the strip (y).
/// The floor sees another picture of the lamps (`light_seen`): for it, as for lamps without a strip, all of a lamp counts alike.
fn aim_at(l: Light, floor: bool) -> vec2f {
  if (floor || l.dim >= 1.0) { let tubes = tubes_of(l); return vec2f(tubes.x * tubes.y, 0.0); }
  let box = strip_of(l);
  let strip = STRIP_MEAN * 0.25 * (box.z - box.x) * (box.w - box.y);
  return vec2f(l.dim + strip, min(strip / (strip + l.dim), 0.9));
}
/// Density per solid angle, seen from `p`, with which `sample_lights` picks the point `q` of a lamp.
fn light_density(l: Light, share: f32, q: vec2f, p: vec3f) -> f32 {
  let tubes = tubes_of(l);
  let woven = tubes.x * tubes.y < 1.0;
  if (share <= 0.0 && !woven) { return 1.0 / max(spherical_rect(l, p).area, 1e-6); }
  let box = strip_of(l);
  let inside = all(q >= box.xy) && all(q <= box.zw);
  var per_area = ((1.0 - share) * 0.25 + select(0.0, share / ((box.z - box.x) * (box.w - box.y)), inside)) / (l.half_u * l.half_v);
  if (woven) {
    let hit = all((tubes >= vec2f(1.0)) | (abs(fract((q * 0.5 + 0.5) * l.weave.xy) * 2.0 - 1.0) <= tubes));
    per_area = select(0.0, 0.25 / (tubes.x * tubes.y), hit) / (l.half_u * l.half_v);
  }
  let to = l.center + l.axis_u * (q.x * l.half_u) + l.axis_v * (q.y * l.half_v) - p;
  let d2 = dot(to, to);
  return per_area * d2 / max(abs(dot(to, light_normal(l))) * inverseSqrt(d2), 1e-6);
}

/// The last surface that light was sampled at: how likely each lamp is chosen there, and what share of it arrives. The
/// next hit asks the same again (`hit_lights`); kept, it is computed once and stands in the pipeline once.
var<private> choice: array<f32, LIGHTS>;
var<private> arrives: array<f32, LIGHTS>;
/// Which lamp stood in each place there (`lamp_for`).
var<private> stood: array<u32, LIGHTS>;
fn choose_lights(p: vec3f, n: vec3f, floor: bool) {
  var total = 1e-9;
  for (var k = 0u; k < LIGHTS; k++) {
    stood[k] = lamp_for(k, p);
    let l = frame.lights[stood[k]];
    let to = l.center - p;
    let d2 = dot(to, to);
    let area = l.half_u * l.half_v;
    let facing = saturate1(0.55 + 0.6 * dot(n, to) * inverseSqrt(d2));
    let front = select(0.0, 1.0, dot(p - l.center, light_normal(l)) > 0.0);
    arrives[k] = reach(stood[k], p) * select(1.0, glow_share, k == FLOOR_GLOW);
    choice[k] = front * luminance(l.emission) * aim_at(l, floor).x * area / (d2 + area) * (facing + 0.03) * arrives[k];
    total += choice[k];
  }
  for (var k = 0u; k < LIGHTS; k++) { choice[k] /= total; }
}

fn power_heuristic(a: f32, b: f32) -> f32 { return a * a / max(a * a + b * b, 1e-20); }

/// The panel under the headliner stands for light from all around the cabin: nothing hangs there that lacquer could
/// mirror, and in real time a mirrored ray meets the roof. A faint sheen of it stays.
/// The lamps in the roof do show, as sparks; see `LAMP_SPARK`.
fn unmirrored(k: u32, polish: f32) -> f32 {
  if (k < STUDIO_LIGHTS) { return 1.0; }
  return mix(1.0, select(0.12, min(1.0, LAMP_SPARK / max(frame.lights[k].emission.y, 1e-3)), k >= CABIN_LAMPS), polish);
}

/// Points on lamps weighed against each other before one of them gets the shadow ray (Talbot 2005): at the first two
/// surfaces, and further on, where little of the light is left.
const CANDIDATES = 8u;
const CANDIDATES_LATER = 2u;

fn sample_lights(m: Material, p: vec3f, ng: vec3f, v: vec3f, weights: vec4f, floor: bool, candidates: u32, smp: ptr<function, Sampler>) -> vec3f {
  choose_lights(p, m.n, floor);
  let r = next2(smp);
  let xi = next2(smp);
  var k = 0u;
  var c = choice[0];
  var left = r.y;
  var total = 0.0;
  var picked = vec3f(0.0);
  var towards: vec3f;
  var distance = 0.0;
  for (var j = 0u; j < candidates; j++) {
    // Evenly spread over the lamps, in their order; the points on them by a sequence of their own.
    let u = (f32(j) + r.x) / f32(candidates);
    while (k < LIGHTS - 1u && u >= c) { k++; c += choice[k]; }
    if (choice[k] <= 0.0) { continue; }
    let l = frame.lights[stood[k]];
    let share = aim_at(l, floor).y;
    var x = fract(xi + f32(j) * vec2f(0.75487767, 0.56984029));
    var at: vec3f;
    var density: f32;
    let tubes = tubes_of(l);
    if (tubes.x * tubes.y < 1.0) {
      // Every point goes to the nearest tube.
      let cells = max(l.weave.xy, vec2f(1.0));
      let c = x * cells;
      let q = 2.0 * (trunc(c) + 0.5 + (fract(c) - 0.5) * tubes) / cells - 1.0;
      at = l.center + l.axis_u * (q.x * l.half_u) + l.axis_v * (q.y * l.half_v);
      density = light_density(l, 0.0, q, p);
      if (density <= 0.0) { continue; }
    } else if (share > 0.0) {
      var box = vec4f(-1.0, -1.0, 1.0, 1.0);
      if (x.x < share) { x.x /= share; box = strip_of(l); } else { x.x = (x.x - share) / (1.0 - share); }
      let q = mix(box.xy, box.zw, x);
      at = l.center + l.axis_u * (q.x * l.half_u) + l.axis_v * (q.y * l.half_v);
      density = light_density(l, share, q, p);
    } else {
      let rect = spherical_rect(l, p);
      if (rect.area < 1e-5) { continue; }
      at = sample_spherical_rect(rect, x);
      density = 1.0 / rect.area;
    }
    let to = at - p;
    let i = normalize(to);
    if (dot(i, ng) <= 0.0) { continue; }
    let pdf = choice[k] * density;
    let e = bsdf_eval(m, ng, v, i, weights);
    if (max(e.f.x, max(e.f.y, e.f.z)) <= 0.0) { continue; }
    let light = light_seen(stood[k], l, intersect_light(l, p, i).q, vec2f(0.0), p, floor) * select(1.0, l.floor_gain, floor) * arrives[k] * unmirrored(k, e.polish);
    let value = e.f * light * power_heuristic(pdf, e.pdf);
    let worth = luminance(value);
    if (worth <= 0.0) { continue; }
    let weight = worth / pdf;
    total += weight;
    let chance = weight / total;
    // One number serves all comparisons: what is left of it after each is evenly spread again.
    if (left < chance) { left /= chance; picked = value / worth; towards = i; distance = length(to); } else { left = (left - chance) / max(1.0 - chance, 1e-6); }
  }
  if (total <= 0.0) { return vec3f(0.0); }
  if (trace(offset_origin(p, ng, towards), towards, distance, true).triangle != MISS) { return vec3f(0.0); }
  return picked * pass_through * (total / f32(candidates));
}

/// Light seen directly along a ray from `from_p`: one sampled from the BSDF there, right after `sample_lights`, or
/// with `delta` a mirrored one.
fn hit_lights(o: vec3f, d: vec3f, t_max: f32, from_p: vec3f, pdf: f32, polish: f32, delta: bool, floor: bool) -> vec3f {
  var sum = vec3f(0.0);
  for (var k = 0u; k < LIGHTS; k++) {
    let own = select(stood[k], k, delta);
    let l = frame.lights[own];
    let h = intersect_light(l, o, d);
    // The glow below the floor shines through it.
    let limit = select(t_max, INFINITY, k == FLOOR_GLOW && o.y + d.y * t_max < 1e-4);
    if (h.t <= 0.0 || h.t > limit || any(abs(h.q) > vec2f(1.0))) { continue; }
    var w = arrives[k];
    if (delta) { w = reach(k, from_p); }
    w *= unmirrored(k, polish);
    if (w <= 0.0) { continue; }
    if (!delta) { w *= power_heuristic(pdf, choice[k] * light_density(l, aim_at(l, floor).y, h.q, from_p)); }
    sum += light_seen(own, l, h.q, vec2f(0.0), from_p, floor) * w * select(1.0, l.floor_gain, floor);
  }
  // Beyond the floor too, and never sampled as a light: only a mirrored ray finds it.
  if (t_max >= INFINITY || o.y + d.y * t_max < 1e-4) { sum += flank_light(from_p, d, 0.0); }
  return sum;
}

/// Bias against fireflies: only bounced light is limited in practice.
fn limit(c: vec3f, depth: u32) -> vec3f {
  let peak = max(c.x, max(c.y, c.z));
  let cap = select(6.0, 60.0, depth < 2u);
  return c * min(1.0, cap / max(peak, 1e-6));
}

fn tent(x: f32) -> f32 { return select(1.0 - sqrt(2.0 - 2.0 * x), sqrt(2.0 * x) - 1.0, x < 0.5); }

/// Where a ray passes an opening of radius 1: nine blades, whose corners wide open are nearly round.
fn through_blades(r: vec2f) -> vec2f {
  let half = PI / 9.0;
  let turn = r.y * 2.0 * PI;
  let blade = cos(half) / cos(turn - (2.0 * floor(r.y * 9.0) + 1.0) * half);
  return sqrt(r.x) * mix(blade, 1.0, 0.5) * vec2f(cos(turn), sin(turn));
}

/// Width of the disc, in pixels, that the lens makes of a point `ahead` metres before it.
fn blur_at(ahead: f32) -> f32 {
  if (band.lens <= 0.0) { return 0.0; }
  return 2.0 * band.lens * abs(1.0 / band.focus - 1.0 / ahead) / frame.pixel_angle;
}

fn path(pixel: vec2u, guide: ptr<function, Guide>) -> vec3f {
  var smp = sampler_new(pixel, frame.sample_index);
  let r = next2(&smp);
  var o = frame.eye;
  var d = camera_ray(vec2f(pixel) + 0.5 + vec2f(tent(r.x), tent(r.y)) * 0.8);
  if (band.lens > 0.0) {
    // From all over the lens to the one point that is sharp. Numbers of its own: without a lens the others stay the same.
    var own = Sampler(hash_u(smp.seed ^ 0x3c6ef372u), smp.index, 0u);
    let at = through_blades(next2(&own)) * band.lens;
    let aside = normalize(frame.right) * at.x + normalize(frame.up) * at.y;
    o += aside;
    d = normalize(d * (band.focus / dot(d, frame.forward)) - aside);
    // Of the black behind everything, until something is met.
    (*guide).blur = blur_at(INFINITY);
  }
  let onwards = dot(d, frame.forward);
  var throughput = vec3f(1.0);
  var radiance = vec3f(0.0);
  var travelled = 0.0;
  var pdf = 0.0;
  var polish = 0.0;
  var delta = true;
  var from_camera = true;
  var rough_path = false;
  var last_p = o;
  var last_floor = false;
  var last_n = d;
  /// The last bounce was off the bronze of a wheel: how much of it is satin mirror, and not the light thrown to all sides
  /// (`rim_matt`). That one stands for a hidden lamp: only light from elsewhere feeds it. With the light the rim throws at
  /// itself added, the shade in the barrel was filled and the spokes did not stand clear.
  var satin = vec3f(1.0);
  /// The last bounce was off the outside of a pane; see `pane_field`.
  var off_pane = false;
  /// The same off either side of it: glass mirrors none of the lamps.
  var flagged = false;
  // The nearest casing of glass is seen once, and by the camera alone; see `casing_look`.
  var casing_seen = !glass_casings();
  var guided = false;
  var depth = 0u;
  for (var layers = 0u; layers < MAX_LAYERS && depth < MAX_DEPTH; layers++) {
    if (casing_seen || !from_camera) { skip_casings(); } else { skipped_roles = 0u; }
    let hit = trace(o, d, INFINITY, false);
    skip_casings();
    var t = hit.t;
    var on_floor = false;
    if (d.y < -1e-6) {
      let tf = -o.y / d.y;
      if (tf > 0.0 && tf < t) { t = tf; on_floor = true; }
    }
    if (!from_camera) {
      if (!flagged) { radiance += limit(throughput * hit_lights(o, d, t, last_p, pdf, polish, delta, last_floor), depth); }
      if (off_pane && t >= INFINITY) { radiance += limit(throughput * pane_field(last_p, last_n, d, 0.0), depth); }
    }
    if (depth == 0u && layers == 0u) { radiance += beams_in_air(o, d, t, next2(&smp).x); }
    if (hit.triangle == MISS && !on_floor) { break; }
    travelled += t;
    let cone = frame.pixel_angle * travelled;
    let v = -d;
    var m: Material;
    var p = o + d * t;
    var ng = vec3f(0.0, 1.0, 0.0);
    var role = 2u;
    var back = false;
    var surface: Surface;
    if (on_floor) {
      if (floor_fade(p) <= 0.0) { break; }
      m = floor_material(p, cone);
      dust_on_floor(&m, p, cone);
      radiance += limit(throughput * headlamps_on_floor(p, v, m.diffuse, frame.headlights), depth);
      if (depth == 0u) { radiance += throughput * floor_sheen(p, v); }
    } else {
      let s = surface_at(hit.triangle, hit.u, hit.v, d, cone);
      surface = s;
      p = s.p;
      ng = s.ng;
      role = part_role(s.part);
      back = s.back == 1u;
      m = material_at(s, next2(&smp).x);
      if (s.material == MAT_WHEEL_BRONZE_SATIN) { throughput *= satin; }
      if (from_camera && frame.aov > AOV_CLAY) { return aov_color(s, m, d); }
    }
    if (from_camera && frame.aov > AOV_CLAY) { return vec3f(0.0); }
    let casing = !on_floor && role == ROLE_GLASS_CASING && glass_casings();
    casing_seen = casing_seen || casing;
    // The denoiser follows the machinery, not the veil before it.
    if (!guided && !casing) { guided = true; *guide = Guide(m.n, travelled, m.diffuse + m.a.f0 + m.b.f0 + m.c.f0, blur_at(travelled * onwards)); }

    // The floor's own picture of the car, and nothing else.
    glow_share = select(1.0, glow_mirrored(m.n.y), depth == 1u && last_floor);
    var layer = LayerLook(1.0, 0.0, vec3f(0.0), vec3f(0.0));
    if (casing) { layer = casing_look(surface, dot(surface.n, v)); } else if (!on_floor) { layer = layer_look(m, surface, dot(m.coat_n, v), back); }
    let pick = next2(&smp);
    if (pick.x >= layer.opacity) {
      radiance += throughput * layer.glow;
      var mirror = select(clamp(layer.fresnel, 0.15, 0.85), 0.0, layer.fresnel <= 0.0);
      // From the seat: outside is black and tells every ray the same, what the pane mirrors of the cabin is all there is
      // to find. A polariser takes most of it, or the lit dash would stand in the windscreen as a grey wall.
      let inside = from_camera && back && m.glass > 0.0 && in_cabin(frame.eye);
      if (inside) { mirror = INSIDE_RAYS; layer.fresnel *= INSIDE_MIRROR; }
      if (pick.y < mirror) {
        throughput *= layer.fresnel / mirror;
        d = reflect(d, m.coat_n);
        if (dot(d, ng) <= 0.0) { break; }
        delta = true;
        polish = 0.0;
        last_p = p;
        last_n = m.coat_n;
        off_pane = m.glass > 0.0 && !back;
        flagged = m.glass > 0.0;
        last_floor = false;
        from_camera = false;
        depth++;
      } else {
        throughput *= layer.transmit * (1.0 - layer.fresnel) / (1.0 - mirror);
      }
      o = offset_origin(p, ng, d);
      continue;
    }

    radiance += limit(throughput * m.emission, depth);
    if (rough_path) {
      m.coat_alpha = max(m.coat_alpha, 0.12);
      m.a.alpha = max(m.a.alpha, vec2f(0.12));
    }
    let weights = lobe_weights(m, v);
    radiance += limit(throughput * sample_lights(m, p, ng, v, weights, on_floor, select(CANDIDATES_LATER, CANDIDATES, depth < 2u), &smp), depth);
    let xi = next2(&smp);
    let choose = next2(&smp);
    d = bsdf_sample(m, v, weights, choose.x, xi);
    let e = bsdf_eval(m, ng, v, d, weights);
    if (e.pdf <= 0.0) { break; }
    throughput *= e.f / e.pdf;
    satin = vec3f(1.0);
    if (!on_floor && surface.material == MAT_WHEEL_BRONZE_SATIN) { satin = saturate(1.0 - m.diffuse * (saturate1(dot(m.n, d)) / PI) / max(e.f, vec3f(1e-6))); }
    pdf = e.pdf;
    polish = e.polish;
    delta = false;
    off_pane = false;
    flagged = false;
    from_camera = false;
    rough_path = rough_path || (choose.x >= weights.x && min(m.a.alpha.x, m.a.alpha.y) > 0.1);
    last_p = p;
    last_floor = on_floor;
    last_n = m.n;
    depth++;
    o = offset_origin(p, ng, d);
    let survive = min(max(throughput.x, max(throughput.y, throughput.z)) * 4.0, 1.0);
    if (survive < 1e-4) { break; }
    if (depth > 2u) {
      if (choose.y >= survive) { break; }
      throughput /= survive;
    }
  }
  return radiance;
}

@compute @workgroup_size(8, 8)
fn path_trace(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_index) own_lane: u32) {
  lane = own_lane;
  let size = vec2u(frame.resolution);
  let pixel = vec2u(id.x, id.y + band.first_row);
  if (pixel.x >= size.x || pixel.y >= size.y || id.y >= band.rows) { return; }
  let index = pixel.y * size.x + pixel.x;
  var guide = Guide(vec3f(0.0), 0.0, vec3f(0.0), 0.0);
  var c = path(pixel, &guide);
  if (!all(c >= vec3f(0.0)) || !all(c < vec3f(1e6))) { c = vec3f(0.0); }
  let l = luminance(c);
  var a = vec4f(guide.normal, guide.depth);
  var b = vec4f(guide.albedo, guide.blur);
  if (frame.sample_index == 0u) {
    accumulator[index] = vec4f(c, l * l);
  } else {
    accumulator[index] += vec4f(c, l * l);
    let old = guides[index];
    let k = 1.0 / f32(frame.sample_index + 1u);
    a = mix(vec4f(unpack2x16float(old.x), unpack2x16float(old.y)), a, k);
    b = mix(vec4f(unpack2x16float(old.z), unpack2x16float(old.w)), b, k);
  }
  guides[index] = vec4u(pack2x16float(a.xy), pack2x16float(a.zw), pack2x16float(b.xy), pack2x16float(b.zw));
}
