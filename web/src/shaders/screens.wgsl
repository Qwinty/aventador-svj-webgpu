// What the screens in the cockpit show: the instrument cluster in its three parts and the centre screen.
// Laid out after photographs of the real displays. One unit is the height of the screen, the origin its middle.
// `soft` is half a pixel in the same unit; lines thinner than that grow dimmer instead of wider.

const SCREEN_WHITE = vec3f(0.86, 0.91, 0.96);
const SCREEN_YELLOW = vec3f(0.98, 0.66, 0.01);
const SCREEN_RED = vec3f(0.95, 0.025, 0.030);
const SCREEN_LINE = vec3f(0.13, 0.23, 0.34);

fn segment(p: vec2f, a: vec2f, b: vec2f) -> f32 {
  let h = saturate1(dot(p - a, b - a) / max(dot(b - a, b - a), 1e-9));
  return length(p - a - (b - a) * h);
}
/// Coverage of a stroke of half width `w` at distance `d` from its middle.
fn stroke(d: f32, w: f32, soft: f32) -> f32 {
  return (1.0 - smoothstep(w - soft, w + soft, d)) * min(1.0, 1.3 * w / soft);
}
/// Coverage of an area from the signed distance to its edge.
fn area(d: f32, soft: f32) -> f32 { return 1.0 - smoothstep(-soft, soft, d); }
fn within(x: f32, lo: f32, hi: f32) -> bool { return x > lo && x < hi; }

