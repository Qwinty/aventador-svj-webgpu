// Scene bindings, frame constants, hashing and low-discrepancy sampling. Included by every pipeline.
const PI = 3.14159265359;
const INFINITY = 1e30;

struct Light {
  center: vec3f, half_u: f32,
  axis_u: vec3f, half_v: f32,
  axis_v: vec3f,
  /// Width of the feathered rim along each axis as a fraction of the half size.
  soft_u: f32,
  emission: vec3f,
  /// Square roots of the radiance multipliers at the -v and +v ends.
  gradient_low: f32,
  gradient_high: f32, sag: f32,
  /// Share of the light that the floor may mirror: flags keep the side walls out of it.
  floor_gain: f32,
  soft_v: f32,
  /// The bright middle: half sizes and place along v as fractions of the half size, then the radiance of
  /// the panel around it as a fraction of the middle.
  core: vec3f, dim: f32,
  /// Tubes instead of a diffuser: how many across u and v (0: they run along it), how much of each cell shines, and 1; see `woven`.
  weave: vec4f,
}
/// After those of the studio comes a panel under the roof that serves the cabin alone, see `cabin`; then the two
/// lamps in the roof console, see `lamp_pool`.
const LIGHTS = 11u;
const STUDIO_LIGHTS = 8u;
/// Hidden lamps of the wheels after the others in `Frame.lights`: two before each, then the same behind it, for the side that
/// looks into the car; see `lamp_for`.
const WHEEL_LAMPS = 16u;
const CABIN_LAMPS = 9u;

struct Frame {
  view_projection: mat4x4f,
  mirror_view_projection: mat4x4f,
  /// Camera basis; `right` and `up` are scaled by tan(fov/2), so ndc maps straight to a ray.
  eye: vec3f, pixel_angle: f32,
  right: vec3f, time: f32,
  up: vec3f,
  /// How far the casings of engine and gearbox have turned to glass, 0 .. 1.
  inside: f32,
  forward: vec3f, exposure: f32,
  resolution: vec2f, 
  /// Path tracer: the sample being taken; real time: the number of the frame.
  sample_index: u32, aov: u32,
  floor_kind: u32,
  /// Bits 0..5 the paint on the car, 6 bits more for each front of new paint (its number + 1, or 0), bit 24: no
  /// fronts, all of the body at once.
  paint: u32, accumulated: u32,
  /// The lamps in the cabin, 0 off .. 1 on.
  cabin_light: f32,
  rpm: f32, gear: f32, speed: f32,
  /// How hot the walls of the exhaust are, K: in sixteenths the hottest place of the pipes at the head (lower half) and where
  /// three of them merge; then catalysts and the pipe behind. See `exhaust_kelvin`.
  exhaust: u32, exhaust_behind: f32,
  drive_mode: f32,
  /// What the dash shows: where the oil stands on its scale, 0 .. 1, and twice the lamp (`LAMP` in cooling.ts).
  heat: f32,
  /// Bit 0: there is nothing for rays to hit. Bit 1: some parts are half there. Bit 2: the lists of
  /// surfaces have room for that.
  tlas_flags: u32,
  lights: array<Light, LIGHTS + WHEEL_LAMPS>,
  /// Shift of the real-time picture in pixels, already part of the matrices and the camera basis.
  jitter: vec2f,
  /// Low beams, 0 off .. 1 on.
  headlights: f32,
  /// Levels of the flames at both tailpipes, two unorm16.
  flames: u32,
  /// Dust and wipe marks, 0 none .. 1 as in the photograph of a dusty lamp; see `dust_on_cover`.
  dust: f32,
  /// How far each front of new paint has come, 0..1; see `paint_way`.
  front_0: f32, front_1: f32, front_2: f32,
  /// What the picture may cost, see picture/levels.ts.
  q_shadows: u32, q_reflections: u32, q_surfaces: u32,
  /// How far the lamps of the hall have turned up for the car without its body, 0 .. 1.
  bare: f32,
  /// What the setup of the lamps changes besides them; `LightSetup` in gpu/lights.ts explains each.
  share: Shares,
  /// How fast the real-time picture moves: 0 at rest, creeping or path traced .. 1 from 0.4 pixels a frame on.
  @align(16) pace: f32,
  /// The same for what the eye can read while it moves slowly: 0 up to 2 pixels a frame .. 1 from 10 on.
  swift: f32,
  /// How far the walls beside the car are lit, left and right, for what goes with them; see `Shares.over`.
  walls: vec2f,
  /// How much of each lamp of the hall the bronze of the wheels gets (first two), and the tyres.
  rims: array<vec4f, 4>,
  /// Shares of the four seats, see dissolve.wgsl. Together 1.
  seats: vec4f,
}
/// `over`: how far the lamp over the car is lit, 0 .. 1 as the picture is meant to be (`ViewSettings.hall`). The light of the
/// room itself, which no lamp stands for, goes with it.
/// `discs` fills it up to 32 bytes, which browsers without `uniform_buffer_standard_layout` ask for: how hot the brake discs are,
/// front in the lower half and rear, 15 bits each in sixteenths of a kelvin, and in the topmost bit whether somebody brakes.
struct Shares { flank: f32, edges: f32, panes: f32, bay: f32, wheels: f32, dash: f32, over: f32, discs: u32 }

