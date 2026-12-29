// The small renderer, for phones: no rays, no shadow maps. Triangles only write normal, material and baked light; then every
// surface in a pixel is shaded once, with the lamps, materials and film curve of the big renderer. Comes after its modules
// `setup`, direct and present, and after baked_light. How it came about and what it costs: docs/areas/phone.md.
override MIRRORED: bool = false;
/// What only an open door or hood shows, and the cabin: its own lamps shine there.
override INTERIOR: bool = false;
/// Which kind of pixel this pipeline shades: it carries no code for the others. `CAR`: all but floor and
/// what the lamps of the cabin reach, for the small pictures in the floor and behind the panes.
override PIXELS: u32 = 0u;
const CAR = 0u;
const EMPTY = 1u;
const FLOOR = 2u;
const PAINT = 3u;
/// Whatever else of the car is neither a pane nor reached by the lamps of the cabin.
const OUTSIDE = 4u;
const PANE = 5u;
const INSIDE = 6u;
/// Of `OUTSIDE` only what shines: compiled in a moment, for a hall that is still dark.
const SHINING = 7u;
/// Compiled sooner, for a hall in which only both walls and the glow of the floor are up: without the code of the other lamps.
override FEW: bool = false;
/// Whether there can be a wheel among them.
override WHEELS: bool = PIXELS == CAR || PIXELS == OUTSIDE;

/// Same as BOX_LOW and BOX_SIZE in thin.ts.
const LOW = vec3f(-1.3, -0.2, -2.6);
const SIZE = 5.24;
/// Material numbers are one higher in the picture; 0 is nothing.
const FLOOR_ID = 255u;
const NEAR = 0.02;
/// Baked light is kept as the root of its share of this.
const MOST_LIGHT = 8.0;

/// How much of each part has come, 0..1: it rises out of the dark.
@group(1) @binding(5) var<storage, read> arrived: array<f32>;

/// `place.w`: the material, and the part above it. Same as in box.ts.
const PART_SHIFT = 7u;
const MATERIAL_MASK = 127u;
struct SmallCorner { @location(0) place: vec4u, @location(1) normal: u32 }
fn rest_place(v: vec4u) -> vec4f { return vec4f(LOW + vec3f(v.xyz) / 65535.0 * SIZE, 1.0); }

// ---- surfaces ----

struct BakedCorner { @location(2) a: vec4f, @location(3) b: vec4f, @location(4) open: vec4f }
struct Surfaced {
  @builtin(position) clip: vec4f,
  /// Within the triangle: past its edge a normal bends away and catches light from behind.
  @location(0) @interpolate(perspective, centroid) n: vec3f,
  /// Light on the surface, and how open it is towards what it mirrors.
  @location(1) @interpolate(perspective, centroid) lit: vec2f,
  @location(2) @interpolate(flat, either) material: u32,
  /// How much of its part has come; 2 more for what the lamps of the cabin reach.
  @location(3) @interpolate(flat, either) here: f32,
}
fn car_eye() -> vec3f { return select(frame.eye, frame.eye * vec3f(1.0, -1.0, 1.0), MIRRORED); }
/// The labels of the drive mode, `LABELS` in thin.ts: 0 to 3 for one mode each, 5 and 6 rings of cold and warm light.
const LABELS = 90u;
fn is_thin_layer(id: u32) -> bool {
  return id == MAT_LEATHER_ACCENT || id == MAT_STITCH_ACCENT || id == MAT_BACKLIT_LEGEND || id == MAT_LEGEND_GREEN || id == MAT_PLAQUE_SILVER || id >= LABELS;
}
/// Ink on labels and plates, and the red letters on the body; their black ones and what else is red stand by themselves.
fn is_print(id: u32, part: u32, place: vec4u) -> bool {
  return id == MAT_PLAQUE_INK || (id == MAT_START_COVER_RED && part != PART_START_COVER) || (id == MAT_ANODIZED_RED && rest_place(place).y < 0.55);
}
/// Between the walls of the engine bay, 0..1.
fn in_bay(p: vec3f) -> f32 {
  let within = smoothstep(vec3f(-0.68, 0.10, -2.05), vec3f(-0.60, 0.25, -1.90), p) * (1.0 - smoothstep(vec3f(0.60, 1.03, -0.58), vec3f(0.68, 1.07, -0.57), p));
  return within.x * within.y * within.z;
}
/// `light_wheel` for one who knows no part.
fn light_small_wheel(id: u32, p: vec3f, n: vec3f) { light_as(id, abs(abs(p.z) - 1.35) < 0.45 && p.y < 0.72, p, n); }
/// One of the two hidden lamps for a wheel at `p`, 0 or 1: they have the places of tube and wall beyond the car.
fn own_lamp(k: u32, p: vec3f) -> u32 { return lamp_for(1u + 2u * k + u32(p.x > 0.0), p); }
/// The light of its own two lamps on a wheel. Not baked: the corners of a wheel turn, the lamps above it stay.
fn own_light(k: u32, p: vec3f, n: vec3f, open: vec4f) -> f32 {
  let at = own_lamp(k, p);
  let l = frame.lights[at];
  let to = l.center - p;
  let d2 = dot(to, to);
  let d = to * inverseSqrt(d2);
  return luminance(l.emission) * own_reach(at) * 4.0 * l.half_u * l.half_v * OWN_MEAN * max(dot(n, d), 0.0) * max(-dot(light_normal(l), d), 0.0) / d2 * baked_openness(open, n, d);
}
/// What the soft rim of these lamps leaves of a full one.
const OWN_MEAN = 0.68;
fn surfaced(v: SmallCorner, b: BakedCorner) -> Surfaced {
  let part = v.place.w >> PART_SHIFT;
  let m = pose[part];
  let p = m * rest_place(v.place);
  let n = (m * vec4f(oct_decode(v.normal), 0.0)).xyz;
  let r = reflect(normalize(p.xyz - car_eye()), n);
  // The picture in the floor is so much coarser that half open counts as hidden there.
  // And under the car it would see lamps past the engine and the suspension, which are not there.
  let under = smoothstep(vec3f(0.60, 0.40, 2.10), vec3f(0.80, 0.55, 2.25), abs(p.xyz));
  // Under the open engine cover most of what is mirrored is seen past something: hidden for half still counts as open there.
  // So it is everywhere without the body.
  let bay = max(in_bay(p.xyz), frame.bare);
  var seen = mix(baked_openness(b.open, n, r), smoothstep(0.02, 0.35, (b.open.x + dot(b.open.yzw, r)) / max(0.5 + 0.75 * dot(n, r), 0.35)), bay);
  // Two lamps reach into the exhaust tips past everything, see `reach`.
  if (v.place.w == (MAT_TITANIUM_HEAT_BLUED | (PART_EXHAUST_STATIC << PART_SHIFT))) { seen = mix(seen, 0.12, tip_liner(p.xyz)); }
  let open = select(seen, smoothstep(0.4, 0.95, baked_openness(b.open, n, r)) * max(under.x, max(under.y, under.z)), MIRRORED);
  let id = v.place.w & MATERIAL_MASK;
  light_small_wheel(id, p.xyz, normalize(n));
  var light = 0.0;
  if (on_wheel != 0u) {
    let own = select(0u, 2u, on_wheel == WHEEL_TYRE);
    light = luminance(baked_light(b.a * sqrt(frame.rims[own]), b.b * sqrt(frame.rims[own + 1u]))) + own_light(0u, p.xyz, normalize(n), b.open) + own_light(1u, p.xyz, normalize(n), b.open);
  } else { light = luminance(baked_light(b.a, b.b)); }
  light = sqrt(saturate1(light / MOST_LIGHT));
  var out = Surfaced(vec4f(0.0), n, vec2f(light, open), id, arrived[part] + select(0.0, 2.0, INTERIOR || part == PART_DOOR_L || part == PART_DOOR_R));
  if (MIRRORED) { out.clip = frame.mirror_view_projection * p; } else { out.clip = frame.view_projection * p; }
  // Stripes, seams and print lie a millimetre at most over what was thinned by as much: drawn as if 3 mm nearer.
  // Ink lies on such a layer.
  let print = is_print(out.material, part, v.place);
  if (print || is_thin_layer(out.material)) { out.clip.z *= 1.0 + select(0.003, 0.005, print) / max(out.clip.w, NEAR); }
  return out;
}
@vertex fn car_vertex(v: SmallCorner, b: BakedCorner) -> Surfaced { return surfaced(v, b); }

/// What lies under a finger: the car drawn once more, into the one pixel at `cursor` (as clip space has it).
@group(1) @binding(18) var<uniform> cursor: vec4f;
struct Under {
  @builtin(position) clip: vec4f,
  @location(0) p: vec3f,
  @location(1) @interpolate(flat, either) kind: u32,
}
@vertex fn pick_vertex(@location(0) place: vec4u) -> Under {
  let p = pose[place.w >> PART_SHIFT] * rest_place(place);
  let clip = frame.view_projection * p;
  return Under(vec4f((clip.xy - cursor.xy * clip.w) * frame.resolution, clip.zw), p.xyz, place.w);
}
@fragment fn pick_surface(in: Under) -> @location(0) vec4u { return vec4u(bitcast<vec3u>(in.p), in.kind); }

