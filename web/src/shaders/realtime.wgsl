// Compute stages of the real-time renderer: mirror image, soft shadows, final shading.
@group(1) @binding(0) var ids: texture_multisampled_2d<u32>;
@group(1) @binding(1) var mirror_ids: texture_multisampled_2d<u32>;
/// Mirror image: premultiplied radiance and coverage, with a short mip chain.
@group(1) @binding(2) var mirror: texture_2d<f32>;
/// Distance from the floor to the mirrored surface, zero where there is none.
@group(1) @binding(3) var mirror_distance: texture_2d<f32>;
/// Light visibility, octahedral normal, view distance at half resolution.
@group(1) @binding(4) var shadow: texture_2d<f32>;
@group(1) @binding(5) var linear_clamp: sampler;
@group(1) @binding(6) var out_color: texture_storage_2d<rgba16float, write>;
@group(1) @binding(8) var probe: texture_2d<f32>;
@group(1) @binding(9) var out_probe: texture_storage_2d<rgba16float, write>;
@group(1) @binding(7) var out_distance: texture_storage_2d<r32float, write>;
/// Glass between the floor and the mirrored surface: light it adds, and lets through (alpha: its distance, see `GLASS_FAR`).
@group(1) @binding(10) var mirror_glass: texture_2d<f32>;
@group(1) @binding(11) var mirror_passed: texture_2d<f32>;

const SAMPLE_OFFSETS = array<vec2f, 4>(vec2f(0.375, 0.125), vec2f(0.875, 0.375), vec2f(0.125, 0.625), vec2f(0.625, 0.875));

// Threads run in lockstep, so a pixel that has nothing to do still waits for its neighbours. Every costly
// stage therefore works through a list of what is left to do, and never shades and traces at once.
struct Counter { groups: u32, y: u32, z: u32, count: atomic<u32> }
@group(2) @binding(0) var<storage, read_write> counters: array<Counter, 15>;
/// Per pixel: first item, number of items, covered samples (or VEILED). Then the lists.
@group(2) @binding(1) var<storage, read_write> work: array<u32>;
/// Per item: light so far times its share of the pixel (three halves), and how much of the lamps it sees. Before it is shaded, first
/// that share.
@group(2) @binding(2) var<storage, read_write> light_sums: array<vec2u>;
/// Once traced, a ray that met the car holds the hit: `p` its place in the triangle and its distance, `ng` the triangle,
/// `sigma` the width of the ray there, `spread` a random number. For a probe `item` is the texel, `weight.x` the gain;
/// for the car in the floor `item` is a place in `light_sums` of its own.
struct MirrorRay { p: vec3f, item: u32, r: vec3f, sigma: f32, weight: vec2u, ng: u32, spread: u32 }
@group(2) @binding(3) var<storage, read_write> mirror_rays: array<MirrorRay>;
/// Of baked_shares.wgsl, for `q_shadows` 2.
@group(2) @binding(4) var<storage, read> shares: array<vec2u>;

const ITEMS = 0u;
const RAYS = 1u;
const THIN = 2u;
const SHADOWS = 3u;
const PROBES = 4u;
const FILLS = 5u;
const MIRROR_SHADOWS = 6u;
/// Items again, by material: one list grows from the front of a shared space, the other from its back.
const PAINTED = 7u;
const OTHERS = 8u;
/// What is seen in mirrors, by its place in `mirror_rays`: rays that met the car, and the car in the floor. All three
/// lists use the space of RAYS, one after the other.
const PROBE_HITS = 9u;
const RAY_HITS = 10u;
const FLOOR_HITS = 11u;
/// What is woven or brushed, behind all other lists: it takes the long formula of `wide_light`, and a few such threads in a group
/// would make all the others wait. Whatever finds no room there goes to OTHERS.
const WOVEN = 12u;
/// Half-resolution texels that show paint, in the space of FILLS until that is needed; and the paint whose broad light those
/// texels cannot tell, behind WOVEN.
const SOFT_PAINT = 13u;
const EDGED_PAINT = 14u;

fn full_width() -> u32 { return u32(frame.resolution.x); }
fn half_width() -> u32 { return (u32(frame.resolution.x) + 1u) / 2u; }
fn capacity(list: u32) -> u32 {
  let size = vec2u(frame.resolution);
  let half = (size + 1u) / 2u;
  switch list {
    // A panel that is half there and fills the picture: two surfaces a pixel and more. The buffers grow for that time (`lists` in realtime.ts).
    case ITEMS, PAINTED, OTHERS: { return size.x * size.y * select(3u, 5u, (frame.tlas_flags & 4u) != 0u) / 2u; }
    case WOVEN, EDGED_PAINT: { return size.x * size.y / 4u; }
    case RAYS, THIN, RAY_HITS, FLOOR_HITS: { return size.x * size.y / 2u; }
    default: { return half.x * half.y; }
  }
}
fn list_start(name: u32) -> u32 {
  let list = select(name, FILLS, name == SOFT_PAINT);
  var at = u32(frame.resolution.x) * u32(frame.resolution.y);
  if (list > ITEMS) { at += capacity(ITEMS); }
  if (list > THIN) { at += capacity(THIN) + (min(list, PAINTED) - SHADOWS) * capacity(SHADOWS); }
  if (list >= WOVEN) { at += capacity(PAINTED) + select(0u, capacity(WOVEN), list == EDGED_PAINT); }
  return at;
}
fn append(list: u32, entry: u32) {
  let at = atomicAdd(&counters[list].count, 1u);
  if (at < capacity(list)) { work[list_start(list) + at] = entry; }
}
/// Entry `i` of a list, or MISS past its end.
fn entry(list: u32, i: u32) -> u32 {
  if (i >= min(atomicLoad(&counters[list].count), capacity(list))) { return MISS; }
  return work[list_start(list) + i];
}

/// Turns the counts into dispatch sizes.
@compute @workgroup_size(15)
fn count_groups(@builtin(global_invocation_id) id: vec3u) {
  counters[id.x].groups = (min(atomicLoad(&counters[id.x].count), capacity(id.x)) + 63u) / 64u;
}

/// Whether a pixel takes its turn this frame: every other one, and the rest in the next. Every second pair of frames goes the
/// other way round: strictly in turn, a picture that moves by one pixel a frame keeps step, and half of its points are
/// never shaded.
fn on_turn(p: vec2u) -> bool { return ((p.x + p.y + (frame.sample_index ^ (frame.sample_index >> 1u))) & 1u) == 0u; }
/// The pixel of its 2x2 block that a half-resolution texel looks at. It moves on every second frame, like all
/// that must not keep step with `on_turn`, so that blended frames show no blocks.
fn grid() -> vec2u { let k = frame.sample_index >> 1u; return vec2u((k ^ (k >> 1u)) & 1u, (k >> 1u) & 1u); }
/// Position on the half-resolution grid, for bilinear lookups.
fn on_grid(pixel: vec2f) -> vec2f { return (pixel - vec2f(grid())) * 0.5 - 0.5; }
/// The same pattern, moved on with every second frame.
fn this_pair(u: f32) -> f32 { return fract(u + f32((frame.sample_index >> 1u) & 1023u) * 0.61803399); }
/// The same pattern of rays, moved on from frame to frame.
fn this_frame(u: f32) -> f32 { return fract(u + f32(frame.sample_index & 1023u) * 0.61803399); }

fn unpack_id(v: vec2u) -> u32 { return v.x | (v.y << 16u); }

// ---------------------------------------------------------------- half-resolution mirror image

/// Whether any floor shows near a mirror pixel. The mirror image lies exactly over the floor that shows it,
/// so whatever the car hides, less the reach of the floor's blur, need not be shaded.
fn floor_in_sight(p: vec2i) -> bool {
  let limit = vec2i(textureDimensions(ids)) - 1;
  let at = p * 2;
  for (var k = 0; k < 4; k++) {
    if (textureLoad(ids, min(at + vec2i(k & 1, k >> 1), limit), k).x + textureLoad(ids, min(at + vec2i(k & 1, k >> 1), limit), k).y == 0u) { return true; }
  }
  for (var j = -2; j <= 2; j++) {
    for (var i = -2; i <= 2; i++) {
      let id = textureLoad(ids, clamp(at + vec2i(i, j) * 14, vec2i(0), limit), 0).xy;
      if (id.x + id.y == 0u) { return true; }
    }
  }
  return false;
}

/// Surface under sample `k` of a mirror texel, seen from below the floor.
struct MirrorPixel { s: Surface, d: vec3f, t: f32 }
fn mirror_pixel(id: vec2u, packed: u32, k: u32) -> MirrorPixel {
  var m: MirrorPixel;
  m.d = mirror_ray(id, k);
  let hit = hit_triangle(packed - 1u, frame.eye * BELOW, m.d);
  m.s = surface_at(hit.triangle, hit.u, hit.v, m.d, frame.pixel_angle * 2.0 * hit.t);
  m.t = hit.t;
  return m;
}
/// From above the floor to below it.
const BELOW = vec3f(1.0, -1.0, 1.0);
fn mirror_ray(id: vec2u, k: u32) -> vec3f { return camera_ray((vec2f(id) + SAMPLE_OFFSETS[k]) * 2.0) * BELOW; }
fn mirror_sample(id: vec2u) -> vec2u {
  for (var k = 0u; k < 4u; k++) {
    let packed = unpack_id(textureLoad(mirror_ids, id, k).xy);
    if (packed != 0u) { return vec2u(packed, k); }
  }
  return vec2u(0u);
}
struct MirrorGlass { added: vec3f, passed: vec3f, distance: f32 }
fn mirror_glass_at(id: vec2u) -> MirrorGlass {
  if (textureDimensions(mirror_glass).x <= 1u) { return MirrorGlass(vec3f(0.0), vec3f(1.0), 0.0); }
  let passed = textureLoad(mirror_passed, id, 0);
  return MirrorGlass(textureLoad(mirror_glass, id, 0).rgb, passed.rgb, (1.0 - passed.a) * GLASS_FAR);
}

/// Four samples give clean outlines at a quarter of the pixels; at most two surfaces under them are shaded, by
/// `shade_hits`. Their light gathers in `light_sums` behind the shadows, and `lay_mirror` puts the texel together.
@compute @workgroup_size(8, 8)
fn plan_mirror(@builtin(global_invocation_id) thread: vec3u) {
  let id = thread.xy;
  if (any(id >= textureDimensions(mirror_ids))) { return; }
  let texels = capacity(SHADOWS);
  let at = id.x + id.y * half_width();
  light_sums[at] = vec2u(0u);
  light_sums[at + texels] = vec2u(0u);
  let glass = mirror_glass_at(id);
  let empty = mirror_sample(id).x == 0u;
  // Most texels show nothing, wherever the floor is.
  if ((empty && glass.distance <= 0.0 && all(glass.added <= vec3f(0.0)) && all(glass.passed >= vec3f(1.0))) || !floor_in_sight(vec2i(id))) {
    textureStore(out_color, id, vec4f(0.0));
    textureStore(out_distance, id, vec4f(0.0));
    return;
  }
  if (empty) {
    textureStore(out_color, id, vec4f(glass.added, 1.0 - luminance(glass.passed)));
    textureStore(out_distance, id, vec4f(glass.distance));
    return;
  }
  // Which of the two surfaces each sample shows; NEITHER where the floor has faded out.
  const NEITHER = 2u;
  var shows: array<u32, 4>;
  var samples: array<f32, 3>;
  var seen: array<u32, 4>;
  var normals: array<vec3f, 4>;
  var hits: array<Hit, 2>;
  var rays: array<vec3f, 2>;
  var near = glass.distance;
  var count = 0u;
  // The first sample on a surface speaks for the whole of it. Neighbours and frames start with different ones, or a
  // bright line thinner than a texel runs through the floor as a string of beads. Along a row two of them take turns:
  // that pattern the floor takes out (`FLOOR_ASIDE`). With four in turn every edge had teeth, with one it flickered.
  let lead = 2u * id.x + id.y + frame.sample_index;
  for (var k = 0u; k < 4u; k++) {
    let place = (k + lead) & 3u;
    let weight = weight_at(id, place);
    seen[k] = unpack_id(textureLoad(mirror_ids, id, place).xy);
    if (weight == 0.0) { seen[k] = 0u; }
    if (seen[k] == 0u) { continue; }
    var known = false;
    for (var j = 0u; j < k; j++) { if (seen[j] == seen[k]) { shows[k] = shows[j]; known = true; } }
    if (!known) {
      let d = mirror_ray(id, place);
      let hit = hit_triangle(seen[k] - 1u, frame.eye * BELOW, d);
      let n = surface_at(hit.triangle, hit.u, hit.v, d, frame.pixel_angle * 2.0 * hit.t).n;
      let to_floor = frame.eye.y / max(d.y, 1e-4);
      let distance = max(hit.t - to_floor, 1e-3);
      near = select(near, distance, near <= 0.0 || distance < near);
      normals[k] = n;
      // Neighbouring triangles of one smooth surface share their light as well.
      for (var j = 0u; j < k; j++) { if (seen[j] != 0u && (count > 1u || dot(normals[j], n) > 0.94)) { shows[k] = shows[j]; known = true; } }
      if (!known) {
        shows[k] = NEITHER;
        if (floor_fade(frame.eye * BELOW + d * to_floor) > 0.0) {
          shows[k] = count;
          hits[count] = hit;
          rays[count] = d;
          count++;
        }
      }
    }
    samples[shows[k]] += weight;
  }
  for (var j = 0u; j < count; j++) {
    let share = vec3f(samples[j]);
    met(FLOOR_HITS, at * 2u + j, hits[j], at + texels * (j + 1u), rays[j], frame.pixel_angle * 2.0 * hits[j].t, vec2u(pack2x16float(share.xy), pack2x16float(vec2f(share.z, 0.0))), 0.0);
  }
  // The last number marks a texel for `lay_mirror`; `add_light` keeps it.
  light_sums[at + texels] = vec2u(0u, pack2x16float(vec2f(0.0, 1.0)));
  light_sums[at + texels * 2u] = vec2u(0u);
  textureStore(out_distance, id, vec4f(near));
  // No shadow ray yet.
  textureStore(out_color, id, vec4f(-1.0, 0.0, 0.0, 1.0));
  if (frame.q_shadows == 1u && on_turn(id)) { append(MIRROR_SHADOWS, at); }
}

