// Every surface in the car. One layered model: clearcoat over (diffuse + sheen + two GGX lobes).
// `define_material` holds the constants per id, `material_at` adds the procedural detail, and
// `bsdf_eval` / `bsdf_sample` are what the path tracer integrates and the rasterizer sums.

const KIND_PLAIN = 0u;
const KIND_PAINT = 1u;
const KIND_TWILL = 2u;
const KIND_FORGED_CARBON = 3u;
const KIND_WRINKLE = 4u;
const KIND_BRUSHED = 5u;
const KIND_CAST = 6u;
const KIND_RUBBER = 7u;
const KIND_ALCANTARA = 8u;
const KIND_LEATHER = 9u;
const KIND_ROTOR = 10u;
const KIND_BRAIDED = 11u;
const KIND_HEAT_BLUED = 13u;
const KIND_TFT = 14u;
const KIND_CENTER_SCREEN = 15u;
const KIND_MESH = 16u;
const KIND_CARPET = 17u;
const KIND_ZINC = 18u;
const KIND_FLOOR = 19u;
const KIND_INCONEL = 20u;
const KIND_LIGHT_GUIDE = 21u;
const KIND_STITCH = 22u;
const KIND_PLASTIC = 23u;
const KIND_AMBER = 24u;
const KIND_MODE_LEGEND = 25u;

const F0_DIELECTRIC = vec3f(0.04);
/// Light behind the symbols on the keys, and behind those that are switched on.
const LEGEND = vec3f(0.205, 0.168, 0.145);
const LIT_RED = vec3f(1.10, 0.045, 0.030);
const TAIL_RED = vec3f(3.6, 0.10, 0.045);

// Copper pigment in the finish of leather and thread: the highlight itself is coloured, unlike that of paint.
const COPPER = vec3f(0.250, 0.118, 0.058);
/// The band of Europe on the number plate, in reflective film.
const PLATE_BLUE = vec3f(0.004, 0.055, 0.360);

/// Paint, or an even colour under polished lacquer such as the lettering on it: a lamp is a thin sharp line there.
fn lacquered(base: MaterialBase) -> bool { return base.kind == KIND_PAINT || (base.kind == KIND_PLAIN && base.coat > 0.0 && base.coat_alpha < 0.01); }

fn dielectric(kind: u32, color: vec3f, alpha: f32) -> MaterialBase {
  var m: MaterialBase;
  m.kind = kind;
  m.diffuse = color;
  m.f0 = F0_DIELECTRIC;
  m.alpha = vec2f(alpha);
  return m;
}
fn metal(kind: u32, f0: vec3f, along: f32, across: f32) -> MaterialBase {
  var m: MaterialBase;
  m.kind = kind;
  m.f0 = f0;
  m.alpha = vec2f(along, across);
  return m;
}
fn coated(base: MaterialBase, coat_alpha: f32) -> MaterialBase {
  var m = base;
  m.coat = 1.0;
  m.coat_alpha = coat_alpha;
  return m;
}
/// A lit panel under a cover glass, which mirrors lamps and cabin as any glass does. Its black is not black: the backlight
/// leaks through, cold (`SCREEN_LEAK`).
const SCREEN_LEAK = vec3f(0.0030, 0.0038, 0.0056);
fn display(kind: u32, coat: f32) -> MaterialBase {
  var m = dielectric(kind, vec3f(0.0012), 0.4);
  m.f0 = vec3f(0.0);
  // Coated against reflections: a lamp stays visible in it and the picture readable under the lamp.
  m.coat = coat;
  m.coat_alpha = 0.010;
  return m;
}
fn glass(tint: vec3f) -> MaterialBase {
  var m: MaterialBase;
  m.glass = 1.0;
  m.transmit = tint;
  m.coat = 1.0;
  m.coat_alpha = 0.002;
  return m;
}
fn glowing(base: MaterialBase, emission: vec3f) -> MaterialBase {
  var m = base;
  m.emission = emission;
  return m;
}
fn scaled(base: MaterialBase, scale: f32, bump: f32) -> MaterialBase {
  var m = base;
  m.scale = scale;
  m.bump = bump;
  return m;
}

/// Pigment, broad metallic body, face-on flake colour, extra absorption at grazing angles.
fn paint(preset: u32) -> MaterialBase {
  var m: MaterialBase;
  switch preset {
    case 1u: { // Viola Pasifae
      m.diffuse = vec3f(0.0050, 0.0008, 0.0120);
      m.f0 = vec3f(0.0950, 0.0140, 0.2050);
      m.flake = vec3f(0.6500, 0.2350, 0.9300);
      m.absorb = vec3f(0.9, 1.9, 0.5);
    }
    case 2u: { // Rosso Efesto
      m.diffuse = vec3f(0.0220, 0.0008, 0.0006);
      m.f0 = vec3f(0.3000, 0.0100, 0.0070);
      m.flake = vec3f(0.9800, 0.1600, 0.0640);
      m.absorb = vec3f(0.5, 2.0, 2.2);
    }
    case 3u: { // Blu Nethuns
      m.diffuse = vec3f(0.0006, 0.0030, 0.0140);
      m.f0 = vec3f(0.0080, 0.0480, 0.2050);
      m.flake = vec3f(0.1500, 0.4500, 0.9500);
      m.absorb = vec3f(2.0, 1.1, 0.5);
    }
    default: { // Verde Ermes
      m.diffuse = vec3f(0.0005, 0.0026, 0.00135);
      m.f0 = vec3f(0.0080, 0.0560, 0.0270);
      m.flake = vec3f(0.1600, 0.3500, 0.0550);
      m.absorb = vec3f(1.7, 0.95, 1.0);
    }
  }
  m.kind = KIND_PAINT;
  m.alpha = vec2f(0.46);
  m.coat = 1.0;
  m.coat_alpha = 0.0028;
  m.scale = 0.00022;
  m.bump = 0.0006;
  return m;
}

/// While another paint comes, the table holds behind the last material this many rows of paint, mixed along the way of
/// the fronts (`setup_paints`). A surface only looks up its row: mixing here would be a copy in every pipeline.
const PAINT_ROWS = 2048u;
const PAINT_FRONTS = 3u;
/// The length of the way of a front, in metres: from the nose, where it sets out, to where it has left the tail.
const PAINT_WAY = 7.75;

/// Where on the way of the fronts the point `rest` of a face with normal `n` lies. An arrow along the car: the middle
/// leads, and seen from the side the front leans like the windscreen. Faces that look up to the lights are more than a
/// metre ahead of the flanks, so the front breaks at every crease. Above the shoulder everything goes with the roof: the
/// feet of wing and mirrors would else stay behind on new paint.
fn paint_way(rest: vec3f, n: vec3f) -> f32 {
  let flank = (1.0 - max(n.y, 0.0)) * (1.0 - smoothstep(0.78, 0.92, rest.y));
  return 3.1 - rest.z - 0.8 * rest.y + 0.5 * sqrt(rest.x * rest.x + 0.004) + 1.2 * flank;
}
/// How far front `k` has gone over a point: 0 not there yet .. 1 has passed.
fn front_over(k: u32, way: f32) -> f32 {
  let at = array<f32, 3>(frame.front_0, frame.front_1, frame.front_2)[k];
  if ((frame.paint >> 24u) != 0u) { return at; }
  return saturate1((at * PAINT_WAY - way) / 0.65);
}
/// The row of the table for this surface.
fn material_row(s: Surface) -> u32 {
  if ((frame.paint >> 6u) == 0u || s.material != MAT_BODY_PAINT) { return s.material; }
  return arrayLength(&materials) - PAINT_ROWS + u32(saturate1(paint_way(s.rest, s.n) / PAINT_WAY) * f32(PAINT_ROWS - 1u));
}