/// In a nearly flat pane twelve bits of the normal tear the edge of a mirrored lamp. Four more go where others keep the
/// light on their surface: a pane has none.
fn is_pane(id: u32) -> bool {
  return id == MAT_WINDOW_GLASS + 1u || id == MAT_WINDOW_GLASS_TINTED + 1u || id == MAT_DOOR_GLASS + 1u || id == MAT_ENGINE_GLASS + 1u;
}
struct Drawn { @location(0) surface: vec2u, @location(1) lit: vec4f }
/// `lit.w`: `here` of `Surfaced`, kept as seven bits and one.
fn drawn(n: vec3f, id: u32, lit_in: vec4f) -> Drawn {
  let inside = lit_in.w >= 2.0;
  let lit = vec4f(lit_in.xyz, (select(0.0, 128.0, inside) + 127.0 * (lit_in.w - select(0.0, 2.0, inside))) / 255.0);
  let s = n / (abs(n.x) + abs(n.y) + abs(n.z));
  let e = select((1.0 - abs(s.yx)) * select(vec2f(-1.0), vec2f(1.0), s.xy >= vec2f(0.0)), s.xy, s.z >= 0.0);
  if (is_pane(id)) {
    let fine = vec2u(round((e * 0.5 + 0.5) * 65535.0));
    let rest = fine & vec2u(15u);
    let rough = fine >> vec2u(4u);
    return Drawn(vec2u(rough.x | ((id & 15u) << 12u), rough.y | ((id >> 4u) << 12u)), vec4f(f32(rest.x | (rest.y << 4u)) / 255.0, lit.yzw));
  }
  let q = vec2u(round((e * 0.5 + 0.5) * 4095.0));
  return Drawn(vec2u(q.x | ((id & 15u) << 12u), q.y | ((id >> 4u) << 12u)), lit);
}
/// Third: how far the normal turns within the pixel. An edge rounder than a pixel would sparkle in single dots otherwise.
@fragment fn car_surface(in: Surfaced) -> Drawn {
  let turn = length(vec2f(length(dpdx(in.n)), length(dpdy(in.n))));
  return drawn(in.n, in.material + 1u, vec4f(in.lit, saturate1(turn), in.here));
}
/// The lamps of the car as `material_at` has them, without what only a close look shows. `p`: where the car stands still.
/// Written out: an array read in a loop is what an Adreno cannot do quickly.
fn off_line(p: vec2f, a: vec2f, b: vec2f) -> f32 {
  let l = b - a;
  return distance(p, a + l * saturate1(dot(p - a, l) / dot(l, l)));
}
fn off_tail_y(p: vec2f, fork: vec3f, a: vec3f, b: vec3f, c: vec3f) -> f32 {
  return min(off_line(p, fork.xy, a.xy), min(off_line(p, fork.xy, b.xy), off_line(p, fork.xy, c.xy)));
}
fn off_tail_guide(p: vec3f) -> f32 {
  let q = vec2f(abs(p.x), p.y);
  return min(off_tail_y(q, TAIL_Y[0], TAIL_Y[1], TAIL_Y[2], TAIL_Y[3]), min(off_tail_y(q, TAIL_Y[4], TAIL_Y[5], TAIL_Y[6], TAIL_Y[7]), off_tail_y(q, TAIL_Y[8], TAIL_Y[9], TAIL_Y[10], TAIL_Y[11])));
}
fn off_front_guide(q: vec2f) -> f32 {
  return min(min(off_line(q, HEADLAMP_Y[0], HEADLAMP_Y[1]), off_line(q, HEADLAMP_Y[1], HEADLAMP_Y[2])), min(off_line(q, HEADLAMP_Y[2], HEADLAMP_Y[3]), off_line(q, HEADLAMP_Y[2], HEADLAMP_Y[4])));
}
fn off_string(q: vec2f) -> f32 {
  return min(min(min(off_line(q, STRING[0], STRING[1]), off_line(q, STRING[1], STRING[2])), min(off_line(q, STRING[2], STRING[3]), off_line(q, STRING[3], STRING[4]))), off_line(q, STRING[3], STRING[5]));
}
/// Half the width of the front guide.
const GUIDE_HALF = 0.013;
fn is_lamp(id: u32) -> bool { return id == MAT_DRL_EMITTER_WHITE || id == MAT_TAIL_EMITTER_RED || id == MAT_INDICATOR_AMBER; }
const LAMP_MOST = 4.5;
/// How brightly a lamp shines, 0..1. `n`, `v`, `away` and `at` in the place where the car stands, `p` where it stands still.
fn lamp_level(id: u32, p: vec3f, n: vec3f, v: vec3f, away: f32) -> f32 {
  let pixel = 0.6 * away * frame.pixel_angle;
  if (abs(p.z) < 1.6) { return 0.0; }
  if (id == MAT_DRL_EMITTER_WHITE) {
    let d = off_front_guide(on_headlamp(p));
    // As `guide_glow`: a string of light deep in milky plastic, a dull rim.
    let wide = length(vec2f(0.0052, pixel));
    let string = 3.82 * 0.0052 / wide * exp(-square(square(off_string(on_headlamp(p + refract(-v, n, 1.0 / 1.49) * GUIDE_DEPTH)) / wide)));
    let milk = (0.11 + 0.34 * exp(-square(d / 0.0085))) * mix(0.45, 1.0, smoothstep(0.45, 0.90, dot(n, v)));
    let inside = 1.0 - smoothstep(GUIDE_HALF - 0.0042 - pixel, GUIDE_HALF - 0.0030 + pixel, d);
    return (string * inside + milk * mix(0.12, 0.98, inside)) / LAMP_MOST;
  }
  if (id == MAT_INDICATOR_AMBER) { return select(exp(-off_tail_guide(p) / 0.009), 1.0, p.z > 0.0); }
  if (id == MAT_ANODIZED_RED) { return exp(-square(off_tail_guide(p) / 0.0085)); }
  let wide = length(vec2f(0.0021, pixel));
  return 0.0021 / wide * exp(-square(off_tail_guide(p) / wide));
}
/// The light of that. The lamps are drawn by themselves, so that this is all the shader for every pixel needs to know.
fn lamp_light(id: u32, level: f32, front: bool) -> vec3f {
  if (id == MAT_DRL_EMITTER_WHITE) { return materials[id].emission * LAMP_MOST * level; }
  if (id == MAT_INDICATOR_AMBER) { return select(vec3f(0.10, 0.008, 0.001), vec3f(0.060, 0.0115, 0.0004), front) * level; }
  // Brighter while the car brakes, see `define_material`; less so than there, where thin bright lines lose more on their way to the screen.
  // The warning lamps in the doors are of the same red and stay at level 0.
  let burns = mix(1.0, materials[MAT_TAIL_EMITTER_RED].emission.x / TAIL_RED.x, select(0.0, 0.28, level > 0.0));
  // Clear red plastic around the guides.
  if (id == MAT_ANODIZED_RED) { return vec3f(0.70, 0.012, 0.005) * (level * burns) + vec3f(0.10, 0.0015, 0.0009); }
  // As KIND_LIGHT_GUIDE: a deep red roof, darker towards its feet, with a line of light along its ridge.
  return (vec3f(1.05, 0.014, 0.006) * (0.90 * mix(0.20, 1.0, pow(level, 0.38))) + vec3f(2.2, 0.13, 0.045) * (0.78 * level)) * burns;
}

struct LampSurfaced {
  @builtin(position) clip: vec4f,
  @location(0) @interpolate(perspective, centroid) n: vec3f,
  @location(1) @interpolate(perspective, centroid) place: vec3f,
  @location(2) @interpolate(perspective, centroid) at: vec3f,
  @location(3) @interpolate(perspective, centroid) open: f32,
  @location(4) @interpolate(flat, either) material: u32,
  @location(5) @interpolate(flat, either) here: f32,
}
@vertex fn lamp_vertex(v: SmallCorner, b: BakedCorner) -> LampSurfaced {
  let s = surfaced(v, b);
  let rest = rest_place(v.place);
  return LampSurfaced(s.clip, s.n, rest.xyz, (pose[v.place.w >> PART_SHIFT] * rest).xyz, s.lit.y, s.material, s.here);
}
/// Like `car_surface`; the root of its brightness stands where others keep the light on them.
@fragment fn lamp_surface(in: LampSurfaced) -> Drawn {
  let to_eye = car_eye() - in.at;
  let level = lamp_level(in.material, in.place, normalize(in.n), normalize(to_eye), length(to_eye));
  return drawn(in.n, in.material + 1u, vec4f(sqrt(saturate1(level)), in.open, 0.0, in.here));
}

// ---- the body on its way off the car ----

