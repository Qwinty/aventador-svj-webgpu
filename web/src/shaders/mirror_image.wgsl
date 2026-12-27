// The car as lacquer and satin metal mirror it, softened as far as a real pixel would see it soft. `trace_probes` looks
// along one ray per half-resolution texel: one sharp spot. The lobe around that ray meets a patch, which grows with the
// distance to what is mirrored; the texels around this one have looked at the rest of that patch.

/// How far away the open studio counts, metres.
const OPEN_FAR = 12.0;
const SOFT_LOOKS = 8;
/// Farthest look, in half-resolution texels.
const SOFT_REACH = 12.0;
/// From this size on, in texels, the patch hides single texels, and no pixel needs a ray of its own. A bent panel squeezes
/// it in one direction only.
const SOFT_SIZE = 0.35;
/// A panel bent so much that it shrinks the image this many times hides them as well: a pixel meets more than it can show.
const SQUEEZED = 2.0;
/// Added to the share of what the patch meets of the car where that is so.
const IS_SOFT = 2.0;

/// Whether the texel `p` had a probe ray in this frame.
fn probed(p: vec2i) -> bool { return (half_turn(vec2u(p)) & 1u) == 1u; }

/// How fast the normal turns from texel to texel along `axis`. Over several of them: stored normals are too coarse for one.
fn bend(p: vec2i, axis: vec2i, center: vec4f, n: vec3f, limit: vec2i) -> f32 {
  var turn = 0.0;
  for (var side = -3; side <= 3; side += 6) {
    let c = textureLoad(shadow, clamp(p + axis * side, vec2i(0), limit), 0);
    if (c.w > 0.0 && abs(c.w - center.w) < 0.05 * center.w) { turn = max(turn, length(decode_oct(c.yz) - n) / 3.0); }
  }
  return turn;
}

/// The tilt of the facet, in units of the roughness, that turns the mirrored ray by `turned`.
fn facet_of(turned: vec2f, tilt_axis: vec2f, slant: f32) -> vec2f {
  return vec2f(dot(turned, tilt_axis), dot(turned, vec2f(-tilt_axis.y, tilt_axis.x)) / slant);
}

/// Paint mirrors twice: its lacquer sharply, its flakes over a wide patch. One alpha says both, from -2 down, where nothing else
/// is: what the lacquer sees, as alpha says it below (31 steps where it is soft), and the share of the car in the patch of the
/// flakes in 50 steps. Whole numbers under 2048 keep their value in a half float.
fn both_mirrors(lacquer: f32, flakes: f32) -> f32 {
  let seen = select(lacquer + 1.0, 3.0 + round((lacquer - IS_SOFT) * 31.0), lacquer >= IS_SOFT);
  return -2.0 - (round(saturate1(flakes) * 50.0) * 35.0 + seen);
}
fn flakes_of(alpha: f32) -> f32 { return floor((-2.0 - alpha) / 35.0 + 0.01) / 50.0; }
fn lacquer_of(alpha: f32) -> f32 {
  let seen = round(-2.0 - alpha - 1750.0 * flakes_of(alpha));
  return select(seen - 1.0, IS_SOFT + (seen - 3.0) / 31.0, seen > 2.5);
}

