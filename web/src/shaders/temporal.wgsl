// Blends every real-time frame with the ones before it. While nothing moves the frames, each shifted by a
// fraction of a pixel and with its own rays, simply average to a clean picture. In motion the old picture
// follows the exact movement of every part, and what no longer fits its surroundings is cut back to them.
@group(1) @binding(0) var ids: texture_multisampled_2d<u32>;
@group(1) @binding(1) var depth: texture_depth_multisampled_2d;
@group(1) @binding(2) var opaque: texture_2d<f32>;
@group(1) @binding(3) var glass_added: texture_2d<f32>;
@group(1) @binding(4) var glass_passed: texture_2d<f32>;
@group(1) @binding(5) var mirror_distance: texture_2d<f32>;
/// The picture so far in display-like units; alpha adds up what its frames count.
@group(1) @binding(6) var history: texture_2d<f32>;
@group(1) @binding(7) var linear_clamp: sampler;
@group(1) @binding(8) var out_history: texture_storage_2d<rgba16float, write>;
@group(1) @binding(9) var out_color: texture_storage_2d<rgba16float, write>;
struct Past {
  view_projection: mat4x4f,
  /// Frames since anything last moved; zero in motion.
  still: f32,
  /// Zero when the old picture shows something else altogether, 2 while parts of the body are half there.
  valid: f32,
  /// Frames to remember while the car only trembles and the eye rests. Else zero.
  calm: f32,
  /// The same for what the floor shows, which must not smear turning wheels.
  floor_calm: f32,
  /// Takes a point on the body to where it was.
  body: mat4x4f,
  /// How bright the low beams were.
  headlights: f32,
  /// Right after the path tracer: how much of its picture stays although this renderer would draw it differently.
  traced: f32,
  /// The stretch along the car (z) that is not calm: a door or a lid moves there, or the light in the cabin changes.
  opens_from: f32,
  opens_to: f32,
  /// Where the eye was.
  eye: vec3f,
  /// Where the texels of `shadow_history` looked, in pixels from the corner of their 2x2.
  looked: vec2f,
}
@group(1) @binding(10) var<uniform> past: Past;
@group(1) @binding(11) var<storage, read> past_pose: array<mat4x4f>;
/// How far behind mirror glass its image seems to lie, at half resolution; zero elsewhere.
@group(1) @binding(12) var image_distance: texture_2d<f32>;
/// The part of the history that comes from faces narrower than a pixel; alpha counts its frames.
@group(1) @binding(13) var thin_history: texture_2d<f32>;
@group(1) @binding(14) var out_thin: texture_storage_2d<rgba16float, write>;
/// The triangles that the floor mirrors.
@group(1) @binding(15) var mirror_ids: texture_multisampled_2d<u32>;
/// What the last frame left to the shadows (`kept` in shadow_memory.wgsl): alpha is how far each texel saw. One texel where nothing is kept.
@group(1) @binding(16) var shadow_history: texture_2d<f32>;

const SAMPLE_OFFSETS = array<vec2f, 4>(vec2f(0.375, 0.125), vec2f(0.875, 0.375), vec2f(0.125, 0.625), vec2f(0.625, 0.875));
/// Frames a creeping, and a still, picture remembers.
const MOVING = 20.0;
/// The same once it moves by more than `STRIDES` pixels a frame. Every step takes the old picture from between its pixels
/// again: with a longer memory outlines grow fat and then end in stairs, and nothing gets calmer.
const STRIDING = 8.0;
/// Coarse frames need some more to fill the pixels of the screen.
const COARSE_STRIDING = 12.0;
const STRIDES = vec2f(0.1, 0.5);
/// Paint in a quick turn, between so many pixels a frame. The lamps' lines run over the car while the old picture goes
/// with it, and a longer memory makes them dim. When it is slower its flakes would become restless.
const HASTY = 4.0;
const HASTE = vec2f(8.0, 20.0);
/// Behind glass, which moves differently from what one sees through it, where something opens, and under new paint.
const HURRIED = 10.0;
const STILL = 64.0;
/// The same for what stands beside new paint. It goes on counting and is not cut back to its surroundings: that makes
/// wheels and edges blink.
const BESIDE = 12.0;
/// The same for something that fades where it stands, as the cabin does: with a long one the last of it went out in one step.
const VANISHING = 5.0;
/// How many times the spread of its surroundings the old picture may lie away from them.
const CUT = 2.0;
const HURRIED_CUT = 1.25;
/// Frames the light of faces narrower than a pixel is remembered. A frame catches such an edge only here and there, so its
/// surroundings say nothing about it, and it is not cut back to them.
const THIN = 12.0;
/// The same in a quick turn (`HASTE`).
const THIN_HASTY = 5.0;
/// What a frame leaves of it where nothing around shows such light: it has gone elsewhere, and would trail behind.
const THIN_LOST = 0.5;
/// Metres a part may move on the body in one frame and still count as standing.
const STANDS = 1e-4;
/// Something stands before a point when it is nearer by more than this share of the distance.
const BEFORE = 0.02;