/// As `writePresence` has it for the big renderer: what is there of each part, then where the wave is and how long.
@group(1) @binding(20) var<storage, read> presence: array<f32>;
fn there(place: vec4u) -> f32 {
  let share = presence[place.w >> PART_SHIFT];
  return max(share - 1.0, min(share, 1.0) * saturate1((presence[PART_COUNT] - rest_place(place).z) / presence[PART_COUNT + 1u]));
}
/// Lets that share of the samples through. Every surface at a sample asks the same number, so one looks through the whole
/// body at once. No picture is blended with the last one here, so the pattern stands still.
fn samples_of(share: f32, at: vec2f) -> u32 {
  let noise = fract(52.9829189 * fract(dot(floor(at), vec2f(0.06711056, 0.00583715))));
  let on = vec4u(fract(vec4f(0.0, 0.5, 0.75, 0.25) + noise) < vec4f(share));
  return on.x | (on.y << 1u) | (on.z << 2u) | (on.w << 3u);
}
struct Leaving {
  @builtin(position) clip: vec4f,
  @location(0) @interpolate(perspective, centroid) n: vec3f,
  @location(1) @interpolate(perspective, centroid) lit: vec2f,
  @location(2) @interpolate(flat, either) material: u32,
  @location(3) @interpolate(flat, either) here: f32,
  /// For the lamps, as in `LampSurfaced`.
  @location(4) @interpolate(perspective, centroid) place: vec3f,
  @location(5) @interpolate(perspective, centroid) at: vec3f,
  @location(6) share: f32,
}
@vertex fn leaving_vertex(v: SmallCorner, b: BakedCorner) -> Leaving {
  let s = surfaced(v, b);
  let rest = rest_place(v.place);
  return Leaving(s.clip, s.n, s.lit, s.material, s.here, rest.xyz, (pose[v.place.w >> PART_SHIFT] * rest).xyz, there(v.place));
}
struct DrawnLeaving { @location(0) surface: vec2u, @location(1) lit: vec4f, @builtin(sample_mask) mask: u32 }
@fragment fn leaving_surface(in: Leaving) -> DrawnLeaving {
  let turn = length(vec2f(length(dpdx(in.n)), length(dpdy(in.n))));
  var lit = vec4f(in.lit, saturate1(turn), in.here);
  if (is_lamp(in.material) || (in.material == MAT_ANODIZED_RED && in.place.z < -1.6 && in.place.y > 0.55)) {
    let to_eye = car_eye() - in.at;
    lit.x = sqrt(saturate1(lamp_level(in.material, in.place, normalize(in.n), normalize(to_eye), length(to_eye))));
    lit.z = 0.0;
  }
  let d = drawn(in.n, in.material + 1u, lit);
  return DrawnLeaving(d.surface, d.lit, samples_of(in.share, in.clip.xy));
}

// ---- looking inside ----

/// The nearest casing of engine and gearbox as clear glass, laid over the shaded machinery. A phone never asks for it.
struct Casing {
  @invariant @builtin(position) clip: vec4f,
  @location(0) n: vec3f,
  @location(1) at: vec3f,
}
@vertex fn casing_vertex(v: SmallCorner) -> Casing {
  let m = pose[v.place.w >> PART_SHIFT];
  let p = m * rest_place(v.place);
  return Casing(frame.view_projection * p, (m * vec4f(oct_decode(v.normal), 0.0)).xyz, p.xyz);
}
/// Blended as `one-minus-src`: the picture below is finished, and there light adds up like that.
@fragment fn casing_surface(in: Casing) -> @location(0) vec4f {
  var s: Surface;
  s.n = normalize(in.n);
  s.spread = saturate1(length(vec2f(length(dpdx(in.n)), length(dpdy(in.n)))));
  let at = vec2i(in.clip.xy);
  let shown = 0.25 * (f32(in.clip.z > textureLoad(depths, at, 0)) + f32(in.clip.z > textureLoad(depths, at, 1)) + f32(in.clip.z > textureLoad(depths, at, 2)) + f32(in.clip.z > textureLoad(depths, at, 3)));
  if (shown <= 0.0) { return vec4f(0.0); }
  let v = normalize(frame.eye - in.at);
  let glass = casing_look(s, dot(s.n, v));
  let light = glass.glow + glass.fresnel * lights_two(in.at, reflect(-v, s.n), 0.0, lobe_sigma(0.0, s.spread), vec3f(0.0)).wide;
  return vec4f(srgb(film(light)) * (shown * frame.inside), 0.0);
}

@vertex fn floor_corners(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return frame.view_projection * vec4f((f32(i & 1u) * 2.0 - 1.0) * 30.0, 0.0, (f32(i >> 1u) * 2.0 - 1.0) * 30.0, 1.0);
}
@fragment fn floor_surface() -> Drawn { return drawn(vec3f(0.0, 1.0, 0.0), FLOOR_ID, vec4f(1.0, 1.0, 0.0, 1.0)); }

/// The baked light while something opens: between that of the closed car and that of the open one, corner by corner.
/// x, y, z: how far the left door, the right one and the hood are open. Three words a corner, as in baked_light.wgsl.
/// w: how far the engine cover is off.
@group(1) @binding(13) var<storage, read> rest_places: array<vec2u>;
@group(1) @binding(14) var<storage, read> light_shut: array<u32>;
@group(1) @binding(15) var<storage, read> light_open: array<u32>;
@group(1) @binding(16) var<storage, read_write> light_now: array<u32>;
struct Mix {
  opened: vec4f,
  /// 0, or for all corners, when their light changes by itself, how much of the way is made from what they have now.
  step: f32,
  /// How far the light is that of the car without its body.
  bare: f32,
  /// Only each `turns`-th group of corners has its turn, from number `turn` on.
  turn: u32,
  turns: u32,
}
/// That light, for the first corners: of what stays.
@group(1) @binding(20) var<storage, read> light_bare: array<u32>;
@group(1) @binding(17) var<uniform> mixing: Mix;
/// The corners whose light is another one then.
@group(1) @binding(19) var<storage, read> changing: array<u32>;
@compute @workgroup_size(64) fn mix_light(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) local: u32) {
  let opened = mixing.opened;
  let every = mixing.step > 0.0;
  let n = (group.x * mixing.turns + mixing.turn) * 64u + local;
  if (n >= select(arrayLength(&changing), arrayLength(&rest_places), every)) { return; }
  let i = select(changing[min(n, arrayLength(&changing) - 1u)], n, every);
  let step = select(1.0, mixing.step, every);
  let v = rest_places[i];
  let p = rest_place(vec4u(v.x & 0xffffu, v.x >> 16u, v.y & 0xffffu, 0u));
  let part = v.y >> (16u + PART_SHIFT);
  // Each door has its own side; in the middle of the cabin the light of both meets.
  var share = mix(opened.y, opened.x, smoothstep(-0.5, 0.5, p.x));
  if (part == PART_DOOR_L) { share = opened.x; }
  if (part == PART_DOOR_R) { share = opened.y; }
  share = mix(share, opened.z, smoothstep(0.95, 1.10, p.z));
  share = mix(share, opened.w, smoothstep(0.572, 0.582, -p.z));
  // Wide open the cover is gone, so no light was baked for it there.
  if (part == PART_ENGINE_DECK) { share = 0.0; }
  let at = i * 3u;
  let bare = select(0.0, mixing.bare, at + 2u < arrayLength(&light_bare));
  for (var w = 0u; w < 2u; w++) {
    let a = unpack4x8unorm(light_shut[at + w]);
    let b = unpack4x8unorm(light_open[at + w]);
    var c = mix(a * a, b * b, share);
    if (bare > 0.0) {
      let d = unpack4x8unorm(light_bare[at + w]);
      c = mix(c, d * d, bare);
    }
    light_now[at + w] = pack4x8unorm(mix(unpack4x8unorm(light_now[at + w]), sqrt(c), step));
  }
  // How open a corner is has nothing to do with the lamps.
  var open = mix(unpack4x8snorm(light_shut[at + 2u]), unpack4x8snorm(light_open[at + 2u]), share);
  if (bare > 0.0) { open = mix(open, unpack4x8snorm(light_bare[at + 2u]), bare); }
  light_now[at + 2u] = pack4x8snorm(open);
}

// ---- shading ----

@group(1) @binding(0) var surfaces: texture_multisampled_2d<u32>;
@group(1) @binding(1) var lits: texture_multisampled_2d<f32>;
@group(1) @binding(2) var depths: texture_depth_multisampled_2d;
@group(1) @binding(3) var car_below: texture_2d<f32>;
@group(1) @binding(4) var smooth_clamp: sampler;
/// `car_below` at half its size, blurred.
@group(1) @binding(11) var car_below_soft: texture_2d<f32>;
/// What stands behind the panes: the cabin at half size, only where a pane is.
@group(1) @binding(6) var behind_panes: texture_2d<f32>;

