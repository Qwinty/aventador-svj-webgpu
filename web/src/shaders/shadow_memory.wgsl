// Remembers the half-resolution shadows while something moves. Every texel gets one ray per pair of frames, and all of
// them change over to other lamps together: where only a few lamps reach a surface, as in the open body, the whole of it
// would grow brighter and darker with them. Blending finished frames cannot help, it takes such a surface at its word.
// The car in the floor is remembered whole, light and shadow, before the floor blurs it: behind the blur one texel that catches
// a lamp in one frame only is a patch that jumps, and cutting back to the surroundings throws the average away.
@group(1) @binding(0) var ids: texture_multisampled_2d<u32>;
/// Visibility, normal and distance of this frame (`blur_shadows`); in the floor colour and how much of the texel is covered (`lay_mirror`).
@group(1) @binding(1) var shadow: texture_2d<f32>;
/// Visibility, frames in it, normal (`pack_normal`) and distance of the last frame; in the floor pressed colour and distance.
@group(1) @binding(2) var kept: texture_2d<f32>;
@group(1) @binding(3) var out_shadow: texture_storage_2d<rgba16float, write>;
@group(1) @binding(4) var out_kept: texture_storage_2d<rgba16float, write>;
struct Before {
  view_projection: mat4x4f,
  eye: vec3f,
  /// Frames to remember; 1 for none.
  frames: f32,
  /// Where its texels looked, in pixels from the corner of their 2x2.
  looked: vec2f,
  /// 1 for the image in the floor. Its eye and its matrix are the mirrored ones.
  mirrored: f32,
}
@group(1) @binding(5) var<uniform> before: Before;
@group(1) @binding(6) var<storage, read> past_pose: array<mat4x4f>;

/// The sample that stands for a texel, as in realtime.wgsl.
const LOOKS = vec2f(0.625, 0.875);
/// The samples of a texel of the floor's image; the first that meets the car speaks for it, as in `mirror_sample`.
const MIRROR_LOOKS = array<vec2f, 4>(vec2f(0.375, 0.125), vec2f(0.875, 0.375), vec2f(0.125, 0.625), vec2f(0.625, 0.875));
/// Frames that the floor's image remembers per texel over which the floor will blur it, and at most, besides the newest.
const IMAGE_FRAMES = vec2f(6.0, 7.0);
/// The same per radian turned from one frame to the next, and per metre of blur.
const SLIDES = 6.0;
/// Lamps count as sixteen times white at most, or one that a frame happens to catch flashes.
fn press(c: vec3f) -> vec3f { return c / (1.0 + max(c.x, max(c.y, c.z)) * frame.exposure * 0.06); }
fn freed(c: vec3f) -> vec3f { return c / max(1.0 - max(c.x, max(c.y, c.z)) * frame.exposure * 0.06, 1e-3); }
fn grid() -> vec2u { let k = frame.sample_index >> 1u; return vec2u((k ^ (k >> 1u)) & 1u, (k >> 1u) & 1u); }

/// An octahedral normal in one number that half precision keeps: 5 bits for each half.
fn pack_normal(e: vec2f) -> f32 { let k = floor(saturate(e * 0.5 + 0.5) * 31.0 + 0.5); return k.x * 32.0 + k.y; }
fn unpack_normal(k: f32) -> vec2f { return vec2f(floor(k / 32.0), k % 32.0) / 15.5 - 1.0; }