/// Compressed brightness: a lamp in one of many samples must not outvote the rest of the edge.
fn compress(c: vec3f) -> vec3f { let x = max(c, vec3f(0.0)) * frame.exposure; return x / (1.0 + max(x.x, max(x.y, x.z))); }
fn expand(c: vec3f) -> vec3f { return c / (max(1.0 - max(c.x, max(c.y, c.z)), 1e-4) * frame.exposure); }

/// This frame alone, had the car and the floor been `less` bright. Alpha: how much it counts; pixels guessed from
/// their neighbours count for less.
fn picture_without(p: vec2i, less: vec3f) -> vec4f {
  let c = textureLoad(opaque, p, 0);
  let counts = select(c.a, 1.0, c.a < 0.0);
  if (textureDimensions(glass_added).x <= 1u) { return vec4f(compress(c.rgb - less), counts); }
  return vec4f(compress((c.rgb - less) * textureLoad(glass_passed, p, 0).rgb + textureLoad(glass_added, p, 0).rgb), counts);
}
/// Several surfaces share the pixel.
fn is_edge(p: vec2i) -> bool { return textureLoad(opaque, p, 0).a < 0.0; }
/// What the narrow faces in it add to `now`, the pixel's picture.
fn thin_light(p: vec2i, now: vec3f) -> vec3f {
  let c = textureLoad(opaque, p, 0);
  if (c.a > -0.002) { return vec3f(0.0); }
  return max(now - picture_without(p, c.rgb * (-0.001 - c.a)).rgb, vec3f(0.0));
}
fn picture(p: vec2i) -> vec4f { return picture_without(p, vec3f(0.0)); }

/// The size of the screen. The frames may be coarser (`frame.resolution`): each is shifted by a fraction of its pixels, so
/// that a pixel of the screen meets samples of its own in one frame or another.
fn screen() -> vec2f { return vec2f(textureDimensions(out_color)); }
/// How fast the share of a coarse sample falls with its distance: in pixels of the screen, and in its own, whichever is
/// slower. Narrower ones show single coarse samples as a grid.
const SAMPLE_REACH = vec2f(2.0, 2.6);
/// The same for frames finer than the screen, whose samples lie close enough for it.
const FINE_REACH = 2.6;
fn sample_reach(finer: f32) -> f32 { return select(min(SAMPLE_REACH.x, SAMPLE_REACH.y / (finer * finer)), FINE_REACH, finer < 1.0); }
/// What a coarse frame knows about the pixel of the screen whose middle is `at`, in pixels of the frame; `less` as in `picture_without`.
fn coarse(at: vec2f, less: vec3f) -> vec4f {
  let limit = vec2i(frame.resolution) - 1;
  let middle = vec2i(floor(at + frame.jitter));
  let finer = screen() / frame.resolution;
  let reach = sample_reach(finer.y);
  var sum = vec4f(0.0);
  var nearest = 0.0;
  for (var k = 0; k < 9; k++) {
    let q = middle + vec2i(k % 3, k / 3) - 1;
    let off = (vec2f(q) + 0.5 - frame.jitter - at) * finer;
    let c = picture_without(clamp(q, vec2i(0), limit), less);
    sum += vec4f(c.rgb * c.a, c.a) * exp(-reach * dot(off, off));
    nearest = max(nearest, exp(-SAMPLE_REACH.x * dot(off, off)) * c.a);
  }
  return vec4f(sum.rgb / max(sum.a, 1e-6), max(nearest, 0.02));
}

