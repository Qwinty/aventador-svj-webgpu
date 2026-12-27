// Diagnostic outputs shared by both renderers, written as display values: the presenter skips the
// film curve for them.
fn aov_color(s: Surface, m: Material, d: vec3f) -> vec3f {
  switch frame.aov {
    case AOV_NORMAL: { return s.n * 0.5 + 0.5; }
    case AOV_ALBEDO: { return pow(m.diffuse + m.a.f0 + m.b.f0 + m.c.f0 + m.emission * 0.05, vec3f(1.0 / 2.2)); }
    case AOV_WIREFRAME: {
      let line = 1.0 - smoothstep(0.4, 1.3, s.edge);
      return mix(vec3f(0.06) + 0.10 * max(dot(s.n, -d), 0.0), vec3f(0.35, 0.9, 0.55), line);
    }
    default: {
      // Zebra: parallel light tubes overhead, seen in a perfect mirror.
      let r = reflect(d, s.n);
      let stripe = sin(r.x / max(abs(r.y) + 0.35, 0.05) * 26.0);
      let w = clamp((s.spread * 4.0 + 0.004) * 26.0, 0.05, 1.5);
      return vec3f(0.04 + 0.86 * smoothstep(-w, w, stripe));
    }
  }
}