// <font: tools/screen_font.py>
const FONT = array<vec4u, 59>(
  vec4u(0u),
  vec4u(0xc049306u, 0x646c5d1du, 0xff1353u, 0x0u), // 0
  vec4u(0x434d9b06u, 0xffu, 0x0u, 0x0u), // 1
  vec4u(0x5d1d8c06u, 0x1858696cu, 0xff630307u, 0x0u), // 2
  vec4u(0x6c5d8d06u, 0xd8285869u, 0x3536467u, 0xffu), // 3
  vec4u(0x67079d06u, 0xff53dau, 0x0u, 0x0u), // 4
  vec4u(0x80ded06u, 0x53646758u, 0xff03u, 0x0u), // 5
  vec4u(0xc1ded06u, 0x64531304u, 0xff085867u, 0x0u), // 6
  vec4u(0x336d8d06u, 0xffu, 0x0u, 0x0u), // 7
  vec4u(0x918d806u, 0x6c5d1d0cu, 0x64675869u, 0x18041353u), // 8
  vec4u(0x64538306u, 0xc1d5d6cu, 0xff681809u, 0x0u), // 9
  vec4u(0xff02u, 0x0u, 0x0u, 0x0u), //  
  vec4u(0x4d2d8306u, 0xff569663u, 0x0u, 0x0u), // A
  vec4u(0x6c69d806u, 0x53030d5du, 0x8586764u, 0xffu), // B
  vec4u(0x1d5deb06u, 0x5313040cu, 0xff65u, 0x0u), // C
  vec4u(0x4d0d8306u, 0x343656bu, 0xffu, 0x0u), // D
  vec4u(0x30ded06u, 0xff588863u, 0x0u, 0x0u), // E
  vec4u(0x30ded06u, 0xff5888u, 0x0u, 0x0u), // F
  vec4u(0x1d5deb06u, 0x5313040cu, 0xff386864u, 0x0u), // G
  vec4u(0xe30d8306u, 0xff68886du, 0x0u, 0x0u), // H
  vec4u(0xff0d8300u, 0x0u, 0x0u, 0x0u), // I
  vec4u(0x53038d05u, 0xffu, 0x0u, 0x0u), // L
  vec4u(0x360d8307u, 0xff737d46u, 0x0u, 0x0u), // M
  vec4u(0x630d8306u, 0xff6du, 0x0u, 0x0u), // N
  vec4u(0xc049306u, 0x646c5d1du, 0xff1353u, 0x0u), // O
  vec4u(0x5d0d8306u, 0x757686cu, 0xffu, 0x0u), // P
  vec4u(0x5d0d8306u, 0x757686cu, 0xff63b7u, 0x0u), // R
  vec4u(0x1d5dec06u, 0x5818090cu, 0x13536467u, 0xff04u), // S
  vec4u(0xbd6d8d06u, 0xff33u, 0x0u, 0x0u), // T
  vec4u(0x8d6d8306u, 0xff63u, 0x0u, 0x0u), // X
  vec4u(0x6d388d06u, 0xff33b8u, 0x0u, 0x0u), // Y
  vec4u(0x594a9a05u, 0x6041353u, 0xff5717u, 0x0u), // a
  vec4u(0x1a4ad905u, 0x43130409u, 0xff54u, 0x0u), // c
  vec4u(0x1353dd05u, 0x5a1a0904u, 0xffu, 0x0u), // d
  vec4u(0x59578705u, 0x4091a4au, 0xff5313u, 0x0u), // e
  vec4u(0x1c2dbd03u, 0xff3a8a13u, 0x0u, 0x0u), // f
  vec4u(0x4051da05u, 0x91ada10u, 0xff531304u, 0x0u), // g
  vec4u(0x8a038d05u, 0xff53594au, 0x0u, 0x0u), // h
  vec4u(0x8c0a8300u, 0xff0du, 0x0u, 0x0u), // i
  vec4u(0xda038d05u, 0xff53a706u, 0x0u, 0x0u), // k
  vec4u(0xff038d00u, 0x0u, 0x0u, 0x0u), // l
  vec4u(0x3a0a8307u, 0x796aba33u, 0xff73u, 0x0u), // m
  vec4u(0x4a0a8305u, 0xff5359u, 0x0u, 0x0u), // n
  vec4u(0x9049305u, 0x54594a1au, 0xff1343u, 0x0u), // o
  vec4u(0x4a0a8005u, 0x3435459u, 0xffu, 0x0u), // p
  vec4u(0x880a8303u, 0xff3a2au, 0x0u, 0x0u), // r
  vec4u(0x91ada05u, 0x56471708u, 0xff034354u, 0x0u), // s
  vec4u(0x23149c03u, 0xff3a8a33u, 0x0u, 0x0u), // t
  vec4u(0x13048a05u, 0xff53da53u, 0x0u, 0x0u), // u
  vec4u(0x33238a05u, 0xff5au, 0x0u, 0x0u), // v
  vec4u(0x3a138a07u, 0xff7a634au, 0x0u, 0x0u), // w
  vec4u(0x8a5a8305u, 0xff53u, 0x0u, 0x0u), // x
  vec4u(0xda338a05u, 0xff1020u, 0x0u, 0x0u), // y
  vec4u(0x35a8a05u, 0xff53u, 0x0u, 0x0u), // z
  vec4u(0xff388803u, 0x0u, 0x0u, 0x0u), // -
  vec4u(0xff4d8304u, 0x0u, 0x0u, 0x0u), // /
  vec4u(0xff048300u, 0x0u, 0x0u, 0x0u), // .
  vec4u(0x89068500u, 0xff0au, 0x0u, 0x0u), // :
  vec4u(0x2d0d8b02u, 0xff0b2bu, 0x0u, 0x0u), // °
);
const T_STRADA = vec4u(0xc1a1c1bu, 0xc0fu, 0x0u, 0x0u); // STRADA
const T_SPORT = vec4u(0x1a18191bu, 0x1cu, 0x0u, 0x0u); // SPORT
const T_CORSA = vec4u(0x1b1a180eu, 0xcu, 0x0u, 0x0u); // CORSA
const T_R = vec4u(0x1au, 0x0u, 0x0u, 0x0u); // R
const T_N = vec4u(0x17u, 0x0u, 0x0u, 0x0u); // N
const T_ESC = vec4u(0xe1b10u, 0x0u, 0x0u, 0x0u); // ESC
const T_ANT = vec4u(0x1c170cu, 0x0u, 0x0u, 0x0u); // ANT
const T_POST = vec4u(0x1c1b1819u, 0x0u, 0x0u, 0x0u); // POST
const T_CARICO = vec4u(0x141a0c0eu, 0x180eu, 0x0u, 0x0u); // CARICO
const T_ALA = vec4u(0xc150cu, 0x0u, 0x0u, 0x0u); // ALA
const T_SISTEMA_ALA = vec4u(0x1c1b141bu, 0xb0c1610u, 0xc150cu, 0x0u); // SISTEMA ALA
const T_CX = vec4u(0x330eu, 0x0u, 0x0u, 0x0u); // Cx
const T_RPM = vec4u(0x16191au, 0x0u, 0x0u, 0x0u); // RPM
const T_X1000 = vec4u(0x1010233u, 0x1u, 0x0u, 0x0u); // x1000
const T_KM = vec4u(0x2927u, 0x0u, 0x0u, 0x0u); // km
const T_KM_H = vec4u(0x25372927u, 0x0u, 0x0u, 0x0u); // km/h
const T_0_0 = vec4u(0x13801u, 0x0u, 0x0u, 0x0u); // 0.0
const T_FM = vec4u(0x1611u, 0x0u, 0x0u, 0x0u); // FM
const T_102_4_MHZ = vec4u(0x38030102u, 0x13160b05u, 0x35u, 0x0u); // 102.4 MHz
const T__C = vec4u(0xe3au, 0x0u, 0x0u, 0x0u); // °C
const T_BAR = vec4u(0x2d1f0du, 0x0u, 0x0u, 0x0u); // Bar
const T_170 = vec4u(0x10802u, 0x0u, 0x0u, 0x0u); // 170
const T_130 = vec4u(0x10402u, 0x0u, 0x0u, 0x0u); // 130
const T_50 = vec4u(0x106u, 0x0u, 0x0u, 0x0u); // 50
const T_10 = vec4u(0x102u, 0x0u, 0x0u, 0x0u); // 10
const T_4 = vec4u(0x5u, 0x0u, 0x0u, 0x0u); // 4
const T_0 = vec4u(0x1u, 0x0u, 0x0u, 0x0u); // 0
const T_NAVIGATION = vec4u(0x26311f17u, 0x262f1f24u, 0x2a2bu, 0x0u); // Navigation
const T_TMC = vec4u(0xe161cu, 0x0u, 0x0u, 0x0u); // TMC
const T_MEMORY = vec4u(0x2b292216u, 0x342du, 0x0u, 0x0u); // Memory
const T_ROUTE = vec4u(0x2f302b1au, 0x22u, 0x0u, 0x0u); // Route
const T_NAV_INFO = vec4u(0x36311f17u, 0x2b232a14u, 0x0u, 0x0u); // Nav-Info
const T_MAP = vec4u(0x2c1f16u, 0x0u, 0x0u, 0x0u); // Map
const T_COUNTRY = vec4u(0x2a302b0eu, 0x342d2fu, 0x0u, 0x0u); // Country
const T_TOWN_POSTCODE = vec4u(0x2a322b1cu, 0x2e2b1937u, 0x212b202fu, 0x22u); // Town/Postcode
const T_STREET = vec4u(0x222d2f1bu, 0x2f22u, 0x0u, 0x0u); // Street
const T_ITALY = vec4u(0x281f2f14u, 0x34u, 0x0u, 0x0u); // Italy
const T_SPECIAL_DEST_ = vec4u(0x20222c1bu, 0xb281f26u, 0x2f2e2221u, 0x38u); // Special dest.
const T_START_GUIDANCE = vec4u(0x2d1f2f1bu, 0x30240b2fu, 0x2a1f2126u, 0x2220u); // Start guidance
const T_20_5_C = vec4u(0x6380103u, 0xe3au, 0x0u, 0x0u); // 20.5°C
const T_16_38 = vec4u(0x4390702u, 0x9u, 0x0u, 0x0u); // 16:38
const T_1234567 = vec4u(0x5040302u, 0x80706u, 0x0u, 0x0u); // 1234567
const T_001011 = vec4u(0x1020101u, 0x202u, 0x0u, 0x0u); // 001011
const T_380 = vec4u(0x10904u, 0x0u, 0x0u, 0x0u); // 380
const T_ENGINE_TOO_HOT = vec4u(0x26242a10u, 0x2f0b222au, 0x250b2b2bu, 0x2f2bu); // Engine too hot
// </font>

