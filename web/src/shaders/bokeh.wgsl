// The blur of a lens for the real-time picture, laid over it after its frames have been blended: so nothing here gets into
// the history, and what comes in is as calm as the sharp picture. What lies behind the focus and what lies before it are
// gathered apart, at half size, each only from its own pixels: the sharp edge between them never bleeds into either.
// Sizes of blur are radii in pixels of the half-size picture, positive behind the focus and negative before it.
struct Lens {
  /// Where the last frame's camera saw a point, and where that of the path-traced picture did which is leaving.
  last: mat4x4f,
  traced: mat4x4f,
  eye: vec3f,
  /// Radius of the blur for a difference of 1/m between the distance of a thing and that of the focus.
  scale: f32,
  /// Scaled by tan(fov/2). Without the shift of the frame: what it steadies belongs to the pixels of the screen.
  right: vec3f, focus: f32,
  /// Share of the traced picture that still shows.
  up: vec3f, leaves: f32,
  forward: vec3f,
  /// Share of this frame in how blurred a pixel is; 1 when there was none before.
  fresh: f32,
}
@group(0) @binding(0) var<uniform> lens: Lens;
@group(0) @binding(1) var linear_clamp: sampler;
@group(0) @binding(2) var depth: texture_depth_multisampled_2d;
/// How far from the floor lies what it mirrors, at half size.
@group(0) @binding(3) var mirror_distance: texture_2d<f32>;
@group(0) @binding(4) var picture: texture_2d<f32>;

/// From here on a thing counts as blurred at all.
const LEAST = 0.15;
/// Between these the sharp picture gives way to the half-size one.
const GIVES_WAY = vec2f(0.25, 0.8);
const WIDEST = 14.0;
/// Blades of the opening, as in pathtracer.wgsl.
const BLADES = 9.0;
/// Of the camera, as in gpu/math.ts.
const NEAR = 0.02;

/// Along the ray through this place of the picture (0..1), one metre ahead.
fn ray(uv: vec2f) -> vec3f { return lens.forward + lens.right * (uv.x * 2.0 - 1.0) + lens.up * (1.0 - uv.y * 2.0); }
/// 1 / metres ahead of what the floor shows here; 0 above the horizon.
fn floor_nearness(uv: vec2f) -> f32 {
  let d = ray(uv);
  if (d.y >= -1e-4) { return 0.0; }
  let size = vec2i(textureDimensions(mirror_distance));
  let mirrored = textureLoad(mirror_distance, clamp(vec2i(uv * vec2f(size)), vec2i(0), size - 1), 0).x;
  return 1.0 / (lens.eye.y / -d.y + mirrored / length(d));
}
/// 1 / metres ahead of the four samples of a pixel; the frames may be coarser than the screen.
fn nearness(uv: vec2f) -> vec4f {
  let size = vec2i(textureDimensions(depth));
  let p = clamp(vec2i(uv * vec2f(size)), vec2i(0), size - 1);
  let d = vec4f(textureLoad(depth, p, 0), textureLoad(depth, p, 1), textureLoad(depth, p, 2), textureLoad(depth, p, 3));
  let n = d / NEAR;
  // The floor has a depth too; nothing of the car lies so low. The frame's shift adds up to a pixel to its height.
  let low = lens.eye.y * n + ray(uv).y < 0.005 * n + 0.001;
  if (!any(low)) { return n; }
  return select(n, vec4f(floor_nearness(uv)), low);
}
fn blurs(nearness: vec4f) -> vec4f { return clamp(lens.scale * (lens.focus - nearness), vec4f(-WIDEST), vec4f(WIDEST)); }

// ---------------------------------------------------------------- half the size
/// Behind the focus and before it: colour times presence, and presence.
@group(1) @binding(0) var out_far: texture_storage_2d<rgba16float, write>;
@group(1) @binding(1) var out_near: texture_storage_2d<rgba16float, write>;
/// Radii times presence: behind, before.
@group(1) @binding(2) var out_radii: texture_storage_2d<rgba16float, write>;
/// The widest of 8x8: behind, before.
@group(1) @binding(3) var out_tiles: texture_storage_2d<rgba16float, write>;

var<workgroup> tile: array<vec2f, 64>;