/// `lights_blurred` for two lobes around the same direction, a sharp one and a wide one: where the ray meets a lamp and how
/// much of it reaches the point is asked once. Only the lamps of the studio. `sharp` 0: there is no such lobe. `lean`: what the
/// wide one is turned by.
struct TwoLobes { sharp: vec3f, wide: vec3f }
/// `intersect_light` and how wide a lobe of one radian lies on the lamp. Reads 60 of a lamp's 144 bytes: most are missed.
struct Met { t: f32, q: vec2f, spread: vec2f, u: vec3f, v: vec3f }
fn meet(k: u32, o: vec3f, d: vec3f) -> Met {
  let u = frame.lights[k].axis_u;
  let v = frame.lights[k].axis_v;
  let n = cross(u, v);
  let c = -dot(d, n);
  if (c < 1e-4) { return Met(-1.0, vec2f(0.0), vec2f(0.0), u, v); }
  let gap = o - frame.lights[k].center;
  let t = dot(gap, n) / c;
  let per = 1.0 / vec2f(frame.lights[k].half_u, frame.lights[k].half_v);
  let stretch = vec2f(dot(d, u), dot(d, v)) / c;
  let at = gap + d * t;
  return Met(t, vec2f(dot(at, u), dot(at, v)) * per, t * sqrt(1.0 + stretch * stretch) * per, u * per.x, v * per.y);
}
fn lamp_two(k: u32, o: vec3f, d: vec3f, sharp: f32, wide: f32, lean: vec3f, sum: ptr<function, TwoLobes>) {
  let h = meet(k, o, d);
  if (h.t <= 0.0) { return; }
  // A wheel has lamps of its own instead of those beyond the car.
  if (WHEELS && on_wheel != 0u && k >= BANK_LEFT && k <= WALL_RIGHT && (k & 1u) == u32(o.x < 0.0)) { return; }
  let q = h.q + h.t * vec2f(dot(lean, h.u), dot(lean, h.v));
  if (any(abs(q) > 1.0 + 1.5 * wide * h.spread)) { return; }
  let l = frame.lights[k];
  let share = reach(k, o);
  (*sum).wide += share * light_seen(k, l, q, wide * h.spread, o, false);
  if (sharp > 0.0 && all(abs(h.q) <= 1.0 + 1.5 * sharp * h.spread)) { (*sum).sharp += share * light_seen(k, l, h.q, sharp * h.spread, o, false); }
}
/// The same for one of the two lamps that only a wheel sees.
fn own_two(k: u32, o: vec3f, d: vec3f, wide: f32, sum: ptr<function, TwoLobes>) {
  let at = own_lamp(k, o);
  let h = meet(at, o, d);
  if (h.t <= 0.0 || any(abs(h.q) > 1.0 + 1.5 * wide * h.spread)) { return; }
  (*sum).wide += own_reach(at) * light_profile(frame.lights[at], h.q, wide * h.spread);
}
/// Every lamp by its number, no loop: `reach` and `light_seen` hold rules for each of them, and only with a number the compiler
/// knows does each copy keep its own alone. In a loop all pixels carried the rules of all lamps eight times over.
fn lights_two(o: vec3f, d: vec3f, sharp: f32, wide: f32, lean: vec3f) -> TwoLobes {
  var sum = TwoLobes(vec3f(0.0), flank_light(o, d, wide));
  if (sharp > 0.0) { sum.sharp = flank_light(o, d, sharp); }
  if (!FEW) {
    lamp_two(0u, o, d, sharp, wide, lean, &sum);
    lamp_two(1u, o, d, sharp, wide, lean, &sum);
    lamp_two(2u, o, d, sharp, wide, lean, &sum);
  }
  lamp_two(3u, o, d, sharp, wide, lean, &sum);
  lamp_two(4u, o, d, sharp, wide, lean, &sum);
  if (!FEW) {
    lamp_two(5u, o, d, sharp, wide, lean, &sum);
    lamp_two(6u, o, d, sharp, wide, lean, &sum);
    if (WHEELS && on_wheel != 0u) {
      own_two(0u, o, d, wide, &sum);
      own_two(1u, o, d, wide, &sum);
    }
  }
  // It shines from under the floor: nothing for the floor's own picture.
  if (!MIRRORED && d.y <= -1e-4) { lamp_two(FLOOR_GLOW, o, d, sharp, wide, lean, &sum); }
  return sum;
}
const_assert STUDIO_LIGHTS == 8u && FLOOR_GLOW == 7u;

/// `apply_twill` without its single filaments: how the surface leans (xyz) and how much of the cloth's light is left (w).
/// The corners carry no place on the cloth, so it lies along the axis the surface faces. `sharp` 0: single tows are too small
/// to be seen.
struct Weave { slope: vec3f, shade: f32, sharp: f32 }
fn cloth_at(p: vec3f, n: vec3f, scale: f32, footprint: f32) -> Weave {
  let sharp = detail(scale * 0.80, footprint);
  let lines = detail(scale * 2.4, footprint);
  if (MIRRORED || lines <= 0.0) { return Weave(vec3f(0.0), 0.56, 0.0); }
  let a = abs(n);
  let aside = a.x >= max(a.y, a.z);
  let above = !aside && a.y >= a.z;
  let s = select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0), aside);
  let t = select(vec3f(0.0, 1.0, 0.0), vec3f(0.0, 0.0, 1.0), above);
  let q = vec2f(dot(p, s), dot(p, t)) / scale;
  let cell = floor(q);
  let f = q - cell;
  let phase = (i32(cell.x) + i32(cell.y)) & 3;
  let warp = phase < 2;
  let step_in = f32(phase & 1);
  let along = select(step_in + f.y - 1.0, step_in + f.x - 1.0, warp);
  let across = select(f.x, f.y, warp) * 2.0 - 1.0;
  let tow = hash_unit2(select(vec2i(i32(cell.x), 7), vec2i(i32(cell.y), 3), warp), 11u);
  let slope = select(t, s, warp) * (0.05 * along + 0.20 * along * along * along + (tow.y - 0.5) * 0.05) + select(s, t, warp) * (0.16 * across * across * across);
  let gap = 1.0 - 0.70 * smoothstep(0.86, 1.0, abs(across));
  let tuck = 1.0 - 0.62 * smoothstep(0.70, 1.0, abs(along));
  let diagonal = 0.5 * cos((q.x + q.y - 1.5) * PI * 0.5) * lines;
  // Fibres spread light across themselves: the level ones pass on the lamps above, the others next to nothing.
  let turned = select(0.40, 1.42, warp);
  return Weave(slope * sharp, mix(0.56 + 0.95 * diagonal, gap * tuck * (0.80 + 0.40 * tow.x) * turned, sharp), sharp);
}

/// How a cabin surface answers one lamp: matt, with the velvet of Alcantara and carpet or the wide gloss of leather. `v`: to the eye.
struct Cabin { diffuse: vec3f, sheen: f32, f0: vec3f, a2: f32, v: vec3f }
fn cabin_of(id: u32, diffuse: vec3f, v: vec3f) -> Cabin {
  let base = materials[id];
  let alpha = max(base.alpha.x, base.alpha.y);
  // Smooth metal mirrors the lit cabin around it, of which there is no picture here. The tows of a cloth lean either way.
  let smooth_metal = alpha < 0.11 && base.coat <= 0.0 && id != MAT_MIRROR_GLASS;
  let f0 = base.f0 * select(select(1.0, 0.25, base.kind == KIND_TWILL), 0.0, alpha < 0.11);
  return Cabin(diffuse + select(vec3f(0.0), base.f0 * 0.15, smooth_metal), base.sheen, f0, alpha * alpha + base.bump * base.bump, v);
}
/// What point `k` of the lamps in the cabin adds, which are not in the baked light.
fn from_cabin(k: u32, p: vec3f, n: vec3f, s: Cabin) -> vec3f {
  let point = light_points[k];
  let to = point.position - p;
  let d2 = dot(to, to);
  let d = to * inverseSqrt(d2);
  let nl = max(dot(n, d), 0.0);
  let nh = dot(n, normalize(d + s.v));
  let e = nh * nh * (s.a2 - 1.0) + 1.0;
  let lobe = s.f0 * (s.a2 / (PI * e * e) * 0.5 / (nl + max(dot(n, s.v), 0.0) + 0.05));
  return point.radiance_area * ((s.diffuse / PI + lobe) * nl + charlie(s.sheen, n, s.v, d)) * (max(-dot(d, light_normal(frame.lights[point.light])), 0.0) / (d2 + 0.02));
}
/// `charlie` for light from all around: it turns what comes in as light on something matt into what the velvet adds.
fn velvet(sheen: f32, cv: f32) -> f32 { return sheen * (0.04 + 0.45 * pow(1.0 - cv, 1.8)); }
/// The panel under the roof, and the two lamps there that an open door switches on. Nothing throws a shadow in it.
fn cabin_lamps(p: vec3f, n: vec3f, s: Cabin) -> vec3f {
  if (!in_cabin_light(p)) { return vec3f(0.0); }
  let a = STUDIO_POINTS;
  var sum = (from_cabin(a, p, n, s) + from_cabin(a + 1u, p, n, s) + from_cabin(a + 2u, p, n, s) + from_cabin(a + 3u, p, n, s)) * reach(STUDIO_LIGHTS, p);
  if (in_lamp_room(p)) { sum += from_cabin(LAMP_POINTS, p, n, s) * lamp_pool(CABIN_LAMPS, p) + from_cabin(LAMP_POINTS + 1u, p, n, s) * lamp_pool(CABIN_LAMPS + 1u, p); }
  return sum;
}