/// Distance to the strokes of a character, on the grid of the font.
fn character(at: vec2f, code: u32) -> f32 {
  let g = FONT[code];
  var d = 99.0;
  var last = vec2f(0.0);
  for (var k = 1u; k < 16u; k++) {
    let b = (g[k >> 2u] >> ((k & 3u) * 8u)) & 0xffu;
    if (b == 0xffu) { break; }
    let q = vec2f(f32((b >> 4u) & 7u), f32(b & 15u));
    if ((b & 0x80u) == 0u) { d = min(d, segment(at, last, q)); }
    last = q;
  }
  return d;
}
/// Type: slant, half the width of a stroke.
const UPRIGHT = vec2f(0.0, 0.85);
const ITALIC = vec2f(0.24, 1.0);
const SMALL = vec2f(0.0, 1.0);
const SMALL_ITALIC = vec2f(0.24, 1.05);
const SCREEN_BLUE = vec3f(0.035, 0.34, 0.78);
const SCREEN_CYAN = vec3f(0.010, 0.46, 0.82);
const SCREEN_GREY = vec3f(0.36, 0.40, 0.50);
const SCREEN_SLATE = vec3f(0.24, 0.33, 0.44);
const SCREEN_ORANGE = vec3f(0.98, 0.36, 0.02);

