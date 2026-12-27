/// What only the panes mirror: lights 3.4 m up, and black beside them. For the windscreen hair-thin tubes, for the doors `door_field`.
/// A wide field without edges, however soft, reads as grey fog or a sheet of paper; a thin line that bends with the glass reads as glass
/// (photograph of an LP700 under tubes). Nothing else sees these lights. `n`: which way the pane looks, `blur`: angular half-width of the mirrored lobe.
fn pane_field(p: vec3f, n: vec3f, r: vec3f, blur: f32) -> vec3f {
  // Not the covers of the headlamps: on them the soft field for the windscreen lay as a grey veil.
  if (r.y < 0.05 || n.y < 0.0 || p.z > 1.6) { return vec3f(0.0); }
  let far = (3.4 - p.y) / r.y;
  let q = p.xz + r.xz * far;
  // The path tracer asks for a sharp image, so that this must be as wide as the lobe of the glass itself in real time.
  let w = 0.003 + max(blur, 0.0038) * far;
  let x = abs(q.x);
  if (abs(n.x) > 0.6) {
    // The dark pane behind the door bends so much that it shows hooks. It fills half the cockpit view: out before any work.
    if (p.z <= -0.22) { return vec3f(0.0); }
    return frame.share.panes * vec3f(1.15, 1.16, 1.18) * door_field(p.z, x, q.y, 0.003 + (0.0012 + max(blur - 0.0038, 0.0)) * far);
  }
  // Windscreen: a tube across the car behind it, seen from ahead, and one before it, seen from above. Both are brightest on
  // the passenger's side. Near the roof the glass bends back and would show them once more, as islands in the corners.
  let across = 3.6 * tube(q.y + 3.05, 0.018, w) * (1.0 - smoothstep(1.7, 2.3, x)) + 3.4 * tube(q.y - 2.62, 0.012, w) * (1.0 - smoothstep(0.9, 1.3, x));
  // Not the pane over the engine.
  return frame.share.panes * vec3f(1.15, 1.155, 1.17) * (across * mix(1.0, 0.35, smoothstep(-1.0, 1.0, q.x)) * smoothstep(0.56, 0.66, p.z) * smoothstep(0.05, 0.15, n.z));
}
fn tube(d: f32, half: f32, w: f32) -> f32 { return smoothstep(-w, w, d + half) * (1.0 - smoothstep(-w, w, d - half)); }
/// Door glass (Maxim's choice B): a diffuser with one crisp edge, dark beyond it and fading out softly towards the edge of the
/// pane. `x`, `z`: where the mirrored ray meets the plane of the tubes, `at`: place on the pane along the car, `w`: half the crisp edge.
fn door_field(at: f32, x: f32, z: f32, w: f32) -> f32 {
  if (x > 2.9) {
    // Raised, it looks up ahead of the car. `inside`: how far within the crisp edge, which runs along the free edge of the pane.
    let inside = 1.59 + 0.60 * z - veer(z, 4.08, 0.67, 0.4) + veer(z, 5.20, 0.75, 0.4) - x;
    return 0.85 * smoothstep(-w, w, inside) * exp(-max(inside, 0.0) / 0.11) * smoothstep(3.2, 4.3, z) * (1.0 - smoothstep(4.8, 6.2, z));
  }
  // Shut, front 3/4 sees it at z -4 to -2, the side at -0.2 to 0.8, rear 3/4 at 3 to 5: in each the edge follows the roof.
  let inside = 1.69 + veer(-z, 2.42, 0.255, 0.2) - veer(z, 0.02, 0.36, 0.12) + veer(z, 0.40, 0.64, 0.12) - veer(z, 0.85, 0.24, 0.2) + veer(z, 1.90, 0.13, 0.3)
    - veer(z, 3.40, 0.25, 0.25) + veer(z, 4.12, 0.50, 0.15) - x;
  // From ahead the pane spreads what it mirrors two to three times wider: there it fades sooner, or it is a grey veil.
  let ahead = smoothstep(1.6, 2.6, -z);
  let along = 0.15 * (1.0 - ahead) + 0.85 * smoothstep(-0.20, 0.12, at) * (1.0 - smoothstep(0.22, 0.72, at));
  return 0.95 * smoothstep(-w, w, inside) * exp(-max(inside, 0.0) / mix(0.05, 0.016, ahead)) * along * smoothstep(-0.22, -0.17, at) * (1.0 - smoothstep(0.60, 0.80, at)) * (1.0 - smoothstep(4.6, 5.6, abs(z)));
}
/// A line that turns by `slope` around `at`, within about `soft`.
fn veer(z: f32, at: f32, slope: f32, soft: f32) -> f32 { return 0.5 * slope * (sqrt((z - at) * (z - at) + soft * soft) + z - at); }
