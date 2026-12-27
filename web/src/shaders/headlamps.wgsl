// The low beams: how the light is spread, what they do to the floor, to the air and to the inside of the lamp.
// The glow in the camera is in flare.wgsl. `frame.headlights` is 0 when they are off, and everything here then
// returns at once.

/// Middle of the left projector's front ring and where it points, rest pose; see body/lamp.rs.
const HEADLAMP = vec3f(0.7093, 0.5993, 1.9314);
const HEADLAMP_LOOK = vec3f(0.1200, 0.1600, 0.9798);
const HEADLAMP_RADIUS = 0.0325;
/// A little warmer than the Y lights beside it.
const HEADLAMP_COLOR = vec3f(1.04, 0.99, 0.90);
/// Intensity in the brightest direction, in the units of the studio lamps.
const HEADLAMP_POWER = 2200.0;
/// What the polish of the floor throws back to all sides, and more of it towards the mirror direction.
const FLOOR_HAZE = 0.0013;
/// Share of the light that a metre of studio air scatters.
const AIR = 0.000007;
/// Fewer show as stripes on the paint behind the beams.
const AIR_STEPS = 24.0;

fn headlamp_place(side: f32) -> vec3f { return (pose[PART_LAMP_STATIC] * vec4f(HEADLAMP * vec3f(side, 1.0, 1.0), 1.0)).xyz; }
/// The beam leans with the body.
fn headlamp_local(d: vec3f) -> vec3f { return (vec4f(d, 0.0) * pose[PART_LAMP_STATIC]).xyz; }

/// Low beam for driving on the right, 1 in the brightest direction. `d` leaves the lamp, in body axes.
fn low_beam(d: vec3f) -> f32 {
  if (d.z <= 0.01) { return 0.0; }
  let across = -d.x / d.z;
  let v = d.y / d.z;
  let stray = 0.010 * exp(-3.0 * (across * across + v * v));
  // Level on the side of oncoming traffic, 15° up towards the kerb until it is level again.
  let below = clamp(across * 0.268, 0.0, 0.030) - 0.010 - v;
  if (below < -0.008) { return stray; }
  let hot = exp(-square(across - 0.02) / 0.030 - square(below - 0.022) / 0.0022);
  let wide = exp(-across * across / 0.32 - below / 0.12) * (1.0 - smoothstep(0.24, 0.38, below));
  return smoothstep(-0.008, 0.012, below) * (0.72 * hot + 0.28 * wide) + stray;
}

/// Light the beams leave on the floor at `p`, towards `v`, when they burn at `level`; the picture in memory asks for
/// the change of a level, which may be negative.
fn headlamps_on_floor(p: vec3f, v: vec3f, diffuse: vec3f, level: f32) -> vec3f {
  if (level == 0.0 || p.z < 2.0) { return vec3f(0.0); }
  var sum = vec3f(0.0);
  for (var side = -1.0; side < 2.0; side += 2.0) {
    let to = p - headlamp_place(side);
    let d2 = dot(to, to);
    let i = to * inverseSqrt(d2);
    let glossy = max(dot(reflect(i, vec3f(0.0, 1.0, 0.0)), v), 0.0);
    let haze = FLOOR_HAZE * (0.6 + 2.6 * square(square(glossy)));
    sum += (diffuse / PI + haze) * (low_beam(headlamp_local(i)) * -i.y / d2);
  }
  return sum * HEADLAMP_COLOR * (HEADLAMP_POWER * level * floor_fade(p));
}

/// Light the air in the beams sends along the ray from `o` until `t_max`; `turn` 0..1 moves the points it is taken at.
fn beams_in_air(o: vec3f, d: vec3f, t_max: f32, turn: f32) -> vec3f {
  if (frame.headlights <= 0.0) { return vec3f(0.0); }
  // Only the stretch of the ray that runs above the floor and in the space before the lamps.
  var b = min(t_max, 24.0);
  if (d.y < -1e-5) { b = min(b, -o.y / d.y); }
  let lo = vec2f(-5.0, HEADLAMP.z);
  let hi = vec2f(5.0, 9.0);
  let inv = 1.0 / select(d.xz, vec2f(1e-6), abs(d.xz) < vec2f(1e-6));
  let t0 = (lo - o.xz) * inv;
  let t1 = (hi - o.xz) * inv;
  let near = min(t0, t1);
  let far = max(t0, t1);
  let a = max(max(near.x, near.y), 0.0);
  b = min(b, min(far.x, far.y));
  if (b <= a) { return vec3f(0.0); }
  var sum = 0.0;
  for (var side = -1.0; side < 2.0; side += 2.0) {
    let lamp = headlamp_place(side);
    // Equal steps of the angle seen from the lamp take the 1/d² out of the sum.
    let nearest = dot(lamp - o, d);
    let apart = max(length(lamp - o - d * nearest), 0.02);
    let start = atan((a - nearest) / apart);
    let end = atan((b - nearest) / apart);
    var lit = 0.0;
    for (var k = turn; k < AIR_STEPS; k += 1.0) {
      let p = o + d * (nearest + apart * tan(mix(start, end, k / AIR_STEPS)));
      let i = normalize(p - lamp);
      lit += low_beam(headlamp_local(i)) * (0.35 + 1.4 * square(max(-dot(i, d), 0.0))) * floor_fade(p);
    }
    sum += lit / AIR_STEPS * (end - start) / apart;
  }
  return HEADLAMP_COLOR * (sum * HEADLAMP_POWER * AIR * frame.headlights);
}