/// All words and numbers. Each is drawn as a rectangle of its own over the finished panel, and only the vertex stage reads the
/// table: on a phone (Adreno 730) a pixel shader that merely holds it takes 25 times as long. `mode`: the drive mode that
/// shows the word, or ANY_MODE. The speed has no letters yet: `word_quad` spells it, and its origin is the right end.
struct Word { letters: vec4u, origin: vec2f, face: vec2f, color: vec3f, cap: f32, mode: u32 }
const T_SPEED = vec4u(0u);
/// 0 to 10 along the rev counter.
const FIGURES = 11u;
const ANY_MODE = 9u;
/// Not a drive mode: only on the warning of a hot engine.
const WARNING = 8u;
const WORDS = array<Word, 50>(
  // Cluster, main screen: 0 to 23. Before them come the figures of the rev counter. `WORDS` in gpu/screens.ts has these borders, too.
  Word(T_R, vec2f(-0.185, 0.043), ITALIC, SCREEN_SLATE, 0.043, ANY_MODE),
  Word(T_STRADA, vec2f(-0.520, -0.058), vec2f(0.0, 0.95), SCREEN_WHITE, 0.046, 0u),
  Word(T_SPORT, vec2f(-0.520, -0.058), vec2f(0.0, 0.95), SCREEN_ORANGE, 0.046, 1u),
  Word(T_CORSA, vec2f(-0.520, -0.058), vec2f(0.0, 0.95), SCREEN_RED, 0.046, 2u),
  Word(T_KM, vec2f(0.516, -0.056), UPRIGHT, SCREEN_WHITE, 0.040, ANY_MODE),
  Word(T_ESC, vec2f(0.232, 0.186), UPRIGHT, SCREEN_RED, 0.026, 2u),
  Word(T_CORSA, vec2f(0.207, 0.147), UPRIGHT, SCREEN_RED, 0.026, 2u),
  Word(T_0_0, vec2f(-0.705, -0.226), ITALIC, SCREEN_WHITE, 0.028, ANY_MODE),
  Word(T_0_0, vec2f(-0.920, -0.312), ITALIC, SCREEN_WHITE, 0.028, ANY_MODE),
  Word(T_0_0, vec2f(-0.475, -0.312), ITALIC, SCREEN_WHITE, 0.028, ANY_MODE),
  Word(T_0_0, vec2f(-0.705, -0.446), ITALIC, SCREEN_WHITE, 0.028, ANY_MODE),
  Word(T_ANT, vec2f(-0.255, -0.185), SMALL, SCREEN_WHITE, 0.022, ANY_MODE),
  Word(T_POST, vec2f(0.205, -0.185), SMALL, SCREEN_WHITE, 0.022, ANY_MODE),
  Word(T_CARICO, vec2f(-0.338, -0.302), SMALL, SCREEN_WHITE, 0.022, ANY_MODE),
  Word(T_ALA, vec2f(-0.312, -0.336), SMALL, SCREEN_WHITE, 0.022, ANY_MODE),
  Word(T_SISTEMA_ALA, vec2f(-0.072, -0.250), SMALL, SCREEN_WHITE, 0.022, ANY_MODE),
  Word(T_CX, vec2f(-0.020, -0.438), SMALL, SCREEN_WHITE, 0.022, ANY_MODE),
  Word(T_ENGINE_TOO_HOT, vec2f(-0.176, -0.354), UPRIGHT, SCREEN_WHITE, 0.037, WARNING),
  Word(T_KM_H, vec2f(0.717, -0.437), UPRIGHT, SCREEN_WHITE, 0.034, ANY_MODE),
  Word(T_RPM, vec2f(0.850, -0.226), UPRIGHT, SCREEN_WHITE * 0.8, 0.020, ANY_MODE),
  Word(T_X1000, vec2f(0.842, -0.258), UPRIGHT, SCREEN_WHITE * 0.8, 0.020, ANY_MODE),
  Word(T_1234567, vec2f(0.220, 0.043), ITALIC, SCREEN_SLATE, 0.043, ANY_MODE),
  Word(T_001011, vec2f(0.2758, -0.056), ITALIC, SCREEN_WHITE, 0.042, ANY_MODE),
  Word(T_SPEED, vec2f(0.796, -0.353), vec2f(0.24, 1.15), SCREEN_WHITE, 0.092, ANY_MODE),
  // Cluster, right screen: 24 and 25.
  Word(T_380, vec2f(-0.1928, 0.290), ITALIC, SCREEN_WHITE, 0.072, ANY_MODE),
  Word(T_KM, vec2f(0.020, 0.290), UPRIGHT, SCREEN_WHITE, 0.060, ANY_MODE),
  // Cluster, left screen: 26 to 35.
  Word(T_FM, vec2f(-0.255, 0.285), UPRIGHT, SCREEN_WHITE, 0.048, ANY_MODE),
  Word(T_102_4_MHZ, vec2f(-0.275, 0.205), UPRIGHT, SCREEN_WHITE, 0.048, ANY_MODE),
  Word(T__C, vec2f(-0.395, 0.050), UPRIGHT, SCREEN_WHITE, 0.040, ANY_MODE),
  Word(T_BAR, vec2f(0.120, 0.050), UPRIGHT, SCREEN_WHITE, 0.040, ANY_MODE),
  Word(T_130, vec2f(-0.300, -0.225), SMALL_ITALIC, SCREEN_WHITE, 0.032, ANY_MODE),
  Word(T_50, vec2f(-0.115, -0.430), SMALL_ITALIC, SCREEN_WHITE, 0.032, ANY_MODE),
  Word(T_4, vec2f(0.285, -0.225), SMALL_ITALIC, SCREEN_WHITE, 0.032, ANY_MODE),
  Word(T_0, vec2f(0.375, -0.430), SMALL_ITALIC, SCREEN_WHITE, 0.032, ANY_MODE),
  Word(T_170, vec2f(-0.420, -0.018), SMALL_ITALIC, SCREEN_RED, 0.036, ANY_MODE),
  Word(T_10, vec2f(0.130, -0.018), SMALL_ITALIC, SCREEN_RED, 0.036, ANY_MODE),
  // Centre screen: 36 to 49.
  Word(T_MEMORY, vec2f(-0.830, 0.422), UPRIGHT, SCREEN_BLUE, 0.050, ANY_MODE),
  Word(T_ROUTE, vec2f(0.585, 0.422), UPRIGHT, SCREEN_BLUE, 0.050, ANY_MODE),
  Word(T_NAVIGATION, vec2f(-0.330, 0.415), UPRIGHT, SCREEN_CYAN, 0.058, ANY_MODE),
  Word(T_TMC, vec2f(0.198, 0.420), UPRIGHT, SCREEN_CYAN, 0.044, ANY_MODE),
  Word(T_20_5_C, vec2f(-0.248, -0.404), UPRIGHT, SCREEN_WHITE, 0.044, ANY_MODE),
  Word(T_16_38, vec2f(0.034, -0.404), UPRIGHT, SCREEN_WHITE, 0.044, ANY_MODE),
  Word(T_NAV_INFO, vec2f(-0.830, -0.466), UPRIGHT, SCREEN_BLUE, 0.050, ANY_MODE),
  Word(T_MAP, vec2f(0.660, -0.466), UPRIGHT, SCREEN_BLUE, 0.050, ANY_MODE),
  Word(T_COUNTRY, vec2f(-0.515, 0.238), UPRIGHT, SCREEN_WHITE, 0.050, ANY_MODE),
  Word(T_ITALY, vec2f(0.090, 0.238), UPRIGHT, SCREEN_WHITE, 0.050, ANY_MODE),
  Word(T_TOWN_POSTCODE, vec2f(-0.545, 0.136), UPRIGHT, SCREEN_GREY, 0.050, ANY_MODE),
  Word(T_STREET, vec2f(-0.545, 0.034), UPRIGHT, SCREEN_GREY, 0.050, ANY_MODE),
  Word(T_START_GUIDANCE, vec2f(-0.545, -0.276), UPRIGHT, SCREEN_GREY, 0.050, ANY_MODE),
  Word(T_SPECIAL_DEST_, vec2f(-0.545, -0.174), UPRIGHT, SCREEN_CYAN, 0.050, ANY_MODE),
);
struct Lettering { @builtin(position) at: vec4f, @location(0) q: vec2f, @location(1) @interpolate(flat) letters: vec4u, @location(2) @interpolate(flat) face: vec3f, @location(3) @interpolate(flat) color: vec4f }
/// The rectangle around one of them, slant included, as wide as if all its letters were the widest.
@vertex
fn word_quad(@builtin(vertex_index) i: u32, @builtin(instance_index) index: u32) -> Lettering {
  let k = max(index, FIGURES) - FIGURES;
  var w = WORDS[k];
  let is_figure = index < FIGURES;
  if (is_figure) {
    let angle = (f32(index) * 0.1 - 0.5) * 2.129;
    let two = index == 10u;
    w = Word(vec4u(select(index + 1u, 0x102u, two), 0u, 0u, 0u), vec2f(sin(angle), cos(angle)) * 0.893 + vec2f(select(-0.0174, -0.046, two), -0.636), vec2f(0.24, 1.10), select(SCREEN_WHITE, SCREEN_RED, index > 8u), 0.064, ANY_MODE);
  }
  let unit = w.cap * 0.1;
  var letters = w.letters;
  var origin = w.origin;
  if (letters.x == 0u) {
    // Figures are 9 wide each, the gap behind the last one is 3.
    var v = u32(max(frame.speed, 0.0));
    origin.x += 3.0 * unit;
    for (var n = 0; n < 4 && (n == 0 || v > 0u); n++) {
      letters.x = (letters.x << 8u) + v - v / 10u * 10u + 1u;
      v /= 10u;
      origin.x -= 9.0 * unit;
    }
  }
  let count = dot(4u - countLeadingZeros(letters) / 8u, vec4u(1u));
  let y = f32(i >> 1u) * 17.0 - 5.0;
  let q = vec2f(select(-1.5 - 5.0 * w.face.x, f32(count) * 10.0 + 12.0 * w.face.x, (i & 1u) == 1u), y);
  let p = origin + q * unit;
  var at = p.x / 0.872;
  if (k < 24u) { at = p.x / 0.95; } else if (k < 36u) { at = p.x / 0.96 + select(-0.5, 0.5, k < 26u); }
  // One of another drive mode shrinks to nothing.
  let shown = f32(w.mode == ANY_MODE || w.mode == clamp(u32(frame.drive_mode), 0u, 2u) || (w.mode == WARNING && frame.heat >= 6.0));
  return Lettering(vec4f(vec2f(at, -2.0 * p.y) * shown, 0.0, 1.0), q, letters, vec3f(w.face, unit), vec4f(w.color * select(1.0, 0.8, k < 36u), f32(is_figure)));
}
/// Added to what is there; the figures of the rev counter cover it.
@fragment
fn draw_word(w: Lettering) -> @location(0) vec4f {
  let unit = w.face.z;
  let soft = 0.4 * abs(dpdy(w.q.y)) * unit;
  var x = w.q.x + 1.5 - w.face.x * w.q.y;
  if (x < 0.0) { return vec4f(0.0); }
  for (var k = 0u; k < 16u; k++) {
    let code = (w.letters[k >> 2u] >> ((k & 3u) * 8u)) & 0xffu;
    if (code == 0u) { break; }
    let advance = f32(FONT[code].x & 0xffu) + 3.0;
    if (x < advance) { return w.color * stroke(character(vec2f(x - 1.5, w.q.y + 3.0), code) * unit, w.face.y * unit, soft); }
    x -= advance;
  }
  return vec4f(0.0);
}

