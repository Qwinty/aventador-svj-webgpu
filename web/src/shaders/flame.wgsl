// An exhaust flame: a row of torn lumps from inside the pipe outwards, blue where the gas leaves it, orange where it
// meets the air. Same module and layer as vapour.wgsl; it only adds light. Drawn once in the air, once in the floor.
struct Burning { level: f32, gone: f32, reach: f32, seed: f32 }
@group(1) @binding(5) var<uniform> burning: array<Burning, 2>;

const LUMPS = 11u;
/// Inside the lip, where the flame is rooted.
const FLAME_ROOT = vec3f(0.285, 0.620, -2.236);

struct FlameVertex {
  @builtin(position) position: vec4f,
  @location(0) q: vec2f,
  /// Way along the flame 0..1, level, seed, share the floor mirrors.
  @location(1) @interpolate(flat) look: vec4f,
  /// Distance along the view axis, radius.
  @location(2) @interpolate(flat) place: vec2f,
}

@vertex
fn flame_vertex(@builtin(vertex_index) corner: u32, @builtin(instance_index) instance: u32) -> FlameVertex {
  let mirrored = (instance & 1u) == 1u;
  let pipe = (instance >> 1u) & 1u;
  let lump = instance >> 2u;
  let b = burning[pipe];
  var out: FlameVertex;
  out.position = vec4f(0.0, 0.0, 0.0, 1.0);
  if (b.level <= 0.0) { return out; }
  let s = (f32(lump) + 0.5) / f32(LUMPS);
  // Two noises that differ from lump to lump, from flame to flame, and move on while it burns.
  let wild = vec2f(sin(b.seed * 91.0 + f32(lump) * 2.7 + b.gone * 5.0), sin(b.seed * 53.0 + f32(lump) * 3.9 - b.gone * 6.0));
  // It shoots out and then lets go of the pipe.
  let way = (s * (0.55 + 0.45 * smoothstep(0.0, 0.25, b.gone)) + 0.22 * b.gone * b.gone) * (b.reach + 0.035);
  var p = FLAME_ROOT * vec3f(select(1.0, -1.0, pipe == 1u), 1.0, 1.0);
  p += vec3f(wild * (0.004 + 0.016 * s) + vec2f(0.0, 0.020 * s * s), -way);
  let radius = (0.014 + 0.029 * sin(PI * sqrt(s) * 0.86)) * (0.85 + 0.3 * wild.x * s) * (0.6 + 0.4 * b.level);
  let flip = select(vec3f(1.0), vec3f(1.0, -1.0, 1.0), mirrored);
  let center = p * flip;
  let d = normalize(center - frame.eye);
  let right = normalize(cross(d, vec3f(0.0, 1.0, 0.0)));
  out.q = (vec2f(f32(corner & 1u), f32((corner >> 1u) & 1u)) * 2.0 - 1.0) * EDGE;
  out.position = frame.view_projection * vec4f(center + (right * out.q.x + cross(right, d) * out.q.y) * radius, 1.0);
  var share = 0.0;
  if (mirrored) {
    share = mirror_share(d);
    if (share <= 0.0) { out.position = vec4f(0.0, 0.0, 0.0, 1.0); }
  }
  out.look = vec4f(s, b.level, fract(b.seed * 7.0 + f32(lump) * 0.381), share);
  out.place = vec2f(dot(center - frame.eye, frame.forward), radius);
  return out;
}

@fragment
fn flame_lit(in: FlameVertex) -> @location(0) vec4f {
  let r2 = dot(in.q, in.q);
  if (r2 >= EDGE * EDGE) { discard; }
  let shows = uncovered(in.position.xy, in.place.x, in.place.y, in.look.w > 0.0);
  if (shows <= 0.0) { discard; }
  let s = in.look.x;
  let at = in.q * 0.16 + in.look.zz * vec2f(3.1, 5.7);
  let torn = textureSampleLevel(clouds, repeat, at, 0.0).x * 0.6 + textureSampleLevel(clouds, repeat, at * 2.1, 0.0).w * 0.4;
  let body = exp(-1.5 * r2) - exp(-1.5 * EDGE * EDGE);
  let dense = body * smoothstep(0.32 + 0.22 * s, 0.85, torn + 0.30 * body);
  // Clean burning at the root is blue and thin; soot at the outside glows orange, whiter where it is thick.
  let blue = vec3f(0.10, 0.28, 1.0) * 1.1;
  let orange = mix(vec3f(1.0, 0.26, 0.035), vec3f(1.0, 0.56, 0.20), dense) * 3.4;
  let color = mix(blue, orange, smoothstep(0.16, 0.55, s + 0.25 * (torn - 0.5)));
  return vec4f(color * (dense * in.look.y * shows * select(1.0, in.look.w, in.look.w > 0.0)), 0.0);
}
