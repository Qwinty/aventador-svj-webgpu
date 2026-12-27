// Takes the shares of baked_shares.wgsl a step nearer to those of another pose, so that nothing jumps.
struct Step { first: u32, count: u32, share: f32, turn: u32 }
@group(0) @binding(0) var<uniform> step: Step;
@group(0) @binding(1) var<storage, read> goal: array<vec2u>;
@group(0) @binding(2) var<storage, read_write> shares: array<vec2u>;
@compute @workgroup_size(64) fn fade_shares(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= step.count) { return; }
  let i = step.first + id.x;
  let old = shares[i];
  let to = goal[i];
  if (all(old == to)) { return; }
  // Fields of the sky change over one by one, each corner in an order of its own.
  var bits = old.y;
  if (step.share >= 1.0) { bits = to.y; } else {
    var h = i * 747796405u + step.turn * 2891336453u;
    for (var k = 0u; k < 30u; k++) {
      h = (h ^ (h >> 15u)) * 2246822519u + 0x9e3779b9u;
      if (f32(h >> 8u) * exp2(-24.0) < step.share) { bits = (bits & ~(1u << k)) | (to.y & (1u << k)); }
    }
  }
  shares[i] = vec2u(pack4x8unorm(mix(unpack4x8unorm(old.x), unpack4x8unorm(to.x), step.share)), bits);
}