fn behind_glass(p: vec2i) -> bool {
  if (textureDimensions(glass_added).x <= 1u) { return false; }
  return any(textureLoad(glass_passed, p, 0).rgb < vec3f(0.999)) || any(textureLoad(glass_added, p, 0).rgb > vec3f(0.0));
}

fn to_screen(clip: vec4f) -> vec2f { return (clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5) * frame.resolution; }

/// Whether something else stood before `old`, or right beside it, in the last frame, and has moved away from it. The old picture there
/// shows that thing or its edge. Cut back to surroundings that held the same edge it has passed, and it would stay on what was uncovered,
/// a copy per frame. Not in a quicker turn than `HASTE`: nobody sees copies there, but meshes would flicker. Nor while parts are half there:
/// their dots come and go. `at`: where the old picture is taken from, `z`: the depth in pixel `p`.
fn was_covered(old: vec3f, at: vec2f, p: vec2i, z: f32) -> bool {
  let size = vec2i(textureDimensions(shadow_history));
  if (size.x <= 1) { return false; }
  let limit = vec2i(frame.resolution) - 1;
  let away = distance(old, past.eye) * (1.0 - BEFORE);
  let middle = vec2i(round((at - past.looked) * 0.5));
  var left = false;
  for (var k = 0; k < 9 && !left; k++) {
    let q = clamp(middle + vec2i(k % 3, k / 3) - 1, vec2i(0), size - 1);
    let far = textureLoad(shadow_history, q, 0).w;
    if (far <= 0.0 || far >= away) { continue; }
    // What still stands on the same side as then has not left, or the pixels beside every edge would never remember anything.
    let there = vec2i(floor(vec2f(p) + vec2f(q * 2) + past.looked - at + frame.jitter));
    left = true;
    for (var i = 0; i < 8; i++) { left = left && textureLoad(depth, clamp(there + vec2i(i & 1, (i >> 1) & 1), vec2i(0), limit), select(i & 3, 3 - (i & 3), i > 3)) * (1.0 - BEFORE) <= z; }
  }
  // Its edge is still among the pixels around: they would be cut back to it again.
  for (var k = 0; k < 9 && left; k++) { left = textureLoad(depth, clamp(p + vec2i(k % 3, k / 3) - 1, vec2i(0), limit), k & 3) * (1.0 - BEFORE) <= z; }
  return left;
}

struct Origin {
  /// How far it was from here, in pixels of the frame.
  moved: vec2f,
  /// Frames to remember if this pixel is calm, else zero.
  calm: f32,
  /// The low beams are fading and this is a headlamp's image in the floor, which nobody can work out in advance.
  lamp: bool,
  /// A flame lights it, for a few frames.
  flash: bool,
  /// Paint, or its image in the floor, that is just getting its new colour.
  passing: bool,
  /// Something else than paint where the new paint is coming: it may mirror the old one or share a pixel with it.
  beside: bool,
  /// It, or something before it, fades where it stands.
  vanishing: bool,
  /// Has to forget quickly.
  hurried: bool,
  /// Paint, or lettering on it.
  painted: bool,
  /// The last picture shows something else there.
  covered: bool,
}

/// Around a projector, metres: what the blur of the floor mixes with its image.
const LAMP_REACH = 0.20;
/// A step of its light, in compressed units, that only the lamp itself makes in one frame.
const LAMP_JUMP = 0.01;
/// Compressed brightness up to which a blended pixel may outshine all pixels around it. Closer to 1 a tiny overshoot
/// of the filter becomes hundreds of times white, and glare spreads that over the whole lamp for one frame.
const OUTSHINE = 0.95;
fn fading() -> bool { return frame.headlights != past.headlights; }
fn near_lamp(p: vec3f) -> bool { return distance(vec3f(abs(p.x), p.yz), HEADLAMP) < LAMP_REACH; }