@compute @workgroup_size(8, 8)
fn lay_mirror(@builtin(global_invocation_id) thread: vec3u) {
  let id = thread.xy;
  if (any(id >= textureDimensions(mirror_ids))) { return; }
  let texels = capacity(SHADOWS);
  let at = id.x + id.y * half_width();
  let first = light_sums[at + texels];
  let marked = unpack2x16float(first.y);
  if (marked.y == 0.0) { return; }
  let second = light_sums[at + texels * 2u];
  let light = vec3f(unpack2x16float(first.x), marked.x) + vec3f(unpack2x16float(second.x), unpack2x16float(second.y).x);
  var covered = 0.0;
  for (var k = 0u; k < 4u; k++) { if (any(textureLoad(mirror_ids, id, k).xy != vec2u(0u))) { covered += weight_at(id, k); } }
  let glass = mirror_glass_at(id);
  textureStore(out_color, id, vec4f(light * glass.passed + glass.added, mix(1.0 - luminance(glass.passed), 1.0, covered)));
}

/// Average over the neighbourhood that shares this surface, or failing that over whatever lies near it. There, faces that look down
/// count as dark to one that does not: the glow lights them, not it. Lent their light, the rear of the gearbox flashed in the floor.
fn mirror_shadow(id: vec2u, n: vec3f, t: f32) -> f32 {
  let size = vec2i(textureDimensions(shadow));
  let oct = encode_oct(n);
  var close = vec2f(0.0);
  var loose = vec2f(0.5, 1.0) * 1e-3;
  let down = smoothstep(0.35, 0.85, -n.y);
  for (var j = -2; j <= 2; j++) {
    for (var i = -3; i <= 3; i++) {
      let q = vec2i(id) + vec2i(i, j);
      if (any(q < vec2i(0)) || any(q >= size)) { continue; }
      let c = textureLoad(shadow, q, 0);
      if (c.x < 0.0 || c.w <= 0.0) { continue; }
      let dn = c.yz - oct;
      let near = exp(-abs(c.w - t) * 20.0);
      let glowing = max(smoothstep(0.35, 0.85, -decode_oct(c.yz).y) - down, 0.0);
      loose += vec2f(c.x * (1.0 - glowing), 1.0) * near;
      close += vec2f(c.x, 1.0) * near * exp(-dot(dn, dn) * 30.0);
    }
  }
  return select(loose.x / loose.y, close.x / close.y, close.y > 0.2);
}

@compute @workgroup_size(8, 8)
fn shrink_mirror(@builtin(global_invocation_id) id: vec3u) {
  let size = max(textureDimensions(mirror) / 2u, vec2u(1u));
  if (any(id.xy >= size)) { return; }
  let uv = (vec2f(id.xy) + 0.5) / vec2f(size);
  let texel = 0.5 / vec2f(size);
  var sum = vec4f(0.0);
  for (var k = 0u; k < 4u; k++) {
    let o = vec2f(f32(k & 1u), f32(k >> 1u)) * 2.0 - 1.0;
    sum += textureSampleLevel(mirror, linear_clamp, uv + o * texel, 0.0);
  }
  textureStore(out_color, id.xy, sum * 0.25);
}

// ---------------------------------------------------------------- half-resolution soft shadows

/// The checkerboard of the half-resolution grid. It moves on in every second frame, as the rays do: the pixels
/// of either colour of the full-resolution checkerboard are shaded in odd or in even frames only (`can_skip`),
/// and with other shadows for each of them that checkerboard would show.
fn half_turn(id: vec2u) -> u32 { return (id.x + id.y + (frame.sample_index >> 1u)) & 3u; }

/// A surface seen by a half-resolution texel, and the ray towards it.
struct HalfPixel { s: Surface, d: vec3f, t: f32, floor: bool }
fn half_pixel(id: vec2u) -> HalfPixel {
  return seen_at(unpack_id(textureLoad(ids, id * 2u + grid(), 3).xy), frame.eye, camera_ray(vec2f(id * 2u + grid()) + SAMPLE_OFFSETS[3]));
}
/// What the ray `d` from the eye meets: the triangle a raster pass found there, or the floor.
fn seen_at(packed: u32, eye: vec3f, d: vec3f) -> HalfPixel {
  var h: HalfPixel;
  h.d = d;
  if (packed == 0u) {
    h.floor = true;
    h.t = -eye.y / min(d.y, -1e-6);
    h.s.p = eye + d * h.t;
    h.s.n = vec3f(0.0, 1.0, 0.0);
    h.s.ng = h.s.n;
  } else {
    let hit = hit_triangle(packed - 1u, eye, d);
    h.s = surface_at(hit.triangle, hit.u, hit.v, d, 0.0);
    h.t = hit.t;
  }
  return h;
}

/// Whether a half-resolution texel lies well inside one smooth surface.
fn broad(id: vec2u, n: vec3f, part: u32) -> bool {
  let limit = vec2i(textureDimensions(ids)) - 1;
  for (var k = 0; k < 4; k++) {
    let packed = unpack_id(textureLoad(ids, clamp(vec2i(id * 2u + grid()) + (vec2i(k & 1, k >> 1) * 2 - 1) * 6, vec2i(0), limit), 3).xy);
    if (packed == 0u) { return false; }
    let v = vertices[indices[(packed - 1u) * 3u]];
    if (v.material_part >> 16u != part || dot(normalize(transform_normal(pose[part], oct_decode(v.normal))), n) < 0.97) { return false; }
  }
  return true;
}

/// Position and normal everywhere; on a checkerboard shadow rays take one half and mirror rays the other.
/// Broad surfaces make do with every second of those shadow rays.
/// A negative visibility marks what is left for `fill_shadows`.
@compute @workgroup_size(8, 8)
fn plan_shadows(@builtin(global_invocation_id) thread: vec3u) {
  let id = thread.xy;
  if (any(id * 2u >= vec2u(frame.resolution))) { return; }
  let h = half_pixel(id);
  textureStore(out_probe, id, vec4f(0.0, 0.0, 0.0, -1.0));
  // On polished black the floor's own shadow is invisible; matte floors need it.
  if (h.floor && (frame.floor_kind == 0u || h.d.y >= -1e-4 || floor_fade(h.s.p) <= 0.0)) {
    textureStore(out_color, id, vec4f(1.0, 0.0, 0.0, 0.0));
    return;
  }
  if (!h.floor && materials[h.s.material].kind == KIND_PAINT) { append(SOFT_PAINT, id.x + id.y * half_width()); }
  // Without rays everything lies in the light.
  textureStore(out_color, id, vec4f(select(1.0, -1.0, frame.q_shadows == 1u || (h.floor && frame.q_shadows == 2u)), encode_oct(h.s.n), h.t));
  let at = id.x + id.y * half_width();
  let turn = half_turn(id);
  if ((turn & 1u) == 0u) {
    if ((frame.q_shadows == 1u || (h.floor && frame.q_shadows == 2u)) && (turn == 0u || h.floor || !broad(id, h.s.n, h.s.part))) { append(SHADOWS, at); }
  }
  else if (!h.floor) {
    if (frame.q_reflections == 0u || !probe_wanted(h.s)) { textureStore(out_probe, id, vec4f(0.0)); }
    else { append(PROBES, at); }
  }
}

/// A number of its own for every half-resolution texel that has a ray.
fn on_checkerboard(id: vec2u) -> f32 {
  // Folded so that every 8x8 block runs through the whole pattern on the sparse grid of `plan_shadows`,
  // and twice on the checkerboard.
  let phase = vec2u(((id.x >> 2u) & 1u) * 2u + (((id.y >> 2u) ^ (id.x >> 1u) ^ id.y) & 1u), id.y);
  // Neighbouring blocks shift the pattern by a fraction of its step, so a wide average sees new directions.
  return interleaved(phase) + (interleaved(id >> vec2u(2u)) - 0.5) / 16.0;
}

/// Every shadow ray but those of `shade_hits`: for the half-resolution texels of `plan_shadows` and `fill_shadows`, for
/// surfaces too thin to have one of those (`light_sums` keeps what they see), and for the mirrored car on a checkerboard
/// (kept in its image until `lay_mirror` needs that, and from frame to frame by `remember_shadows`). The bound images tell which. One pipeline, because each holds the
/// lamps and the ray loop, and the browser keeps only 6 MB of them.
@compute @workgroup_size(64)
fn trace_shadows(@builtin(global_invocation_id) thread: vec3u, @builtin(local_invocation_index) own_lane: u32) {
  lane = own_lane;
  let in_floor = textureDimensions(mirror_ids).x > 1u;
  let thin = textureDimensions(probe).x > 1u;
  let list = select(select(select(FILLS, SHADOWS, textureDimensions(out_probe).x > 1u), THIN, thin), MIRROR_SHADOWS, in_floor);
  let at = entry(list, thread.x);
  if (at == MISS) { return; }
  var id = vec2u(at % half_width(), at / half_width());
  var eye = frame.eye;
  var packed: u32;
  var d: vec3f;
  var u: f32;
  if (in_floor) {
    let first = mirror_sample(id);
    packed = first.x;
    eye *= BELOW;
    d = mirror_ray(id, first.y);
    // Every other texel is empty: halved coordinates run through the whole pattern.
    u = interleaved(vec2u(id.x / 2u, id.y));
  } else {
    var k = 3u;
    if (thin) {
      let item = work[list_start(ITEMS) + at];
      let pixel = item & 0x7fffffu;
      id = vec2u(pixel % full_width(), pixel / full_width());
      k = (item >> 23u) & 3u;
      u = interleaved(id);
    } else {
      u = on_checkerboard(id);
      id = id * 2u + grid();
    }
    packed = unpack_id(textureLoad(ids, id, k).xy);
    d = camera_ray(vec2f(id) + SAMPLE_OFFSETS[k]);
  }
  let half = !in_floor && !thin;
  // Half-resolution texels move on with every second frame, the others with every one.
  u = fract(u + f32((frame.sample_index >> select(0u, 1u, half)) & 1023u) * 0.61803399);
  let h = seen_at(packed, eye, d);
  var surface = MATTE;
  if (!h.floor) { surface = response_of(h.s.material, -d); }
  // Shaded bronze sees two or three lamps: a choice among every second point misses them half the time, and one ray
  // flickers on so even a surface.
  let bronze = !h.floor && h.s.material == MAT_WHEEL_BRONZE_SATIN;
  on_wheel = 0u;
  if (!h.floor) { light_wheel(h.s); }
  if (bronze) { surface.diffuse += surface.f0 * rim_matt(h.s) / PI; }
  if (in_floor) { glow_share = glow_mirrored(h.s.n.y); }
  let rays = select(1u, 2u, bronze);
  var seen = 0.0;
  for (var k = 0u; k < rays; k++) {
    seen += sampled_visibility(h.s.p, h.s.n, h.s.ng, fract(u + 0.5 * f32(k)), surface, select(2u, 1u, bronze)) / f32(rays);
  }
  if (thin) { light_sums[at].y = pack2x16float(vec2f(0.0, seen)); }
  else { textureStore(out_color, vec2u(at % half_width(), at / half_width()), vec4f(seen, encode_oct(h.s.n), h.t)); }
}

@compute @workgroup_size(64)
fn trace_probes(@builtin(global_invocation_id) thread: vec3u, @builtin(local_invocation_index) own_lane: u32) {
  lane = own_lane;
  let at = entry(PROBES, thread.x);
  if (at == MISS) { return; }
  let id = vec2u(at % half_width(), at / half_width());
  take_turn(id);
  let h = half_pixel(id);
  let r = above(reflect(h.d, h.s.n), h.s.ng);
  let glass = h.s.material == MAT_MIRROR_GLASS;
  let hit = trace_mirrored(offset_origin(h.s.p, h.s.ng, r), r, glass);
  if (hit.triangle != MISS && hit.t * -r.y <= h.s.p.y) {
    let gain = max(schlick(0.04, dot(h.s.n, -h.d)), luminance(materials[h.s.material].f0) * 0.5);
    met(PROBE_HITS, thread.x, hit, at, r, frame.pixel_angle * hit.t * 2.0, vec2u(bitcast<u32>(gain), select(0u, 1u, glass)), fract(on_checkerboard(id) + f32((frame.sample_index >> 1u) & 1023u) * 0.61803399));
  } else { textureStore(out_probe, id, vec4f(0.0)); }
}

