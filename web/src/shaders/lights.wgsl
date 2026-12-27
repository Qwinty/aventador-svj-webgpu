// Finite softboxes: one emission profile, evaluated exactly by the path tracer and with an analytic
// blur by the rasterizer, so both see the same light.
fn light_normal(l: Light) -> vec3f { return cross(l.axis_u, l.axis_v); }

/// A box with soft faces: every face goes from nothing at the first value to everything at the second.
struct Fence { low0: vec3f, low1: vec3f, high0: vec3f, high1: vec3f }
fn fenced(f: Fence, p: vec3f) -> f32 {
  let s = smoothstep(f.low0, f.low1, p) * (1.0 - smoothstep(f.high0, f.high1, p));
  return s.x * s.y * s.z;
}
/// The cabin panel lights what lies between the seats and the windscreen, nothing outside the car, so the bodywork
/// never sees it, and nothing under the roof, where the mirror would show it as a slab.
const CABIN = Fence(vec3f(-0.78, 0.06, -0.68), vec3f(-0.64, 0.15, -0.54), vec3f(0.64, 0.90, 1.25), vec3f(0.78, 0.96, 1.45));
fn in_cabin_light(p: vec3f) -> bool { return frame.lights[STUDIO_LIGHTS].half_u > 0.0 && all(p > CABIN.low0) && all(p < CABIN.high1); }

/// Middle of the left lens in the roof console, rest pose; see `console` and `lamp` in cockpit/roof.rs. The right one mirrors it.
const LAMP_LENS = vec3f(0.0425, 1.0408, 0.4048);
const LAMP_LENS_LOOK = vec3f(0.0, -0.9942, -0.1074);
/// Each lamp is turned towards the lap of the one who sits on its side.
const LAMP_AIM = vec3f(0.403, -0.758, -0.513);
/// How much of the full pool still falls on the headrests.
const HEADREST = 0.50;
/// Glancing off lacquer or glass a lamp is a spark, not a flood in the camera's lens.
const LAMP_SPARK = 60.0;

/// Whether a point can see the lamps of the cabin at all: all that lies between the two sills, and these too.
fn in_lamp_room(p: vec3f) -> bool {
  return frame.cabin_light > 0.0 && abs(p.x) < 1.0 && p.y > 0.05 && p.y < 1.03 && p.z > -0.75 && p.z < 1.35;
}
/// Share of a lamp's light that goes towards `p`: a wide soft pool on its own seat and a little to all sides.
fn lamp_pool(k: u32, p: vec3f) -> f32 {
  if (!in_lamp_room(p)) { return 0.0; }
  let aim = LAMP_AIM * vec3f(select(1.0, -1.0, k > CABIN_LAMPS), 1.0, 1.0);
  let c = dot(normalize(p - frame.lights[k].center), aim);
  // The headrests stand almost level with the lamps, just outside the pool, and would end in black halfway up.
  let head = smoothstep(0.80, 0.88, p.y) * smoothstep(0.24, 0.29, -p.z) * smoothstep(0.20, 0.25, abs(p.x)) * (1.0 - smoothstep(0.50, 0.55, abs(p.x)));
  // The dish lies deep in the console: ahead of it the inside mirror, almost level with the lamps, gets next to none.
  let hidden = smoothstep(0.44, 0.50, p.z) * smoothstep(0.90, 0.95, p.y);
  // The eye takes a quarter of the light for half of it.
  return square(frame.cabin_light) * (1.0 - 0.85 * hidden) * (0.13 + 0.87 * max(smoothstep(0.70, 0.98, c), HEADREST * head)) * (1.0 - smoothstep(0.94, 1.0, abs(p.x)));
}

