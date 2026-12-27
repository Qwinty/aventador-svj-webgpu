/// Takes the floor to pure black before the frame runs out of car. The epoxy lets go later: what it mirrors of the car
/// lies further out than the car's own light on a matte floor.
fn floor_fade(p: vec3f) -> f32 {
  let r = length(p.xz * vec2f(1.0, 0.86));
  let ends = select(vec2f(2.4, 8.2), vec2f(2.8, 10.5), frame.floor_kind == 0u);
  return square(1.0 - smoothstep(ends.x, ends.y, r));
}
