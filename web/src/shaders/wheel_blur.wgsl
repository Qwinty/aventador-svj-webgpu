// Turning wheels as an open shutter sees them, laid into the picture after its frames have been blended: nothing of it gets into
// their history. Every point of a wheel runs on a circle about the axle, so a pixel gathers along the circle through it, in two
// rounds: a short one, then a wide one over the results of the first. What turns is told from what stands by its place alone: nothing
// that stands reaches into the ring that the spokes sweep. Lengths in metres, in the axes of the wheel: x along the axle and
// outwards, from the middle of the tyre.
struct View {
  eye: vec3f, a: f32,
  /// Scaled by tan(fov/2), without the shift of the frame.
  right: vec3f, b: f32,
  up: vec3f, c: f32,
  forward: vec3f, d: f32,
}
struct Wheel {
  /// a: the angle over which the spokes are gathered, b: the same for the tyre; radians.
  /// c, d: first pixel of the wheel's box.
  now: View,
  /// a: 1 if the last frame has left something in `behind`. b: the angle for the cap in the middle, which has no pitch.
  /// c: share of this frame in the mean of the spokes over the frames.
  last: View,
  /// The cone on which the spokes are taken to lie, as x at the axle and its rise with the radius; then the one that parts them from
  /// what is behind them.
  face: vec2f, back: vec2f,
  /// Radius up to which there are spokes, radius of the tyre, half its width, x of the disc's outer face.
  size: vec4f,
}
@group(0) @binding(0) var<uniform> wheel: Wheel;
@group(0) @binding(1) var linear_clamp: sampler;
@group(0) @binding(2) var depth: texture_depth_multisampled_2d;
/// First round: the picture. Second round: what the first one made, colour times share, and the share of the pixel that turns; `HIDDEN`
/// where something stands before it.
@group(0) @binding(3) var picture: texture_2d<f32>;
/// What is seen between the spokes, added up over some frames, and how many. First round: of the last frame. Second: of this one.
@group(0) @binding(4) var behind: texture_2d<f32>;
@group(0) @binding(5) var out: texture_storage_2d<rgba16float, write>;
/// Second round: the spokes for the next frame.
@group(0) @binding(6) var out_behind: texture_storage_2d<rgba16float, write>;
/// Second round: the spokes of the frames before, light times share, and the share plus one; 0 where there were none.
@group(0) @binding(7) var spokes: texture_2d<f32>;

const TAPS = 8;
/// So far below zero that a trace of it in a blend of pixels shows.
const HIDDEN = -6e4;
/// Frames in the mean of what is behind.
const REMEMBERED = 8.0;
/// From tap to tap of the second round, as a share of the angle; the first round fills the space between two of them. The outer two on
/// each side count for one and two thirds: the shutter opens and closes softly, or an edge that enters while another leaves would stand
/// there as a ray. Those a whole angle apart, first and seventh, second and eighth, make one together: over one pitch of the spokes
/// the sum is even.
const STEP = 1.0 / 6.0;
/// Points no farther from a circle than this are on it, metres.
const SAME = 0.02;
/// What a spoke hides is taken to be so much farther away.
const BEHIND = 1.02;
/// Radius of the cap with the badge.
const CAP = 0.048;
/// Between the spokes nothing that stands lies farther out than this: there is the inside of the rim.
const WELL = 0.2355;
/// Radius of the brake disc, how thick it is, and the radius of its hat.
const DISC_REACH = 0.2005;
const DISC_THICK = 0.045;
const HAT = 0.127;
/// Of the camera, as in gpu/math.ts.
const NEAR = 0.02;

fn size() -> vec2f { return vec2f(textureDimensions(picture)); }
/// Along the ray through a place of the picture, one metre ahead.
fn ray(at: vec2f) -> vec3f { let q = at / size() * 2.0 - 1.0; return wheel.now.forward + wheel.now.right * q.x - wheel.now.up * q.y; }
fn place(v: View, p: vec3f) -> vec2f {
  let d = p - v.eye;
  let q = vec2f(dot(d, v.right) / dot(v.right, v.right), -dot(d, v.up) / dot(v.up, v.up)) / dot(d, v.forward);
  return (q * 0.5 + 0.5) * size();
}
/// What the frame shows at a place of the picture. The frames may be coarser.
fn seen(at: vec2f, k: i32) -> vec3f {
  let frame = vec2f(textureDimensions(depth));
  let z = textureLoad(depth, vec2i(clamp(at / size() * frame, vec2f(0.0), frame - 1.0)), k);
  return wheel.now.eye + ray(at) * (NEAR / max(z, 1e-6));
}
const NOTHING = 0u;
const SPOKES = 1u;
const TYRE = 2u;
/// And the well of the rim. These lie behind the spokes, seen from outside.
const DISC = 3u;
/// What of the wheel is at a point.
fn turning(p: vec3f) -> u32 {
  let r = length(p.yz);
  if (r > wheel.size.y || abs(p.x) > wheel.size.z) { return NOTHING; }
  if (r > wheel.size.x) { return TYRE; }
  if (p.x > wheel.back.x + wheel.back.y * r) { return SPOKES; }
  let flat = wheel.size.w - p.x;
  return select(NOTHING, DISC, r > WELL || (r < DISC_REACH && flat < DISC_THICK && (flat > 0.0 || r < HAT)));
}