/// The engine bay: black castings under a lid need more of the lamps around them than the paint around them.
const BAY = Fence(vec3f(-0.60, 0.20, -2.05), vec3f(-0.46, 0.30, -1.90), vec3f(0.46, 0.80, -0.62), vec3f(0.60, 0.90, -0.50));
/// The driver's end of the dash gets more of the lamp above the left flank, with the lamps that an open door switches on. It faces the
/// door and lies behind the instrument hood, so the panel under the headliner does not reach it.
const DASH_END = Fence(vec3f(0.43, 0.44, 0.52), vec3f(0.53, 0.54, 0.62), vec3f(0.76, 0.80, 0.98), vec3f(0.86, 0.90, 1.08));
/// Door and sill, both sides at once, get less of the walls, or they grow brighter towards the floor and look flat. The
/// foot of the sill keeps a line of light. Above the shoulder, where a raised door goes, everything stays.
const FLANK = Fence(vec3f(0.80, 0.17, -1.0), vec3f(0.88, 0.20, -0.9), vec3f(9.0, 0.36, 0.92), vec3f(10.0, 0.72, 1.02));
const BANK_LEFT = 1u;
const BANK_RIGHT = 2u;

/// Inside an exhaust tip, up to its lip: the vapour that leaves it must not catch this light.
fn tip_liner(p: vec3f) -> f32 {
  return (1.0 - smoothstep(0.0490, 0.0515, distance(vec2f(abs(p.x), p.y), vec2f(0.285, 0.620)))) * smoothstep(2.14, 2.17, -p.z) * (1.0 - smoothstep(2.260, 2.268, -p.z));
}

/// The lamps overhead stay off the instrument hood too, but off nothing else: they light all that lies round it, and a box
/// took them off wheel, pad and the roof's edge as well, a black rectangle from above. So this follows the hood: its round
/// outline where it sinks into the pad, and in height from there up to its crest (`BODY` in cockpit/cluster.rs, `top` in pad.rs).
fn off_hood(p: vec3f) -> f32 {
  // Not its side towards the driver's door, up to the cord: carbon and leather there stood black before the lit screen, cut off along
  // a level line, and the screen seemed to end in the middle.
  let pad = min(0.771 + 0.30 * max(p.z - 0.86, 0.0), 0.822) + 0.10 * smoothstep(0.45, 0.52, p.x);
  let outline = length(vec2f((p.x - 0.391) / mix(0.225, 0.185, smoothstep(0.78, 0.88, p.z)), max(p.z - 0.86, 0.0) / 0.190));
  return 1.0 - 0.92 * (1.0 - smoothstep(1.0, 1.10, outline)) * smoothstep(pad, pad + 0.012, p.y) * (1.0 - smoothstep(0.900, 0.920, p.y)) * smoothstep(0.56, 0.59, p.z);
}