/// The pane that the last mirror ray came upon from outside, or from the engine bay.
var<private> pane: u32;

/// From `p` towards the tube overhead that the direction `d` comes closest to.
fn to_tube(p: vec3f, d: vec3f) -> vec3f {
  let l = frame.lights[0];
  var q = clamp(intersect_light(l, p, d).q, vec2f(-0.999), vec2f(0.999));
  let tubes = max(l.weave.xy, vec2f(1.0));
  q = select(q, (floor((q * 0.5 + 0.5) * tubes) + 0.5) / tubes * 2.0 - 1.0, l.weave.xy > vec2f(0.0));
  return normalize(l.center + l.axis_u * (q.x * l.half_u) + l.axis_v * (q.y * l.half_v) - p);
}

/// What a mirror ray meets. From inside a lamp or the cabin a pane is no obstacle: the ray goes on to what is outside.
/// From outside it ends at the pane, which is black in a mirror, unless it is to go `beyond` it. Panes have two faces, and the inner one
/// of the engine cover looks into the bay: from there every ray came upon it "from outside", and the lacquered brace mirrored no lamp.
/// Nothing but the tubes stands out there. The lamps are looked up with a blur, so the second ray goes to the tube itself: where the
/// cover hides it the pane stays black, or gloss deep in the bay mirrors a tube that it cannot see.
fn trace_mirrored(o: vec3f, towards: vec3f, beyond: bool) -> Hit {
  through_glass = false;
  pane = MISS;
  var d = towards;
  var hit: Hit;
  var in_bay = false;
  loop {
    let before = hit;
    hit = trace(o, d, 12.0, false);
    if (in_bay) {
      if (hit.triangle != MISS) { hit = before; }
      break;
    }
    if (through_glass || hit.triangle == MISS) { break; }
    let v = vertices[indices[hit.triangle * 3u]];
    if (materials[v.material_part & 0xffffu].glass <= 0.0) { break; }
    let n = transform_normal(pose[v.material_part >> 16u], oct_decode(v.normal));
    if (dot(n, d) <= 0.0) {
      pane = hit.triangle;
      in_bay = !beyond && (v.material_part & 0xffffu) == MAT_ENGINE_GLASS && n.y < -0.1;
      if (in_bay) { d = to_tube(o, d); } else if (!beyond) { break; }
    }
    through_glass = true;
  }
  return hit;
}

/// Leaves a hit to `shade_hits`.
fn met(list: u32, ray: u32, hit: Hit, item: u32, r: vec3f, cone: f32, weight: vec2u, u: f32) {
  mirror_rays[ray] = MirrorRay(vec3f(hit.u, hit.v, hit.t), item, r, cone, weight, hit.triangle, bitcast<u32>(u));
  work[list_start(RAYS) + atomicAdd(&counters[list].count, 1u)] = ray;
}

fn add_light(item: u32, light: vec3f) {
  let so_far = light_sums[item];
  let blue = unpack2x16float(so_far.y);
  let color = vec3f(unpack2x16float(so_far.x), blue.x) + light;
  light_sums[item] = vec2u(pack2x16float(color.xy), pack2x16float(vec2f(color.z, blue.y)));
}

/// Metal rougher than this blurs a reflection by more than a half-resolution pixel.
const SATIN = 0.014;

/// Whether a surface is polished enough to mirror the car at half resolution.
fn probe_wanted(s: Surface) -> bool {
  let base = materials[s.material];
  // Mirror-bright metal shows its reflections at full strength, so it always gets full-resolution rays.
  let alpha = select(max(base.alpha.x, base.alpha.y), base.coat_alpha, base.coat > 0.0);
  // Mirror glass needs only the distance, for its motion.
  if (s.material == MAT_MIRROR_GLASS) { return true; }
  if (alpha >= 0.06 || (base.coat <= 0.0 && (alpha < SATIN || all(base.f0 <= vec3f(0.0))))) { return false; }
  return true;
}

/// The other half of the checkerboard takes the mean of its neighbours, which the blur would form anyway;
/// texels with hardly any neighbour on their own surface get rays.
@compute @workgroup_size(8, 8)
fn fill_shadows(@builtin(global_invocation_id) thread: vec3u) {
  let limit = vec2i(textureDimensions(shadow)) - 1;
  let p = vec2i(thread.xy);
  if (any(p > limit)) { return; }
  let own = textureLoad(shadow, p, 0);
  if (own.x >= 0.0 || own.w <= 0.0) { textureStore(out_color, p, own); return; }
  let odd = array<vec2i, 8>(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1), vec2i(2, 1), vec2i(-2, -1), vec2i(-1, 2), vec2i(1, -2));
  let even = array<vec2i, 8>(vec2i(1, 1), vec2i(-1, -1), vec2i(2, 0), vec2i(-2, 0), vec2i(0, 2), vec2i(0, -2), vec2i(3, -1), vec2i(-3, 1));
  let is_odd = (half_turn(thread.xy) & 1u) == 1u;
  var sum = 0.0;
  var count = 0.0;
  for (var k = 0; k < 8; k++) {
    let c = textureLoad(shadow, clamp(p + select(even[k], odd[k], is_odd), vec2i(0), limit), 0);
    let dn = c.yz - own.yz;
    if (c.x >= 0.0 && c.w > 0.0 && dot(dn, dn) < 0.02 && abs(c.w - own.w) < 0.03 * own.w) { sum += c.x; count += 1.0; }
  }
  if (count >= 3.0) { textureStore(out_color, p, vec4f(sum / count, own.yzw)); return; }
  append(FILLS, thread.x + thread.y * half_width());
}

/// Where a half-resolution texel sits in space.
fn half_position(p: vec2i, t: f32) -> vec3f { return camera_ray(vec2f(p * 2) + vec2f(grid()) + SAMPLE_OFFSETS[3]) * t; }
fn decode_oct(e: vec2f) -> vec3f {
  let v = vec3f(e, 1.0 - abs(e.x) - abs(e.y));
  let k = max(-v.z, 0.0);
  return normalize(vec3f(v.xy - k * select(vec2f(-1.0), vec2f(1.0), v.xy >= vec2f(0.0)), v.z));
}

/// Averages one full period of the interleaved pattern along x or y, stopping at edges. The second
/// round takes every other texel and so covers twice the width, the third every fourth. Which round it is, the
/// size of the otherwise unused `mirror_distance` tells: the step, by one for x or two for y (one pipeline for all six).
@compute @workgroup_size(8, 8)
fn blur_shadows(@builtin(global_invocation_id) id: vec3u) {
  let size = vec2i(textureDimensions(shadow));
  let p = vec2i(id.xy);
  if (any(p >= size)) { return; }
  let center = textureLoad(shadow, p, 0);
  if (center.w <= 0.0) { textureStore(out_color, p, center); return; }
  let round = vec2i(textureDimensions(mirror_distance));
  let axis = select(vec2i(0, 1), vec2i(1, 0), round.y == 1) * round.x;
  // Two boxes of four make a tent: smooth, and still free of the pattern.
  let kernel = array<f32, 4>(4.0, 3.0, 2.0, 1.0);
  let n = decode_oct(center.yz);
  let here = half_position(p, center.w);
  // Little of the light gets into the cabin, so its few lucky rays are averaged over a wider area.
  if (round.x == 4 && !in_cabin_light(frame.eye + here)) { textureStore(out_color, p, center); return; }
  let reach = 1.0 / (center.w * frame.pixel_angle * 2.5 * f32(round.x) + 0.0004);
  var sum = center.x * 4.0;
  var weight = 4.0;
  for (var k = -3; k <= 3; k++) {
    if (k == 0) { continue; }
    let q = clamp(p + axis * k, vec2i(0), size - 1);
    let c = textureLoad(shadow, q, 0);
    let dn = c.yz - center.yz;
    // Distance from the tangent plane, not in depth: slanted surfaces blur as well as facing ones.
    let off = abs(dot(n, half_position(q, c.w) - here)) * reach;
    let w = kernel[abs(k)] * saturate1(1.5 - off) * exp(-dot(dn, dn) * 12.0) * step(1e-6, c.w);
    sum += c.x * w;
    weight += w;
  }
  textureStore(out_color, p, vec4f(sum / weight, center.yzw));
}

/// Visibility at full resolution: the nearest half-resolution texels that lie on the same surface.
/// Bevels and wires too thin to have any ask for rays of their own (negative) if they fill most of the
/// pixel (`major`), otherwise they take the closest thing around.
/// Instead of the number of covered samples in `work`: something is half there, and they do not count alike.
const VEILED = 7u;
/// Where parts are half there the texels around a pixel show now one and now the other: then it looks two or three texels far for its own.
var<private> search = false;
fn shadow_at(pixel: vec2f, p: vec3f, n: vec3f, t: f32, major: bool) -> f32 {
  let q = on_grid(pixel);
  let base = vec2i(floor(q));
  let f = q - floor(q);
  let oct = encode_oct(n);
  let limit = vec2i(textureDimensions(shadow)) - 1;
  let here = p - frame.eye;
  let reach = 1.0 / (t * frame.pixel_angle * 3.0 + 0.0005);
  var sum = 0.0;
  var weight = 0.0;
  var loose = vec2f(0.6, 1.0) * 1e-3;
  for (var k = 0; k < select(4, 16, search); k++) {
    let o = select(vec2i(k & 1, k >> 1), vec2i(k & 3, k >> 2) - 1, search);
    let at = clamp(base + o, vec2i(0), limit);
    let c = textureLoad(shadow, at, 0);
    if (c.w <= 0.0) { continue; }
    loose += vec2f(c.x, 1.0) * exp(-abs(c.w - t) * 20.0);
    let bilinear = select(0.0, mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y)), all(o == (o & vec2i(1)))) + 0.02;
    let dn = c.yz - oct;
    let w = bilinear * exp(-dot(dn, dn) * 10.0) * saturate1(1.5 - abs(dot(n, half_position(at, c.w) - here)) * reach);
    sum += c.x * w;
    weight += w;
  }
  if (weight > select(0.06, 0.01, search)) { return sum / weight; }
  return select(loose.x / loose.y, -1.0, major);
}

/// A corner that sees nothing at all is most often stuck in another part: the end of a tube in its joint. Its dark must
/// not run along the whole tube, so it counts for little beside others.
fn weights(k: vec3u, u: f32, v: f32) -> vec3f {
  let w = vec3f(1.0 - u - v, u, v) * select(vec3f(0.04), vec3f(1.0), (k >> vec3u(24u)) != vec3u(0u));
  return w / (w.x + w.y + w.z);
}
/// Some closed parts are modelled inside out: their corners looked inwards and saw nothing. Whoever sees such a facet from
/// behind, along `d`, stands outside; it gets a middling share then. All else that sees nothing is dark.
fn inside_out(tri: u32, k: vec3u, d: vec3f) -> bool {
  if (((k.x | k.y | k.z) >> 24u) != 0u) { return false; }
  let a = vertices[indices[tri * 3u]];
  let n = oct_decode(a.normal) + oct_decode(vertices[indices[tri * 3u + 1u]].normal) + oct_decode(vertices[indices[tri * 3u + 2u]].normal);
  return dot(transform_normal(pose[a.material_part >> 16u], n), d) > 0.0;
}
/// What the corners of a triangle know: which share of the light arrives, and how open the place is.
fn share_at(tri: u32, u: f32, v: f32, d: vec3f) -> f32 {
  let k = vec3u(shares[indices[tri * 3u]].x, shares[indices[tri * 3u + 1u]].x, shares[indices[tri * 3u + 2u]].x);
  let c = mat3x4f(unpack4x8unorm(k.x), unpack4x8unorm(k.y), unpack4x8unorm(k.z)) * weights(k, u, v);
  // The lamps in the cabin are taken for seen from everywhere they reach.
  let cabin = square(c.y) + square(c.z) * square(frame.cabin_light);
  let studio = 1.0 - square(c.y) - square(c.z);
  if (inside_out(tri, k, d)) { return 0.5; }
  return (c.x * studio + cabin) / max(studio + cabin, 1e-3);
}
/// The sky from the corners of the surface being shaded, how much each corner counts, and how free it is downwards.
var<private> skies = vec3u(0u);
var<private> corner_weights = vec3f(0.0);
var<private> free_below = 0.0;
fn look_around(tri: u32, u: f32, v: f32, d: vec3f) {
  let a = shares[indices[tri * 3u]];
  let b = shares[indices[tri * 3u + 1u]];
  let c = shares[indices[tri * 3u + 2u]];
  let k = vec3u(a.x, b.x, c.x);
  corner_weights = weights(k, u, v);
  free_below = dot(corner_weights, vec3f(k >> vec3u(24u)) / 255.0);
  skies = vec3u(a.y, b.y, c.y);
  // Every second field, so half of the light of any lamp.
  if (inside_out(tri, k, d)) { skies = vec3u(0x15555555u); free_below = 0.3; }
}
/// How much of what comes along the mirrored ray `r` gets here.
fn free_towards(r: vec3f) -> f32 {
  return mix(free_below, smoothstep(0.15, 0.85, dot(corner_weights, sky_seen(skies, r))), smoothstep(-0.12, 0.0, r.y));
}
/// The same for a satin surface, which mirrors a cone of `wide` (tangent) around `r`.
fn free_around(r: vec3f, wide: f32) -> f32 {
  let a = any_tangent(r) * wide;
  let b = cross(r, a);
  return (free_towards(r) * 2.0 + free_towards(normalize(r + a)) + free_towards(normalize(r - a)) + free_towards(normalize(r + b)) + free_towards(normalize(r - b))) / 6.0;
}