struct Vertex { x: f32, y: f32, z: f32, normal: u32, tangent: u32, u: f32, v: f32, material_part: u32 }
struct Node { min: vec3f, left_first: u32, max: vec3f, count: u32 }
struct WideNode { n0: vec4u, n1: vec4u, n2: vec4u, n3: vec4u, n4: vec4u }
/// `kind`: bit 0 for glass, and from bit 4 on its role and the piece of the body it leaves with (`marksOf` in gpu/join.ts).
/// The three corners on one grid for the whole car, from -`TRIANGLE_REACH` on with `TRIANGLE_STEPS` to a metre (4 um apart,
/// 8 m), 21 bits per axis: x and the lower bits of z in `lower`, y and the upper ones in `upper`. Triangles with a common corner keep it.
struct WideTriangle { lower: vec3u, id: u32, upper: vec3u, kind: u32 }
const TRIANGLE_STEPS = 262144.0;
const TRIANGLE_REACH = 4.0;
struct Instance {
  /// Rows of the current-space -> rest-space transform.
  inverse: mat3x4f,
  /// `roles`: the roles of its triangles, one bit each. `hidden`: marks of the triangles that are not to be met in it.
  root: u32, part: u32, roles: u32, hidden: u32,
}

struct MaterialBase {
  diffuse: vec3f, kind: u32,
  f0: vec3f, coat: f32,
  /// Roughness squared, along and across the vertex tangent.
  alpha: vec2f, coat_alpha: f32, bump: f32,
  flake: vec3f, scale: f32,
  absorb: vec3f, sheen: f32,
  emission: vec3f, glass: f32,
  transmit: vec3f, pad: f32,
}
struct LightPoint { position: vec3f, light: u32, radiance_area: vec3f, pad: f32 }

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read> vertices: array<Vertex>;
@group(0) @binding(2) var<storage, read> indices: array<u32>;
/// Compressed 8-wide BVH, five vec4 per node, and its triangles, three vec4 each; see gpu/wide.ts.
@group(0) @binding(3) var<storage, read> wide_nodes: array<WideNode>;
@group(0) @binding(4) var<storage, read> tlas: array<Node>;
@group(0) @binding(5) var<storage, read> instances: array<Instance>;
@group(0) @binding(6) var<storage, read> pose: array<mat4x4f>;
@group(0) @binding(7) var<storage, read> materials: array<MaterialBase>;
@group(0) @binding(8) var<storage, read> light_points: array<LightPoint>;
/// XRAY_ROLE per part.
@group(0) @binding(9) var<storage, read> roles: array<u32>;
@group(0) @binding(10) var<storage, read> wide_triangles: array<WideTriangle>;

const AOV_BEAUTY = 0u;
const AOV_CLAY = 1u;
const AOV_NORMAL = 2u;
const AOV_ALBEDO = 3u;
const AOV_WIREFRAME = 4u;
const AOV_ZEBRA = 5u;

