//! Triangle and tree queries. Trees store f32; everything narrow runs in f64.
use crate::model::Solid;
use glam::{DVec2, DVec3, Mat4, Vec3};

pub type Tri = [DVec3; 3];

pub fn wide(t: [Vec3; 3]) -> Tri {
    t.map(|p| p.as_dvec3())
}

pub fn normal(t: &Tri) -> DVec3 {
    (t[1] - t[0]).cross(t[2] - t[0])
}

/// Depths below this are contact, not crossing.
const TOUCHING: f64 = 5e-7;

/// A piece of the line where two surfaces cross.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub ends: [DVec3; 2],
    /// Into the free corner between the two outer sides: where the line is seen from.
    pub out: DVec3,
}

/// Where two triangles cross. Triangles in one plane, or that only touch, do not.
pub fn crossing(a: &Tri, b: &Tri) -> Option<Cut> {
    let (na, nb) = (normal(a).try_normalize()?, normal(b).try_normalize()?);
    let da = a.map(|p| nb.dot(p - b[0]));
    let db = b.map(|p| na.dot(p - a[0]));
    let straddles = |d: &[f64; 3]| d.iter().any(|&x| x > TOUCHING) && d.iter().any(|&x| x < -TOUCHING);
    if !straddles(&da) || !straddles(&db) {
        return None;
    }
    let line = na.cross(nb).try_normalize()?;
    let span = |t: &Tri, d: &[f64; 3]| {
        let mut ends = Vec::with_capacity(3);
        for k in 0..3 {
            let (i, j) = (k, (k + 1) % 3);
            if (d[i] > 0.0) != (d[j] > 0.0) {
                ends.push(t[i] + (t[j] - t[i]) * (d[i] / (d[i] - d[j])));
            }
        }
        (ends.len() == 2).then(|| if ends[0].dot(line) <= ends[1].dot(line) { [ends[0], ends[1]] } else { [ends[1], ends[0]] })
    };
    let (sa, sb) = (span(a, &da)?, span(b, &db)?);
    let lo = if sa[0].dot(line) > sb[0].dot(line) { sa[0] } else { sb[0] };
    let hi = if sa[1].dot(line) < sb[1].dot(line) { sa[1] } else { sb[1] };
    (hi.dot(line) - lo.dot(line) > 1e-9).then(|| Cut { ends: [lo, hi], out: (na + nb).normalize_or(na) })
}

pub struct Overlap {
    pub area: f64,
    pub centre: DVec3,
    /// Largest distance between the two surfaces inside the overlap.
    pub gap: f64,
}

/// Region of `a` that `b` covers at a distance below `gap`, for nearly parallel triangles.
pub fn overlap(a: &Tri, b: &Tri, gap: f64) -> Option<Overlap> {
    let (na, nb) = (normal(a).try_normalize()?, normal(b).try_normalize()?);
    // At a steeper angle the strip within `gap` is narrower than a pixel (see zfight::GAP).
    if na.dot(nb).abs() < 0.9998 {
        return None;
    }
    let h = b.map(|p| na.dot(p - a[0]));
    if h.iter().all(|&x| x > gap) || h.iter().all(|&x| x < -gap) {
        return None;
    }
    let x = (a[1] - a[0]).try_normalize()?;
    let y = na.cross(x);
    let flat = |p: DVec3| DVec2::new(x.dot(p - a[0]), y.dot(p - a[0]));
    let mut poly: Vec<(DVec2, f64)> = (0..3).map(|k| (flat(b[k]), h[k])).collect();
    let q = a.map(flat);
    let mut cut = |side: &dyn Fn(&(DVec2, f64)) -> f64| {
        let old = std::mem::take(&mut poly);
        for i in 0..old.len() {
            let (p, r) = (old[i], old[(i + 1) % old.len()]);
            let (s, t) = (side(&p), side(&r));
            if s >= 0.0 {
                poly.push(p);
            }
            if (s >= 0.0) != (t >= 0.0) {
                let k = s / (s - t);
                poly.push((p.0.lerp(r.0, k), p.1 + (r.1 - p.1) * k));
            }
        }
        poly.len() >= 3
    };
    for k in 0..3 {
        let (o, d) = (q[k], q[(k + 1) % 3] - q[k]);
        if !cut(&|p| d.perp_dot(p.0 - o)) {
            return None;
        }
    }
    if !cut(&|p| gap - p.1) || !cut(&|p| gap + p.1) {
        return None;
    }
    let (mut area, mut centre) = (0.0, DVec2::ZERO);
    for i in 1..poly.len() - 1 {
        let s = 0.5 * (poly[i].0 - poly[0].0).perp_dot(poly[i + 1].0 - poly[0].0).abs();
        area += s;
        centre += (poly[0].0 + poly[i].0 + poly[i + 1].0) / 3.0 * s;
    }
    if area < 1e-13 {
        return None;
    }
    centre /= area;
    let gap = poly.iter().map(|p| p.1.abs()).fold(0.0, f64::max);
    Some(Overlap { area, centre: a[0] + x * centre.x + y * centre.y, gap })
}