@compute @workgroup_size(8, 8)
fn remember_shadows(@builtin(global_invocation_id) id: vec3u) {
  let size = vec2i(textureDimensions(shadow));
  let p = vec2i(id.xy);
  if (any(p >= size)) { return; }
  var own = textureLoad(shadow, p, 0);
  let in_floor = before.mirrored > 0.0;
  var eye = frame.eye;
  var word = vec2u(0u);
  var d: vec3f;
  if (in_floor) {
    var k = 0;
    for (; k < 4; k++) {
      word = textureLoad(ids, p, k).xy;
      if (any(word != vec2u(0u))) { break; }
    }
    // Nothing of the car: what lies there is the light of a pane.
    if (k == 4) {
      textureStore(out_shadow, id.xy, own);
      textureStore(out_kept, id.xy, vec4f(0.0));
      return;
    }
    let below = vec3f(1.0, -1.0, 1.0);
    eye *= below;
    d = camera_ray((vec2f(id.xy) + MIRROR_LOOKS[k]) * 2.0) * below;
  } else {
    let at = id.xy * 2u + grid();
    d = camera_ray(vec2f(at) + LOOKS);
    word = textureLoad(ids, min(at, vec2u(frame.resolution) - 1u), 3).xy;
  }
  let packed = word.x | (word.y << 16u);
  var old = vec4f(eye + d * own.w, 1.0);
  var most = before.frames;
  var blurred = 0.0;
  let covered = own.w;
  if (packed != 0u) {
    let hit = hit_triangle(packed - 1u, eye, d);
    if (in_floor) {
      own = vec4f(press(own.rgb), hit.t);
      blurred = materials[MAT_FLOOR].alpha.x * max(hit.t - frame.eye.y / max(d.y, 1e-4), 0.0);
    }
    let a = indices[hit.triangle * 3u];
    let known = vertices[a].material_part >> 16u;
    old = past_pose[known] * vec4f(vertex_position(a) * (1.0 - hit.u - hit.v) + vertex_position(indices[hit.triangle * 3u + 1u]) * hit.u + vertex_position(indices[hit.triangle * 3u + 2u]) * hit.v, 1.0);
  }
  var seen = own.x;
  // A texel without a ray lives on what it knows.
  let traced = in_floor || own.x >= 0.0;
  var frames = select(0.0, 1.0, traced);
  let clip = before.view_projection * old;
  if (own.w > 0.0 && before.frames > 1.0 && clip.w > 0.0) {
    let from_here = ((clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5) * frame.resolution - before.looked) * 0.5;
    let base = floor(from_here);
    let f = from_here - base;
    let away = distance(old.xyz, before.eye);
    if (in_floor) {
      // A mirrored lamp slides over curved paint as the view turns, and the memory does not know: its trail is kept shorter than the floor's blur.
      let turned = distance(d, (old.xyz - before.eye) / away);
      most = 1.0 + min(blurred * min(IMAGE_FRAMES.x / (own.w * frame.pixel_angle * 2.0), SLIDES / max(turned, 1e-5)), IMAGE_FRAMES.y);
    }
    var sum = vec3f(0.0);
    var weight = 0.0;
    for (var k = 0; k < 4; k++) {
      let o = vec2i(k & 1, k >> 1);
      let q = vec2i(base) + o;
      if (any(q < vec2i(0)) || any(q >= size)) { continue; }
      let c = textureLoad(kept, q, 0);
      let turned = unpack_normal(c.z) - own.yz;
      if (c.w <= 0.0 || (!in_floor && (c.y <= 0.0 || dot(turned, turned) > 0.02)) || abs(c.w - away) > select(0.015, 0.03, in_floor) * away) { continue; }
      let w = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
      sum += c.rgb * w;
      weight += w;
    }
    if (weight > 0.05) {
      let known = sum / weight;
      frames = min(known.y + frames, before.frames);
      seen = select(known.x, mix(known.x, own.x, 1.0 / frames), traced);
      if (in_floor) {
        // A mirrored lamp slides over the paint: what is remembered stays within the wide surroundings, wider than the rungs of a highlight.
        let gone = known - own.rgb;
        var wide = vec3f(1e-4);
        for (var k = 0; k < 9; k++) {
          wide = max(wide, (press(textureLoad(shadow, clamp(p + (vec2i(k % 3, k / 3) - 1) * 2, vec2i(0), size - 1), 0).rgb) - own.rgb) * sign(gone));
        }
        let over = abs(gone) / wide;
        own = vec4f(own.rgb + gone * (1.0 - 1.0 / most) / max(max(over.x, over.y), max(over.z, 1.0)), own.w);
      }
    }
  }
  if (in_floor) {
    textureStore(out_shadow, id.xy, vec4f(freed(own.rgb), covered));
    textureStore(out_kept, id.xy, own);
    return;
  }
  textureStore(out_shadow, id.xy, vec4f(seen, own.yzw));
  textureStore(out_kept, id.xy, vec4f(seen, select(0.0, frames, own.w > 0.0), pack_normal(own.yz), own.w));
}
