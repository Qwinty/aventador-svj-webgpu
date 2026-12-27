// Variance-guided a-trous filter over the path tracer's running mean. The tolerance of every
// comparison is the measured standard error of the pixel, so real detail (flakes, weave) that has
// converged passes untouched and the filter fades out on its own as samples accumulate.
@group(1) @binding(0) var<storage, read> accumulator: array<vec4f>;
@group(1) @binding(1) var<storage, read> guides: array<vec4u>;
@group(1) @binding(2) var source: texture_2d<f32>;
@group(1) @binding(3) var target_image: texture_storage_2d<rgba16float, write>;
struct Pass { step: i32 }
@group(1) @binding(4) var<uniform> pass_info: Pass;

/// Mean colour, and in alpha the standard error of its luminance.
@compute @workgroup_size(8, 8)
fn resolve_accumulator(@builtin(global_invocation_id) id: vec3u) {
  let size = vec2u(frame.resolution);
  if (any(id.xy >= size)) { return; }
  let n = f32(max(frame.accumulated, 1u));
  let raw = accumulator[id.y * size.x + id.x] / n;
  let mean = luminance(raw.rgb);
  var variance = max(raw.w - mean * mean, 0.0);
  if (n < 8.0) {
    // Too few samples for a temporal estimate: use the neighbourhood instead.
    var m1 = 0.0;
    var m2 = 0.0;
    var count = 0.0;
    for (var y = -2; y <= 2; y++) {
      for (var x = -2; x <= 2; x++) {
        let q = vec2i(id.xy) + vec2i(x, y);
        if (any(q < vec2i(0)) || any(q >= vec2i(size))) { continue; }
        let l = luminance(accumulator[u32(q.y) * size.x + u32(q.x)].rgb) / n;
        m1 += l;
        m2 += l * l;
        count += 1.0;
      }
    }
    variance = max(variance, max(m2 / count - square(m1 / count), 0.0) * n);
  }
  textureStore(target_image, id.xy, vec4f(raw.rgb, sqrt(variance / n)));
}

/// There is a lens. A pipeline of its own: without one the picture has to stay the same to the last bit.
override BLURRED: bool = false;

struct GuideSample { normal: vec3f, depth: f32, albedo: vec3f, blur: f32 }
fn read_guide(q: vec2i, width: i32) -> GuideSample {
  let g = guides[u32(q.y * width + q.x)];
  let a = vec4f(unpack2x16float(g.x), unpack2x16float(g.y));
  let b = vec4f(unpack2x16float(g.z), unpack2x16float(g.w));
  return GuideSample(a.xyz, a.w, b.xyz, b.w);
}

@compute @workgroup_size(8, 8)
fn filter_pass(@builtin(global_invocation_id) id: vec3u) {
  let size = vec2i(frame.resolution);
  let p = vec2i(id.xy);
  if (any(p >= size)) { return; }
  let center = textureLoad(source, p, 0);
  let g = read_guide(p, size.x);
  // The error itself is noisy: judge it over the immediate neighbours, or as far as the lens has spread everything.
  var spread = 1;
  if (BLURRED) { spread = max(1, i32(min(g.blur * 0.25, 4.0))); }
  var err = 0.0;
  var around = 0.0;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let q = clamp(p + vec2i(x, y) * spread, vec2i(0), size - 1);
      let near = textureLoad(source, q, 0);
      let part = select(0.5, 1.0, x == 0) * select(0.5, 1.0, y == 0) * 0.25;
      err += near.a * part;
      if (BLURRED) { around += luminance(near.rgb) * part; }
    }
  }
  if (err < 1e-6) { textureStore(target_image, p, center); return; }
  let kernel = array<f32, 3>(0.375, 0.25, 0.0625);
  var sum = center.rgb * 0.140625;
  var weight = 0.140625;
  var error2 = square(center.a * 0.140625);
  var error = center.a * 0.140625;
  var lc = luminance(center.rgb);
  // One bright sample in a wide blur is noise, whatever its own error says: its surroundings know the brightness.
  var wide = 0.0;
  if (BLURRED) {
    wide = saturate(g.blur / 3.0 - 1.0);
    lc = mix(lc, around, wide);
  }
  let guide_error = 0.02 + 0.25 / sqrt(f32(max(frame.accumulated, 1u)));
  for (var y = -2; y <= 2; y++) {
    for (var x = -2; x <= 2; x++) {
      if (x == 0 && y == 0) { continue; }
      let q = p + vec2i(x, y) * pass_info.step;
      if (any(q < vec2i(0)) || any(q >= size)) { continue; }
      let c = textureLoad(source, q, 0);
      let h = read_guide(q, size.x);
      let dn = g.normal - h.normal;
      let da = (g.albedo - h.albedo) / (g.albedo + h.albedo + 0.02);
      let dz = abs(g.depth - h.depth) / (0.02 * f32(pass_info.step) + 0.012 * g.depth);
      let dl = abs(luminance(c.rgb) - lc) / (2.2 * err + 1e-6);
      var w = kernel[abs(x)] * kernel[abs(y)] * exp(-dot(dn, dn) / square(0.05 + guide_error) - dot(da, da) / square(0.08 + guide_error) - dz * dz - dl);
      // Pixels closer than half of their blur show the same things, however different what each of their rays has met.
      // Both must be blurred, or what is sharp would bleed into what lies behind it.
      if (BLURRED) {
        let apart = length(vec2f(vec2i(x, y) * pass_info.step)) / max(min(g.blur, h.blur), 1e-3);
        let told = saturate(2.0 * apart - 1.0);
        w = kernel[abs(x)] * kernel[abs(y)] * exp(-told * (dot(dn, dn) / square(0.05 + guide_error) + dot(da, da) / square(0.08 + guide_error) + dz * dz) - saturate(5.0 * apart - 0.5) * dl);
      }
      sum += c.rgb * w;
      error2 += square(c.a * w);
      error += c.a * w;
      weight += w;
    }
  }
  // Once the error is small next to the image, what is left is flake and weave: hand it back.
  var strength = saturate((err / (lc + 0.02) - 0.02) / 0.06);
  var left = sqrt(error2);
  if (BLURRED) {
    // In a wide blur there is neither, only grain. And what one pass has left there is shared by neighbours:
    // taken for independent, it would look too small to the next pass, which would keep it.
    strength = max(strength, wide);
    left = mix(left, error, 0.5 * wide);
  }
  textureStore(target_image, p, mix(center, vec4f(sum / weight, left / weight), strength));
}