/// Light that is partly blocked bounces on between surfaces of the same colour (Jimenez 2016).
fn with_bounce(visible: f32, m: Material) -> vec3f {
  var albedo = min(m.diffuse + m.a.f0 + m.b.f0 + m.c.f0, vec3f(0.9));
  // The satin of crinkle paint throws light out of the bay, not onto the next fold.
  if (m.kind == KIND_WRINKLE) { albedo = m.diffuse; }
  return visible / (1.0 - 0.5 * albedo * (1.0 - visible)) + (1.0 - visible) * albedo * 0.02;
}

// ---------------------------------------------------------------- broad light of paint at half resolution

/// Pigment and flakes answer the lamps over so wide a lobe that their light hardly changes from pixel to pixel, but it is the dearest
/// thing on the car: 44 lamp points and the glow of the floor. So every half-resolution texel works it out for its surface, for flakes
/// that all shine alike, and pixels on the same surface read it between those texels. Each pixel keeps its own grain and single flake, its
/// shade, and all that the lacquer mirrors. Creases, rims and gaps, where the texels around do not belong together, work out their own.
/// `matt`: the pigment. `glow`: the flakes. Of that `floor` came from below, `flank` from what `flake_light` adds (`flake_flank`).
struct Broad { matt: vec3f, glow: vec3f, floor: f32, flank: f32, known: f32 }
/// Farthest apart that two packed normals may lie, squared: about one and a half degrees, a seventh of the lobe of the flakes.
const SAME_PAINT = 0.0004;
/// Seen flatter than the first cosine they must lie closer, in step with it; flatter than the second no two are alike. There the light falls
/// from bright to nothing within a pixel: the front edge of the roof blinked.
const FLAT_PAINT = vec2f(0.15, 0.04);
/// Share of the four texels around that must know.
const KNOWN_PAINT = 0.55;
/// The four texels around a pixel. They lie in the places of the mirrored panes, which no other pass of this image needs.
fn broad_at(pixel: vec2f, p: vec3f, n: vec3f, t: f32, part: u32) -> Broad {
  let q = on_grid(pixel);
  let base = vec2i(floor(q));
  let f = q - floor(q);
  let oct = encode_oct(n);
  let limit = vec2i(textureDimensions(mirror_glass)) - 1;
  let here = p - frame.eye;
  let reach = 1.0 / (t * frame.pixel_angle * 3.0 + 0.0005);
  var sum: Broad;
  let facing = -dot(n, normalize(here));
  if (limit.x < 1 || facing < FLAT_PAINT.y) { return sum; }
  let alike = SAME_PAINT * square(min(facing / FLAT_PAINT.x, 1.0));
  for (var k = 0; k < select(4, 16, search); k++) {
    let o = select(vec2i(k & 1, k >> 1), vec2i(k & 3, k >> 2) - 1, search);
    let at = clamp(base + o, vec2i(0), limit);
    let matt = textureLoad(mirror_glass, at, 0);
    if (u32(matt.a) != part + 1u) { continue; }
    let c = textureLoad(shadow, at, 0);
    if (oct_apart(c.yz, oct) > alike || abs(dot(n, half_position(at, c.w) - here)) * reach > 1.0) { continue; }
    let glow = textureLoad(mirror_passed, at, 0);
    let w = select(0.05, mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y)), all(o == (o & vec2i(1))));
    sum.matt += matt.rgb * w;
    sum.glow += glow.rgb * w;
    let flank = floor(glow.a / 64.0);
    sum.floor += (glow.a - flank * 64.0) / 63.0 * w;
    sum.flank += flank / 31.0 * w;
    sum.known += w;
  }
  let whole = 1.0 / max(sum.known, 1e-3);
  return Broad(sum.matt * whole, sum.glow * whole, sum.floor * whole, sum.flank * whole, select(sum.known, sum.known * 12.0, search));
}
/// How the flakes of this pixel answer the lamps, and what only `flake_light` knows (flanks, strips at nose and tail), against flakes that
/// all shine alike under smooth lacquer. That second light goes through the lacquer along the way of the one flake that stands for the
/// pixel, and is gone where that flake looks below the surface: the dark specks of paint at a glancing angle.
struct OwnFlakes { lamps: vec3f, flanks: vec3f }
fn own_flakes(m: Material, s: Surface, flake: vec3f, v: vec3f, flank: f32) -> OwnFlakes {
  let nv = saturate1(dot(m.n, v));
  let x = 1.0 - nv;
  let x5 = x * x * x * x * x;
  var alike = m.b;
  alike.f0 = flake;
  alike.f90 = 1.0;
  let least = vec3f(1e-6);
  let r = reflect(-v, m.c.n);
  // The flanks light the middle of the car, those strips its ends: only the first count the one flake again.
  let again = select(vec3f(0.0), m.c.f0, abs(s.p.z) < 1.3);
  let way = through_coat(m, saturate1(dot(m.coat_n, v)), saturate1(dot(m.coat_n, r))) * step(1e-6, dot(r, s.ng)) / max(through_coat(m, nv, nv), least);
  return OwnFlakes((1.0 - flank) * mix(m.b.f0, vec3f(m.b.f90), x5) / max(mix(flake, vec3f(1.0), x5), least),
    flank * way * (narrow_reflectance(m.b, v) + again) / max(narrow_reflectance(alike, v), least));
}
fn keep_broad(texel: vec2u, part: u32, matt: vec3f, glow: vec3f) {
  let all = max(luminance(glow), 1e-6);
  let shares = round(saturate(vec2f(luminance(flake_floor), luminance(flake_flank)) / all) * vec2f(63.0, 31.0));
  textureStore(out_color, texel, vec4f(matt, f32(part + 1u)));
  textureStore(out_probe, texel, vec4f(glow, shares.x + shares.y * 64.0));
}

// ---------------------------------------------------------------- final shading

/// Lamps in the polish of a surface that is itself seen in a mirror, along `r`. Mirrored twice a lamp is as bright
/// as one seen directly, so a ray checks that the car leaves it in sight; deep in an intake none is.
/// Lamps not `worth` a ray are dimmed by a guess, `otherwise`.
fn mirrored_lamps(m: Material, s: Surface, r: vec3f, worth: f32, otherwise: vec3f) -> vec3f {
  let next = above(reflect(r, s.n), s.ng);
  var lamps = vec3f(0.0);
  var in_floor = vec3f(0.0);
  // The first lobe, then the lacquer; one loop, because the lamps are a lot of code.
  for (var k = 0; k < 2; k++) {
    var lobe = m.a;
    var f: vec3f;
    if (k == 0) {
      if (m.a.f90 <= 0.0 || min(m.a.alpha.x, m.a.alpha.y) >= NARROW) { continue; }
      f = narrow_reflectance(m.a, -r) * under_coat(m, -r);
    } else {
      if (m.coat <= 0.0) { continue; }
      lobe = coat_lobe(m);
      f = vec3f(m.coat * fresnel_coat(dot(m.coat_n, -r)));
    }
    let sigma = lobe_sigma(min(lobe.alpha.x, lobe.alpha.y), s.spread);
    let fan = fan_of(lobe);
    var light = vec3f(0.0);
    for (var j = -fan.ends; j <= fan.ends; j++) {
      let ray = fan_ray(lobe, fan, -r, s.spread, j);
      light += ray.weight * lights_blurred(s.p, ray.r, ray.sigma) * step(0.0, dot(ray.r, s.ng));
    }
    let open = above_floor(next, s.ng, sigma);
    lamps += f * (light * open + floor_glow(s.p, next, sigma) * (1.0 - open));
    in_floor += f * lamps_in_floor(s.p, next, sigma);
  }
  let both = lamps + in_floor;
  if (luminance(both) <= worth) { return both * otherwise; }
  // One ray, for the brighter of the two ways to a lamp.
  var start = offset_origin(s.p, s.ng, next);
  var to = next;
  if (luminance(in_floor) > luminance(lamps)) { start = s.p - next * (s.p.y / next.y); to.y = -next.y; }
  return select(vec3f(0.0), both, trace(start, to, 12.0, true).triangle == MISS);
}

/// How a narrow, possibly anisotropic lobe looks at the lamps: along one mirrored ray, or along a fan of five across
/// the brushing. `ends`: the rays on each side of the middle one.
struct Fan { ends: i32, across: vec3f }
fn fan_of(l: Lobe) -> Fan {
  return Fan(select(0, 2, max(l.alpha.x, l.alpha.y) >= min(l.alpha.x, l.alpha.y) * 1.5), select(cross(l.n, l.t), l.t, l.alpha.x > l.alpha.y));
}
/// One of these rays: the direction, how wide a blur it stands for, and its share. For the caller's own loop, so that
/// the lamps, which are a lot of code, stand in there once.
struct FanRay { r: vec3f, sigma: f32, weight: f32 }
fn fan_ray(l: Lobe, fan: Fan, v: vec3f, spread: f32, k: i32) -> FanRay {
  let sigma = lobe_sigma(min(l.alpha.x, l.alpha.y), spread);
  if (fan.ends == 0) { return FanRay(reflect(-v, l.n), sigma, 1.0); }
  let hi = max(l.alpha.x, l.alpha.y);
  return FanRay(reflect(-v, normalize(l.n + fan.across * f32(k) * hi * 0.62)), sigma + hi * 0.35, array<f32, 3>(0.32, 0.24, 0.10)[abs(k)]);
}

/// The share of a lobe around `r` that can meet a lamp directly. Lamps stand above the floor: of a lobe that points
/// down only what reaches the horizon meets one, and the underside of the car turns its back to the horizon.
fn above_floor(r: vec3f, ng: vec3f, sigma: f32) -> f32 {
  if (r.y >= 0.0) { return 1.0; }
  return saturate1(dot(vec3f(r.x, 0.0, r.z), ng) / sigma);
}

/// The one light below the floor, which shines through it.
fn floor_glow(p: vec3f, r: vec3f, sigma: f32) -> vec3f {
  if (r.y >= -1e-4) { return vec3f(0.0); }
  return light_blurred(FLOOR_GLOW, p, r, sigma) * (reach(FLOOR_GLOW, p) * glow_share);
}

