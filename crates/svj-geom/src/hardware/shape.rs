//! 2D outlines: fillets, offsets, hulls and triangulation. Closed outlines run counter-clockwise.
use core::f32::consts::{PI, TAU};
use glam::Vec2;

/// Shorthand for `Vec2::new`.
pub const fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// A point of an outline with its outward normal and arc length. Corners sharper than the crease
/// angle appear twice, once per side, so flat faces shade flat.
#[derive(Clone, Copy, Debug)]
pub struct Station {
    pub p: Vec2,
    pub n: Vec2,
    pub s: f32,
}

/// Turns above this angle (about 37°) shade as a hard edge.
const CREASE_COS: f32 = 0.8;

/// Resolve an outline into shading stations. The outside is on the right of the travel direction.
/// A closed outline repeats its first point at the end.
pub fn stations(pts: &[Vec2], closed: bool) -> Vec<Station> {
    let n = pts.len();
    let edges = if closed { n } else { n - 1 };
    let edge = |i: usize| pts[(i + 1) % n] - pts[i % n];
    let normal = |e: Vec2| v2(e.y, -e.x).normalize_or_zero();
    let mut out = Vec::with_capacity(n + 8);
    let mut s = 0.0;
    for i in 0..=edges {
        let prev = if i > 0 { Some(edge(i - 1)) } else if closed { Some(edge(n - 1)) } else { None };
        let next = if i < edges { Some(edge(i)) } else if closed { Some(edge(0)) } else { None };
        let p = pts[i % n];
        match (prev, next) {
            (Some(a), Some(b)) => {
                let (na, nb) = (normal(a), normal(b));
                if na.dot(nb) >= CREASE_COS {
                    // Longer edges win, so a fillet meets its flat without a shading seam.
                    let m = (na * a.length() + nb * b.length()).normalize_or(nb);
                    out.push(Station { p, n: m, s });
                } else {
                    if i > 0 {
                        out.push(Station { p, n: na, s });
                    }
                    if i < edges {
                        out.push(Station { p, n: nb, s });
                    }
                }
            }
            (Some(a), None) => out.push(Station { p, n: normal(a), s }),
            (None, Some(b)) => out.push(Station { p, n: normal(b), s }),
            (None, None) => {}
        }
        s += next.map_or(0.0, |e| e.length());
    }
    out
}

/// Round every corner by its own radius. Radii shrink where the adjoining edges are too short.
/// `segs` is the number of segments per 90° of turn (at least one per corner).
pub fn fillet(corners: &[(Vec2, f32)], segs: usize, closed: bool) -> Vec<Vec2> {
    let n = corners.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (p, r) = corners[i];
        if !closed && (i == 0 || i == n - 1) || r <= 0.0 {
            out.push(p);
            continue;
        }
        let (a, b) = (corners[(i + n - 1) % n].0 - p, corners[(i + 1) % n].0 - p);
        let (la, lb) = (a.length(), b.length());
        let (a, b) = (a / la, b / lb);
        let turn = PI - a.dot(b).clamp(-1.0, 1.0).acos();
        if turn < 0.01 {
            out.push(p);
            continue;
        }
        let tan = (turn * 0.5).tan();
        let share = |other: f32, len: f32| if other > 0.0 { len * 0.499 } else { len * 0.98 };
        let (ra, rb) = (corners[(i + n - 1) % n].1, corners[(i + 1) % n].1);
        let r = r.min(share(ra, la) / tan).min(share(rb, lb) / tan);
        let c = p + (a + b).normalize_or_zero() * (r / (turn * 0.5).cos());
        let from = p + a * (r * tan) - c;
        let sign = if a.perp_dot(b) > 0.0 { -1.0 } else { 1.0 };
        let k = ((turn / (PI * 0.5) * segs as f32).round() as usize).max(1);
        for j in 0..=k {
            out.push(c + Vec2::from_angle(sign * turn * j as f32 / k as f32).rotate(from));
        }
    }
    out
}

/// `fillet` with one radius for all corners of a closed outline.
pub fn rounded(corners: &[Vec2], r: f32, segs: usize) -> Vec<Vec2> {
    fillet(&corners.iter().map(|&p| (p, r)).collect::<Vec<_>>(), segs, true)
}

/// Circle of `n` points.
pub fn circle(c: Vec2, r: f32, n: usize) -> Vec<Vec2> {
    (0..n).map(|i| c + Vec2::from_angle(i as f32 / n as f32 * TAU) * r).collect()
}

/// Regular polygon with flats `af` apart, first flat facing +Y.
pub fn polygon(sides: usize, af: f32) -> Vec<Vec2> {
    let r = af * 0.5 / (PI / sides as f32).cos();
    (0..sides).map(|i| Vec2::from_angle((i as f32 + 0.5) / sides as f32 * TAU + PI * 0.5) * r).collect()
}

/// Rectangle centred on the origin with corner radius `r`.
pub fn rect(w: f32, h: f32, r: f32) -> Vec<Vec2> {
    let (x, y) = (w * 0.5, h * 0.5);
    let c = [v2(-x, -y), v2(x, -y), v2(x, y), v2(-x, y)];
    if r > 0.0 { rounded(&c, r, 3) } else { c.to_vec() }
}

