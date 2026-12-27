// For shaders that know a point as three corners of a triangle and its place between them. Whoever includes this declares
// the buffer of gpu/baked.ts as `var<storage, read> baked: array<u32>`. After baked_light.wgsl.
fn baked_between(corners: vec3u, share: vec3f) -> Baked {
  let i = corners.x * 3u;
  let j = corners.y * 3u;
  let k = corners.z * 3u;
  let a = unpack4x8unorm(baked[i]) * share.x + unpack4x8unorm(baked[j]) * share.y + unpack4x8unorm(baked[k]) * share.z;
  let b = unpack4x8unorm(baked[i + 1u]) * share.x + unpack4x8unorm(baked[j + 1u]) * share.y + unpack4x8unorm(baked[k + 1u]) * share.z;
  let open = unpack4x8snorm(baked[i + 2u]) * share.x + unpack4x8snorm(baked[j + 2u]) * share.y + unpack4x8snorm(baked[k + 2u]) * share.z;
  return Baked(baked_light(a, b), open);
}