const UNDER_GLOW = 0.020;
/// Mirror glass needs no colour from its probes, so they tell the shade of what they met, how far away it is and where it faces
/// (below zero, as no colour is). The mean of those around that met the same thing takes the place of rays of a pixel's own:
/// eight of them still were grain, for every ray finds another lamp hidden. Negative where too few did.
const GLASS_LOOKS = 3;
fn facing_code(n: vec3f) -> f32 { let e = round(encode_oct(n) * 15.0 + 15.0); return -1.0 - e.x - 31.0 * e.y; }
fn shade_in_glass(pixel: vec2u, n: vec3f, t: f32) -> f32 {
  let p = vec2i(pixel / 2u);
  let limit = vec2i(textureDimensions(probe)) - 1;
  let oct = encode_oct(n);
  var sum = 0.0;
  var weight = 0.0;
  for (var j = -GLASS_LOOKS; j <= GLASS_LOOKS; j++) {
    for (var i = -GLASS_LOOKS; i <= GLASS_LOOKS; i++) {
      let c = textureLoad(probe, clamp(p + vec2i(i, j), vec2i(0), limit), 0);
      if (c.a <= 0.0 || c.z > -1.0) { continue; }
      let code = -1.0 - c.z;
      let dn = (vec2f(code % 31.0, floor(code / 31.0)) - 15.0) / 15.0 - oct;
      let w = exp(-dot(dn, dn) * 12.0 - abs(c.y - t) / (0.04 * t));
      sum += c.x * w;
      weight += w;
    }
  }
  return select(-1.0, sum / max(weight, 1e-6), weight > 2.0);
}
/// Shadow rays for each hit of `trace_probes`.
const COARSE_RAYS = 4u;
/// Shades what is seen in mirrors: the car in the floor (`plan_mirror`), and what the rays of `trace_probes` or
/// `trace_mirror_rays` met. Shading is costly and many rays meet nothing, so it has a list of its own; and one pipeline
/// for all three, because the browser keeps only 6 MB of them. For the same reason every call in here stands only once.
@compute @workgroup_size(64)
fn shade_hits(@builtin(global_invocation_id) thread: vec3u, @builtin(local_invocation_index) own_lane: u32) {
  lane = own_lane;
  let in_floor = textureDimensions(mirror_ids).x > 1u;
  let probing = textureDimensions(out_probe).x > 1u;
  if (thread.x >= atomicLoad(&counters[select(select(RAY_HITS, PROBE_HITS, probing), FLOOR_HITS, in_floor)].count)) { return; }
  let ray = mirror_rays[work[list_start(RAYS) + thread.x]];
  let weight = vec3f(unpack2x16float(ray.weight.x), unpack2x16float(ray.weight.y).x);
  let texel = ray.item % capacity(SHADOWS);
  let for_glass = probing && ray.weight.y != 0u;
  var pixel = vec2u(texel % half_width(), texel / half_width());
  var gain = bitcast<f32>(ray.weight.x);
  if (!probing && !in_floor) {
    let at = work[list_start(ITEMS) + ray.item] & 0x7fffffu;
    pixel = vec2u(at % full_width(), at / full_width());
    gain = luminance(weight);
  }
  take_turn(pixel);
  if (in_floor) { light_turn = pixel.x + 2u * pixel.y; }

  let d = ray.r;
  let s = surface_at(ray.ng, ray.p.x, ray.p.y, d, ray.sigma);
  if (in_floor) { glow_share = glow_mirrored(s.n.y); }
  var m = material_far(s);
  // No single flake stands out in a mirror. Said here, the compiler leaves out what only flakes need.
  m.c.f90 = 0.0;
  var c = vec3f(0.0);
  var visible = vec3f(0.6);
  if (m.glass <= 0.0) {
    let lit = wide_light(m, s.p, s.ng, -d, select(2u, 1u, probing || in_floor), false) + flake_light(m, s.p, s.ng, -d, false);
    // Shadow rays tell how much of the light arrives at a hit; they are saved where the mirror hands on too little
    // for anyone to see the difference. The floor has shadows of its own.
    if (frame.q_shadows == 2u) { visible = with_bounce(share_at(ray.ng, ray.p.x, ray.p.y, d), m); }
    else if (in_floor) { visible = with_bounce(mirror_shadow(pixel, s.n, ray.p.z), m); }
    else if (frame.q_reflections > 0u && frame.q_shadows == 1u && (for_glass || luminance(lit) * gain * frame.exposure > 0.006)) {
      // In a mirror one looks at things, not at a gloss over paint: in the cabin nearly every lamp is hidden, and one
      // ray a frame that now and then finds one is grain.
      // A coarse texel is met in every fourth frame only and stands for much of the picture. With one ray, a share of the
      // lamps and one number for all texels, whole faces that mirror the car went on and off with it.
      let full = frame.q_reflections > 1u;
      let rays = select(select(1u, max(u32(unpack2x16float(ray.weight.y).y), 1u), full), select(COARSE_RAYS / 2u, COARSE_RAYS, full), probing);
      let own = bitcast<f32>(ray.spread);
      let surface = response_of(s.material, -d);
      var seen = 0.0;
      var known = -1.0;
      if (!probing && unpack2x16float(ray.weight.y).y > 1.0) { known = shade_in_glass(pixel, s.n, ray.p.z); }
      for (var k = 0u; k < rays && known < 0.0; k++) {
        let u = select(fract(own + f32(k) / f32(rays)), (own + f32(k)) / f32(rays), probing);
        seen += sampled_visibility(s.p, s.n, s.ng, u, surface, select(4u, 1u, probing || rays > 1u));
      }
      visible = vec3f(select(seen / f32(rays), known, known >= 0.0));
    }
    // In mirror glass faint lamps count as hidden, as the cabin hides most: by half they lay on it as a grey veil. A ray for each
    // cost 0.2 ms at the wheel.
    let looked_at = !probing && !in_floor && gain > CLEAR_MIRROR;
    c = m.emission + lit * visible + mirrored_lamps(m, s, d, select(0.02, 0.15, in_floor), select(vec3f(select(0.5, 0.0, looked_at)), visible, in_floor));
  }
  // The glow of the floor on the underbody, for which no ray is spent: without it the lit edge of the splitter
  // hangs in the black as a second image.
  if (in_floor) { c = max(c, (m.diffuse + 0.04) * (UNDER_GLOW * smoothstep(0.3, 0.9, -s.n.y) * (1.0 - smoothstep(0.25, 0.45, s.p.y)))); }
  // One ray stands for a whole pixel; a tiny bright edge it happens to meet must not fill it.
  if (!in_floor) { c /= max(luminance(c) * 1.4, 1.0); }
  if (for_glass) { c = vec3f(visible.x, ray.p.z, select(facing_code(s.n), 0.0, m.glass > 0.0)); }
  if (probing) { textureStore(out_probe, pixel, vec4f(c, ray.p.z)); } else { add_light(ray.item, weight * c); }
}

/// Half-resolution mirror image around this pixel, from `soften_probes`. Alpha: 1 or 0 where the neighbours on this surface
/// agree on what the ray meets, negative where they do not and only a ray of its own will do.
/// `soft` surfaces take the mixture instead.
/// `probe_share` is the share of the car in what the flakes of paint mirror; negative where nothing is known.
var<private> probe_share = -1.0;
fn probe_at(pixel: vec2f, n: vec3f, t: f32, soft: bool) -> vec4f {
  probe_share = -1.0;
  let q = on_grid(pixel);
  let base = vec2i(floor(q));
  let f = q - floor(q);
  let oct = encode_oct(n);
  let limit = vec2i(textureDimensions(shadow)) - 1;
  var sum = vec4f(0.0);
  var weight = 0.0;
  var flaked = vec2f(0.0);
  var brightest = 0.0;
  var darkest = INFINITY;
  var all_soft = true;
  // Only every second texel has such a ray: three texels far, where the four around do not know this surface.
  for (var k = 0; k < select(4, 40, search && weight < 0.3); k++) {
    let o = select(vec2i(k & 1, k >> 1), vec2i((k - 4) % 6, (k - 4) / 6) - 2, k >= 4);
    if (k >= 4 && all(o == (o & vec2i(1)))) { continue; }
    let at = clamp(base + o, vec2i(0), limit);
    let c = textureLoad(shadow, at, 0);
    let dn = c.yz - oct;
    if (dot(dn, dn) > 0.01 || abs(c.w - t) > 0.03 * t) { continue; }
    var seen = textureLoad(probe, at, 0);
    let w = select(0.0, mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y)), all(o == (o & vec2i(1)))) + 0.05;
    if (seen.a <= -2.0) {
      flaked += vec2f(flakes_of(seen.a), 1.0) * w;
      seen.a = lacquer_of(seen.a);
    }
    if (seen.a < 0.0) { continue; }
    if (seen.a >= IS_SOFT) { seen.a -= IS_SOFT; } else { all_soft = false; }
    sum += seen * w;
    weight += w;
    let light = luminance(seen.rgb);
    darkest = min(darkest, light);
    brightest = max(brightest, light);
  }
  if (flaked.y > 0.0) { probe_share = flaked.x / flaked.y; }
  if (weight < select(0.12, 0.04, search)) { return vec4f(0.0, 0.0, 0.0, -1.0); }
  sum /= weight;
  let plain = (sum.a < 1e-4 || sum.a > 0.9999) && (brightest - darkest) * frame.exposure < 0.12 + 0.5 * darkest * frame.exposure;
  return select(vec4f(sum.rgb, -1.0), sum, soft || plain || all_soft);
}

/// Hands a reflection to the ray stage: one ray a frame, each time through another part of the pixel.
fn ask_ray(item: u32, s: Surface, r: vec3f, sigma: f32, curve: f32, weight: vec3f) {
  let at = atomicAdd(&counters[RAYS].count, 1u);
  if (at >= capacity(RAYS)) { return; }
  // Eight in a row keep the whole pass waiting, even for the few pixels of a mirror far away: 0.25 ms in the front view.
  let looked_into = s.material == MAT_MIRROR_GLASS && distance(s.p, frame.eye) < 1.5;
  mirror_rays[at] = MirrorRay(s.p, item, r, sigma, vec2u(pack2x16float(weight.xy), pack2x16float(vec2f(weight.z, select(select(1.0, FAR_GLASS_RAYS, s.material == MAT_MIRROR_GLASS), GLASS_RAYS, looked_into)))),
    pack2x16snorm(encode_oct(s.ng)), pack2x16float(vec2f(curve, s.footprint * 100.0)));
}

/// Shadow rays for each point that mirror glass shows from nearby.
const GLASS_RAYS = 8.0;
/// From farther away. More than one also asks all lamps instead of every fourth: with one, half-lit paint in the glass had black dots.
const FAR_GLASS_RAYS = 2.0;

/// Mirrors that show more than this share of what they meet are looked into: metal, not lacquer.
const CLEAR_MIRROR = 0.3;

@compute @workgroup_size(64)
fn trace_mirror_rays(@builtin(global_invocation_id) thread: vec3u, @builtin(local_invocation_index) own_lane: u32) {
  lane = own_lane;
  if (thread.x >= min(atomicLoad(&counters[RAYS].count), capacity(RAYS))) { return; }
  let q = mirror_rays[thread.x];
  // Every choice of samples hangs on the pixel: the place in the list changes with the order the threads ran in.
  let pixel = work[list_start(ITEMS) + q.item] & 0x7fffffu;
  let own = hash_u(pixel);
  take_turn(vec2u(pixel % full_width(), pixel / full_width()));
  let ng = decode_oct(unpack2x16snorm(q.ng));
  let spread = unpack2x16float(q.spread);
  // The pixel's own spread of mirror directions.
  let width = frame.pixel_angle + 2.0 * spread.x;
  let across = any_tangent(q.r) * width;
  let up = cross(q.r, across);
  let at = SAMPLE_OFFSETS[(own + frame.sample_index) & 3u] - 0.5;
  // And one of the directions its roughness scatters to, another each frame.
  let u = fract(vec2f(unit_float(own), unit_float(hash_u(pixel ^ 0x5bd1e995u))) + f32(frame.sample_index & 1023u) * vec2f(0.75487767, 0.56984029));
  let slope = max(q.sigma - 1.2 * spread.x, 0.0) / 1.9 * sqrt(u.x / (1.0 - 0.9 * u.x)) * 2.0;
  let turn = u.y * 2.0 * PI;
  let rough = (any_tangent(q.r) * cos(turn) + cross(q.r, any_tangent(q.r)) * sin(turn)) * slope;
  let d = above(normalize(q.r + across * at.x + up * at.y + rough), ng);
  // In a door mirror one looks through the windows.
  var weight = vec3f(unpack2x16float(q.weight.x), unpack2x16float(q.weight.y).x);
  let clear = luminance(weight) > CLEAR_MIRROR;
  let hit = trace_mirrored(offset_origin(q.p, ng, d), d, clear);
  if (pane != MISS) { weight *= shadow_transmittance(pane); }
  if (hit.triangle != MISS && hit.t * -d.y <= q.p.y) {
    met(RAY_HITS, thread.x, hit, q.item, d, spread.y * 0.01 + (frame.pixel_angle + q.sigma) * hit.t, vec2u(pack2x16float(weight.xy), pack2x16float(vec2f(weight.z, unpack2x16float(q.weight.y).y))), this_frame(unit_float(hash_u(own ^ 0x2545f491u))));
  } else {
    // The ray only tells that nothing stands before them. The lamps themselves are seen along the middle of the pixel, blurred
    // by all it scatters to: along each frame's own ray their edges had teeth and their light was mottled.
    add_light(q.item, weight * open_reflection(q.p, q.r, max(q.sigma, 0.5 * width)));
  }
}

/// Softboxes, and the floor below the horizon.
fn open_reflection(p: vec3f, r: vec3f, sigma: f32) -> vec3f {
  // The softboxes stand above the floor, so a ray meets them first even when it points down.
  let direct = lights_blurred(p, r, sigma);
  return direct + lamps_in_floor(p, r, sigma);
}

/// The softboxes as the floor mirrors them to a ray that comes down on it.
fn lamps_in_floor(p: vec3f, r: vec3f, sigma: f32) -> vec3f {
  if (r.y >= -1e-5) { return vec3f(0.0); }
  let q = p - r * (p.y / r.y);
  let up = vec3f(r.x, -r.y, r.z);
  return lights_floor(q, up, sigma + 0.02) * schlick(0.10, up.y) * floor_fade(q) * 0.5;
}

/// Softboxes as the floor is allowed to see them.
fn lights_floor(o: vec3f, d: vec3f, sigma: f32) -> vec3f {
  var sum = vec3f(0.0);
  for (var k = 0u; k < STUDIO_LIGHTS; k++) {
    if (frame.lights[k].floor_gain > 0.0) { sum += light_blurred(k, o, d, sigma) * frame.lights[k].floor_gain; }
  }
  return sum;
}

/// Squared distance of two packed normals. The rim of the square is folded: left and right of the middle of an edge lie
/// normals that are neighbours, so that a gentle curve across it would else count as a sharp bend.
fn oct_apart(a: vec2f, b: vec2f) -> f32 {
  let wrapped = select(vec2f(-a.x, 2.0 * sign(a.y) - a.y), vec2f(2.0 * sign(a.x) - a.x, -a.y), abs(a.x) > abs(a.y));
  return min(dot(a - b, a - b), dot(wrapped - b, wrapped - b));
}

