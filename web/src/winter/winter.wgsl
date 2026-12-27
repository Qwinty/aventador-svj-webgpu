// Winter: ice, the tree of light, bulbs, snow and studs, laid over the finished picture. No rays and no triangles of the car: what the
// ice and the lacquer mirror of tree and bulbs is worked out from their shape. After the frames are blended, because their memory of the
// floor follows the mirrored car, and cracks drawn before it would be dragged along.

struct Winter {
  /// Without the shift of the frame, unlike `frame`.
  view_projection: mat4x4f,
  eye: vec3f, pixel_angle: f32,
  right: vec3f, time: f32,
  up: vec3f,
  /// How far the ice has spread from `land`, metres.
  ice: f32,
  forward: vec3f, snow: f32,
  size: vec2f,
  /// How many of the bulbs are lit, and how much of the tree is drawn, 0 .. 1 each.
  bulbs: f32, tree: f32,
  studs: f32,
  /// Light of the hall, 0 .. 1.
  hall: f32,
  /// How bright the glow close around lines and bulbs is, 1 as meant.
  halo: f32,
  /// 16. A loop whose end the compiler knows it writes out, which takes more of the browser's store of shaders.
  sixteen: f32,
  /// Of the picture that `ids` and `depth` belong to: it may be coarser and is shifted by `jitter`.
  drawn: vec2f, jitter: vec2f,
  /// Where the first flake lands on the floor (x, z).
  land: vec2f,
  /// That flake: 1 up in the air .. 0 landed .. -1 gone.
  star: f32,
  /// 1 while the car has its body, which keeps light off, and carries the bulbs.
  solid: f32,
  /// The lens of the view: how wide it opens, metres, and one over the distance that is sharp. 0: all is.
  lens: vec2f,
  /// The middle of the tree on the floor (x, z); see `treeAt` in index.ts.
  tree_at: vec2f,
}
/// `first`, `last`: the numbers of the first and the last bulb of its line. In the upper half of `first` the first four bulbs keep where
/// the lines begin: 0 splitter, 1 and 2 sills, 3 wing. `begins`: how many of all are lit when it lights up.
struct Bulb { at: vec3f, first: u32, up: vec3f, last: u32, light: vec3f, begins: f32 }
/// Rest pose; `part`: the wheel it turns with.
struct Stud { at: vec3f, part: u32, up: vec3f, pad: f32 }

@group(1) @binding(0) var<uniform> w: Winter;
// 1 to 4 (and 10): the picture under it, see on_big.wgsl and on_small.wgsl.
@group(1) @binding(5) var cracks: texture_2d_array<f32>;
@group(1) @binding(6) var repeating: sampler;
@group(1) @binding(7) var<storage, read> bulbs: array<Bulb>;
@group(1) @binding(8) var<storage, read> studs: array<Stud>;
/// Blurs what is seen at a slant, for less.
@group(1) @binding(9) var plain: sampler;

const TAU = 6.28318530718;
const NOWHERE = vec4f(0.0, 0.0, -1.0, 1.0);

fn ray(pixel: vec2f) -> vec3f {
  let ndc = pixel / w.size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
  return normalize(w.forward + w.right * ndc.x + w.up * ndc.y);
}
/// How far the lens smears a point at this distance, pixels.
fn smeared(far: f32) -> f32 { return w.lens.x * abs(1.0 / max(far, 0.05) - w.lens.y) / w.pixel_angle; }
/// Where a pixel of the screen lies in the frame, which may be coarser and is shifted.
fn in_frame(pixel: vec2f) -> vec2f { return pixel * w.drawn / w.size + w.jitter; }
fn texel(q: vec2f) -> vec2i { return clamp(vec2i(floor(q)), vec2i(0), vec2i(w.drawn) - 1); }

// ---------------------------------------------------------------- what the frame shows

const SAMPLE_OFFSETS = array<vec2f, 4>(vec2f(0.375, 0.125), vec2f(0.875, 0.375), vec2f(0.125, 0.625), vec2f(0.625, 0.875));
/// How much of a pixel shows no part of the car. The shift of the frame is taken out, or outlines would tremble.
fn open_share(q: vec2f) -> f32 {
  let first = vec2i(floor(q - 0.5));
  var n = 0;
  for (var k = 0; k < 4; k++) { n += select(0, 1, is_open(first + vec2i(k & 1, k >> 1u), 3 - k)); }
  if (n == 0 || n == 4) { return f32(n) * 0.25; }
  var sum = vec2f(0.0);
  for (var k = 0; k < i32(w.sixteen); k++) {
    let c = first + vec2i((k >> 2u) & 1, k >> 3u);
    let off = abs(vec2f(c) + SAMPLE_OFFSETS[k & 3] - q);
    let share = max(1.0 - off.x, 0.0) * max(1.0 - off.y, 0.0);
    sum += vec2f(select(0.0, share, is_open(c, k & 3)), share);
  }
  return sum.x / max(sum.y, 1e-4);
}