fn define_material(id: u32) -> MaterialBase {
  switch id {
    case MAT_BODY_PAINT: { return paint(frame.paint & 63u); }
    case MAT_CARBON_TWILL_GLOSS: { return scaled(coated(metal(KIND_TWILL, vec3f(0.080), 0.070, 0.34), 0.0030), 0.0020, 0.0014); }
    case MAT_CARBON_TWILL_SATIN: { return scaled(coated(metal(KIND_TWILL, vec3f(0.123), 0.18, 0.45), 0.085), 0.0020, 0.0); }
    case MAT_CARBON_FORGED: { return scaled(coated(metal(KIND_FORGED_CARBON, vec3f(0.121), 0.13, 0.40), 0.0035), 0.014, 0.0014); }
    // Black under lacquer (this, the badge, the cabin's piano black): only the lacquer mirrors. A second highlight below it makes it grey.
    case MAT_GLOSS_BLACK: { var m = coated(dielectric(KIND_PLAIN, vec3f(0.0035), 0.4), 0.0020); m.f0 = vec3f(0.0); return m; }
    case MAT_SATIN_BLACK_PLASTIC: { return scaled(dielectric(KIND_PLASTIC, vec3f(0.022), 0.19), 0.00035, 0.07); }
    case MAT_MATTE_BLACK_CAVITY: { return dielectric(KIND_PLAIN, vec3f(0.0070), 0.60); }
    // A pane has two faces 4 mm apart, and each takes its half of the tint. Door 70/81/74 %, measured on a raised
    // one against a bright wall; the others are estimates: windscreen a little clearer, engine glass the clearest.
    case MAT_WINDOW_GLASS: { return glass(vec3f(0.866, 0.906, 0.866)); }
    case MAT_DOOR_GLASS: { return glass(vec3f(0.837, 0.900, 0.860)); }
    case MAT_ENGINE_GLASS: { return glass(vec3f(0.905, 0.938, 0.925)); }
    case MAT_WINDOW_GLASS_TINTED: { return glass(vec3f(0.62, 0.68, 0.65)); }
    // One looks along the inside of the pane there: dark bottle green, black before a bright wall. Ground, so no sharp mirror.
    case MAT_GLASS_EDGE: { var m = dielectric(KIND_PLAIN, vec3f(0.010, 0.024, 0.016), 0.45); m.f0 = vec3f(0.020); return m; }
    // Fused to the pane, so it has no surface of its own that mirrors: with one it is greyer than the dark cabin.
    case MAT_GLASS_PRINT: { var m = dielectric(KIND_PLAIN, vec3f(0.0012), 0.6); m.f0 = vec3f(0.0); return m; }
    case MAT_RUBBER_SEAL: { return scaled(dielectric(KIND_RUBBER, vec3f(0.017), 0.24), 0.0011, 0.04); }
    case MAT_MESH_GRILLE: { return scaled(dielectric(KIND_MESH, vec3f(0.018), 0.21), 0.0010, 0.05); }
    case MAT_BADGE_GOLD: { return scaled(metal(KIND_PLAIN, vec3f(0.94, 0.66, 0.26), 0.065, 0.065), 0.001, 0.0); }
    case MAT_BADGE_BLACK_ENAMEL: { var m = coated(dielectric(KIND_PLAIN, vec3f(0.0030), 0.3), 0.0025); m.f0 = vec3f(0.0); return m; }
    case MAT_BLACK_CHROME: { return metal(KIND_PLAIN, vec3f(0.16, 0.16, 0.165), 0.020, 0.020); }
    case MAT_LEGEND_GREEN: { return glowing(coated(dielectric(KIND_PLAIN, vec3f(0.030, 0.050, 0.004), 0.3), 0.010), vec3f(0.20, 0.34, 0.01)); }
    case MAT_CHROME: { return metal(KIND_PLAIN, vec3f(0.60, 0.61, 0.62), 0.0030, 0.0030); }
    case MAT_MIRROR_GLASS: { return metal(KIND_PLAIN, vec3f(0.78, 0.83, 0.87), 0.0002, 0.0002); }
    case MAT_LAMP_LENS_CLEAR: { return glass(vec3f(0.93, 0.94, 0.94)); }
    case MAT_LAMP_LENS_RED: { return glass(vec3f(0.62, 0.018, 0.012)); }
    case MAT_LAMP_REFLECTOR_DARK: { return metal(KIND_PLAIN, vec3f(0.20, 0.207, 0.22), 0.26, 0.26); }
    case MAT_DRL_EMITTER_WHITE: { return glowing(coated(dielectric(KIND_LIGHT_GUIDE, vec3f(0.55), 0.3), 0.01), vec3f(3.3, 3.65, 3.8)); }
    case MAT_TAIL_EMITTER_RED: { return glowing(coated(dielectric(KIND_LIGHT_GUIDE, vec3f(0.30, 0.01, 0.008), 0.3), 0.01), TAIL_RED * select(1.0, BRAKING, is_braking())); }
    // Third brake light, `brake_light` in rear/badges.rs: diodes as silver as others, and the black strip that carries them.
    case MAT_BRAKE_DIODE: { var m = scaled(metal(KIND_BRUSHED, vec3f(0.640, 0.640, 0.635), 0.07, 0.21), 0.0003, 0.03); if (is_braking()) { m.emission = vec3f(5.5, 0.10, 0.035); } return m; }
    case MAT_BRAKE_STRIP: { var m = dielectric(KIND_PLAIN, vec3f(0.0060), 0.30); m.f0 = vec3f(0.010); if (is_braking()) { m.emission = vec3f(2.0, 0.024, 0.010); } return m; }
    case MAT_INDICATOR_AMBER: { return glowing(coated(dielectric(KIND_AMBER, vec3f(0.62, 0.11, 0.008), 0.3), 0.004), vec3f(0.16, 0.028, 0.001)); }
    // The second one: the cells of the reversing lamps, `REVERSING` in rear/lamps.rs. They shine by this table, which is filled
    // anew when reverse goes in or out, so the shader of a pixel need not know of it.
    case MAT_LAMP_CELL, MAT_TEST_CHROME: {
      var m = coated(metal(KIND_PLAIN, vec3f(0.66, 0.69, 0.72), 0.13, 0.13), 0.002);
      m.diffuse = vec3f(0.10, 0.105, 0.11);
      if (id == MAT_TEST_CHROME && frame.gear < 0.0) { m.emission = vec3f(2.7, 2.85, 3.0); }
      return m;
    }
    case MAT_SATIN_GREY_PLASTIC: { return scaled(dielectric(KIND_PLASTIC, vec3f(0.055), 0.24), 0.00035, 0.09); }
    case MAT_PROJECTOR_LENS: { return coated(metal(KIND_PLAIN, vec3f(0.100, 0.120, 0.150), 0.17, 0.17), 0.0015); }
    case MAT_WHEEL_BRONZE_SATIN: { return scaled(metal(KIND_CAST, vec3f(0.640, 0.335, 0.175), 0.140, 0.140), 0.0007, 0.008); }
    case MAT_WHEEL_BARREL_DARK: { return scaled(metal(KIND_BRUSHED, vec3f(0.085, 0.080, 0.076), 0.24, 0.13), 0.0005, 0.03); }
    case MAT_CENTER_LOCK_ANODIZED: { return scaled(metal(KIND_BRUSHED, vec3f(0.040, 0.040, 0.043), 0.16, 0.09), 0.0004, 0.02); }
    case MAT_TIRE_SIDEWALL: { return scaled(dielectric(KIND_RUBBER, TYRE, TYRE_ALPHA), 0.0018, 0.05); }
    case MAT_TIRE_TREAD: { return scaled(dielectric(KIND_RUBBER, TYRE, TYRE_ALPHA), 0.0018, 0.05); }
    case MAT_TIRE_LETTERING: { return scaled(dielectric(KIND_RUBBER, TYRE, TYRE_ALPHA), 0.0018, 0.05); }
    case MAT_CARBON_CERAMIC_ROTOR: { return scaled(dielectric(KIND_ROTOR, vec3f(0.135, 0.133, 0.130), 0.16), 0.0017, 0.02); }
    case MAT_ROTOR_HAT_ANODIZED: { return scaled(metal(KIND_BRUSHED, vec3f(0.075, 0.076, 0.080), 0.17, 0.10), 0.0005, 0.02); }
    case MAT_CALIPER_PAINT: { return scaled(coated(dielectric(KIND_PLAIN, vec3f(0.0045), 0.4), 0.006), 0.004, 0.004); }
    case MAT_CALIPER_LOGO: { return coated(dielectric(KIND_PLAIN, vec3f(0.62, 0.61, 0.59), 0.4), 0.008); }
    case MAT_BRAKE_PAD: { return scaled(dielectric(KIND_CAST, vec3f(0.034, 0.031, 0.029), 0.50), 0.0010, 0.25); }
    case MAT_ALUMINUM_CAST: { return scaled(metal(KIND_CAST, vec3f(0.430, 0.432, 0.430), 0.24, 0.24), 0.0011, 0.13); }
    case MAT_ALUMINUM_MACHINED: { return scaled(metal(KIND_BRUSHED, vec3f(0.700, 0.705, 0.710), 0.055, 0.17), 0.0003, 0.03); }
    case MAT_ALUMINUM_FORGED: { return scaled(metal(KIND_CAST, vec3f(0.560, 0.565, 0.570), 0.15, 0.17), 0.0008, 0.05); }
    case MAT_STEEL_POLISHED: { return metal(KIND_PLAIN, vec3f(0.560, 0.545, 0.525), 0.018, 0.026); }
    case MAT_STEEL_DARK: { return scaled(metal(KIND_CAST, vec3f(0.165, 0.160, 0.155), 0.15, 0.15), 0.0009, 0.05); }
    case MAT_TITANIUM_RAW: { return scaled(metal(KIND_BRUSHED, vec3f(0.420, 0.385, 0.345), 0.10, 0.19), 0.0004, 0.03); }
    case MAT_TITANIUM_HEAT_BLUED: { return scaled(metal(KIND_HEAT_BLUED, vec3f(0.420, 0.385, 0.345), 0.08, 0.15), 0.0004, 0.02); }
    case MAT_INCONEL_HEADER: { return scaled(metal(KIND_INCONEL, vec3f(0.190, 0.165, 0.150), 0.34, 0.34), 0.0009, 0.05); }
    case MAT_MAGNESIUM_WRINKLE_BLACK: { return scaled(dielectric(KIND_WRINKLE, vec3f(0.0120), 0.17), 0.0007, 0.40); }
    case MAT_MAGNESIUM_WRINKLE_BRONZE: { var m = scaled(metal(KIND_WRINKLE, vec3f(0.555, 0.393, 0.237), 0.22, 0.22), 0.00055, 0.80); m.diffuse = vec3f(0.077, 0.050, 0.026); return m; }
    // Embossed foil round the silencer: the dimples are the cloth's floats, bare metal browned by the heat.
    case MAT_GOLD_HEAT_FOIL: { return scaled(metal(KIND_TWILL, vec3f(0.560, 0.355, 0.165), 0.17, 0.26), 0.0020, 0.0); }
    case MAT_HARDWARE_ZINC: { return scaled(metal(KIND_ZINC, vec3f(0.540, 0.545, 0.550), 0.10, 0.10), 0.0014, 0.03); }
    case MAT_HARDWARE_BLACK_OXIDE: { return scaled(metal(KIND_CAST, vec3f(0.050, 0.049, 0.050), 0.12, 0.12), 0.0007, 0.04); }
    case MAT_ANODIZED_RED: { return scaled(metal(KIND_BRUSHED, vec3f(0.520, 0.020, 0.016), 0.09, 0.14), 0.0004, 0.02); }
    case MAT_ANODIZED_BLUE: { return scaled(metal(KIND_BRUSHED, vec3f(0.018, 0.090, 0.460), 0.09, 0.14), 0.0004, 0.02); }
    case MAT_ANODIZED_GOLD: { return scaled(metal(KIND_BRUSHED, vec3f(0.740, 0.440, 0.110), 0.09, 0.14), 0.0004, 0.02); }
    case MAT_SPRING_OHLINS_YELLOW: { return scaled(coated(dielectric(KIND_PLAIN, vec3f(0.700, 0.420, 0.006), 0.4), 0.018), 0.003, 0.010); }
    case MAT_HOSE_RUBBER: { return scaled(dielectric(KIND_RUBBER, vec3f(0.0115), 0.20), 0.0014, 0.05); }
    case MAT_HOSE_BRAIDED: { return scaled(metal(KIND_BRAIDED, vec3f(0.480, 0.475, 0.465), 0.09, 0.24), 0.0016, 0.0); }
    case MAT_PLAQUE_SILVER: { return scaled(metal(KIND_BRUSHED, vec3f(0.640, 0.640, 0.635), 0.07, 0.21), 0.0003, 0.03); }
    // Matt printing ink: with the usual highlight it shone nearly as grey as the metal under it.
    case MAT_PLAQUE_INK: { var m = dielectric(KIND_PLAIN, vec3f(0.0060), 0.30); m.f0 = vec3f(0.010); return m; }
    case MAT_ALCANTARA_BLACK: { var m = scaled(dielectric(KIND_ALCANTARA, vec3f(0.0102, 0.0100, 0.0101), 0.8), 0.00045, 0.34); m.f0 = vec3f(0.0); m.sheen = 0.078; return m; }
    case MAT_LEATHER_BLACK: { return scaled(dielectric(KIND_LEATHER, vec3f(0.0150, 0.0149, 0.0150), 0.25), 0.00095, 0.21); }
    case MAT_STITCH_ACCENT: { var m = scaled(dielectric(KIND_STITCH, vec3f(0.125, 0.049, 0.020), 0.36), 0.0008, 0.3); m.f0 = COPPER; return m; }
    case MAT_INTERIOR_PLASTIC: { return scaled(dielectric(KIND_PLASTIC, vec3f(0.0120), 0.25), 0.00030, 0.10); }
    case MAT_CARPET_BLACK: { var m = scaled(dielectric(KIND_CARPET, vec3f(0.0090), 0.9), 0.0016, 0.7); m.f0 = vec3f(0.0); m.sheen = 0.03; return m; }
    case MAT_SWITCH_GLOSS: { var m = coated(dielectric(KIND_PLAIN, vec3f(0.0020), 0.3), 0.004); m.f0 = vec3f(0.0); return m; }
    case MAT_START_COVER_RED: { return scaled(coated(dielectric(KIND_PLAIN, vec3f(0.370, 0.0040, 0.0035), 0.35), 0.0035), 0.002, 0.0); }
    case MAT_START_BUTTON_LIT: { return glowing(coated(dielectric(KIND_PLAIN, vec3f(0.10, 0.008, 0.006), 0.3), 0.010), LIT_RED); }
    case MAT_TFT_SCREEN: { return display(KIND_TFT, 0.30); }
    // Two lamps that turn the lacquer beside it white are faint blots in the real one: at most a twentieth of lacquer.
    case MAT_CENTER_SCREEN: { return display(KIND_CENTER_SCREEN, 0.05); }
    case MAT_MODE_LEGEND: { return glowing(dielectric(KIND_MODE_LEGEND, vec3f(0.20, 0.19, 0.18), 0.3), LEGEND); }
    case MAT_BACKLIT_LEGEND: { return glowing(dielectric(KIND_PLAIN, vec3f(0.20, 0.19, 0.18), 0.3), LEGEND); }
    case MAT_MONOCOQUE_CARBON_MATTE: { return scaled(coated(metal(KIND_TWILL, vec3f(0.101), 0.22, 0.48), 0.20), 0.0020, 0.0); }
    case MAT_FLOOR: { return floor_base(frame.floor_kind); }
    case MAT_TEST_GREY18: { return dielectric(KIND_PLAIN, vec3f(0.18), 0.60); }
    case MAT_TEST_WHITE: { return dielectric(KIND_PLAIN, vec3f(0.80), 0.60); }
    case MAT_BADGE_GREEN_ENAMEL: { return coated(dielectric(KIND_PLAIN, vec3f(0.006, 0.150, 0.040), 0.3), 0.0025); }
    case MAT_LEATHER_ACCENT: { var m = scaled(dielectric(KIND_LEATHER, vec3f(0.086, 0.034, 0.015), 0.30), 0.00095, 0.21); m.f0 = COPPER; return m; }
    case MAT_SEATBELT_WEBBING: { return scaled(dielectric(KIND_STITCH, vec3f(0.0100), 0.34), 0.0012, 0.25); }
    default: { return dielectric(KIND_PLAIN, vec3f(0.8, 0.0, 0.8), 0.5); }
  }
}

fn floor_base(kind: u32) -> MaterialBase {
  switch kind {
    case 1u: { return scaled(dielectric(KIND_FLOOR, vec3f(0.0085, 0.0085, 0.0090), 0.085), 0.05, 0.010); }
    case 2u: { return scaled(dielectric(KIND_FLOOR, vec3f(0.0120, 0.0122, 0.0128), 0.055), 0.05, 0.010); }
    default: { return scaled(dielectric(KIND_FLOOR, vec3f(0.0009), 0.0018), 0.05, 0.0007); }
  }
}

// ---------------------------------------------------------------- shading model

struct Lobe { f0: vec3f, f90: f32, n: vec3f, t: vec3f, alpha: vec2f }
struct Material {
  n: vec3f, coat: f32,
  coat_n: vec3f, coat_alpha: f32,
  diffuse: vec3f, sheen: f32,
  absorb: vec3f, glass: f32,
  emission: vec3f, kind: u32,
  transmit: vec3f,
  /// Of the light in lobes `b` and `c`, the part that belongs to `c`.
  flake_share: f32,
  a: Lobe,
  b: Lobe,
  /// The one flake that stands for its neighbours; see `apply_flakes`.
  c: Lobe,
}

fn tilt(n: vec3f, slope: vec3f) -> vec3f { return normalize(n + slope - n * dot(n, slope)); }
/// How much of a feature of size `scale` survives a pixel of size `footprint`.
fn detail(scale: f32, footprint: f32) -> f32 { return 1.0 - smoothstep(0.35, 1.2, footprint / max(scale, 1e-6)); }

/// Of a brake disc: dull red from about 800 K, orange past 1100 K.
fn red_heat(kelvin: f32) -> vec3f {
  let heat = saturate1((kelvin - 800.0) / 450.0);
  return vec3f(1.0, 0.10, 0.012) * heat * heat * 1.6 + vec3f(0.9, 0.42, 0.10) * pow(heat, 5.0) * 2.0;
}
/// Of a brake disc `r` metres from its axle: the pads heat the ring they sweep, its edge and the way in to the hat are cooler.
/// `uneven`: kelvins by which a place differs from those around it.
fn disc_kelvin(front: bool) -> f32 { return f32(extractBits(frame.share.discs, select(16u, 0u, front), 15u)) / 16.0; }
fn disc_glow(front: bool, r: f32, uneven: f32) -> vec3f {
  let ring = smoothstep(0.112, 0.160, r) * (1.0 - 0.55 * smoothstep(-0.022, 0.0, r - select(0.190, 0.200, front)));
  return 0.62 * red_heat(disc_kelvin(front) - 230.0 * (1.0 - ring) + uneven);
}
/// The exhaust as `exhaust.rs` has it, bank A: middle of the port of cylinder 1 and the way to the next; which way they look.
const PORT = vec3f(0.2179, 0.4825, -0.6803);
const PORT_PITCH = 0.1035;
const PORT_LOOK = vec3f(0.866, -0.500, 0.0);
/// A place on the exhaust as on bank A: the other bank is its mirror image, 22 mm further back.
fn on_bank_a(rest: vec3f) -> vec3f { return vec3f(abs(rest.x), rest.y, rest.z + select(0.022, 0.0, rest.x > 0.0)); }
/// How much of its heat the pipe keeps from the head, which draws it away: 0 at the flange .. 1 from ten centimetres on. `along`: metres
/// along the pipe, 0 where that is not known.
fn off_head(a: vec3f, along: f32) -> f32 {
  let port = (PORT.z - a.z) / PORT_PITCH;
  return smoothstep(0.018, 0.110, max(along, length(vec3f(a.xy - PORT.xy, PORT_PITCH * (port - round(port))))));
}
/// The hottest place of the pipes at the head and where they merge, K.
fn exhaust_walls() -> vec2f { return unpack2x16unorm(frame.exhaust) * 4095.9375; }
/// How hot the wall is there, K. Gas leaves the port straight on and strikes the outer side of the first bend; where three pipes
/// merge each keeps the others from cooling.
fn exhaust_kelvin(a: vec3f, n: vec3f, off: f32) -> f32 {
  let hottest = exhaust_walls();
  let outer = dot(n, PORT_LOOK);
  // Metres along the way of the gas, from the merge planes on.
  let past = -0.27 * a.y - 0.963 * a.z - 0.775;
  let merged = 1.0 - smoothstep(0.03, 0.12, length(vec2f(a.x - 0.335, past)));
  let behind = smoothstep(0.02, 0.11, past) * smoothstep(0.255, 0.285, a.x + 2.0 * max(past - 0.26, 0.0));
  let head = hottest.x * (0.68 + 0.32 * off) - 30.0 * (1.0 - outer);
  return mix(mix(head, hottest.y, merged), frame.exhaust_behind, behind);
}
/// Light of glowing Inconel: at each wavelength as steep as radiation is, so barely there at 870 K, cherry red at 1,050 K and orange
/// only far above.
fn exhaust_glow(kelvin: f32) -> vec3f {
  return vec3f(0.42, 0.019, 0.004) * exp(vec3f(22500.0, 26700.0, 31000.0) * (1.0 / 1050.0 - 1.0 / kelvin));
}
fn off_hub(rest: vec3f) -> f32 { return length(vec2f(rest.y - select(0.346, 0.322, rest.z > 0.0), abs(rest.z) - 1.35)); }

/// How light the dull grey of the tyres' rubber is. The sheen on it stays as it is.
const RUBBER_GREY = 0.81;
/// Rubber of the tyres as it comes from the mould: neutral, with a soft wide sheen. Where the tread ran on the road it is
/// dull and a little lighter.
const TYRE = vec3f(0.0500, 0.0498, 0.0495) * RUBBER_GREY;
const TYRE_ALPHA = 0.25;
const WORN = vec3f(0.0640, 0.0632, 0.0620) * RUBBER_GREY;
const WORN_ALPHA = 0.50;
/// Distance of the ribs that hatch the lettering of a tyre, counted on a photograph.
const HATCH = 0.00085;
/// Share of the light missing at the bottom of a slot.
const SLOT_DARK = 0.55;
const FLAKE_ALPHA = 0.10;
/// Brightness of a single flake against the mean of its neighbours, up or down.
const FLAKE_GRAIN = 1.4;
const FLAKE_SPREAD = 0.100;
/// How fast the flakes sink into the colour they float in, once they no longer face the light. Without it their long
/// tail lies over the shade, and light and shade have the same hue.
const FLAKE_SINK = 11.0;
/// What the colour above the flakes leaves of their light. `nh`: cosine between the panel and the half vector.
/// `wide`: how far that vector spreads (variance of its slope) where one point stands for a patch of light.
fn flake_depth(m: Material, nh: f32, wide: f32) -> vec3f {
  let sink = m.absorb * FLAKE_SINK;
  let spread = 1.0 + 2.0 * wide * sink;
  return exp(-sink / spread * (1.0 / max(nh * nh, 0.05) - 1.0)) * inverseSqrt(spread);
}
const FLAKE_TURN = mat3x3f(vec3f(0.5744, 0.6428, -0.5067), vec3f(-0.7265, 0.6845, 0.0588), vec3f(0.3846, 0.3344, 0.8602));

