// Leaves out of the raster passes what cannot be seen. Each view is drawn in two steps: first the clusters that
// were visible in the last frame, then, tested against the depth of those, everything else that turns out to be
// visible now. A cluster is dropped only when something already drawn covers its whole box, so nothing can go
// missing, whatever moves or opens and wherever the camera jumps.
/// Same as `XRAY_ONLY` in join.ts.
const ROLE_XRAY_ONLY = 3u;
/// The panes of a part, with its box and their draw in the mirror image.
struct Pane { box: Cluster, draw: array<u32, 5> }
struct Cluster { min: vec3f, first: u32, max: vec3f, count_part: u32 }
@group(1) @binding(0) var<storage, read> clusters: array<Cluster>;
/// Whether each cluster was visible in the last frame of this view.
@group(1) @binding(1) var<storage, read_write> seen: array<u32>;
/// Triangles to draw of each cluster, and how many come before them in its block.
@group(1) @binding(2) var<storage, read_write> chosen: array<vec2u>;
@group(1) @binding(3) var<storage, read_write> blocks: array<u32>;
@group(1) @binding(4) var<storage, read_write> drawn_indices: array<u32>;
@group(1) @binding(5) var<storage, read_write> drawn_triangles: array<u32>;
@group(1) @binding(6) var<storage, read_write> draw: array<array<u32, 5>, PORTIONS>;
/// Farthest depth per tile of 4, 16, 64 and 256 pixels, one level behind the other. At its end what `find_floor` leaves.
@group(1) @binding(7) var<storage, read_write> pyramid: array<f32>;
@group(1) @binding(8) var depth: texture_depth_multisampled_2d;
/// The clusters with something to draw, in any order: their places come from the sums. Starting a group of threads for each of
/// the others, four times a frame, took longer than the copying.
@group(1) @binding(9) var<storage, read_write> picked: array<u32>;
/// How many clusters are picked, and the groups of threads for `gather`, by portion. Apart from the rest, for `gather` is started
/// from it.
struct Gathering {
  picked: atomic<u32>,
  groups: array<array<u32, 3>, PORTIONS>,
  /// Of the mirror image, in every frame anew: whether its early step is over, and the groups of threads that make the image, the third
  /// number 0 as long as it stays empty.
  begun: u32,
  image: array<u32, 3>,
  /// Whether anything of the car was drawn into it, in this frame or, until its early step, in the last one.
  filled: u32,
  panes: array<Pane>,
}
@group(2) @binding(0) var<storage, read_write> gathering: Gathering;

/// The lists of what is drawn have room for a third of all triangles. Usually far fewer are drawn; the frame after a jump of the
/// camera needs nearly all. The early step then draws only the first portion, and what is missing counts as not drawn yet;
/// the late step draws portion after portion, each into the same lists.
const PORTIONS = 3u;
/// Groups of threads that cull the mirror image, the third number of each 0 until floor is found; see `resize` in cull.ts.
@group(2) @binding(0) var<storage, read_write> mirror_culling: array<array<atomic<u32>, 4>>;
override PORTION: u32 = 0u;

/// The second step of a view.
override LATE: bool = false;
/// Of the late step; the early one serves both views.
override MIRRORED: bool = false;
override LEVEL: u32 = 1u;
const LEVELS = 4u;
const BLOCK = 128u;

/// Whether this is the mirror image, which is half as wide. Asked where a pipeline of its own is not worth it.
fn is_mirror() -> bool { return textureDimensions(depth).x < u32(frame.resolution.x); }
fn level_size(level: u32) -> vec2u {
  var size = textureDimensions(depth);
  for (var k = 0u; k <= level; k++) { size = (size + 3u) / 4u; }
  return size;
}
fn level_start(level: u32) -> u32 {
  var at = 0u;
  for (var k = 0u; k < level; k++) { let size = level_size(k); at += size.x * size.y; }
  return at;
}