/// How much the normal turns between neighbouring half-resolution texels at the same depth, as an angle
/// per pixel. Bolts and wires a few pixels wide get broader, steadier highlights from it.
fn normal_unrest(pixel: vec2f, n: vec3f, t: f32) -> f32 {
  let base = vec2i(floor(on_grid(pixel)));
  let oct = encode_oct(n);
  let limit = vec2i(textureDimensions(shadow)) - 1;
  var sum = 0.0;
  for (var k = 0; k < 4; k++) {
    let c = textureLoad(shadow, clamp(base + vec2i(k & 1, k >> 1), vec2i(0), limit), 0);
    sum += select(0.0, min(oct_apart(c.yz, oct), 0.12), c.w > 0.0 && abs(c.w - t) < 0.01 * t);
  }
  return 0.35 * sqrt(sum * 0.25);
}

/// Near a silhouette the smooth normal can send a mirrored ray below its flat triangle. It then grazes the
/// surface instead of being lost, which would leave a dark dot on every bright edge.
fn above(r: vec3f, ng: vec3f) -> vec3f {
  let height = dot(r, ng);
  return select(r, normalize(r + ng * (0.01 - height)), height < 0.01);
}

/// Surfaces on which half of the light points show in motion as rows two pixels apart: the tread of the tyres, the carbon
/// of the diffuser, and beams and arms of aluminium or steel. The carbon of the cabin costs 0.5 ms and gets no calmer. Where the
/// time is short (`q_reflections` below 2) they do without.
fn shows_shares(s: Surface) -> bool {
  let metal = s.material >= MAT_ALUMINUM_CAST && s.material <= MAT_STEEL_DARK;
  let carbon = (s.material == MAT_CARBON_TWILL_GLOSS || s.material == MAT_CARBON_TWILL_SATIN) && s.part != PART_INTERIOR_STATIC && s.part != PART_STEERING_WHEEL;
  return frame.q_reflections > 1u && (s.material == MAT_TIRE_TREAD || metal || carbon);
}

/// The share of the glow that reaches the inside of an exhaust tip, matched to the path traced picture (`cam_rear`).
const TUBE_BOUNCE = vec3f(0.056, 0.053, 0.050);

/// What a glowing brake disc throws on its wheel, caliper and upright, over pi; the path tracer finds it by itself. The nearest
/// piece of the ring stands for all of it.
fn disc_light(s: Surface) -> vec3f {
  let wheel = select(s.part - PART_UPRIGHT, s.part - PART_WHEEL_SPIN, s.part - PART_WHEEL_SPIN < 4u);
  if (wheel > 3u || s.material == MAT_CARBON_CERAMIC_ROTOR) { return vec3f(0.0); }
  let front = wheel < 2u;
  if (disc_kelvin(front) <= 800.0) { return vec3f(0.0); }
  let side = select(1.0, -1.0, (wheel & 1u) == 1u);
  let at = pose[PART_UPRIGHT + wheel];
  let from_hub = s.p - (at * vec4f(select(0.848, 0.855, front) * side, select(0.346, 0.322, front), select(-1.35, 1.35, front), 1.0)).xyz;
  let flat = from_hub - at[0].xyz * dot(from_hub, at[0].xyz);
  let to = flat * (0.165 / max(length(flat), 0.02)) - from_hub;
  let d2 = dot(to, to);
  return disc_glow(front, 0.165, 0.0) * (saturate1(dot(s.n, to) * inverseSqrt(d2) * 0.8 + 0.2) * 0.012 / (d2 + 0.025));
}
/// The same for the pipes of the exhaust, as one glowing rod per bank from the first bends to where they merge. No ray asks what stands
/// between: it ends after 40 cm, and only what looks at the rod has it.
fn exhaust_light(s: Surface) -> vec3f {
  let hottest = exhaust_walls();
  if (max(hottest.x, hottest.y) < 760.0) { return vec3f(0.0); }
  let from_a = on_bank_a(s.rest) - vec3f(0.305, 0.445, -0.770);
  let rod = vec3f(0.025, 0.045, -0.180);
  let t = saturate1(dot(from_a, rod) / dot(rod, rod));
  let to = rod * t - from_a;
  let d2 = dot(to, to);
  let n = vec3f(select(-s.n.x, s.n.x, s.rest.x > 0.0), s.n.yz);
  return exhaust_glow(mix(hottest.x - 30.0, hottest.y, t)) * (max(dot(n, to), 0.0) * inverseSqrt(d2) * 0.0038 / (d2 + 0.004) * square(saturate1(1.0 - d2 / 0.16)));
}
/// One surface under one pixel. What it mirrors of the car is left to the ray stage when the
/// half-resolution image cannot tell; satin metal hides its own edges.
/// `half`: it stands for a texel of the broad light of paint, and only that is wanted.
fn shade_surface(item: u32, share: f32, surface: Surface, d: vec3f, t: f32, pixel: vec2f, seen: f32, major: bool, half: bool) -> vec3f {
  let v = -d;
  var s = surface;
  // It fills only a corner of its pixel: no fine structure.
  let corner = !major && share < 0.3 && frame.aov <= AOV_CLAY;
  // Not on paint: beside a crease those texels hold the face beyond it, and drew its lamp as dashes two pixels high.
  if (!corner && !ONLY_PAINT) { s.spread = max(s.spread, normal_unrest(pixel, s.n, t)); }
  let m = material_of(s, corner || half);
  var arrives = seen;
  // The baked share is that of a matt surface. Metal without diffuse light shows only what lies where it mirrors.
  let bare_share = 1.0 - saturate1(luminance(m.diffuse) * 20.0);
  if (frame.q_shadows == 2u && m.coat <= 0.0 && bare_share > 0.0) {
    let wide = 0.35 + 1.5 * max(m.a.alpha.x, m.a.alpha.y);
    arrives *= mix(1.0, mix(0.3, 1.0, smoothstep(0.0, 0.55, free_around(reflect(-v, s.n), wide))), bare_share);
  }
  let visible = with_bounce(arrives, m);
  if (frame.aov > AOV_CLAY) { return aov_color(s, m, d); }
  // Behind the lip of an exhaust tip. The light meant for its bright ring comes from below, where the tube is shut: what arrives
  // has bounced off the wall across. Shadow rays let it through in patches, four times as bright as path traced.
  if (!ONLY_PAINT && (s.material == MAT_TITANIUM_HEAT_BLUED || s.material == MAT_PLAQUE_INK) && s.p.z > -2.2585 && tip_liner(s.p) > 0.5) {
    return m.emission + (m.a.f0 + 0.015) * TUBE_BOUNCE * frame.lights[FLOOR_GLOW].emission * reach(FLOOR_GLOW, s.p);
  }
  // Half in shade, every share of the lights meets another guess of the shade: with more than two shares neither
  // averages out. Nor may the number hang on the shade itself, which changes from frame to frame.
  // The bronze takes all of them: few lamps reach the flanks of the spokes, each share holds others, and shares and
  // shadows change in step, so that every second column of pixels kept its own shade.
  // So does paint: its flakes answer each lamp so differently that the shares lay over the moving car as a grid of dots.
  let stride = select(select(4u, 2u, major || corner), 1u, ONLY_PAINT || s.material == MAT_WHEEL_BRONZE_SATIN || shows_shares(s));
  let threads = !ONLY_PAINT && is_thread(m.a);
  // Paint has a pipeline of its own; the others do without this code.
  var broad_light: Broad;
  if (ONLY_PAINT && !half) { broad_light = broad_at(pixel, s.p, s.n, t, s.part); }
  let read = ONLY_PAINT && broad_light.known > KNOWN_PAINT;
  var direct = vec3f(0.0);
  if (!read) { direct = wide_light(m, s.p, s.ng, v, stride, threads); }
  var flakes = vec3f(0.0);
  if (ONLY_PAINT) {
    let single = flake_light(m, s.p, s.ng, v, read);
    if (half) {
      let glow = flake_glow + 0.5 * flake_floor + single;
      keep_broad(vec2u(pixel), s.part, max(direct + single - glow, vec3f(0.0)), glow);
      return vec3f(0.0);
    }
    if (read) {
      let own = own_flakes(m, s, materials[material_row(s)].flake, v, broad_light.flank);
      direct = broad_light.matt + broad_light.glow * (own.lamps + own.flanks) + single;
      flakes = broad_light.glow * (own.lamps * (1.0 - 0.5 * broad_light.floor) + own.flanks) + single;
    } else {
      direct += single;
      flakes = flake_glow + single;
    }
  }
  var c = m.emission + direct * visible;
  if (!ONLY_PAINT) { c += (disc_light(s) + exhaust_light(s)) * (m.diffuse + m.a.f0); }
  let narrow_a = m.a.f90 > 0.0 && min(m.a.alpha.x, m.a.alpha.y) < NARROW && !threads;
  let narrow = m.a.f90 > 0.0 && m.a.alpha.x < NARROW && !threads;
  let bare = major && max(m.a.alpha.x, m.a.alpha.y) < 0.06;
  // The one narrow mirror lobe that shows the car around it: the lacquer, or bare polished metal.
  var n = m.coat_n;
  var f = vec3f(0.0);
  var alpha = m.coat_alpha;
  var known = vec4f(0.0);
  var blocked = visible;
  var sharp = false;
  // Lacquer the half-resolution image knows nothing about: how bright a lamp it mirrors decides on the ray.
  var weigh = false;
  if (corner) {
    // Bright lips and wires: whether the car itself stands before the lamp they mirror only a ray can tell.
    f = select(narrow_reflectance(m.a, v), vec3f(m.coat * fresnel_coat(dot(m.coat_n, v))), m.coat > 0.0);
    n = s.n;
    alpha = select(m.a.alpha.x, m.coat_alpha, m.coat > 0.0);
    known = vec4f(-1.0);
  } else if (m.coat > 0.0) {
    f = vec3f(m.coat * fresnel_coat(dot(m.coat_n, v)));
    if (alpha < 0.06) {
      // Edges mirrored in paint are the ones people look at; under other lacquers a blend will do.
      let painted = m.kind == KIND_PAINT;
      known = probe_at(pixel, s.n, t, !painted);
      blocked = vec3f(1.0);
      sharp = true;
      weigh = known.a < 0.0 && !(major && painted);
      // The flakes mirror too, only less sharply: they are the darker, the more of their wide patch the car fills.
      if (ONLY_PAINT && probe_share >= 0.0 && frame.q_shadows == 1u) { c += flakes * (vec3f(1.0 - probe_share) - visible); }
    }
  } else if (narrow_a) {
    f = narrow_reflectance(m.a, v);
    n = m.a.n;
    alpha = m.a.alpha.x;
    if (bare) {
      let base = materials[s.material];
      known = vec4f(-1.0);
      blocked = vec3f(1.0);
      sharp = true;
      if (max(base.alpha.x, base.alpha.y) >= SATIN && dot(m.a.n, s.n) > 0.9995) { known = probe_at(pixel, s.n, t, true); }
    } else { known = vec4f(-1.0); }
  } else { return c; }
  // Without rays of its own a pixel takes the coarse image, or the open studio where that knows nothing.
  if (frame.q_reflections == 0u && known.a < 0.0 && (s.material != MAT_MIRROR_GLASS || frame.q_shadows != 1u)) {
    known.a = 0.0;
    weigh = false;
  }
  let r = above(reflect(-v, n), s.ng);
  let sigma = lobe_sigma(alpha, s.spread);
  if (frame.q_shadows == 2u) { blocked = vec3f(free_towards(r)); }
  let open = known.a >= 0.0 && known.a < 1.0;
  // The lamps in the first lobe, wherever no ray and no half-resolution image is asked for them, and those in the
  // direction `r`, for all who ask below. One loop, because the lamps are a lot of code.
  let plain = m.coat <= 0.0 && !narrow;
  let first = narrow_a && select(m.coat > 0.0 || !bare, plain, corner);
  let fan = fan_of(m.a);
  var lamps_a = vec3f(0.0);
  var lamps = vec3f(0.0);
  for (var k = select(fan.ends + 1, -fan.ends, first); k <= select(fan.ends, fan.ends + 1, (corner && !plain) || weigh || open); k++) {
    var ray = FanRay(r, sigma, 1.0);
    if (k <= fan.ends) { ray = fan_ray(m.a, fan, v, s.spread, k); }
    let light = ray.weight * lights_blurred(s.p, ray.r, ray.sigma);
    if (k > fan.ends) { lamps = light; } else { lamps_a += light * step(0.0, dot(ray.r, s.ng)); }
  }
  let lamp_a = narrow_reflectance(m.a, v) * lamps_a;
  if (corner && plain) { return c + lamp_a * visible; }
  if (!corner && m.coat <= 0.0 && !bare && (max(m.a.alpha.x, m.a.alpha.y) >= 0.06 || luminance(lamp_a) * share < LAMP_SHOWS * 12.0)) { return c + lamp_a * visible; }
  let lamp = f * lamps;
  if (corner && luminance(lamp) * share < LAMP_SHOWS) { return c + lamp * visible; }
  // Seen from the front only a lamp can show here; whether something stands before it is worth a ray,
  // darkness is not. At a grazing angle lacquer mirrors everything.
  if (weigh && luminance(lamp) * share < LAMP_SHOWS && f.x * share < 0.12) { return c + lamp * seen + f * known.rgb; }
  if (!corner && m.coat > 0.0 && narrow_a) { c += lamp_a * under_coat(m, v) * visible; }
  // Beside an edge the coarse image is a poor witness for something as bright as a lamp.
  if (sharp && open && (frame.q_shadows != 2u || frame.q_reflections > 0u) && m.kind != KIND_PAINT && luminance(lamp) > LAMP_SHOWS * 12.0) { known.a = -1.0; }
  if (known.a < 0.0) { ask_ray(item, s, r, sigma, surface.spread, f * share); return c; }
  c += f * known.rgb;
  if (known.a < 1.0) { c += f * (lamps + lamps_in_floor(s.p, r, sigma)) * (1.0 - known.a) * blocked; }
  return c;
}

