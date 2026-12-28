// Puffs of exhaust vapour, drawn at half resolution into the effects layer (premultiplied: light added, and in
// alpha the share of the picture behind that is hidden). Every puff is drawn once in the air and once in the floor.
struct Puff { at: vec3f, radius: f32, along: vec3f, mass: f32, seed: f32, age: f32, roll: f32 }
@group(1) @binding(0) var<storage, read> puffs: array<Puff>;
/// Four tileable clouds.
@group(1) @binding(1) var clouds: texture_2d<f32>;
@group(1) @binding(2) var repeat: sampler;
@group(1) @binding(3) var scene_depth: texture_depth_multisampled_2d;
/// Distance from the floor to what it mirrors, zero where it mirrors nothing.
@group(1) @binding(4) var mirror_distance: texture_2d<f32>;

/// The quad ends where the puff has all but vanished, in radii.
const EDGE = 2.0;
/// Near plane of the reversed, endless depth range; see gpu/math.ts.
const NEAR = 0.02;
/// A tail lamp as one point, and what it sends out.
const TAIL_LAMP = vec3f(0.70, 0.755, -2.12);
const TAIL_POWER = vec3f(1.25, 0.075, 0.03) * 0.16;

/// What the floor mirrors of something seen in it along `d`; 0 where there is no mirror image: above the horizon,
/// or for an eye below the floor.
fn mirror_share(d: vec3f) -> f32 {
  if (frame.eye.y <= 0.0 || d.y >= -1e-3) { return 0.0; }
  let c = 1.0 - saturate1(-d.y);
  return max((0.10 + 0.90 * c * c * c * c * c) * floor_fade(frame.eye - d * (frame.eye.y / d.y)), 1e-4);
}

/// How much of something soft shows at a pixel of the layer: `ahead` along the view axis, `radius` deep.
fn uncovered(position: vec2f, ahead: f32, radius: f32, mirrored: bool) -> f32 {
  let texel = vec2i(position);
  let pixel = min(texel * 2, vec2i(frame.resolution) - 1);
  let depth = NEAR / max(textureLoad(scene_depth, pixel, 0), 1e-7);
  if (!mirrored) { return saturate1((depth - ahead) / radius + 0.6); }
  let ray = camera_ray(vec2f(pixel) + 0.5);
  let t = depth / dot(ray, frame.forward);
  // Only where the floor itself is what the pixel sees, and nothing it mirrors stands before it.
  if (abs(frame.eye.y + ray.y * t) > 0.006) { return 0.0; }
  let blocked = textureLoad(mirror_distance, min(texel, vec2i(textureDimensions(mirror_distance)) - 1), 0).x;
  let beyond = ahead / dot(ray, frame.forward) - t;
  return select(1.0, saturate1((blocked - beyond) / radius + 0.5), blocked > 0.0);
}

struct PuffVertex {
  @builtin(position) position: vec4f,
  @location(0) q: vec2f,
  @location(1) @interpolate(flat) light: vec3f,
  @location(2) @interpolate(flat) tau: f32,
  /// Distance along the view axis, radius, share the floor mirrors (0: in the air).
  @location(3) @interpolate(flat) place: vec3f,
  @location(4) @interpolate(flat) look: vec4f,
}

/// Light that vapour at `p` scatters towards the eye: the studio, and red from the nearest tail lamp.
fn scattered(p: vec3f) -> vec3f {
  let to_eye = normalize(frame.eye - p);
  var sum = vec3f(0.0);
  for (var k = 0u; k < STUDIO_POINTS; k++) {
    let point = light_points[k];
    if (point.light == FLOOR_GLOW) { continue; }
    let to = point.position - p;
    let d2 = dot(to, to);
    let i = to * inverseSqrt(d2);
    // Droplets throw most of the light onwards.
    let onwards = -dot(i, to_eye);
    let phase = 0.84 / pow(1.16 - 0.8 * onwards, 1.5);
    sum += point.radiance_area * (max(-dot(i, light_normal(frame.lights[point.light])), 0.0) * phase * reach(point.light, p) / d2);
  }
  for (var side = -1.0; side < 2.0; side += 2.0) {
    let to = TAIL_LAMP * vec3f(side, 1.0, 1.0) - p;
    sum += TAIL_POWER * select(1.0, BRAKING, is_braking()) / (dot(to, to) + 0.015);
  }
  return sum / (4.0 * PI) + flame_light(p, vec3f(0.0)) * 0.10;
}