/// Six-lobed Torx star of outer radius `r`.
pub fn torx(r: f32) -> Vec<Vec2> {
    (0..36)
        .map(|i| {
            let a = i as f32 / 36.0 * TAU;
            Vec2::from_angle(a) * r * (0.86 + 0.14 * (6.0 * a).cos())
        })
        .collect()
}

/// Convex outline wrapped around a set of circles: links, lugs, brackets, rocker plates.
pub fn hull(circles: &[(Vec2, f32)], n: usize) -> Vec<Vec2> {
    let mut p: Vec<Vec2> = circles.iter().flat_map(|&(c, r)| circle(c, r, n)).collect();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |it: &mut dyn Iterator<Item = Vec2>| {
        let mut h: Vec<Vec2> = Vec::new();
        for q in it {
            while h.len() > 1 && (h[h.len() - 1] - h[h.len() - 2]).perp_dot(q - h[h.len() - 1]) <= 1e-12 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    };
    let mut out = half(&mut p.iter().copied());
    out.extend(half(&mut p.iter().rev().copied()));
    out
}

/// Move every edge outwards by `d` (inwards if negative) with mitred corners. Small distances only:
/// features narrower than `2 d` are not removed.
pub fn offset(pts: &[Vec2], d: f32) -> Vec<Vec2> {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let (a, b) = (pts[i] - pts[(i + n - 1) % n], pts[(i + 1) % n] - pts[i]);
            let (na, nb) = (v2(a.y, -a.x).normalize_or_zero(), v2(b.y, -b.x).normalize_or_zero());
            let m = (na + nb).normalize_or(na);
            pts[i] + m * (d / m.dot(na).max(0.35))
        })
        .collect()
}