/// Where a point on the screens lies in what they show, as `panel` in cockpit/cluster.rs and `screen` in cockpit/console.rs
/// have it in u and v: the main one 0..1, those beside it 1..2 and 2..3. artifacts/phone/screens.mjs works these out.
fn on_screen(p: vec3f, cluster: bool) -> vec2f {
  let q = vec4f(p, 1.0);
  if (!cluster) { return vec2f(0.5 - 6.66667 * p.x, dot(q, vec4f(0.0, 5.09817, 10.45070, -9.38130))); }
  if (abs(p.x - 0.397) < 0.1) { return vec2f(dot(q, vec4f(-5.24338, -0.10824, 1.19784, 1.75948)), dot(q, vec4f(0.0, 10.36190, -2.82472, -5.47976))); }
  let u = dot(q, select(vec4f(-15.57808, -0.27139, 3.00349, 4.41174), vec4f(-15.57808, -0.41490, 4.59152, 6.74440), p.x > 0.397));
  return vec2f(u, dot(q, vec4f(0.0, 15.23372, -4.01961, -7.86209)));
}
/// What shines in the cabin by itself: screens, labels, the lamps in roof, footwells and sills, that of the front trunk.
fn burning_inside(p: vec3f, n: vec3f, id: u32, cv: f32, reflects: vec3f) -> vec3f {
  if (id >= LABELS) {
    let mode = f32(id - LABELS);
    if (mode > 4.5) { return select(vec3f(0.002, 0.036, 0.270), vec3f(0.330, 0.0075, 0.0070), mode > 5.5); }
    return select(vec3f(0.0), LIT_RED, abs(mode - frame.drive_mode) < 0.5);
  }
  var s: Surface;
  s.p = p;
  s.rest = p;
  s.n = n;
  s.ng = n;
  s.material = id;
  s.footprint = distance(p, frame.eye) * frame.pixel_angle;
  s.stretch = 1.0 / cv;
  let cluster = id == MAT_TFT_SCREEN;
  if (cluster || id == MAT_CENTER_SCREEN) {
    s.uv = on_screen(p, cluster);
    return screen_light(cluster, s) + SCREEN_LEAK;
  }
  return cabin_glow(s, reflects);
}

/// Middle of the glass of the inside mirror, and which way it looks: `mirror` in cockpit/fittings.rs.
const MIRROR_AT = vec3f(0.0, 0.9760, 0.5500);
const MIRROR_TO = vec3f(0.2813, -0.0444, -0.9586);
const COMPASS_AT = vec2f(0.0800, 0.0050);
/// Something simple in place of what it really mirrors: the rear window, behind it two humps of the lit engine, and the
/// compass. No ray is traced for it.
fn inside_mirror(p: vec3f, r: vec3f) -> vec3f {
  let q = p + r * ((-0.5705 - p.z) / min(r.z, -0.1));
  let rise = (q.y - 0.872) / 0.104;
  let edge = 0.006;
  let pane = smoothstep(0.0, edge / 0.104, rise) * (1.0 - smoothstep(1.0 - edge / 0.104, 1.0, rise)) * (1.0 - smoothstep(-edge, 0.0, abs(q.x) - mix(0.43, 0.40, rise)));
  // A step further back, so that it shifts against the frame when the head moves.
  let x = q.x + r.x * 0.35;
  let hump = 0.72 - 1.1 * square((abs(x) - 0.17) / 0.17);
  let engine = (1.0 - smoothstep(hump - 0.10, hump, rise)) * mix(0.25, 1.0, saturate1(rise / max(hump, 0.2)));
  let side = normalize(cross(vec3f(0.0, 1.0, 0.0), MIRROR_TO));
  let at = vec2f(dot(p - MIRROR_AT, side), dot(p - MIRROR_AT, cross(MIRROR_TO, side))) - COMPASS_AT;
  let window = compass(at, distance(p, frame.eye) * frame.pixel_angle);
  return mix(vec3f(0.0012) + pane * (vec3f(0.0020) + vec3f(0.026, 0.027, 0.028) * engine), vec3f(0.0), 0.85 * window.a) + window.rgb;
}

/// `thin_film_tint` without its array. The heat runs round the pipes: straw towards the car's left, blue on the other side.
fn blued(heat: f32) -> vec3f {
  var c = mix(vec3f(0.46, 0.42, 0.37), vec3f(0.60, 0.43, 0.20), smoothstep(0.0, 0.2, heat));
  c = mix(c, vec3f(0.55, 0.25, 0.14), smoothstep(0.2, 0.4, heat));
  c = mix(c, vec3f(0.30, 0.12, 0.34), smoothstep(0.4, 0.6, heat));
  c = mix(c, vec3f(0.07, 0.13, 0.46), smoothstep(0.6, 0.8, heat));
  return mix(c, vec3f(0.22, 0.38, 0.56), smoothstep(0.8, 1.0, heat));
}
const RIM = 0.06;
/// How much of what falls on the bronze it throws to all sides, and what flanks and barrel, which look past the axle, add by throwing it
/// at each other: twice coloured.
const RIM_FACE = 0.08;
const RIM_SIDE = 0.38;
/// Of the flakes' light what the colour above them lets through, and how much narrower it makes their lobe: `flake_depth`
/// times the lobe, put together.
const FLAKES_LEFT = vec3f(0.70, 0.81, 0.80);
const FLAKES_NARROWER = 0.90;
/// Light from the lamps along a lobe, for lacquer, metal and flakes alike.
fn shade_car(p: vec3f, n_in: vec3f, id_in: u32, lit: vec3f, uv: vec2f, interior: bool) -> vec3f {
  let id = select(id_in, MAT_MODE_LEGEND, id_in >= LABELS);
  let base = materials[id];
  let v = normalize(car_eye() - p);
  // A smooth normal may look away at the rim of a flat triangle, though its front is what one sees.
  let away = dot(n_in, v);
  let n = select(normalize(n_in + v * (RIM - away)), n_in, away > RIM);
  let cv = max(dot(n, v), RIM);
  let r = reflect(-v, n);
  let paint = PIXELS == PAINT || (PIXELS != OUTSIDE && PIXELS != PANE && base.kind == KIND_PAINT);
  let glass = PIXELS == PANE || (PIXELS == CAR && base.glass > 0.0);
  let light = lit.x * lit.x * MOST_LIGHT / PI;
  // What looks down mirrors the black floor; the glow under it is not for the floor's own picture.
  let open = lit.y * select(1.0, smoothstep(-0.10, 0.05, r.y), MIRRORED);

  var f0 = base.f0;
  var alpha = max(base.alpha.x, base.alpha.y);
  /// Some materials have looks of their own; paint is none of them.
  let special = PIXELS != PAINT && PIXELS != PANE;
  let lamp = special && (is_lamp(id) || (id == MAT_ANODIZED_RED && p.z < -1.6 && p.y > 0.55));
  var diffuse = base.diffuse;
  if (WHEELS) {
    light_small_wheel(id, p, n);
    // As `rim_matt`, for barrel and spokes alike: no corner says which it is.
    if (on_wheel == WHEEL_BRONZE) { diffuse = base.f0 * (RIM_FACE + base.f0 * (RIM_SIDE - RIM_SIDE * smoothstep(0.35, 0.80, abs(n.x)))); }
  }
  if (special && id == MAT_TITANIUM_HEAT_BLUED) { f0 = blued(select(0.5 - 0.5 * n.x, 0.14, tip_liner(p) > 0.5)); }
  // The blue band of the number plate is printed film, as in `material_at`.
  if (special && id == MAT_ANODIZED_BLUE && p.z < -2.2) {
    diffuse = PLATE_BLUE;
    f0 = vec3f(0.010);
    alpha = 0.30;
  }
  // Dyed rings, as `KIND_MODE_LEGEND` has them.
  if (special && id_in > LABELS + 4u) { diffuse = select(vec3f(0.004, 0.050, 0.160), vec3f(0.140, 0.006, 0.006), id_in > LABELS + 5u); }
  var c = diffuse * select(light, 0.0, lamp);
  c += velvet(base.sheen, cv) * light;
  if (interior) { c += cabin_lamps(p, n, cabin_of(id, diffuse, v)); }
  if (paint) {
    // The broad metallic body has a lobe so wide that it shines like something matt.
    c += base.f0 * light;
    f0 = base.flake * FLAKES_LEFT;
    alpha = (FLAKE_SPREAD + FLAKE_ALPHA * 0.5) * FLAKES_NARROWER;
    let count = square(max(distance(p, frame.eye) * frame.pixel_angle / base.scale, 1.0));
    f0 *= 1.0 + min(FLAKE_GRAIN / sqrt(count), 0.8) * (2.0 * unit_float(hash_3(vec3i(floor(p / (base.scale * sqrt(count)))), 3u)) - 1.0);
  }
  /// How far the cloth turns what it mirrors.
  var lean = vec3f(0.0);
  if (special && base.kind == KIND_TWILL) {
    let cloth = cloth_at(p, n, base.scale, distance(p, frame.eye) * frame.pixel_angle / max(cv, 0.125));
    f0 *= cloth.shade;
    alpha = length(vec2f(alpha, 0.22 * (1.0 - cloth.sharp)));
    lean = reflect(-v, tilt(n, cloth.slope)) - r;
  }
  let x = 1.0 - cv;
  let x5 = x * x * x * x * x;
  let has_base = any(f0 > vec3f(0.0));
  // What is mirrored turns twice as far as the normal; an even share of that would spread by
  // 0.29; with 0.5 thin tubes stay whole lines on narrow edges instead of falling into dots.
  let turned = 2.0 * 0.5 * lit.z;
  let coat_sigma = length(vec2f(lobe_sigma(base.coat_alpha, 0.0), turned));
  if (glass) {
    // Both faces in one, as `layer_look` has it for each; the polariser before the windscreen too. Panes mirror their own
    // tubes and none of the lamps.
    let one = fresnel_coat(cv);
    let f = 2.0 * one / (1.0 + one) * select(1.0, mix(1.0, 0.35, smoothstep(0.02, 0.14, n.z)), id == MAT_WINDOW_GLASS);
    let passed = pow(base.transmit, vec3f(2.0 / sqrt(1.0 - (1.0 - cv * cv) / 2.25)));
    let room = STUDIO_ROOM * frame.share.over * mix(0.2, 1.0, smoothstep(-0.2, 0.35, r.y)) * mix(1.0, 0.1, smoothstep(0.3, 0.8, r.y));
    return textureSampleLevel(behind_panes, smooth_clamp, uv, 0.0).rgb * passed * (1.0 - f) + f * (pane_field(p, n, r, coat_sigma) * open + room);
  }
  // Something without lacquer has one lobe, lacquer over black too.
  let seen = lights_two(p, r, select(0.0, coat_sigma, base.coat > 0.0 && has_base), select(coat_sigma, length(vec2f(lobe_sigma(alpha, 0.0), turned)), has_base), lean);
  if (has_base) {
    // As `narrow_reflectance`.
    let f = (f0 + max(vec3f(1.0) - f0, vec3f(0.0)) * x5 * (1.0 - min(alpha * 2.2, 0.9))) * (1.0 - 0.35 * alpha);
    c += f * seen.wide * open;
  }
  if (base.coat > 0.0) {
    let f = fresnel_coat(cv);
    let way = 1.0 / sqrt(1.0 - (1.0 - cv * cv) / 2.25);
    c *= square(1.0 - f) * exp(-base.absorb * (2.0 * way - 2.0));
    c += f * select(seen.wide, seen.sharp, has_base) * open;
  }
  if (lamp) { return c + lamp_light(id, lit.x * lit.x, p.z > 0.0); }
  if (id == MAT_MIRROR_GLASS && interior && abs(p.x) < 0.2) { c += inside_mirror(p, r); }
  if (interior) { c += burning_inside(p, n, id_in, cv, diffuse + base.f0 * 0.35 + 0.012 * base.coat); }
  // Of the whole disc alike: on the lift `p` is no longer where the car stands at rest.
  if (special && id == MAT_CARBON_CERAMIC_ROTOR) { c += disc_glow(p.z > 0.0, 0.165, 0.0); }
  // Where the pipes stand at rest: the lift raises them, and what the engine rolls does not count.
  if (special && id == MAT_INCONEL_HEADER) {
    let a = on_bank_a(p - pose[PART_EXHAUST_HEADERS][3].xyz);
    c += exhaust_glow(exhaust_kelvin(a, vec3f(select(-n.x, n.x, p.x > 0.0), n.yz), off_head(a, 0.0)));
  }
  return c + base.emission;
}

