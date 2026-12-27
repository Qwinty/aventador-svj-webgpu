//! Curved laminate with openings: a flat outline and a map that lays it into space. Its triangles follow the curvature, so a
//! flat field costs two of them.
use crate::hardware::{area, triangulate, Surf};
use crate::MeshBuffer;
use core::f32::consts::PI;
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;

/// Greatest distance between a triangle and the surface.
const SAG: f32 = 0.0010;
const PASSES: usize = 24;

/// Which piece between two of the points `x` lies on.
fn piece(xs: &[f32], x: f32) -> usize {
    xs[1..xs.len() - 1].iter().take_while(|&&k| k <= x).count()
}

/// Slope at point `i`: steady, and flat where the points turn back.
fn tangent(xs: &[f32], y: impl Fn(usize) -> f32, i: usize) -> f32 {
    let slope = |i: usize| (y(i + 1) - y(i)) / (xs[i + 1] - xs[i]);
    let last = xs.len() - 1;
    if i == 0 {
        return slope(0);
    }
    if i == last {
        return slope(last - 1);
    }
    let (a, b, l, r) = (slope(i - 1), slope(i), xs[i] - xs[i - 1], xs[i + 1] - xs[i]);
    if a * b <= 0.0 { 0.0 } else { 3.0 * (l + r) / ((2.0 * r + l) / a + (r + 2.0 * l) / b) }
}

/// Between two points `(x, y, slope)`, straight on past them.
fn between(x: f32, p: (f32, f32, f32), q: (f32, f32, f32)) -> f32 {
    let h = q.0 - p.0;
    let t = (x - p.0) / h;
    if t <= 0.0 {
        return p.1 + p.2 * (x - p.0);
    }
    if t >= 1.0 {
        return q.1 + q.2 * (x - q.0);
    }
    let (a, b) = (t * t * (3.0 - 2.0 * t), t * (1.0 - t));
    p.1 * (1.0 - a) + q.1 * a + h * b * ((1.0 - t) * p.2 - t * q.2)
}

/// Through the points `(x, y)` with a steady slope and without overshoot, straight on past both ends.
pub fn curve(xs: &[f32], y: &dyn Fn(usize) -> f32, x: f32) -> f32 {
    let (i, last) = (piece(xs, x), xs.len() - 1);
    // Each point once: `y` may be a curve itself.
    let first = i.max(1) - 1;
    let near: [f32; 4] = core::array::from_fn(|k| if first + k <= (i + 2).min(last) { y(first + k) } else { 0.0 });
    let y = |i: usize| near[i - first];
    between(x, (xs[i], y(i), tangent(xs, y, i)), (xs[i + 1], y(i + 1), tangent(xs, y, i + 1)))
}

/// A measured surface: heights over a grid of `xs` by `zs`, a [`curve`] both ways.
pub struct Grid<const W: usize, const H: usize> {
    xs: [f32; W],
    zs: [f32; H],
    /// Height and slope along x.
    rows: [[(f32, f32); W]; H],
}

impl<const W: usize, const H: usize> Grid<W, H> {
    pub fn new(xs: [f32; W], zs: [f32; H], y: impl Fn(usize, usize) -> f32) -> Self {
        Self { xs, zs, rows: core::array::from_fn(|j| core::array::from_fn(|i| (y(j, i), tangent(&xs, |i| y(j, i), i)))) }
    }

    pub fn at(&self, x: f32, z: f32) -> f32 {
        let i = piece(&self.xs, x);
        let end = |j: usize, i: usize| (self.xs[i], self.rows[j][i].0, self.rows[j][i].1);
        curve(&self.zs, &|j| between(x, end(j, i), end(j, i + 1)), z)
    }
}

