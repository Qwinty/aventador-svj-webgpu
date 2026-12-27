// Leaves out of the raster passes what cannot be seen. Each view is drawn in two steps: first the clusters that
// were visible in the last frame, then, tested against the depth of those, everything else that turns out to be
// visible now. A cluster is dropped only when something already drawn covers its whole box, so nothing can go
// missing, whatever moves or opens and wherever the camera jumps.
/// Same as `XRAY_ONLY` in join.ts.
const ROLE_XRAY_ONLY = 3u;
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
/// Farthest depth per tile of 4, 16, 64 and 256 pixels, one level behind the other.
@group(1) @binding(7) var<storage, read_write> pyramid: array<f32>;
@group(1) @binding(8) var depth: texture_depth_multisampled_2d;
/// The clusters with something to draw, in any order: their places come from the sums. Starting a group of threads for each of
/// the others, four times a frame, took longer than the copying.
@group(1) @binding(9) var<storage, read_write> picked: array<u32>;
/// How many clusters are picked, and the groups of threads for `gather`, by portion. Apart from the rest, for `gather` is started
/// from it.
struct Gathering { picked: atomic<u32>, groups: array<array<u32, 3>, PORTIONS> }
@group(2) @binding(0) var<storage, read_write> gathering: Gathering;

/// The lists of what is drawn have room for a third of all triangles. Usually far fewer are drawn; the frame after a jump of the
/// camera needs nearly all. The early step then draws only the first portion, and what is missing counts as not drawn yet;
/// the late step draws portion after portion, each into the same lists.
const PORTIONS = 3u;
override PORTION: u32 = 0u;

override MIRRORED: bool = false;
/// The second step of a view.
override LATE: bool = false;
override LEVEL: u32 = 1u;
const LEVELS = 4u;
const BLOCK = 128u;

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

@compute @workgroup_size(8, 8)
fn first_level(@builtin(global_invocation_id) id: vec3u) {
  let size = level_size(0u);
  if (any(id.xy >= size)) { return; }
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
  for (var k = 0u; k < 8u; k++) {
    let world = place * vec4f(select(c.min, c.max, vec3<bool>((k & 1u) != 0u, (k & 2u) != 0u, (k & 4u) != 0u)), 1.0);
    if (MIRRORED) { out[k] = frame.mirror_view_projection * world; } else { out[k] = frame.view_projection * world; }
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
  for (var k = 0u; k < 8u; k++) {
    let p = box[k];
    // It reaches the camera.
    if (p.w <= p.z) { return false; }
    w = min(w, p.w);
    lo = min(lo, p.xy / p.w);
    hi = max(hi, p.xy / p.w);
  }
  // Depth is one constant over the distance; a hair nearer makes up for rounding.
  let nearest = box[0].z / w * 1.0002;
  let size = vec2f(textureDimensions(depth));
  let from_pixel = clamp((vec2f(lo.x, -hi.y) * 0.5 + 0.5) * size - 1.0, vec2f(0.0), size - 1.0);
  let to_pixel = clamp((vec2f(hi.x, -lo.y) * 0.5 + 0.5) * size + 1.0, vec2f(0.0), size - 1.0);
  let a = vec2u(from_pixel);
  let b = vec2u(to_pixel);
  // The finest level on which the box spans few tiles.
  var level = 0u;
  while (level + 1u < LEVELS && any((b >> vec2u(2u * level + 2u)) - (a >> vec2u(2u * level + 2u)) > vec2u(3u))) { level++; }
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
  if (id.x >= arrayLength(&clusters)) { return; }
  let c = clusters[id.x];
  let role = roles[c.count_part >> 16u];
  // Some parts are drawn only when one looks inside; the casings are then a layer of their own (casings.wgsl).
  let looking = frame.inside > 0.0;
  let glass = frame.inside >= 1.0;
  let shown = (looking || role != ROLE_XRAY_ONLY) && !(glass && role == ROLE_GLASS_CASING);
  let box = corners(c);
  let in_view = shown && !out_of_view(box);
  var wanted = in_view && seen[id.x] == 1u;
  if (LATE) {
    let visible = in_view && !covered(box);
    seen[id.x] = select(0u, 1u, visible);
    // Its sums are still those of the early step, which may have had no room for all of it.
    let drawn = wanted && chosen[id.x].y + blocks[id.x / BLOCK] + (c.count_part & 0xffffu) <= arrayLength(&drawn_triangles);
    wanted = visible && !drawn;
  }
  chosen[id.x] = vec2u(select(0u, c.count_part & 0xffffu, wanted), 0u);
  if (wanted) { picked[atomicAdd(&gathering.picked, 1u)] = id.x; }
}

/// Running sums in two steps. The clusters keep their order, so the same picture is always drawn the same way.
@compute @workgroup_size(1)
fn sum_block(@builtin(global_invocation_id) id: vec3u) {
  var sum = 0u;
  for (var i = id.x * BLOCK; i < min((id.x + 1u) * BLOCK, arrayLength(&clusters)); i++) {
    chosen[i].y = sum;
    sum += chosen[i].x;
  }
  blocks[id.x] = sum;
}
@compute @workgroup_size(1)
fn sum_all() {
  var sum = 0u;
  for (var b = 0u; b * BLOCK < arrayLength(&clusters); b++) {
    let own = blocks[b];
    blocks[b] = sum;
    sum += own;
  }
  let room = arrayLength(&drawn_triangles);
  // Read, and back to none for the next step.
  let clusters_picked = atomicExchange(&gathering.picked, 0u);
  for (var k = 0u; k < PORTIONS; k++) {
    let count = min(max(sum, k * room) - k * room, room);
    draw[k] = array<u32, 5>(count * 3u, 1u, 0u, 0u, 0u);
    gathering.groups[k] = array<u32, 3>(select(0u, clusters_picked, count > 0u), 1u, 1u);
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