/// After the main view: which tiles of 8 pixels, 4 of the mirror image, show floor or nothing at all (0 in the last numbers of `pyramid`,
/// else 1). Every sample that `floor_in_sight` in realtime.wgsl may take for the floor counts, and what lies within a hair of it.
/// Without any the mirror image is not even culled. On the lift, whose parts have empty matrices while it is down, every tile counts:
/// there wheels turn, and their blur (wheel_blur.wgsl) remembers what stands behind the spokes also while no floor shows it.
@compute @workgroup_size(8, 8)
fn find_floor(@builtin(global_invocation_id) tile: vec3u) {
  let size = textureDimensions(depth);
  let tiles = (size + 7u) / 8u;
  if (any(tile.xy >= tiles)) { return; }
  // Depth is one constant over the distance ahead: that of the floor changes evenly over the picture. Taken a pixel nearer.
  let constant = frame.view_projection[3].z / max(frame.eye.y, 1e-4);
  let step = vec2f(2.0, -2.0) / frame.resolution;
  let down = -vec3f(frame.right.y * step.x, frame.up.y * step.y, frame.forward.y - frame.right.y + frame.up.y);
  let limit = size - 1u;
  let blocks = level_size(0u);
  var bare = pose[PART_LIFT_PAD][3].w != 0.0;
  for (var b = 0u; b < 4u && !bare; b++) {
    let block = min(tile.xy * 2u + vec2u(b & 1u, b >> 1u), blocks - 1u);
    // What the early step has covered altogether stays covered: most of the car, and there is nothing to read.
    let middle = constant * (max(dot(down, vec3f(vec2f(block * 4u) + 2.0, 1.0)), 0.0) * 1.001 + 4.0 * frame.pixel_angle);
    if (pyramid[block.x + block.y * blocks.x] > middle) { continue; }
    for (var k = 0u; k < 16u; k++) {
      let p = min(block * 4u + vec2u(k & 3u, k >> 2u), limit);
      let floor_depth = constant * (max(dot(down, vec3f(vec2f(p) + 0.5, 1.0)), 0.0) * 1.001 + frame.pixel_angle);
      bare |= textureLoad(depth, p, (p.x & 1u) + (p.y & 1u) * 2u) <= floor_depth;
      // There `floor_in_sight` takes the first sample of whatever pixel is the last.
      if (any(p == limit)) { bare |= textureLoad(depth, p, 0) <= floor_depth; }
    }
  }
  pyramid[arrayLength(&pyramid) - tiles.x * tiles.y + tile.x + tile.y * tiles.x] = select(1.0, 0.0, bare);
  if (bare && atomicLoad(&mirror_culling[0][2]) == 0u) {
    for (var k = 0u; k < arrayLength(&mirror_culling); k++) { atomicStore(&mirror_culling[k][2], 1u); }
  }
}
/// Whether `floor_in_sight` may be true for any texel in a tile of the mirror image: it looks 28 pixels far.
fn floor_near(tile: vec2i, size: vec2i) -> bool {
  let start = i32(arrayLength(&pyramid)) - size.x * size.y;
  for (var k = 0; k < 81; k++) {
    // From the middle on.
    let q = clamp(tile + (vec2i(k % 9, k / 9) + 4) % 9 - 4, vec2i(0), size - 1);
    if (pyramid[start + q.x + q.y * size.x] == 0.0) { return true; }
  }
  return false;
}

@compute @workgroup_size(8, 8)
fn first_level(@builtin(global_invocation_id) id: vec3u) {
  let size = level_size(0u);
  if (any(id.xy >= size)) { return; }
  // Nobody misses anything of the mirror image where no floor shows it: there everything counts as covered.
  if (is_mirror() && !floor_near(vec2i(id.xy), vec2i(size))) {
    pyramid[id.x + id.y * size.x] = 1.0;
    return;
  }
  let limit = vec2i(textureDimensions(depth)) - 1;
  var farthest = 1.0;
  for (var k = 0; k < 16; k++) {
    let p = min(vec2i(id.xy) * 4 + vec2i(k & 3, k >> 2), limit);
    for (var s = 0; s < 4; s++) { farthest = min(farthest, textureLoad(depth, p, s)); }
  }
  pyramid[id.x + id.y * size.x] = farthest;
}

@compute @workgroup_size(8, 8)
fn next_level(@builtin(global_invocation_id) id: vec3u) {
  let size = level_size(LEVEL);
  if (any(id.xy >= size)) { return; }
  let finer = level_size(LEVEL - 1u);
  let start = level_start(LEVEL - 1u);
  var farthest = 1.0;
  for (var k = 0u; k < 16u; k++) {
    let p = min(id.xy * 4u + vec2u(k & 3u, k >> 2u), finer - 1u);
    farthest = min(farthest, pyramid[start + p.x + p.y * finer.x]);
  }
  pyramid[level_start(LEVEL) + id.x + id.y * size.x] = farthest;
}

/// Corners of a cluster's box in clip space.
fn corners(c: Cluster) -> array<vec4f, 8> {
  var out: array<vec4f, 8>;
  let place = pose[c.count_part >> 16u];
  let mirrored = MIRRORED || (!LATE && is_mirror());
  for (var k = 0u; k < 8u; k++) {
    let world = place * vec4f(select(c.min, c.max, vec3<bool>((k & 1u) != 0u, (k & 2u) != 0u, (k & 4u) != 0u)), 1.0);
    if (mirrored) { out[k] = frame.mirror_view_projection * world; } else { out[k] = frame.view_projection * world; }
  }
  return out;
}

