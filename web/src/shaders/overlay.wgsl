// Drawn over either renderer's image: the outline mask of hovered parts, airflow ribbons, and picking.

/// Without this frame's shift: the overlay is drawn after the frames are blended.
fn steady(clip: vec4f) -> vec4f { return clip - vec4f(frame.jitter * vec2f(2.0, -2.0) / frame.resolution * clip.w, 0.0, 0.0); }

/// The arm of a door's hinge, in the rest pose: it reaches from behind the front edge of the skin into the car. It is no
/// part of the outline, which shows through the body.
fn is_hinge_arm(v: Vertex) -> bool {
  let part = v.material_part >> 16u;
  if (part != PART_DOOR_L && part != PART_DOOR_R) { return false; }
  let behind_skin = v.z > 0.8 && v.y > 0.5 && v.y < 0.64 && abs(v.x) < 0.93 && (v.material_part & 0xffffu) != MAT_BODY_PAINT;
  return behind_skin || v.z > 0.957;
}
struct Mask { @builtin(position) clip: vec4f, @location(0) hidden: f32 }

@vertex
fn mask_vertex(@builtin(vertex_index) i: u32) -> Mask {
  let v = vertices[i];
  return Mask(steady(frame.view_projection * (pose[v.material_part >> 16u] * vec4f(v.x, v.y, v.z, 1.0))), select(0.0, 1.0, is_hinge_arm(v)));
}
@fragment
fn mask_fragment(in: Mask) -> @location(0) vec4f {
  if (in.hidden > 0.5) { discard; }
  return vec4f(1.0);
}

// ---------------------------------------------------------------- airflow

const RIBBON_STEPS = 72u;
const KNOTS = 9;
const PATHS = 4u;
/// Streamlines on the left half of the car (x is the distance from the centre plane).
/// 0 over nose, roof and wing; 1 through the front flaps and under the floor to the diffuser;
/// 2 along the flank into the side intake; 3 dorsal scoop, pylon, slots under the wing.
const STREAMLINES = array<array<vec3f, KNOTS>, PATHS>(
  array<vec3f, KNOTS>(vec3f(0.95, 0.50, 3.60), vec3f(0.92, 0.50, 2.70), vec3f(0.90, 0.66, 2.00), vec3f(0.84, 0.90, 1.20), vec3f(0.78, 1.17, 0.35),
    vec3f(0.76, 1.20, -0.50), vec3f(0.82, 1.17, -1.50), vec3f(0.90, 1.36, -2.35), vec3f(0.92, 1.46, -3.50)),
  array<vec3f, KNOTS>(vec3f(0.95, 0.40, 3.50), vec3f(0.95, 0.38, 2.60), vec3f(0.92, 0.29, 2.25), vec3f(0.85, 0.13, 1.85), vec3f(0.70, 0.07, 0.80),
    vec3f(0.68, 0.07, -0.90), vec3f(0.80, 0.13, -1.75), vec3f(0.92, 0.34, -2.50), vec3f(1.00, 0.62, -3.50)),
  array<vec3f, KNOTS>(vec3f(1.00, 0.55, 3.40), vec3f(1.04, 0.55, 2.50), vec3f(1.10, 0.62, 1.90), vec3f(1.13, 0.70, 1.30), vec3f(1.12, 0.62, 0.60),
    vec3f(1.10, 0.62, 0.10), vec3f(1.05, 0.68, -0.35), vec3f(0.93, 0.76, -0.75), vec3f(0.74, 0.80, -1.10)),
  array<vec3f, KNOTS>(vec3f(0.50, 1.22, 0.50), vec3f(0.52, 1.22, -0.20), vec3f(0.56, 1.17, -0.80), vec3f(0.62, 1.10, -1.40), vec3f(0.70, 1.04, -1.85),
    vec3f(0.76, 1.12, -2.10), vec3f(0.86, 1.23, -2.22), vec3f(0.98, 1.20, -2.45), vec3f(1.04, 1.12, -3.30)),
);
const LANES = array<vec4f, PATHS>(vec4f(0.18, 0.48, 0.78, 0.0), vec4f(0.35, 0.68, 0.0, 0.0), vec4f(0.98, 1.05, 0.0, 0.0), vec4f(0.55, 0.85, 0.0, 0.0));
const LANE_PATH = array<vec2u, 9>(vec2u(0, 0), vec2u(0, 1), vec2u(0, 2), vec2u(1, 0), vec2u(1, 1), vec2u(2, 0), vec2u(2, 1), vec2u(3, 0), vec2u(3, 1));

fn streamline(path: u32, u: f32) -> vec3f {
  let lines = STREAMLINES;
  let x = clamp(u, 0.0, 0.9999) * f32(KNOTS - 1);
  let k = i32(x);
  let t = x - f32(k);
  let a = lines[path][max(k - 1, 0)];
  let b = lines[path][k];
  let c = lines[path][k + 1];
  let d = lines[path][min(k + 2, KNOTS - 1)];
  return b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
}

struct Ribbon { @builtin(position) clip: vec4f, @location(0) p: vec3f, @location(1) uv: vec2f, @location(2) @interpolate(flat) seed: f32 }

@vertex
fn ribbon_vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) strand: u32) -> Ribbon {
  let lanes = LANES;
  let lane_path = LANE_PATH;
  let lane = lane_path[strand >> 1u];
  let scale = vec3f(lanes[lane.x][lane.y] * select(1.0, -1.0, (strand & 1u) == 1u), 1.0, 1.0);
  let u = f32(i >> 1u) / f32(RIBBON_STEPS);
  let p = streamline(lane.x, u) * scale;
  let along = streamline(lane.x, min(u + 0.01, 0.9999)) * scale - streamline(lane.x, max(u - 0.01, 0.0)) * scale;
  let to_eye = frame.eye - p;
  let side = normalize(cross(along, to_eye));
  let half_width = max(0.016, 1.3 * length(to_eye) * frame.pixel_angle);
  let edge = f32(i & 1u) * 2.0 - 1.0;
  let world = p + side * edge * half_width;
  return Ribbon(steady(frame.view_projection * vec4f(world, 1.0)), world, vec2f(u, edge), unit_float(hash_u(strand * 7919u + 13u)));
}

@fragment
fn ribbon_fragment(in: Ribbon) -> @location(0) vec4f {
  let to_eye = frame.eye - in.p;
  let distance = length(to_eye);
  skip_casings();
  let blocked = trace(in.p, to_eye / distance, distance, true).triangle != MISS;
  let shown = select(pass_through, vec3f(0.0), blocked);
  let pulse = fract(in.uv.x * 2.2 - frame.time * 0.55 + in.seed);
  let streak = smoothstep(0.0, 0.75, pulse) * smoothstep(1.0, 0.92, pulse);
  let ends = smoothstep(0.0, 0.10, in.uv.x) * smoothstep(1.0, 0.82, in.uv.x);
  let across = 1.0 - in.uv.y * in.uv.y;
  let alpha = across * across * ends * (0.16 + 0.60 * streak) * luminance(shown);
  return vec4f(mix(vec3f(0.36, 0.80, 0.86), vec3f(0.92, 1.0, 0.98), streak * across) * alpha, alpha);
}