/// Whether new paint is just coming over a point of the body. `rest` may be a little off, as in the floor's image.
fn painting(rest: vec3f) -> bool {
  if ((frame.paint >> 6u) == 0u) { return false; }
  for (var k = 0u; k < PAINT_FRONTS; k++) {
    // Faces that look up come first, the others later; which way this one looks is not known here.
    if (front_over(k, paint_way(rest, vec3f(0.0, 1.0, 0.0))) > 0.0 && front_over(k, paint_way(rest, vec3f(0.0))) < 1.0) { return true; }
  }
  return false;
}

/// Whether the part of a triangle stands where it stood on the last picture.
fn stands_still(id: vec2u) -> bool {
  let v = indices[((id.x | (id.y << 16u)) - 1u) * 3u];
  let part = vertices[v].material_part >> 16u;
  let rest = vec4f(vertex_position(v), 1.0);
  return distance(past_pose[part] * rest, past.body * (pose[part] * rest)) <= STANDS;
}

/// Whether the floor mirrors something at texel `q` that stands still on the body. While a lid opens elsewhere such a texel
/// keeps its memory: a lamp there is smaller than a texel and met in one frame, missed in the next.
fn mirrors_still(q: vec2i) -> bool {
  for (var k = 0; k < 4; k++) {
    let id = textureLoad(mirror_ids, q, k).xy;
    if (any(id != vec2u(0u)) && !stands_still(id)) { return false; }
  }
  return true;
}

