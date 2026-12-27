// What a camera makes of the low beams, drawn at half resolution into the effects layer: the faint beams in the air,
// a glow around each lamp and around its image in the floor, and the ghosts of the lens. The two lamps in the roof of
// the cabin get the same, much smaller.

/// Light of one lamp that gets to the eye: 0 and 1 are the low beams, 2 and 3 their images in the floor, 4 and 5 the
/// lamps in the cabin's roof. `found` by the
/// last rays, `shown` follows it from frame to frame so nothing pops at an edge.
struct Seen { found: f32, shown: f32 }
const LAMPS = 6u;

/// Middle of a lamp's face, just before the front glass of the projector, or of its mirror image.
fn lamp_face(lamp: u32) -> vec3f {
  let face = (HEADLAMP + HEADLAMP_LOOK * 0.017) * vec3f(select(1.0, -1.0, (lamp & 1u) == 1u), 1.0, 1.0);
  return (pose[PART_LAMP_STATIC] * vec4f(face, 1.0)).xyz * select(vec3f(1.0), vec3f(1.0, -1.0, 1.0), lamp >= 2u);
}

// ---------------------------------------------------------------- is the lamp in sight

/// Rays per lamp and image, each its own thread: one after the other they took over a millisecond.
const SIGHT_RAYS = 16u;
@group(1) @binding(0) var<storage, read_write> sight: array<Seen, LAMPS>;
var<workgroup> arrived: array<f32, 64>;

/// Middle of a lens in the cabin's roof.
fn cabin_lamp(lamp: u32) -> vec3f {
  return (pose[PART_INTERIOR_STATIC] * vec4f(LAMP_LENS * vec3f(select(1.0, -1.0, lamp == 5u), 1.0, 1.0), 1.0)).xyz;
}

/// Share of the light that gets from a point on the lamp's face to the eye, over the floor for the mirror images.
fn arriving(face: vec3f, eye: vec3f, mirrored: bool) -> f32 {
  let to = eye - face;
  let far = length(to);
  let d = to / far;
  let first = select(far, face.y / max(-d.y, 1e-4), mirrored);
  if (trace(face, d, first - 1e-3, true).triangle != MISS) { return 0.0; }
  let passed = luminance(pass_through);
  if (!mirrored) { return passed; }
  let q = face + d * first;
  if (trace(q + vec3f(0.0, 1e-3, 0.0), d * vec3f(1.0, -1.0, 1.0), far - first, true).triangle != MISS) { return 0.0; }
  let c = 1.0 - saturate1(-d.y);
  return passed * luminance(pass_through) * (0.04 + 0.96 * c * c * c * c * c) * square(floor_fade(q));
}

/// How much of the lamps' faces the eye sees. Even a handful of rays takes as long as the longest of them, up to a
/// millisecond, so gpu/effects.ts sends them only every few frames.
@compute @workgroup_size(64)
fn look_for_lamps(@builtin(local_invocation_index) id: u32, @builtin(workgroup_id) group: vec3u) {
  // The first group looks for the low beams and their images, the second for the lamps in the cabin.
  let lamp = id / SIGHT_RAYS + 4u * group.x;
  let k = f32(id % SIGHT_RAYS);
  let side = select(1.0, -1.0, (lamp & 1u) == 1u);
  let mirrored = lamp == 2u || lamp == 3u;
  let flip = select(vec3f(1.0), vec3f(1.0, -1.0, 1.0), mirrored);
  let m = pose[PART_LAMP_STATIC];
  let look = HEADLAMP_LOOK * vec3f(side, 1.0, 1.0);
  let middle = HEADLAMP * vec3f(side, 1.0, 1.0) + look * 0.017;
  let r = sqrt((k + 0.5) / f32(SIGHT_RAYS));
  let phi = k * 2.39996323;
  var eye = frame.eye;
  var beam = 0.0;
  var face: vec3f;
  if (lamp >= 4u) {
    // The dish is deep: from the side little of it shows, from above the console nothing.
    let center = cabin_lamp(lamp);
    if (lamp < LAMPS && frame.cabin_light > 0.0) { beam = smoothstep(0.02, 0.60, dot(normalize(eye - center), LAMP_LENS_LOOK)); }
    let right = vec3f(1.0, 0.0, 0.0);
    // The rays start before the lens.
    face = center + LAMP_LENS_LOOK * 0.005 + (right * cos(phi) + cross(LAMP_LENS_LOOK, right) * sin(phi)) * (r * CABIN_LAMP_RADIUS);
  } else {
    eye *= flip;
    if (frame.headlights > 0.0) { beam = low_beam(headlamp_local(normalize(eye - lamp_face(lamp) * flip))); }
    let right = normalize(cross(vec3f(0.0, 1.0, 0.0), look));
    face = (m * vec4f(middle + (right * cos(phi) + cross(look, right) * sin(phi)) * (r * HEADLAMP_RADIUS * 0.95), 1.0)).xyz;
  }
  var light = 0.0;
  if (frame.eye.y > 0.0 && beam > 0.0) { light = arriving(face, eye, mirrored); }
  arrived[id] = light;
  workgroupBarrier();
  if (id % SIGHT_RAYS == 0u && lamp < LAMPS) {
    var sum = 0.0;
    for (var i = 0u; i < SIGHT_RAYS; i++) { sum += arrived[id + i]; }
    sight[lamp].found = sum * beam / f32(SIGHT_RAYS);
  }
}