/// Signed area, positive when counter-clockwise.
pub fn area(p: &[Vec2]) -> f32 {
    (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() * 0.5
}

/// Tooth outline of a spur gear: `teeth` of the given `module`, trapezoid flanks, flat tips.
pub fn gear(teeth: usize, module: f32) -> Vec<Vec2> {
    let r = teeth as f32 * module * 0.5;
    toothed(teeth, r - 1.2 * module, r + module, 0.30, 0.13)
}

/// Generic toothed ring between radii `r0` and `r1`. `root` and `tip` are half widths as fractions
/// of the pitch. Also makes splines, castellations and knurls.
pub fn toothed(teeth: usize, r0: f32, r1: f32, root: f32, tip: f32) -> Vec<Vec2> {
    let pitch = TAU / teeth as f32;
    (0..teeth)
        .flat_map(|i| {
            let c = i as f32 * pitch;
            [(-root, r0), (-tip, r1), (tip, r1), (root, r0)].map(|(f, r)| Vec2::from_angle(c + f * pitch) * r)
        })
        .collect()
}

/// Triangulate an outline with holes by ear clipping. Returns the points (outline, then holes, in
/// order) and counter-clockwise index triples. A hole must not cross the outline or another hole: it would be filled or
/// torn without a word. The test `no_plate_loses_a_hole` finds such plates.
#[track_caller]
pub fn triangulate(outer: &[Vec2], holes: &[Vec<Vec2>]) -> (Vec<Vec2>, Vec<[u32; 3]>) {
    let mut pts = outer.to_vec();
    let mut ring: Vec<u32> = (0..outer.len() as u32).collect();
    if area(outer) < 0.0 {
        ring.reverse();
    }
    let mut hole_rings: Vec<Vec<u32>> = holes
        .iter()
        .map(|h| {
            let base = pts.len() as u32;
            pts.extend_from_slice(h);
            let mut r: Vec<u32> = (base..base + h.len() as u32).collect();
            if area(h) > 0.0 {
                r.reverse();
            }
            r
        })
        .collect();
    let max_x = |r: &Vec<u32>| r.iter().map(|&i| pts[i as usize].x).fold(f32::MIN, f32::max);
    hole_rings.sort_by(|a, b| max_x(b).total_cmp(&max_x(a)));
    for k in 0..hole_rings.len() {
        let hole = &hole_rings[k];
        let start = (0..hole.len()).max_by(|&a, &b| pts[hole[a] as usize].x.total_cmp(&pts[hole[b] as usize].x)).unwrap();
        let q = pts[hole[start] as usize];
        let mut order: Vec<usize> = (0..ring.len()).collect();
        order.sort_by(|&a, &b| pts[ring[a] as usize].distance_squared(q).total_cmp(&pts[ring[b] as usize].distance_squared(q)));
        let clear = |j: usize| {
            let p = pts[ring[j] as usize];
            let (prev, next) = (pts[ring[(j + ring.len() - 1) % ring.len()] as usize], pts[ring[(j + 1) % ring.len()] as usize]);
            in_cone(prev, p, next, q)
                && std::iter::once(&ring).chain(&hole_rings[k..]).all(|r| {
                    (0..r.len()).all(|i| {
                        let (a, b) = (pts[r[i] as usize], pts[r[(i + 1) % r.len()] as usize]);
                        a == p || b == p || a == q || b == q || !crosses(p, q, a, b)
                    })
                })
        };
        let at = order.iter().copied().find(|&j| clear(j)).unwrap_or(order[0]);
        let mut merged = ring[..=at].to_vec();
        merged.extend((0..=hole.len()).map(|i| hole[(start + i) % hole.len()]));
        merged.extend_from_slice(&ring[at..]);
        ring = merged;
    }
    let mut tris = Vec::with_capacity(ring.len());
    let mut i = 0;
    let mut stuck = 0;
    while ring.len() > 3 {
        let n = ring.len();
        let ids = [ring[(i + n - 1) % n], ring[i % n], ring[(i + 1) % n]];
        let [a, b, c] = ids.map(|k| pts[k as usize]);
        let convex = (b - a).perp_dot(c - b);
        let ear = convex > 0.0
            && ring.iter().all(|&k| {
                let p = pts[k as usize];
                p == a || p == b || p == c || !inside(a, b, c, p)
            });
        if ear || stuck > n {
            if convex > 0.0 {
                tris.push(ids);
            }
            ring.remove(i % n);
            stuck = 0;
            // Skipping ahead spreads the cuts and avoids long fans.
            i = (i + 1) % ring.len();
        } else {
            i = (i + 1) % n;
            stuck += 1;
        }
    }
    tris.push([ring[0], ring[1], ring[2]]);
    #[cfg(test)]
    if !whole(outer, holes, &pts, &tris) {
        let at = std::panic::Location::caller();
        SPOILT.lock().unwrap().insert(format!("{}:{}", at.file().replace('\\', "/"), at.line()));
    }
    (pts, tris)
}

/// Files and lines whose plates came out with a hole filled or torn.
#[cfg(test)]
pub static SPOILT: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

/// Whether the triangles cover the outline without its holes, no more and no less.
#[cfg(test)]
fn whole(outer: &[Vec2], holes: &[Vec<Vec2>], pts: &[Vec2], tris: &[[u32; 3]]) -> bool {
    let covered: f32 = tris.iter().map(|t| area(&t.map(|i| pts[i as usize]))).sum();
    let meant = area(outer).abs() - holes.iter().map(|h| area(h).abs()).sum::<f32>();
    holes.is_empty() || (covered - meant).abs() <= 0.01 * holes.iter().map(|h| area(h).abs()).fold(f32::MAX, f32::min)
}

fn inside(a: Vec2, b: Vec2, c: Vec2, p: Vec2) -> bool {
    (b - a).perp_dot(p - a) >= 0.0 && (c - b).perp_dot(p - b) >= 0.0 && (a - c).perp_dot(p - c) >= 0.0
}

/// Is `q` strictly inside the interior angle at `p` of a counter-clockwise ring?
fn in_cone(prev: Vec2, p: Vec2, next: Vec2, q: Vec2) -> bool {
    let (l, r) = ((p - prev).perp_dot(q - p) > 0.0, (next - p).perp_dot(q - p) > 0.0);
    if (p - prev).perp_dot(next - p) >= 0.0 { l && r } else { l || r }
}

fn crosses(p: Vec2, q: Vec2, a: Vec2, b: Vec2) -> bool {
    let d = q - p;
    let e = b - a;
    let (s, t) = (d.perp_dot(a - p) * d.perp_dot(b - p), e.perp_dot(p - a) * e.perp_dot(q - a));
    s <= 0.0 && t <= 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hole_across_the_outline_is_noticed() {
        let outer = rect(0.02, 0.02, 0.0);
        let spoilt = |x: f32| {
            let holes = [circle(v2(x, 0.0), 0.006, 24)];
            let (p, t) = triangulate(&outer, &holes);
            !whole(&outer, &holes, &p, &t)
        };
        assert!(!spoilt(0.0) && !spoilt(0.0035) && spoilt(0.006));
    }

    #[test]
    fn triangulation_covers_plate_minus_holes() {
        let outer = rect(0.2, 0.1, 0.02);
        let holes: Vec<Vec<Vec2>> =
            (0..8).map(|i| circle(v2(-0.07 + 0.02 * i as f32, 0.02 * (i % 3) as f32 - 0.02), 0.006, 14)).collect();
        let (p, t) = triangulate(&outer, &holes);
        let got: f32 = t.iter().map(|t| area(&t.map(|i| p[i as usize]))).sum();
        let want = area(&outer) - holes.iter().map(|h| area(h)).sum::<f32>();
        assert!((got - want).abs() < 1e-7, "{got} {want}");
        assert!(t.iter().all(|t| area(&t.map(|i| p[i as usize])) >= 0.0));
    }

    #[test]
    fn fillets_keep_the_outline_inside_its_corners() {
        let r = rounded(&[v2(0.0, 0.0), v2(2.0, 0.0), v2(2.0, 1.0), v2(0.0, 1.0)], 0.2, 24);
        assert!((area(&r) - (2.0 - (4.0 - PI) * 0.04)).abs() < 2e-3);
        assert!((area(&offset(&r, 0.1)) - area(&r)) > 0.55);
    }
}