/// What of a wheel is lit now: its bronze, its tyre, or nothing of one. The bronze mirrors long thin tubes as streaks along
/// grooves and edges; the wide dull walls, which disc and caliper live on, lie on it as an even veil. So bronze and tyre have
/// shares of their own of all lamps (`frame.rims`), and hidden lamps that light nothing else.
var<private> on_wheel: u32;
/// How far that spot looks into the car, -1 .. 1.
var<private> looks_in: f32;
const WHEEL_BRONZE = 1u;
const WHEEL_TYRE = 2u;
/// Says what is lit from now on, for `reach` and `lamp_for`. `rim`: whether it belongs to a wheel if it is bronze, which the engine has, too.
fn light_as(material: u32, rim: bool, p: vec3f, n: vec3f) {
  // The bulge of the tyre over the floor does not spin with it, so not by its part.
  let tyre = material == MAT_TIRE_SIDEWALL || material == MAT_TIRE_TREAD || material == MAT_TIRE_LETTERING;
  on_wheel = select(select(0u, WHEEL_TYRE, tyre), WHEEL_BRONZE, rim && material == MAT_WHEEL_BRONZE_SATIN);
  looks_in = -n.x * sign(p.x);
}
/// What the inner side of a wheel gets of its own two lamps once the body is gone: enough to see brake and arms before it.
const WHEEL_INSIDE = 0.6;
/// The lamps beyond the car give the outside of a wheel nothing. In their places in every list stand the two of this wheel:
/// no light point and no turn of a loop more. Without the body one sees the inner sides too: they have the same two, mirrored,
/// so that the tread, half of it lit by each pair, shows no border.
fn lamp_for(k: u32, p: vec3f) -> u32 {
  if (on_wheel == 0u || k < BANK_LEFT || k > WALL_RIGHT || frame.lights[LIGHTS].half_u <= 0.0) { return k; }
  let right = select(0u, 1u, p.x < 0.0);
  if ((k & 1u) != right) { return k; }
  return LIGHTS + ((k - 1u) >> 1u) + 2u * right + select(0u, 4u, p.z < 0.0) + select(0u, 8u, frame.bare > 0.0 && looks_in > 0.03);
}
/// The same for the light point `k`.
fn point_for(k: u32, p: vec3f) -> u32 {
  if (k < STRIPS_FROM || k >= STRIPS_FROM + 16u) { return k; }
  let own = lamp_for(1u + ((k - STRIPS_FROM) >> 2u), p);
  return select(k, LIGHT_POINTS + 4u * (own - LIGHTS) + (k & 3u), own >= LIGHTS);
}
/// `reach` for the hidden lamps.
fn own_reach(k: u32) -> f32 { return select(1.0, frame.lights[k].floor_gain, on_wheel == WHEEL_TYRE) * mix(1.0, WHEEL_INSIDE * frame.bare, smoothstep(0.03, 0.5, looks_in)); }
/// Share of light `k` that arrives at a point. Besides the cabin and the engine bay, black flags over the
/// roof keep each end fill on its own end: mirrored at a glancing angle the far one would turn the roof white.
fn reach(k: u32, p: vec3f) -> f32 {
  if (k >= LIGHTS) { return own_reach(k); }
  if (frame.lights[STUDIO_LIGHTS].half_u <= 0.0) { return 1.0; }
  // The floor has gains of its own.
  if (p.y < 1e-3 && k < STUDIO_LIGHTS) { return 1.0; }
  var own = 1.0;
  if (on_wheel != 0u && k < STUDIO_LIGHTS) { own = frame.rims[(k >> 2u) + select(0u, 2u, on_wheel == WHEEL_TYRE)][k & 3u]; }
  // Both lights that reach into the exhaust tips; asked once, because every pipeline holds several copies of this.
  var tip = 0.0;
  if (k == REAR_FILL || k == FLOOR_GLOW) { tip = tip_liner(p); }
  // Base, gain inside the fence, and the fence.
  var share = vec2f(1.0, 0.0);
  var fence = CABIN;
  var q = p;
  switch k {
    // The banks over the flanks and the walls reach into the bay as well, or its black castings mirror nothing.
    case 0u, BANK_LEFT, BANK_RIGHT, WALL_LEFT, WALL_RIGHT: {
      // Without the body banks and walls burn stronger themselves (`hallFor`): ten times that would burn the engine out.
      share.y = (10.0 - frame.bare * select(8.0, 0.0, k == 0u)) * frame.share.bay;
      fence = BAY;
      // Not where the walls carry the strips for the outline of the tail: ten times those would light up the panel behind the
      // rear brake disc, which then blinks between the spokes.
      if (k >= WALL_LEFT) { share.y *= 1.0 - smoothstep(1.45, 1.60, -p.z); }
      if (k == BANK_LEFT && p.z > 0.0) { share.y = 17.0 * frame.share.dash * square(frame.cabin_light); fence = DASH_END; }
      if (k >= WALL_LEFT && abs(p.x) > 0.7) { share.y = -0.80; fence = FLANK; q = vec3f(abs(p.x), p.y, abs(p.z)); }
    }
    case STUDIO_LIGHTS: {
      // Hardly any of the panel round the instrument hood, whose lacquer would show it through the windscreen as a white arc.
      let side = 1.0 - smoothstep(0.19, 0.24, abs(p.x - 0.37));
      let hood = 1.0 - 0.97 * side * smoothstep(0.765, 0.790, p.y) * smoothstep(0.49, 0.52, p.z) * (1.0 - smoothstep(1.100, 1.160, p.z));
      share = vec2f(0.0, hood);
    }
    // A little of it reaches the shoulders of the tail, which mirror it at a glancing angle from behind.
    // Held back above the roof: seen from the cockpit camera a raised door would mirror it as a grey slab.
    case FRONT_FILL: { return own * (smoothstep(-0.3, 1.1, p.z) * (1.0 - 0.8 * smoothstep(1.15, 1.30, p.y)) + 0.12 * smoothstep(1.45, 1.75, -p.z) * smoothstep(0.62, 0.78, abs(p.x)) * smoothstep(0.70, 0.78, p.y)); }
    // Held off the louvres, whose slats would throw it onto the rear window as white patches.
    // Held back on the haunch ahead of the tail, which mirrors it at a glancing angle from the front.
    case REAR_FILL: {
      let x = abs(p.x);
      let haunch = smoothstep(0.62, 0.80, x) * (1.0 - smoothstep(1.90, 2.10, -p.z));
      return own * smoothstep(0.0, 0.9, -p.z - mix(1.1, 0.55, smoothstep(0.50, 0.80, x))) * (1.0 - 0.85 * haunch)
        * (1.0 + 3.0 * smoothstep(0.96, 1.0, p.y) * smoothstep(2.22, 2.27, -p.z) + 4.0 * tip); // the trailing edge of the wing
    }
    // Stronger under the tail: the diffuser looks down and back, away from every other lamp.
    // The rear edges of its strakes get most of it, which draws them as thin lines over dark channels.
    // So do the fins at the bumper's corners and, in front, the splitter and the lips of the air intakes.
    case FLOOR_GLOW: {
      let top = 0.38 + 0.22 * smoothstep(0.78, 0.86, abs(p.x));
      let strakes = 32.0 * smoothstep(2.12, 2.26, -p.z) * (1.0 - smoothstep(top, top + 0.06, p.y));
      // Not the foot under the middle of the splitter: the floor would mirror it as a white square.
      let foot = (1.0 - smoothstep(0.05, 0.07, abs(p.x))) * (1.0 - smoothstep(0.15, 0.18, p.y)) * (1.0 - smoothstep(2.48, 2.52, p.z));
      let lips = 16.0 * smoothstep(2.22, 2.42, p.z) * (1.0 - smoothstep(0.36, 0.44, p.y)) * (1.0 - foot);
      // And the bare liners inside the exhaust tips, which draw their bright ring.
      let tips = 40.0 * tip;
      return own * (1.0 + 1.0 * smoothstep(1.7, 2.2, -p.z) + strakes + lips + tips);
    }
    case CABIN_LAMPS, CABIN_LAMPS + 1u: { return lamp_pool(k, p); }
    default: { return 1.0; }
  }
  var there = share.x + share.y * fenced(fence, q);
  if (k <= BANK_RIGHT) { there *= off_hood(p); }
  // The hidden lamp of the wheels: the wall beside them, stronger inside the rim and nowhere else.
  let wall = k == WALL_LEFT || k == WALL_RIGHT;
  if (wall && on_wheel != WHEEL_BRONZE) {
    there *= 1.0 + frame.share.wheels * smoothstep(0.66, 0.72, abs(p.x)) * (1.0 - smoothstep(0.27, 0.30, distance(vec2f(p.y, abs(p.z)), vec2f(0.334, 1.35))));
  }
  return there * own;
}
const WALL_LEFT = 3u;
const WALL_RIGHT = 4u;
const FRONT_FILL = 5u;
const REAR_FILL = 6u;
/// Lies below the floor and shines through it; see `glow` in gpu/lights.ts.
const FLOOR_GLOW = 7u;
/// What is left of that glow on a face that looks down, in the picture the floor mirrors. Seen directly the glow stands for a studio
/// around the car; but only the floor sees the car from below, and black epoxy leaves the bottom of the splitter and the diffuser dark.
const GLOW_MIRRORED = 0.12;
/// That share for what is shaded now; 1 but in the floor's picture of the car.
var<private> glow_share = 1.0;
fn glow_mirrored(ny: f32) -> f32 { return mix(1.0, GLOW_MIRRORED, smoothstep(0.35, 0.85, -ny)); }