fn floor_lamps(p: vec3f, r: vec3f, sigma: f32) -> vec3f {
  // Not the walls beside the car: a thousandth of the picture in the floor.
  return floor_lamp(0u, p, r, sigma) + floor_lamp(BANK_LEFT, p, r, sigma) + floor_lamp(BANK_RIGHT, p, r, sigma) + floor_lamp(FRONT_FILL, p, r, sigma) + floor_lamp(REAR_FILL, p, r, sigma);
}
fn floor_lamp(k: u32, p: vec3f, r: vec3f, sigma: f32) -> vec3f {
  let h = meet(k, p, r);
  if (h.t <= 0.0 || any(abs(h.q) > 1.0 + 1.5 * sigma * h.spread)) { return vec3f(0.0); }
  let l = frame.lights[k];
  return light_seen(k, l, h.q, sigma * h.spread, p, true) * l.floor_gain;
}
/// How far a ray goes in one direction until it is above the car, `half` to each side of `middle`.
fn rise(p: f32, d: f32, middle: f32, half: f32) -> f32 {
  let off = p - middle;
  return max(abs(off) - half, 0.0) / max(-d * sign(off), 0.05);
}
fn shade_floor(p: vec3f, uv: vec2f) -> vec3f {
  let v = normalize(frame.eye - p);
  let fade = floor_fade(p);
  // As `floor_material` has it for the black epoxy, without the fine grain of its peel: a phone would not show it.
  let slope = noise_vector(vec3f(p.x, 0.0, p.z) * PEEL_CELLS.x, 201u) * PEEL.x;
  let n = normalize(vec3f(slope.x, 1.0, slope.z));
  let f0 = 0.085 * floor_pool(p) * fade;
  let x = 1.0 - saturate1(dot(n, v));
  let f = f0 + max(0.85 * fade - f0, 0.0) * x * x * x * x * x;
  let texel = 1.0 / vec2f(textureDimensions(car_below));
  // The resin blurs a little, upwards more than aside. One texel apart: farther, and a bright line shows four times.
  let sharp = 0.25 * (textureSampleLevel(car_below, smooth_clamp, uv + texel * vec2f(0.4, -1.5), 0.0) + textureSampleLevel(car_below, smooth_clamp, uv + texel * vec2f(-0.4, -0.5), 0.0)
    + textureSampleLevel(car_below, smooth_clamp, uv + texel * vec2f(0.4, 0.5), 0.0) + textureSampleLevel(car_below, smooth_clamp, uv + texel * vec2f(-0.4, 1.5), 0.0));
  let r = reflect(-v, n);
  // The resin is not quite smooth: what is mirrored from higher up spreads more.
  let far = max(rise(p.x, r.x, 0.0, 0.95), rise(p.z, r.z, 0.10, 2.30));
  let image = mix(sharp, textureSampleLevel(car_below_soft, smooth_clamp, uv, 0.0), smoothstep(0.05, 0.55, far * r.y));
  let sky = floor_lamps(p, normalize(vec3f(r.x, max(r.y, 1e-3), r.z)), lobe_sigma(0.003, 0.0));
  return f * (image.rgb + sky * (1.0 - image.a)) + floor_sheen(p, v);
}

fn id_of(v: vec2u) -> u32 { return (v.x >> 12u) | ((v.y >> 12u) << 4u); }
struct Seen { id: u32, n: vec3f, away: f32, lit: vec4f }
fn load(at: vec2i, s: u32) -> Seen {
  let v = textureLoad(surfaces, at, s).xy;
  let id = id_of(v);
  var lit = textureLoad(lits, at, s);
  let here = u32(round(lit.w * 255.0));
  lit.w = f32(here & 127u) / 127.0;
  var share = vec2f(v & vec2u(4095u)) / 4095.0;
  if (is_pane(id)) {
    let rest = u32(round(lit.x * 255.0));
    share = vec2f(((v & vec2u(4095u)) << vec2u(4u)) | vec2u(rest & 15u, rest >> 4u)) / 65535.0;
  }
  let e = share * 2.0 - 1.0;
  let z = 1.0 - abs(e.x) - abs(e.y);
  let t = max(-z, 0.0);
  let n = normalize(vec3f(e - t * select(vec2f(-1.0), vec2f(1.0), e >= vec2f(0.0)), z));
  return Seen(id, n, NEAR / max(textureLoad(depths, at, s), 1e-6), lit);
}
fn place_at(uv: vec2f, away: f32) -> vec3f {
  let ndc = uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
  return frame.eye + (frame.forward + frame.right * ndc.x + frame.up * ndc.y) * away;
}
fn look(at: vec2f, seen: Seen) -> vec4f {
  if (PIXELS == EMPTY || (PIXELS == CAR && seen.id == 0u)) { return vec4f(0.0); }
  if (PIXELS == SHINING) { return vec4f(select(vec3f(0.0), lamp_light(seen.id - 1u, square(seen.lit.x), true), is_lamp(seen.id - 1u)) * square(seen.lit.w), 1.0); }
  let uv = at / vec2f(textureDimensions(surfaces));
  var p = place_at(uv, seen.away);
  // The mirrored camera sees the car upside down: back to where it is.
  if (MIRRORED) { p.y = -p.y; }
  if (PIXELS == FLOOR) { p.y = 0.0; return vec4f(shade_floor(p, uv), 1.0); }
  return vec4f(shade_car(p, seen.n, seen.id - 1u, seen.lit.xyz, uv, PIXELS == INSIDE) * square(seen.lit.w), 1.0);
}
/// Around bright lamps, near and far: see `gather_glow`. Shares as in `present`.
@group(1) @binding(8) var glow_near: texture_2d<f32>;
@group(1) @binding(9) var glow_far: texture_2d<f32>;
fn glow_at(at: vec2f) -> vec3f {
  let uv = at / vec2f(textureDimensions(surfaces));
  let plain = textureSampleLevel(glow_near, smooth_clamp, uv, 0.0).rgb * 0.10 + textureSampleLevel(glow_far, smooth_clamp, uv, 0.0).rgb * 0.05;
  if (frame.share.over >= 1.0) { return plain; }
  // In the dark hall the glow is most of what is seen around the lamps, and its few texels would show. The far one is spread in
  // steps of two: between two samples half a texel to each side that is gone.
  let half = 0.5 / vec2f(textureDimensions(glow_far));
  let far = 0.5 * (rounded(glow_far, uv + half) + rounded(glow_far, uv - half));
  return mix(rounded(glow_near, uv) * 0.10 + far * 0.05, plain, frame.share.over);
}
/// Between the texels without a kink: a cubic B-spline out of four samples.
fn rounded(picture: texture_2d<f32>, uv: vec2f) -> vec3f {
  let size = vec2f(textureDimensions(picture));
  let q = uv * size - 0.5;
  let f = fract(q);
  let e = 1.0 - f;
  let first = e * e * e / 6.0;
  let last = f * f * f / 6.0;
  let second = (4.0 - 3.0 * f * f * (2.0 - f)) / 6.0;
  let low = first + second;
  let a = (floor(q) - 0.5 + second / low) / size;
  let b = (floor(q) + 1.5 + last / (1.0 - low)) / size;
  return mix(mix(textureSampleLevel(picture, smooth_clamp, b, 0.0).rgb, textureSampleLevel(picture, smooth_clamp, vec2f(a.x, b.y), 0.0).rgb, low.x),
    mix(textureSampleLevel(picture, smooth_clamp, vec2f(b.x, a.y), 0.0).rgb, textureSampleLevel(picture, smooth_clamp, a, 0.0).rgb, low.x), low.y);
}
fn as_picture(c: vec3f, at: vec2f) -> vec4f {
  let d = srgb(film(c));
  let grain = (hash_unit2(vec2i(at), 77u).x - 0.5) / 255.0;
  return vec4f(d + grain * smoothstep(0.0, 0.02, d.g), 1.0);
}