/// Where the surface nearest to the eye around pixel `p` was on the last picture.
fn came_from(p: vec2i) -> Origin {
  let limit = vec2i(frame.resolution) - 1;
  var best = -4.0;
  var at = p;
  var k_best = 0;
  // Something that stands here is half there.
  var vanishing = false;
  for (var k = 0; k < 8; k++) {
    let q = select(p, clamp(p + vec2i(k & 1, (k >> 1) & 1) * 2 - 1, vec2i(0), limit), k >= 4);
    let s = select(k, 3 - (k & 3), k >= 4);
    var z = textureLoad(depth, q, s);
    // Through a panel that is more than half gone one sees what stays, and that is what the old picture has to follow, unless
    // nothing but the dark is behind it.
    if (past.valid > 1.0) {
      let id = textureLoad(ids, q, s).xy;
      if (all(id == vec2u(0u))) { z -= 3.0; } else {
        let part = part_of(id);
        if (seats_of(part) != 15u) { vanishing |= stands_still(id); }
        if (presence_of(part) < 0.5) { z -= 2.0; }
      }
    }
    if (z > best) { best = z; at = q; k_best = s; }
  }
  let seen = vec2f(at) + SAMPLE_OFFSETS[k_best];
  let d = camera_ray(seen);
  let id = textureLoad(ids, at, k_best).xy;
  let packed = id.x | (id.y << 16u);
  var old = vec4f(d, 0.0);
  var calm = past.calm;
  var lamp = false;
  var flash = false;
  var passing = false;
  var beside = false;
  var painted = false;
  var image = false;
  if (packed != 0u) {
    let tri = packed - 1u;
    let hit = hit_triangle(tri, frame.eye, d);
    let part = vertices[indices[tri * 3u]].material_part >> 16u;
    let material = vertices[indices[tri * 3u]].material_part & 0xffffu;
    painted = lacquered(materials[material]);
    // Their picture changes by itself.
    if (material == MAT_TFT_SCREEN || material == MAT_CENTER_SCREEN) { calm = 0.0; }
    if (material == MAT_INCONEL_HEADER && frame.overrun > 0.0) { calm = 0.0; }
    // The reversing lamps or the brake lights have just gone on or out (`Lamps.gear`), with what they shine on around them.
    if (part == PART_TAIL_LAMPS && fract(frame.gear) != 0.0) { calm = 0.0; }
    let rest = vertex_position(indices[tri * 3u]) * (1.0 - hit.u - hit.v) + vertex_position(indices[tri * 3u + 1u]) * hit.u + vertex_position(indices[tri * 3u + 2u]) * hit.v;
    let coming = painting(rest);
    passing = coming && material == MAT_BODY_PAINT;
    // Nor does a pixel that shares its edge with paint keep the old colour.
    for (var k = 0; k < 9 && coming && !passing; k++) {
      let q = textureLoad(ids, clamp(p + vec2i(k % 3, k / 3) - 1, vec2i(0), limit), k & 3).xy;
      let other = q.x | (q.y << 16u);
      passing = other != 0u && (vertices[indices[(other - 1u) * 3u]].material_part & 0xffffu) == MAT_BODY_PAINT;
    }
    beside = coming && !passing;
    old = past_pose[part] * vec4f(rest, 1.0);
    // In a mirror one sees the image, not the glass. The compass in it (`compass`) does belong to the glass.
    let behind = textureLoad(image_distance, at / 2, 0).x;
    let a = vertices[indices[tri * 3u]];
    let b = vertices[indices[tri * 3u + 1u]];
    let c = vertices[indices[tri * 3u + 2u]];
    let uv = vec2f(a.u, a.v) * (1.0 - hit.u - hit.v) + vec2f(b.u, b.v) * hit.u + vec2f(c.u, c.v) * hit.v;
    if (material == MAT_MIRROR_GLASS && behind > 0.0 && any(abs(uv - 20.0) > vec2f(0.0100, 0.0080))) { image = true; old = past.body * vec4f(frame.eye + d * (hit.t + behind), 1.0); }
    flash = flame_reaches(old.z);
  } else if (d.y < -1e-5) {
    // The floor is black: what one sees there is the mirror image below it.
    let near = textureLoad(mirror_distance, at / 2, 0).x;
    old = vec4f(frame.eye + d * (-frame.eye.y / d.y + near), 1.0);
    if (near > 0.0) {
      let flip = vec4f(1.0, -1.0, 1.0, 1.0);
      old = past.body * (old * flip) * flip;
    }
    calm = past.floor_calm;
    passing = near > 0.0 && painting(old.xyz * vec3f(1.0, -1.0, 1.0));
    flash = flame_reaches(min(old.z, frame.eye.z - d.z * frame.eye.y / d.y));
    lamp = fading() && near > 0.0 && near_lamp(old.xyz * vec3f(1.0, -1.0, 1.0));
  }
  // A pane that swings past leaves no trace in `ids`: what lies behind it stands still.
  let glassy = behind_glass(p);
  var opening = past.opens_from < past.opens_to && (glassy || (old.w > 0.0 && old.z > past.opens_from && old.z < past.opens_to));
  if (opening && !glassy && packed == 0u) { opening = !mirrors_still(at / 2); }
  if (opening || vanishing) { calm = 0.0; }
  // `seen` lies `jitter` away from where the surface would be without the shift of this frame.
  let moved = to_screen(past.view_projection * old) - seen + frame.jitter;
  return Origin(moved, select(0.0, calm, dot(moved, moved) < 0.25 && !passing), lamp, flash, passing, beside, vanishing, glassy || opening || passing || vanishing, painted, packed != 0u && !image && past.valid == 1.0 && dot(moved, moved) < HASTE.y * HASTE.y && was_covered(old.xyz, moved + vec2f(p) + 0.5, p, textureLoad(depth, at, k_best)));
}

