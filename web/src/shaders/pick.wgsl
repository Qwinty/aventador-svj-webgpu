// Rays through points of the picture: the cursor, or what a lens may be focused on.
struct Picked { position: vec3f, distance: f32, part: u32, material: u32, found: u32 }
/// From 0 to 1, from the top left corner; z: 1 looks through glass at what is behind it.
@group(1) @binding(0) var<storage, read> points: array<vec4f>;
@group(1) @binding(1) var<storage, read_write> picked: array<Picked>;

@compute @workgroup_size(1)
fn pick_surface(@builtin(workgroup_id) id: vec3u) {
  let point = points[id.x];
  let d = camera_ray(point.xy * frame.resolution);
  let floor_t = select(INFINITY, -frame.eye.y / d.y, d.y < -1e-6);
  picked[id.x].found = 0u;
  // The cursor goes through casings of glass to what they show.
  skip_casings();
  through_glass = point.z > 0.0;
  let hit = trace(frame.eye, d, 100.0, false);
  if (hit.triangle == MISS || hit.t > floor_t) { return; }
  let surface = vertices[indices[hit.triangle * 3u]].material_part;
  picked[id.x] = Picked(frame.eye + d * hit.t, hit.t, surface >> 16u, surface & 0xffffu, 1u);
}