/// Metallic flake, filtered over the pixel (after Deliot & Belcour 2023). A pixel that covers N flakes
/// shows their mean, which is the wide lobe `b`, plus a deviation that shrinks as 1/sqrt(N); a single
/// representative flake `c` with that weight has the right mean and variance at every distance.
/// Cells live in rest space, so flanges and seams with poor texture coordinates stay clean.
/// `level_pick` dithers between two cell sizes (path tracer); when negative each patch of paint
/// settles on one of them, which hides the change of level without flicker.
fn apply_flakes(m: ptr<function, Material>, s: Surface, base: MaterialBase, level_pick: f32) {
  let level = max(log2(s.footprint / base.scale), 0.0);
  let patch_pick = unit_float(hash_3(vec3i(floor(s.rest / (base.scale * exp2(ceil(level))))), 5u));
  let k = floor(level + select(patch_pick, level_pick, level_pick >= 0.0));
  let size = base.scale * exp2(k);
  let count = max(square(max(s.footprint, size) / base.scale) * min(s.stretch, 4.0), 1.0);
  // Turned away from the car's axes: flat panels would otherwise run along the grid and show contour lines.
  let p = FLAKE_TURN * s.rest / size;
  let h = hash_3(vec3i(floor(p)), 1u + u32(k));
  // Several layers of flake show through each other and blend into soft clouds of light and shade;
  // only a few lie on top and glint on their own.
  let glint = unit_float(h * 0x85ebca6bu) < 0.05;
  let phi = 2.0 * PI * unit_float(h * 0x9e3779b1u);
  let own = (s.t * cos(phi) + cross(s.n, s.t) * sin(phi)) * unit_float(h) * 1.4;
  let slope = select(noise_cloud(p, 7u + u32(k)) * FLAKE_TURN * 3.6, own, glint);
  var w = min(select(0.35, 2.2, glint) / sqrt(count), select(0.35, 0.85, glint));
  // The path tracer averages many points inside a pixel; one point has to stand for all of them here.
  let settled = select(1.0, mix(1.0, 0.4, smoothstep(0.8, 2.5, s.footprint / base.scale)), level_pick < 0.0);
  w *= settled;
  let n = tilt(s.n, slope * FLAKE_SPREAD);
  (*m).flake_share = w;
  // Where fewer flakes lie flat the paint is darker, from every side: the dense grain between the glints.
  let grain = 1.0 + min(FLAKE_GRAIN / sqrt(count), 0.8) * settled * (2.0 * unit_float(h * 0xc2b2ae35u) - 1.0);
  // A glint lies over the others: turned away it leaves no dark hole.
  let taken = select(w, 0.0, glint);
  (*m).b = Lobe(base.flake * ((1.0 - taken) * grain), 1.0, s.n, s.t, vec2f(FLAKE_SPREAD + FLAKE_ALPHA * 0.5));
  // The share scales the glancing reflectance too, or the lone flake would shine there at full strength.
  (*m).b.f90 = 1.0 - taken;
  (*m).c = Lobe(base.flake * w, w, n, any_tangent(n), vec2f(FLAKE_ALPHA));
}

fn thin_film_tint(x: f32) -> vec3f {
  // Titanium oxide colours in the order they appear with temperature: straw, gold, purple, blue, pale blue.
  let stops = array<vec3f, 6>(
    vec3f(0.46, 0.42, 0.37), vec3f(0.60, 0.43, 0.20), vec3f(0.55, 0.25, 0.14),
    vec3f(0.30, 0.12, 0.34), vec3f(0.07, 0.13, 0.46), vec3f(0.22, 0.38, 0.56));
  let y = clamp(x, 0.0, 0.9999) * 5.0;
  let i = u32(y);
  return mix(stops[i], stops[i + 1u], smoothstep(0.0, 1.0, fract(y)));
}

/// Two flat noises with one copy of the code.
fn noise_pair(a: vec2f, b: vec2f, seeds: vec2u) -> vec2f {
  var at = array<vec2f, 2>(a, b);
  var sum: vec2f;
  for (var k = 0u; k < 2u; k++) { sum[k] = noise2(at[k], seeds[k]); }
  return sum;
}

/// Diagonals of twill per pixel at rest: all are kept up to the first, none from the second on.
/// Finer than about four pixels a lens has begun to blur them; drawn at full strength down to two they are corduroy.
const LINES_FROM = 0.26;
const LINES_TO = 0.56;
/// How bright threads are that the picture cannot show, and the diagonals per pixel between which they dim to that.
const UNSEEN_THREADS = 0.36;
const DIM_FROM = 0.36;
const DIM_TO = 0.56;
/// 2x2 twill under lacquer. Three things fade one after another as the cloth shrinks on screen: single
/// filaments, single tows, and last the diagonal lines the tows form together.
fn apply_twill(m: ptr<function, Material>, s: Surface, cloth: MaterialBase, wave: vec3f) {
  var base = cloth;
  // Lamps and light panel hang close above the lacquered carbon of the cabin and would light its fibres from every side:
  // there they are darker and narrower, and show only beside a mirrored lamp.
  if (base.bump > 0.0 && (s.part == PART_INTERIOR_STATIC || s.part == PART_STEERING_WHEEL)) {
    base.f0 *= 0.20;
    base.alpha *= 0.52;
  }
  // Polished cloth of the bodywork. A filament is a round mirror a few thousandths of a millimetre thick: it throws light all round
  // itself and hardly any along itself. GGX with a roughness of 1 across is exactly the slopes of a half cylinder. So one family
  // of threads is lit nearly everywhere and the other black, and they change places as one walks round the part.
  // Not in the cabin, whose lamps would light it from close by: tub, door cards and all satin cloth stay as they were.
  let laid = base.bump > 0.0 && !any(vec4u(s.part) == vec4u(PART_INTERIOR_STATIC, PART_STEERING_WHEEL, PART_DOOR_L, PART_DOOR_R));
  if (laid) {
    base.f0 = vec3f(0.180);
    base.alpha.y = 1.0;
  }
  // Slanted cloth shrinks along the view first, and that is the direction that would alias.
  let footprint = s.footprint * min(s.stretch, 8.0);
  let sharp = detail(base.scale * 0.80, footprint);
  // Diagonals per pixel, counted across the pixel as it lies on the cloth. Those near its own width fade out. At rest the shifted
  // frames resolve them further down; on their way over the pixels they would turn into wide crawling stripes.
  let sight = s.p - frame.eye;
  let away = normalize(sight - s.ng * dot(sight, s.ng) + s.t * 1e-5);
  let ramp = (s.t + cross(s.ng, s.t) * s.hand) * (0.25 * s.footprint / base.scale);
  let per_pixel = length(vec2f(dot(ramp, away) * s.stretch, dot(ramp, cross(s.ng, away))));
  let moving = 1.0 - frame.pace * max(0.55 * smoothstep(0.26, 0.34, per_pixel), smoothstep(0.38, 0.47, per_pixel));
  // Hand-laid cloth is never on a perfect grid.
  let q = s.uv / base.scale + noise_pair(s.uv * 21.0, s.uv * 21.0 + 7.0, vec2u(13u, 15u)) * 0.16;
  let cell = floor(q);
  let f = q - cell;
  let phase = (i32(cell.x) + i32(cell.y)) & 3;
  let warp = phase < 2;
  let step_in = f32(phase & 1);
  // `along` runs -1..1 over the visible float of two cells, `across` -1..1 over the tow width.
  let along = select(step_in + f.y - 1.0, step_in + f.x - 1.0, warp);
  let across = select(f.x, f.y, warp) * 2.0 - 1.0;
  let bitangent = cross(s.n, s.t);
  let dir_along = select(bitangent, s.t, warp);
  let dir_across = select(s.t, bitangent, warp);
  let id = select(vec2i(i32(cell.x), 7), vec2i(i32(cell.y), 3), warp);
  let tow = hash_unit2(id, 11u);
  let run = select(q.y, q.x, warp);
  let threads = noise_pair(vec2f(across * 13.0 + tow.x * 40.0, run * 0.55 + tow.y * 20.0), vec2f(across * 4.0 + tow.y * 40.0, run * 0.4), vec2u(5u, 17u));
  let filaments = threads.x * detail(base.scale * 0.10, footprint) + 0.6 * threads.y * sharp;
  // Tows are pressed flat: they dive only near the ends of a float and round off only at their edges.
  let dive = along * along * along;
  let round = across * across * across;
  let slope = dir_along * (0.05 * along + 0.20 * dive + (tow.y - 0.5) * 0.05) + dir_across * (0.16 * round + filaments * 0.10);
  let n = tilt(s.n, slope * sharp);
  let gap = 1.0 - 0.70 * smoothstep(0.86, 1.0, abs(across));
  let tuck = 1.0 - 0.62 * smoothstep(0.70, 1.0, abs(along));
  // Far away each pixel holds both directions; which of them leads still follows the diagonal, and the
  // gaps between the tows line up along it as fine dark lines.
  let line = cos((q.x + q.y - 1.5) * PI * 0.5);
  var diagonal = 0.5 + 0.5 * line * min(detail(base.scale * 2.4, footprint), moving);
  var far_shade = 0.56 + 0.62 * (diagonal - 0.5);
  // What the ends of the floats, which dive under the next tow, add to the roughness once they are too small to see.
  var blurred = 0.22;
  if (laid) {
    diagonal = saturate1(0.5 + 0.62 * line * min(1.0 - smoothstep(LINES_FROM, LINES_TO, per_pixel), moving));
    // Bright threads need the dark ones beside them. Their mean alone, too fine to tell apart, is the grey of plastic.
    far_shade = mix(0.80, UNSEEN_THREADS, smoothstep(DIM_FROM, DIM_TO, per_pixel));
    blurred = 0.085;
  }
  var shade = mix(far_shade, gap * tuck * (0.80 + 0.40 * tow.x) * (1.0 + 0.30 * filaments), sharp);
  let share = mix(diagonal, select(0.0, 1.0, warp), sharp);
  // The warp is pulled tight on the loom and lies flatter than the weft: it shines more even where both get the same light.
  if (laid) { shade *= 0.50 + share; }
  let alpha = sqrt(base.alpha * base.alpha + square(blurred * (1.0 - sharp)));
  let t_warp = normalize(s.t - n * dot(s.t, n));
  let t_weft = normalize(bitangent - n * dot(bitangent, n));
  // Lacquer bends the light: what comes in level with the surface meets the threads at 42 degrees from upright. So they do not grow
  // bright at flat angles as bare surfaces do, which would lie as a grey veil over both families.
  let rim = select(1.0, base.f0.x, laid);
  let warp_lobe = Lobe(base.f0 * shade * share, rim * share, n, t_warp, alpha);
  let weft_lobe = Lobe(base.f0 * shade * (1.0 - share), rim * (1.0 - share), n, t_weft, alpha);
  // The rasterizer looks for sharp highlights in the first lobe only.
  (*m).a = warp_lobe;
  (*m).b = weft_lobe;
  if (share < 0.5) { (*m).a = weft_lobe; (*m).b = warp_lobe; }
  (*m).diffuse = vec3f(0.0018) * shade;
  if (base.bump > 0.0) {
    // Resin shrinks slightly over the weave, so the lacquer is not a perfect mirror. The lacquer of the bodywork is polished flat:
    // with more than a trace of it a lamp in a flat face breaks up into grey blotches.
    let ripple = select(1.0, 0.2, laid);
    (*m).coat_n = tilt(s.n, (wave * base.bump + slope * 0.006 * sharp) * ripple);
  }
}

fn apply_forged(m: ptr<function, Material>, s: Surface, base: MaterialBase) {
  let q = s.uv / base.scale;
  let home = vec2i(floor(q));
  var best = 9.0;
  var chip = vec2i(0);
  for (var j = -1; j <= 1; j++) {
    for (var i = -1; i <= 1; i++) {
      let c = home + vec2i(i, j);
      let h = hash_unit2(c, 21u);
      let angle = unit_float(hash_2(c, 23u)) * PI;
      let d = q - vec2f(c) - h;
      let r = vec2f(cos(angle) * d.x + sin(angle) * d.y, cos(angle) * d.y - sin(angle) * d.x);
      let distance = max(abs(r.x) * 0.62, abs(r.y) * 1.5) + 0.35 * unit_float(hash_2(c, 29u));
      if (distance < best) { best = distance; chip = c; }
    }
  }
  let sharp = detail(base.scale * 0.6, s.footprint);
  let angle = unit_float(hash_2(chip, 23u)) * PI;
  let h = hash_unit2(chip, 31u) - 0.5;
  let bitangent = cross(s.n, s.t);
  let n = tilt(s.n, (s.t * h.x + bitangent * h.y) * 0.22 * sharp);
  let dir = s.t * cos(angle) + bitangent * sin(angle);
  (*m).a = Lobe(base.f0 * mix(0.9, 0.55 + 0.9 * unit_float(hash_2(chip, 37u)), sharp), 1.0, n, normalize(dir - n * dot(dir, n)),
    mix(vec2f(0.35), base.alpha, sharp));
  (*m).diffuse = vec3f(0.002);
}

/// The noise a surface is made of: up to three slopes, three tones, and three noises on its own coordinates. For cloth
/// also `far_grain`, the two sizes of it blended (`cloth`).
struct Grain { slope: array<vec3f, 3>, tone: array<f32, 3>, flat_tone: vec3f, cloth: f32 }

fn metallic(base: MaterialBase) -> bool { return base.f0.x > 0.1; }
/// Suede that a hand has wiped: the nap leans over in patches, catches the light there from one side and swallows it
/// from the other. The way it was wiped, how far the nap leans, and patches per metre.
const NAP_WAY = vec3f(0.56, 0.31, 0.77);
const NAP_LEAN = 0.055;
const NAP_AREAS = 12.0;
/// Strokes of the hand, counted along the way it went: whole numbers where it stopped. The slant is steep enough that
/// their edges stay open lines; the contour lines of the noise alone are rings like water stains.
fn nap_run(rest: vec3f, bend: f32, tuft: f32) -> f32 { return dot(rest, vec3f(15.8, -9.0, 17.9)) + 1.1 * bend + 0.03 * tuft; }

