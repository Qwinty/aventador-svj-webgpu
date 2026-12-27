// Light of the cockpit's screens, read from the texture that `screens.wgsl` draws (`gpu/screens.ts`).

@group(0) @binding(11) var screen_panels: texture_2d_array<f32>;
@group(0) @binding(12) var screen_sampler: sampler;

/// How much finer than a pixel the level is taken: many frames or samples are averaged, and they blur by themselves.
const SCREEN_SHARP = 0.4;
/// In a quick look round no frame can wait for the next one. Letters stay sharp in a slow one, or they jump when it stops.
const SCREEN_MOVING = 1.4;

/// The picture lies this far under the face of the cover glass, and seems to move against its black border.
const SCREEN_DEEP = 0.0020;

/// Light of the instrument cluster, or of the centre screen. On the cluster u in 0..1 is the main screen; a side screen
/// carries the same panel coordinates shifted by one (left) or two (right).
fn screen_light(cluster: bool, s: Surface) -> vec3f {
  var layer = 0;
  var uv = s.uv;
  // Width and height in metres of what one layer shows.
  var size = vec2f(0.1936, 0.1023);
  if (!cluster) {
    layer = 2;
    size = vec2f(0.1500, 0.0860);
  } else if (s.uv.x > 1.0) {
    layer = 1;
    uv.x = (min(floor(s.uv.x), 2.0) - 1.0 + fract(s.uv.x)) * 0.5;
    size = vec2f(0.1353, 0.0704);
  }
  // A pixel covers an ellipse, long in the direction of the view. The screens stand across the car: the driver's right
  // is -X, and `up` lies in the screen.
  let across = normalize(vec3f(-1.0, 0.0, 0.0) + s.ng * s.ng.x);
  let up = cross(s.ng, across);
  let view = s.p - frame.eye;
  // Bent at the glass, the view goes on to the picture.
  let d = refract(normalize(view), s.ng, 1.0 / 1.5);
  let shift = d * (SCREEN_DEEP / max(-dot(d, s.ng), 0.5));
  let moved = vec2f(dot(shift, across), dot(shift, up)) / size;
  uv = clamp(uv + moved, vec2f(select(0.0, 0.5, uv.x > 0.5 && layer == 1), 0.0), vec2f(select(1.0, 0.5, uv.x < 0.5 && layer == 1), 1.0));
  let along = normalize(view - s.ng * dot(view, s.ng) + up * 1e-6);
  let pixel = mix(SCREEN_SHARP, SCREEN_MOVING, frame.swift) * s.footprint / size;
  let long = vec2f(dot(along, across), dot(along, up));
  return textureSampleGrad(screen_panels, screen_sampler, uv, layer, long * s.stretch * pixel, vec2f(-long.y, long.x) * pixel).rgb;
}
