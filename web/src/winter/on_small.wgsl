// Winter for the small renderer, whose pictures hold material and normal (small.wgsl, `drawn`), the floor among them. A phone pays
// for every pixel of its screen, so here nothing reads the frame there: `clearing` says once, as coarse as the frame, where no car
// stands; `skin` lays what the lacquer mirrors over the car while that is shaded, so it is kept and enlarged with it; `ice` and `thing`
// lie over the finished picture without reading it, in the pass that brings it to the screen.
// What is declared here takes the place of what winter.wgsl and things.wgsl call the same.

/// The last picture of the car, its colours as the screen shows them.
@group(1) @binding(1) var source: texture_2d<f32>;
@group(1) @binding(2) var surfaces: texture_multisampled_2d<u32>;
@group(1) @binding(3) var depth: texture_depth_multisampled_2d;
@group(1) @binding(4) var depth_below: texture_depth_multisampled_2d;
@group(1) @binding(10) var lits: texture_multisampled_2d<f32>;
/// What `clearing` wrote.
@group(1) @binding(11) var cleared: texture_2d<f32>;

/// `FLOOR_ID` and `NEAR` of small.wgsl.
const FLOOR_NUMBER = 255u;
const NEAREST = 0.02;

/// `film` the other way round, by the brightest channel, which holds the hue there too.
fn unfilmed(c: vec3f) -> vec3f {
  let peak = min(max(c.r, max(c.g, c.b)), 0.985);
  let p = 0.43 * peak / (1.010 - peak);
  return c * (pow(max(p, 1e-9), 1.0 / 1.28) / max(peak, 1e-5) / frame.exposure);
}
fn picture_at(pixel: vec2i) -> vec3f {
  let c = textureLoad(source, clamp(vec2i(vec2f(pixel) * w.drawn / w.size), vec2i(0), vec2i(w.drawn) - 1), 0).rgb;
  return unfilmed(select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045)));
}
/// Pieces of glow lie over each other, and after the curve they would add up to too much.
fn laid(c: vec4f) -> vec4f { return vec4f(srgb(film(c.rgb)) * mix(0.42, 1.0, saturate(c.a)), c.a); }

fn number_of(v: vec2u) -> u32 { return (v.x >> 12u) | ((v.y >> 12u) << 4u); }
fn is_open(q: vec2i, k: i32) -> bool {
  let n = number_of(textureLoad(surfaces, clamp(q, vec2i(0), vec2i(w.drawn) - 1), k).xy);
  return n == 0u || n == FLOOR_NUMBER;
}
/// `in_frame` the other way round.
fn on_screen(q: vec2f) -> vec2f { return (q - w.jitter) * w.size / w.drawn; }
fn mirrored_at(q: vec2f) -> f32 {
  let z = textureLoad(depth_below, clamp(vec2i(q * 0.5), vec2i(0), vec2i(textureDimensions(depth_below)) - 1), 0);
  if (z <= 0.0) { return 0.0; }
  let d = ray(on_screen(q));
  return max(NEAREST / z / max(dot(d, normalize(w.forward)), 0.05) + w.eye.y / min(d.y, -1e-3), 0.01);
}

// ---- as coarse as the frame ----

/// Red: how much of the pixel shows no part of the car. Green: how much of the tree in the ice the mirrored car leaves open, 0 where the
/// ice cannot mirror it.
@fragment
fn clearing(in: Screen) -> @location(0) vec4f {
  let q = vec2i(in.position.xy);
  let open = 0.25 * (f32(is_open(q, 0)) + f32(is_open(q, 1)) + f32(is_open(q, 2)) + f32(is_open(q, 3)));
  let d = ray(on_screen(in.position.xy));
  var seen = 0.0;
  if (open > 0.0 && d.y < -1e-4) {
    let level = max(length(d.xz), 1e-4);
    let ahead = d.xz / level;
    let to = w.tree_at - (w.eye.xz - d.xz * (w.eye.y / d.y));
    let far = dot(to, ahead);
    if (far > 0.0 && distance(to, ahead * far) < WIDE + 0.03 + 0.09 * far) { seen = 1.0 - mirror_hides(in.position.xy, far / level); }
  }
  return vec4f(open, seen, 0.0, 1.0);
}