/// Cloth seen from any distance: grains no finer than `pixels` (two, or they flicker), coarser and fainter the further away. Size of the
/// grains (x), what is left of their strength (y), share of the next size, twice as large (z): no step shows.
fn far_grain(s: Surface, finest: f32, pixels: f32) -> vec3f {
  let level = max(log2(pixels * s.footprint * sqrt(min(s.stretch, 6.0)) / finest), 0.0);
  return vec3f(finest * exp2(floor(level)), exp2(-0.6 * level), fract(level));
}
/// Finest grains that `far_grain` starts from: tufts of the nap, clusters of leather pores, tufts of carpet.
const TUFT = 0.00073;
const PORES = 0.0013;
const PILE = 0.0009;
const FOLDS = 0.00045;
/// Folds of crinkle paint between the foot and the top of a hill of their noise.
const FOLDS_PER_HILL = 3.0;
/// Short pile and crinkle paint are a grain of single pixels in photographs, not patches. In motion they grow to two.
const FINE_GRAIN = 1.2;
/// Noise of this many pixels leaves neighbours nothing in common; wider crinkle paint reads as cork.
const CRINKLE_GRAIN = 0.5;

/// Step in `uv.x` that marks the moulded skin of the airbag's cover; the same number in cockpit/wheel/cover.rs.
const MOULDED = 20.0;
/// The same for suede stretched over roof, beams and windscreen pillars; the same number in cockpit/kit.rs.
const TAUT = 20.0;
/// Grain of leather: round pebbles with creases between them. Slope of the pebble (xyz) and how deep in a crease (w).
fn pebbles(p: vec3f) -> vec4f {
  let home = vec3i(floor(p - 0.5));
  var near = vec4f(0.0, 0.0, 0.0, 9.0);
  var second = 9.0;
  for (var k = 0; k < 8; k++) {
    let cell = home + vec3i(k & 1, (k >> 1) & 1, k >> 2);
    let h = hash_3(cell, 101u);
    let d = p - vec3f(cell) - 0.05 - 0.90 / 1023.0 * vec3f(vec3u(h, h >> 10u, h >> 20u) & vec3u(1023u));
    let r = dot(d, d);
    if (r < near.w) { second = near.w; near = vec4f(d, r); } else { second = min(second, r); }
  }
  return vec4f(near.xyz, 1.0 - smoothstep(0.0, 0.22, sqrt(second) - sqrt(near.w)));
}

/// Every kind of material says where it wants its noise; the noise itself is computed here for all of them. Called
/// from each kind it would be in every pipeline some thirty times, and the browser keeps only 6 MB of those.
/// Noise too fine for the pixel has no `amount` and costs nothing.
fn grain_of(s: Surface, base: MaterialBase, keep: f32) -> Grain {
  let p = s.rest / base.scale;
  let bump = base.bump * keep;
  var at = array<vec3f, 3>(p, p, p);
  var seed = vec3u(0u);
  var amount = vec3f(0.0);
  var tone_at = array<vec3f, 3>(p, p, p);
  var tone_seed = vec3u(0u);
  let along = vec2f(s.uv.x / (base.scale * 40.0), s.uv.y / base.scale);
  var flat_at = array<vec2f, 3>(along, along, along);
  let fine = base.kind == KIND_WRINKLE || base.kind == KIND_CARPET;
  let pixels = select(2.0, mix(select(FINE_GRAIN, CRINKLE_GRAIN, base.kind == KIND_WRINKLE), 2.0, frame.pace), fine);
  let far = far_grain(s, select(select(select(PILE, PORES, base.kind == KIND_LEATHER), TUFT, base.kind == KIND_ALCANTARA), FOLDS, base.kind == KIND_WRINKLE), pixels);
  let cloth = FLAKE_TURN * s.rest / far.x;
  var flat_seed = vec3u(0u);
  switch base.kind {
    case KIND_PAINT: {
      // Waves narrower than the pixel would only roughen the outlines of what the lacquer mirrors.
      at[0] = s.rest * 170.0; at[1] = s.rest * 900.0;
      seed = vec3u(41u, 43u, 0u);
      amount = vec3f(detail(0.0085, s.footprint * min(s.stretch, 6.0)), detail(0.0011, s.footprint), 0.0);
    }
    case KIND_TWILL: { at[0] = s.rest * 160.0; seed.x = 3u; amount.x = select(0.0, 1.0, base.bump > 0.0); }
    // Slope and height of the same noise: its contour lines are the folds.
    case KIND_WRINKLE: { at[0] = FLAKE_TURN * p * 0.5; tone_at[0] = at[0]; seed.x = 53u; amount.x = step(1e-4, keep); tone_at[1] = cloth; tone_at[2] = cloth * 0.5; tone_seed = vec3u(53u, 57u, 57u); }
    case KIND_CAST, KIND_PLASTIC, KIND_MESH: {
      // Moulded plastic has one fine even grain; a second, wider one would make it look hammered.
      at[1] = p * 0.31; seed = vec3u(71u, 73u, 0u); amount = vec3f(bump, select(0.5 * bump, 0.0, base.kind == KIND_PLASTIC), 0.0);
      tone_at[0] = s.rest * 55.0; tone_seed.x = 75u;
    }
    case KIND_RUBBER: { seed.x = 81u; amount.x = bump; tone_at[0] = s.rest * 38.0; tone_seed.x = 83u; }
    // Fibres and the tufts they gather in; as tones the bend of the strokes and the tufts in two sizes.
    case KIND_ALCANTARA: {
      at[1] = p * 0.30; seed = vec3u(91u, 97u, 0u); amount = vec3f(bump, 0.22 * base.bump * detail(base.scale * 3.3, s.footprint), 0.0);
      tone_at[0] = FLAKE_TURN * s.rest * NAP_AREAS;
      tone_at[1] = cloth; tone_at[2] = cloth * 0.5; tone_seed = vec3u(93u, 95u, 95u);
    }
    // The hide itself is a little uneven, a few centimetres wide. Not on the wheel, and hardly on the dash,
    // where it is stretched tight: there it reads as dirt.
    case KIND_LEATHER: {
      at[1] = s.rest * 60.0; seed.y = 103u; amount.y = select(mix(0.045, 0.008, smoothstep(0.36, 0.46, s.rest.z)), 0.0, s.part == PART_STEERING_WHEEL);
      tone_at[1] = cloth; tone_at[2] = cloth * 0.5; tone_seed = vec3u(0u, 107u, 107u);
    }
    case KIND_HEAT_BLUED: { tone_at[0] = s.rest * 24.0; tone_seed.x = 131u; flat_seed.x = 133u; }
    case KIND_BRUSHED: { flat_at[1] = vec2f(s.uv.x / (base.scale * 90.0), s.uv.y / (base.scale * 5.0)); flat_seed = vec3u(61u, 63u, 0u); }
    case KIND_ROTOR: {
      let q = s.uv / base.scale;
      flat_at = array<vec2f, 3>(q * 0.9, q * vec2f(5.0, 5.0), vec2f(s.uv.x * 6.0, s.uv.y / 0.0006));
      flat_seed = vec3u(111u, 115u, 117u);
    }
    // Slopes of the scale; its patches in two sizes, and the marks of the brush along the pipe.
    case KIND_INCONEL: { seed.x = 143u; amount.x = bump; tone_at[0] = s.rest * 40.0; tone_at[1] = s.rest * 210.0; tone_seed = vec3u(141u, 145u, 0u); flat_seed.x = 147u; }
    // Tufts of the pile, and where feet pressed it down.
    case KIND_CARPET: {
      seed.x = 151u; amount.x = bump;
      tone_at[0] = s.rest * 16.0; tone_at[1] = cloth; tone_at[2] = cloth * 0.5; tone_seed = vec3u(155u, 153u, 153u);
    }
    case KIND_ZINC: { seed.x = 163u; amount.x = bump; tone_at[0] = s.rest * 70.0; tone_seed.x = 161u; }
    case KIND_FORGED_CARBON, KIND_BRAIDED, KIND_LIGHT_GUIDE, KIND_AMBER, KIND_STITCH, KIND_MODE_LEGEND, KIND_TFT, KIND_CENTER_SCREEN: {}
    default: { seed.x = 171u; amount.x = bump; }
  }
  var g: Grain;
  for (var k = 0u; k < 3u; k++) {
    if (amount[k] > 0.0) { g.slope[k] = noise_vector(at[k], seed[k]) * amount[k]; }
  }
  for (var k = 0u; k < 3u; k++) {
    if (tone_seed[k] != 0u) { g.tone[k] = noise3(tone_at[k], tone_seed[k]); }
  }
  g.cloth = far.y * mix(g.tone[1], g.tone[2], far.z);
  for (var k = 0u; k < 3u; k++) {
    if (flat_seed[k] != 0u) { g.flat_tone[k] = noise2(flat_at[k], flat_seed[k]); }
  }
  return g;
}

/// Hollows in the wheels' bronze: `uv.x` holds how deep, on top of this number (`rim.rs`), and how much light stays in there.
const HOLLOW_UV = 10.0;
const HOLLOW_LIGHT = 0.80;
/// The barrel is seen at a slant, where a satin mirror shows nothing but the black wheel well behind. In photographs it is lit: this
/// share of the light it throws to all sides. The flanks of the spokes get none, or the spokes read as painted plastic.
const RIM_MATT = 0.80;
/// What real time adds on the flanks for the light that goes from metal to metal: twice coloured, so shade is dark and saturated.
const FLANK_LIGHT = 0.10;
/// The bronze of a wheel; a plate on the engine's heads has the same.
fn is_rim(s: Surface) -> bool { return s.material == MAT_WHEEL_BRONZE_SATIN && s.part >= PART_WHEEL_SPIN && s.part < PART_UPRIGHT; }
fn light_wheel(s: Surface) { light_as(s.material, is_rim(s), s.p, s.n); }
/// How far a point of the wheel looks away from the axle: 0 on the faces, 1 on barrel and flanks.
fn off_axle(s: Surface) -> f32 { return 1.0 - smoothstep(0.35, 0.80, abs(dot(s.n, normalize(pose[s.part][0].xyz)))); }
/// That share of the barrel. Only the cells of the spokes carry `HOLLOW_UV`.
fn rim_matt(s: Surface) -> f32 {
  if (!is_rim(s)) { return 0.0; }
  return select(0.0, RIM_MATT * off_axle(s), s.uv.x < 0.5 * HOLLOW_UV);
}

/// Middle lines of the light guides on the left side: the headlamp's Y on the plane of its lens (outboard, up),
/// then the three of the tail lamp.
const HEADLAMP_ORIGIN = vec3f(0.6558, 0.5887, 2.0645);
const HEADLAMP_U = vec3f(0.9650, -0.2258, -0.1337);
const HEADLAMP_V = vec3f(0.0, 0.5095, -0.8605);
const HEADLAMP_Y = array<vec2f, 5>(vec2f(0.151, 0.193), vec2f(0.122, 0.055), vec2f(0.050, -0.032), vec2f(0.021, -0.131), vec2f(-0.013, 0.090));
const TAIL_Y = array<vec3f, 12>(
  vec3f(0.7974, 0.7542, -2.0179), vec3f(0.8610, 0.7479, -1.9739), vec3f(0.7761, 0.7835, -2.0390), vec3f(0.7782, 0.7205, -2.0214),
  vec3f(0.6721, 0.7557, -2.0855), vec3f(0.7620, 0.7487, -2.0376), vec3f(0.6539, 0.7915, -2.1001), vec3f(0.6539, 0.7207, -2.0889),
  vec3f(0.5600, 0.7620, -2.1289), vec3f(0.6438, 0.7554, -2.0978), vec3f(0.5408, 0.7961, -2.1376), vec3f(0.5377, 0.7230, -2.1339));

fn segment3(p: vec3f, a: vec3f, b: vec3f) -> f32 {
  let h = saturate1(dot(p - a, b - a) / dot(b - a, b - a));
  return length(p - a - (b - a) * h);
}
fn on_headlamp(p: vec3f) -> vec2f {
  let q = vec3f(abs(p.x), p.yz) - HEADLAMP_ORIGIN;
  return vec2f(dot(q, HEADLAMP_U), dot(q, HEADLAMP_V));
}
/// Distance to the nearest middle line of a lamp's light guides, `p` in rest space.
fn guide_distance(p: vec3f) -> f32 {
  let q = vec3f(abs(p.x), p.yz);
  if (p.z > 0.0) {
    let l = vec3f(on_headlamp(p), 0.0);
    var near = 9.0;
    for (var k = 0u; k < 4u; k++) {
      near = min(near, segment3(l, vec3f(HEADLAMP_Y[min(k, 2u)], 0.0), vec3f(HEADLAMP_Y[k + 1u], 0.0)));
    }
    return near;
  }
  // Seen from behind: how deep the guides sit in the housing does not matter.
  let flat = vec3f(1.0, 1.0, 0.0);
  var d = 9.0;
  for (var k = 0u; k < 12u; k += 4u) {
    for (var j = 1u; j < 4u; j++) { d = min(d, segment3(q * flat, TAIL_Y[k] * flat, TAIL_Y[k + j] * flat)); }
  }
  return d;
}

/// The lamp in the right wall of the front trunk, see `lamp` in body/trunk: middle of its lens, and where it looks.
const TRUNK_LAMP = vec3f(-0.3812, 0.5580, 1.8605);
const TRUNK_LAMP_LOOK = vec3f(0.747, 0.0, 0.664);
const TRUNK_LAMP_POWER = 0.55;
/// It burns while the lid is open and serves the tub alone. No light of the studio's list: that would cost points and
/// rays in every picture, and in an open tub hardly anything throws a shadow.
fn trunk_glow(s: Surface, reflects: vec3f) -> vec3f {
  // How far the lid has turned.
  let level = smoothstep(0.03, 0.20, abs(pose[PART_FRONT_HOOD][1].z));
  if (level <= 0.0 || in_lamp(s.part)) { return vec3f(0.0); }
  let to = TRUNK_LAMP - s.p;
  let d2 = dot(to, to);
  let color = vec3f(0.94, 1.0, 1.07) * level;
  if (s.material == MAT_SATIN_GREY_PLASTIC && d2 < 0.0290 * 0.0290) {
    return color * (1.1 + 7.0 * exp(-d2 / (0.0080 * 0.0080)));
  }
  let facing = saturate1(dot(s.n, to) * inverseSqrt(d2) * 0.85 + 0.15);
  // The hood under the lens keeps the light off what lies right below.
  let ahead = (0.15 + 0.85 * smoothstep(-0.2, 0.8, -dot(to, TRUNK_LAMP_LOOK) * inverseSqrt(d2))) * mix(0.35, 1.0, smoothstep(-0.95, -0.45, -to.y * inverseSqrt(d2)));
  // Up to the seal and no further: nothing here knows that the walls of the tub stand before the parts behind them.
  let tub = 1.0 - smoothstep(vec3f(0.465, 0.660, 0.155), vec3f(0.490, 0.700, 0.185), vec3f(abs(s.p.x), s.p.y, abs(s.p.z - 1.925)));
  return reflects * color * (TRUNK_LAMP_POWER * facing * ahead * tub.x * tub.y * tub.z / (d2 + 0.010));
}