/// Box of half-width `c` convolved with a smooth kernel of half-width `w`.
fn soft_box(x: f32, c: f32, w: f32) -> f32 {
  return smoothstep(-w, w, c - x) + smoothstep(-w, w, c + x) - 1.0;
}

/// Bare tubes instead of a diffuser: bright cells with black between them, which a blur evens out.
fn woven(l: Light, q: vec2f, blur: vec2f) -> f32 {
  if (l.weave.w <= 0.0) { return 1.0; }
  let fill = l.weave.z;
  // From the middle of a cell, 0, to its border, 1; `soft` is the blur in the same measure.
  let from_middle = abs(fract((q * 0.5 + 0.5) * l.weave.xy) * 2.0 - 1.0);
  let soft = blur * l.weave.xy;
  let edge = sqrt(vec2f(square(0.35 * min(fill, 1.0 - fill) + 0.01)) + soft * soft);
  let cell = mix(smoothstep(-edge, edge, fill - from_middle), vec2f(fill), saturate(soft));
  let lit = select(vec2f(1.0), cell, l.weave.xy > vec2f(0.0));
  return lit.x * lit.y;
}

const CORE_EDGE = 0.015;
const CORE_FADE = 0.26;
/// Emitted radiance at normalised coordinates `q` in [-1,1]², blurred by `blur` (same units).
fn light_profile(l: Light, q: vec2f, blur: vec2f) -> vec3f {
  let feather = vec2f(l.soft_u, l.soft_v) * 0.5;
  let w = sqrt(feather * feather + blur * blur);
  let mask = max(soft_box(q.x, 1.0 - feather.x, w.x), 0.0) * max(soft_box(q.y, 1.0 - feather.y, w.y), 0.0);
  let g = clamp(q / (1.0 + blur * blur), vec2f(-1.0), vec2f(1.0));
  // Squared, so that the fall across the diffuser looks even to the eye.
  let ramp = square(mix(l.gradient_low, l.gradient_high, 0.5 + 0.5 * g.y));
  // A small bright diffuser with crisp edges inside a wide dim one: the first draws reflections with a clear
  // outline, the second keeps the shade readable.
  // It lies along u: its upper side is crisp and brightest, from there it falls off to the lower; the ends fade out.
  let side = q.y - l.core.z;
  let falloff = smoothstep_blurred(side + 0.6 * l.core.y, 1.2 * l.core.y, blur.y);
  let core = max(soft_box(q.x, l.core.x, sqrt(CORE_FADE * CORE_FADE + blur.x * blur.x)), 0.0)
    * max(falloff + smoothstep_blurred(l.core.y - side, CORE_EDGE, blur.y) - 1.0, 0.0);
  return l.emission * mask * ramp * mix(l.dim, 1.0, core) * woven(l, q, blur) * exp(-l.sag * dot(g, g));
}
/// A soft step of half-width `w` seen through a blur.
fn smoothstep_blurred(x: f32, w: f32, blur: f32) -> f32 {
  let wide = sqrt(w * w + blur * blur);
  return smoothstep(-wide, wide, x);
}
fn square2(x: vec2f) -> vec2f { return x * x; }

