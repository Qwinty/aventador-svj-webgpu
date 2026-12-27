// The ice, worked out once into two layers of a texture that repeats every `ICE_TILE` metres (winter.wgsl).
// First: the way to the nearest crack. A crack is a wall that goes down into the ice; with its distance and side known at every spot, the
// shader finds where the bent ray meets the wall, and how deep. Red, green: towards it, full length from `CLOSE` on; blue: 1 at the crack,
// 0 from `AROUND` on; alpha: how strong it is there. Second: red frost and powder on top; green fine lines and breaks; blue clouds and
// bubbles, which are looked for below; alpha how the surface leans, 0.5 is level.

/// Without `%`: a remainder of whole numbers is a long piece of code.
fn wrapped(p: vec2i, n: vec2i) -> vec2i { return p - n * vec2i(floor((vec2f(p) + 0.5) / vec2f(n))); }
/// Two numbers, 0 to 1, out of one hash: shorter than `hash_unit2`.
fn two(p: vec2i, seed: u32) -> vec2f { return unpack2x16unorm(hash_2(p, seed)); }
/// Noise that repeats after `n` cells, -1 to 1 on both axes: smooth, or with creases, as things break.
fn waves(p: vec2f, n: vec2i, seed: u32, creased: bool) -> vec2f {
  let i = vec2i(floor(p));
  let f = fract(p);
  let u = select(f * f * (3.0 - 2.0 * f), f, creased);
  var sum = vec2f(0.0);
  for (var k = 0; k < i32(texels.z) + 1; k++) {
    let c = vec2i(k & 1, k >> 1u);
    let share = select(1.0 - u, u, c == vec2i(1));
    sum += two(wrapped(i + c, n), seed) * share.x * share.y;
  }
  return sum * 2.0 - 1.0;
}
fn line(d: f32, wide: f32) -> f32 { return exp(-d * d / (wide * wide)); }

/// The nearest crack: how far, which way, how strong; `next`: how far the second nearest is; `away`: the way here from the middle of the plate, whose number is `plate`.
struct Crack { d: f32, way: vec2f, strong: f32, away: vec2f, plate: u32, next: f32 }
/// The nearest border between two of the `n` by `n` plates.
fn border(p: vec2f, n: i32) -> Crack {
  var own = vec2f(0.0);
  var cell = vec2i(floor(p));
  var middle = cell;
  var b = Crack(1e9, vec2f(0.0), 0.0, vec2f(0.0), 0u, 1e9);
  // First which plate this is, then where it ends: in one loop, or the same long code would stand here twice.
  for (var k = 0; k < i32(texels.z) * 16 + 2; k++) {
    let search = k < 25;
    if (k == 25) { middle = cell; }
    let j = k - select(25, 0, search);
    let c = middle + vec2i(j % 5, j / 5) - 2;
    let it = wrapped(c, vec2i(n));
    let to = vec2f(c) + hash_unit2(it, 11u) - p;
    let number = hash_2(it, 12u);
    if (search) {
      if (k == 0 || dot(to, to) < dot(own, own)) { own = to; cell = c; b.plate = number; }
    } else if (any(c != cell)) {
      let way = normalize(to - own);
      let d = dot(0.5 * (own + to), way);
      b.next = min(b.next, max(d, b.d));
      // The same number from both sides.
      if (d < b.d) { b.d = d; b.way = way; b.strong = unit_float(hash_u(b.plate + number)); }
    }
  }
  b.away = -own;
  return b;
}

/// Cells of each noise across the texture, both ways; the seed is its number. The last is drawn out, as wind lays powder.
const NOISES = 9;
const CELLS = array<vec2i, NOISES>(vec2i(5), vec2i(13), vec2i(31), vec2i(47), vec2i(190), vec2i(520), vec2i(120), vec2i(330), vec2i(8, 60));

/// Plates across the texture, and splinters.
const PLATES = 5;
const SPLINTERS = 23;