@compute @workgroup_size(8, 8)
fn prepare(@builtin(global_invocation_id) id: vec3u, @builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) index: u32) {
  let size = vec2i(textureDimensions(picture));
  var far = vec4f(0.0);
  var near = vec4f(0.0);
  var radii = vec2f(0.0);
  for (var i = 0; i < 4; i++) {
    let p = min(vec2i(id.xy) * 2 + vec2i(i & 1, i >> 1), size - 1);
    let b = blurs(nearness((vec2f(p) + 0.5) / vec2f(size)));
    // By its nearest sample: a pixel with a bit of something sharp in it shows some of that.
    let r = min(min(b.x, b.y), min(b.z, b.w));
    let presence = saturate((abs(r) - LEAST) * 4.0);
    let c = vec4f(max(textureLoad(picture, p, 0).rgb, vec3f(0.0)), 1.0) * presence * 0.25;
    if (r > 0.0) { far += c; radii.x += r * presence * 0.25; } else { near += c; radii.y -= r * presence * 0.25; }
  }
  textureStore(out_far, id.xy, far);
  textureStore(out_near, id.xy, near);
  textureStore(out_radii, id.xy, vec4f(radii, 0.0, 0.0));
  tile[index] = select(vec2f(0.0), radii / max(vec2f(far.a, near.a), vec2f(1e-4)), vec2f(far.a, near.a) > vec2f(0.0));
  workgroupBarrier();
  if (index != 0u) { return; }
  var most = vec2f(0.0);
  for (var i = 0; i < 64; i++) { most = max(most, tile[i]); }
  textureStore(out_tiles, group.xy, vec4f(most, 0.0, 0.0));
}

// ---------------------------------------------------------------- the opening of the lens
@group(1) @binding(0) var far_part: texture_2d<f32>;
@group(1) @binding(1) var near_part: texture_2d<f32>;
@group(1) @binding(2) var radii_part: texture_2d<f32>;
@group(1) @binding(3) var tiles: texture_2d<f32>;
/// Colour times share, and share: of the far one only whether there is any, of the near one how much it covers.
@group(1) @binding(4) var out_far_blur: texture_storage_2d<rgba16float, write>;
@group(1) @binding(5) var out_near_blur: texture_storage_2d<rgba16float, write>;

var<workgroup> widest: vec2f;

/// The `i`-th of `n` places on the edge of the opening, whose corners lie at 1.
fn on_edge(i: i32, n: i32) -> vec2f {
  let t = f32(i) / f32(n) * BLADES;
  let a = vec2f(floor(t), floor(t) + 1.0) * (2.0 * 3.14159265 / BLADES);
  return mix(vec2f(sin(a.x), cos(a.x)), vec2f(sin(a.y), cos(a.y)), fract(t));
}
/// Rings of 9, 18, 27 samples: no more than the blur needs.
fn rings(r: f32) -> i32 { return select(select(3, 2, r < 4.0), 1, r < 1.0); }

@compute @workgroup_size(8, 8)
fn gather(@builtin(global_invocation_id) id: vec3u, @builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) index: u32) {
  if (index == 0u) {
    // Blur reaches over the borders of a tile.
    var most = vec2f(0.0);
    let last = vec2i(textureDimensions(tiles)) - 1;
    for (var y = -1; y <= 1; y++) {
      for (var x = -1; x <= 1; x++) {
        let t = vec2i(group.xy) + vec2i(x, y);
        if (all(t >= vec2i(0)) && all(t <= last)) { most = max(most, textureLoad(tiles, t, 0).xy); }
      }
    }
    widest = most;
  }
  let reach = workgroupUniformLoad(&widest);
  let p = vec2i(id.xy);
  let texel = 1.0 / vec2f(textureDimensions(far_part));
  let uv = (vec2f(p) + 0.5) * texel;

  var far = vec4f(0.0);
  if (reach.x > 0.0) {
    far = textureLoad(far_part, p, 0);
    // What is less blurred than its background keeps its own size, or the background would run over it.
    let own = textureLoad(radii_part, p, 0).x;
    let r = select(reach.x, own / max(far.a, 1e-4), far.a > 0.05);
    let n = rings(r);
    for (var ring = 1; ring <= n; ring++) {
      let away = r * f32(ring) / f32(n);
      for (var i = 0; i < ring * 9; i++) {
        let q = uv + on_edge(i, ring * 9) * away * texel;
        let c = textureSampleLevel(far_part, linear_clamp, q, 0.0);
        if (c.a < 0.01) { continue; }
        let its = textureSampleLevel(radii_part, linear_clamp, q, 0.0).x / c.a;
        far += c * saturate(its - away + 1.0);
      }
    }
    far = select(vec4f(0.0), vec4f(far.rgb / max(far.a, 1e-4), 1.0), far.a > 1e-3);
  }
  textureStore(out_far_blur, p, far);

  var near = vec4f(0.0);
  if (reach.y > 0.0) {
    near = textureLoad(near_part, p, 0);
    var all = 1.0;
    let r = reach.y;
    let n = rings(r);
    for (var ring = 1; ring <= n; ring++) {
      let away = r * f32(ring) / f32(n);
      for (var i = 0; i < ring * 9; i++) {
        all += 1.0;
        let q = uv + on_edge(i, ring * 9) * away * texel;
        let c = textureSampleLevel(near_part, linear_clamp, q, 0.0);
        if (c.a < 0.01) { continue; }
        let its = max(textureSampleLevel(radii_part, linear_clamp, q, 0.0).y / c.a, 0.3);
        // A smaller disc is met by fewer samples, each of which stands for more of it.
        near += c * saturate(its - away + 1.0) * min(square(r / its), 6.0);
      }
    }
    // Half covered is the edge of the thing itself: it must be blurred there already, and its own sharp edge gone.
    near = vec4f(near.rgb / max(near.a, 1e-4), 1.0) * saturate(2.0 * near.a / all);
  }
  textureStore(out_near_blur, p, near);
}
fn square(x: f32) -> f32 { return x * x; }