fn raw(at: vec2i, s: u32) -> vec2u { return textureLoad(surfaces, at, s).xy; }
/// Same material and nearly the same normal.
fn alike(a: vec2u, b: vec2u) -> bool {
  let d = abs(vec2i(a & vec2u(4095u)) - vec2i(b & vec2u(4095u)));
  return all((a >> vec2u(12u)) == (b >> vec2u(12u))) && max(d.x, d.y) < 30;
}
/// A sample with another surface than the first (0 if there is none), and how many samples show it. Two surfaces at most: a
/// third counts as the first, or thin bright edges fall apart into dots. No array and no loop over the samples: on an Adreno
/// 730 that took 30 ms instead of 3.
fn other_at(at: vec2i) -> vec2u {
  let a = raw(at, 0u);
  let b = raw(at, 1u);
  let c = raw(at, 2u);
  let d = raw(at, 3u);
  if (!alike(a, b)) { return vec2u(1u, 1u + u32(alike(b, c)) + u32(alike(b, d))); }
  if (!alike(a, c)) { return vec2u(2u, 1u + u32(alike(c, d))); }
  return vec2u(3u, 1u) * u32(!alike(a, d));
}

// The pixels of the picture are sorted first: `sort_pixels` writes the kind of each as its depth, then one pipeline for each
// kind draws where that depth is its own. The graphics card skips the others before their shader starts, so no group of pixels
// runs code for two kinds. The second surface of a pixel comes in a second round of the same, laid over the first.

struct Covered { @builtin(position) clip: vec4f, @location(0) @interpolate(flat, either) second: u32 }
/// `which`: twice the kind, and one more in the second round.
@vertex fn cover_kind(@builtin(vertex_index) i: u32, @builtin(instance_index) which: u32) -> Covered {
  return Covered(vec4f(vec2f(f32(i & 1u), f32(i >> 1u)) * 4.0 - 1.0, kind_depth(which >> 1u), 1.0), which & 1u);
}
fn kind_depth(kind: u32) -> f32 { return f32(kind) / 8.0; }
/// Paint on what an open door shows is reached by the lamps of the cabin, that on the outside of the door is not.
fn is_out_of_cabin(p: vec3f) -> bool { return !in_cabin_light(p) && (frame.cabin_light <= 0.0 || p.y > 1.12); }
fn kind_at(at: vec2i, s: u32) -> u32 {
  let id = id_of(raw(at, s));
  if (id == 0u) { return EMPTY; }
  let p = place_at((vec2f(at) + 0.5) / vec2f(textureDimensions(surfaces)), NEAR / max(textureLoad(depths, at, s), 1e-6));
  // Far out the floor is black.
  if (id == FLOOR_ID) { return select(FLOOR, EMPTY, floor_fade(p) <= 0.0); }
  let looks = select(id - 1u, MAT_MODE_LEGEND, id > LABELS);
  if (materials[looks].glass > 0.0) { return PANE; }
  let paint = materials[looks].kind == KIND_PAINT;
  if (u32(round(textureLoad(lits, at, s).w * 255.0)) > 127u && !(paint && is_out_of_cabin(p))) { return INSIDE; }
  return select(OUTSIDE, PAINT, paint);
}
@fragment fn sort_pixels(in: Covered) -> @builtin(frag_depth) f32 {
  let at = vec2i(in.clip.xy);
  if (in.second == 0u) { return kind_depth(kind_at(at, 0u)); }
  let other = other_at(at);
  if (other.x == 0u) { return 1.0; }
  return kind_depth(kind_at(at, other.x));
}
/// Alpha: how much of the pixel this surface has.
@fragment fn shade_kind(in: Covered) -> @location(0) vec4f {
  let at = vec2i(in.clip.xy);
  var s = 0u;
  var share = 1.0;
  if (in.second == 1u) {
    let other = other_at(at);
    s = other.x;
    share = f32(other.y) / 4.0;
  }
  var c = glow_at(in.clip.xy);
  if (PIXELS != EMPTY) { c += look(in.clip.xy, load(at, s)).rgb; }
  return vec4f(as_picture(c, in.clip.xy).rgb, share);
}
/// The car as the floor will show it: light, not yet a picture. Held back where it would only be a dot.
fn held(c: vec4f) -> vec4f { return vec4f(min(c.rgb, vec3f(2.0)), c.a); }
/// Which sample a round shades, and its share of the pixel. The surface that comes second is always one of the car: laid over
/// the first by its share, colour and what is covered both come out right.
struct Turn { s: u32, share: f32 }
fn turn_of(at: vec2i, second: u32) -> Turn {
  let other = other_at(at);
  if (other.x == 0u) { return Turn(0u, 1.0 - f32(second)); }
  let share = f32(other.y) / 4.0;
  let bare = id_of(raw(at, other.x)) == 0u;
  if (second == 0u) { return Turn(select(0u, other.x, bare), 1.0); }
  return Turn(select(other.x, 0u, bare), select(share, 1.0 - share, bare));
}
// These two shade all kinds by one pipeline, but only one surface in a round: with both in one shader it was twice as long,
// and a phone compiles it anew on every visit.
@fragment fn shade_below(in: Covered) -> @location(0) vec4f {
  let at = vec2i(in.clip.xy);
  let turn = turn_of(at, in.second);
  if (turn.share <= 0.0) { discard; }
  let c = held(look(in.clip.xy, load(at, turn.s)));
  return vec4f(c.rgb, select(turn.share, c.a, in.second == 0u));
}

/// The car's own surfaces, to know where a pane is.
@group(1) @binding(7) var fronts: texture_multisampled_2d<u32>;
fn pane_at(at: vec2i) -> bool {
  let id = id_of(textureLoad(fronts, clamp(at, vec2i(0), vec2i(textureDimensions(fronts)) - 1), 0).xy);
  // Behind the dark pane at the corner stands the wall of the body, which this picture has not.
  return id == MAT_WINDOW_GLASS + 1u || id == MAT_DOOR_GLASS + 1u;
}
/// Light has passed a pane on its way in.
const WAY_IN = vec4f(0.74, 0.82, 0.75, 1.0);
fn look_inside(at: vec2f, seen: Seen) -> vec4f {
  let c = look(at, seen);
  if (seen.id == 0u) { return c; }
  let p = place_at(at / vec2f(textureDimensions(surfaces)), seen.away);
  return held(c * WAY_IN + vec4f(cabin_lamps(p, seen.n, cabin_of(seen.id - 1u, materials[seen.id - 1u].diffuse, normalize(car_eye() - p))) * square(seen.lit.w), 0.0));
}
@fragment fn shade_behind(in: Covered) -> @location(0) vec4f {
  let clip = in.clip;
  let at = vec2i(clip.xy);
  // A little beyond the pane, for the smooth reading.
  let front = vec2i(clip.xy * vec2f(textureDimensions(fronts)) / vec2f(textureDimensions(surfaces)));
  if (!pane_at(front + vec2i(-3, -2)) && !pane_at(front + vec2i(2, -3)) && !pane_at(front + vec2i(3, 2)) && !pane_at(front + vec2i(-2, 3))) { discard; }
  let turn = turn_of(at, in.second);
  if (turn.share <= 0.0) { discard; }
  let c = look_inside(clip.xy, load(at, turn.s));
  return vec4f(c.rgb, select(turn.share, c.a, in.second == 0u));
}

