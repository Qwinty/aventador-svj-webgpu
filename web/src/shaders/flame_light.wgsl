// The flash of an exhaust flame on what stands around it. `frame.flames` holds the levels of both pipes and is 0
// in nearly every frame.
const FLAME_AT = vec3f(0.285, 0.620, -2.330);
const FLAME_POWER = vec3f(1.0, 0.46, 0.15) * 0.55;

/// The bumper keeps the flash from the wheels and all that lies before them: from here on forwards it is dark.
const FLAME_END = -1.75;

/// Whether a flash reaches as far forward as `z`.
fn flame_reaches(z: f32) -> bool { return frame.flames != 0u && z <= FLAME_END; }

/// Light arriving at `p` on a surface facing `n`, over pi; `n` of zero length asks for all of it.
fn flame_light(p: vec3f, n: vec3f) -> vec3f {
  if (!flame_reaches(p.z)) { return vec3f(0.0); }
  let levels = unpack2x16unorm(frame.flames);
  var sum = 0.0;
  for (var k = 0; k < 2; k++) {
    let to = FLAME_AT * vec3f(select(1.0, -1.0, k == 1), 1.0, 1.0) - p;
    let d2 = dot(to, to);
    // A flame is as long as a hand: seen from close by it stands around the corner too.
    let facing = select(saturate1(dot(n, to) * inverseSqrt(d2) * 0.75 + 0.25), 1.0, dot(n, n) < 0.5);
    sum += levels[k] * facing / (d2 + 0.004);
  }
  return FLAME_POWER * (sum / PI * (1.0 - smoothstep(FLAME_END - 0.3, FLAME_END, p.z)));
}