/// Nearest point of a triangle, with the feature it lies on: 0..3 edge k → k+1, 3..6 corner, 6 face.
pub fn nearest(t: &Tri, p: DVec3) -> (DVec3, usize) {
    let [a, b, c] = *t;
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, 3);
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return (b, 4);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return (a + ab * (d1 / (d1 - d3)), 0);
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return (c, 5);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return (a + ac * (d2 / (d2 - d6)), 2);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return (b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6))), 1);
    }
    let k = 1.0 / (va + vb + vc);
    (a + ab * (vb * k) + ac * (vc * k), 6)
}

fn edges_apart(p: [DVec3; 2], q: [DVec3; 2]) -> f64 {
    let (d1, d2, r) = (p[1] - p[0], q[1] - q[0], p[0] - q[0]);
    let (a, e, f) = (d1.length_squared().max(1e-24), d2.length_squared().max(1e-24), d2.dot(r));
    let (b, c) = (d1.dot(d2), d1.dot(r));
    let den = a * e - b * b;
    let s = if den > 1e-18 * a * e { ((b * f - c * e) / den).clamp(0.0, 1.0) } else { 0.0 };
    let t = ((b * s + f) / e).clamp(0.0, 1.0);
    let s = ((b * t - c) / a).clamp(0.0, 1.0);
    (r + d1 * s - d2 * t).length()
}

/// Distance between two triangles that do not cross.
pub fn apart(a: &Tri, b: &Tri) -> f64 {
    let mut d = f64::MAX;
    for k in 0..3 {
        d = d.min(nearest(b, a[k]).0.distance(a[k])).min(nearest(a, b[k]).0.distance(b[k]));
        for j in 0..3 {
            d = d.min(edges_apart([a[k], a[(k + 1) % 3]], [b[j], b[(j + 1) % 3]]));
        }
    }
    d
}

/// Box of `lo..hi` after `m`.
pub fn moved_box(m: &Mat4, lo: Vec3, hi: Vec3) -> (Vec3, Vec3) {
    let (c, h) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    let c = m.transform_point3(c);
    let h = m.x_axis.truncate().abs() * h.x + m.y_axis.truncate().abs() * h.y + m.z_axis.truncate().abs() * h.z;
    (c - h, c + h)
}

pub fn boxes_meet(a: (Vec3, Vec3), b: (Vec3, Vec3), margin: f32) -> bool {
    (a.0 - margin).cmple(b.1).all() && (b.0 - margin).cmple(a.1).all()
}

/// Triangle pairs of two solids whose boxes come within `margin`. `m` maps `a` into the space of
/// `b`; `None` when both are at rest. `f` returns false to stop.
pub fn near_pairs(a: &Solid, b: &Solid, m: Option<&Mat4>, margin: f32, mut f: impl FnMut(u32, u32) -> bool) {
    let place = |lo: [f32; 3], hi: [f32; 3]| match m {
        Some(m) => moved_box(m, lo.into(), hi.into()),
        None => (lo.into(), hi.into()),
    };
    let mut stack = vec![(0u32, 0u32)];
    while let Some((i, j)) = stack.pop() {
        let (na, nb) = (&a.nodes[i as usize], &b.nodes[j as usize]);
        let (ba, bb) = (place(na.min, na.max), (Vec3::from(nb.min), Vec3::from(nb.max)));
        if !boxes_meet(ba, bb, margin) {
            continue;
        }
        if na.count > 0 && nb.count > 0 {
            for t in na.left_first..na.left_first + na.count {
                for u in nb.left_first..nb.left_first + nb.count {
                    if !f(t, u) {
                        return;
                    }
                }
            }
        } else if nb.count > 0 || (na.count == 0 && (ba.1 - ba.0).length_squared() > (bb.1 - bb.0).length_squared()) {
            stack.extend([(na.left_first, j), (na.left_first + 1, j)]);
        } else {
            stack.extend([(i, nb.left_first), (i, nb.left_first + 1)]);
        }
    }
}

/// Every pair of triangles of one solid whose boxes come within `margin`, once.
pub fn own_pairs(s: &Solid, margin: f32, mut f: impl FnMut(u32, u32)) {
    let boxed = |i: u32| (Vec3::from(s.nodes[i as usize].min), Vec3::from(s.nodes[i as usize].max));
    let mut stack = vec![(0u32, 0u32)];
    while let Some((i, j)) = stack.pop() {
        let (a, b) = (&s.nodes[i as usize], &s.nodes[j as usize]);
        if i == j {
            if a.count == 0 {
                let (l, r) = (a.left_first, a.left_first + 1);
                stack.extend([(l, l), (r, r), (l, r)]);
            } else {
                for t in a.left_first..a.left_first + a.count {
                    for u in t + 1..a.left_first + a.count {
                        f(t, u);
                    }
                }
            }
            continue;
        }
        if !boxes_meet(boxed(i), boxed(j), margin) {
            continue;
        }
        if a.count > 0 && b.count > 0 {
            for t in a.left_first..a.left_first + a.count {
                for u in b.left_first..b.left_first + b.count {
                    f(t, u);
                }
            }
        } else if b.count > 0 || (a.count == 0 && boxed(i).0.distance_squared(boxed(i).1) > boxed(j).0.distance_squared(boxed(j).1)) {
            stack.extend([(a.left_first, j), (a.left_first + 1, j)]);
        } else {
            stack.extend([(i, b.left_first), (i, b.left_first + 1)]);
        }
    }
}