/// What of the lamps is brighter than white, drawn once more into a small picture; same limit as in glare.wgsl. Looking for
/// them among all pixels of the large one took ten times as long.
const GLOW_FROM = 1.6;
/// Pixels of the large picture along one of the small one; `BRIGHT` in small/index.ts.
const BRIGHT_STEP = 4.0;
@fragment fn lamp_bright(in: LampSurfaced) -> @location(0) vec4f {
  let large = vec2i(in.clip.xy * BRIGHT_STEP);
  // Hidden by something more than 3 cm before it.
  if (NEAR / max(textureLoad(depths, large, 0), 1e-6) < NEAR / in.clip.z - 0.03) { discard; }
  let to_eye = car_eye() - in.at;
  let level = lamp_level(in.material, in.place, normalize(in.n), normalize(to_eye), length(to_eye) * BRIGHT_STEP);
  let c = lamp_light(in.material, saturate1(level), in.place.z > 0.0) * square(in.here);
  let peak = max(c.x, max(c.y, c.z));
  return vec4f(c * (max(peak - GLOW_FROM, 0.0) / max(peak, 1e-4)), 1.0);
}
/// That for `spread` of glare.wgsl, half as large: over twice the width of a texel, less towards the edge, smooth enough to
/// be the near glow as it is.
@group(1) @binding(10) var small_out: texture_storage_2d<rgba16float, write>;
@group(1) @binding(12) var bright: texture_2d<f32>;
@compute @workgroup_size(8, 8) fn gather_glow(@builtin(global_invocation_id) id: vec3u) {
  let size = textureDimensions(small_out);
  if (any(id.xy >= size)) { return; }
  var sum = vec4f(0.0);
  for (var k = 0; k < 16; k++) {
    let off = vec2f(vec2i(k & 3, k >> 2)) * 0.5 - 0.75;
    let w = (1.0 - abs(off.x)) * (1.0 - abs(off.y));
    sum += w * vec4f(textureSampleLevel(bright, smooth_clamp, (vec2f(id.xy) + 0.5 + off) / vec2f(size), 0.0).rgb, 1.0);
  }
  textureStore(small_out, id.xy, vec4f(sum.rgb / sum.w, 1.0));
}

/// The car in the floor once more, blurred, more upwards than aside.
@compute @workgroup_size(8, 8) fn soften(@builtin(global_invocation_id) id: vec3u) {
  let size = textureDimensions(small_out);
  if (any(id.xy >= size)) { return; }
  let uv = (vec2f(id.xy) + 0.5) / vec2f(size);
  let texel = 1.0 / vec2f(textureDimensions(car_below));
  var sum = vec4f(0.0);
  var weight = 0.0;
  for (var k = 0; k < 21; k++) {
    let off = vec2f(vec2i(k % 3 - 1, k / 3 - 3)) * 2.0;
    let w = exp(-dot(off * off, vec2f(0.20, 0.06)));
    weight += w;
    sum += w * textureSampleLevel(car_below, smooth_clamp, uv + off * texel, 0.0);
  }
  textureStore(small_out, id.xy, sum / weight);
}

/// The picture of one frame or, where it is brought to the size of the screen, the last one that `follow` made.
@group(1) @binding(0) var drawn_small: texture_2d<f32>;
struct Stretched { @builtin(position) clip: vec4f, @location(0) uv: vec2f }
@vertex fn stretch(@builtin(vertex_index) i: u32) -> Stretched {
  let at = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0;
  return Stretched(vec4f(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0), at);
}
/// Catmull-Rom, which keeps edges sharper than the plain mean of four, out of five reads: the corners weigh next to nothing.
/// `crisp`: how much of what sets it off from those around is added once more. Held between them, or bright edges get dark rims.
fn sharp_at(picture: texture_2d<f32>, uv: vec2f, crisp: f32) -> vec3f {
  let size = vec2f(textureDimensions(picture));
  let at = uv * size;
  let middle = floor(at - 0.5) + 0.5;
  let f = at - middle;
  let before = f * (f * (1.0 - 0.5 * f) - 0.5);
  let after = f * f * (0.5 * f - 0.5);
  let second = f * (0.5 + f * (2.0 - 1.5 * f));
  let both = 1.0 - before - after;
  let low = (middle - 1.0) / size;
  let high = (middle + 2.0) / size;
  let mid = (middle + second / both) / size;
  let c = textureSampleLevel(picture, smooth_clamp, mid, 0.0).rgb;
  let l = textureSampleLevel(picture, smooth_clamp, vec2f(low.x, mid.y), 0.0).rgb;
  let r = textureSampleLevel(picture, smooth_clamp, vec2f(high.x, mid.y), 0.0).rgb;
  let u = textureSampleLevel(picture, smooth_clamp, vec2f(mid.x, low.y), 0.0).rgb;
  let d = textureSampleLevel(picture, smooth_clamp, vec2f(mid.x, high.y), 0.0).rgb;
  let sum = c * (both.x * both.y) + l * (before.x * both.y) + r * (after.x * both.y) + u * (both.x * before.y) + d * (both.x * after.y);
  let whole = both.x * both.y + (before.x + after.x) * both.y + both.x * (before.y + after.y);
  return clamp(sum / whole * (1.0 + crisp) - crisp * 0.25 * (l + r + u + d), min(c, min(min(l, r), min(u, d))), max(c, max(max(l, r), max(u, d))));
}
/// What is laid over the last picture again and again gets soft: 0.35 of the finest contrast of a picture with ten times the
/// pixels. With this it is 0.57; a single frame, dots and all, has 0.62.
const CRISP = 1.0;
@fragment fn enlarge(in: Stretched) -> @location(0) vec4f { return vec4f(sharp_at(drawn_small, in.uv, CRISP), 1.0); }

// ---- from frame to frame ----

/// See small/steady.ts, which fills it.
struct Past {
  /// Of the last frame, without its shift.
  view_projection: mat4x4f,
  /// What stays of its picture, 0 where there is none.
  keeps: f32,
  /// Pixels of the screen along one of the frame.
  finer: f32,
  /// How much the moving picture still counts in the resting one.
  lingers: f32,
  /// So many times as far from the mean of the pixels around as those are from it on average may the last picture be.
  cut: f32,
}
@group(1) @binding(21) var<uniform> past: Past;
@group(1) @binding(22) var last_picture: texture_2d<f32>;
fn now_at(at: vec2i) -> vec3f { return textureLoad(drawn_small, clamp(at, vec2i(0), vec2i(textureDimensions(drawn_small)) - 1), 0).rgb; }
/// The frame laid over the last picture, which moves along with the nearest thing in the pixel. What no longer fits between the
/// pixels around is cut back to them: a part that moves by itself, a reflection, what was hidden. No loop, no array.
@fragment fn follow(in: Stretched) -> @location(0) vec4f {
  let at = vec2i(in.clip.xy);
  let c = now_at(at);
  if (past.keeps <= 0.0) { return vec4f(c, 1.0); }
  let nearest = max(max(textureLoad(depths, at, 0), textureLoad(depths, at, 1)), max(textureLoad(depths, at, 2), textureLoad(depths, at, 3)));
  let there = past.view_projection * vec4f(place_at(in.uv, NEAR / max(nearest, 1e-6)), 1.0);
  let from_uv = there.xy / there.w * vec2f(0.5, -0.5) + 0.5 + frame.jitter / frame.resolution;
  if (there.w <= 0.0 || any(from_uv != saturate(from_uv))) { return vec4f(c, 1.0); }
  let l = now_at(at + vec2i(-1, 0));
  let r = now_at(at + vec2i(1, 0));
  let u = now_at(at + vec2i(0, -1));
  let d = now_at(at + vec2i(0, 1));
  let mean = 0.2 * (c + l + r + u + d);
  let spread = past.cut * sqrt(max(0.2 * (c * c + l * l + r * r + u * u + d * d) - mean * mean, vec3f(0.0))) + 1.0 / 255.0;
  return vec4f(mix(c, clamp(sharp_at(last_picture, from_uv, 0.0), mean - spread, mean + spread), past.keeps), 1.0);
}

/// How fast the share of a sample falls with its distance, in pixels of the screen; as `SAMPLE_REACH` in temporal.wgsl.
const REACH = 2.0;
/// While nothing changes: each pixel of the screen gathers from every frame the sample next to it.
@fragment fn add_up(in: Stretched) -> @location(0) vec4f {
  let at = in.uv * frame.resolution;
  let q = floor(at + frame.jitter);
  let off = (q + 0.5 - frame.jitter - at) * past.finer;
  let share = exp(-REACH * dot(off, off));
  return vec4f(now_at(vec2i(q)) * share, share);
}
@group(1) @binding(23) var added_up: texture_2d<f32>;
@fragment fn settled(in: Stretched) -> @location(0) vec4f {
  let sum = textureLoad(added_up, vec2i(in.clip.xy), 0);
  let c = (sum.rgb + sharp_at(drawn_small, in.uv, CRISP) * past.lingers) / max(sum.a + past.lingers, 1e-4);
  return vec4f(c + (hash_unit2(vec2i(in.clip.xy), 77u).x - 0.5) / 255.0 * smoothstep(0.0, 0.02, c.g), 1.0);
}
