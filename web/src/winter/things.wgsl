// ---------------------------------------------------------------- what stands and hangs in the air, and the studs

/// A stud, metres: of its body one sees as much as the rubber leaves open, and a pin of hard metal stands out of it.
const STUD_WIDE = 0.0042;
const STUD_HIGH = 0.0013;
fn to_pixels(clip: vec4f) -> vec2f { return (clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5) * w.size; }
/// Share of the pixel in which nothing of the car stands before `z`, a depth of the screen, or none is at all.
fn before_car(pixel: vec2f, z: f32, none: bool) -> f32 {
  let q = texel(in_frame(pixel));
  var n = 0.0;
  for (var k = 0; k < i32(w.sixteen) / 4; k++) {
    var free: bool;
    if (none) { free = is_open(q, k); } else { free = is_before(q, k, z); }
    n += select(0.0, 0.25, free);
  }
  return n;
}

const STUD = 0u;
const TREE_LINE = 1u;
const WIRE = 2u;
const BULB = 3u;
const FLAKE = 4u;
/// The first flake, with six arms, and the same as the floor mirrors it.
const STAR = 5u;
/// A bulb as the ice mirrors it.
const IMAGE = 6u;

struct Thing {
  @builtin(position) position: vec4f,
  /// Pixels from its middle, or from where a line begins.
  @location(0) @interpolate(linear) at: vec2f,
  @location(1) @interpolate(flat) light: vec4f,
  @location(2) @interpolate(flat) shape: vec4f,
  @location(3) @interpolate(linear) z: f32,
  @location(4) @interpolate(flat) kind: u32,
}

const STEPS = 40u;
const SPIRAL = u32(TURNS) * STEPS;
const RING = 32u;
const SAG = 5u;

const AIR = vec3f(12.0, 4.6, 12.0);
/// Height below which there is car, metres.
fn car_top(p: vec3f) -> f32 {
  if (abs(p.x) > 1.06 || p.z < -2.40 || p.z > 2.58) { return -1.0; }
  return 1.16 - 0.257 * max(p.z - 0.35, 0.0);
}

