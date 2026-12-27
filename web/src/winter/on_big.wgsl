// How winter.wgsl reads a frame of the big renderer: triangle numbers and depth, four samples a pixel, and light that has not gone
// through the film curve yet. on_small.wgsl has the same functions for the other one.

@fragment
fn thing(in: Thing) -> @location(0) vec4f { return laid(drawn_thing(in)); }

@group(1) @binding(1) var source: texture_2d<f32>;
@group(1) @binding(2) var ids: texture_multisampled_2d<u32>;
@group(1) @binding(3) var depth: texture_depth_multisampled_2d;
@group(1) @binding(4) var mirror_distance: texture_2d<f32>;

/// The light of the picture at a pixel.
fn picture_at(pixel: vec2i) -> vec3f { return textureLoad(source, clamp(pixel, vec2i(0), vec2i(w.size) - 1), 0).rgb; }
/// What is written where that was `old` and is `next` now.
fn changed(pixel: vec2i, old: vec3f, next: vec3f) -> vec4f { return vec4f(next, 1.0); }
/// What is laid over the picture.
fn laid(c: vec4f) -> vec4f { return c; }

fn is_open(q: vec2i, k: i32) -> bool { return all(textureLoad(ids, clamp(q, vec2i(0), vec2i(w.drawn) - 1), k).xy == vec2u(0u)); }
/// How far the car that the ice mirrors at `q` is from the ice, metres; 0 where there is none.
fn mirrored_at(q: vec2f) -> f32 { return textureLoad(mirror_distance, clamp(vec2i(q * 0.5), vec2i(0), vec2i(textureDimensions(mirror_distance)) - 1), 0).x; }
/// Whether no part of the car stands before `z`, a depth of the screen.
fn is_before(q: vec2i, k: i32, z: f32) -> bool { return textureLoad(depth, q, k) <= z; }
/// Whether two samples far apart show the same triangle, or two of a finely cut surface.
fn is_same(q: vec2i) -> bool {
  if (all(textureLoad(ids, q, 0).xy == textureLoad(ids, q, 3).xy)) { return true; }
  let a = textureLoad(depth, q, 0);
  return abs(textureLoad(depth, q, 3) - a) < 0.0015 * a;
}

/// Only what is lacquered is `known`.
fn skin_at(q: vec2f, k: i32, d: vec3f) -> Skin {
  var s: Skin;
  let id = textureLoad(ids, texel(q), k).xy;
  let packed = id.x | (id.y << 16u);
  if (packed == 0u) { return s; }
  let at = (packed - 1u) * 3u;
  let a = vertices[indices[at]];
  s.material = a.material_part & 0xffffu;
  if (materials[s.material].coat <= 0.0) { return s; }
  let b = vertices[indices[at + 1u]];
  let c = vertices[indices[at + 2u]];
  let m = pose[a.material_part >> 16u];
  let o = (m * vec4f(a.x, a.y, a.z, 1.0)).xyz;
  let e1 = (m * vec4f(b.x, b.y, b.z, 1.0)).xyz - o;
  let e2 = (m * vec4f(c.x, c.y, c.z, 1.0)).xyz - o;
  let pv = cross(d, e2);
  let det = dot(e1, pv);
  let over = select(0.0, 1.0 / det, abs(det) > 1e-20);
  let tv = w.eye - o;
  let u = clamp(dot(tv, pv) * over, 0.0, 1.0);
  let v = clamp(dot(d, cross(tv, e1)) * over, 0.0, 1.0 - u);
  s.p = o + e1 * u + e2 * v;
  let na = oct_decode(a.normal);
  let nb = oct_decode(b.normal) - na;
  let nc = oct_decode(c.normal) - na;
  // Where the normals of a triangle cancel out there is none.
  let n = (m * vec4f(na + nb * u + nc * v, 0.0)).xyz;
  s.n = n / max(length(n), 1e-6);
  let bend = (dot(nb, nb) + dot(nc, nc)) / max(dot(e1, e1) + dot(e2, e2), 1e-12);
  s.turns = min(2.0 * sqrt(bend) * distance(s.p, w.eye) * w.pixel_angle / max(abs(dot(s.n, d)), 0.15), 1.5);
  s.n = select(s.n, -s.n, dot(s.n, d) > 0.0);
  s.known = true;
  return s;
}