struct LightHit { t: f32, q: vec2f, cos_light: f32 }
fn intersect_light(l: Light, o: vec3f, d: vec3f) -> LightHit {
  let n = light_normal(l);
  let c = -dot(d, n);
  if (c < 1e-4) { return LightHit(-1.0, vec2f(0.0), 0.0); }
  let t = dot(o - l.center, n) / c;
  let q = o + d * t - l.center;
  return LightHit(t, vec2f(dot(q, l.axis_u) / l.half_u, dot(q, l.axis_v) / l.half_v), c);
}

/// Radiance arriving along a lobe of angular half-width `sigma` around `d`.
fn lights_blurred(o: vec3f, d: vec3f, sigma: f32) -> vec3f { return lamps_blurred(o, d, sigma) + flank_light(o, d, sigma); }
/// The same without what only the flanks mirror.
fn lamps_blurred(o: vec3f, d: vec3f, sigma: f32) -> vec3f {
  var sum = vec3f(0.0);
  // The cabin panel, when lit, is the last of them. One loop for all: this is a lot of code, and it is in most pipelines.
  // Seen from without, the windows would mirror the lamps through the roof: there only what lies below them does.
  let lamps = in_lamp_room(o) && (in_lamp_room(frame.eye) || (o.y < 0.78 && o.z < 0.90));
  let count = STUDIO_LIGHTS + select(0u, select(1u, 3u, lamps), frame.lights[STUDIO_LIGHTS].half_u > 0.0);
  for (var k = 0u; k < count; k++) {
    // The floor glow shows only in what looks down.
    if (k == FLOOR_GLOW && d.y > -1e-4) { continue; }
    // Most lights are missed, and the lamps nearly always: what share of one reaches the point is asked only after a hit.
    let c = lamp_blurred(k, o, d, sigma, false);
    if (c.y > 0.0) { sum += c * (reach(k, o) * select(1.0, glow_share, k == FLOOR_GLOW)); }
  }
  return sum;
}
fn light_blurred(k: u32, o: vec3f, d: vec3f, sigma: f32) -> vec3f { return lamp_blurred(k, o, d, sigma, o.y < 1e-3); }
/// `floor` is a constant where the caller knows it: what the floor alone sees is then left out of that copy of the code.
fn lamp_blurred(k: u32, o: vec3f, d: vec3f, sigma: f32, floor: bool) -> vec3f {
  let l = frame.lights[k];
  let h = intersect_light(l, o, d);
  if (h.t <= 0.0) { return vec3f(0.0); }
  let stretch = vec2f(dot(d, l.axis_u), dot(d, l.axis_v)) / h.cos_light;
  let blur = sigma * h.t * sqrt(1.0 + stretch * stretch) / vec2f(l.half_u, l.half_v);
  if (any(abs(h.q) > 1.0 + 1.5 * blur)) { return vec3f(0.0); }
  return light_seen(k, l, h.q, blur, o, floor);
}
/// What a point `p` gets to see of light `k` at `q`: its profile, and for some points more or less of it.
fn light_seen(k: u32, l: Light, q: vec2f, blur: vec2f, p: vec3f, floor: bool) -> vec3f {
  let c = light_profile(l, q, blur);
  if (k >= CABIN_LAMPS) { return c * select(1.0, min(1.0, LAMP_SPARK / max(c.y, 1e-3)), any(blur > vec2f(0.0))); }
  if (!floor) { return c + edge_light(k, l, q, blur, p); }
  // Each end fill lies as a faint sheen on the floor at the far end of the car. Only from straight ahead does one
  // see it there: the three-quarter views look at the floor further out.
  if (k != FRONT_FILL && k != REAR_FILL) { return c; }
  let s = smoothstep(vec2f(1.7, 0.4), vec2f(2.4, 2.6), vec2f(abs(p.x), select(p.z, -p.z, k == FRONT_FILL)));
  return c * mix(0.6 + POOL * s.y, 0.65, s.x);
}
const POOL = 2.0;