/// Four corners of each; the upper half of the number tells what it is, the lower half which.
@vertex
fn thing_corner(@builtin(vertex_index) i: u32, @builtin(instance_index) instance: u32) -> Thing {
  let c = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
  let k = instance & 0xffffu;
  var o: Thing;
  o.kind = instance >> 16u;
  o.position = NOWHERE;

  // Its two ends (or its middle and a point `up` from there), how thick it is, and how many metres it lies before what carries it.
  var ends: array<vec3f, 2>;
  var thick: f32;
  var lift = 0.0;
  // The part of the car it moves with, in whose rest pose the ends are given; or how many times round the tree each end lies.
  var part = 0xffffu;
  var turns = vec2f(-1.0);
  // How far it reaches, in its own thickness.
  var reach = 1.0;
  var light = vec4f(0.0, 0.0, 0.0, 1.0);
  var more = 0.0;
  switch o.kind {
    case STUD: {
      let s = studs[k];
      part = s.part;
      ends = array<vec3f, 2>(s.at, s.at + s.up * STUD_HIGH);
      thick = STUD_WIDE;
      reach = 1.4;
      lift = 0.004;
    }
    case TREE_LINE: {
      thick = TUBE;
      reach = 7.0;
      light = vec4f(WARM * TUBE_LIGHT, 1.0);
      // As far as it is drawn, with a bright drop at its end.
      let drawn = w.tree * TURNS;
      if (k < SPIRAL) {
        turns = vec2f(f32(k), f32(k + 1u)) / f32(STEPS);
        if (turns.x >= drawn) { return o; }
        turns.y = min(turns.y, drawn);
      } else if (k == SPIRAL) {
        turns = vec2f(drawn);
        ends = array<vec3f, 2>(vec3f(0.0, 0.020 * w.tree, 0.0), vec3f(0.0, 0.020 * w.tree + 0.001, 0.0));
        thick = 0.021;
      } else {
        // The rod and the ring it stands on only shine.
        reach = 1.0;
        thick = 0.005;
        lift = 0.02;
        light = vec4f(vec3f(0.20, 0.112, 0.046) * smoothstep(0.0, 0.08, w.tree), 1.0);
        if (k == SPIRAL + 1u) { ends = array<vec3f, 2>(vec3f(w.tree_at.x, 0.0, w.tree_at.y), vec3f(w.tree_at.x, drawn_to(), w.tree_at.y)); }
        else { turns = vec2f(f32(k), f32(k + 1u)) / f32(RING); }
      }
    }
    case WIRE, BULB: {
      // Wire and bulbs come out of nothing, and go there before the body leaves.
      let hung = smoothstep(0.0, 0.15, w.bulbs) * w.solid;
      let count = arrayLength(&bulbs);
      let wire = o.kind == WIRE;
      let first = select(k % count, k / SAG, wire);
      let bulb = bulbs[first];
      part = 0u;
      lift = 0.012;
      if (wire) {
        // It runs from one bulb of a line to the next, hanging a little, in `SAG` pieces.
        let next = bulbs[first + 1u];
        if (first == bulb.last) { return o; }
        let begin = bulb.at - bulb.up * 0.012;
        let along = next.at - next.up * 0.012 - begin;
        let t = vec2f(f32(k % SAG), f32(k % SAG + 1u)) / f32(SAG);
        let sag = 0.034 * t * (1.0 - t);
        ends = array<vec3f, 2>(begin + along * t.x - vec3f(0.0, sag.x, 0.0), begin + along * t.y - vec3f(0.0, sag.y, 0.0));
        thick = 0.0014 * hung;
        light = vec4f(vec3f(0.006) * w.hall, 1.0);
      } else {
        // Every bulb, then every one again as the ice mirrors it.
        if (k >= count) { o.kind = IMAGE; }
        ends = array<vec3f, 2>(bulb.at, bulb.at + bulb.up * DROP);
        thick = DROP * hung;
        reach = 6.0;
        light = vec4f(bulb.light * lit(first, bulb.begins), 1.0);
      }
    }
    case FLAKE: {
      let u = unpack2x16unorm(hash_u(k + 401u));
      let v = fract(u * 1021.0);
      let x = fract(u.yx * 613.0);
      // They fill the air before the eye: a lattice that stands still while the box around it moves along.
      let middle = vec3f(w.eye.x + w.forward.x * 5.5, AIR.y * 0.5, w.eye.z + w.forward.z * 5.5);
      let turn = vec2f(w.time * (0.5 + 0.5 * u.x) + TAU * x.y, w.time * (0.4 + 0.5 * u.y) + TAU * x.x);
      let fall = 0.30 + 0.34 * x.x;
      let own = vec3f(u.x * AIR.x + w.time * 0.045, v.x * AIR.y - w.time * fall, u.y * AIR.z - w.time * 0.03);
      let a = middle + (fract((own - middle) / AIR + 0.5) - 0.5) * AIR + vec3f(sin(turn.x), 0.0, cos(turn.y)) * 0.13;
      if (a.y < max(car_top(a), 0.0)) { return o; }
      // Drawn out by its way while a picture is taken.
      // Flakes tumble: some fly with their long side across.
      ends = array<vec3f, 2>(a, a + vec3f(cos(turn.x) * 0.22 + 0.045 + (u.y - 0.5) * 0.5, -fall, -sin(turn.y) * 0.22) * 0.017);
      // Many are small, a few large; of each size some are soft and some pale.
      thick = 0.0024 + 0.0082 * v.y * v.y * v.y;
      reach = 2.0;
      let to_tree = vec3f(w.tree_at.x, 0.75, w.tree_at.y) - a;
      light = vec4f(vec3f(0.235, 0.255, 0.28) * (0.25 + 0.75 * w.hall) + WARM * (0.17 * glow_of_tree() / (dot(to_tree, to_tree) + 0.15)),
        w.snow * (0.16 + 0.74 * u.x * u.x) * smoothstep(0.0, 0.10, a.y) * smoothstep(0.0, 0.5, AIR.y - a.y));
      more = x.y;
    }
    default: {
      // It sways down, turning, and is gone soon after it lands.
      let high = max(w.star, 0.0);
      let image = select(1.0, -1.0, k == 1u);
      ends[0] = vec3f(w.land.x + 0.16 * sin(high * 5.0), (0.088 + 1.21 * high) * image, w.land.y + 0.10 * sin(high * 4.0));
      ends[1] = ends[0];
      thick = 0.095;
      reach = 1.6;
      light = vec4f(vec3f(1.05, 1.28, 1.50) * select(1.0, 0.13, k == 1u), smoothstep(-1.0, 0.0, w.star) * (1.0 - smoothstep(0.80, 1.0, w.star)));
      more = image * (0.3 + high * 2.2);
    }
  }

  var clips: array<vec4f, 2>;
  for (var j = 0; j < i32(w.sixteen) / 8; j++) {
    var p = ends[j];
    if (part != 0xffffu) { p = (pose[part] * vec4f(p, 1.0)).xyz; }
    if (turns.x >= 0.0) {
      let on_floor = k > SPIRAL;
      let y = select(LOW + PITCH * turns[j], 0.006, on_floor);
      let r = select(tree_radius(y), 0.17, on_floor);
      p += vec3f(w.tree_at.x + cos(TAU * turns[j]) * r, y, w.tree_at.y + sin(TAU * turns[j]) * r);
    }
    if (o.kind == IMAGE) { p.y = -p.y; }
    ends[j] = p;
    clips[j] = w.view_projection * vec4f(p, 1.0);
  }
  let a = ends[0];
  let first = clips[0];
  let last = clips[1];
  if (first.w < 0.05 || last.w < 0.05) { return o; }
  let start = to_pixels(first);
  var way = to_pixels(last) - start;
  let real = thick / (first.w * w.pixel_angle);
  // What is out of focus is wider and paler. The mirrored bulbs are soft anyway.
  var soft = smeared(first.w);
  if (o.kind == FLAKE) { soft += 0.0070 * max(1.0 / first.w - 0.14, 0.0) / w.pixel_angle; }
  if (o.kind == STAR || o.kind == IMAGE) { soft = 0.0; }
  var size = sqrt(real * real + soft * soft);
  let paler = real / max(size, 1e-4);
  var clip = first;
  if (o.kind == TREE_LINE || o.kind == WIRE) {
    let along = select(vec2f(1.0, 0.0), way / max(length(way), 1e-4), length(way) > 1e-3);
    if (c.x > 0.0) { clip = last; o.at = way; }
    o.at += (along * c.x + vec2f(-along.y, along.x) * c.y) * (max(real, 0.5) * reach + 1.5);
    more = paler;
    light.a = size;
  } else {
    if (o.kind == FLAKE) {
      // What is far and small is not seen at all: it would be a star in the sky.
      size = max(size, 0.85);
      light.a *= min(real * real / (size * size) * 1.6, 1.0) * smoothstep(0.35, 0.9, first.w) * smoothstep(0.6, 2.0, real * 1080.0 / w.size.y);
      more = mix(0.9 + 1.4 * more, 0.9 + 0.2 * more, saturate(soft / size));
    } else if (o.kind == STUD) {
      let n = (ends[1] - a) / STUD_HIGH;
      let eye = normalize(w.eye - a);
      more = dot(n, eye);
      if (more < -0.25 || a.y < 0.001) { return o; }
      // The rubber beside it, on the side away from its tip, tells how much light arrives there: dull steel, which mirrors a little of the
      // hall even where the rubber is black. None sits quite straight, so each throws the lamps back from somewhere else.
      let around = picture_at(vec2i(start - way * 2.0));
      let askew = unpack4x8unorm(hash_u(k)).xyz - 0.5;
      let glint = square(square(square(saturate(0.62 * dot(eye + vec3f(0.0, 1.0, 0.0), n + 0.7 * askew)))));
      light = vec4f(min((around + 0.002 * w.hall) * (10.0 + 9.0 * askew.x + 30.0 * glint), vec3f(0.9)), w.studs * saturate(1.25 + 5.0 * more) * paler * paler);
    } else if (o.kind == BULB) { more = paler * paler; }
    else if (o.kind == IMAGE) {
      let steep = (w.eye.y - a.y) / length(w.eye - a);
      light *= 0.10 + 0.9 * thrown_back(steep);
      reach = 8.0;
      // Metres from the ice to the bulb.
      more = -a.y / steep;
    }
    o.at = c * (max(size, 0.85) * reach + length(way) + 1.5);
    if (o.kind == IMAGE) { o.at.x *= 0.5; o.at.y *= 1.2; }
    if (o.kind == STAR) { way.x = 0.45 + 0.55 * abs(cos(w.star * 6.0)); }
  }
  o.light = light;
  o.shape = vec4f(way, size, more);
  // What lies on a surface has to win against it.
  o.z = clip.z / max(clip.w - lift, 0.01);
  o.position = vec4f(((start + o.at) / w.size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0)) * clip.w, clip.zw);
  return o;
}