/// What the low beams add to pixel `p` now that they did not in the last frame. They light the floor and the inside
/// of the headlamps, so that nothing else has to forget what it knows when they are switched.
fn lamp_step(p: vec2i) -> vec3f {
  let step = frame.headlights - past.headlights;
  var change = vec3f(0.0);
  var bare = 0.0;
  for (var k = 0; k < 4; k++) {
    let id = textureLoad(ids, p, k).xy;
    let packed = id.x | (id.y << 16u);
    if (packed == 0u) { bare += 0.25; continue; }
    let tri = packed - 1u;
    let known = vertices[indices[tri * 3u]].material_part;
    if ((known >> 16u) != PART_LAMP_STATIC) { continue; }
    let base = materials[known & 0xffffu];
    if (base.glass > 0.0) { continue; }
    let d = camera_ray(vec2f(p) + SAMPLE_OFFSETS[k]);
    let hit = hit_triangle(tri, frame.eye, d);
    var s: Surface;
    s.part = PART_LAMP_STATIC;
    s.rest = vertex_position(indices[tri * 3u]) * (1.0 - hit.u - hit.v) + vertex_position(indices[tri * 3u + 1u]) * hit.u + vertex_position(indices[tri * 3u + 2u]) * hit.v;
    s.p = (pose[PART_LAMP_STATIC] * vec4f(s.rest, 1.0)).xyz;
    change += 0.25 * headlamp_face(s, base.diffuse + base.f0 * 0.35 + 0.012 * base.coat, true, step);
  }
  let d = camera_ray(vec2f(p) + 0.5);
  if (bare > 0.0 && d.y < -1e-5) {
    let t = -frame.eye.y / d.y;
    let q = frame.eye + d * t;
    if (t > 0.0 && q.z > 2.0 && floor_fade(q) > 0.0) { change += headlamps_on_floor(q, -d, floor_material(q, frame.pixel_angle * t).diffuse, step) * bare; }
  }
  return change;
}

/// Whether this triangle belongs to a part that is more than half gone.
fn part_of(id: vec2u) -> u32 { return vertices[indices[((id.x | (id.y << 16u)) - 1u) * 3u]].material_part >> 16u; }

/// Catmull-Rom filter in five taps: repeated resampling must not wash the picture out.
fn old_at(history: texture_2d<f32>, p: vec2f) -> vec4f {
  let size = screen();
  let base = floor(p - 0.5) + 0.5;
  let f = p - base;
  let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
  let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
  let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
  let w3 = f * f * (-0.5 + 0.5 * f);
  let w12 = w1 + w2;
  let t0 = (base - 1.0) / size;
  let t12 = (base + w2 / w12) / size;
  let t3 = (base + 2.0) / size;
  let a = vec2f(w12.x * w0.y, w0.x * w12.y);
  let b = vec2f(w3.x * w12.y, w12.x * w3.y);
  let c = w12.x * w12.y;
  let sum = textureSampleLevel(history, linear_clamp, vec2f(t12.x, t0.y), 0.0) * a.x + textureSampleLevel(history, linear_clamp, vec2f(t0.x, t12.y), 0.0) * a.y
    + textureSampleLevel(history, linear_clamp, t12, 0.0) * c
    + textureSampleLevel(history, linear_clamp, vec2f(t3.x, t12.y), 0.0) * b.x + textureSampleLevel(history, linear_clamp, vec2f(t12.x, t3.y), 0.0) * b.y;
  return max(sum / (a.x + a.y + b.x + b.y + c), vec4f(0.0));
}

fn ycocg(c: vec3f) -> vec3f { return vec3f(dot(c, vec3f(0.25, 0.5, 0.25)), 0.5 * (c.x - c.z), dot(c, vec3f(-0.25, 0.5, -0.25))); }
fn rgb(c: vec3f) -> vec3f { return vec3f(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z); }