/// Outlines: the car from the side (nose left, length 1, ground at 0) with its glass and intake; half the
/// car from above (nose up) with windscreen, side window and engine cover.
const SHAPES = array<vec2f, 58>(
  vec2f(-0.498, 0.045), vec2f(-0.490, 0.092), vec2f(-0.425, 0.124), vec2f(-0.330, 0.150), vec2f(-0.230, 0.156), vec2f(-0.060, 0.222), vec2f(0.020, 0.232), vec2f(0.130, 0.222),
  vec2f(0.300, 0.186), vec2f(0.440, 0.176), vec2f(0.475, 0.150), vec2f(0.490, 0.100), vec2f(0.480, 0.055), vec2f(0.390, 0.032), vec2f(-0.400, 0.028),
  vec2f(-0.180, 0.160), vec2f(-0.048, 0.213), vec2f(0.055, 0.219), vec2f(0.140, 0.203), vec2f(0.105, 0.168), vec2f(-0.050, 0.160),
  vec2f(0.100, 0.075), vec2f(0.150, 0.150), vec2f(0.205, 0.150), vec2f(0.180, 0.080), vec2f(0.140, 0.055),
  vec2f(-0.300, 0.500), vec2f(0.090, 0.494), vec2f(0.160, 0.462), vec2f(0.198, 0.390), vec2f(0.205, 0.280), vec2f(0.188, 0.150), vec2f(0.184, 0.000), vec2f(0.198, -0.120),
  vec2f(0.212, -0.240), vec2f(0.212, -0.360), vec2f(0.192, -0.450), vec2f(0.140, -0.490), vec2f(-0.300, -0.496),
  vec2f(-0.300, 0.262), vec2f(0.110, 0.246), vec2f(0.152, 0.215), vec2f(0.124, 0.085), vec2f(-0.300, 0.105),
  vec2f(0.156, 0.175), vec2f(0.174, 0.140), vec2f(0.168, -0.030), vec2f(0.146, -0.070), vec2f(0.140, 0.070),
  vec2f(-0.300, -0.085), vec2f(0.012, -0.085), vec2f(0.034, -0.340), vec2f(0.000, -0.385), vec2f(-0.300, -0.385),
  vec2f(-0.300, -0.430), vec2f(0.186, -0.420), vec2f(0.180, -0.455), vec2f(-0.300, -0.468));
/// Signed distance to one of them.
fn outline(p: vec2f, first: u32, count: u32) -> f32 {
  var d = 9.0;
  var inside = false;
  var a = SHAPES[first + count - 1u];
  for (var k = 0u; k < count; k++) {
    let b = SHAPES[first + k];
    d = min(d, segment(p, a, b));
    if ((a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x) { inside = !inside; }
    a = b;
  }
  return select(d, -d, inside);
}
/// First point and number of points of each outline, and what fills it. The two bodies are shaded: `paint`.
const OUTLINES = array<vec2u, 8>(vec2u(0u, 15u), vec2u(15u, 6u), vec2u(21u, 5u), vec2u(26u, 13u), vec2u(39u, 5u), vec2u(44u, 5u), vec2u(49u, 5u), vec2u(54u, 4u));
const FILLS_OF = array<vec3f, 8>(vec3f(0.0), vec3f(0.020, 0.040, 0.070), vec3f(0.030, 0.055, 0.085), vec3f(0.0), vec3f(0.11, 0.13, 0.16), vec3f(0.05, 0.06, 0.08), vec3f(0.05, 0.06, 0.08), vec3f(0.05, 0.06, 0.08));
fn drawing(under: vec3f, p: vec2f, first: u32, end: u32, paint: vec3f, soft: f32) -> vec3f {
  var c = under;
  for (var k = first; k < end; k++) { c = mix(c, select(FILLS_OF[k], paint, k == first), area(outline(p, OUTLINES[k].x, OUTLINES[k].y), soft)); }
  return c;
}

/// Floor of hexagons that runs off to a horizon above the lower half; double lines, a cold glow in front.
fn screen_floor(p: vec2f, shift: f32, soft: f32) -> vec3f {
  let w = 1.0 / max(0.17 - p.y, 0.05);
  let near = smoothstep(4.6, 1.5, w);
  if (near <= 0.0) { return vec3f(0.0); }
  let q = vec2f(p.x * w / 0.68 + shift, w / 0.86);
  let r = vec2f(1.5, 0.8660254);
  let a = q - vec2f(3.0, 1.7320508) * round(q / vec2f(3.0, 1.7320508));
  let c = q - r;
  let b = c - vec2f(3.0, 1.7320508) * round(c / vec2f(3.0, 1.7320508));
  let h = abs(select(b, a, dot(a, a) < dot(b, b)));
  let edge = 0.8660254 - max(h.y, h.x * 0.8660254 + h.y * 0.5);
  let line = stroke(abs(edge - 0.045), 0.020, soft * w * (0.7 + 0.4 * w));
  return vec3f(0.018, 0.042, 0.072) * square(near) * smoothstep(-0.14, -0.54, p.y) * 1.1 + SCREEN_LINE * line * near;
}

/// One layer of the texture that `screen_light` reads: the main screen, the two side screens next to each other (left,
/// right), the centre screen. Each level is drawn by itself, not shrunk from the one below: thin lines stay lines.
struct Panel { @builtin(position) at: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) layer: u32 }
@vertex
fn whole_panel(@builtin(vertex_index) i: u32, @builtin(instance_index) layer: u32) -> Panel {
  let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return Panel(vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv, layer);
}

/// `uv.y` runs up the screen, and so down the texture.
@fragment
fn draw_panel(q: Panel) -> @location(0) vec4f {
  // Half a texel.
  let fine = 0.4 * abs(dpdy(q.uv.y));
  if (q.layer == 2u) {
    let soft = min(fine, 0.06);
    let p = (q.uv - 0.5) * vec2f(1.744, 1.0);
    return vec4f(center_content(p, soft), 1.0);
  }
  var c: vec3f;
  var p = (q.uv - 0.5) * vec2f(1.9, 1.0);
  var soft = min(fine, 0.05);
  if (q.layer == 1u) {
    let right = q.uv.x > 0.5;
    p = (vec2f(fract(q.uv.x * 2.0), q.uv.y) - 0.5) * vec2f(0.96, 1.0);
    soft = min(fine, 0.06);
    c = side_content(p, right, soft);
  } else { c = main_content(p, soft); }
  return vec4f(c * 0.8, 1.0);
}

