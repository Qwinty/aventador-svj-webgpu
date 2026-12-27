@fragment
fn ground(in: Screen) -> @location(0) vec4f {
  let d = ray(in.position.xy);
  let below = d.y < -1e-4;
  let far = select(0.0, -w.eye.y / d.y, below);
  let p = w.eye + d * far;
  let dx = dpdx(p.xz);
  let dy = dpdy(p.xz);
  let q = in_frame(in.position.xy);
  let was = picture_at(vec2i(in.position.xy));
  var c = was;
  let open = open_share(q);

  let fade = square(1.0 - smoothstep(3.0, 11.5, length(p.xz * vec2f(1.0, 0.86))));
  let from_land = p.xz - w.land;
  let ring = w.ice - from_where(from_land);
  // Ice and lacquer each on a way of its own: in one loop they took a third more time.
  if (open > 0.0 && below && ring > -0.9 && fade > 0.0 && w.eye.y > 0.0) {
    let soft = smeared(far);
    let wide = (1.0 + soft) / ICE_TILE;
    let i = ice_at(p.xz, d, dx * wide, dy * wide, ring);
    let back = thrown_back(-d.y);
    let lit = hall_at(p.xz);
    var light = ICE_LIGHT * lit;
    var tree = vec3f(0.0);
    if (w.tree > 0.0) {
      let lamp = lamp_from(p);
      light += WARM * (lamp.w * (lamp.y + 0.15) * open_to_tree(p).x);
      // Uneven ice draws the tree out towards the eye.
      tree = tree_seen(Sight(p, vec3f(d.x - d.z * i.lean * 0.07, -d.y + i.lean * 0.17, d.z + d.x * i.lean * 0.07), vec2f(0.016, 0.026) + 2.0 * soft * w.pixel_angle, q))
        * vec3f(0.42, 0.37, 0.28) * ((0.02 + back) * (0.35 + 2.6 * saturate(i.lean + 0.25)) * (1.0 - 0.6 * i.white));
    }
    let own = (i.white + i.below) * light * (1.0 - back) + vec3f(0.30, 0.36, 0.41) * i.rim + tree;
    // Waves and frost move what is mirrored. Beside the car's outline they would bring the car itself down.
    let wave = vec2f(i.lean * 6.0, i.lean * 24.0 + 5.0 * i.white) * (w.size.y / 1080.0);
    let mirrored = select(was, mix(was, picture_at(vec2i(in.position.xy + wave)), 0.6), is_open(vec2i(q + wave), 0));
    c = mix(c, mirrored * (1.0 - 0.80 * i.white) + own * fade, open);
  }
  if (open < 1.0 && w.tree + w.bulbs > 0.0) {
    // One sample stands for the pixel where it shows a single surface.
    let same = is_same(texel(q));
    var more = vec3f(0.0);
    for (var k = 0; k < select(4, 1, same); k += 3) {
      let s = skin_at(q, k, d);
      if (!s.known) { continue; }
      let r = reflect(d, s.n);
      let back = thrown_back(dot(s.n, -d));
      if (w.bulbs > 0.0) { more += row_seen(s.p, r, s.turns) * back; }
      var clear = vec2f(0.0);
      if (w.tree > 0.0) { clear = open_to_tree(s.p); }
      if (clear.x <= 0.0) { continue; }
      // Pigment and flakes glow, the lacquer shows the line itself.
      let m = &materials[s.material];
      let lamp = lamp_from(s.p);
      let light = max(dot(s.n, lamp.xyz) + 0.15, 0.0);
      let flakes = square(max(dot(lamp.xyz, r), 0.0));
      let glows = ((*m).diffuse * light + (*m).flake * (0.25 * light + 0.80 * flakes * flakes * flakes)) * WARM * lamp.w;
      more += (glows + tree_seen(Sight(s.p, r, vec2f(0.006 + w.pixel_angle + s.turns), vec2f(-1.0))) * back) * (clear.x * clear.y);
    }
    c += more * select(0.5, 1.0 - open, same);
  }
  return changed(vec2i(in.position.xy), was, c);
}