/// What seats and dash throw back up to the roof lining. No lamp can do it, they all hang below the lining.
const LINING_SEAT = vec3f(0.37, 0.45, -0.10);
const LINING_DASH = vec3f(0.0, 0.70, 0.62);
fn lining_glow(s: Surface) -> f32 {
  let over = smoothstep(0.92, 0.99, s.p.y);
  if (over <= 0.0 || s.p.y > 1.12 || s.p.z < -0.62 || s.p.z > 0.66) { return 0.0; }
  var sum = 0.0;
  for (var k = 0; k < 3; k++) {
    let to = select(LINING_SEAT * vec3f(f32(k * 2 - 1), 1.0, 1.0), LINING_DASH, k == 2) - s.p;
    let d2 = dot(to, to);
    sum += select(0.080, 0.045, k == 2) * saturate1(dot(s.n, to) * inverseSqrt(d2)) / (d2 + 0.05);
  }
  // Less of it on the pillars, which stand aside of the light.
  return sum * over * (1.0 - 0.75 * smoothstep(0.50, 0.58, abs(s.p.x)));
}

/// The lamp behind its lens, `q` from the middle of the lens: a hot diode deep in a polished dish, whose light thins out
/// towards the wall and gathers again in the rim. The lens bends the view inwards, so even from the seat, nearly level
/// with it, one sees the diode, and it moves against the rings on the lens.
fn lamp_dish(s: Surface, q: vec3f) -> f32 {
  let d = normalize(s.p - frame.eye) * vec3f(select(-1.0, 1.0, s.rest.x > 0.0), 1.0, 1.0);
  let into = max(-dot(d, LAMP_LENS_LOOK), 0.05);
  // Where the view meets the lens, and from there on to the plane of the diode.
  let on_lens = q + d * (dot(q, LAMP_LENS_LOOK) / into);
  let bent = refract(d, LAMP_LENS_LOOK, 1.0 / 1.49);
  let deep = on_lens + bent * (0.0065 / max(-dot(bent, LAMP_LENS_LOOK), 0.3));
  let r = length(deep - LAMP_LENS_LOOK * dot(deep, LAMP_LENS_LOOK));
  let ring = length(on_lens - LAMP_LENS_LOOK * dot(on_lens, LAMP_LENS_LOOK));
  let ribs = 1.0 + 0.22 * cos(ring * 2.0 * PI / 0.0016) * detail(0.0016, s.footprint * min(s.stretch, 4.0));
  return 0.24 * ribs + 1.1 * exp(-square(r / 0.0062)) * ribs + 30.0 * exp(-square(r / 0.0026)) + 0.55 * smoothstep(0.0138, 0.0150, ring);
}
const LAMP_COLOR = vec3f(0.94, 1.0, 1.07);

/// The lamps under the dash, one over each footwell (`footwell_lamps` in cockpit/roof.rs), on with those in the roof. Like the
/// trunk's no light of the studio's list: no points, no rays, and so no shadows. They end at the tunnel and the sills.
/// Wide enough for the accelerator's top, almost level with the lamp, and for the footrest beside the sill.
const FOOT_LAMP = vec3f(0.37, 0.47, 0.755);
const FOOT_LAMP_POWER = 0.050;
fn foot_glow(s: Surface) -> f32 {
  let p = vec3f(abs(s.p.x), s.p.yz);
  let to = FOOT_LAMP - p;
  if (to.y <= 0.0 || p.y < 0.05) { return 0.0; }
  let d2 = dot(to, to);
  let down = to.y * inverseSqrt(d2);
  let room = 1.0 - smoothstep(vec2f(0.25, 0.45), vec2f(0.33, 0.60), abs(p.xz - vec2f(0.42, 0.80)));
  let facing = saturate1(dot(s.n * vec3f(select(-1.0, 1.0, s.p.x > 0.0), 1.0, 1.0), to) * inverseSqrt(d2) * 0.85 + 0.15);
  return FOOT_LAMP_POWER * facing * smoothstep(-0.05, 0.50, down) * room.x * room.y / (d2 + 0.02);
}

/// What burns in the car itself: a diode in the dish behind each lens of the roof console, the name on the door sills,
/// the lamp in the front trunk; and the little that the lit seats throw onto the roof lining.
fn cabin_glow(s: Surface, reflects: vec3f) -> vec3f {
  if (s.p.z > 1.45) {
    if (s.p.z < 2.15 && s.p.y > 0.24 && s.p.y < 0.80 && abs(s.p.x) < 0.60) { return trunk_glow(s, reflects); }
    return vec3f(0.0);
  }
  if (frame.cabin_light <= 0.0) { return vec3f(0.0); }
  let level = frame.cabin_light;
  let q = vec3f(abs(s.rest.x), s.rest.yz) - LAMP_LENS;
  if (dot(q, q) < 0.0220 * 0.0220) {
    let r = length(q - LAMP_LENS_LOOK * dot(q, LAMP_LENS_LOOK));
    return LAMP_COLOR * (level * (1.0 - smoothstep(0.0158, 0.0164, r)) * lamp_dish(s, q));
  }
  if (s.material == MAT_PLAQUE_SILVER && abs(s.rest.x) > 0.88 && s.rest.y > 0.26 && s.rest.z > 0.05 && s.rest.z < 0.60) {
    return vec3f(1.0, 1.0, 0.99) * level * (0.06 + 0.36 * exp((s.rest.z - 0.60) / 0.20)) * (1.0 - 0.35 * square((abs(s.rest.x) - 0.92) / 0.05)); // fed from the front end
  }
  // A mirror shows the seats themselves; their glow on top of that would be a grey veil.
  if (s.material == MAT_MIRROR_GLASS) { return vec3f(0.0); }
  return reflects * vec3f(1.0, 0.99, 0.985) * (level * level * (lining_glow(s) + foot_glow(s)));
}

/// Set where a pipeline works through a list of paint alone, so that it carries no other material.
override ONLY_PAINT: bool = false;
/// Off where no glass arrives, so that nothing that only panes need is compiled there.
override PANES: bool = true;

fn material_at(s: Surface, level_pick: f32) -> Material {
  if (frame.aov == AOV_CLAY) { return clay(s); }
  light_wheel(s);
  var m = material_body(s, level_pick);
  if (m.glass <= 0.0) { m.emission += burning(s, reflects_of(m), true, level_pick < 0.0); }
  return m;
}
/// How brightly a material answers the small lamps of the car, from every side alike.
fn reflects_of(m: Material) -> vec3f { return m.diffuse + m.a.f0 * 0.35 + 0.012 * m.coat; }
/// The light of the car's own lamps: the projectors, and for the `whole` material what burns in the cabin and the flames.
fn burning(s: Surface, reflects: vec3f, whole: bool, spill: bool) -> vec3f {
  var sum = headlamp_face(s, reflects, spill, frame.headlights);
  if (whole) { sum += cabin_glow(s, reflects) + reflects * flame_light(s.p, s.n); }
  return sum;
}
fn clay(s: Surface) -> Material {
  var m: Material;
  m.n = s.n;
  m.coat_n = s.n;
  m.diffuse = vec3f(0.42);
  m.a = Lobe(vec3f(0.04), 1.0, s.n, s.t, vec2f(0.45));
  m.b = Lobe(vec3f(0.0), 0.0, s.n, s.t, vec2f(0.45));
  m.c = m.b;
  return m;
}

/// Compass behind the glass of the rear-view mirror: a small dim red window with a soft edge, on it S and E of seven thin bars each.
fn compass(q: vec2f, pixel: f32) -> vec4f {
  let window = 1.0 - smoothstep(0.0, 0.0022, length(max(abs(q) - vec2f(0.0052, 0.0036), vec2f(0.0))));
  if (window <= 0.0) { return vec4f(0.0); }
  let bar = vec2f(0.0009, 0.0023);
  let p = vec2f(abs(q.x) - 0.0019, q.y) * vec2f(sign(q.x), 1.0);
  let flat_bar = length(vec2f(max(abs(p.x) - bar.x, 0.0), min(abs(p.y), abs(abs(p.y) - bar.y))));
  let side = select(-bar.x, bar.x, q.x < 0.0 && q.y < 0.0);
  let d = min(flat_bar, length(vec2f(p.x - side, max(abs(p.y) - bar.y, 0.0))));
  let ink = 1.0 - smoothstep(0.00018, 0.00042 + pixel, d);
  return vec4f(window * (vec3f(0.30, 0.004, 0.006) + ink * vec3f(0.42, 0.16, 0.006)), window);
}

/// Reflector of a side marker (`marker` in body/lamp.rs), front and rear.
fn in_marker(p: vec3f) -> bool { return abs(p.x) > 0.85 && p.y > 0.42 && p.y < 0.72 && abs(abs(p.z) - 1.720) < 0.115; }
/// Width of a prism, counted on `wheel_brake_p_is7qzLuFM_0016`, and how deep under the cover they seem to lie.
const PRISM = 0.0028;
const PRISM_DEEP = 0.0050;
/// Corners of cubes side by side, each with three faces: one looks up and catches the lamps, two look down and aside. Seen
/// through the cover, so that they move against its edge as the view turns. Where a pixel cannot tell them apart they give
/// way to a rough silver with as much light.
fn marker_prisms(m: ptr<function, Material>, s: Surface) {
  // Bead and bar: clear plastic over silver, pale from every side.
  if (s.uv.x > 5.0) {
    (*m).diffuse = vec3f(0.600, 0.608, 0.615);
    (*m).a = Lobe(vec3f(0.45, 0.46, 0.47), 1.0, s.n, any_tangent(s.n), vec2f(0.20));
    return;
  }
  let across = cross(s.n, s.t) * s.hand;
  let into = refract(normalize(s.p - frame.eye), s.n, 1.0 / 1.49);
  let q = (s.uv + vec2f(dot(into, s.t), dot(into, across)) * (PRISM_DEEP / max(-dot(into, s.n), 0.5))) / PRISM;
  let cell = vec2f(1.0, 1.7320508);
  let a = q - cell * round(q / cell);
  let b = q - cell * (floor(q / cell) + 0.5);
  let l = select(b, a, dot(a, a) < dot(b, b));
  // Which of the three faces: up, or down to one side.
  let face = select(vec2f(select(-0.8660254, 0.8660254, l.x > 0.0), -0.5), vec2f(0.0, 1.0), l.y > abs(l.x) * 0.5773503);
  // In motion half of them goes well before, as with the cloth: they glitter long before they are finer than a pixel.
  let fine = s.footprint * min(s.stretch, 3.0) / PRISM;
  let keep = (1.0 - smoothstep(0.25, 0.65, fine)) * (1.0 - 0.55 * frame.pace * smoothstep(0.10, 0.30, fine));
  let n = tilt(s.n, (s.t * face.x + across * face.y) * (0.44 * keep));
  (*m).diffuse = vec3f(0.190, 0.194, 0.198) * mix(1.0, 0.55 + 1.35 * length(l), keep);
  (*m).a = Lobe(vec3f(0.60, 0.61, 0.62), 1.0, n, any_tangent(n), vec2f(mix(0.44, 0.16, keep)));
}