/// The nine pixels of the frame around one of the screen.
struct Around {
  /// As from `coarse`, and what of it is `thin_light`. Only for coarse frames.
  own: vec4f,
  thin: vec3f,
  /// Without `thin_light`, which is remembered by itself: with it, the rest of the old picture was pulled up to it, and it counted twice.
  mean: vec3f,
  squares: vec3f,
  brightest: f32,
  edge: bool,
  /// The brightest thin light.
  hits: vec3f,
}
/// `at` and `middle`: the pixel of the screen, in pixels of the frame, and the one of the frame around it.
fn look_around(at: vec2f, middle: vec2i, scaled: bool) -> Around {
  let limit = vec2i(frame.resolution) - 1;
  let finer = screen() / frame.resolution;
  let reach = sample_reach(finer.y);
  var a: Around;
  a.brightest = OUTSHINE;
  var weights = 0.0;
  var nearest = 0.0;
  for (var k = 0; k < 9; k++) {
    let from_middle = middle + vec2i(k % 3, k / 3) - 1;
    let q = clamp(from_middle, vec2i(0), limit);
    let near = picture(q);
    var thin = vec3f(0.0);
    if (is_edge(q)) {
      a.edge = true;
      thin = thin_light(q, near.rgb);
      a.hits = max(a.hits, thin);
    }
    a.brightest = max(a.brightest, max(near.x, max(near.y, near.z)));
    let c = ycocg(near.rgb - thin);
    if (scaled) {
      let off = vec2f(from_middle) + 0.5 - frame.jitter - at;
      let far = dot(off, off);
      let on_screen = far * finer.y * finer.y;
      let counts = exp(-reach * on_screen) * near.a;
      a.own += vec4f(near.rgb * counts, counts);
      a.thin += thin * counts;
      nearest = max(nearest, exp(-SAMPLE_REACH.x * on_screen) * near.a);
      // Around the pixel of the screen, or all that lie in one coarse pixel would be cut back alike.
      let w = exp(-0.6 * far);
      a.mean += c * w;
      a.squares += c * c * w;
      weights += w;
    } else {
      a.mean += c / 9.0;
      a.squares += c * c / 9.0;
    }
  }
  if (scaled) {
    a.mean /= weights;
    a.squares /= weights;
    let sum = max(a.own.a, 1e-6);
    a.own = vec4f(a.own.rgb / sum, max(nearest, 0.02));
    a.thin /= sum;
  }
  return a;
}

