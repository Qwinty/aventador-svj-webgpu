// Where the bulbs hang: the outermost corner of the body in every slice along splitter, sills and wing. And how far the tread of a front
// and a rear tyre reaches in every slice across it, for the studs. Read from the car that is on the card, so that they fit it whatever its
// shape becomes.

const LINES = 6u;
const SLICES = 192u;
/// Upper half: how far out, lower half: how high, in steps of 1/16384 and 1/32768 metres.
@group(1) @binding(0) var<storage, read_write> farthest: array<atomic<u32>, LINES * SLICES>;
@group(1) @binding(1) var<uniform> span: vec4u;

/// The ranges stand in web/src/winter/places.ts once more.
fn place(v: vec3f, part: u32) {
  // The line, how far along it (0 .. 1), how far out and how high.
  var line = LINES;
  var along = 0.0;
  var out = -v.z;
  var y = v.y;
  if (part == PART_NOSE_SKIN && y > 0.06 && y < 0.20 && v.z > 1.70) { line = 0u; along = atan2(v.x, v.z - 1.45) / 4.0 + 0.5; out = length(vec2f(v.x, v.z - 1.45)); }
  else if ((part == PART_FLANK_SKIN || part == PART_FLANK_SKIN + 1u) && y > 0.05 && y < 0.22) { line = select(2u, 1u, v.x > 0.0); along = (v.z + 1.0) * 0.5; out = abs(v.x); }
  else if (part == PART_REAR_WING_STATIC && y > 0.95) { line = 3u; along = (v.x + 1.0) * 0.5; }
  else if (part == PART_WHEEL_SPIN || part == PART_WHEEL_SPIN + 2u) {
    let hub = select(vec3f(0.84, 0.346, -1.35), vec3f(0.86, 0.322, 1.35), part == PART_WHEEL_SPIN);
    line = select(5u, 4u, part == PART_WHEEL_SPIN);
    along = (v.x - hub.x) * 2.5 + 0.5;
    out = length(v.yz - hub.yz);
    y = 1.0;
  }
  if (line == LINES || along < 0.0 || along >= 1.0 || out <= 0.0) { return; }
  atomicMax(&farthest[line * SLICES + u32(along * f32(SLICES))], (u32(out * 16384.0) << 16u) | u32(y * 32768.0));
}
@compute @workgroup_size(256)
fn scan(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x + span.x;
  if (i < span.y) { let v = vertices[i]; place(vec3f(v.x, v.y, v.z), v.material_part >> 16u); }
}
/// Corners of the small renderer: 16 bits for each of x, y, z in the box of small/box.ts, then material and part.
@group(1) @binding(2) var<storage, read> corners: array<vec2u>;
@compute @workgroup_size(256)
fn scan_small(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x + span.x;
  if (i >= span.y) { return; }
  let c = corners[i];
  place(vec3f(-1.3, -0.2, -2.6) + vec3f(f32(c.x & 0xffffu), f32(c.x >> 16u), f32(c.y & 0xffffu)) / 65535.0 * 5.24, c.y >> 23u);
}