@compute @workgroup_size(LAMPS)
fn follow_lamps(@builtin(local_invocation_index) lamp: u32) {
  let shown = mix(sight[lamp].shown, sight[lamp].found, 0.30);
  sight[lamp].shown = select(shown, 0.0, shown < 1e-7);
}

// ---------------------------------------------------------------- beams in the air

@group(1) @binding(1) var<storage, read> lamps: array<Seen, LAMPS>;
@group(1) @binding(2) var scene_depth: texture_depth_multisampled_2d;

@vertex
fn air_vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@fragment
fn air_light(@builtin(position) position: vec4f) -> @location(0) vec4f {
  let pixel = min(vec2i(position.xy) * 2, vec2i(frame.resolution) - 1);
  let d = camera_ray(vec2f(pixel) + 0.5);
  // Near plane of the reversed, endless depth range; see gpu/math.ts.
  let depth = 0.02 / max(textureLoad(scene_depth, pixel, 0), 1e-7);
  let turn = fract(52.9829189 * fract(dot(floor(position.xy), vec2f(0.06711056, 0.00583715))));
  return vec4f(beams_in_air(frame.eye, d, depth / dot(d, frame.forward), turn), 0.0);
}

// ---------------------------------------------------------------- glow and ghosts

/// Ghosts per lamp: place on the line through the middle of the picture, and radius in half picture heights.
const GHOST_PLACES = array<vec2f, 4>(vec2f(-0.34, 0.060), vec2f(-0.72, 0.124), vec2f(0.42, 0.032), vec2f(-1.18, 0.210));
const GHOST_COLORS = array<vec3f, 4>(vec3f(0.35, 0.80, 0.70), vec3f(0.45, 0.55, 0.95), vec3f(0.90, 0.70, 0.45), vec3f(0.40, 0.75, 0.60));

struct Flare {
  @builtin(position) position: vec4f,
  @location(0) q: vec2f,
  @location(1) @interpolate(flat) light: vec3f,
  /// Radius of the lamp's face within the quad; below zero for a ghost.
  @location(2) @interpolate(flat) core: f32,
  /// Strength of the fine rays round a lamp of the cabin; below zero for the low beams.
  @location(3) @interpolate(flat) star: f32,
  /// How deep in the picture the lamp of the cabin lies.
  @location(4) @interpolate(flat) deep: f32,
  /// Its place in the picture, -1 to 1: a ghost goes with the lamp it comes from.
  @location(5) @interpolate(flat) place: vec2f,
}

const CABIN_LAMP_RADIUS = 0.0150;
/// The lamps in the roof: their glow, the fine rays in it, and one pale ghost each across the middle of the picture.
const CABIN_GLOW = 0.20;
const CABIN_STAR = 0.10;
const CABIN_GHOST = 0.0030;
fn cabin_flare(lamp: u32, ghost: bool, q: vec2f) -> Flare {
  var out: Flare;
  out.position = vec4f(0.0, 0.0, 0.0, 1.0);
  let clip = frame.view_projection * vec4f(cabin_lamp(lamp), 1.0);
  let answer = sqrt(lamps[lamp].shown);
  if (answer <= 0.0 || clip.w < 0.05) { return out; }
  let place = clip.xy / clip.w;
  let face = CABIN_LAMP_RADIUS / (clip.w * length(frame.up));
  var at = place;
  var radius = face * 4.5 + 0.10 * answer;
  out.light = vec3f(0.90, 1.0, 1.10) * (CABIN_GLOW * answer * frame.cabin_light);
  out.core = face * 0.55 / radius;
  out.star = CABIN_STAR;
  out.deep = clip.w;
  out.place = place;
  if (ghost) {
    at *= -0.45;
    radius = 0.075;
    out.light = vec3f(0.75, 0.95, 1.05) * (CABIN_GHOST * answer * frame.cabin_light * (1.0 - smoothstep(0.75, 1.25, length(place))));
    out.core = -1.0;
  }
  out.position = vec4f(at + q * vec2f(frame.resolution.y / frame.resolution.x, 1.0) * radius, 0.0, 1.0);
  out.q = q;
  return out;
}