/// Share of a point that belongs to the tail (x) or to the nose (y). The nose takes little: from three quarters its
/// far corner mirrors the strip at a glancing angle and would turn white.
fn ends(p: vec3f) -> vec2f { return vec2f(smoothstep(1.55, 2.0, -p.z), smoothstep(1.80, 2.15, p.z)); }

/// The door leans over: seen from three quarters it mirrors the floor beside the car, and in it the wall upside down.
/// The floor hides that image from everything else, so the flank gets it from here: a band that ends in one soft edge,
/// `FLANK_EDGE` below the floor, which lies along the crease under the windows. Only door, side intake and sill see it,
/// not the wheels. Kept short: every pipeline that shades holds several copies.
fn flank_light(p: vec3f, d: vec3f, sigma: f32) -> vec3f {
  let x = abs(p.x);
  // Between the wheels, and above them, fading out towards nose and tail.
  let share = smoothstep(vec3f(0.78, 0.16, 0.0), vec3f(0.86, 0.26, 0.06), vec3f(x, p.y, max(1.04 - abs(p.z), min(p.y - 0.68, 0.36 - 0.2 * abs(p.z)))));
  if (share.x * share.y * share.z * frame.share.flank <= 0.0 || d.x * p.x <= 0.0 || frame.lights[STUDIO_LIGHTS].half_u <= 0.0) { return vec3f(0.0); }
  let t = (5.4 - x) / abs(d.x);
  let at = p.yz + d.yz * t;
  // Seen from behind, the door mirrors its hollow as islands: there the edge is only a slow fall into the dark.
  let ahead = saturate1(0.4 + 0.4 * at.y);
  let wide = vec2f(0.12 + 0.48 * ahead, 0.30) + sigma * t * sqrt(1.0 + square(d.y / d.x));
  // From the edge up, and fading towards the wall itself, which goes on from there.
  let band = smoothstep(-wide, wide, vec2f(at.x - FLANK_EDGE + 0.15 * ahead, -0.05 - at.x));
  // Straight from the side the wall is enough.
  let gain = max(band.x + band.y - 1.0, 0.0) * mix(FLANK_MIDDLE, 1.0 - 0.75 * ahead, smoothstep(1.5, 3.9, abs(at.y)));
  return frame.lights[select(WALL_RIGHT, WALL_LEFT, p.x > 0.0)].emission * (FLANK_GAIN * frame.share.flank * gain * share.x * share.y * share.z);
}
const FLANK_EDGE = -0.80;
const FLANK_GAIN = 0.65;
const FLANK_MIDDLE = 0.12;