const ICE_TILE = 12.0;
const CLOSE = 0.08;
const AROUND = 0.36;
/// Where the middle of the car lies in the texture, so that broad cracks lie before its front corner.
const ICE_SHIFT = vec2f(0.30, 0.60);
/// Size of the texture, then `NOISES` and 3: loops whose end the compiler knows it writes out, ten times as much to keep. Last: 1 for
/// a coarser level, whose every texel is the mean of four of the `finer` one.
@group(0) @binding(0) var<uniform> texels: vec4f;
@group(0) @binding(1) var finer: texture_2d_array<f32>;
@group(0) @binding(2) var into: texture_storage_2d_array<rgba8unorm, write>;
@group(0) @binding(4) var smoothly: sampler;
/// The corner of the piece that is drawn.
@group(0) @binding(3) var<uniform> first: vec4u;
@compute @workgroup_size(8, 8)
fn crack(@builtin(global_invocation_id) id: vec3u) {
  let at = id.xy + first.xy;
  let uv = (vec2f(at) + 0.5) / vec2f(textureDimensions(into));
  // Right between four texels.
  if (texels.w > 0.0) {
    for (var k = 0; k < i32(texels.z) - 1; k++) { textureStore(into, at, k, textureSampleLevel(finer, smoothly, uv, k, 0.0)); }
    return;
  }
  var n: array<vec2f, NOISES>;
  for (var k = 0; k < i32(texels.y); k++) { n[k] = waves(uv * vec2f(CELLS[k]), CELLS[k], u32(k) + 1u, k > 0 && k < 5); }

  // Cracks wander, and are jagged at the length of a hand and at that of a finger.
  let jagged = 0.034 * n[3] + 0.011 * n[4];
  let size = ICE_TILE / f32(PLATES);
  let place = uv * ICE_TILE + 0.22 * n[0] + 0.10 * n[1] + 0.07 * n[2] + jagged;
  // The splinters first, then the plates: the search is long code, so it stands here once.
  var s: Crack;
  var c: Crack;
  for (var k = 0; k < i32(texels.z) - 1; k++) {
    s = c;
    let across = select(PLATES, SPLINTERS, k == 0);
    c = border((place + select(vec2f(0.0), jagged, k == 0)) * f32(across) / ICE_TILE, across);
  }
  c.strong = 0.25 + 0.75 * c.strong;
  // A plate is broken once more, and one half of it again.
  let one = unpack4x8unorm(hash_u(c.plate));
  var turn = one.x * 3.14159;
  var aside = 0.3 * (one.y - 0.5);
  var here = one.z > 0.2;
  for (var k = 0; k < i32(texels.z) - 1; k++) {
    // It ends at the borders by itself.
    let across = vec2f(cos(turn), sin(turn));
    let side = dot(c.away, across) - aside;
    if (here) {
      c.next = min(c.next, max(abs(side), c.d));
      if (abs(side) < c.d) { c.d = abs(side); c.way = -across * sign(side); c.strong = 0.2 + 0.5 * one.w; }
    }
    here = here && side > 0.0;
    turn += 1.13 + 0.88 * one.w;
    aside = 0.5 * (one.z - 0.5);
  }
  let d = c.d * size;
  // Uneven along its length: healed here, wide open there. Where two meet, both are narrow: a wall is only seen up to the middle between them.
  let strong = c.strong * (0.40 + 0.60 * saturate1(c.next * size * 3.0)) * saturate1(0.70 + 0.40 * n[2].x + 0.24 * n[3].y + 0.24 * n[4].x);
  textureStore(into, at, 0, vec4f(0.5 + 0.5 * c.way * min(d / CLOSE, 1.0), 1.0 - min(d / AROUND, 1.0), strong));

  // Powder in patches that the wind has drawn out, a little along the cracks. It lies in grains.
  let speck = two(vec2i(at), 77u);
  let grain = saturate1(0.65 + 0.6 * n[5].x + 0.4 * n[4].y) * (0.45 + 1.1 * speck.y * speck.y);
  let patches = 0.46 * n[0].y + 0.34 * n[1].x + 0.42 * n[8].x + 0.24 * n[3].y + 0.20 * n[4].x;
  let caught = strong * line(d, 0.03) * saturate1(0.2 + n[1].y + 0.4 * n[4].x);
  // What the tyres have pushed aside: crumbs, fewer the farther away. The car always stands at the same spot.
  let from_tyre = abs(abs((fract(uv - ICE_SHIFT + 0.5) - 0.5) * ICE_TILE) - vec2f(0.85, 1.35)) - vec2f(0.13, 0.06);
  let crumbs = 1.0 - length(max(from_tyre, vec2f(0.0))) * 3.8 + 0.4 * n[3].x;
  let pushed = saturate1(crumbs - 0.5 + 0.6 * n[5].x + 0.6 * speck.y);
  let frost = pushed * (0.60 + 0.4 * n[5].y) + grain * (0.85 * square(saturate1(1.4 * patches + 0.02)) + 0.9 * caught);

  // Splinters beside the strong cracks: short lines, and here and there a face between them that is no longer clear.
  let beside = strong * saturate1(1.0 - d / (0.08 + 0.36 * saturate1(n[2].y)));
  let face = unpack2x16unorm(s.plate);
  let sloping = saturate1(0.5 + dot(s.away, face - 0.5) * 2.4);
  let fine = beside * max((0.35 + 0.65 * s.strong) * line(s.d * ICE_TILE / f32(SPLINTERS), 0.005) * 1.3, select(0.0, 0.42 * sloping * sloping, face.x > 0.55));

  // Below: milk in the ice, and flat bubbles in swarms, most of them tiny.
  let swarm = uv * 128.0;
  let b = two(vec2i(swarm), 21u);
  let middle = 0.3 + 0.4 * fract(b * 379.0);
  let r = length(fract(swarm) - middle) / (0.04 + 0.24 * b.y * b.y * b.y);
  let bubble = select(0.0, 1.0, b.x < 0.03 + 0.8 * saturate1(n[1].y - 0.1)) * saturate1(4.0 - 4.0 * r) * r;
  let milk = 0.23 * saturate1(n[0].x + 0.6 * n[1].x + 0.4 * n[3].y + 0.3 * n[4].x);
  textureStore(into, at, 1, vec4f(saturate(vec3f(frost, fine, max(milk, 0.9 * bubble))), 0.5 + 0.30 * n[6].x + 0.20 * n[7].x));
}