/// Instances 0..3 are the glows, then four ghosts for each low beam; 12 and 13 glow in the cabin, 14 and 15 are their ghosts.
@vertex
fn flare_vertex(@builtin(vertex_index) corner: u32, @builtin(instance_index) instance: u32) -> Flare {
  let q = vec2f(f32(corner & 1u), f32((corner >> 1u) & 1u)) * 2.0 - 1.0;
  if (instance >= 12u) { return cabin_flare(4u + (instance & 1u), instance >= 14u, q); }
  let ghost = instance >= 4u;
  let lamp = select(instance, (instance - 4u) >> 2u, ghost);
  let strength = lamps[lamp].shown;
  let clip = frame.view_projection * vec4f(lamp_face(lamp), 1.0);
  var out: Flare;
  out.star = -1.0;
  out.position = vec4f(0.0, 0.0, 0.0, 1.0);
  if (strength <= 0.0 || clip.w < 0.05) { return out; }
  // Eyes and film answer far less than in proportion.
  let answer = pow(strength, 0.45);
  let place = clip.xy / clip.w;
  var at = place;
  var radius: f32;
  if (ghost) {
    let k = (instance - 4u) & 3u;
    at *= GHOST_PLACES[k].x;
    radius = GHOST_PLACES[k].y;
    // Away from the middle the barrel of the lens cuts them off.
    out.light = GHOST_COLORS[k] * (0.022 * frame.headlights * answer * answer * (1.0 - smoothstep(0.75, 1.25, length(place))));
    out.core = -1.0;
  } else {
    let face = HEADLAMP_RADIUS / (clip.w * length(frame.up));
    radius = 0.05 + 0.26 * answer + face * 1.6;
    out.light = HEADLAMP_COLOR * ((0.05 + 0.60 * answer) * min(answer * 6.0, 1.0) * frame.headlights);
    out.core = face / radius;
  }
  out.position = vec4f(at + q * vec2f(frame.resolution.y / frame.resolution.x, 1.0) * radius, 0.0, 1.0);
  out.q = q;
  return out;
}

/// How much of the glow round a lamp of the cabin lies on what is before it, a headrest or the wheel: none, with a soft
/// edge. What surrounds the lamp, up to a hand's breadth nearer, keeps it.
fn behind_solid(position: vec2f, deep: f32) -> f32 {
  // The depth may be coarser than the picture, or a single empty texel where there is none.
  let size = vec2f(textureDimensions(scene_depth));
  var open = 0.0;
  for (var k = 0; k < 12; k++) {
    let phi = f32(k) * 2.39996323;
    let at = position * 2.0 + vec2f(cos(phi), sin(phi)) * (sqrt((f32(k) + 0.5) / 12.0) * 0.022 * frame.resolution.y);
    let there = 0.02 / max(textureLoad(scene_depth, vec2i(clamp(at / frame.resolution, vec2f(0.0), vec2f(0.9999)) * size), 0), 1e-7);
    open += smoothstep(deep - 0.30, deep - 0.12, there);
  }
  return open / 12.0;
}

@fragment
fn flare_light(in: Flare) -> @location(0) vec4f {
  let r = length(in.q);
  if (r >= 1.0) { discard; }
  if (in.core < 0.0 && in.star >= 0.0) {
    // Of a lamp outside the picture only the rays of `look_for_lamps` know whether it is hidden.
    var open = 1.0;
    if (all(abs(in.place) < vec2f(1.0))) { open = behind_solid((in.place * vec2f(0.5, -0.5) + 0.5) * frame.resolution * 0.5, in.deep); }
    return vec4f(in.light * (open * smoothstep(1.0, 0.86, r) * (0.55 + 0.45 * r * r)), 0.0);
  }
  if (in.core < 0.0) { return vec4f(in.light * (smoothstep(1.0, 0.86, r) * (0.55 + 0.45 * r * r)), 0.0); }
  let ending = square(1.0 - r);
  let x = r / max(in.core * 1.2, 0.03);
  if (in.star >= 0.0) {
    // Fine rays of unequal length, as on the photographs of the lit lamps.
    let a = atan2(in.q.y, in.q.x);
    let long = 0.5 + 0.3 * sin(3.0 * a + 1.0) + 0.2 * sin(5.0 * a + 4.0);
    let fine = pow(abs(cos(8.0 * a + 0.35 + 0.6 * sin(2.0 * a))), 14.0) * long / (1.0 + 0.5 * x);
    return vec4f(in.light * ((0.75 / (1.0 + x * x) + 0.045 + in.star * fine) * ending * behind_solid(in.position.xy, in.deep)), 0.0);
  }
  // A tight aureole, a wide veil, and the merest rays of the diaphragm.
  let rays = pow(abs(cos(atan2(in.q.y, in.q.x) * 3.5 + 0.35)), 24.0) * 0.10 / (1.0 + x * 0.8);
  return vec4f(in.light * ((0.55 / (1.0 + x * x) + 0.05 + rays) * ending), 0.0);
}