fn to_piece(p: vec2f, a: vec2f, way: vec2f) -> f32 { let q = p - a; return length(q - way * saturate(dot(q, way) / max(dot(way, way), 1e-6))); }

fn drawn_thing(in: Thing) -> vec4f {
  let way = in.shape.xy;
  let size = max(in.shape.z, 0.7);
  // What is thinner than a pixel is paler instead.
  let weak = min(square(in.shape.z / size), 1.0);
  let long = max(length(way), 1e-3);
  let axis = way / long;
  // Along and across that axis.
  let y = dot(in.at, axis);
  let x = dot(in.at, vec2f(axis.y, -axis.x));
  var light = in.light.rgb;
  var cover = 0.0;
  var halo = 0.0;
  var drawn = vec4f(-1.0);
  // What the floor mirrors lies behind it.
  let is_mirrored = in.kind == IMAGE || (in.kind == STAR && in.shape.w < 0.0);
  switch in.kind {
    case STUD: {
      // Pressed into the rubber, which lies in shadow around it: a flat steel foot, seen as an ellipse, and the pin.
      let flat_share = max(in.shape.w, 0.12);
      let r = length(vec2f(x, y / flat_share)) / size;
      let soft = 0.8 / size;
      let foot = saturate(0.5 + (1.0 - r) * 0.5 / soft);
      let seat = saturate((1.35 + soft - r) * 2.5);
      let pin = saturate(0.5 + size * 0.29 - to_piece(in.at, vec2f(0.0), way));
      let steel = mix(0.42, 1.0, pin);
      let shown = max(foot * step(0.0, in.shape.w + 0.12), pin);
      drawn = vec4f(light * (steel * shown), max(shown, 0.8 * seat)) * (in.light.a * weak);
    }
    case TREE_LINE, WIRE: {
      let far = length(vec2f(x, y - clamp(y, 0.0, length(way))));
      let wide = max(in.light.a, 0.5);
      cover = saturate(wide + 0.5 - far) * min(in.light.a / wide, 1.0) * in.shape.w;
      // The glow of all pieces adds up to that of the line.
      if (light.x > 1.0) { halo = 0.007 * w.halo * min(long / wide + 1.0, 6.0) * exp(-far / (wide * 1.8)) * (1.0 - smoothstep(3.0, 7.0, far / wide)); }
    }
    case FLAKE: {
      // Drawn out by its fall, and no two of the same outline.
      let p = vec2f(x / in.shape.z, (y - 0.5 * long) / (in.shape.z + 0.5 * long));
      let turn = atan2(p.y, p.x);
      let lumps = 1.0 + 0.24 * sin(2.0 * turn + in.shape.w * 40.0) + 0.10 * sin(5.0 * turn + in.shape.w * 90.0);
      cover = in.light.a * exp(-in.shape.w * dot(p, p) * lumps) * (1.0 - smoothstep(1.2, 3.2, dot(p, p))) * in.shape.z / (in.shape.z + 0.3 * long);
    }
    case STAR: {
      // One arm with its branches stands for all six.
      let p = in.at / size / vec2f(in.shape.x, 1.0);
      let r = length(p);
      let turn = (atan2(p.y, p.x) + in.shape.w) / (TAU / 6.0);
      let bent = abs(turn - round(turn)) * TAU / 6.0;
      let q = r * vec2f(cos(bent), sin(bent));
      var d = to_piece(q, vec2f(0.0), vec2f(1.0, 0.0));
      for (var j = 0.0; j < w.sixteen / 5.0; j += 1.0) { d = min(d, to_piece(q, vec2f(0.28 + 0.21 * j, 0.0), vec2f(0.5, 0.866) * (0.30 - 0.055 * j)) + 0.008); }
      let wide = max(0.026, 0.55 / size);
      cover = saturate((wide - d) * size + 0.5) * in.light.a * 0.026 / wide;
      halo = 0.16 * in.light.a * exp(-d * 9.0) * (1.0 - smoothstep(0.6, 1.55, r));
    }
    case IMAGE: {
      // Only on the ice, and not where the mirrored car stands before it. Its unevenness draws the light out and tears it.
      let q = in_frame(in.position.xy);
      let d = ray(in.position.xy);
      let at = w.eye.xz - d.xz * (w.eye.y / min(d.y, -1e-3));
      let lean = textureSampleLevel(cracks, plain, at * 3.73 / ICE_TILE, 1, 2.0).a - 0.5;
      let off = (in.at + vec2f(3.0, 14.0) * size * lean) / (size * vec2f(1.15, 2.9));
      let car = mirrored_at(q);
      let share = select(1.0, 0.0, car > 0.0 && car < in.shape.w - 0.06);
      drawn = vec4f(light * (0.34 * weak * saturate(w.ice) * share * exp(-dot(off, off))), 0.0);
    }
    default: {
      // A drop: longer along its axis, narrower towards its tip.
      let r = length(vec2f(x * max(1.0 + 0.22 * y / size, 0.6), y / (1.0 + 0.55 * min(long / size, 1.0))));
      cover = saturate(size - r + 0.5) * weak * in.shape.w;
      // The middle is nearly white, the glass around it holds the colour.
      let hot = square(saturate(1.0 - r / size));
      let peak = max(light.r, max(light.g, light.b));
      halo = 0.045 * w.halo * weak * in.shape.w * exp(-length(in.at) / (size * 1.4)) * (1.0 - smoothstep(2.0, 6.0, length(in.at) / size));
      drawn = vec4f((light * (0.30 + 0.70 * hot) + vec3f(peak * 0.60 * hot * hot)) * cover + light * halo, cover);
    }
  }
  if (drawn.a < 0.0) { drawn = vec4f(light * (cover + halo), cover); }
  return drawn * before_car(in.position.xy, in.z, is_mirrored);
}