/// Where the ray meets the cone of the spokes, metres ahead; 0 where it does not.
fn on_face(d: vec3f) -> f32 {
  let e = vec3f(wheel.now.eye.x - wheel.face.x, wheel.now.eye.yz);
  let k = vec3f(1.0, vec2f(-wheel.face.y * wheel.face.y));
  let a = dot(d * k, d);
  let b = dot(e * k, d);
  let root = sqrt(max(b * b - a * dot(e * k, e), 0.0));
  let t = vec2f(-b - root, -b + root) / a;
  let first = min(t.x, t.y);
  let t1 = select(max(t.x, t.y), first, first > 0.0 && e.x + d.x * first > 0.0);
  return select(0.0, t1, t1 > 0.0 && e.x + d.x * t1 > 0.0 && length(e.yz + d.yz * t1) < wheel.size.x);
}

/// The point whose circle stands for a pixel, and what turns there: the pixel's own, or the spokes that come by before it.
struct Circle { p: vec3f, what: u32 }
/// The nearest of a pixel's four samples, and how much of the pixel shows the tyre.
struct Pixel { own: vec3f, tyre: f32 }
fn pixel(at: vec2f) -> Pixel {
  var p = Pixel(vec3f(1e9), 0.0);
  for (var k = 0; k < 4; k++) {
    let s = seen(at, k);
    if (distance(s, wheel.now.eye) < distance(p.own, wheel.now.eye)) { p.own = s; }
    p.tyre += select(0.0, 0.25, turning(s) == TYRE);
  }
  return p;
}
fn circle_of(at: vec2f, own: vec3f) -> Circle {
  let what = turning(own);
  if (what == TYRE) { return Circle(own, what); }
  let d = ray(at);
  let t = on_face(d);
  let nearer = dot(own - wheel.now.eye, wheel.now.forward) < t;
  if (t <= 0.0 || (what != SPOKES && nearer)) { return Circle(own, select(NOTHING, DISC, what == DISC)); }
  return Circle(wheel.now.eye + d * t, SPOKES);
}
fn angle_of(circle: Circle) -> f32 {
  if (length(circle.p.yz) < CAP) { return wheel.last.b; }
  return select(wheel.now.b, wheel.now.a, circle.what == SPOKES);
}
fn turned(p: vec3f, angle: f32) -> vec2f {
  let s = sin(angle);
  let c = cos(angle);
  return place(wheel.now, vec3f(p.x, p.y * c - p.z * s, p.y * s + p.z * c));
}
fn tap(k: i32) -> f32 { return f32(k) - 3.5; }
/// Beyond the edge of the picture nobody knows what turns.
fn inside(at: vec2f) -> bool { return all(at > vec2f(0.0)) && all(at < size()); }
/// What the last frame has left at a point beside the axle.
fn before(memory: texture_2d<f32>, p: vec3f) -> vec4f {
  let at = place(wheel.last, p);
  return select(vec4f(0.0), textureSampleLevel(memory, linear_clamp, at / size(), 0.0), wheel.last.a > 0.0 && inside(at));
}

/// The mean over an angle of one circle: light times share, and share of the taps on which it turns; `HIDDEN` if none sees it.
fn along(circle: Circle, angle: f32) -> vec4f {
  var sum = vec4f(0.0);
  var count = 0.0;
  for (var k = 0; k < TAPS; k++) {
    let q = turned(circle.p, tap(k) / 8.0 * angle);
    if (!inside(q)) { continue; }
    let there = seen(q, 0);
    var counts = turning(there) == circle.what;
    let turns = counts && (circle.what == SPOKES || distance(vec2f(length(there.yz), there.x), vec2f(length(circle.p.yz), circle.p.x)) < SAME);
    if (circle.what == SPOKES) { counts = circle_of(q, there).what == SPOKES; } else { counts = turns; }
    if (turns) { sum += vec4f(textureSampleLevel(picture, linear_clamp, q / size(), 0.0).rgb, 1.0); }
    count += select(0.0, 1.0, counts);
  }
  return select(vec4f(0.0, 0.0, 0.0, HIDDEN), sum / count, count > 0.0);
}

