// Runs whenever paint or floor changes: tabulates `define_material` and the fixed light quadrature
// that the rasterizer uses for wide lobes.
@group(1) @binding(0) var<storage, read_write> materials_out: array<MaterialBase>;
@group(1) @binding(1) var<storage, read_write> points_out: array<LightPoint>;

/// Runs in every frame while another paint comes. In a front the flakes of the old paint sink into deep wet lacquer, then
/// those of the new one rise and settle, for a moment brighter than they will be. Only numbers are mixed: at every point
/// lies one paint, lit as ever, and what the lacquer mirrors does not move.
@compute @workgroup_size(64)
fn setup_paints(@builtin(global_invocation_id) id: vec3u) {
  var m = paint(frame.paint & 63u);
  for (var k = 0u; k < PAINT_FRONTS; k++) {
    let next = (frame.paint >> (6u * (k + 1u))) & 63u;
    let x = front_over(k, f32(id.x) / f32(PAINT_ROWS - 1u) * PAINT_WAY);
    if (next == 0u || x <= 0.0) { continue; }
    let to = paint(next - 1u);
    let share = x * x * (3.0 - 2.0 * x);
    let wet = select(4.0 * x * (1.0 - x), 0.0, (frame.paint >> 24u) != 0u);
    m.diffuse = mix(m.diffuse, to.diffuse, share);
    m.absorb = mix(m.absorb, to.absorb, share);
    m.f0 = mix(m.f0, to.f0, share) * (1.0 - 0.75 * wet);
    m.flake = mix(m.flake, to.flake, share) * (1.0 - 0.85 * wet + 1.2 * x * x * wet);
    m.bump *= 1.0 - wet;
  }
  materials_out[arrayLength(&materials_out) - PAINT_ROWS + id.x] = m;
}

@compute @workgroup_size(1)
fn setup_tables() {
  for (var id = 0u; id < arrayLength(&materials_out) - PAINT_ROWS; id++) { materials_out[id] = define_material(id); }
  var n = 0u;
  for (var k = 0u; k < LIGHTS + WHEEL_LAMPS; k++) {
    var l = frame.lights[k];
    // The texture apart, softened by the distance of the samples: thin tubes would slip through between them.
    let texture = l;
    l.weave.w = 0.0;
    let grid = LIGHT_GRIDS[k];
    let cell = 1.0 / vec2f(grid);
    let area = 4.0 * l.half_u * l.half_v * cell.x * cell.y;
    for (var j = 0u; j < grid.y; j++) {
      for (var column = 0u; column < grid.x; column++) {
        // Some lobes use every second point: the outer pair of one row, the middle pair of the next. Both sides
        // of a light then weigh the same and the two halves of the car match.
        let i = select(column, column ^ (column >> 1u) ^ (j & 1u), grid.y > 1u);
        // Mean radiance of the cell, placed at its centre of brightness.
        var sum = vec3f(0.0);
        var center = vec3f(0.0);
        for (var s = 0u; s < 256u; s++) {
          let q = (vec2f(f32(i), f32(j)) + (vec2f(f32(s & 15u), f32(s >> 4u)) + 0.5) / 16.0) * cell * 2.0 - 1.0;
          let radiance = light_profile(l, q, vec2f(0.0)) * woven(texture, q, cell / 8.0);
          sum += radiance;
          center += vec3f(q, 1.0) * luminance(radiance);
        }
        let q = center.xy / max(center.z, 1e-9);
        let position = l.center + l.axis_u * q.x * l.half_u + l.axis_v * q.y * l.half_v;
        points_out[n] = LightPoint(position, k, sum / 256.0 * area, 0.0);
        n++;
      }
    }
  }
}