/// How much of what lies `far` metres behind the ice at `q` the mirrored car hides. That picture is a coarse one.
fn mirror_hides(q: vec2f, far: f32) -> f32 {
  let first = floor(q * 0.5 - 0.5);
  let part = q * 0.5 - 0.5 - first;
  var sum = 0.0;
  for (var k = 0; k < i32(w.sixteen) / 4; k++) {
    let c = vec2f(f32(k & 1), f32(k >> 1u));
    let car = mirrored_at((first + c + 0.5) * 2.0);
    sum += select(0.0, (1.0 - abs(c.x - part.x)) * (1.0 - abs(c.y - part.y)), car > 0.0 && car < far);
  }
  return sum;
}

// ---------------------------------------------------------------- the tree

/// A line of light that winds upwards: from `LOW` to `HIGH`, `TURNS` times round.
const LOW = 0.07;
const HIGH = 1.80;
const TURNS = 8.0;
const PITCH = (HIGH - LOW) / TURNS;
const WIDE = 0.39;
const TUBE = 0.0075;
const WARM = vec3f(1.0, 0.63, 0.30);
/// Of the tube itself.
const TUBE_LIGHT = 9.0;
fn tree_radius(y: f32) -> f32 { return max(WIDE * pow(saturate((HIGH - y) / (HIGH - LOW)), 0.90), 0.012); }

/// How high it is drawn so far.
fn drawn_to() -> f32 { return mix(LOW, HIGH, w.tree); }
/// Light of all of it that is there.
fn glow_of_tree() -> f32 { return smoothstep(0.0, 1.0, w.tree); }
/// The line where one side of the cone meets a ray, at height `y`, `around` it; `s`: how far it is blurred upwards.
fn winding(y: f32, around: f32, s: f32, thick: f32) -> f32 {
  let turn = (y - LOW) / PITCH - around / TAU;
  let off = (turn - round(turn)) * PITCH;
  // Blurred over more than half a turn it is even.
  return thick * mix(exp(-0.5 * off * off / (s * s)) / (2.5066 * s), 1.0 / PITCH, smoothstep(0.22, 0.42, s / PITCH));
}
/// A mirrored ray from `o`, blurred by `blur` radians sideways and upwards. At `at` of the frame the mirrored car hides the
/// tree; -1: nothing does.
struct Sight { o: vec3f, d: vec3f, blur: vec2f, at: vec2f }
fn tree_seen(sight: Sight) -> vec3f {
  let o = sight.o;
  let d = sight.d;
  let level = max(length(d.xz), 1e-4);
  let ahead = d.xz / level;
  let far = dot(w.tree_at - o.xz, ahead);
  if (far <= 0.05) { return vec3f(0.0); }
  let slope = d.y / level;
  let y = o.y + slope * far;
  let s = sight.blur * far + TUBE * 0.6;
  let r = tree_radius(clamp(y, LOW, HIGH));
  let beside = o.xz + ahead * far - w.tree_at;
  let x = length(beside) / r;
  let top = drawn_to();
  if (y < LOW - 2.5 * s.y || y > top + 2.5 * s.y || x > 1.0 + 2.5 * s.x / r) { return vec3f(0.0); }
  let deep = sqrt(max(1.0 - x * x, 0.0));
  // Away from the middle the line climbs across the view: more of it lies in a pixel.
  let thick = 2.0 * TUBE * sqrt(1.0 + square(PITCH / (TAU * r * max(deep, 0.12))));
  let inside = smoothstep(-1.5, 1.5, (y - LOW) / s.y) * smoothstep(-1.5, 1.5, (top - y) / s.y) * smoothstep(-1.5, 1.5, (1.0 - x) * r / s.x);
  // The near side of the cone, then the far one.
  var sum = 0.0;
  for (var k = 0; k < i32(w.sixteen) / 8; k++) {
    let on = f32(k * 2 - 1) * deep * r;
    let side = beside + ahead * on;
    sum += winding(y + slope * on, atan2(side.y, side.x), s.y, thick);
  }
  let spread = sqrt((1.0 + square(s.x / r)) * (1.0 + square(s.y / (HIGH - LOW))));
  var seen = 1.0;
  if (sight.at.x >= 0.0) { seen = 1.0 - mirror_hides(sight.at, far / level); }
  return WARM * (TUBE_LIGHT * seen * inside * min(sum, 1.0) / spread);
}