/// Colour: mean over the patch. Alpha: the share of it that meets the car, plus `IS_SOFT`. Where the image is to stay sharp,
/// what the texel's own ray met, 1 or 0. Negative where nothing is known.
@compute @workgroup_size(8, 8)
fn soften_probes(@builtin(global_invocation_id) thread: vec3u) {
  let limit = vec2i(textureDimensions(shadow)) - 1;
  let p = vec2i(thread.xy);
  if (any(p > limit)) { return; }
  let own = textureLoad(probe, p, 0);
  let center = textureLoad(shadow, p, 0);
  let packed = unpack_id(textureLoad(ids, thread.xy * 2u + grid(), 3).xy);
  if (packed == 0u || center.w <= 0.0) {
    textureStore(out_color, p, vec4f(0.0, 0.0, 0.0, -1.0));
    textureStore(out_distance, p, vec4f(0.0));
    return;
  }
  let material = vertices[indices[(packed - 1u) * 3u]].material_part & 0xffffu;
  let base = materials[material];
  // Distance to what is mirrored here: the nearest that this texel or, without a ray, those beside it met.
  var far = OPEN_FAR;
  // Whether it or, on the average, they met the car.
  var met = vec2f(select(0.0, 1.0, own.a > 0.0), select(0.0, 1.0, own.a >= 0.0));
  if (own.a > 0.0) { far = own.a; }
  if (own.a < 0.0) {
    for (var k = 0; k < 4; k++) {
      let beside = array<vec2i, 4>(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1))[k];
      let a = textureLoad(probe, clamp(p + beside, vec2i(0), limit), 0).a;
      if (a > 0.0) { far = min(far, a); }
      if (a >= 0.0) { met += vec2f(select(0.0, 1.0, a > 0.0), 1.0); }
    }
  }
  let n = decode_oct(center.yz);
  // How far the mirrored ray turns from one texel to the next, seen from here: the panel's bend, and the eye's own angle.
  let texel = frame.pixel_angle * 2.0;
  let bent = 2.0 * vec2f(bend(p, vec2i(1, 0), center, n, limit), bend(p, vec2i(0, 1), center, n, limit));
  let turn = bent + texel;
  let shift = texel * center.w;
  let step_here = turn + shift / far;
  // How far behind mirror glass its image seems to lie; bent glass brings it nearer. `blend_frames` follows it there.
  textureStore(out_distance, p, vec4f(select(0.0, 1.0 / (1.0 / far + 0.5 * (bent.x + bent.y) / shift), material == MAT_MIRROR_GLASS)));
  // A mirrored ray turns twice as far as the facet.
  var lobe = 2.0 * select(max(base.alpha.x, base.alpha.y), base.coat_alpha, base.coat > 0.0);
  var width = lobe / step_here;
  // At a slant only facets that tilt towards the eye turn the ray that far; those that tilt sideways turn it less.
  let d = camera_ray(vec2f(p * 2));
  let tilt_axis = normalize(vec2f(dot(n, camera_ray(vec2f(p * 2) + vec2f(1.0, 0.0)) - d), dot(n, camera_ray(vec2f(p * 2) + vec2f(0.0, 1.0)) - d)) + vec2f(1e-9, 0.0));
  let side_axis = vec2f(-tilt_axis.y, tilt_axis.x);
  let slant = clamp(-dot(n, d), 0.1, 1.0);
  let sharp = width.x * width.y < SOFT_SIZE && max(bent.x, bent.y) < (SQUEEZED - 1.0) * (texel + shift / far);
  let painted = base.kind == KIND_PAINT;
  var image = vec4f(own.rgb, min(sign(own.a), 1.0));
  if ((sharp && !painted) || material == MAT_MIRROR_GLASS) { textureStore(out_color, p, image); return; }
  let here = half_position(p, center.w);
  let plane = 1.0 / (center.w * texel * 4.0 + 0.0004);
  let phase = this_pair(interleaved(thread.xy));
  // First the image, then the patch of the flakes.
  for (var pick = select(0, 1, sharp); pick < select(1, 2, painted); pick++) {
    if (pick == 1) { lobe = FLAKE_SPREAD + FLAKE_ALPHA * 0.5; width = lobe / step_here; }
    var sum = select(vec4f(0.0), vec4f(own.rgb, select(0.0, 1.0, own.a > 0.0)), own.a >= 0.0);
    var weight = select(0.0, 1.0, own.a >= 0.0);
    for (var k = 0; k < SOFT_LOOKS; k++) {
      // Spread like the facets of the lobe, so that every look counts the same.
      let u = (f32(k) + phase) / f32(SOFT_LOOKS + 1);
      let angle = (f32(k) + phase) * 2.39996323;
      let facet = (tilt_axis * cos(angle) + side_axis * (sin(angle) * slant)) * sqrt(u / (1.0 - u));
      let o = clamp(facet * width, vec2f(-SOFT_REACH), vec2f(SOFT_REACH));
      var q = p + vec2i(round(o));
      if (!probed(q)) { q.x += select(-1, 1, o.x >= 0.0); }
      if (any(q < vec2i(0)) || any(q > limit)) { continue; }
      let seen = textureLoad(probe, q, 0);
      let c = textureLoad(shadow, q, 0);
      if (seen.a < 0.0 || c.w <= 0.0) { continue; }
      let off = vec2f(q - p);
      if (dot(decode_oct(c.yz), n) < 0.9 || abs(dot(n, half_position(q, c.w) - here)) * plane > 1.0 + length(off) * 0.5) { continue; }
      // What stands nearer or farther than the thing mirrored here lies at another angle than the pattern assumed.
      let there = facet_of(off * (turn + shift / select(OPEN_FAR, seen.a, seen.a > 0.0)) / lobe, tilt_axis, slant);
      let assumed = facet_of(off * step_here / lobe, tilt_axis, slant);
      let w = clamp(square((1.0 + dot(assumed, assumed)) / (1.0 + dot(there, there))), 0.0, 4.0);
      sum += vec4f(seen.rgb, select(0.0, 1.0, seen.a > 0.0)) * w;
      weight += w;
    }
    if (pick == 0) {
      image = select(vec4f(0.0, 0.0, 0.0, -1.0), sum / max(weight, 1e-6) + vec4f(0.0, 0.0, 0.0, IS_SOFT), weight > 0.0);
    } else if (weight > 0.0) {
      // On a narrow strip most looks find nothing: there what is met right here counts for them.
      let lost = max(f32(SOFT_LOOKS) - weight, 0.0);
      image.a = both_mirrors(image.a, (sum.a + lost * met.x / max(met.y, 1.0)) / (weight + lost));
    }
  }
  textureStore(out_color, p, image);
}