/// Bright strips that only nose and tail mirror, and only towards someone straight ahead or behind: beside
/// the car a tall one in the middle of each wall for the outline, over it one across lamp 0 for the
/// tops of the haunches and the edge of the deck.
fn edge_light(k: u32, l: Light, q: vec2f, blur: vec2f, p: vec3f) -> vec3f {
  let end = ends(p) * frame.share.edges;
  if (end.x + end.y <= 0.0) { return vec3f(0.0); }
  let wall = k == WALL_LEFT || k == WALL_RIGHT;
  if (!wall && k != 0u) { return vec3f(0.0); }
  let half = select(vec2f(1.7, 0.75), vec2f(1.1, 1.15), wall);
  let soft = select(vec2f(0.16, 0.06), vec2f(0.09, 0.02), wall);
  let size = vec2f(l.half_u, l.half_v);
  // The one overhead stays where it is when the lamp moves.
  let at = q * size + select(l.center.xz - vec2f(0.0, 2.5), vec2f(0.0), wall);
  let w = sqrt(soft + square2(blur * size));
  let strip = max(soft_box(at.x, half.x, w.x), 0.0) * max(soft_box(at.y, half.y, w.y), 0.0);
  // The one overhead not on the carbon beside the louvres, which would catch it as white patches.
  let tops = max(smoothstep(1.85, 2.05, -p.z) * frame.share.edges, end.x * smoothstep(0.70, 0.85, abs(p.x)));
  let lit = select(frame.share.over, select(frame.walls.x, frame.walls.y, k == WALL_RIGHT), wall);
  return strip * lit * select(vec3f(EDGE_TOP * tops), vec3f(1.00, 1.01, 1.03) * (EDGE_SIDE * (end.x + NOSE_SHARE * end.y)), wall);
}
const EDGE_SIDE = 1.8;
const NOSE_SHARE = 0.2;
const EDGE_TOP = 2.0;
/// The light points stand for the profile alone. Wide lobes get the strips on the walls as this much more of it.
fn edge_share(k: u32, p: vec3f) -> f32 {
  if (k != WALL_LEFT && k != WALL_RIGHT) { return 1.0; }
  let end = ends(p) * frame.share.edges;
  return 1.0 + 1.5 * (end.x + NOSE_SHARE * end.y);
}