/// The material without the light of the car's own lamps on it.
fn material_body(s: Surface, level_pick: f32) -> Material {
  var base = materials[s.material];
  if (ONLY_PAINT) { base.kind = KIND_PAINT; }
  if (!PANES) { base.glass = 0.0; }
  let cabin = s.part == PART_INTERIOR_STATIC || s.part == PART_STEERING_WHEEL;
  // Mouldings in the cabin have a much finer skin than those outside.
  if (cabin && base.kind == KIND_PLASTIC) { base.bump *= 0.45; }
  // Grooves of the mat: matt, or they mirror the cabin and end as bright as the pile.
  if (cabin && s.material == MAT_PLAQUE_INK) { base.f0 = vec3f(0.0); }
  // The ground of the name plate on the sill: dull cloth, bare of lacquer, darker than the carbon around it.
  if (s.material == MAT_MONOCOQUE_CARBON_MATTE && (s.part == PART_FLANK_SKIN || s.part == PART_FLANK_SKIN + 1u)) { base.f0 *= 0.6; base.coat = 0.0; }
  // The airbag's cover is no hide but a moulded skin of long shallow wrinkles, 1.4 mm apart in two photographs.
  let moulded = base.kind == KIND_LEATHER && s.part == PART_STEERING_WHEEL && s.uv.x > MOULDED - 5.0 && !in_seam(s);
  if (moulded) { base.scale *= 0.88; base.bump *= 0.55; }
  // Dash and console are covered in a hide pulled tight over a hard shell: dull, its pores nearly flat. Lit from close above,
  // the grain of the seats glittered there like cast metal.
  let tight = base.kind == KIND_LEATHER && s.part == PART_INTERIOR_STATIC && s.rest.z > 0.22;
  if (tight) { base.bump *= 0.42; base.alpha = vec2f(0.36); base.f0 *= 0.80; base.diffuse *= 0.88; }
  var m: Material;
  m.n = s.n;
  m.coat = base.coat;
  m.coat_n = s.n;
  m.coat_alpha = base.coat_alpha;
  m.diffuse = base.diffuse;
  m.sheen = base.sheen;
  m.absorb = base.absorb;
  m.glass = base.glass;
  m.kind = base.kind;
  m.emission = base.emission;
  m.transmit = base.transmit;
  m.a = Lobe(base.f0, 1.0, s.n, s.t, base.alpha);
  m.b = Lobe(vec3f(0.0), 1.0, s.n, s.t, vec2f(0.3));
  m.c = Lobe(vec3f(0.0), 0.0, s.n, s.t, vec2f(0.3));
  if (all(base.f0 <= vec3f(0.0))) { m.a.f90 = 0.0; }
  // Leather lies flat before the eye on dash and console: there the long side of the pixel decides, or it flickers.
  // At rest the shifted frames average folds of crinkle paint that are narrower than a pixel, as a lens does.
  let keep = detail(base.scale * select(1.0, 2.0 - 0.7 * frame.pace, base.kind == KIND_WRINKLE), s.footprint * select(1.0, sqrt(min(s.stretch, 6.0)), base.kind == KIND_LEATHER));
  let g = grain_of(s, base, keep);
  // Asked for in five places below, computed in this one.
  var guide = 9.0;
  if (in_lamp(s.part) || base.kind == KIND_LIGHT_GUIDE) { guide = guide_distance(s.rest); }
  switch base.kind {
    case KIND_PAINT: {
      apply_flakes(&m, s, base, level_pick);
      m.coat_n = tilt(s.n, (g.slope[0] + 0.35 * g.slope[1]) * base.bump);
    }
    case KIND_TWILL: { apply_twill(&m, s, base, g.slope[0]); }
    case KIND_FORGED_CARBON: { apply_forged(&m, s, base); }
    case KIND_WRINKLE: {
      // Paint that shrank into folds as long as worms and all equally wide: contour lines of a noise. Relief, no pattern in
      // the pigment: crests catch the light, the furrows between them lie in their shade. All are equally high, or the hilltops of the
      // noise stay bare.
      let fold = g.tone[0] * PI * FOLDS_PER_HILL;
      m.n = tilt(s.n, g.slope[0] * FLAKE_TURN * (sin(fold) * base.bump * keep / (length(g.slope[0]) + 0.15)));
      m.a.n = m.n;
      // From further off, where a pixel holds many folds, a faint grain is left, 3 % on lit faces as in the photographs.
      let shade = (1.0 + 0.25 * cos(fold) * keep) * exp(mix(1.5, 0.5, frame.pace) * g.cloth * (1.0 - keep));
      m.diffuse *= shade;
      if (metallic(base)) { m.a.f0 *= shade; } else { m.a.alpha = vec2f(mix(0.34, base.alpha.x, keep)); }
    }
    case KIND_BRUSHED: {
      let line = g.flat_tone.x;
      let coarse = g.flat_tone.y;
      let bitangent = cross(s.n, s.t);
      m.a.n = tilt(s.n, bitangent * (line * keep + coarse * 0.4 * detail(base.scale * 5.0, s.footprint)) * base.bump);
      m.a.f0 *= 1.0 + 0.10 * coarse;
      m.a.t = normalize(s.t - m.a.n * dot(s.t, m.a.n));
      // Letters and labels of the engine bay are painted: a bare metal only mirrors the dark roof there and turns black.
      if (s.material == MAT_PLAQUE_SILVER && (s.part == PART_ENGINE_EXTERNAL || s.part == PART_ENGINE_BAY_TRIM)) {
        m.diffuse = vec3f(0.500, 0.500, 0.505);
        m.a.f0 *= 0.45;
        m.a.alpha = vec2f(0.24);
      }
      // The blue band of the number plate is printed film, no metal.
      if (s.material == MAT_ANODIZED_BLUE && s.rest.z < -2.2) {
        m.diffuse = PLATE_BLUE;
        m.a.f0 = vec3f(0.010); // as the ink: more of it drew the edge of a lamp's mirror image across the band
        m.a.alpha = vec2f(0.30);
      }
      if (s.material == MAT_PLAQUE_SILVER && in_marker(s.rest)) { marker_prisms(&m, s); }
      if (in_lamp(s.part) && s.material == MAT_ANODIZED_RED) {
        // Clear red plastic around the light guides: it glows where the light leaks out of them.
        m.emission = vec3f(0.70, 0.012, 0.005) * exp(-square(guide / 0.0085)) + vec3f(0.16, 0.0024, 0.0014) * exp(-guide / 0.02);
        m.a.f0 = vec3f(0.16, 0.010, 0.008);
      }
    }
    case KIND_CAST, KIND_PLASTIC, KIND_MESH: {
      m.n = tilt(s.n, g.slope[0] + g.slope[1]);
      m.a.n = m.n;
      if (cabin) {
        // Keys are soft to the touch: dull and near black from above, with a sheen where they turn away. The frames
        // round them are harder and shine a little. Grey ones are prints, and windows of lamps that are off.
        let soft = s.material == MAT_SATIN_BLACK_PLASTIC;
        m.diffuse = select(vec3f(0.0070), vec3f(0.0052), soft);
        m.a.f0 = vec3f(select(0.030, 0.020, soft));
        m.a.alpha = vec2f(select(0.21, 0.34, soft));
        m.sheen = select(0.0, 0.012, soft);
        if (s.material == MAT_SATIN_GREY_PLASTIC) { m.diffuse = vec3f(0.026, 0.025, 0.024); }
      }
      // The bronze is blasted fine and lacquered satin: close photographs show no grain of a casting.
      let mottled = g.tone[0] * select(1.0, 0.3, base.kind == KIND_PLASTIC || s.material == MAT_WHEEL_BRONZE_SATIN);
      m.a.f0 *= 1.0 + 0.06 * mottled;
      m.a.alpha *= 1.0 + 0.14 * mottled;
      // Grain too fine for the pixel widens the highlight instead.
      if (s.material == MAT_WHEEL_BRONZE_SATIN) {
        let matt = rim_matt(s);
        // The path tracer finds the light that the walls of a groove throw at each other. Seen by one point: twice coloured, from all sides.
        let hollow = select(0.0, max(HOLLOW_LIGHT * saturate1(s.uv.x - HOLLOW_UV), select(0.0, FLANK_LIGHT * off_axle(s), on_wheel == WHEEL_BRONZE)), level_pick < 0.0);
        m.diffuse = base.f0 * (matt + base.f0 * hollow);
        m.a.f0 *= 1.0 - min(matt, 0.9);
      }
      if (base.kind == KIND_PLASTIC) { m.a.alpha = sqrt(m.a.alpha * m.a.alpha + base.bump * base.bump * (1.0 - keep * keep)); }
    }
    case KIND_RUBBER: {
      m.n = tilt(s.n, g.slope[0]);
      m.a.n = m.n;
      let dust = 0.5 + 0.5 * g.tone[0];
      m.diffuse *= 0.85 + 0.5 * dust;
      m.a.alpha *= 0.9 + 0.3 * dust;
      if (s.material == MAT_TIRE_TREAD) {
        // `uv`: how deep below the tread, and how far inside its edge. The slots keep the skin of the mould.
        let deep = s.uv.x;
        let worn = smoothstep(-0.005, 0.005, s.uv.y + 0.004 * g.tone[0]) * (1.0 - smoothstep(0.0001, 0.0008, deep));
        m.diffuse = mix(m.diffuse, WORN * (0.93 + 0.14 * dust), worn);
        m.a.alpha = mix(m.a.alpha, vec2f(WORN_ALPHA), worn);
        // A trace of dust lies in the grooves, more in some places than in others, and dulls the floor of the main ones.
        m.a.alpha = mix(m.a.alpha, vec2f(WORN_ALPHA), 0.8 * smoothstep(0.0048, 0.0056, deep));
        m.diffuse += vec3f(0.022, 0.0205, 0.018) * (frame.dust * dust * smoothstep(0.0025, 0.0050, deep));
        // Little light finds its way into the slots; the path tracer sees that for itself. The main grooves, deeper than
        // 5.2 mm, are wide enough to be as light as the tread.
        if (level_pick < 0.0) {
          let dark = 1.0 - SLOT_DARK * smoothstep(0.0, 0.0040, deep) * (1.0 - smoothstep(0.0052, 0.0056, deep));
          m.diffuse *= dark;
          m.a.f0 *= dark;
          m.a.f90 *= dark;
        }
      }
      if (s.material == MAT_TIRE_LETTERING) {
        // Names and fields on the wall are hatched: fine leaning ribs with dark gaps, too fine to count from afar.
        let across = (0.80 * s.uv.x - 0.60 * s.uv.y) / HATCH;
        let seen = 1.0 - smoothstep(0.20, 0.55, s.footprint / HATCH);
        let rib = 0.40 + 0.34 * seen * cos(6.283 * across);
        m.diffuse *= rib;
        m.a.f0 *= rib;
        m.a.alpha = sqrt(m.a.alpha * m.a.alpha + 0.06 * (1.0 - seen));
      }
    }
    case KIND_ALCANTARA: {
      // A stroke grows on the way of the hand and ends sharply where it stopped.
      let run = nap_run(s.rest, g.tone[0], g.tone[1]);
      let f = fract(run);
      let end = 1.0 - smoothstep(0.0, min(0.05 + 40.0 * s.footprint, 0.5), 1.0 - f);
      // Seats and sills are wiped all the time, the dash hardly ever: there strong patches read as smoke.
      // Nobody wipes the roof: its cloth is stretched, even, and its tufts hardly show.
      let taut = s.uv.x > TAUT - 5.0 && !in_seam(s);
      let worn = select(mix(1.0, 0.26, smoothstep(0.38, 0.50, s.rest.z)), 0.0, taut);
      let stroke = worn * f * (1.0 - end) * (0.8 * sin(dot(s.rest, vec3f(47.0, 71.0, -38.0)) + 3.0 * g.tone[0] + 2.4 * floor(run)) - 0.1);
      m.n = tilt(s.n, g.slope[0] + g.slope[1] + NAP_WAY * (NAP_LEAN * stroke));
      // Tufts, light on dark.
      let nap = 1.0 + select(0.42, 0.12, taut) * g.cloth;
      m.diffuse *= (1.0 + 0.22 * stroke) * nap;
      m.sheen *= (1.0 + 0.30 * stroke) * nap;
    }
    case KIND_LEATHER: {
      var grain = vec4f(0.0);
      // The moulded skin of the wheel's cover has fine wrinkles from side to side, hides have round cells.
      let cell = select(vec3f(1.0), vec3f(0.50, 1.10, 1.10), moulded);
      if (keep > 0.0) { grain = pebbles(FLAKE_TURN * (s.rest * cell) / base.scale) * keep; }
      m.n = tilt(s.n, grain.xyz * base.bump + g.slope[1] * select(select(1.0, 0.2, tight), 1.9, s.material == MAT_LEATHER_ACCENT));
      m.a.n = m.n;
      // Coloured leather shows its unevenness more than black.
      let hide = select(0.18, 0.27, s.material == MAT_LEATHER_ACCENT) * (1.0 - 0.85 * keep) * g.cloth * select(select(1.0, 0.25, tight), 0.0, moulded);
      let crease = grain.w * select(select(1.0, 0.35, tight), 0.45, moulded);
      m.diffuse *= (1.0 - 0.35 * crease) * (1.0 + hide);
      m.a.f0 *= (1.0 - 0.60 * crease) * (1.0 + hide);
      // Hands polish the folds of the cover, and wear its grain down.
      if (moulded) { m.a.alpha *= 1.10 - 0.26 * saturate1(s.uv.y); }
      // Grain too fine for the pixel widens the sheen instead.
      m.a.alpha = sqrt(m.a.alpha * m.a.alpha + base.bump * base.bump * 0.2 * (1.0 - keep * keep));
    }
    case KIND_ROTOR: {
      // Chopped-fibre composite: bundles at random angles, polished by the pads.
      let q = s.uv / base.scale;
      let c = vec2i(floor(q + g.flat_tone.x * 0.6));
      let bundle = unit_float(hash_2(c, 113u));
      let fine = g.flat_tone.y;
      m.diffuse *= mix(1.0, 0.80 + 0.36 * bundle + 0.14 * fine, keep);
      m.a.f0 = vec3f(0.045 + 0.05 * bundle);
      m.a.alpha = vec2f(0.12 + 0.10 * bundle);
      let groove = g.flat_tone.z * detail(0.0008, s.footprint);
      m.a.n = tilt(s.n, cross(s.n, s.t) * groove * base.bump);
      m.emission = disc_glow(s.rest.z > 0.0, off_hub(s.rest), 90.0 * (bundle - 0.5) + 40.0 * fine);
    }
    case KIND_BRAIDED: {
      let q = vec2f(s.uv.x + s.uv.y, s.uv.x - s.uv.y) / base.scale;
      let cell = floor(q);
      let f = fract(q) * 2.0 - 1.0;
      let over = ((i32(cell.x) + i32(cell.y)) & 1) == 0;
      let bitangent = cross(s.n, s.t);
      let d0 = normalize(s.t + bitangent);
      let d1 = normalize(s.t - bitangent);
      let along = select(d0, d1, over);
      let across = select(d1, d0, over);
      let x = select(f.y, f.x, over);
      let wire = sin(x * PI * 3.0) * 0.35 * detail(base.scale * 0.4, s.footprint);
      let y = select(f.x, f.y, over);
      let n = tilt(s.n, (across * (x * 0.30 + wire) + along * y * 0.35) * keep);
      m.a = Lobe(base.f0 * mix(0.7, 1.0 - 0.7 * smoothstep(0.7, 1.0, abs(x)) - 0.4 * smoothstep(0.7, 1.0, abs(y)), keep), 1.0, n,
        normalize(along - n * dot(along, n)), mix(vec2f(0.35), base.alpha, keep));
      m.n = n;
    }
    case KIND_HEAT_BLUED: {
      let heat = 0.5 - 0.5 * cos(s.uv.y * 26.0) + 0.16 * g.tone[0];
      m.a.f0 = thin_film_tint(heat);
      // The liner of the exhaust tips (v from -1 down): burnt brown at the mouth, soot further in.
      if (s.uv.y < -0.5) {
        let soot = max(-1.0 - s.uv.y + 0.10 * g.tone[0], 0.0);
        m.a.f0 = vec3f(0.250, 0.182, 0.120) * exp(-3.4 * soot) + 0.005;
        m.a.alpha += 0.20 * soot;
      }
      let bitangent = cross(s.n, s.t);
      m.a.n = tilt(s.n, bitangent * g.flat_tone.x * base.bump * keep);
    }
    case KIND_INCONEL: {
      let a = on_bank_a(s.rest);
      let off = off_head(a, s.uv.x);
      let patches = 0.6 * g.tone[0] + 0.4 * g.tone[1] * detail(0.005, s.footprint);
      // Heat has left its colours in bands at the cool end, straw to blue; where it glows, dull grey-brown scale has grown over them.
      let scale = smoothstep(0.08, 0.40, off + 0.12 * patches);
      let tint = vec3f(0.22, 0.18, 0.20) + vec3f(0.09, 0.05, 0.08) * cos(vec3f(3.0, 5.0, 3.2) * saturate1(4.0 * off + 0.10 * patches) + vec3f(0.0, 0.0, 3.14));
      m.a.f0 = mix(tint, base.f0 * (1.0 + 0.30 * patches), scale) * (1.0 + 0.12 * g.flat_tone.x * keep);
      m.a.alpha = mix(vec2f(0.14), base.alpha, scale);
      m.a.n = tilt(s.n, g.slope[0]);
      m.emission = exhaust_glow(exhaust_kelvin(a, vec3f(select(-s.n.x, s.n.x, s.rest.x > 0.0), s.n.yz), off) + 20.0 * patches);
    }
    case KIND_CARPET: {
      let pile = (1.0 + 0.7 * g.cloth) * (1.0 + 0.08 * g.tone[0]);
      m.n = tilt(s.n, g.slope[0]);
      m.diffuse *= pile;
      m.sheen *= pile;
    }
    case KIND_ZINC: {
      // Passivated zinc: faint yellow-blue iridescence over a satin crystal.
      let film = g.tone[0];
      m.a.f0 *= vec3f(1.0 + 0.07 * film, 1.0, 1.0 - 0.09 * film);
      m.a.n = tilt(s.n, g.slope[0]);
    }
    case KIND_LIGHT_GUIDE: {
      // A frosted rod lit from within: hottest along its middle line, dim and coloured at the rim.
      if (s.rest.z > 0.0) {
        m.emission *= guide_glow(s, guide);
      } else if (guide < 0.02) {
        // A roof-shaped guide over a row of diodes, deep red and nearly even: from close by each one shows as a brighter
        // patch, the slopes darken towards their feet, the ridge carries the line of light. uv: metres from the fork, metres off the ridge.
        let core = exp(-square(guide / 0.0021));
        let diode = exp(-square((fract(s.uv.x / 0.0150 + 0.5) - 0.5) / 0.17));
        let slope = mix(0.20, 1.0, exp(-square(guide / 0.0034)));
        m.emission = (vec3f(1.05, 0.014, 0.006) * slope * (0.75 + 0.40 * diode) + vec3f(2.2, 0.13, 0.045) * core * (0.60 + 0.60 * diode)) * (m.emission.x / TAIL_RED.x);
      } else if (s.part == PART_DOOR_L || s.part == PART_DOOR_R) {
        m.emission = TAIL_RED * frame.cabin_light; // the warning lamp in the edge of the door, which no pedal changes
      }
    }
    case KIND_AMBER: {
      // The lamps of the body carry no bulb that is lit: a moulded prism field deep under a smooth cover.
      if (in_lamp(s.part) && abs(s.rest.z) > 1.6) {
        let front = s.rest.z > 0.0;
        let q = s.uv / 0.0042;
        let f = fract(vec2f(q.x + q.y * 0.5, q.y * 0.866)) - 0.5;
        // The rear trays have ribs and diodes of their own.
        let keep_prism = select(0.0, detail(0.0042, s.footprint * min(s.stretch, 3.0)), front);
        let facet = select(select(vec2f(0.0, sign(f.y)), vec2f(sign(f.x), 0.0), abs(f.x) > abs(f.y)), vec2f(0.0), max(abs(f.x), abs(f.y)) < 0.10);
        let n = tilt(s.n, (s.t * facet.x + cross(s.n, s.t) * facet.y) * 0.42 * keep_prism);
        m.diffuse = select(vec3f(0.200, 0.0520, 0.0045), vec3f(0.330, 0.0720, 0.0035), front) * mix(1.0, 0.45 + 1.1 * max(abs(f.x), abs(f.y)), keep_prism);
        m.a = Lobe(select(vec3f(0.20, 0.056, 0.006), vec3f(0.42, 0.105, 0.008), front), 0.3, n, any_tangent(n), vec2f(mix(select(0.20, 0.38, front), 0.13, keep_prism)));
        m.emission = select(vec3f(0.10, 0.008, 0.001) * exp(-guide / 0.009), vec3f(0.060, 0.0115, 0.0004), front);
      }
    }
    case KIND_STITCH: {
      if (s.material == MAT_STITCH_ACCENT) {
        // Three strands wound round each other. `uv.y` runs round the thread, so the way out of the cloth is known: from
        // further away, where a thread is no wider than the pixel, it is lit like the cloth it lies on.
        let about = s.uv.y / SEAM_THREAD;
        let strand = cos(2.0 * PI * s.uv.x / base.scale + 3.0 * about);
        let up = normalize(s.n * sin(about) + cross(s.t, s.n) * cos(about));
        let afar = smoothstep(0.00035, 0.00120, s.footprint);
        m.diffuse *= mix(0.82, 0.80 + 0.20 * strand, keep) * mix(1.0, 0.80, afar);
        m.n = normalize(mix(tilt(s.n, (s.t + 0.6 * cross(s.n, s.t)) * (0.12 * keep * sin(2.0 * PI * s.uv.x / base.scale + 3.0 * about))), up, 0.8 * afar));
        m.a.n = m.n;
        break;
      }
      let twist = abs(fract(s.uv.x / (base.scale * 2.2) + s.uv.y / base.scale * 0.5) * 2.0 - 1.0);
      m.diffuse *= mix(1.0, 0.45 + 0.75 * twist, keep);
      m.n = tilt(s.n, s.t * (twist - 0.5) * 0.5 * keep);
      m.a.n = m.n;
    }
    case KIND_MODE_LEGEND: {
      if (abs(s.uv.x - frame.drive_mode) < 0.5) { m.emission = LIT_RED; m.diffuse = vec3f(0.10, 0.008, 0.006); }
      // Rings of light under the knobs: 5 cold, 6 warm.
      if (s.uv.x > 4.5) {
        let warm = s.uv.x > 5.5;
        m.emission = select(vec3f(0.002, 0.036, 0.270), vec3f(0.330, 0.0075, 0.0070), warm);
        m.diffuse = select(vec3f(0.004, 0.050, 0.160), vec3f(0.140, 0.006, 0.006), warm);
      }
    }
    case KIND_TFT, KIND_CENTER_SCREEN: { m.emission = screen_light(base.kind == KIND_TFT, s) + SCREEN_LEAK; }
    default: {
      if (base.bump > 0.0) { m.coat_n = tilt(s.n, g.slope[0]); }
      if (s.material == MAT_MIRROR_GLASS && s.uv.x > 15.0) {
        // The silver is thin there, so what is mirrored does not wash the letters out.
        let window = compass(s.uv - 20.0, s.footprint);
        m.emission = window.rgb;
        m.a.f0 *= 1.0 - 0.85 * window.a;
      }
    }
  }
  if (in_seam(s)) {
    if (s.material == MAT_MATTE_BLACK_CAVITY) {
      // Down in a hole or between two turned edges nothing comes back.
      m.diffuse = vec3f(0.0006);
      m.a.f0 = vec3f(0.0);
      m.a.f90 = 0.0;
    } else if (base.kind == KIND_LEATHER || base.kind == KIND_ALCANTARA) {
      // The thread gathers the cloth: small folds across the seam that run out from every hole.
      let away = abs(s.uv.y - SEAM_UV);
      let turn = 2.0 * PI * s.uv.x;
      let pull = exp(-away / 0.0030) * (1.0 - smoothstep(0.0040, 0.0060, away)) * detail(0.0030, s.footprint);
      m.n = tilt(m.n, s.t * (0.60 * pull * sin(turn)));
      // Worn and stretched there, leather shines less.
      if (base.kind == KIND_LEATHER) { m.a.alpha *= 1.0 + 0.30 * exp(-away / 0.0040); }
      m.a.n = m.n;
      let shade = 1.0 - 0.65 * pull * (0.5 + 0.5 * cos(turn));
      m.diffuse *= shade;
      m.sheen *= shade;
    }
  }
  if (all(m.b.f0 <= vec3f(0.0))) { m.b.f90 = 0.0; }
  if (s.material == MAT_LAMP_CELL && s.uv.y > CELL_MARK - 0.01 && s.uv.y < CELL_MARK + 3.01) {
    m.diffuse = vec3f(0.0);
    m.a = Lobe(vec3f(0.05), 1.0, s.n, s.t, vec2f(0.05));
    m.emission = clear_cell(s);
  }
  // The path tracer carries the glow of the light guides to the parts around them; one point has to guess it.
  if (level_pick < 0.0 && in_lamp(s.part) && base.kind != KIND_LIGHT_GUIDE && base.glass <= 0.0 && s.rest.z > 0.0) {
    m.emission += (m.diffuse + m.a.f0 * 0.13 + 0.002 * m.coat) * vec3f(0.96, 1.0, 1.02) * 1.5 * exp(-max(guide - 0.013, 0.0) / 0.020);
  }
  // The same for the tail lamps: red on the walls of the mask and on the trays beside each guide.
  if (level_pick < 0.0 && in_lamp(s.part) && base.kind != KIND_LIGHT_GUIDE && base.glass <= 0.0 && s.rest.z < 0.0) {
    m.emission += (m.diffuse + m.a.f0 * 0.35 + 0.014 * m.coat) * vec3f(1.0, 0.035, 0.012) * select(0.5, 2.0, is_braking()) * exp(-max(guide - 0.0075, 0.0) / 0.010);
  }
  return m;
}