/// A sheet `thickness` deep behind the surface `at(p)`, whose front looks along ∂x × ∂y. No edge is longer than `step`.
pub fn sheet(m: &mut MeshBuffer, s: Surf, outline: &[Vec2], holes: &[Vec<Vec2>], thickness: f32, step: f32, at: &dyn Fn(Vec2) -> Vec3) {
    const H: f32 = 4e-4;
    let slopes = |p: Vec2| ((at(p + Vec2::X * H) - at(p - Vec2::X * H)) / (2.0 * H), (at(p + Vec2::Y * H) - at(p - Vec2::Y * H)) / (2.0 * H));
    let normal = |p: Vec2| { let (x, y) = slopes(p); x.cross(y).normalize() };
    // Above 1 the edge has to be split.
    let need = |a: Vec2, b: Vec2| {
        let (p, q) = (at(a), at(b));
        let sag = [0.25, 0.5, 0.75].map(|t| at(a.lerp(b, t)).distance(p.lerp(q, t)));
        (p.distance(q) / step).max(sag.into_iter().fold(0.0, f32::max) / SAG)
    };
    let ring = |l: &[Vec2], ccw: bool| {
        let mut l = l.to_vec();
        if (area(&l) > 0.0) != ccw {
            l.reverse();
        }
        let mut out = Vec::new();
        for i in 0..l.len() {
            split(l[i], l[(i + 1) % l.len()], &need, &mut out);
        }
        out
    };
    let loops: Vec<Vec<Vec2>> = std::iter::once(ring(outline, true)).chain(holes.iter().map(|h| ring(h, false))).collect();
    let (mut pts, mut tris) = triangulate(&loops[0], &loops[1..]);
    refine(&mut pts, &mut tris, need);

    // The weave runs along the surface: v is the way up from local y = 0.
    let weave: Vec<Vec2> = pts
        .iter()
        .map(|p| {
            let line: Vec<Vec3> = (0..=40).map(|k| at(Vec2::new(p.x, p.y * k as f32 / 40.0))).collect();
            Vec2::new(p.x, line.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() * p.y.signum())
        })
        .collect();
    for back in [false, true] {
        let base = m.vertices.len() as u32;
        for (&p, &uv) in pts.iter().zip(&weave) {
            let (x, _) = slopes(p);
            let n = normal(p);
            let q = at(p) - if back { n * thickness } else { Vec3::ZERO };
            m.vertex(q, if back { -n } else { n }, (x - n * x.dot(n)).normalize(), uv, s.mat, s.part);
        }
        for t in &tris {
            if back { m.tri(base + t[0], base + t[2], base + t[1]) } else { m.tri(base + t[0], base + t[1], base + t[2]) }
        }
    }
    // The rim is round: half a turn from the front to the back.
    let r = (thickness * 0.5).min(0.0030);
    let turns = [(0.0, 0.0), (0.25, 0.0), (0.5, 0.0), (0.5, 1.0), (0.75, 1.0), (1.0, 1.0)];
    let rows: Vec<(f32, f32)> = if thickness > 2.01 * r { turns.to_vec() } else { [0.0, 0.25, 0.5, 0.75, 1.0].map(|t| (t, 1.0)).to_vec() };
    for l in &loops {
        let base = m.vertices.len() as u32;
        let (n, w) = (l.len(), rows.len() as u32);
        let mut along = 0.0;
        for i in 0..=n {
            let (p, a, b) = (l[i % n], l[(i + n - 1) % n], l[(i + 1) % n]);
            if i > 0 {
                along += at(p).distance(at(a));
            }
            let up = normal(p);
            let way = ((at(p) - at(a)).normalize_or_zero() + (at(b) - at(p)).normalize_or_zero()).normalize();
            let out = way.cross(up).normalize();
            for &(t, low) in &rows {
                let (sin, cos) = (t * PI).sin_cos();
                let deep = if t < 0.5 || low == 0.0 { r - r * cos } else { thickness - r - r * cos };
                m.vertex(at(p) - up * deep + out * (r * sin), up * cos + out * sin, way, Vec2::new(along, deep), s.mat, s.part);
            }
        }
        for i in 0..n as u32 {
            for j in 0..w - 1 {
                let a = base + i * w + j;
                m.quad(a, a + 1, a + w + 1, a + w);
            }
        }
    }
}

/// `a` and what lies between it and `b`, as fine as `need` asks for.
fn split(a: Vec2, b: Vec2, need: &impl Fn(Vec2, Vec2) -> f32, out: &mut Vec<Vec2>) {
    if need(a, b) > 1.0 && a.distance(b) > 0.002 {
        let c = (a + b) * 0.5;
        split(a, c, need, out);
        split(c, b, need, out);
    } else {
        out.push(a);
    }
}

/// Inner edges in order, with the triangles on both sides.
fn edges(tris: &[[u32; 3]]) -> Vec<((u32, u32), [usize; 2])> {
    let mut all: Vec<((u32, u32), bool, usize)> = Vec::with_capacity(tris.len() * 3);
    for (k, t) in tris.iter().enumerate() {
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            all.push(((a.min(b), a.max(b)), a > b, k));
        }
    }
    all.sort_unstable();
    all.windows(2).filter(|w| w[0].0 == w[1].0).map(|w| (w[0].0, [w[0].2, w[1].2])).collect()
}

fn far(t: [u32; 3], a: u32, b: u32) -> u32 {
    *t.iter().find(|&&c| c != a && c != b).unwrap()
}

/// Splits what is too long or too flat for the surface, and turns edges so that the triangles stay compact.
fn refine(pts: &mut Vec<Vec2>, tris: &mut Vec<[u32; 3]>, need: impl Fn(Vec2, Vec2) -> f32) {
    let mut known: BTreeMap<(u32, u32), f32> = BTreeMap::new();
    for _ in 0..PASSES {
        for _ in 0..PASSES {
            if !turn(pts, tris) {
                break;
            }
        }
        let mut long: Vec<(f32, (u32, u32), [usize; 2])> = edges(tris).into_iter().map(|(e, k)| (*known.entry(e).or_insert_with(|| need(pts[e.0 as usize], pts[e.1 as usize])), e, k)).filter(|x| x.0 > 1.0).collect();
        if long.is_empty() {
            return;
        }
        long.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut used = vec![false; tris.len()];
        for (_, (a, b), [k, l]) in long {
            if used[k] || used[l] {
                continue;
            }
            (used[k], used[l]) = (true, true);
            let (c, d, e) = (far(tris[k], a, b), far(tris[l], a, b), pts.len() as u32);
            pts.push((pts[a as usize] + pts[b as usize]) * 0.5);
            (tris[k], tris[l]) = ([a, e, c], [b, e, d]);
            tris.extend([[e, b, c], [e, a, d]]);
        }
    }
}

/// One round of turned edges, each triangle at most once. False when nothing is left to turn.
fn turn(pts: &[Vec2], tris: &mut [[u32; 3]]) -> bool {
    let mut used = vec![false; tris.len()];
    let mut any = false;
    for ((a, b), [k, l]) in edges(tris) {
        if used[k] || used[l] {
            continue;
        }
        let (c, d) = (far(tris[k], a, b), far(tris[l], a, b));
        let p = [a, b, c, d].map(|i| pts[i as usize]);
        let angle = |o: Vec2| (p[0] - o).angle_to(p[1] - o).abs();
        let side = |u: Vec2, v: Vec2, o: Vec2| (v - u).perp_dot(o - u);
        if angle(p[2]) + angle(p[3]) > PI + 1e-3 && side(p[2], p[3], p[0]) * side(p[2], p[3], p[1]) < -1e-14 {
            (tris[k], tris[l]) = ([a, d, c], [b, c, d]);
            (used[k], used[l], any) = (true, true, true);
        }
    }
    any
}
