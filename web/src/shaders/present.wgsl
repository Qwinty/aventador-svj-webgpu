// The one place where scene radiance becomes display colour, for both renderers.
@group(1) @binding(0) var hdr: texture_2d<f32>;
/// Glass in front of the opaque image: light it adds and light it lets through.
@group(1) @binding(1) var glass_added: texture_2d<f32>;
@group(1) @binding(2) var glass_passed: texture_2d<f32>;
@group(1) @binding(3) var outline_mask: texture_2d<f32>;
/// Premultiplied display colour.
@group(1) @binding(4) var ribbons: texture_2d<f32>;
/// Glare of the lamps at quarter resolution: tight and wide.
@group(1) @binding(5) var glare_near: texture_2d<f32>;
@group(1) @binding(6) var glare_far: texture_2d<f32>;
@group(1) @binding(7) var linear_clamp: sampler;
/// Vapour and lamp flare, see gpu/effects.ts: light they add, and in alpha what they hide.
@group(1) @binding(8) var effects: texture_2d<f32>;

struct Screen { @builtin(position) position: vec4f }
@vertex
fn fullscreen(@builtin(vertex_index) i: u32) -> Screen {
  return Screen(vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0));
}

/// Film curve: a gentle toe that keeps shade readable and a shoulder that only reaches white far above it.
fn curve(x: vec3f) -> vec3f {
  let p = pow(x, vec3f(1.28));
  return min(p / (p + 0.43) * 1.010, vec3f(1.0));
}
/// Two thirds of the picture run through the curve by its brightest channel, which holds the hue of the paint in
/// a highlight; the rest channel by channel with a little crosstalk, so what is truly bright drifts to white.
fn film(c: vec3f) -> vec3f {
  let x = max(c * frame.exposure, vec3f(0.0));
  let peak = max(max(x.x, max(x.y, x.z)), 1e-6);
  let mixed = mix(x, vec3f(luminance(x)), 0.015 + 0.16 * smoothstep(1.0, 8.0, peak));
  return mix(curve(mixed), x / peak * curve(vec3f(peak)), 0.65 * (1.0 - smoothstep(2.0, 12.0, peak)));
}
fn srgb(c: vec3f) -> vec3f {
  return select(1.055 * pow(max(c, vec3f(1e-9)), vec3f(1.0 / 2.4)) - 0.055, 12.92 * c, c <= vec3f(0.0031308));
}

const OUTLINE = vec3f(0.70, 1.0, 0.80);

/// A line just outside the hovered parts and a faint tint over them.
fn overlays(p: vec2i, c: vec3f) -> vec3f {
  if (textureDimensions(outline_mask).x <= 1u) { return c; }
  let inside = textureLoad(outline_mask, p, 0).x;
  let limit = vec2i(textureDimensions(outline_mask)) - 1;
  var near = 0.0;
  for (var y = -2; y <= 2; y++) {
    for (var x = -2; x <= 2; x++) {
      let r = length(vec2f(vec2i(x, y)));
      near = max(near, textureLoad(outline_mask, clamp(p + vec2i(x, y), vec2i(0), limit), 0).x * saturate(2.6 - r));
    }
  }
  let layer = textureLoad(ribbons, p, 0);
  let flow = c * (1.0 - layer.a) + layer.rgb;
  return mix(mix(flow, OUTLINE, inside * 0.06), OUTLINE, 0.9 * near * (1.0 - inside));
}

/// One picture laid over another; the blending of the pipeline knows how much of it. See gpu/takeover.ts.
@fragment
fn lay_light(in: Screen) -> @location(0) vec4f { return textureLoad(hdr, vec2i(in.position.xy), 0); }
/// The same into the history of the real-time picture, in its units: `compress` in temporal.wgsl.
@fragment
fn lay_compressed(in: Screen) -> @location(0) vec4f {
  let x = max(textureLoad(hdr, vec2i(in.position.xy), 0).rgb, vec3f(0.0)) * frame.exposure;
  return vec4f(x / (1.0 + max(x.x, max(x.y, x.z))), 1.0);
}

@fragment
fn present(in: Screen) -> @location(0) vec4f {
  let p = vec2i(in.position.xy);
  var c = textureLoad(hdr, p, 0).rgb;
  if (textureDimensions(glass_added).x > 1u) { c = c * textureLoad(glass_passed, p, 0).rgb + textureLoad(glass_added, p, 0).rgb; }
  if (frame.aov > AOV_CLAY) { return vec4f(overlays(p, saturate(c)), 1.0); }
  let uv = in.position.xy / vec2f(textureDimensions(hdr));
  if (textureDimensions(effects).x > 1u) { let e = textureSampleLevel(effects, linear_clamp, uv, 0.0); c = c * (1.0 - e.a) + e.rgb; }
  c += textureSampleLevel(glare_near, linear_clamp, uv, 0.0).rgb * 0.10 + textureSampleLevel(glare_far, linear_clamp, uv, 0.0).rgb * 0.05;
  let display = srgb(film(c));
  // Break up banding in the dark gradients; pure black stays pure black.
  let grain = (hash_unit2(p, 77u).x + hash_unit2(p, 78u).x - 1.0) / 255.0;
  return vec4f(overlays(p, display + grain * smoothstep(0.0, 0.02, display.g)), 1.0);
}