pub struct Near {
    pub distance: f64,
    /// The point lies behind the surface, that is inside the solid. False next to an open rim,
    /// where a surface has no inside.
    pub behind: bool,
}

/// Nearest surface of `s` within `reach` of `p`.
pub fn closest(s: &Solid, p: Vec3, reach: f32) -> Option<Near> {
    let q = p.as_dvec3();
    let gap2 = |i: u32| {
        let n = &s.nodes[i as usize];
        (Vec3::from(n.min) - p).max(p - Vec3::from(n.max)).max(Vec3::ZERO).length_squared()
    };
    let mut best = reach as f64;
    let (mut side, mut rim, mut found) = (0.0f64, false, false);
    let mut stack = vec![0u32];
    while let Some(i) = stack.pop() {
        if gap2(i) as f64 > (best + 1e-7) * (best + 1e-7) {
            continue;
        }
        let n = &s.nodes[i as usize];
        if n.count == 0 {
            let (l, r) = (n.left_first, n.left_first + 1);
            stack.extend(if gap2(l) < gap2(r) { [r, l] } else { [l, r] });
            continue;
        }
        for t in n.left_first..n.left_first + n.count {
            let tri = wide(s.tri(t));
            let (c, feature) = nearest(&tri, q);
            let d = c.distance(q);
            if d > best + 1e-8 {
                continue;
            }
            let Some(nt) = normal(&tri).try_normalize() else { continue };
            // On edges and corners the sum over the faces that share them tells the side.
            let corner = match feature {
                3..=5 => {
                    let k = feature - 3;
                    let (u, v) = (tri[(k + 1) % 3] - tri[k], tri[(k + 2) % 3] - tri[k]);
                    u.angle_between(v)
                }
                _ => 1.0,
            };
            let here = nt.dot(q - c) * corner;
            let on_rim = match feature {
                0..=2 => s.rim(t) >> feature & 1 == 1,
                3..=5 => s.rim(t) >> feature & 1 == 1,
                _ => false,
            };
            if d < best - 1e-8 || !found {
                (best, side, rim, found) = (d.min(best), here, on_rim, true);
            } else {
                side += here;
                rim |= on_rim;
            }
        }
    }
    found.then_some(Near { distance: best, behind: side < 0.0 && !rim })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri(p: [[f64; 3]; 3]) -> Tri {
        p.map(DVec3::from)
    }

    #[test]
    fn crossing_triangles_give_their_common_segment() {
        let a = tri([[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
        let b = tri([[0.2, 0.2, -1.0], [0.2, 0.2, 1.0], [0.2, 5.0, 0.0]]);
        let s = crossing(&a, &b).unwrap().ends;
        assert!((s[0].distance(s[1]) - 0.6).abs() < 1e-9);
        assert!(crossing(&a, &a.map(|p| p + DVec3::Z * 1e-3)).is_none());
        // Standing on the plane is contact.
        assert!(crossing(&a, &tri([[0.2, 0.2, 0.0], [0.3, 0.2, 0.0], [0.2, 0.2, 1.0]])).is_none());
    }

    #[test]
    fn overlap_measures_the_shared_area_and_gap() {
        let a = tri([[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
        let near = overlap(&a, &a.map(|p| p + DVec3::Z * 1e-5), 3e-5).unwrap();
        assert!((near.area - 0.5).abs() < 1e-9 && (near.gap - 1e-5).abs() < 1e-12);
        assert!(overlap(&a, &a.map(|p| p + DVec3::Z * 1e-4), 3e-5).is_none());
        let shifted = overlap(&a, &a.map(|p| p + DVec3::X * 0.5), 3e-5).unwrap();
        assert!((shifted.area - 0.125).abs() < 1e-9);
    }

    #[test]
    fn distance_covers_edges_and_faces() {
        let a = tri([[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
        assert!((apart(&a, &a.map(|p| p + DVec3::Z * 0.2)) - 0.2).abs() < 1e-9);
        let b = tri([[0.5, -0.1, -1.0], [0.5, -0.1, 1.0], [0.5, -3.0, 0.0]]);
        assert!((apart(&a, &b) - 0.1).abs() < 1e-9);
    }
}