/// Whether the whole box lies beyond one side of the picture or behind the camera.
fn out_of_view(box: array<vec4f, 8>) -> bool {
  var beyond = 31u;
  for (var k = 0u; k < 8u; k++) {
    let p = box[k];
    beyond &= select(0u, 1u, p.x < -p.w) | select(0u, 2u, p.x > p.w) | select(0u, 4u, p.y < -p.w) | select(0u, 8u, p.y > p.w) | select(0u, 16u, p.w <= 0.0);
  }
  return beyond != 0u;
}

/// Whether what is drawn so far covers the whole box.
fn covered(box: array<vec4f, 8>) -> bool {
  var lo = vec2f(INFINITY);
  var hi = vec2f(-INFINITY);
  var w = INFINITY;
  var behind = 0u;
  for (var k = 0u; k < 8u; k++) {
    let p = box[k];
    // It reaches the camera.
    if (p.w <= p.z) {
      if (!MIRRORED) { return false; }
      behind |= 1u << k;
      continue;
    }
    w = min(w, p.w);
    lo = min(lo, p.xy / p.w);
    hi = max(hi, p.xy / p.w);
  }
  // The floor pan stands over the eye below the floor all the time: there the box ends where the picture begins, on each edge. Bit by
  // bit: a loop of known length the driver writes out in full, and the browser's store has little room.
  if (behind != 0u) { w = box[0].z * 1.001; }
  for (; behind != 0u; behind &= behind - 1u) {
    let k = firstTrailingBit(behind);
    let p = box[k];
    for (var e = 1u; e < 8u; e *= 2u) {
      let q = box[k ^ e];
      if (q.w <= q.z) { continue; }
      let cut = mix(p, q, (p.z - p.w) / (q.w - p.w)).xy / p.z;
      lo = min(lo, cut);
      hi = max(hi, cut);
    }
  }
  // Depth is one constant over the distance; a hair nearer makes up for rounding.
  let nearest = box[0].z / w * 1.0002;
  let size = vec2f(textureDimensions(depth));
  let from_pixel = clamp((vec2f(lo.x, -hi.y) * 0.5 + 0.5) * size - 1.0, vec2f(0.0), size - 1.0);
  let to_pixel = clamp((vec2f(hi.x, -lo.y) * 0.5 + 0.5) * size + 1.0, vec2f(0.0), size - 1.0);
  let a = vec2u(from_pixel);
  let b = vec2u(to_pixel);
  // The finest level on which the box spans few tiles; more of them where they hold mostly the hard edges of `find_floor`.
  let few = vec2u(select(3u, 15u, MIRRORED));
  var level = 0u;
  while (level + 1u < LEVELS && any((b >> vec2u(2u * level + 2u)) - (a >> vec2u(2u * level + 2u)) > few)) { level++; }
  let first = a >> vec2u(2u * level + 2u);
  let last = b >> vec2u(2u * level + 2u);
  let row = level_size(level).x;
  let start = level_start(level);
  for (var y = first.y; y <= last.y; y++) {
    for (var x = first.x; x <= last.x; x++) { if (nearest >= pyramid[start + x + y * row]) { return false; } }
  }
  return true;
}

@compute @workgroup_size(64)
fn choose(@builtin(global_invocation_id) id: vec3u) {
  // Behind the clusters come the panes, which have none, for the late step of the mirror image: 64 pieces of the box of each part.
  let pane = MIRRORED && LATE && id.x >= arrayLength(&clusters);
  let which = (id.x - arrayLength(&clusters)) / 64u;
  var c: Cluster;
  if (pane) {
    if (which >= arrayLength(&gathering.panes)) { return; }
    c = gathering.panes[which].box;
    let piece = (c.max - c.min) * 0.25;
    c.min += piece * vec3f(vec3u(id.x, id.x >> 2u, id.x >> 4u) & vec3u(3u));
    c.max = c.min + piece;
  } else {
    if (id.x >= arrayLength(&clusters)) { return; }
    c = clusters[id.x];
  }
  let role = roles[c.count_part >> 16u];
  // Some parts are drawn only when one looks inside; the casings are then a layer of their own (casings.wgsl).
  let looking = frame.inside > 0.0;
  let glass = frame.inside >= 1.0;
  let shown = (looking || role != ROLE_XRAY_ONLY) && (pane || !(glass && role == ROLE_GLASS_CASING));
  let box = corners(c);
  let in_view = shown && !out_of_view(box);
  var wanted = !pane && in_view && seen[id.x] == 1u;
  if (LATE) {
    let visible = in_view && !covered(box);
    if (pane) {
      if (visible) {
        gathering.panes[which].draw[1] = 1u;
        gathering.image[2] = 1u;
        gathering.filled = 1u;
      }
      return;
    }
    seen[id.x] = select(0u, 1u, visible);
    // Its sums are still those of the early step, which may have had no room for all of it.
    let drawn = wanted && chosen[id.x].y + blocks[id.x / BLOCK] + (c.count_part & 0xffffu) <= arrayLength(&drawn_triangles);
    wanted = visible && !drawn;
  }
  chosen[id.x] = vec2u(select(0u, c.count_part & 0xffffu, wanted), 0u);
  if (wanted) { picked[atomicAdd(&gathering.picked, 1u)] = id.x; }
}

