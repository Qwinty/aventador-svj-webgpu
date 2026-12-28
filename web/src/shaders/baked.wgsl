// Light that reaches every corner of the car, and how open it is to each side, worked out once instead of by shadow rays.
// The car is drawn from SIDES sides, evenly over the sphere; every corner notes from which of them it can be seen. From
// that `bake_corners` gets what `baked_light.wgsl` reads. Comes after `setup`; gpu/baked.ts adds `corner_at`.
const SIDES = 96u;
/// Direction towards side `k`: a spiral from top to bottom.
fn side_direction(k: u32) -> vec3f {
  let y = 1.0 - (2.0 * f32(k) + 1.0) / f32(SIDES);
  let turn = f32(k) * PI * 0.76393202250021;
  return vec3f(sqrt(1.0 - y * y) * vec2f(cos(turn), sin(turn)), y).xzy;
}

struct Side {
  matrix: mat4x4f,
  /// Its place in the picture that several sides share: left upper corner and size as fractions.
  place: vec4f,
  k: u32,
}
struct Corners { first: u32, count: u32 }
// The three stages have a group 1 of their own each, so numbers repeat.
@group(1) @binding(0) var<uniform> side: Side;
@group(1) @binding(0) var<uniform> corners: Corners;
/// Three words for every corner: a bit for every side that sees it.
@group(1) @binding(1) var<storage, read_write> seen: array<u32>;
@group(1) @binding(2) var<storage, read> sides: array<Side>;
@group(1) @binding(3) var depth: texture_depth_2d;
/// For every direction (octahedral, NEAREST by NEAREST) the numbers of the four sides around it, a byte each.
@group(1) @binding(2) var<storage, read> nearest: array<u32>;
@group(1) @binding(3) var<storage, read_write> baked_out: array<u32>;
const NEAREST = 32u;

@vertex fn side_vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let c = corner_at(i);
  // A part without the last 1 in its matrix is looked at but not there (`returning` in shares.ts).
  if (!c.solid || pose[c.part][3].w == 0.0) { return vec4f(2.0, 2.0, 0.5, 1.0); }
  return side.matrix * (pose[c.part] * vec4f(c.p, 1.0));
}

struct Standing { p: vec3f, n: vec3f }
fn standing(i: u32) -> Standing {
  let c = corner_at(i);
  return Standing((pose[c.part] * vec4f(c.p, 1.0)).xyz, normalize((pose[c.part] * vec4f(c.n, 0.0)).xyz + vec3f(0.0, 1e-9, 0.0)));
}

/// Off its own surface, and a little towards the side: a texel of the picture is 5 mm wide.
const OFF = 0.008;
const TOWARDS = 0.004;
@compute @workgroup_size(64) fn see_corners(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= corners.count) { return; }
  let i = corners.first + id.x;
  let at = standing(i);
  let size = vec2f(textureDimensions(depth));
  for (var j = 0u; j < arrayLength(&sides); j++) {
    let s = sides[j];
    let q = s.matrix * vec4f(at.p + at.n * OFF + side_direction(s.k) * TOWARDS, 1.0);
    let texel = vec2i((s.place.xy + (q.xy * vec2f(0.5, -0.5) + 0.5) * s.place.zw) * size);
    let bit = select(1u << (s.k & 31u), 0u, q.z > textureLoad(depth, texel, 0));
    let word = i * 3u + (s.k >> 5u);
    // Side 0, 32 and 64 begin a word anew.
    seen[word] = select(seen[word], 0u, (s.k & 31u) == 0u) | bit;
  }
}

fn sees(i: u32, k: u32) -> f32 { return f32((seen[i * 3u + (k >> 5u)] >> (k & 31u)) & 1u); }
/// How much of what comes from `d` arrives: between the four sides around it.
fn arrives(i: u32, d: vec3f) -> f32 {
  let o = d / (abs(d.x) + abs(d.y) + abs(d.z));
  let e = select((1.0 - abs(o.zx)) * select(vec2f(-1.0), vec2f(1.0), o.xz >= vec2f(0.0)), o.xz, o.y >= 0.0);
  let cell = min(vec2u((e * 0.5 + 0.5) * f32(NEAREST)), vec2u(NEAREST - 1u));
  let four = nearest[cell.x + cell.y * NEAREST];
  var sum = vec2f(0.0);
  for (var j = 0u; j < 4u; j++) {
    let k = (four >> (8u * j)) & 255u;
    let w = square(max(dot(d, side_direction(k)) - 0.80, 0.0)) + 1e-6;
    sum += vec2f(sees(i, k), 1.0) * w;
  }
  return sum.x / sum.y;
}

@compute @workgroup_size(64) fn bake_corners(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= corners.count) { return; }
  let i = corners.first + id.x;
  let at = standing(i);
  var open = vec4f(0.0);
  for (var k = 0u; k < SIDES; k++) { open += vec4f(1.0, side_direction(k) * 3.0) * (sees(i, k) / f32(SIDES)); }
  var shares = vec4f(0.0);
  var others = vec4f(0.0);
  let c = corner_at(i);
  light_as(c.material, c.part >= PART_WHEEL_SPIN && c.part < PART_UPRIGHT, at.p, at.n);
  // The same light points as in `wide_light`.
  for (var k = 0u; k < STUDIO_POINTS; k++) {
    let point = light_points[k];
    let l = frame.lights[point.light];
    let to = point.position - at.p;
    let d2 = dot(to, to);
    let d = to * inverseSqrt(d2);
    let facing = vec2f(-dot(d, light_normal(l)), dot(at.n, d));
    if (min(facing.x, facing.y) <= 0.0) { continue; }
    let e = luminance(point.radiance_area) / luminance(l.emission) * facing.x * facing.y / d2
      * edge_share(point.light, at.p) * reach(point.light, at.p) * arrives(i, d);
    // Written out: an index that changes in a loop is slow on phones.
    let own = vec4f(vec4u(point.light & 3u) == vec4u(0u, 1u, 2u, 3u)) * e;
    if (point.light < 4u) { shares += own; } else { others += own; }
  }
  baked_out[i * 3u] = pack4x8unorm(sqrt(shares / BAKED_MOST));
  baked_out[i * 3u + 1u] = pack4x8unorm(sqrt(others / BAKED_MOST));
  baked_out[i * 3u + 2u] = pack4x8snorm(open);
}