/// What a low beam burning at `level` adds to the inside of the headlamp: the projector's face, and with `spill` its
/// light on the housing around it, which the path tracer finds by itself. Of `s` it needs part and places only.
fn headlamp_face(s: Surface, reflects: vec3f, spill: bool, level: f32) -> vec3f {
  if (level == 0.0 || s.part != PART_LAMP_STATIC || s.rest.z < 1.5) { return vec3f(0.0); }
  let q = vec3f(abs(s.rest.x), s.rest.yz) - HEADLAMP;
  let along = dot(q, HEADLAMP_LOOK);
  let r = length(q - HEADLAMP_LOOK * along) / HEADLAMP_RADIUS;
  if (r < 1.0 && along < 0.004) {
    let beam = low_beam(headlamp_local(normalize(frame.eye - s.p)));
    // The lower half of the bowl feeds the beam; the blade of the cut-off keeps the upper one darker.
    let half = 1.0 - 0.45 * smoothstep(-0.004, 0.004, q.y);
    return HEADLAMP_COLOR * (level * half * (1.0 - 0.6 * r * r) * (5.0 + 60.0 * sqrt(beam)));
  }
  if (!spill || along < -0.004) { return vec3f(0.0); }
  return HEADLAMP_COLOR * reflects * (level * 6.0 * exp(-max(length(q) - HEADLAMP_RADIUS, 0.0) / 0.022));
}

/// How bright the headlamp's Y is at `s`, `d` metres from its middle line on the surface. A string of diodes lies deep
/// inside the milky plastic, so its light moves against the edges with the viewer; the plastic around it only glows.
/// `s.uv` holds the distances from the fork and, up to 4 mm, from the edge; below zero, how far down the side wall.
/// Only light above `GLARE_FROM` spreads in the camera, so the string's height sets the glow on the paint beside the
/// lamp: 0.1 more is about 2.5 % more glow. Photographs show an even, broad light, an engraved line 4 mm from the edge
/// and a duller, slightly green rim outside it.
fn guide_glow(s: Surface, d: f32) -> vec3f {
  let v = normalize(frame.eye - s.p);
  let deep = string_distance(on_headlamp(s.rest + refract(-v, s.n, 1.0 / 1.49) * GUIDE_DEPTH));
  // Fed at the fork: the arms fade a little towards their tips.
  let fed = mix(1.0, 0.72, saturate1(s.uv.x / 0.24));
  let string = 3.82 * exp(-square(square(deep / 0.0052)));
  // A face turned away from the viewer sends less, so the folds of foot and fork show.
  let turned = mix(0.45, 1.0, smoothstep(0.45, 0.90, dot(s.n, v)));
  let milk = (0.11 + 0.34 * exp(-square(d / 0.0085))) * turned;
  let fine = max(0.00045, 0.7 * s.footprint);
  let line = exp(-square((s.uv.y - 0.0036) / fine)) * min(0.00055 / fine, 1.0);
  let cut = 1.0 - 0.92 * line;
  let inside = smoothstep(0.0032, 0.0042, s.uv.y) * cut;
  // The rim outside the line carries little light; its rounded edge and the side wall a bit more.
  let wall = 0.10 * exp(-abs(s.uv.y) / select(0.0015, 0.0045, s.uv.y < 0.0)) * cut;
  return (vec3f(1.03, 1.0, 0.98) * string * smoothstep(0.0010, 0.0050, s.uv.y) * cut + mix(vec3f(0.11, 0.14, 0.12) * (1.0 - 0.7 * line), vec3f(0.96, 1.0, 0.98), inside) * milk + vec3f(0.80, 1.0, 0.90) * wall) * fed;
}
const GUIDE_DEPTH = 0.0045;
/// The string of diodes on the plane of the lens: tip, bend, two corners at the fork, foot; and the upright's top.
const STRING = array<vec2f, 6>(vec2f(0.1500, 0.1900), vec2f(0.1222, 0.0553), vec2f(0.0560, -0.0280), vec2f(0.0400, -0.0290), vec2f(0.0205, -0.1260), vec2f(-0.0176, 0.1002));
fn string_distance(p: vec2f) -> f32 {
  var near = 9.0;
  for (var k = 0u; k < 5u; k++) {
    near = min(near, segment3(vec3f(p, 0.0), vec3f(STRING[select(k, 3u, k == 4u)], 0.0), vec3f(STRING[k + 1u], 0.0)));
  }
  return near;
}