@compute @workgroup_size(8, 8)
fn gather(@builtin(global_invocation_id) id: vec3u) {
  let p = id.xy + vec2u(vec2f(wheel.now.c, wheel.now.d));
  let at = vec2f(p) + 0.5;
  if (any(at > size())) { return; }
  let here = pixel(at);
  let own = here.own;
  var circle = circle_of(at, own);
  let what = turning(own);
  // Beside a spoke the pixel holds some of its light.
  var clear = circle.what == SPOKES && what != SPOKES;
  for (var k = 0; k < 4; k++) { clear = clear && turning(seen(at + vec2f(vec2i(k & 1, k >> 1) * 4 - 2), k)) != SPOKES; }
  let face = circle.p;
  let swept = circle.what == SPOKES;
  var light = vec4f(0.0, 0.0, 0.0, HIDDEN);
  var rest = textureLoad(picture, p, 0).rgb;
  // The disc behind the spokes turns too.
  for (var k = 0; k < 2; k++) {
    if (circle.what != NOTHING) {
      // The disc has only this round, and the memory below.
      let c = along(circle, angle_of(circle) * select(1.0, STEP, k == 0));
      if (k == 0) { light = c; } else if (c.a > 0.0) { rest = c.rgb; }
    }
    circle = Circle(own, select(NOTHING, DISC, clear && what == DISC));
  }
  // The outline of the tyre stays as smooth as it was.
  if (circle_of(at, own).what == TYRE && light.a > 0.0) { light = vec4f(mix(textureLoad(picture, p, 0).rgb, light.rgb, here.tyre), 1.0); }
  textureStore(out, p, light);
  if (!swept) { return; }

  // What is behind the spokes stands still beside the axle, or is as round as the disc.
  var known = vec4f(0.0);
  known = before(behind, select(own, wheel.now.eye + (face - wheel.now.eye) * BEHIND, what == SPOKES));
  if (clear) {
    let frames = min(known.a + 1.0, REMEMBERED);
    // The frames' own memory leaves glints of a spoke where it has just been.
    let mean = known.rgb / max(known.a, 1e-3);
    known = vec4f(mix(mean, min(rest, select(mean * 1.5 + 1e-3, rest, known.a < 1.0)), 1.0 / frames), 1.0) * frames;
  }
  textureStore(out_behind, p, known);
}

@compute @workgroup_size(8, 8)
fn lay(@builtin(global_invocation_id) id: vec3u) {
  let p = id.xy + vec2u(vec2f(wheel.now.c, wheel.now.d));
  let at = vec2f(p) + 0.5;
  if (any(at > size())) { return; }
  let here = pixel(at);
  let circle = circle_of(at, here.own);
  if (circle.what == NOTHING) { return; }
  // The outline of the tyre has had its round.
  if (circle.what == TYRE && here.tyre < 1.0) {
    let c = textureLoad(picture, p, 0);
    if (c.a > 0.0) { textureStore(out, p, c); }
    return;
  }
  var sum = vec4f(0.0);
  var count = 0.0;
  var gaps = vec4f(0.0);
  for (var k = 0; k < TAPS; k++) {
    let q = turned(circle.p, tap(k) * STEP * angle_of(circle));
    let c = textureSampleLevel(picture, linear_clamp, q / size(), 0.0);
    let counts = min(3.0, 4.0 - abs(tap(k))) / 3.0;
    if (c.a < 0.0 || !inside(q)) { continue; }
    sum += c * counts;
    count += counts;
    gaps += textureLoad(behind, vec2i(q), 0) * (1.0 - c.a);
  }
  let known = textureLoad(behind, p, 0);
  if (count == 0.0 || sum.a + known.a + gaps.a <= 0.0) { return; }
  sum /= count;
  // A pixel sees one spoke in one place, lit as it is there; an open shutter sees it in all places.
  if (circle.what == SPOKES) {
    let old = before(spokes, circle.p);
    if (old.a >= 1.0) { sum = mix(vec4f(old.rgb, old.a - 1.0), sum, wheel.last.c); }
    textureStore(out_behind, p, vec4f(sum.rgb, sum.a + 1.0));
  }
  // Until it has been seen here: what is between the spokes along the circle.
  let rest = select(gaps, known, known.a > 0.0);
  // Where nothing is ever seen between them, as at the hub, they are whole. With an even disc that has a soft edge.
  var gap = select(0.0, 1.0, rest.a > 0.0);
  if (circle.what == SPOKES && wheel.last.c < 1.0) {
    var near = 0.0;
    for (var k = 0; k < 12; k++) { near += select(0.0, 1.0 / 12.0, textureLoad(behind, vec2i(p) + vec2i(k % 4, k / 4 * 2) * 2 - vec2i(3, 4), 0).a > 0.0); }
    gap *= mix(near, 1.0, wheel.last.c);
  }
  let whole = sum.rgb / max(sum.a, 1e-4);
  textureStore(out, p, vec4f(mix(whole, sum.rgb + rest.rgb / max(rest.a, 1e-4) * (1.0 - sum.a), gap), 1.0));
}