/// The middle of the cluster without its words.
fn main_content(p: vec2f, soft: f32) -> vec3f {
  let mode = clamp(u32(frame.drive_mode), 0u, 2u);
  let mode_color = array<vec3f, 3>(SCREEN_WHITE, SCREEN_ORANGE, SCREEN_RED)[mode];
  let q = p - vec2f(0.0, -0.604);
  let r = length(q);
  // Turn along the scale: 0 at "0", 1 at "10".
  let turn = atan2(q.x, q.y) / 2.129 + 0.5;
  let scale = turn * 10.0;
  let on_scale = turn > -0.012 && turn < 1.012;
  let hot = turn > 0.85;

  // Slate light outside the arc, darkness inside it, the floor below.
  var c = vec3f(0.0006, 0.0009, 0.0014);
  if (r > 1.085) { c = vec3f(0.020, 0.037, 0.066) * (0.20 + 0.80 * smoothstep(0.50, -0.05, p.y)); }
  if (r < 0.93 || p.y < -0.12) { c += screen_floor(p, 0.0, soft); }

  // Selector strip behind the gear.
  let strip = smoothstep(0.62, 0.30, abs(p.x));
  if (within(p.y, 0.0, 0.13) && r < 0.90) {
    let t = (p.y - 0.015) / 0.099;
    c += (vec3f(0.030, 0.050, 0.078) * step(0.0, t) * step(t, 1.0) * (0.25 + 0.75 * t) + SCREEN_LINE * (stroke(abs(p.y - 0.015), 0.0016, soft) + stroke(abs(p.y - 0.114), 0.0016, soft))) * strip;
  }

  // Rev counter: twenty dark cells between two yellow lines, lit up to the engine speed.
  if (on_scale && r > 0.90 && r < 1.12) {
    let lit = turn < frame.rpm / 10000.0;
    let cell = fract(turn * 20.0);
    let gap = min(cell, 1.0 - cell) * 0.1065 * r;
    let depth = saturate1((r - 0.966) / 0.110);
    let face = area(max(0.966 - r, r - 1.074), soft) * area(0.0035 - gap, soft);
    let rim = stroke(abs(gap - 0.0045), 0.0016, soft) * (0.35 + 0.65 * depth) + stroke(abs(r - 1.072), 0.0018, soft);
    var tone = vec3f(0.004, 0.009, 0.017) + vec3f(0.030, 0.062, 0.105) * depth * depth + SCREEN_LINE * 1.5 * rim;
    if (lit) { tone = mix(vec3f(0.16, 0.30, 0.46), SCREEN_WHITE, depth); }
    if (hot) { tone = mix(vec3f(0.22, 0.003, 0.006), vec3f(0.80, 0.020, 0.030), depth) * select(1.0, 1.4, lit); }
    c = mix(c, tone, face);
    // Needle with its glow trailing behind.
    let behind = frame.rpm / 10000.0 - turn;
    if (r > 0.955 && r < 1.09) {
      c += SCREEN_WHITE * 0.55 * smoothstep(0.045, 0.0, behind) * step(0.0, behind) * face;
      c = mix(c, vec3f(1.1, 0.06, 0.06), stroke(abs(behind) * 2.129 * r, 0.0042, soft));
    }
    c = mix(c, SCREEN_YELLOW, stroke(abs(r - 1.090), 0.0062, soft));
  }
  if (turn > -0.05 && turn < 1.05 && r > 0.80 && r < 0.97) {
    // The inner line steps outwards round every figure.
    let k = clamp(round(scale), 0.0, 10.0);
    let step_out = saturate1((0.31 - abs(scale - k)) / 0.09);
    let line = abs(r - mix(0.926, 0.957, step_out)) * mix(0.72, 1.0, step(abs(step_out - 0.5), 0.499) * -1.0 + 1.0);
    if (on_scale) { c = mix(c, select(SCREEN_YELLOW, SCREEN_RED, hot), stroke(line, 0.0036, soft)); }
    c += SCREEN_WHITE * 0.5 * stroke(abs(r - 0.914), 0.0022, soft) * (1.0 - step(0.001, step_out)) * select(1.0, 0.25, hot) * f32(on_scale);
  }

  // Gear: a tall outlined letter on black.
  if (within(p.x, -0.26, 0.28) && within(p.y, -0.16, 0.27)) {
    let gear = i32(round(frame.gear));
    var letters = T_N;
    if (gear < 0) { letters = T_R; }
    let code = select(letters.x & 0xffu, u32(clamp(gear, 0, 9)) + 1u, gear > 0);
    let at = p - vec2f(-0.110, -0.088);
    let d = character(vec2f(at.x - 0.22 * at.y, at.y) / 0.0275 + vec2f(0.0, 3.0), code) * 0.0275;
    let shape = max(d - 0.026, abs(at.y - 0.1375) - 0.150);
    c = mix(c, vec3f(0.0004), area(shape - 0.010, soft));
    c = mix(c, mode_color, stroke(abs(shape), 0.0056, soft));
  }
  if (frame.heat >= 2.0 && p.x < -0.55 && within(p.y, -0.13, -0.03)) {
    // Water: a thermometer in its waves, blue while it is cold, red when it is hot. Where the photographs have such lamps.
    let g = p - vec2f(-0.605, -0.078);
    let glass = min(segment(g, vec2f(0.0, 0.030), vec2f(0.0, -0.008)) - 0.0050, length(g - vec2f(0.0, -0.010)) - 0.0105);
    let ticks = segment(vec2f(g.x, abs(g.y - 0.017)), vec2f(0.004, 0.007), vec2f(0.016, 0.007)) - 0.0028;
    let waves = max(abs(g.y + 0.029 - 0.003 * sin(g.x * 200.0)) - 0.0028, abs(g.x) - 0.031);
    c = mix(c, select(SCREEN_RED, SCREEN_BLUE, frame.heat < 4.0), area(min(glass, min(ticks, waves)), soft));
  }
  if (p.y > -0.12) { return c; }

  if (p.x < -0.42) {
    // Longitudinal and lateral acceleration, a cross seen from behind.
    let s = p - vec2f(-0.670, -0.300);
    let rows = area(max(abs(s.x) - (0.038 - 0.50 * s.y), max(s.y - 0.055, -0.112 - s.y)), soft) * mix(0.62, smoothstep(0.18, 0.34, abs(fract(s.y * 52.0) - 0.5) * 2.0 + 0.2), 0.7 * smoothstep(0.012, 0.004, soft));
    let far = abs(s.x) - 0.6 * s.y;
    let wings = area(max(abs(s.y) - 0.017, max(0.050 - far, far - 0.170)), soft) * mix(0.62, step(0.30, fract(far * 48.0)), 0.7 * smoothstep(0.012, 0.004, soft));
    c = mix(c, SCREEN_WHITE * 0.85, max(rows, wings));
    c = mix(c, vec3f(0.01, 0.02, 0.03), stroke(abs(max(abs(s.x) - 0.040, abs(s.y) - 0.011)), 0.0028, soft));
  } else if (p.x < 0.42) {
    // Load on the two axles, the wing system and the car.
    let a = vec2f(min(abs(p.x + 0.284), abs(p.x - 0.306)), p.y + 0.205);
    let shaft = max(a.x - 0.0095, abs(a.y) - 0.040);
    let tip = max(a.x + (-0.040 - a.y) * 0.8 - 0.016, max(a.y + 0.040, -0.062 - a.y));
    c += vec3f(0.22, 0.42, 0.68) * (area(shaft, soft) * (0.35 + 0.65 * step(0.35, fract(a.y * 95.0))) + area(tip, soft));
    let drag = vec2f(p.x - 0.040 - 0.5 * (p.y + 0.438), p.y + 0.427);
    c += vec3f(0.22, 0.42, 0.68) * area(max(abs(drag.y) - 0.009, max(-drag.x, drag.x - 0.066)), soft) * step(0.35, fract(drag.x * 60.0));
    let x = (p.x - 0.045) / 0.44;
    let car = vec2f(x, (p.y + 0.395) / 0.44);
    if (abs(x) < 0.54 && within(car.y, -0.02, 0.27)) {
      let blur = soft / 0.44;
      c *= 1.0 - 0.8 * area(length((car - vec2f(0.0, 0.015)) * vec2f(1.0, 9.0)) - 0.50, 0.05);
      let paint = mix(vec3f(0.18, 0.30, 0.44), vec3f(0.72, 0.84, 0.94), smoothstep(0.03, 0.17, car.y)) * (1.0 - 0.35 * smoothstep(0.0, 0.012, abs(car.y - 0.118 - 0.05 * car.x)) * step(car.y, 0.118 + 0.05 * car.x));
      c = drawing(c, car, 0u, 3u, paint, blur);
      c = mix(c, vec3f(0.55, 0.68, 0.80), stroke(segment(car, vec2f(0.385, 0.212), vec2f(0.500, 0.232)), 0.007, blur) + stroke(segment(car, vec2f(0.430, 0.176), vec2f(0.440, 0.215)), 0.005, blur));
      let hub = car - vec2f(select(-0.277, 0.275, x > 0.0), 0.068);
      let rim = length(hub);
      let spokes = abs(fract(atan2(hub.y, hub.x) / (2.0 * PI) * 5.0) - 0.5);
      c = mix(c, vec3f(0.006, 0.010, 0.016), area(rim - 0.076, blur));
      c = mix(c, vec3f(0.42, 0.56, 0.70), max(stroke(abs(rim - 0.054), 0.005, blur), area(rim - 0.052, blur) * smoothstep(0.30, 0.42, spokes) * 0.8));
    }
    if (frame.heat >= 6.0) {
      // The car's own way to warn: a flat box over the drawing, with a red rim ("Parkbremse anziehen!" in a photograph). Higher than there: from the seat the hub of our wheel hides what lies
      // lower, and its edge would keep a trace of the words.
      let b = vec2f(abs(p.x), abs(p.y + 0.336));
      let edge = max(b.y - 0.070, (b.x - 0.237 + 1.25 * b.y) * 0.62);
      c = mix(c, vec3f(0.0015), area(edge, soft));
      c = mix(c, SCREEN_RED, stroke(abs(edge), 0.0045, soft));
    }
  }
  return c;
}