/// Over all pixels of one kind of small.wgsl, by the depth that `sort_pixels` left.
@vertex
fn of_kind(@builtin(vertex_index) i: u32, @builtin(instance_index) kind: u32) -> Screen {
  return Screen(vec4f(vec2f(f32(i & 1u), f32(i >> 1u)) * 4.0 - 1.0, f32(kind) / 8.0, 1.0));
}
/// What the lacquer mirrors of tree and bulbs, and what the tree throws on it.
@fragment
fn skin(in: Screen) -> @location(0) vec4f {
  let q = vec2i(in.position.xy);
  let v = textureLoad(surfaces, q, 0).xy;
  let m = &materials[number_of(v) - 1u];
  if ((*m).coat <= 0.0) { return vec4f(0.0); }
  let d = ray(on_screen(in.position.xy));
  let e = vec2f(v & vec2u(4095u)) / 4095.0 * 2.0 - 1.0;
  let up = 1.0 - abs(e.x) - abs(e.y);
  let t = max(-up, 0.0);
  let n = normalize(vec3f(e - t * select(vec2f(-1.0), vec2f(1.0), e >= vec2f(0.0)), up));
  let p = w.eye + d * (NEAREST / max(textureLoad(depth, q, 0), 1e-6) / max(dot(d, normalize(w.forward)), 0.05));
  let turns = min(2.0 * textureLoad(lits, q, 0).z, 1.5);
  let r = reflect(d, n);
  let back = thrown_back(dot(n, -d));
  var more = vec3f(0.0);
  if (w.bulbs > 0.0) { more = row_seen(p, r, turns) * back; }
  if (w.tree > 0.0) {
    let clear = tree_reaches(p);
    if (clear > 0.0) {
      // Pigment and flakes glow, the lacquer shows the line itself.
      let lamp = lamp_from(p);
      let light = max(dot(n, lamp.xyz) + 0.15, 0.0);
      let flakes = square(max(dot(lamp.xyz, r), 0.0));
      let glows = ((*m).diffuse * light + (*m).flake * (0.25 * light + 0.80 * flakes * flakes * flakes)) * WARM * lamp.w;
      let pixel = w.pixel_angle * w.size.y / w.drawn.y;
      more += (glows + tree_seen(Sight(p, r, vec2f(0.006 + pixel + turns), vec2f(-1.0))) * back) * clear;
    }
  }
  return vec4f(srgb(film(more)), 1.0);
}
/// `open_to_tree` without what is seen through the cabin: here panes are pixels of another kind.
fn tree_reaches(p: vec3f) -> f32 {
  if (w.solid <= 0.0) { return 1.0; }
  let way = vec3f(w.tree_at.x, 0.9, w.tree_at.y) - p;
  let within = length(way) * vec2f(chord(p, way, vec3f(-0.86, 0.16, -2.02), vec3f(0.86, 0.62, 2.15)), chord(p, way, vec3f(-0.60, 0.50, -1.25), vec3f(0.60, 1.03, 0.80)));
  return 1.0 - w.solid * smoothstep(0.02, 0.22, length(within));
}

// ---- over the finished picture ----

fn cleared_at(pixel: vec2f) -> vec2f { return textureSampleLevel(cleared, plain, clamp(in_frame(pixel), vec2f(0.5), w.drawn - 0.5) / w.drawn, 0.0).rg; }