// ---- Solid-angle sampling of a rectangle (Urena et al. 2013) ----
struct SphericalRect {
  o: vec3f, z0: f32, x: vec3f, x0: f32, y: vec3f, x1: f32, z: vec3f, y0: f32,
  y1: f32, b0: f32, b1: f32, k: f32, area: f32,
}
fn spherical_rect(l: Light, o: vec3f) -> SphericalRect {
  var r: SphericalRect;
  r.o = o;
  r.x = l.axis_u;
  r.y = l.axis_v;
  r.z = light_normal(l);
  let corner = l.center - l.axis_u * l.half_u - l.axis_v * l.half_v - o;
  r.z0 = dot(corner, r.z);
  if (r.z0 > 0.0) { r.z = -r.z; r.z0 = -r.z0; }
  r.x0 = dot(corner, r.x);
  r.y0 = dot(corner, r.y);
  r.x1 = r.x0 + 2.0 * l.half_u;
  r.y1 = r.y0 + 2.0 * l.half_v;
  let zz = r.z0 * r.z0;
  let n0 = -r.y0 * inverseSqrt(zz + r.y0 * r.y0);
  let n1 = r.x1 * inverseSqrt(zz + r.x1 * r.x1);
  let n2 = r.y1 * inverseSqrt(zz + r.y1 * r.y1);
  let n3 = -r.x0 * inverseSqrt(zz + r.x0 * r.x0);
  // Interior angles between the four side planes.
  let g0 = acos(clamp(-n0 * n1, -1.0, 1.0));
  let g1 = acos(clamp(-n1 * n2, -1.0, 1.0));
  let g2 = acos(clamp(-n2 * n3, -1.0, 1.0));
  let g3 = acos(clamp(-n3 * n0, -1.0, 1.0));
  r.b0 = n0;
  r.b1 = n2;
  r.k = 2.0 * PI - g2 - g3;
  r.area = max(g0 + g1 - r.k, 0.0);
  return r;
}
fn sample_spherical_rect(r: SphericalRect, xi: vec2f) -> vec3f {
  let au = xi.x * r.area + r.k;
  let fu = (cos(au) * r.b0 - r.b1) / sin(au);
  var cu = clamp(1.0 / sqrt(fu * fu + r.b0 * r.b0) * select(-1.0, 1.0, fu > 0.0), -1.0, 1.0);
  let xu = clamp(-(cu * r.z0) / sqrt(max(1.0 - cu * cu, 1e-12)), r.x0, r.x1);
  let d = sqrt(xu * xu + r.z0 * r.z0);
  let h0 = r.y0 / sqrt(d * d + r.y0 * r.y0);
  let h1 = r.y1 / sqrt(d * d + r.y1 * r.y1);
  let hv = h0 + xi.y * (h1 - h0);
  let yv = select(r.y1, clamp(hv * d / sqrt(max(1.0 - hv * hv, 1e-12)), r.y0, r.y1), hv * hv < 1.0 - 1e-6);
  return r.o + r.x * xu + r.y * yv + r.z * r.z0;
}

/// Quadrature grid of each light, u by v, always even in u so that every second point is a fair
/// subset. LIGHT_POINTS is their total without the hidden lamps of the wheels, whose points follow (`point_for`). The strips are long and thin: one row is enough.
/// Lamp 0 is long: with its points further apart the roof shows each of them as a band of its own.
/// The panel in the cabin has four; the lamps come last, one point each.
const LIGHT_POINTS = 54u;
const LAMP_POINTS = 52u;
const STUDIO_POINTS = 48u;
/// How many of the light points matter at `p`.
fn points_at(p: vec3f) -> u32 {
  return select(select(STUDIO_POINTS, LAMP_POINTS, in_cabin_light(p)), LIGHT_POINTS, in_lamp_room(p));
}
/// The point after `k` for one who takes every `stride`-th. A lamp is too strong and too alone to be left to turns:
/// everybody takes both, and gives them one part in `stride` of the weight.
fn next_point(k: u32, stride: u32) -> u32 { return select(min(k + stride, LAMP_POINTS), k + 1u, k >= LAMP_POINTS); }
const LIGHT_GRIDS = array<vec2u, LIGHTS + WHEEL_LAMPS>(vec2u(2u, 10u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(2u, 2u), vec2u(2u, 2u), vec2u(1u, 1u), vec2u(1u, 1u),
  vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u),
  vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u), vec2u(4u, 1u));
/// The points on the long strips of light, one row each.
const STRIPS_FROM = LIGHT_GRIDS[0].x * LIGHT_GRIDS[0].y;
const STRIPS_TO = STRIPS_FROM + 6u * LIGHT_GRIDS[1].x;