const FLAKE_RING = array<vec2i, 16>(vec2i(-3, 0), vec2i(3, 0), vec2i(0, -3), vec2i(0, 3), vec2i(-2, -2), vec2i(2, -2), vec2i(-2, 2), vec2i(2, 2),
  vec2i(-3, -3), vec2i(3, -3), vec2i(-3, 3), vec2i(3, 3), vec2i(-5, 0), vec2i(5, 0), vec2i(0, -5), vec2i(0, 5));

/// Neighbours looked at different parts of their patches (`interleaved` runs through all of them in three by three texels):
/// together they are free of grain. A tent: texels with and without a ray of their own, a checkerboard, then weigh the same.
@compute @workgroup_size(8, 8)
fn settle_probes(@builtin(global_invocation_id) thread: vec3u) {
  let limit = vec2i(textureDimensions(shadow)) - 1;
  let p = vec2i(thread.xy);
  if (any(p > limit)) { return; }
  var own = textureLoad(probe, p, 0);
  let painted = own.a <= -2.0;
  if (own.a < IS_SOFT && !painted) { textureStore(out_color, p, own); return; }
  let center = textureLoad(shadow, p, 0);
  var flakes = 0.0;
  if (painted) { flakes = flakes_of(own.a) * 4.0; own.a = lacquer_of(own.a); }
  let soft = own.a >= IS_SOFT;
  var sum = own * 4.0;
  var weight = 4.0;
  var flaked = 4.0;
  for (var k = 0; k < 9; k++) {
    let o = vec2i(k % 3, k / 3) - 1;
    let q = clamp(p + o, vec2i(0), limit);
    let c = textureLoad(shadow, q, 0);
    var seen = textureLoad(probe, q, 0);
    let dn = c.yz - center.yz;
    if (k == 4 || dot(dn, dn) > 0.004 || abs(c.w - center.w) > 0.02 * center.w) { continue; }
    let w = f32((2 - abs(o.x)) * (2 - abs(o.y)));
    if (seen.a <= -2.0) {
      flakes += flakes_of(seen.a) * w;
      flaked += w;
      seen.a = lacquer_of(seen.a);
    }
    if (!soft || seen.a < IS_SOFT) { continue; }
    sum += seen * w;
    weight += w;
  }
  if (painted) {
    // The flakes' share is of few looks and rims a wide shade: a wider ring, or clouds crawl along that rim in a turn.
    for (var k = 0; k < 16; k++) {
      let q = clamp(p + FLAKE_RING[k], vec2i(0), limit);
      let c = textureLoad(shadow, q, 0);
      let seen = textureLoad(probe, q, 0).a;
      let dn = c.yz - center.yz;
      if (seen > -2.0 || dot(dn, dn) > 0.01 || abs(c.w - center.w) > 0.02 * center.w) { continue; }
      flakes += flakes_of(seen);
      flaked += 1.0;
    }
  }
  let image = select(own, sum / weight, soft);
  textureStore(out_color, p, vec4f(image.rgb, select(image.a, both_mirrors(image.a, flakes / flaked), painted)));
}