struct Lake { @builtin(position) position: vec4f, @location(0) p: vec2f }
/// The floor as far as there is ice, and nothing above it.
@vertex
fn lake(@builtin(vertex_index) i: u32) -> Lake {
  let p = (vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0) * vec2f(11.5, 13.4);
  return Lake(w.view_projection * vec4f(p.x, 0.0, p.y, 1.0), p);
}
/// `ground` of the big renderer. Alpha: how much of the picture under it the white of the ice hides.
@fragment
fn ice(in: Lake) -> @location(0) vec4f {
  let p = in.p;
  let dx = dpdx(p);
  let dy = dpdy(p);
  let fade = square(1.0 - smoothstep(3.0, 11.5, length(p * vec2f(1.0, 0.86))));
  // Once it is everywhere it has no edge.
  var ring = w.ice;
  if (w.ice < 20.0) {
    ring -= from_where(p - w.land);
  }
  let clear = cleared_at(in.position.xy);
  if (clear.x <= 0.0 || fade <= 0.0 || ring <= -0.9) { return vec4f(0.0); }
  let at = vec3f(p.x, 0.0, p.y);
  let far = distance(at, w.eye);
  let d = (at - w.eye) / far;
  let soft = smeared(far);
  let wide = (1.0 + soft) / ICE_TILE;
  let i = ice_at(p, d, dx * wide, dy * wide, ring);
  let back = thrown_back(-d.y);
  let lit = hall_at(p);
  var light = ICE_LIGHT * lit;
  let lamp = lamp_from(at);
  // Farther from the tree its light is less than a step of the picture.
  if (lamp.w > 0.015) { light += WARM * (lamp.w * (lamp.y + 0.15) * tree_reaches(at)); }
  let own = ((i.white + i.below) * light * (1.0 - back) + vec3f(0.30, 0.36, 0.41) * i.rim) * fade;
  var shown: vec3f;
  if (w.tree > 0.0 && clear.y > 0.0) {
    let tree = tree_seen(Sight(at, vec3f(d.x - d.z * i.lean * 0.07, -d.y + i.lean * 0.17, d.z + d.x * i.lean * 0.07), vec2f(0.016, 0.026) + 2.0 * soft * w.pixel_angle, vec2f(-1.0)));
    shown = film(own + tree * vec3f(0.42, 0.37, 0.28) * ((0.02 + back) * (0.35 + 2.6 * saturate(i.lean + 0.25)) * (1.0 - 0.6 * i.white) * clear.y * fade));
  } else { shown = film_of_dim(own); }
  shown = srgb(shown);
  // On the screen a share of the light is about its root, and little light adds less to what is bright there already.
  return vec4f(shown, min(1.0 - sqrt(1.0 - 0.80 * i.white) + min(shown.g, 0.2), 1.0)) * clear.x;
}
/// `film` where nothing is bright: its curve only once.
fn film_of_dim(c: vec3f) -> vec3f {
  let x = c * frame.exposure;
  let peak = max(max(x.r, max(x.g, x.b)), 1e-6);
  let p = pow(peak, 1.28);
  let hue = x / peak;
  return hue * (0.9 + 0.1 * hue) * min(p / (p + 0.43) * 1.010, 1.0);
}

/// `thing` asks for all of a piece at once.
fn before_car(pixel: vec2f, z: f32, none: bool) -> f32 { return 1.0; }
/// 1 where the car hides nothing at a sample of the frame before `z`, a depth of the screen.
fn is_free(q: vec2i, k: i32, z: f32) -> f32 { return f32(textureLoad(depth, clamp(q, vec2i(0), vec2i(w.drawn) - 1), k) <= z || is_open(q, k)); }
/// Lines and what the ice mirrors end softly where the car begins. What is small is there or not as a whole, as its middle is: cut along
/// the coarse pixels of the frame it would be a heap of blocks.
fn free_share(in: Thing) -> f32 {
  let pixel = in.position.xy;
  if (in.kind == IMAGE || (in.kind == STAR && in.shape.w < 0.0)) { return cleared_at(pixel).x; }
  if (in.kind == TREE_LINE) { return max(cleared_at(pixel).x, is_free(texel(in_frame(pixel)), 0, in.z)); }
  let q = in_frame(select(pixel - in.at, pixel, in.kind == WIRE)) - 0.5;
  let first = vec2i(floor(q));
  let part = q - floor(q);
  return mix(mix(is_free(first, 3, in.z), is_free(first + vec2i(1, 0), 2, in.z), part.x), mix(is_free(first + vec2i(0, 1), 1, in.z), is_free(first + vec2i(1, 1), 0, in.z), part.x), part.y);
}
@fragment
fn thing(in: Thing) -> @location(0) vec4f {
  let free = free_share(in);
  if (free <= 0.0) { return vec4f(0.0); }
  return laid(drawn_thing(in) * free);
}
