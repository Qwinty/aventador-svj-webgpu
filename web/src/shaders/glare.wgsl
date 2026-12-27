// Light that spreads inside a camera lens around lamps. Only what is well above white takes part, so
// paint and floor stay crisp and the background stays black.
@group(0) @binding(0) var hdr: texture_2d<f32>;
@group(0) @binding(1) var glass_added: texture_2d<f32>;
@group(0) @binding(2) var glass_passed: texture_2d<f32>;
@group(0) @binding(3) var out_glare: texture_storage_2d<rgba16float, write>;

const GLARE_FROM = 1.6;

@compute @workgroup_size(8, 8)
fn gather(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(out_glare))) { return; }
  let limit = vec2i(textureDimensions(hdr)) - 1;
  let glazed = textureDimensions(glass_added).x > 1u;
  var sum = vec3f(0.0);
  for (var k = 0; k < 16; k++) {
    let q = min(vec2i(id.xy) * 4 + vec2i(k & 3, k >> 2), limit);
    var c = textureLoad(hdr, q, 0).rgb;
    // Only what glows behind the glass matters, not what the glass mirrors.
    if (max(c.x, max(c.y, c.z)) <= GLARE_FROM) { continue; }
    if (glazed) { c = c * textureLoad(glass_passed, q, 0).rgb + textureLoad(glass_added, q, 0).rgb; }
    let peak = max(c.x, max(c.y, c.z));
    sum += c * max(peak - GLARE_FROM, 0.0) / max(peak, 1e-4);
  }
  textureStore(out_glare, id.xy, vec4f(sum / 16.0, 1.0));
}

override BLUR_X: bool = true;
override BLUR_STEP: i32 = 1;
@compute @workgroup_size(8, 8)
fn spread(@builtin(global_invocation_id) id: vec3u) {
  let size = vec2i(textureDimensions(hdr));
  if (any(vec2i(id.xy) >= size)) { return; }
  let axis = select(vec2i(0, 1), vec2i(1, 0), BLUR_X) * BLUR_STEP;
  var sum = vec3f(0.0);
  var weight = 0.0;
  for (var k = -5; k <= 5; k++) {
    let q = vec2i(id.xy) + axis * k;
    let w = exp(-f32(k * k) / 14.0);
    weight += w;
    if (all(q >= vec2i(0)) && all(q < size)) { sum += textureLoad(hdr, q, 0).rgb * w; }
  }
  textureStore(out_glare, id.xy, vec4f(sum / weight, 1.0));
}