/// Running sums in two steps. The clusters keep their order, so the same picture is always drawn the same way. In each of them a few
/// threads share the row: one alone waits for every number, and that took longer than the culling.
const SUMMERS = 16u;
var<workgroup> shares: array<u32, SUMMERS>;
@compute @workgroup_size(SUMMERS)
fn sum_block(@builtin(workgroup_id) block: vec3u, @builtin(local_invocation_index) thread: u32) {
  let start = block.x * BLOCK + thread * (BLOCK / SUMMERS);
  let to = min(start + BLOCK / SUMMERS, arrayLength(&clusters));
  var sum = 0u;
  for (var i = start; i < to; i++) { sum += chosen[i].x; }
  shares[thread] = sum;
  workgroupBarrier();
  sum = 0u;
  for (var k = 0u; k < thread; k++) { sum += shares[k]; }
  for (var i = start; i < to; i++) {
    chosen[i].y = sum;
    sum += chosen[i].x;
  }
  if (thread == SUMMERS - 1u) { blocks[block.x] = sum; }
}
@compute @workgroup_size(SUMMERS)
fn sum_all(@builtin(local_invocation_index) thread: u32) {
  let count = (arrayLength(&clusters) + BLOCK - 1u) / BLOCK;
  let share = (count + SUMMERS - 1u) / SUMMERS;
  let to = min((thread + 1u) * share, count);
  var sum = 0u;
  for (var b = thread * share; b < to; b++) { sum += blocks[b]; }
  shares[thread] = sum;
  workgroupBarrier();
  sum = 0u;
  for (var k = 0u; k < thread; k++) { sum += shares[k]; }
  for (var b = thread * share; b < to; b++) {
    let own = blocks[b];
    blocks[b] = sum;
    sum += own;
  }
  // The last one has the whole.
  if (thread != SUMMERS - 1u) { return; }
  let room = arrayLength(&drawn_triangles);
  // Read, and back to none for the next step.
  let clusters_picked = atomicExchange(&gathering.picked, 0u);
  // Nothing may have been summed at all (`find_floor`).
  if (clusters_picked == 0u) { sum = 0u; }
  if (is_mirror()) {
    // Once more after the last frame with something in it: that writes the emptiness which stays.
    if (clusters_picked > 0u || gathering.filled > 0u) { gathering.image[2] = 1u; }
    gathering.filled = select(0u, 1u, clusters_picked > 0u || (gathering.begun > 0u && gathering.filled > 0u));
    gathering.begun = 1u;
  }
  for (var k = 0u; k < PORTIONS; k++) {
    let drawn = min(max(sum, k * room) - k * room, room);
    draw[k] = array<u32, 5>(drawn * 3u, 1u, 0u, 0u, 0u);
    gathering.groups[k] = array<u32, 3>(select(0u, clusters_picked, drawn > 0u), 1u, 1u);
  }
}

/// One group of threads per picked cluster.
@compute @workgroup_size(64)
fn gather(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) thread: u32) {
  let cluster = picked[group.x];
  let own = chosen[cluster];
  let first = clusters[cluster].first;
  let start = own.y + blocks[cluster / BLOCK];
  let room = arrayLength(&drawn_triangles);
  for (var i = thread; i < own.x; i += 64u) {
    let from_triangle = first + i;
    // Below the portion it wraps round, which is over the room as well.
    let to_triangle = start + i - PORTION * room;
    if (to_triangle >= room) { continue; }
    drawn_triangles[to_triangle] = from_triangle;
    drawn_indices[to_triangle * 3u] = indices[from_triangle * 3u];
    drawn_indices[to_triangle * 3u + 1u] = indices[from_triangle * 3u + 1u];
    drawn_indices[to_triangle * 3u + 2u] = indices[from_triangle * 3u + 2u];
  }
}