/// Side screens: temperatures and pressures on the left, range and the car from above on the right.
fn side_content(p: vec2f, right: bool, soft: f32) -> vec3f {
  var c = vec3f(0.0006, 0.0009, 0.0012) + screen_floor(p, 0.35, soft) * vec3f(0.75, 1.10, 1.02);
  if (right) {
    // Pump, range.
    let g = p - vec2f(-0.385, 0.325);
    let pump = min(max(abs(g.x) - 0.024, abs(g.y) - 0.038), min(segment(g, vec2f(0.028, 0.022), vec2f(0.046, 0.008)), segment(g, vec2f(0.046, 0.008), vec2f(0.044, -0.030))) - 0.005);
    c += SCREEN_WHITE * area(pump, soft) * (1.0 - area(max(abs(g.x) - 0.014, abs(g.y - 0.018) - 0.010), soft));
    let q = vec2f(abs(p.x + 0.075), p.y + 0.130) / 0.60;
    if (q.x > 0.25 || abs(q.y) > 0.53) { return c; }
    let blur = soft / 0.60;
    c = drawing(c, q, 3u, 8u, vec3f(0.72, 0.75, 0.76) * (1.0 - 0.55 * smoothstep(0.10, 0.22, q.x)), blur);
    let slat = vec2f(q.x, q.y + 0.055 * clamp(round((-0.215 - q.y) / 0.055), -1.0, 1.0) + 0.215);
    c = mix(c, vec3f(0.10, 0.12, 0.14), stroke(segment(slat, vec2f(0.052, -0.018), vec2f(0.110, 0.030)), 0.006, blur) + stroke(segment(q, vec2f(0.045, 0.300), vec2f(0.110, 0.440)), 0.004, blur));
    c = mix(c, vec3f(0.60, 0.63, 0.64), stroke(segment(q, vec2f(0.190, 0.170), vec2f(0.228, 0.150)), 0.010, blur));
    return c;
  }
  if (p.y > 0.13) { return c; }
  // Oil temperature and oil pressure: an oil can over each, the first with a thermometer.
  for (var k = 0; k < 2; k++) {
    let g = p - vec2f(select(-0.215, -0.010, k == 1), 0.060);
    let can = min(max(abs(g.x) - 0.034, abs(g.y) - 0.013), min(segment(g, vec2f(0.034, -0.004), vec2f(0.062, 0.016)), segment(g, vec2f(-0.034, 0.008), vec2f(-0.056, 0.016))) - 0.004);
    c += SCREEN_WHITE * area(min(can, select(9.0, max(abs(g.x) - 0.005, abs(g.y - 0.030) - 0.024), k == 0)), soft);
    let t = (p.y + 0.42) / 0.42;
    let left = mix(select(0.000, 0.215, k == 1), select(-0.264, -0.100, k == 1), t);
    let right_side = mix(select(0.130, 0.335, k == 1), select(-0.157, 0.080, k == 1), t);
    if (t < -0.02 || t > 1.02) { continue; }
    // The pressure follows the pump up to the relief valve.
    let level = select(frame.heat - 2.0 * floor(frame.heat * 0.5), mix(0.0, 0.24, smoothstep(0.0, 700.0, frame.rpm)) + 0.38 * smoothstep(700.0, 4200.0, frame.rpm), k == 1);
    var tone = select(vec3f(0.07, 0.10, 0.13), SCREEN_WHITE * 0.85, t < level);
    if (t > 0.80) { tone = SCREEN_RED; }
    let bar = area(max(left + 0.018 - p.x, p.x - right_side + 0.018), soft);
    c = mix(c, tone, bar * mix(0.65, step(0.36, fract(t * 15.0)), smoothstep(0.03, 0.012, soft)));
    c = mix(c, SCREEN_RED * 1.2, area(max(left - p.x, p.x - right_side - 0.02), soft) * stroke(abs(t - level) * 0.42, 0.008, soft));
    c = mix(c, SCREEN_WHITE, max(stroke(abs(p.x - left), 0.0042, soft), stroke(abs(p.x - right_side), 0.0042, soft)));
  }
  return c;
}