/// Clear moulded plastic of the headlamp's small cells, drawn on an opaque skin. In the ribbed head the ray bends: most
/// of them end in the dark socket, those that meet a side wall come out towards the studio. Cut edges light up.
/// `s.uv.x` is the distance from the rim of the head or from the next edge of the rod, `s.uv.y` is `CELL_MARK`, and on
/// the rod one more plus the way from the head. 2.2 more: gloss black, `s.uv.x` from its lit edge; 2.4: the projector's
/// lens; 3: a step beside the Y, `s.uv.x` away from it.
fn clear_cell(s: Surface) -> vec3f {
  // The steps beside the upright of the Y stand in its light.
  if (s.uv.y > CELL_MARK + 2.5) { return vec3f(0.88, 1.0, 0.94) * (0.03 + 0.40 * exp(-s.uv.x / 0.0100)); }
  let d = normalize(s.p - frame.eye);
  let wide = max(0.00040, s.footprint);
  // The edges shine in places, not as an outline.
  let edge = exp(-square(s.uv.x / wide)) * 0.00040 / wide * (0.62 + 0.55 * sin(dot(s.rest, vec3f(350.0, 540.0, 130.0))));
  let look = headlamp_local(refract(d, s.n, 1.0 / 1.58)) * vec3f(sign(s.rest.x), 1.0, 1.0);
  if (s.uv.y > CELL_MARK + 2.3) { return projector_lens(s, look); }
  if (s.uv.y > CELL_MARK + 2.1) {
    // Gloss black carrier: bevels that look up mirror the light overhead, flat faces a faint sheen that ends in a slant.
    let up = reflect(d, s.n).y;
    let slant = step(0.5, fract(dot(s.rest, vec3f(9.0, 21.0, 0.0))));
    return vec3f(0.86, 0.96, 1.08) * (0.003 + 0.007 * slant + 0.04 * smoothstep(0.42, 0.62, up) + 0.34 * edge);
  }
  let aside = look - HEADLAMP_LOOK * dot(look, HEADLAMP_LOOK);
  if (s.uv.y > CELL_MARK + 0.5) { return vec3f(0.94, 1.0, 1.05) * (0.009 + 0.55 * edge * (1.35 - 0.7 * (s.uv.y - CELL_MARK - 1.0))); }
  // No two cells sit at quite the same angle.
  let turn = 0.05 * sin(dot(s.rest, vec3f(310.0, 270.0, 0.0)));
  let bent = length(aside) + turn;
  let glint = exp(-square((bent - 0.52) / 0.055)) + 0.6 * exp(-square((bent - 0.20) / 0.035));
  // The rim is a dark band between the lit ribs and one fine line.
  let rim = smoothstep(0.0008, 0.0016, s.uv.x);
  return vec3f(0.94, 1.0, 1.05) * (0.005 + rim * (0.02 * smoothstep(0.15, 0.6, bent) + 0.42 * glint) + 0.26 * edge);
}

/// What one sees through the projector's lens along the refracted ray `look`, in the axes of the left lamp: a polished rim, the bowl under the blade of the
/// cut-off and that blade's edge. All of it lies `LENS_DEEP` behind the front ring, so it moves against the lens.
fn projector_lens(s: Surface, look: vec3f) -> vec3f {
  let q = vec3f(abs(s.rest.x), s.rest.yz) - HEADLAMP;
  let h = q + look * ((dot(q, HEADLAMP_LOOK) + LENS_DEEP) / max(-dot(look, HEADLAMP_LOOK), 0.2));
  let r = length(h - HEADLAMP_LOOK * dot(h, HEADLAMP_LOOK));
  let soft = 0.0004 + s.footprint;
  let rim = exp(-square((r - 0.0215) / 0.0011));
  let bowl = step(h.y, -0.002) * r / 0.021 * (0.6 + 0.4 * step(0.0125, r));
  let blade = exp(-square((h.y + 0.002) / soft)) * 0.0004 / soft;
  return vec3f(0.80, 0.95, 1.12) * (0.004 + 0.07 * rim + step(r, 0.0220) * (0.030 * bowl + 0.16 * blade));
}
const LENS_DEEP = 0.024;

/// Marks the cells in `uv.y`; other parts of the same material carry small coordinates there.
const CELL_MARK = 7.0;