fn floor_irradiance(p: vec3f, n: vec3f) -> vec3f {
  var sum = vec3f(0.0);
  for (var k = 0u; k < STUDIO_POINTS; k++) {
    let point = light_points[k];
    let l = &frame.lights[point.light];
    let to = point.position - p;
    let d2 = dot(to, to);
    let i = to * inverseSqrt(d2);
    sum += point.radiance_area * ((*l).floor_gain * max(-dot(i, light_normal(*l)), 0.0) * max(dot(n, i), 0.0) / d2);
  }
  return sum / PI;
}

const FLOOR_TAPS = 26;
/// How far away the car counts where the floor meets none of it, metres.
const PAST_OUTLINE = 2.0;
/// How far those looks are spread sideways, in texels of the mirror image: once through the pattern of `lead` and once more, as single
/// looks still showed as beads along the thin lines of light.
const FLOOR_ASIDE = 4.0;

/// Mirror image gathered over the floor's GGX lobe: sharp at the contact, wider with height, and
/// stretched towards the viewer, because every tap is a real microfacet reflection.
fn shade_floor(d: vec3f, pixel: vec2f) -> vec3f {
  if (d.y >= -1e-5 || frame.eye.y <= 0.0) { return vec3f(0.0); }
  let t = -frame.eye.y / d.y;
  let p = frame.eye + d * t;
  let fade = floor_fade(p);
  if (fade <= 0.0 || frame.aov > AOV_CLAY) { return vec3f(0.0); }
  var m = floor_material(p, frame.pixel_angle * t);
  dust_on_floor(&m, p, frame.pixel_angle * t);
  let alpha = m.a.alpha.x;
  let v = -d;
  let half_size = vec2f(textureDimensions(mirror_distance));

  var reach = 0.0;
  var hits = 0.0;
  // First what is near; beside the outline of the car, where nothing is, what lies further up, or that outline is hard. From low
  // down the ray to the nose is metres long.
  for (var k = 0; k < 24; k++) {
    if (k % 8 == 0 && hits > 0.0) { break; }
    let q = mirror_uv(p + tap_direction(v, m.a.n, alpha, k * 2 % 16) * array<f32, 3>(0.35, 1.5, 5.0)[k / 8]);
    let h = textureLoad(mirror_distance, vec2i(clamp(q, vec2f(0.0), vec2f(0.9999)) * half_size), 0).x;
    if (h > 0.0) { reach += h; hits += 1.0; }
  }
  let r = reflect(-v, m.a.n);
  var image = vec4f(0.0);
  {
    // Beside the outline of the car, where the probes find nothing, the lobe still reaches it. With a short distance there the
    // blur ended at a line, with teeth where one row of pixels found something and the next did not.
    let distance = select(PAST_OUTLINE, reach / max(hits, 1.0), hits > 0.0);
    // The mip chain fills the gaps between the taps. A finer level keeps no detail one could see, but flickers.
    let gap = alpha * distance / ((t + distance) * frame.pixel_angle * 2.0);
    let lod = clamp(log2(max(gap, 1.0)), 0.0, 4.0);
    for (var k = 0; k < FLOOR_TAPS; k++) {
      // The lobe is narrow sideways: spread over a few texels there, or single ones show, and over two upwards. In an order of its own, or the
      // small tilts, which come first, would all look to one side.
      let aside = (fract((f32(k) + 0.5) * 0.61803399) - 0.5) * FLOOR_ASIDE / half_size.x;
      let upwards = (fract((f32(k) + 0.5) * 0.75487767) - 0.5) * 2.0 / half_size.y;
      image += textureSampleLevel(mirror, linear_clamp, mirror_uv(p + tap_direction(v, m.a.n, alpha, k) * distance) + vec2f(aside, upwards), lod);
    }
    image /= f32(FLOOR_TAPS);
  }
  let sky = lights_floor(p, normalize(vec3f(r.x, max(r.y, 1e-3), r.z)), lobe_sigma(alpha, 0.0));
  let f = narrow_reflectance(m.a, v);
  var c = f * (image.rgb + sky * (1.0 - image.a));
  // The epoxy itself is black and gets no shadow rays: only a grain of dust on it has a colour of its own, and the car
  // shades it by nearness.
  let grain = frame.floor_kind == 0u && frame.aov != AOV_CLAY;
  if (!grain || m.diffuse.y > 0.002) {
    let away = max(abs(p.x) - 0.95, abs(p.z) - 2.35);
    var lit = smoothstep(-0.1, 0.7, away);
    if (!grain) { lit = shadow_at(pixel, p, vec3f(0.0, 1.0, 0.0), t, false); }
    c += m.diffuse * floor_irradiance(p, m.a.n) * lit;
  }
  return c + floor_sheen(p, v) + headlamps_on_floor(p, v, m.diffuse, frame.headlights) + (m.diffuse + FLOOR_HAZE) * flame_light(p, m.a.n) * floor_fade(p);
}

/// Mirror direction off microfacet `k` of a low-discrepancy set drawn from the GGX lobe. Its rings breathe from frame to
/// frame but do not turn: turning, they made every edge in the floor tremble.
fn tap_direction(v: vec3f, n: vec3f, alpha: f32, k: i32) -> vec3f {
  let turn = this_frame(0.0);
  // Without the last of the tail: its two or three looks drew a second, separate outline.
  let u = (f32(k) + 0.1 + 0.8 * turn) / f32(FLOOR_TAPS) * 0.93;
  let phi = f32(k) * 2.39996323;
  let slope = alpha * sqrt(u / (1.0 - u * 0.96));
  let r = reflect(-v, normalize(n + vec3f(cos(phi), 0.0, sin(phi)) * slope));
  return vec3f(r.x, max(r.y, 1e-3), r.z);
}
fn mirror_uv(q: vec3f) -> vec2f {
  let c = frame.mirror_view_projection * vec4f(q, 1.0);
  return c.xy / c.w * vec2f(0.5, -0.5) + 0.5;
}

/// Whether a triangle belongs to the same smooth surface as the vertex `own`.
fn continues(packed: u32, own: Vertex, n: vec3f) -> bool {
  if (packed == 0u) { return false; }
  let v = vertices[indices[(packed - 1u) * 3u]];
  return v.material_part == own.material_part && dot(oct_decode(v.normal), n) > 0.995;
}

/// Pixels in the middle of a smooth surface: every second one is rebuilt from its neighbours, and counts
/// for little when the frames are blended. Not on paint and what is painted on it: a lamp's line across it is often no wider than a pixel, and
/// neighbours beside it know nothing of it, so that it broke into dashes.
fn can_skip(p: vec2i, packed: u32) -> bool {
  if (on_turn(vec2u(p)) || frame.aov != AOV_BEAUTY) { return false; }
  let limit = vec2i(textureDimensions(ids)) - 1;
  if (any(p < vec2i(1)) || any(p >= limit)) { return false; }
  let own = vertices[indices[(packed - 1u) * 3u]];
  if (lacquered(materials[own.material_part & 0xffffu])) { return false; }
  let n = oct_decode(own.normal);
  let around = array<vec2i, 4>(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1));
  for (var k = 0; k < 4; k++) {
    let a = unpack_id(textureLoad(ids, p + around[k], 0).xy);
    if (a != packed && !continues(a, own, n)) { return false; }
    let b = unpack_id(textureLoad(ids, p + around[k], 3).xy);
    if (b != packed && b != a && !continues(b, own, n)) { return false; }
  }
  return true;
}

/// Light a pixel may gain or lose unnoticed.
const LAMP_SHOWS = 0.008;
const SPREAD_STEP = 0.0045;

/// What the split needs to know of a surface under a sample. The whole of it (`surface_at`) four times over is
/// what this stage used to spend its time on.
struct Glimpse { n: vec3f, t: f32, material_part: u32, bend: f32 }
fn glimpse(tri: u32, d: vec3f) -> Glimpse {
  let a = vertices[indices[tri * 3u]];
  let b = vertices[indices[tri * 3u + 1u]];
  let c = vertices[indices[tri * 3u + 2u]];
  let m = pose[a.material_part >> 16u];
  let origin = (m * vec4f(a.x, a.y, a.z, 1.0)).xyz;
  let e1 = (m * vec4f(b.x - a.x, b.y - a.y, b.z - a.z, 0.0)).xyz;
  let e2 = (m * vec4f(c.x - a.x, c.y - a.y, c.z - a.z, 0.0)).xyz;
  let pv = cross(d, e2);
  let det = dot(e1, pv);
  let id = select(0.0, 1.0 / det, abs(det) > 1e-20);
  let tv = frame.eye - origin;
  let u = clamp(dot(tv, pv) * id, 0.0, 1.0);
  let v = clamp(dot(d, cross(tv, e1)) * id, 0.0, 1.0 - u);
  var n = normalize(transform_normal(m, oct_decode(a.normal) * (1.0 - u - v) + oct_decode(b.normal) * u + oct_decode(c.normal) * v));
  // Towards the eye, on the side of the flat triangle that shows; see `surface_at`.
  let ng = cross(e1, e2);
  if ((dot(ng, n) < 0.0) != (dot(ng, d) > 0.0)) { n = -n; }
  let facing = dot(n, d);
  if (facing > -0.01) { n = normalize(n - d * (facing + 0.01)); }
  // How far the face itself bends across the pixel, more at a flat angle.
  let t = dot(e1 * u + e2 * v - tv, d);
  let na = oct_decode(a.normal);
  let nb = oct_decode(b.normal);
  let nc = oct_decode(c.normal);
  let area = length(ng);
  let bend = frame.pixel_angle * t * (length(na - nb) + length(nb - nc) + length(nc - na)) / (3.0 * sqrt(max(area, 1e-16)) * max(abs(det) / max(area, 1e-16), 0.08));
  return Glimpse(n, t, a.material_part, bend);
}

/// Cosine up to which samples of one material count as one surface. A mirror image turns twice as far as the face: with the
/// first number a crease in lacquer lent its lamp to the whole pixel, or gave it away, and its line broke into beads. Where both
/// faces bend that much by themselves it is one round surface, and split up, a lamp's line on it got teeth.
const SAME_WAY = 0.9990;
const SAME_WAY_LACQUER = 0.99995;

/// Bars of a mesh, and of the radiator behind it, about as fine as the pixel, which is `wide` metres there. Under full light but
/// deep in the shade they are lit or black by the luck of one ray: a jumble of white specks instead of a calm dark honeycomb.
const FINE_BARS = 0.0018;
fn fine_bars(material: u32, wide: f32) -> bool {
  return wide > FINE_BARS && (material == MAT_MESH_GRILLE || material == MAT_STEEL_DARK || material == MAT_HARDWARE_BLACK_OXIDE);
}
/// Shade of fine bars: the mean of those around, most of all of those that face the same way. Others may see a lamp that these do
/// not, and with all alike the mesh was calm but far too bright. `own`: what the pixel found by itself, negative for nothing; it
/// counts for little, or its luck shows. Eight rays a bar instead: as calm, but 1.2 ms, for the bolts are of that steel too.
const BAR_LOOKS = 40u;
const BAR_REACH = 15.0;
const BAR_OWN = 0.2;
fn shade_of_bars(pixel: vec2f, s: Glimpse, own: f32) -> f32 {
  let limit = vec2i(textureDimensions(shadow)) - 1;
  let turn = interleaved(vec2u(pixel)) * 2.0 * PI;
  let oct = encode_oct(s.n);
  var sum = max(own, 0.0) * BAR_OWN;
  var weight = select(0.0, BAR_OWN, own >= 0.0);
  for (var k = 0u; k < BAR_LOOKS; k++) {
    let angle = turn + f32(k) * 2.39996323;
    let q = vec2i(round(on_grid(pixel + 0.5) + vec2f(cos(angle), sin(angle)) * BAR_REACH * sqrt((f32(k) + 0.5) / f32(BAR_LOOKS))));
    if (any(q < vec2i(0)) || any(q > limit)) { continue; }
    let c = textureLoad(shadow, q, 0);
    if (c.w <= 0.0 || abs(c.w - s.t) > 0.05 * s.t) { continue; }
    let there = unpack_id(textureLoad(ids, vec2u(q) * 2u + grid(), 3).xy);
    if (there == 0u || vertices[indices[(there - 1u) * 3u]].material_part != s.material_part) { continue; }
    let w = exp(-8.0 * oct_apart(c.yz, oct)) + 0.01;
    sum += c.x * w;
    weight += w;
  }
  return select(own, sum / weight, weight > 0.5);
}