/// Sewn seams (`stitch.rs`): the cloth along one and the holes in it count stitches in `uv.x`, with whole numbers at the
/// holes, and carry the metres from the middle of the seam in `uv.y`, on top of this number.
const SEAM_UV = 8.0;
const SEAM_THREAD = 0.00040;
fn in_seam(s: Surface) -> bool { return abs(s.uv.y - SEAM_UV) < 0.02; }

/// The same material without its fine structure, for surfaces that only show in a reflection.
fn material_far(s: Surface) -> Material { return material_of(s, true); }

/// `material_far` or `material_at`. A pipeline holds a full copy of `material_at` for every place that calls it, and
/// the browser keeps only 6 MB of compiled pipelines: one that needs both calls this, once.
fn material_of(surface: Surface, far: bool) -> Material {
  var s = surface;
  s.material = material_row(s);
  if (frame.aov == AOV_CLAY) { return clay(s); }
  light_wheel(s);
  var base = materials[s.material];
  if (!PANES) { base.glass = 0.0; }
  let whole = !PLAIN && (!far || base.kind >= KIND_HEAT_BLUED);
  var m: Material;
  if (whole) { m = material_body(s, -1.0); } else { m = material_plain(s, base); }
  // One call for both: only the whole material gets the lamps' light on what surrounds them.
  if (!whole || m.glass <= 0.0) { m.emission += burning(s, select(vec3f(0.0), reflects_of(m), whole), whole, whole); }
  return m;
}
/// Set where every surface may do with its plain material.
override PLAIN: bool = false;
fn material_plain(s: Surface, base: MaterialBase) -> Material {
  var m: Material;
  m.n = s.n;
  m.coat = base.coat;
  m.coat_n = s.n;
  m.coat_alpha = base.coat_alpha;
  m.diffuse = base.diffuse;
  m.sheen = base.sheen;
  m.absorb = base.absorb;
  m.glass = base.glass;
  m.kind = base.kind;
  m.emission = base.emission;
  m.transmit = base.transmit;
  m.a = Lobe(base.f0, select(1.0, 0.0, all(base.f0 <= vec3f(0.0))), s.n, s.t, base.alpha);
  m.b = Lobe(vec3f(0.0), 0.0, s.n, s.t, vec2f(0.3));
  m.c = m.b;
  if (base.kind == KIND_ROTOR) { m.emission = disc_glow(s.rest.z > 0.0, off_hub(s.rest), 0.0); }
  if (base.kind == KIND_PAINT) { m.b = Lobe(base.flake, 1.0, s.n, s.t, vec2f(FLAKE_SPREAD + FLAKE_ALPHA * 0.5)); }
  if (base.kind == KIND_TWILL || base.kind == KIND_FORGED_CARBON) {
    m.a.f0 = base.f0 * 0.7;
    m.a.alpha = vec2f(0.30);
    m.diffuse = vec3f(0.0015);
  }
  return m;
}

/// Slopes of the poured resin and the size of its waves in cells per metre; a wave is about two cells long. A mirror
/// image tears once 2 * slope * curvature * distance exceeds the sine of the viewing angle, here 5 to 14 degrees. So
/// only waves of tens of centimetres may bend it (slope times cells below 0.01); resin levels the short ones out while
/// it cures, and what is left of them frays an edge by a pixel or two. The waves of 4 cm are what one sees as the
/// texture of the floor, and what flickers when it turns: 0.0026 is a tenth more restless.
const PEEL = vec4f(0.0009, 0.0003, 0.0018, 0.0011);
const PEEL_CELLS = vec4f(2.2, 6.0, 48.0, 190.0);
/// Spread of the mirror image by all that is finer still.
const PEEL_BLUR = 0.0018;
/// Unevenness of the gloss, in grains of some millimetres. Only from close up and at a flat angle: from above it reads
/// as sandpaper.
const PEEL_GRAIN = 0.30;
/// How much of the lamps the resin's face shows beside the car: little right next to it, where the car stands in
/// the way. It counts from above; at a glancing angle the mirror image outshines it.
fn floor_pool(p: vec3f) -> f32 {
  let outside = length(max(abs(p.xz) - vec2f(0.65, 1.95), vec2f(0.0)));
  return mix(0.28, 1.0, smoothstep(0.25, 0.80, outside));
}
/// Light of the whole room on the resin: a soft pool around the car, a little stronger on the car's left,
/// that runs out with the floor. The car shades it, most of all where the tyres stand.
const SHEEN = vec3f(0.0040, 0.0041, 0.0043);
fn floor_sheen(p: vec3f, v: vec3f) -> vec3f {
  if (frame.floor_kind != 0u || frame.aov != AOV_BEAUTY) { return vec3f(0.0); }
  let q = abs(p.xz);
  let body = q - vec2f(0.55, 1.75);
  let away = length(max(body, vec2f(0.0))) + min(max(body.x, body.y), 0.0);
  // The footprints of the tyres: front 255 and rear 355 mm wide.
  let front = p.z > 0.0;
  let tyre = max(vec2f(abs(q.x - select(0.840, 0.860, front)) - select(0.165, 0.115, front), abs(q.y - 1.35) - 0.06), vec2f(0.0));
  // Tyres that hang in the air leave no print.
  let hub = vec4f(0.840, 0.346, -1.35, 1.0);
  let hangs = smoothstep(0.0, 0.10, (pose[PART_UPRIGHT + 2u] * hub).y - hub.y);
  let contact = 1.0 - exp(-dot(tyre, tyre) / 0.020) * (1.0 - hangs);
  let slant = 1.0 - saturate1(v.y);
  let flat_view = slant * slant * slant;
  let pool = sqrt(floor_fade(p)) * (1.0 + 0.15 * clamp(p.x * 0.4, -1.0, 1.0));
  return SHEEN * frame.share.over * (mix(1.05, 0.70, flat_view) * smoothstep(0.30, 1.10, away) * contact * pool * (1.0 + 0.20 * floor_marks * flat_view));
}
/// Marks of a cloth where `floor_material` was asked last, -1 to 1.
var<private> floor_marks: f32;
/// The floor plane; `floor_fade` is in floor_fade.wgsl.
/// Grains of dust at `q` (metres), at most one in each cell and one in `share` of them, in some places more than in
/// others; 1 in the middle of a large one.
/// One that is smaller than the pixel is drawn as wide as the pixel and as much fainter; now and then one is a fibre.
fn grain_of_dust(q: vec2f, cell: f32, radius: f32, share: f32, pixel: f32) -> f32 {
  let at = vec2i(floor(q / cell));
  let kind = hash_unit2(at, 301u);
  let crowd = 0.35 + 1.3 * unit_float(hash_2(at >> vec2u(2u), 309u));
  if (kind.x >= share * crowd || pixel > 0.3 * cell) { return 0.0; }
  let place = hash_unit2(at, 303u);
  let r = radius * (0.45 + 1.5 * square(square(kind.y)));
  let turn = 6.283 * place.x;
  var v = q - (vec2f(at) + 0.12 + 0.76 * place) * cell;
  v = vec2f(v.x * cos(turn) + v.y * sin(turn), v.y * cos(turn) - v.x * sin(turn));
  if (fract(kind.y * 37.0) < 0.03) { v.x /= 4.0; v.y = v.y * 1.5 + v.x * v.x * 900.0; }
  let wide = max(r, 0.6 * pixel);
  return exp(-dot(v, v) / (wide * wide)) * square(r / wide) * (0.3 + 0.9 * fract(place.y * 13.0)) * (1.0 - smoothstep(0.15, 0.30, pixel / cell));
}
/// Marks of a cloth that went along `q.x`: soft strokes, most of them faint, -1 to 1.
fn wiped(q: vec2f, width: f32, pixel: f32) -> f32 {
  let across = q.y / width + 0.5 * sin(q.x / (width * 23.0) + 0.1 * q.y / width);
  let row = i32(floor(across));
  let along = q.x / (width * 24.0) + unit_float(hash_2(vec2i(row, 0), 305u));
  let strength = 2.0 * unit_float(hash_2(vec2i(row, i32(floor(along))), 307u)) - 1.0;
  let side = sin(PI * fract(across));
  return strength * abs(strength) * sin(PI * fract(along)) * side * side * detail(width, pixel);
}