/// The tree as a lamp in its middle: the way there, and how strong it is at `p`.
fn lamp_from(p: vec3f) -> vec4f {
  let to = vec3f(w.tree_at.x, 0.75, w.tree_at.y) - p;
  let d2 = dot(to, to);
  return vec4f(to * inverseSqrt(d2), 0.42 * glow_of_tree() / (d2 + 0.15));
}

// ---------------------------------------------------------------- ice, and what lacquer mirrors

struct Screen { @builtin(position) position: vec4f }
@vertex
fn whole(@builtin(vertex_index) i: u32) -> Screen { return Screen(vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0)); }

const ICE_TILE = 12.0;
/// See ice.wgsl.
const CLOSE = 0.08;
const AROUND = 0.36;
const ICE_SHIFT = vec2f(0.30, 0.60);
/// Share of light that a clear face throws back.
fn thrown_back(c: f32) -> f32 { let x = 1.0 - saturate(c); return 0.04 + 0.96 * x * x * x * x * x; }

/// How far the ice has to spread to get there: not the same on all sides.
fn from_where(v: vec2f) -> f32 {
  let far = length(v);
  return far * (1.0 + dot(sin(v.xyx / max(far, 1e-3) * vec3f(4.0, 9.0, 21.0) + vec3f(1.0, 2.0, 0.0)), vec3f(0.045, 0.028, 0.016)));
}
/// `below`: what stands in the clear ice, as light it throws back; `white`: how much frost and splinters hide what is mirrored.
struct Ice { below: vec3f, white: f32, lean: f32, rim: f32 }
/// `dx`, `dy`: how far the next pixels lie on the ice, in tiles. `open`: how far inside the ring of ice, metres.
fn ice_at(p: vec2f, d: vec3f, dx: vec2f, dy: vec2f, open: f32) -> Ice {
  let uv = p / ICE_TILE + ICE_SHIFT;
  // How far the bent ray runs sideways for every metre down.
  let run = d.xz / sqrt(1.7161 - dot(d.xz, d.xz));

  let near = textureSampleGrad(cracks, repeating, uv, 0, dx, dy);
  let towards = near.rg * 2.0 - 1.0;
  let long = length(towards) + 1e-4;
  let way = towards / long;
  let far = select((1.0 - near.b) * AROUND, long * CLOSE, near.b > 1.0 - 0.9 * CLOSE / AROUND);
  // Across the crack, half a pixel in metres: a line thinner than that is paler instead.
  let pixel = 0.5 * ICE_TILE * (abs(dot(dx, way)) + abs(dot(dy, way))) + 0.0004;
  // The wall leans a little. Its way down goes on until the ray has crossed what is left to the crack.
  let to_wall = run + vec2f(0.16, -0.12);
  let deep = far / max(dot(to_wall, way), 1e-3);
  // Farther down no wall is left. Looked up everywhere, this alone took more of a small card's time than all other ice.
  var strong = 0.0;
  if (deep < 0.52) { strong = textureSampleGrad(cracks, plain, uv + to_wall * deep / ICE_TILE, 0, dx, dy).a; }
  let reach = 0.02 + 0.42 * strong * strong;
  // Pale where it begins, fading down.
  let down = deep / reach;
  let curtain = strong * square(saturate(1.0 - 0.85 * down)) * saturate(far / pixel) * (0.62 + dot(way, vec2f(0.30, 0.23)));
  let wide = 0.0016 + 0.0062 * near.a * near.a;
  let soft = 1.0 / (wide * wide + pixel * pixel);
  let edge_line = near.a * exp(-far * far * soft) * wide * sqrt(soft);

  let top = textureSampleGrad(cracks, repeating, uv, 1, dx, dy);
  // The same smaller and turned, a hand below the surface: milk and bubbles.
  let turned = mat2x2f(3.09, 2.085, -2.085, 3.09);
  let deeper = textureSampleGrad(cracks, plain, turned * (uv + run * 0.12 / ICE_TILE) + 0.37, 1, dx * 3.0, dy * 3.0);
  let lean = top.a * 0.6 + deeper.a * 0.4 - 0.5;

  // While it spreads, it ends in a white line, with frost behind it and cracks that run ahead.
  let edge = open + lean * 0.12;
  let ahead = saturate(1.4 + 2.5 * edge);
  let there = saturate(edge * 33.0);
  let frost = there * saturate(1.0 - edge * 1.8) * (0.32 + 1.1 * lean);
  let rim = there * saturate(1.7 - edge * 32.0) * (0.94 + 1.4 * lean) + 0.22 * frost + 0.35 * ahead * (1.0 - there) * edge_line;
  // Water keeps red first: what lies deeper is darker and bluer.
  let below = curtain / (vec3f(0.86, 0.74, 0.67) + deep * vec3f(9.0, 4.4, 3.3)) + deeper.b * vec3f(0.13, 0.24, 0.29);
  let clear = (1.0 - 0.92 * edge_line * ahead) * (1.0 - there * min(0.8 * top.r + 0.55 * top.g, 0.9)) * (1.0 - 0.8 * frost);
  return Ice(below * there, 1.0 - clear, lean * there, rim);
}
/// Light of the hall on the ice. The car keeps it off what lies under it, less off the snow at its tyres.
fn hall_at(p: vec2f) -> f32 {
  let away = length(max(abs(p) - vec2f(0.80, 2.05), vec2f(0.0)));
  let tyre = abs(abs(p) - vec2f(0.90, 1.35));
  return w.hall * max(saturate(0.10 + 0.95 * away), 0.95 - 2.2 * max(tyre.x, tyre.y));
}
/// What white ice throws back of it.
const ICE_LIGHT = vec3f(0.183, 0.216, 0.230);
/// How much of the light of the tree reaches `p`, and how much of what is there reaches the eye. Two boxes stand for the car: what lies
/// in the cabin sees nothing of the tree, and through the cabin one looks through two dark panes.
fn open_to_tree(p: vec3f) -> vec2f {
  if (w.solid <= 0.0) { return vec2f(1.0); }
  var within = vec3f(0.0);
  for (var j = 0; j < 3; j++) {
    let way = select(vec3f(w.tree_at.x, 0.9, w.tree_at.y), w.eye, j == 2) - p;
    within = vec3f(within.yz, length(way) * chord(p, way, select(vec3f(-0.60, 0.50, -1.25), vec3f(-0.86, 0.16, -2.02), j == 0), select(vec3f(0.60, 1.03, 0.80), vec3f(0.86, 0.62, 2.15), j == 0)));
  }
  return 1.0 - w.solid * vec2f(smoothstep(0.02, 0.22, length(within.xy)), 0.9 * smoothstep(0.15, 0.35, within.z));
}
/// Share of the way from `p` that lies in a box.
fn chord(p: vec3f, way: vec3f, low: vec3f, high: vec3f) -> f32 {
  let over = 1.0 / (way + select(vec3f(-1e-5), vec3f(1e-5), way >= vec3f(0.0)));
  let a = (low - p) * over;
  let b = (high - p) * over;
  let near = min(a, b);
  let far = max(a, b);
  return max(min(min(far.x, far.y), min(far.z, 1.0)) - max(max(near.x, near.y), max(near.z, 0.0)), 0.0);
}