/// Splits every pixel into its distinct surfaces: samples join an earlier one with their material and
/// normal, so flat areas cost one evaluation however small the triangles are.
@compute @workgroup_size(8, 8)
fn plan_shading(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= vec2u(frame.resolution))) { return; }
  let at = id.x + id.y * full_width();
  var tri: array<u32, 4>;
  var covered = 0u;
  // Whether something is half there. Elsewhere all samples count alike, also while other parts leave.
  var veiled = false;
  for (var k = 0u; k < 4u; k++) {
    tri[k] = unpack_id(textureLoad(ids, id.xy, k).xy);
    if ((frame.tlas_flags & 2u) != 0u && tri[k] != 0u) { veiled |= seats_of(vertices[indices[(tri[k] - 1u) * 3u]].material_part >> 16u) != 15u; }
    covered += select(0u, 1u, tri[k] != 0u);
  }
  if (frame.q_surfaces == 1u && !veiled) {
    let one = tri[(hash_u(at) + frame.sample_index) & 3u];
    tri = array<u32, 4>(one, one, one, one);
    covered = select(0u, 4u, one != 0u);
  }
  if (covered == 0u) { work[at] = 0u; return; }
  let uniform_pixel = tri[0] == tri[1] && tri[0] == tri[2] && tri[0] == tri[3];
  if (uniform_pixel && can_skip(vec2i(id.xy), tri[0])) { work[at] = covered; return; }
  let pixel = vec2f(id.xy);
  var surfaces: array<Glimpse, 4>;
  var share: array<u32, 4>;
  var part: array<f32, 4>;
  var sample_of: array<u32, 4>;
  var owner: array<u32, 4>;
  var turned: array<f32, 4>;
  var count = 0u;
  // Opposite samples first: where they share a surface, the two between them do as well.
  for (var o = 0u; o < 4u; o++) {
    let k = array<u32, 4>(0u, 3u, 1u, 2u)[o];
    if (tri[k] == 0u) { continue; }
    var slot = count;
    if (o >= 2u && count == 1u && !veiled && tri[0] != 0u && tri[3] != 0u) { slot = 0u; }
    for (var i = 0u; i < o; i++) {
      let j = array<u32, 4>(0u, 3u, 1u, 2u)[i];
      if (tri[j] == tri[k]) { slot = owner[j]; }
    }
    if (slot == count) {
      let s = glimpse(tri[k] - 1u, camera_ray(pixel + SAMPLE_OFFSETS[k]));
      let same_way = select(SAME_WAY, SAME_WAY_LACQUER, lacquered(materials[s.material_part & 0xffffu]));
      for (var j = 0u; j < count; j++) {
        let rounded = dot(surfaces[j].n, s.n) > SAME_WAY && length(surfaces[j].n - s.n) < 1.5 * min(surfaces[j].bend, s.bend);
        if (surfaces[j].material_part == s.material_part && (rounded || dot(surfaces[j].n, s.n) > same_way) && abs(surfaces[j].t - s.t) < 0.02 * s.t) {
          slot = j;
          turned[j] += 0.5 * length(surfaces[j].n - s.n);
        }
      }
      if (slot == count) {
        surfaces[slot] = s;
        sample_of[slot] = k;
        count++;
      }
    }
    owner[k] = slot;
    share[slot]++;
    part[slot] += select(0.25, weight_at(id.xy, k), veiled);
  }
  search = veiled;
  if (count == 1u && covered == 4u && !veiled && !uniform_pixel && can_skip(vec2i(id.xy), tri[0])) { work[at] = covered; return; }
  var largest = 0u;
  for (var j = 1u; j < count; j++) { if (share[j] > share[largest]) { largest = j; } }
  var kept = count;
  var item = atomicAdd(&counters[ITEMS].count, kept);
  if (item + kept > capacity(ITEMS)) { kept = 0u; item = 0u; }
  work[at] = (item << 6u) | (kept << 3u) | select(covered, VEILED, veiled);
  if (kept == 0u) { return; }
  for (var j = 0u; j < count; j++) {
    let s = surfaces[j];
    var seen = 0.0;
    if (frame.q_shadows == 2u) {
      let d = camera_ray(pixel + SAMPLE_OFFSETS[sample_of[j]]);
      let hit = hit_triangle(tri[sample_of[j]] - 1u, frame.eye, d);
      seen = share_at(hit.triangle, hit.u, hit.v, d);
    } else { seen = shadow_at(pixel + 0.5, frame.eye + camera_ray(pixel + SAMPLE_OFFSETS[sample_of[j]]) * s.t, s.n, s.t, frame.q_shadows == 1u && j == largest && share[j] > 2u); }
    let material = s.material_part & 0xffffu;
    // The radiator's tanks are of the same steel: whatever fills its pixel keeps its own shade.
    if (frame.q_shadows == 1u && (count > 1u || material == MAT_MESH_GRILLE) && fine_bars(material, frame.pixel_angle * s.t)) { seen = shade_of_bars(pixel, s, seen); }
    work[list_start(ITEMS) + item] = at | (sample_of[j] << 23u) | (select(0u, 1u, j == largest) << 27u)
      | (min(u32(turned[j] / SPREAD_STEP + 0.5), 15u) << 28u);
    light_sums[item] = vec2u(pack2x16float(vec2f(part[j], 0.0)), pack2x16float(vec2f(0.0, max(seen, 0.0))));
    if (seen < 0.0) { append(THIN, item); }
    let space = list_start(PAINTED);
    if (materials[material].kind == KIND_PAINT) {
      // Those that read their light and those that work it out in lists of their own, or a few of these hold up many of the others.
      var edged = MISS;
      if (broad_at(pixel + 0.5, frame.eye + camera_ray(pixel + SAMPLE_OFFSETS[sample_of[j]]) * s.t, s.n, s.t, s.material_part >> 16u).known <= KNOWN_PAINT) { edged = atomicAdd(&counters[EDGED_PAINT].count, 1u); }
      if (edged < capacity(EDGED_PAINT)) { work[list_start(EDGED_PAINT) + edged] = item; }
      else { work[space + atomicAdd(&counters[PAINTED].count, 1u)] = item; }
    }
    else {
      let base = materials[material];
      var woven = MISS;
      if (base.kind == KIND_TWILL || base.alpha.x != base.alpha.y) { woven = atomicAdd(&counters[WOVEN].count, 1u); }
      if (woven < capacity(WOVEN)) { work[list_start(WOVEN) + woven] = item; }
      else { work[space + capacity(ITEMS) - 1u - atomicAdd(&counters[OTHERS].count, 1u)] = item; }
    }
    item++;
  }
}

struct Item { s: Surface, d: vec3f, t: f32, id: vec2u, share: f32, major: bool }
fn load_item(i: u32) -> Item {
  let packed = work[list_start(ITEMS) + i];
  let at = packed & 0x7fffffu;
  var item: Item;
  item.id = vec2u(at % full_width(), at / full_width());
  let k = (packed >> 23u) & 3u;
  item.d = camera_ray(vec2f(item.id) + SAMPLE_OFFSETS[k]);
  let hit = hit_triangle(unpack_id(textureLoad(ids, item.id, k).xy) - 1u, frame.eye, item.d);
  item.s = surface_at(hit.triangle, hit.u, hit.v, item.d, frame.pixel_angle * hit.t);
  item.s.spread += f32(packed >> 28u) * SPREAD_STEP;
  if (frame.q_shadows == 2u) { look_around(hit.triangle, hit.u, hit.v, item.d); }
  item.t = hit.t;
  item.share = unpack2x16float(light_sums[i].x).x;
  item.major = ((packed >> 27u) & 1u) == 1u;
  return item;
}

@compute @workgroup_size(64)
fn shade_items(@builtin(global_invocation_id) thread: vec3u) {
  // The bound images tell which list it is: the half-resolution texels of paint, what is apart, or the rest. One call shades them all.
  let half = ONLY_PAINT && textureDimensions(out_probe).x > 1u;
  var item: Item;
  var i = 0u;
  var seen = 1.0;
  var pixel: vec2f;
  if (half) {
    let at = entry(SOFT_PAINT, thread.x);
    if (at == MISS) { return; }
    let texel = vec2u(at % half_width(), at / half_width());
    item.d = camera_ray(vec2f(texel * 2u + grid()) + SAMPLE_OFFSETS[3]);
    let hit = hit_triangle(unpack_id(textureLoad(ids, texel * 2u + grid(), 3).xy) - 1u, frame.eye, item.d);
    item.t = hit.t;
    item.s = surface_at(hit.triangle, hit.u, hit.v, item.d, frame.pixel_angle * hit.t);
    item.share = 1.0;
    item.major = true;
    pixel = vec2f(texel);
  } else {
    let apart = textureDimensions(out_distance).x > 1u;
    let list = select(select(OTHERS, PAINTED, ONLY_PAINT), select(WOVEN, EDGED_PAINT, ONLY_PAINT), apart);
    if (thread.x >= min(atomicLoad(&counters[list].count), capacity(list))) { return; }
    i = work[list_start(select(PAINTED, list, apart)) + select(capacity(ITEMS) - 1u - thread.x, thread.x, ONLY_PAINT || apart)];
    item = load_item(i);
    search = (work[item.id.x + item.id.y * full_width()] & 7u) == VEILED;
    take_turn(item.id);
    seen = unpack2x16float(light_sums[i].y).y;
    pixel = vec2f(item.id) + 0.5;
  }
  let c = max(shade_surface(i, item.share, item.s, item.d, item.t, pixel, seen, item.major, half), vec3f(0.0)) * item.share;
  if (half) { return; }
  light_sums[i] = vec2u(pack2x16float(c.xy), pack2x16float(vec2f(c.z, item.share)));
}

/// The share of the last pixel of `items_of` in which one sees the floor.
var<private> floor_share: f32;
/// The surfaces of a pixel, averaged as they will look on screen: a softbox many times brighter than white
/// that fills a quarter of a pixel must not turn all of it white, or every bright edge becomes a staircase.
fn items_of(head: u32) -> vec3f {
  let count = (head >> 3u) & 7u;
  var sum = vec3f(0.0);
  var weight = 0.0;
  floor_share = 1.0;
  for (var j = 0u; j < count; j++) {
    let c = light_sums[(head >> 6u) + j];
    let blue = unpack2x16float(c.y);
    let light = vec3f(unpack2x16float(c.x), blue.x);
    let share = max(blue.y, 1e-3);
    let w = 1.0 / (1.0 + luminance(light) * frame.exposure / share);
    sum += light * w;
    weight += share * w;
    floor_share -= blue.y;
  }
  return sum / max(weight + floor_share, 1e-3);
}
/// Which share of the light of a pixel, `color`, comes from faces too small to fill it: what they shine brighter than the
/// surface around them, which may be the floor, `below`. Zero where one surface fills the pixel.
fn thin_share(head: u32, color: vec3f, below: vec3f) -> f32 {
  let count = (head >> 3u) & 7u;
  var around = luminance(below);
  var most = f32(4u - (head & 7u)) * 0.25;
  for (var j = 0u; j < count; j++) {
    let c = light_sums[(head >> 6u) + j];
    let blue = unpack2x16float(c.y);
    let own = luminance(vec3f(unpack2x16float(c.x), blue.x)) / max(blue.y, 0.25);
    if (blue.y > most || (blue.y == most && own < around)) { around = own; most = blue.y; }
  }
  return saturate1(1.0 - around / max(luminance(color), 1e-6));
}
fn pixel_at(p: vec2u) -> vec3f { return items_of(work[p.x + p.y * full_width()]); }

/// Adds up the surfaces of a pixel and the floor behind them. Skipped pixels are filled in along the
/// direction in which the picture changes least.
@compute @workgroup_size(8, 8)
fn finish_pixels(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= vec2u(frame.resolution))) { return; }
  let head = work[id.x + id.y * full_width()];
  let covered = head & 7u;
  var color: vec3f;
  let guessed = head == 4u;
  var counts = select(1.0, 0.2, guessed);
  if (guessed) {
    let l = pixel_at(id.xy - vec2u(1u, 0u));
    let r = pixel_at(id.xy + vec2u(1u, 0u));
    let u = pixel_at(id.xy - vec2u(0u, 1u));
    let d = pixel_at(id.xy + vec2u(0u, 1u));
    let across = abs(luminance(l) - luminance(r)) + 1e-4;
    let along = abs(luminance(u) - luminance(d)) + 1e-4;
    color = mix(l + r, u + d, across / (across + along)) * 0.5;
  } else {
    color = items_of(head);
    let pixel = vec2f(id.xy) + 0.5;
    var below = vec3f(0.0);
    let open = floor_share;
    if (open > 1e-3) { below = shade_floor(camera_ray(pixel), pixel); color += below * open; }
    if (covered != VEILED && ((head >> 3u) & 7u) + select(0u, 1u, covered < 4u) > 1u) { counts = -0.001 - thin_share(head, color, below); }
  }
  textureStore(out_color, id.xy, vec4f(max(color, vec3f(0.0)), counts));
}