/// Where the glass pass tells the floor how far away a mirrored pane is, 1 is no distance and 0 this many metres. In steps
/// of 6 cm: enough for how far the floor blurs it. Not the other way round: the target would have to be cleared to
/// (1, 1, 1, 0), which left red and blue at 0 in some texels on an RTX 3080 (driver 580.178.04), from the second view on.
const GLASS_FAR = 16.0;
const ROLE_GLASS_SHELL = 0u;
const ROLE_GLASS_CASING = 1u;

/// Somebody brakes: the topmost bit of `Shares.discs`, beside the temperatures.
fn is_braking() -> bool { return (frame.share.discs >> 31u) != 0u; }
/// How much brighter than as tail lamps the light guides burn then.
const BRAKING = 11.0;
/// Head and tail lamps: two parts, because the tail lamps leave the car with the tail.
fn in_lamp(part: u32) -> bool { return part == PART_LAMP_STATIC || part == PART_TAIL_LAMPS; }
fn part_role(part: u32) -> u32 { return roles[part]; }

fn saturate1(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn luminance(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
fn square(x: f32) -> f32 { return x * x; }

fn oct_decode(bits: u32) -> vec3f {
  let e = unpack2x16snorm(bits);
  let v = vec3f(e, 1.0 - abs(e.x) - abs(e.y));
  let t = max(-v.z, 0.0);
  return normalize(vec3f(v.xy - t * select(vec2f(-1.0), vec2f(1.0), v.xy >= vec2f(0.0)), v.z));
}

fn any_tangent(n: vec3f) -> vec3f {
  let s = select(-1.0, 1.0, n.z >= 0.0);
  let a = -1.0 / (s + n.z);
  return vec3f(1.0 + s * n.x * n.x * a, s * n.x * n.y * a, -s * n.x);
}

fn camera_ray(pixel: vec2f) -> vec3f {
  let ndc = pixel / frame.resolution * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
  return normalize(frame.forward + frame.right * ndc.x + frame.up * ndc.y);
}

fn hash_u(x: u32) -> u32 {
  var h = x;
  h = (h ^ (h >> 16u)) * 0x7feb352du;
  h = (h ^ (h >> 15u)) * 0x846ca68bu;
  return h ^ (h >> 16u);
}
fn hash_2(p: vec2i, seed: u32) -> u32 {
  return hash_u((u32(p.x) * 0x9e3779b9u) ^ hash_u(u32(p.y) + seed * 0x51ed270bu));
}
fn unit_float(h: u32) -> f32 { return f32(h >> 8u) * (1.0 / 16777216.0); }
fn hash_unit2(p: vec2i, seed: u32) -> vec2f {
  let h = hash_2(p, seed);
  return vec2f(unit_float(h), unit_float(hash_u(h ^ 0xa5a5a5a5u)));
}
fn hash_3(p: vec3i, seed: u32) -> u32 { return hash_2(p.xy, seed ^ (u32(p.z) * 0x2545f491u)); }

/// Smooth value noise in [-1, 1].
fn noise2(p: vec2f, seed: u32) -> f32 {
  let i = vec2i(floor(p));
  let f = fract(p);
  let w = f * f * (3.0 - 2.0 * f);
  let a = unit_float(hash_2(i, seed));
  let b = unit_float(hash_2(i + vec2i(1, 0), seed));
  let c = unit_float(hash_2(i + vec2i(0, 1), seed));
  let d = unit_float(hash_2(i + vec2i(1, 1), seed));
  return mix(mix(a, b, w.x), mix(c, d, w.x), w.y) * 2.0 - 1.0;
}
fn noise3(p: vec3f, seed: u32) -> f32 {
  let i = vec3i(floor(p));
  let f = fract(p);
  let w = f * f * (3.0 - 2.0 * f);
  let a = vec4f(unit_float(hash_3(i, seed)), unit_float(hash_3(i + vec3i(0, 1, 0), seed)), unit_float(hash_3(i + vec3i(0, 0, 1), seed)), unit_float(hash_3(i + vec3i(0, 1, 1), seed)));
  let b = vec4f(unit_float(hash_3(i + vec3i(1, 0, 0), seed)), unit_float(hash_3(i + vec3i(1, 1, 0), seed)), unit_float(hash_3(i + vec3i(1, 0, 1), seed)), unit_float(hash_3(i + vec3i(1, 1, 1), seed)));
  let x = mix(a, b, w.x);
  let y = mix(x.xz, x.yw, w.y);
  return mix(y.x, y.y, w.z) * 2.0 - 1.0;
}
/// Exact gradient of value noise, scaled to about unit strength: the slope of a bumpy surface.
fn noise_vector(p: vec3f, seed: u32) -> vec3f {
  let i = vec3i(floor(p));
  let f = fract(p);
  let w = f * f * (3.0 - 2.0 * f);
  let dw = 6.0 * f * (1.0 - f);
  // Hash rows of the lattice once instead of eight full hashes.
  let row = vec4u(hash_3(i, seed), hash_3(i + vec3i(0, 1, 0), seed), hash_3(i + vec3i(0, 0, 1), seed), hash_3(i + vec3i(0, 1, 1), seed));
  let a = vec4f(row & vec4u(0xffffu)) / 65535.0;
  let next = vec4u(hash_3(i + vec3i(1, 0, 0), seed), hash_3(i + vec3i(1, 1, 0), seed), hash_3(i + vec3i(1, 0, 1), seed), hash_3(i + vec3i(1, 1, 1), seed));
  let b = vec4f(next & vec4u(0xffffu)) / 65535.0;
  let x = mix(a, b, w.x);
  let gx = b - a;
  let y = mix(x.xz, x.yw, w.y);
  let g = vec3f(mix(mix(gx.x, gx.y, w.y), mix(gx.z, gx.w, w.y), w.z), mix(x.y - x.x, x.w - x.z, w.z), y.y - y.x);
  return g * dw * 1.3;
}

/// Three independent smooth noises in -0.5..0.5. Unlike a gradient they do not vanish on the lattice planes,
/// so a surface that crosses the lattice at a shallow angle shows no contour lines.
fn noise_cloud(p: vec3f, seed: u32) -> vec3f {
  let i = vec3i(floor(p));
  let f = p - floor(p);
  let w = f * f * (3.0 - 2.0 * f);
  var sum = vec3f(0.0);
  for (var k = 0; k < 8; k++) {
    let o = vec3i(k & 1, (k >> 1) & 1, k >> 2);
    let h = hash_3(i + o, seed);
    let c = mix(1.0 - w, w, vec3f(o));
    sum += vec3f(vec3u(h, h >> 10u, h >> 20u) & vec3u(1023u)) * (c.x * c.y * c.z);
  }
  return sum / 1023.0 - 0.5;
}

// ---- Owen-scrambled Sobol (0,2) pairs, padded per dimension (Burley 2020) ----
struct Sampler { seed: u32, index: u32, dimension: u32 }

fn owen(x: u32, seed: u32) -> u32 {
  var v = reverseBits(x);
  v = v ^ (v * 0x3d20adeau);
  v += seed;
  v *= (seed >> 16u) | 1u;
  v ^= v * 0x05526c56u;
  v ^= v * 0x53a22864u;
  return reverseBits(v);
}
fn sampler_new(pixel: vec2u, index: u32) -> Sampler {
  return Sampler(hash_u(pixel.x ^ hash_u(pixel.y ^ 0x5bd1e995u)), index, 0u);
}
fn next2(s: ptr<function, Sampler>) -> vec2f {
  let seed = hash_u((*s).seed ^ ((*s).dimension * 0x9e3779b9u + 0x632be5abu));
  (*s).dimension += 1u;
  let i = owen((*s).index, seed);
  let x = reverseBits(i);
  var y = i ^ (i >> 16u);
  y ^= (y & 0xff00ff00u) >> 8u;
  y ^= (y & 0xf0f0f0f0u) >> 4u;
  y ^= (y & 0xccccccccu) >> 2u;
  y ^= (y & 0xaaaaaaaau) >> 1u;
  y = reverseBits(y);
  return vec2f(unit_float(owen(x, hash_u(seed ^ 1u))), unit_float(owen(y, hash_u(seed ^ 2u))));
}