/// The surface of the car at a sample of the frame.
/// `turns`: by how much the mirrored ray swings within a pixel, radians: such a pixel mirrors a wide piece of the hall.
struct Skin { p: vec3f, n: vec3f, turns: f32, material: u32, known: bool }
/// How bright bulb `k` is.
fn lit(k: u32, begins: f32) -> f32 {
  // A very slow and slight breathing, every bulb by itself.
  return saturate((w.bulbs * 1.06 - begins) / 0.06) * w.solid * (0.94 + 0.06 * sin(w.time * 0.9 + f32(k) * 2.4));
}
/// Size of a bulb, metres.
const DROP = 0.0075;
/// The bulbs along a ray from the skin. A row lies in a plane, so the ray itself says which one is nearest to it. The rows stand in
/// the list one behind the other.
fn row_seen(p: vec3f, r: vec3f, blur: f32) -> vec3f {
  var line = 3u;
  if (p.y < 0.62 && abs(p.x) > 0.80 && abs(p.z) < 1.05) { line = select(2u, 1u, p.x > 0.0); }
  else if (p.z > -1.35 || p.y < 0.55) { return vec3f(0.0); }
  let first = bulbs[line].first >> 16u;
  let last = bulbs[first].last;
  let begin = bulbs[first].at;
  // The wing's row is bent: the plane of its middle.
  let t = select((begin.x - p.x) / r.x, (bulbs[(first + last) / 2u].at.z - p.z) / r.z, line == 3u);
  if (t <= 0.0 || t > 0.9) { return vec3f(0.0); }
  let way = bulbs[last].at - begin;
  let k = first + u32(saturate(dot(p + r * t - begin, way) / dot(way, way)) * f32(last - first) + 0.5);
  let bulb = bulbs[k];
  let to = bulb.at - p;
  let along = dot(to, r);
  let s2 = square(DROP + (0.010 + blur) * along);
  return bulb.light * (2.2 * lit(k, bulb.begins) * exp(-0.5 * (dot(to, to) - along * along) / s2) * DROP * DROP / s2);
}
