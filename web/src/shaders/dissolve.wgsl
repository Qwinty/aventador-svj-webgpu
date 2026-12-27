// The body on its way off the car: how much of a part is still there. See departure.ts.
// Each of the four samples of a pixel has a seat: a car without the parts that are farthest on their way, without some more of
// them, and so on to the one with nothing but what stays. Every part takes whole seats, and a picture is the four of them mixed
// in the shares they have in this frame (`frame.seats`). So a part fades by exact numbers: no pattern, nothing to smooth.

/// The seats that show a part, one bit each.
fn seats_of(part: u32) -> u32 { return roles[PART_COUNT + part]; }
/// How much of it is there.
fn presence_of(part: u32) -> f32 {
  let seats = vec4u(seats_of(part)) >> vec4u(0u, 1u, 2u, 3u);
  return dot(frame.seats, vec4f(seats & vec4u(1u)));
}
/// The seat of the first sample, the same for 2x2 pixels. A half-resolution texel (shadows, mirror rays) looks at the last sample only:
/// of any few texels side by side each seat gets some, and more the more it counts, or their blur would find nothing to average. It
/// stays with its texel, for that remembers its shadow.
fn first_seat(pixel: vec2u) -> u32 {
  let number = fract(dot(vec2f(pixel >> vec2u(1u)), vec2f(0.7548777, 0.5698403)));
  let s = frame.seats * 0.3 + 0.175;
  return (1u + u32(number >= s.x) + u32(number >= s.x + s.y) + u32(number >= s.x + s.y + s.z)) & 3u;
}
/// What a sample counts; a quarter each while nothing is half there.
fn weight_at(pixel: vec2u, k: u32) -> f32 { return frame.seats[(k + first_seat(pixel)) & 3u]; }