@vertex
fn puff_vertex(@builtin(vertex_index) corner: u32, @builtin(instance_index) instance: u32) -> PuffVertex {
  let puff = puffs[instance / 2u];
  let mirrored = (instance & 1u) == 1u;
  let flip = select(vec3f(1.0), vec3f(1.0, -1.0, 1.0), mirrored);
  let center = puff.at * flip;
  let d = normalize(center - frame.eye);
  // The floor's polish is not perfect: the farther above it, the softer.
  let radius = puff.radius * select(1.0, 1.15, mirrored) + select(0.0, 0.05 * puff.at.y, mirrored);
  let flow = puff.along * flip;
  let flat_flow = flow - d * dot(flow, d);
  let length_seen = length(flat_flow);
  let a = select(normalize(cross(d, vec3f(0.0, 1.0, 0.0))), flat_flow / max(length_seen, 1e-6), length_seen > 1e-3);
  let b = cross(a, d);
  let half_length = radius + length_seen;
  let q = (vec2f(f32(corner & 1u), f32((corner >> 1u) & 1u)) * 2.0 - 1.0) * EDGE;
  let p = center + a * q.x * half_length + b * q.y * radius;
  var out: PuffVertex;
  out.position = frame.view_projection * vec4f(p, 1.0);
  out.q = q;
  out.light = scattered(puff.at);
  out.tau = puff.mass / (PI * radius * half_length);
  var share = 0.0;
  if (mirrored) {
    share = mirror_share(d);
    if (share <= 0.0) { out.position = vec4f(0.0, 0.0, 0.0, 1.0); }
  }
  out.place = vec3f(dot(center - frame.eye, frame.forward), radius, share);
  // Every puff cuts its own piece out of the clouds, turned its own way.
  let turn = puff.seed * 6.2832 + puff.roll;
  out.look = vec4f(cos(turn), sin(turn), puff.seed * 7.31, puff.age);
  return out;
}

@fragment
fn puff_light(in: PuffVertex) -> @location(0) vec4f {
  let r2 = dot(in.q, in.q);
  if (r2 >= EDGE * EDGE) { discard; }
  let mirrored = in.place.z > 0.0;
  let shows = uncovered(in.position.xy, in.place.x, in.place.y, mirrored);
  if (shows <= 0.0) { discard; }

  // Wisps: the cloud is pulled along by another one, more as the puff ages, and eats into it from the edge.
  let age = in.look.w;
  let turned = vec2f(in.q.x * in.look.x - in.q.y * in.look.y, in.q.x * in.look.y + in.q.y * in.look.x);
  let at = turned * (0.10 + 0.05 * age) + in.look.zz * vec2f(1.0, 1.7);
  let pull = textureSampleLevel(clouds, repeat, at * 0.7 + vec2f(0.0, age * 0.13), 0.0).zw - 0.5;
  let cloud = textureSampleLevel(clouds, repeat, at + pull * (0.10 + 0.22 * age), 0.0).x * 0.65
    + textureSampleLevel(clouds, repeat, at * 2.3 - pull * 0.16, 0.0).y * 0.35;
  let body = exp(-1.3 * r2) - exp(-1.3 * EDGE * EDGE);
  let wisps = smoothstep(0.30 + 0.20 * age, 0.78, cloud + 0.22 * body);
  let torn = mix(0.35, 1.0, wisps) * (0.25 + 2.2 * wisps);
  let tau = in.tau * body * torn * shows;
  let hidden = 1.0 - exp(-tau);
  // Thicker parts shade themselves a little.
  let light = in.light * (1.12 - 0.35 * wisps * saturate1(in.tau * 2.0));
  return vec4f(light, 1.0) * hidden * select(1.0, in.place.z, mirrored);
}