/// Centre screen: the navigation menu, blue on black, between four silver-blue soft keys.
fn center_content(p: vec2f, soft: f32) -> vec3f {
  let a = abs(p);
  var c = vec3f(0.0006, 0.0008, 0.0016);

  // Soft keys: their inner edges are the ends of one oval.
  let bulge = 0.780 - 0.175 * square(min(a.y, 0.275) / 0.275) + 0.85 * max(a.y - 0.305, 0.0);
  let key = max(bulge - a.x, max(a.y - 0.385, 0.007 - a.y));
  if (key < soft) {
    let shine = saturate1(0.55 + p.y * select(1.3, -1.3, p.y < 0.0) - 0.8 * (a.x - 0.66));
    var tone = mix(vec3f(0.022, 0.040, 0.085), vec3f(0.130, 0.195, 0.340), shine * shine);
    tone = mix(tone, vec3f(0.30, 0.41, 0.62), stroke(abs(key + 0.012), 0.009, soft));
    tone = mix(tone, vec3f(0.012, 0.022, 0.050), stroke(abs(key + 0.030), 0.0045, soft));
    let mark = max(abs(a.x - 0.790) - 0.050 + (0.345 - a.y) * 0.8, abs(a.y - 0.338) - 0.016);
    tone = mix(tone, vec3f(0.035, 0.060, 0.120), area(mark, soft));
    c = mix(c, tone, area(key, soft));
  }
  // Frame line between the keys.
  let bend = min(segment(vec2f(a.x, a.y), vec2f(0.0, 0.382), vec2f(0.485, 0.382)), segment(a, vec2f(0.485, 0.382), vec2f(0.612, 0.325)));
  c += vec3f(0.10, 0.34, 0.68) * stroke(bend, 0.0030, soft);

  if (p.y > 0.36) {
    c += SCREEN_CYAN * stroke(abs(max(abs(p.x - 0.256) - 0.080, abs(p.y - 0.442) - 0.036)), 0.0028, soft);
    return c;
  }
  if (p.y < -0.32) {
    // Temperature and time in a box on the frame line, Bluetooth beside them.
    let box = max(abs(p.x) - 0.272, abs(p.y + 0.382) - 0.042);
    c = mix(c, vec3f(0.0015), area(box, soft));
    c = mix(c, vec3f(0.10, 0.34, 0.68), stroke(abs(box), 0.0030, soft) + stroke(abs(p.x - 0.010), 0.0026, soft) * step(box, 0.0));
    c = mix(c, vec3f(0.06, 0.32, 0.74), area(max(box, 0.208 - p.x), soft));
    let b = p - vec2f(0.240, -0.382);
    let rune = min(segment(b, vec2f(0.0, -0.028), vec2f(0.0, 0.028)), min(min(segment(b, vec2f(0.0, 0.028), vec2f(0.013, 0.014)), segment(b, vec2f(0.013, 0.014), vec2f(-0.013, -0.014))),
      min(segment(b, vec2f(0.0, -0.028), vec2f(0.013, -0.014)), segment(b, vec2f(0.013, -0.014), vec2f(-0.013, 0.014)))));
    c = mix(c, vec3f(0.002, 0.008, 0.02), stroke(rune, 0.0026, soft));
    c += SCREEN_CYAN * area(max(abs(p.x + 0.500) - 0.026 + max(-0.326 - p.y, 0.0) * 1.2, abs(p.y + 0.338) - 0.012), soft);
    return c;
  }
  // Four fields, the first one chosen, and their names.
  let row = clamp(round((0.262 - p.y) / 0.102), 0.0, 3.0);
  let y = p.y - 0.262 + 0.102 * row;
  let field = max(max(0.040 - p.x + max(abs(y) - 0.018, 0.0) * 1.1, p.x - bulge + 0.012), abs(y) - 0.041);
  if (field < soft) {
    let chosen = row < 0.5;
    let light = saturate1(0.5 + y * 12.0);
    c = mix(c, select(mix(vec3f(0.006, 0.010, 0.026), vec3f(0.014, 0.024, 0.056), light), mix(vec3f(0.020, 0.160, 0.460), vec3f(0.070, 0.330, 0.740), light), chosen), area(field, soft));
    c += select(vec3f(0.050, 0.080, 0.150), vec3f(0.16, 0.42, 0.78), chosen) * stroke(abs(field), 0.0022, soft);
  }
  c += SCREEN_CYAN * (stroke(segment(p, vec2f(-0.640, 0.262), vec2f(-0.555, 0.262)), 0.0030, soft)
    + area(max(abs(p.y - 0.262) - (p.x + 0.560) * 0.9, p.x + 0.536), soft));
  let t = p - vec2f(0.420, -0.250);
  c += SCREEN_CYAN * stroke(min(segment(t, vec2f(-0.022, -0.034), vec2f(-0.022, 0.034)), min(segment(t, vec2f(-0.022, 0.034), vec2f(0.030, 0.0)), segment(t, vec2f(-0.022, -0.034), vec2f(0.030, 0.0)))), 0.0040, soft);
  return c;
}