fn floor_material(p: vec3f, footprint: f32) -> Material {
  let base = materials[MAT_FLOOR];
  var m: Material;
  m.n = vec3f(0.0, 1.0, 0.0);
  m.coat_n = m.n;
  m.kind = KIND_FLOOR;
  var alpha = base.alpha.x;
  var color = base.diffuse;
  // Polished epoxy over a black base coat mirrors more than bare resin.
  var f0 = 0.10;
  // Trowelled resin is never optically flat: long slow waves plus a little swirl in the gloss.
  let q = vec3f(p.x, 0.0, p.z);
  let waves = select(vec2f(base.bump, base.bump * 0.7), PEEL.xy, frame.floor_kind == 0u);
  // Every noise of the three floors is computed here, in two loops, so that a pipeline holds its code once: first the
  // slopes, then the tones. What is too fine for the pixel is left out.
  let seen = footprint / sqrt(max(abs(frame.eye.y - p.y) / max(distance(frame.eye, p), 1e-3), 0.02));
  // The waves that bend the mirror image go by the long side of the pixel on the floor and by half a wave: rows of pixels that
  // each meet another slope comb the edges of the image.
  let long = 2.0 * footprint / max(abs(frame.eye.y - p.y) / max(distance(frame.eye, p), 1e-3), 0.02);
  let keep = vec2f(detail(1.0 / PEEL_CELLS.z, long), detail(1.0 / PEEL_CELLS.w, long));
  let near = detail(0.0025, footprint) * (1.0 - smoothstep(0.3, 0.7, abs(frame.eye.y - p.y) / max(distance(frame.eye, p), 1e-3)));
  let slab = vec2f(1.20, 0.80);
  let row = floor(p.z / slab.y);
  let u = p.x / slab.x + 0.5 * f32(i32(row) & 1);
  let id = vec2i(i32(floor(u)), i32(row));
  var slope_scale = array<f32, 5>(7.0, 25.0, 1.3, 0.0, 0.0);
  var slope_seed = array<u32, 5>(201u, 203u, 205u, 0u, 0u);
  var tone_at = array<vec3f, 4>(q * 2.6, q, q, q);
  var tone_seed = vec4u(207u, 0u, 0u, 0u);
  switch frame.floor_kind {
    case 0u: {
      slope_scale[0] = PEEL_CELLS.x; slope_scale[1] = PEEL_CELLS.y; slope_scale[3] = PEEL_CELLS.z; slope_scale[4] = PEEL_CELLS.w;
      slope_seed[3] = select(0u, 231u, keep.x > 0.0); slope_seed[4] = select(0u, 233u, keep.y > 0.0);
      tone_at[1] = q * 170.0; tone_seed.y = select(0u, 235u, near > 0.0);
    }
    case 1u: {
      slope_scale[3] = 420.0; slope_seed[3] = 217u;
      tone_at[1] = q * 900.0; tone_at[2] = q * 3.1; tone_at[3] = q * 9.7; tone_seed = vec4u(207u, 211u, 213u, 215u);
    }
    case 2u: {
      slope_scale[3] = 260.0; slope_seed[3] = 229u;
      tone_at[1] = q * 500.0; tone_at[2] = q * 5.0 + f32(id.x) * 3.0; tone_at[3] = q * 23.0; tone_seed = vec4u(207u, 227u, 223u, 225u);
    }
    default: {}
  }
  var waved: array<vec3f, 5>;
  for (var k = 0u; k < 5u; k++) {
    if (slope_seed[k] != 0u) { waved[k] = noise_vector(q * slope_scale[k], slope_seed[k]); }
  }
  tone_at[0] += waved[2] * 0.8;
  var tones: vec4f;
  for (var k = 0u; k < 4u; k++) {
    if (tone_seed[k] != 0u) { tones[k] = noise3(tone_at[k], tone_seed[k]); }
  }
  var slope = waved[0] * waves.x + waved[1] * waves.y;
  let swirl = tones.x;
  alpha *= 1.0 + 0.35 * swirl;
  var f90 = 1.0;
  if (frame.floor_kind == 0u) {
    // Orange peel, a little stronger in some patches. What a pixel, drawn out along the view, can no longer resolve
    // widens the lobe instead, so nothing crawls.
    let patches = 1.0 + 0.45 * swirl;
    let middle = PEEL.z * patches;
    let fine = PEEL.w * patches;
    slope += waved[3] * middle * keep.x;
    slope += waved[4] * fine * keep.y;
    let lost = vec2f(middle, fine) * vec2f(middle, fine) * (1.0 - keep * keep);
    alpha = sqrt(alpha * alpha + PEEL_BLUR * PEEL_BLUR + 0.30 * (lost.x + lost.y));
    // The peel scatters part of the mirror image, most of all at a glancing angle.
    // Somebody wiped it, this way and that: strokes a hand and a finger wide.
    let turned = vec2f(p.x * 0.921 + p.z * 0.389, p.z * 0.921 - p.x * 0.389);
    let across = vec2f(p.x * 0.540 - p.z * 0.842, p.z * 0.540 + p.x * 0.842);
    floor_marks = 0.0;
    for (var k = 0u; k < 2u; k++) { floor_marks += wiped(select(turned, across, k == 1u), select(0.050, 0.014, k == 1u), seen) * 0.6; }
    alpha *= 1.0 + 0.9 * max(floor_marks, 0.0);
    f0 = 0.085 * floor_pool(p) * (1.0 + PEEL_GRAIN * tones.y * near);
    f90 = 0.85;
  }
  if (frame.floor_kind == 1u) {
    let grain = tones.y * detail(0.0015, footprint);
    let cloud = tones.z + 0.5 * tones.w;
    color *= 1.0 + 0.35 * cloud + 0.35 * grain;
    slope += waved[3] * 0.03 * detail(0.003, footprint);
    f0 = 0.035;
  } else if (frame.floor_kind == 2u) {
    let d = min(min(fract(u), 1.0 - fract(u)) * slab.x, min(fract(p.z / slab.y), 1.0 - fract(p.z / slab.y)) * slab.y);
    let seam = 1.0 - smoothstep(0.0016, 0.0024 + footprint, d);
    let tone = unit_float(hash_2(id, 221u));
    let vein = tones.z + 0.5 * tones.w;
    let grain = tones.y * detail(0.002, footprint);
    color *= (0.75 + 0.5 * tone) * (1.0 + 0.28 * vein + 0.4 * grain) * (1.0 - 0.9 * seam);
    alpha *= 0.8 + 0.5 * tone + 0.3 * vein;
    slope += waved[3] * 0.018 * detail(0.004, footprint);
    slope += vec3f(tone - 0.5, 0.0, 0.5 - tone) * 0.004;
    f0 *= 1.0 - 0.95 * seam;
  }
  let fade = floor_fade(p);
  let n = normalize(m.n + vec3f(slope.x, 0.0, slope.z));
  m.diffuse = color * fade;
  m.a = Lobe(vec3f(f0 * fade), f90 * fade, n, vec3f(1.0, 0.0, 0.0), vec2f(alpha));
  m.b = Lobe(vec3f(0.0), 0.0, n, vec3f(1.0, 0.0, 0.0), vec2f(0.3));
  m.c = m.b;
  if (frame.aov == AOV_CLAY) { m.diffuse = vec3f(0.05) * fade; }
  return m;
}
/// Sparse grains on the floor: dark in a mirrored light, pale on the black around it.
fn dust_on_floor(m: ptr<function, Material>, p: vec3f, footprint: f32) {
  if (frame.dust <= 0.0) { return; }
  let seen = footprint / sqrt(max(abs(frame.eye.y) / max(distance(frame.eye, p), 1e-3), 0.02));
  let grain = saturate1(1.3 * grain_of_dust(p.xz, 0.030, 0.00080, 0.15 + 0.9 * frame.dust, seen));
  (*m).a.f0 *= 1.0 - grain;
  (*m).a.f90 *= 1.0 - grain;
  (*m).diffuse = mix((*m).diffuse, vec3f(0.50, 0.49, 0.47) * floor_fade(p), grain);
}

// ---------------------------------------------------------------- Fresnel

fn schlick(f0: f32, c: f32) -> f32 {
  let x = 1.0 - saturate1(c);
  return f0 + (1.0 - f0) * x * x * x * x * x;
}
/// Exact unpolarised Fresnel; the coat covers most of the picture, so Schlick's error would show.
fn fresnel_coat(c: f32) -> f32 {
  let ci = saturate1(c);
  let g = sqrt(1.25 + ci * ci);
  let a = (g - ci) / (g + ci);
  let b = (ci * (g + ci) - 1.0) / (ci * (g - ci) + 1.0);
  return 0.5 * a * a * (1.0 + b * b);
}

// ---------------------------------------------------------------- BSDF evaluation and sampling

/// `polish`: the share of `f` that is the mirror image in sharp lacquer.
struct Eval { f: vec3f, pdf: f32, polish: f32 }

fn to_lobe(l: Lobe, d: vec3f) -> vec3f { return vec3f(dot(d, l.t), dot(d, cross(l.n, l.t)), dot(d, l.n)); }

/// GGX with height-correlated Smith masking; `f` includes the cosine, `pdf` is visible-normal sampling.
fn lobe_eval(l: Lobe, v: vec3f, i: vec3f) -> Eval {
  let vv = to_lobe(l, v);
  let ii = to_lobe(l, i);
  if (ii.z <= 0.0 || vv.z <= 0.0) { return Eval(vec3f(0.0), 0.0, 0.0); }
  let h = normalize(vv + ii);
  let e = square(h.x / l.alpha.x) + square(h.y / l.alpha.y) + h.z * h.z;
  let d = 1.0 / (PI * l.alpha.x * l.alpha.y * e * e);
  let lv = length(vec3f(l.alpha * vv.xy, vv.z));
  let li = length(vec3f(l.alpha * ii.xy, ii.z));
  let x = 1.0 - saturate1(dot(vv, h));
  let x5 = x * x * x * x * x;
  let f = l.f0 + (vec3f(l.f90) - l.f0) * x5;
  return Eval(f * d * 0.5 * ii.z / max(ii.z * lv + vv.z * li, 1e-7), d / (2.0 * (vv.z + lv)), 0.0);
}
fn lobe_sample(l: Lobe, v: vec3f, xi: vec2f) -> vec3f {
  let vv = to_lobe(l, v);
  let w = normalize(vec3f(vv.xy * l.alpha, max(vv.z, 1e-4)));
  let z = (1.0 - xi.y) * (1.0 + w.z) - w.z;
  let r = sqrt(saturate1(1.0 - z * z));
  let phi = 2.0 * PI * xi.x;
  let c = vec3f(r * cos(phi), r * sin(phi), z) + w;
  let h = normalize(vec3f(c.xy * l.alpha, max(c.z, 1e-6)));
  let world = l.t * h.x + cross(l.n, l.t) * h.y + l.n * h.z;
  return reflect(-v, world);
}

fn coat_lobe(m: Material) -> Lobe { return Lobe(vec3f(1.0), 1.0, m.coat_n, any_tangent(m.coat_n), vec2f(m.coat_alpha)); }

/// Light that survives entering and leaving the lacquer, including its tint at slanted paths.
fn through_coat(m: Material, cv: f32, ci: f32) -> vec3f {
  if (m.coat <= 0.0) { return vec3f(1.0); }
  let surface = (1.0 - fresnel_coat(cv)) * (1.0 - fresnel_coat(ci));
  let pv = 1.0 / sqrt(1.0 - (1.0 - cv * cv) / 2.25);
  let pi = 1.0 / sqrt(1.0 - (1.0 - ci * ci) / 2.25);
  return surface * exp(-m.absorb * (pv + pi - 2.0));
}

fn charlie(sheen: f32, n: vec3f, v: vec3f, i: vec3f) -> f32 {
  let h = normalize(v + i);
  let sine = sqrt(saturate1(1.0 - square(dot(n, h))));
  let nv = max(dot(n, v), 0.02);
  let ni = max(dot(n, i), 0.0);
  return sheen * 3.5 * sine * sine * sine / (2.0 * PI) * ni / (4.0 * (ni + nv - ni * nv));
}

/// Everything below the clearcoat, including the losses through it.
fn base_eval(m: Material, v: vec3f, i: vec3f, weights: vec4f) -> Eval {
  let ci = saturate1(dot(m.coat_n, i));
  var out = Eval(vec3f(0.0), 0.0, 0.0);
  let ni = dot(m.n, i);
  if (ni > 0.0) {
    out.f = m.diffuse * ni / PI;
    if (m.sheen > 0.0) { out.f += charlie(m.sheen, m.n, v, i); }
    out.pdf = weights.w * ni / PI;
  }
  if (m.a.f90 > 0.0) {
    let a = lobe_eval(m.a, v, i);
    out.f += a.f;
    out.pdf += weights.y * a.pdf;
  }
  var depth = vec3f(1.0);
  if (m.kind == KIND_PAINT) { depth = flake_depth(m, dot(m.n, normalize(v + i)), 0.0); }
  if (m.b.f90 > 0.0) {
    let b = lobe_eval(m.b, v, i);
    out.f += b.f * depth;
    out.pdf += weights.z * (1.0 - m.flake_share) * b.pdf;
  }
  if (m.c.f90 > 0.0) {
    let c = lobe_eval(m.c, v, i);
    out.f += c.f * depth;
    out.pdf += weights.z * m.flake_share * c.pdf;
  }
  out.f *= through_coat(m, saturate1(dot(m.coat_n, v)), ci);
  return out;
}

/// Selection probabilities: coat, lobe a, lobe b, diffuse.
fn lobe_weights(m: Material, v: vec3f) -> vec4f {
  let fc = m.coat * fresnel_coat(dot(m.coat_n, v));
  let grazing = schlick(0.0, dot(m.a.n, v));
  var w = vec4f(
    m.coat * (0.18 + fc),
    (1.0 - fc) * (luminance(m.a.f0) + m.a.f90 * grazing),
    (1.0 - fc) * luminance(m.b.f0 + m.c.f0),
    (1.0 - fc) * (luminance(m.diffuse) + m.sheen));
  return w / max(w.x + w.y + w.z + w.w, 1e-6);
}

fn bsdf_eval(m: Material, ng: vec3f, v: vec3f, i: vec3f, weights: vec4f) -> Eval {
  if (dot(ng, i) <= 0.0) { return Eval(vec3f(0.0), 0.0, 0.0); }
  var out = base_eval(m, v, i, weights);
  if (m.coat > 0.0) {
    let c = lobe_eval(coat_lobe(m), v, i);
    let h = normalize(v + i);
    let mirrored = c.f * m.coat * fresnel_coat(dot(v, h));
    out.f += mirrored;
    out.pdf += weights.x * c.pdf;
    if (m.coat_alpha < 0.06) { out.polish = luminance(mirrored) / max(luminance(out.f), 1e-9); }
  }
  return out;
}

fn bsdf_sample(m: Material, v: vec3f, weights: vec4f, pick: f32, xi: vec2f) -> vec3f {
  if (pick < weights.x) { return lobe_sample(coat_lobe(m), v, xi); }
  if (pick < weights.x + weights.y) { return lobe_sample(m.a, v, xi); }
  let into_b = pick - weights.x - weights.y;
  if (into_b < weights.z) {
    if (into_b < weights.z * m.flake_share) { return lobe_sample(m.c, v, xi); }
    return lobe_sample(m.b, v, xi);
  }
  let r = sqrt(xi.x);
  let phi = 2.0 * PI * xi.y;
  let t = any_tangent(m.n);
  return normalize(t * r * cos(phi) + cross(m.n, t) * r * sin(phi) + m.n * sqrt(max(1.0 - xi.x, 0.0)));
}