// ---------------------------------------------------------------- over the sharp picture
@group(1) @binding(0) var far_blur: texture_2d<f32>;
@group(1) @binding(1) var near_blur: texture_2d<f32>;
/// What this made of the last frame; alpha: how much its pixels were blurred.
@group(1) @binding(2) var before: texture_2d<f32>;
/// The path-traced picture that the camera has just left.
@group(1) @binding(3) var traced: texture_2d<f32>;
@group(1) @binding(4) var out_picture: texture_storage_2d<rgba16float, write>;

fn gives_way(r: vec4f) -> f32 { return dot(smoothstep(vec4f(GIVES_WAY.x), vec4f(GIVES_WAY.y), r), vec4f(0.25)); }
fn seen_by(view: mat4x4f, at: vec3f) -> vec2f {
  let c = view * vec4f(at, 1.0);
  return vec2f(0.5 + 0.5 * c.x / c.w, 0.5 - 0.5 * c.y / c.w);
}

@compute @workgroup_size(8, 8)
fn compose(@builtin(global_invocation_id) id: vec3u) {
  let size = vec2i(textureDimensions(picture));
  let p = vec2i(id.xy);
  if (any(p >= size)) { return; }
  let pixel = 1.0 / vec2f(size);
  let uv = (vec2f(p) + 0.5) * pixel;
  let n = nearness(uv);
  var w = gives_way(blurs(n));
  // Where the thing nearest in this pixel was.
  let at = lens.eye + ray(uv) / max(max(max(n.x, n.y), max(n.z, n.w)), 1e-3);

  if (lens.fresh < 1.0) {
    // Which samples of an edge fall on what changes with every frame, the edge does not: it is taken from several.
    let q = seen_by(lens.last, at);
    if (all(q > vec2f(0.0)) && all(q < vec2f(1.0))) {
      var low = w;
      var high = w;
      for (var i = 0; i < 4; i++) {
        let step = vec2f(select(-1.0, 1.0, (i & 1) == 0), select(-1.0, 1.0, i < 2));
        let beside = gives_way(blurs(nearness(uv + step * pixel)));
        low = min(low, beside);
        high = max(high, beside);
      }
      w = mix(clamp(textureSampleLevel(before, linear_clamp, q, 0.0).a, low, high), w, lens.fresh);
    }
  }
  let sharp = textureLoad(picture, p, 0).rgb;
  let far = textureSampleLevel(far_blur, linear_clamp, uv, 0.0);
  let near = textureSampleLevel(near_blur, linear_clamp, uv, 0.0);
  var c = mix(sharp, far.rgb / max(far.a, 1e-4), w * saturate(far.a * 8.0));
  c = c * (1.0 - near.a) + near.rgb;
  if (lens.leaves > 0.0) {
    let q = seen_by(lens.traced, at);
    // It ends softly where it saw no farther.
    let inside = min(min(q.x, 1.0 - q.x), min(q.y, 1.0 - q.y));
    if (inside > 0.0) { c = mix(c, textureSampleLevel(traced, linear_clamp, q, 0.0).rgb, lens.leaves * saturate(inside * 16.0)); }
  }
  textureStore(out_picture, p, vec4f(c, w));
}

// ---------------------------------------------------------------- what the focus is chosen by
@group(1) @binding(0) var<storage, read> points: array<vec2f>;
@group(1) @binding(1) var<storage, read_write> aheads: array<f32>;
@group(1) @binding(2) var seen_depth: texture_depth_multisampled_2d;

/// Metres ahead of the car or the floor at each point, behind panes; 0 where there is nothing.
@compute @workgroup_size(64)
fn sound(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= arrayLength(&points)) { return; }
  let size = vec2i(textureDimensions(seen_depth));
  let d = textureLoad(seen_depth, clamp(vec2i(points[id.x] * vec2f(size)), vec2i(0), size - 1), 0);
  aheads[id.x] = select(0.0, NEAR / d, d > 0.0);
}