@compute @workgroup_size(8, 8)
fn blend_frames(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(out_color))) { return; }
  let scaled = any(screen() != frame.resolution);
  let at = (vec2f(id.xy) + 0.5) * (frame.resolution / screen());
  // The pixel of the frame, and that of the screen.
  let middle = select(vec2i(id.xy), vec2i(floor(at + frame.jitter)), scaled);
  let p = clamp(middle, vec2i(0), vec2i(frame.resolution) - 1);
  let here = vec2i(id.xy);
  var own: vec4f;
  var around: Around;
  let moves = past.valid > 0.0 && past.still <= 0.0;
  if (scaled || moves) { around = look_around(at, middle, scaled); }
  if (scaled) { own = around.own; } else { own = picture(p); }
  let now = own.rgb;
  var result = own;
  var kept = vec4f(-1.0);
  var thin = vec4f(0.0);
  if (scaled) { thin = vec4f(around.thin, 1.0); } else { thin = vec4f(thin_light(p, now), 1.0); }
  if (past.valid > 0.0 && past.still > 0.0) {
    let old = textureLoad(history, here, 0);
    // The last moving picture must soon stop counting, unless it was a calm one.
    let frames = min(old.a, select(STILL, 2.0, past.still == 1.0 && old.a <= MOVING)) + own.a;
    result = vec4f(mix(old.rgb, now, own.a / frames), frames);
    thin = vec4f(mix(textureLoad(thin_history, here, 0).rgb, thin.rgb, own.a / frames), THIN);
  } else if (past.valid > 0.0) {
    let origin = came_from(p);
    let from_here = vec2f(here) + 0.5 + origin.moved * (screen() / frame.resolution);
    if (origin.covered) {
      // Nothing nearer is among the pixels around (`was_covered`), so that their mean stands in for the memory that begins here.
      result = vec4f(mix(rgb(around.mean), now - thin.rgb, 0.5) + thin.rgb, own.a);
    } else if (all(from_here > vec2f(0.0)) && all(from_here < screen())) {
      let mean = around.mean;
      let reach = select(CUT, HURRIED_CUT, origin.hurried) * sqrt(max(around.squares - mean * mean, vec3f(0.0))) + 1e-4;
      var old = old_at(history, from_here);
      var thin_old = vec4f(0.0);
      if (around.edge) { thin_old = old_at(thin_history, from_here); }
      let hasty = smoothstep(HASTE.x, HASTE.y, length(origin.moved));
      // An average is never brighter than the brightest hit it was made of.
      thin_old = vec4f(min(min(thin_old.rgb, old.rgb), max(around.hits, thin_old.rgb * THIN_LOST)), thin_old.a);
      var lamp = origin.lamp;
      if (fading()) {
        // Taken off this frame rather than put on the old picture: the average of compressed light is no sum.
        let step = lamp_step(p);
        var unlit: vec3f;
        if (scaled) { unlit = coarse(at, step).rgb; } else { unlit = picture_without(p, step).rgb; }
        let brighter = now - unlit;
        old = vec4f(max(old.rgb + brighter, vec3f(0.0)), old.a);
        // The edge of the lamp's bright face falls differently into every frame.
        lamp = lamp || any(abs(brighter) > vec3f(LAMP_JUMP));
      }
      let c = ycocg(old.rgb - thin_old.rgb) - mean;
      let over = max(max(abs(c.x) / reach.x, abs(c.y) / reach.y), max(abs(c.z) / reach.z, 1.0));
      // Alpha goes on counting while a pixel is calm, and once it has been for a while the old picture is
      // trusted as it is: single wires and grains are not cut back to what this frame happened to catch. What
      // something moving has just uncovered starts to count anew, so that nothing of it stays behind.
      let calm = origin.calm > 0.0 && !lamp && !origin.flash;
      let moving = select(select(MOVING, HURRIED, origin.hurried), VANISHING, origin.vanishing);
      let pace = length(origin.moved);
      let striding = mix(STRIDING, HASTY, select(0.0, hasty, origin.painted));
      let remembered = min(moving, mix(MOVING, select(striding, max(striding, COARSE_STRIDING), scaled), smoothstep(STRIDES.x, STRIDES.y, pace)));
      let count = min(old.a + own.a, select(remembered, STILL, calm));
      // Only where the picture hardly moves: elsewhere nobody sees the change, but a trail of the old one.
      let leaving = select(past.traced, 0.0, origin.passing) * (1.0 - smoothstep(1.5, 6.0, distance(from_here, vec2f(here) + 0.5)));
      let trusted = max(select(0.0, smoothstep(moving + 1.0, 2.0 * moving, count), calm), leaving);
      let frames = min(select(min(count, max(origin.calm, remembered)), remembered, lamp), select(STILL, BESIDE, origin.beside));
      let thin_share = select(1.0, own.a, scaled);
      // Where the last frames caught no narrow face they saw no such light: they count, or the first that does shows it in full.
      let thin_count = min(max(thin_old.a, old.a) + thin_share, mix(THIN, THIN_HASTY, hasty));
      let thin_now = thin.rgb;
      thin = vec4f(mix(thin_old.rgb, thin_now, min(thin_share / thin_count, 1.0)), select(0.0, thin_count, around.edge));
      result = vec4f(mix(rgb(mean + c * mix(1.0 / over, 1.0, trusted)), now - thin_now, own.a / frames) + thin.rgb, count);
      result = vec4f(result.rgb * min(1.0, around.brightest / max(result.x, max(result.y, max(result.z, 1e-4)))), result.a);
      // Once the lamp has its new brightness, or the paint its new colour, what it was on the way there counts for little.
      if (lamp || origin.passing) { result.a = min(count, 4.0); }
      // A flash is over before a long memory has noticed it: it is shown, but not remembered.
      if (origin.flash && origin.calm > 0.0) { kept = old; }
    }
  }
  textureStore(out_history, id.xy, select(result, kept, kept.a >= 0.0));
  textureStore(out_thin, id.xy, thin);
  textureStore(out_color, id.xy, vec4f(expand(max(result.rgb, vec3f(0.0))), 1.0));
}
