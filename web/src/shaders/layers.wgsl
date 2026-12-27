// How see-through surfaces look: windows, lamp lenses, and the casings of the engine when one looks inside.
// Shared by both renderers.

struct LayerLook {
  /// Fraction shaded as the opaque material; the rest is see-through.
  opacity: f32,
  fresnel: f32,
  transmit: vec3f,
  glow: vec3f,
}

/// The walls of a dark studio, brightest a little above the horizon and dark overhead. Glass alone mirrors them: between two softboxes a pane
/// would otherwise be a hole in the picture.
const STUDIO_ROOM = vec3f(0.024, 0.027, 0.026);

/// Off in mirror images, where nobody would see it.
var<private> dust_shows = true;
/// The housing behind the cover is black and the lit Y close by: the full amount is a milky veil with scratches.
const LAMP_DUST = 0.1;
/// What dust and wiping leave on a headlamp's cover, where the view passes close to the lit Y. Panes mirror no lamp that could
/// light any on them.
fn dust_on_cover(s: Surface, back: bool) -> vec3f {
  if (!dust_shows || frame.dust <= 0.0 || back || !in_lamp(s.part)) { return vec3f(0.0); }
  let mirror = vec3f(sign(s.rest.x), 1.0, 1.0);
  let lens = s.rest * mirror - HEADLAMP;
  // Not on the tail lamps, and not on the projector's own lens behind the cover.
  if (s.rest.z < 1.5 || (length(lens) < 0.050 && dot(lens, HEADLAMP_LOOK) < 0.030)) { return vec3f(0.0); }
  let look = headlamp_local(normalize(s.p - frame.eye)) * mirror;
  let down = max(-dot(look, cross(HEADLAMP_U, HEADLAMP_V)), 0.35);
  let near = guide_distance(s.rest * mirror + look * (0.022 / down));
  let dust = frame.dust * LAMP_DUST;
  let light = vec3f(0.96, 1.0, 1.02) * 0.13 * (exp(-max(near - 0.011, 0.0) / 0.013) + 0.03);
  // Wiped one way beside the cells and another way beside the projector.
  let at = on_headlamp(s.rest);
  let way = select(vec2f(0.866, 0.500), vec2f(-0.500, 0.866), at.x + 0.15 * at.y < 0.004);
  let q = vec2f(dot(at, way), dot(at, vec2f(-way.y, way.x)));
  // Size of a cell with at most one grain, radius of a grain, width of a wipe mark.
  let size = vec3f(0.0036, 0.00020, 0.0008);
  let marks = wiped(q, size.z, s.footprint * min(s.stretch, 4.0));
  let grains = grain_of_dust(q, size.x, size.y, 0.08 + 0.45 * dust, s.footprint);
  return light * (dust * (0.90 + 0.45 * marks + 5.0 * grains));
}

/// Null result (opacity 1) for ordinary opaque surfaces.
fn layer_look(m: Material, s: Surface, cos_view: f32, back: bool) -> LayerLook {
  let c = saturate1(cos_view);
  if (m.glass > 0.0) {
    let f = fresnel_coat(c);
    // Each face of a pane is there as geometry and reflects for itself; a lamp's cover is one sheet that stands for both.
    // The tint deepens with the slanted path.
    // A polariser on the lens, turned for the windscreen, takes two thirds of what it mirrors.
    let polariser = select(1.0, mix(1.0, 0.35, smoothstep(0.02, 0.14, s.n.z)), s.part == PART_GLAZING_STATIC);
    let both = select(f, 2.0 * f / (1.0 + f), in_lamp(s.part)) * polariser;
    let up = reflect(normalize(s.p - frame.eye), s.n).y;
    let room = STUDIO_ROOM * frame.share.over * mix(0.2, 1.0, smoothstep(-0.2, 0.35, up)) * mix(1.0, 0.1, smoothstep(0.3, 0.8, up)) * select(1.0, 0.15, back);
    return LayerLook(0.0, both, pow(m.transmit, vec3f(1.0 / max(sqrt(1.0 - (1.0 - c * c) / 2.25), 0.3))), both * room + dust_on_cover(s, back));
  }
  return LayerLook(1.0, 0.0, vec3f(0.0), vec3f(0.0));
}

/// Share of its reflection that a flat casing keeps where it looks up.
const SHEET_MIRRORS = 0.12;

/// A casing of clear glass: next to nothing where one looks straight at it, bright along its outline and its folds, as in
/// a cutaway model. Only the nearest one is shown, so that the machinery stays the clearest thing in the picture.
fn casing_look(s: Surface, cos_view: f32) -> LayerLook {
  let c = saturate1(cos_view);
  let rim = pow(1.0 - c, 4.0);
  // Folds turn the normal within a pixel.
  let fold = smoothstep(0.06, 0.60, s.spread) * 0.35;
  // A flat floor or lid would mirror a whole softbox and lie over the machinery like a white sheet.
  let sheet = smoothstep(0.60, 0.95, s.n.y) * (1.0 - smoothstep(0.002, 0.03, s.spread));
  return LayerLook(0.0, 0.6 * mix(1.0, SHEET_MIRRORS, sheet) * fresnel_coat(c), vec3f(1.0 - 0.10 * rim), vec3f(0.78, 0.92, 1.0) * (0.0015 + 0.05 * rim + 0.14 * fold));
}
