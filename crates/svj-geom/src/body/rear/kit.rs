//! Helpers of the rear parts: cage anchors, fitted surface patches, closed lofts, hexagon
//! patterns, and openings cut into a finished surface.
use super::super::solid::{area_normal, polygon};
use super::super::trace::Trace;
use super::super::{side, tail};
use crate::hardware::{area, extrude_warped, grid, rounded, triangulate, Surf};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use std::collections::HashMap;
use std::ops::Range;
use svj_core::vertex::oct_encode;
use svj_core::{MaterialId, PartId, SurfaceVertex};

pub const fn p(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
pub const fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// Named points of the master cage, so that parts follow when the surface is refined.
pub struct Anchors(HashMap<&'static str, Vec3>);

impl Anchors {
    pub fn new() -> Anchors {
        let lines = [tail::DECK, tail::TAIL, side::HAUNCH, side::BUTTRESS].into_iter().flat_map(str::lines);
        let point = |l: &'static str| {
            let mut w = l.strip_prefix("v ")?.split_whitespace();
            let name = w.next()?;
            let mut c = || w.next().unwrap().parse::<f32>().unwrap();
            Some((name, p(c(), c(), c())))
        };
        Anchors(lines.filter_map(point).collect())
    }
    pub fn at(&self, name: &str) -> Vec3 {
        *self.0.get(name).unwrap_or_else(|| panic!("the cage has no point {name}"))
    }
    pub fn all<const N: usize>(&self, names: [&str; N]) -> [Vec3; N] {
        names.map(|n| self.at(n))
    }
}

/// Inner ends of the shell's return flanges: ducts start here, behind the visible edge.
pub struct Flanges(Vec<Vec3>);

impl Flanges {
    pub fn new(m: &MeshBuffer) -> Flanges {
        let own = |v: &&SurfaceVertex| v.material() as u32 == MaterialId::MatteBlackCavity as u32 && v.part() == PartId::ShellStatic && v.pos().z < -1.6;
        Flanges(m.vertices.iter().filter(own).map(|v| v.pos()).collect())
    }
    /// Ring through cage points, moved onto the flanges every `step`.
    pub fn ring(&self, corners: &[Vec3], step: f32) -> Vec<Vec3> {
        let n = corners.len();
        let mut out: Vec<Vec3> = vec![];
        for i in 0..n {
            let (a, b) = (corners[i], corners[(i + 1) % n]);
            let k = (a.distance(b) / step).ceil().max(1.0) as usize;
            for j in 0..k {
                let q = a.lerp(b, j as f32 / k as f32);
                let near = self.0.iter().copied().min_by(|x, y| x.distance_squared(q).total_cmp(&y.distance_squared(q))).unwrap();
                if near.distance(q) < 0.045 && out.last().is_none_or(|l| l.distance(near) > 0.002) {
                    out.push(near);
                }
            }
        }
        out
    }
}

/// Maps positions measured in the photographs onto the body. real_svj_set_1 and real_svj_rear34
/// were solved together as one mirror-symmetric car; the offset is the mean distance between four
/// corners of the lamp and the frame in our body and the same corners in that solution.
#[derive(Clone, Copy)]
pub struct Photo(Vec3);

impl Photo {
    pub fn new() -> Photo {
        Photo(p(0.0, 0.01250, -0.01175))
    }
    pub fn at(self, q: Vec3) -> Vec3 {
        q + self.0
    }
    pub fn y(self, y: f32) -> f32 {
        y + self.0.y
    }
    pub fn z(self, z: f32) -> f32 {
        z + self.0.z
    }
}

/// Monotone cubic through (x, y) pairs with ascending x; flat beyond the ends.
pub fn curve(k: &[(f32, f32)], x: f32) -> f32 {
    let n = k.len();
    if x <= k[0].0 {
        return k[0].1;
    }
    if x >= k[n - 1].0 {
        return k[n - 1].1;
    }
    let i = (0..n - 1).find(|&i| x <= k[i + 1].0).unwrap();
    let slope = |i: usize| (k[i + 1].1 - k[i].1) / (k[i + 1].0 - k[i].0);
    let tangent = |i: usize| match i {
        0 => slope(0),
        i if i == n - 1 => slope(n - 2),
        i => {
            let (a, b) = (slope(i - 1), slope(i));
            if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) }
        }
    };
    let h = k[i + 1].0 - k[i].0;
    let t = (x - k[i].0) / h;
    let (t2, t3) = (t * t, t * t * t);
    k[i].1 * (2.0 * t3 - 3.0 * t2 + 1.0) + k[i + 1].1 * (3.0 * t2 - 2.0 * t3) + h * (tangent(i) * (t3 - 2.0 * t2 + t) + tangent(i + 1) * (t3 - t2))
}

/// `curve` averaged over a window of half width `w`, so that a mirror finish shows no jump in the
/// curvature at the keys. The window shrinks to nothing at both ends.
pub fn soft(k: &[(f32, f32)], x: f32, w: f32) -> f32 {
    let w = w.min(x - k[0].0).min(k[k.len() - 1].0 - x).max(0.0);
    let n = 8;
    let weight = |i: i32| 1.0 + (std::f32::consts::PI * i as f32 / (n + 1) as f32).cos();
    let sum: f32 = (-n..=n).map(|i| weight(i) * curve(k, x + w * i as f32 / n as f32)).sum();
    sum / (-n..=n).map(weight).sum::<f32>()
}

/// Smooth height field over the XY plane of a frame whose +Z points at the viewer. Thin parts are
/// bent onto the body through `map`.
#[derive(Clone)]
pub struct Patch {
    at: Mat4,
    c: [f32; 6],
    rest: Option<Table>,
}

/// What the quadratic leaves over, on a regular grid.
#[derive(Clone)]
struct Table {
    lo: Vec2,
    step: Vec2,
    n: [usize; 2],
    h: Vec<f32>,
}

impl Table {
    fn at(&self, q: Vec2) -> f32 {
        let c = ((q - self.lo) / self.step).clamp(Vec2::ZERO, v2(self.n[0] as f32 - 1.001, self.n[1] as f32 - 1.001));
        let (i, t) = (c.floor(), c - c.floor());
        let h = |a: usize, b: usize| self.h[(i.y as usize + b) * self.n[0] + i.x as usize + a];
        (h(0, 0) * (1.0 - t.x) + h(1, 0) * t.x) * (1.0 - t.y) + (h(0, 1) * (1.0 - t.x) + h(1, 1) * t.x) * t.y
    }
}

fn terms(q: Vec2) -> [f32; 6] {
    [1.0, q.x, q.y, q.x * q.x, q.x * q.y, q.y * q.y]
}

impl Patch {
    /// Least-squares quadratic through points given in the frame.
    pub fn through(at: Mat4, pts: &[Vec3]) -> Patch {
        let mut a = [[0f64; 7]; 6];
        for q in pts {
            let t = terms(q.truncate());
            for i in 0..6 {
                for j in 0..6 {
                    a[i][j] += (t[i] * t[j]) as f64;
                }
                a[i][6] += (t[i] * q.z) as f64;
            }
        }
        for (i, row) in a.iter_mut().enumerate() {
            row[i] += 1e-9;
        }
        for i in 0..6 {
            let best = (i..6).max_by(|&x, &y| a[x][i].abs().total_cmp(&a[y][i].abs())).unwrap();
            a.swap(i, best);
            for r in 0..6 {
                if r != i {
                    let k = a[r][i] / a[i][i];
                    for c in i..7 {
                        a[r][c] -= k * a[i][c];
                    }
                }
            }
        }
        Patch { at, c: std::array::from_fn(|i| (a[i][6] / a[i][i]) as f32), rest: None }
    }

    /// Fitted to the shell under a set of frame points, seen from `far` in front of it.
    pub fn on(body: &Trace, at: Mat4, far: f32, pts: &[Vec2]) -> Patch {
        let back = -at.transform_vector3(Vec3::Z);
        let inv = at.inverse();
        let hits: Vec<Vec3> = pts.iter().map(|q| inv.transform_point3(body.along(at.transform_point3(q.extend(far)), back))).collect();
        Patch::through(at, &hits)
    }

    /// Follows the shell exactly at `n` samples a side between two corners, also over folds.
    pub fn close(body: &Trace, at: Mat4, far: f32, lo: Vec2, hi: Vec2, n: [usize; 2]) -> Patch {
        let step = (hi - lo) / v2(n[0] as f32 - 1.0, n[1] as f32 - 1.0);
        let pts: Vec<Vec2> = (0..n[0] * n[1]).map(|k| lo + step * v2((k % n[0]) as f32, (k / n[0]) as f32)).collect();
        let back = -at.transform_vector3(Vec3::Z);
        let inv = at.inverse();
        let hits: Vec<Vec3> = pts.iter().map(|q| inv.transform_point3(body.along(at.transform_point3(q.extend(far)), back))).collect();
        let mut out = Patch::through(at, &hits);
        let h = hits.iter().map(|q| q.z - out.height(q.truncate())).collect();
        out.rest = Some(Table { lo, step, n, h });
        out
    }

    fn height(&self, q: Vec2) -> f32 {
        let smooth: f32 = terms(q).iter().zip(&self.c).map(|(a, b)| a * b).sum();
        smooth + self.rest.as_ref().map_or(0.0, |r| r.at(q))
    }

    pub fn map(&self, q: Vec3) -> Vec3 {
        let h = self.height(q.truncate());
        self.at.transform_point3(p(q.x, q.y, q.z + h))
    }

    /// Surface frame at a point: +Z along the normal, +Y up the patch.
    pub fn frame(&self, q: Vec2, lift: f32) -> Mat4 {
        let h = 1e-3;
        let f = |x: f32, y: f32| self.map(p(q.x + x, q.y + y, 0.0));
        let (u, v) = (f(h, 0.0) - f(-h, 0.0), f(0.0, h) - f(0.0, -h));
        let n = u.cross(v).normalize();
        crate::hardware::frame(f(0.0, 0.0) + n * lift, n, v)
    }
}

/// Frame that looks at the tail from behind: local x is −X, y is up, z points backwards.
pub fn from_behind() -> Mat4 {
    crate::hardware::frame(Vec3::ZERO, -Vec3::Z, Vec3::Y)
}
/// Frame that looks down: local x is +X, local y is −Z, z points up.
pub fn from_above() -> Mat4 {
    crate::hardware::frame(Vec3::ZERO, Vec3::Y, -Vec3::Z)
}
/// Car (x, y) as seen from behind, in the frame of `from_behind`.
pub fn seen(q: &[(f32, f32)]) -> Vec<Vec2> {
    ccw(q.iter().map(|&(x, y)| v2(-x, y)).collect())
}
/// Car (x, z) as seen from above, in the frame of `from_above`.
pub fn over(q: &[(f32, f32)]) -> Vec<Vec2> {
    ccw(q.iter().map(|&(x, z)| v2(x, -z)).collect())
}

pub fn ccw(mut q: Vec<Vec2>) -> Vec<Vec2> {
    if area(&q) < 0.0 {
        q.reverse();
    }
    q
}

/// Left half of a symmetric outline, given from the centreline outwards and back to it.
pub fn mirrored(half: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut q = half.to_vec();
    q.extend(half.iter().rev().filter(|c| c.0.abs() > 1e-6).map(|&(x, y)| (-x, y)));
    q
}

/// Extrusion on a patch: the outline stands from `w0` to `w1` in front of the surface.
pub fn relief(m: &mut MeshBuffer, s: Surf, patch: &Patch, outline: &[Vec2], holes: &[Vec<Vec2>], w: (f32, f32), bevel: f32) {
    let around: f32 = (0..outline.len()).map(|i| outline[i].distance(outline[(i + 1) % outline.len()])).sum();
    let bevel = bevel.min(0.7 * crate::hardware::area(outline).abs() / around);
    let fine = dense(outline, 0.02);
    extrude_warped(m, s, &fine, holes, w.1 - w.0, bevel, 1, |q| patch.map(q + Vec3::Z * w.0));
}

/// Bar of width `w` along a polyline on a patch, from height `z.0` to `z.1`, lofted so that its faces follow
/// the curve. Flat outlines would be capped with triangles that cut through the curve.
pub fn strip(m: &mut MeshBuffer, s: Surf, patch: &Patch, line: &[Vec2], w: f32, z: (f32, f32)) {
    let mut pts = vec![line[0]];
    for q in line.windows(2) {
        let k = (q[0].distance(q[1]) / 0.02).ceil() as usize;
        pts.extend((1..=k).map(|i| q[0].lerp(q[1], i as f32 / k as f32)));
    }
    let n = pts.len();
    let b = (w * 0.2).min(0.0005);
    let rings = (0..n)
        .map(|i| {
            let side = (pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)]).normalize().perp();
            let h = w * 0.5;
            [(-h, z.0), (h, z.0), (h, z.1 - b), (h - b, z.1), (b - h, z.1), (-h, z.1 - b)].iter().map(|&(d, up)| patch.map((pts[i] + side * d).extend(up))).collect()
        })
        .collect();
    skin(m, s, rings, (true, true));
}

/// Add points so that no edge is longer than `step`; corners stay.
pub fn dense(q: &[Vec2], step: f32) -> Vec<Vec2> {
    let n = q.len();
    (0..n)
        .flat_map(|i| {
            let (a, b) = (q[i], q[(i + 1) % n]);
            let k = (a.distance(b) / step).ceil().max(1.0) as usize;
            (0..k).map(move |j| a.lerp(b, j as f32 / k as f32))
        })
        .collect()
}

/// Keep the part of a convex polygon on the left of the line a → b.
pub fn half(q: &[Vec2], a: Vec2, b: Vec2) -> Vec<Vec2> {
    let side = |c: Vec2| (b - a).normalize().perp_dot(c - a);
    let mut out: Vec<Vec2> = vec![];
    for i in 0..q.len() {
        let (c, d) = (q[i], q[(i + 1) % q.len()]);
        let (sc, sd) = (side(c), side(d));
        if sc >= 0.0 {
            out.push(c);
        }
        if (sc >= 0.0) != (sd >= 0.0) {
            out.push(c.lerp(d, sc / (sc - sd)));
        }
    }
    out.dedup_by(|a, b| a.distance(*b) < 2e-4);
    if out.len() > 1 && out[0].distance(out[out.len() - 1]) < 2e-4 {
        out.pop();
    }
    out
}

/// Intersection of two convex counter-clockwise polygons.
pub fn meet(q: &[Vec2], region: &[Vec2]) -> Vec<Vec2> {
    (0..region.len()).fold(q.to_vec(), |q, i| if q.len() < 3 { vec![] } else { half(&q, region[i], region[(i + 1) % region.len()]) })
}

/// Flat-topped hexagonal openings in a moulded panel. `rise` is the distance between rows, `wall`
/// the web between openings, `stretch` widens every cell.
pub struct Hexes {
    pub rise: f32,
    pub wall: f32,
    pub stretch: f32,
    pub round: f32,
    /// Centre of one cell; neighbouring regions with one origin share one pattern.
    pub origin: Vec2,
}

impl Hexes {
    /// Openings that fill a convex region; cells cut by its border become smaller, slivers vanish.
    pub fn fill(&self, region: &[Vec2]) -> Vec<Vec<Vec2>> {
        let h = (self.rise - self.wall) * 0.5;
        let b = h / 3f32.sqrt() + self.stretch;
        let a = h * 2.0 / 3f32.sqrt() + self.stretch;
        let dx = a + b + self.wall * 2.0 / 3f32.sqrt();
        let cell = [v2(a, 0.0), v2(b, h), v2(-b, h), v2(-a, 0.0), v2(-b, -h), v2(b, -h)];
        let full = area(&cell);
        let (lo, hi) = region.iter().fold((Vec2::MAX, Vec2::MIN), |(l, u), q| (l.min(*q), u.max(*q)));
        let (first, last) = ((lo - self.origin) / v2(dx, self.rise), (hi - self.origin) / v2(dx, self.rise));
        let mut out = vec![];
        for i in first.x.floor() as i32 - 1..=last.x.ceil() as i32 + 1 {
            for j in first.y.floor() as i32 - 1..=last.y.ceil() as i32 + 1 {
                let c = self.origin + v2(i as f32 * dx, (j as f32 + 0.5 * (i & 1) as f32) * self.rise);
                let q = meet(&cell.map(|k| k + c), region);
                if q.len() > 2 && area(&q) > full * 0.22 {
                    out.push(rounded(&q, self.round, 3));
                }
            }
        }
        out
    }
}

/// Closed skin over rings of equal length with flat ends. Winding is fixed so that it faces out.
/// uv: around the ring, then along the loft, in metres.
pub fn skin(m: &mut MeshBuffer, s: Surf, mut rings: Vec<Vec<Vec3>>, caps: (bool, bool)) {
    let (n, k) = (rings[0].len(), rings.len());
    let centre = rings.iter().flatten().copied().sum::<Vec3>() / (n * k) as f32;
    let mut volume = 0.0;
    for w in rings.windows(2) {
        for i in 0..n {
            let j = (i + 1) % n;
            let q = |r: usize, i: usize| w[r][i] - centre;
            volume += q(0, i).dot(q(0, j).cross(q(1, j))) + q(0, i).dot(q(1, j).cross(q(1, i)));
        }
    }
    if volume < 0.0 {
        rings.iter_mut().for_each(|r| r.reverse());
    }
    let mut around = vec![vec![0.0; n + 1]; k];
    let mut along = vec![0.0; k];
    for j in 0..k {
        for i in 0..n {
            around[j][i + 1] = around[j][i] + rings[j][i].distance(rings[j][(i + 1) % n]);
        }
        if j > 0 {
            let c = |r: &Vec<Vec3>| r.iter().copied().sum::<Vec3>() / n as f32;
            along[j] = along[j - 1] + c(&rings[j]).distance(c(&rings[j - 1]));
        }
    }
    // Measured from the middle of the ring, the weave does not shear when the ring changes size.
    grid(m, s, n, k, true, |i, j| (rings[j][i % n], v2(around[j][i] - around[j][n] * 0.5, along[j])));
    if caps.0 {
        polygon(m, &rings[0].iter().rev().copied().collect::<Vec<_>>(), s.mat, s.part);
    }
    if caps.1 {
        polygon(m, &rings[k - 1], s.mat, s.part);
    }
}

/// Recess behind an opening: walls from the rim along `depth` and a floor, seen from the open side.
pub fn pocket(m: &mut MeshBuffer, wall: Surf, floor: Surf, rim: &[Vec3], depth: Vec3) {
    let mut rim = rim.to_vec();
    if area_normal(&rim).dot(depth) > 0.0 {
        rim.reverse();
    }
    let n = rim.len();
    let mut far = 0.0;
    for i in 0..n {
        let (a, b) = (rim[i], rim[(i + 1) % n]);
        let nn = (b - a).cross(depth).normalize_or(Vec3::Y);
        let t = (b - a).normalize_or(Vec3::X);
        let len = a.distance(b);
        let d = depth.length();
        let q = [(a, far, 0.0), (b, far + len, 0.0), (b + depth, far + len, d), (a + depth, far, d)].map(|(q, u, v)| m.vertex(q, nn, t, v2(u, v), wall.mat, wall.part));
        m.quad(q[0], q[1], q[2], q[3]);
        far += len;
    }
    polygon(m, &rim.iter().map(|q| *q + depth).collect::<Vec<_>>(), floor.mat, floor.part);
}

/// Walls of a duct between two rings of equal length, seen from inside.
pub fn tunnel(m: &mut MeshBuffer, s: Surf, front: &[Vec3], back: &[Vec3]) {
    let n = front.len();
    let axis = (front.iter().copied().sum::<Vec3>() + back.iter().copied().sum::<Vec3>()) / (2 * n) as f32;
    let wall = |i: usize| [front[i], front[(i + 1) % n], back[(i + 1) % n], back[i]];
    let facing = |q: [Vec3; 4]| (q[2] - q[0]).cross(q[3] - q[1]).dot(axis - (q[0] + q[2]) * 0.5);
    let inwards = (0..n).map(|i| facing(wall(i))).sum::<f32>() > 0.0;
    for i in 0..n {
        let q = wall(i);
        if q[0].distance(q[1]) < 1e-4 {
            continue;
        }
        super::super::solid::quad(m, if inwards { q } else { [q[3], q[2], q[1], q[0]] }, s.mat, s.part);
    }
}

/// Pan with a bent floor under a patch: walls from `w0` down to `w1`, floor narrowed by `narrow`.
pub fn pan(m: &mut MeshBuffer, wall: Surf, floor: Surf, patch: &Patch, outline: &[Vec2], w: (f32, f32), narrow: f32) {
    let rim = dense(outline, 0.015);
    let low = crate::hardware::offset(&rim, -narrow);
    let n = rim.len();
    // Seen from inside: around the rim, then down.
    grid(m, wall, n, 2, true, |i, j| {
        let k = i % n;
        let (q, h) = if j == 0 { (low[k], w.1) } else { (rim[k], w.0) };
        (patch.map(q.extend(h)), v2(i as f32 * 0.015, h))
    });
    flip_last(m, n * 2);
    let (pts, tris) = triangulate(&low, &[]);
    let base = m.vertices.len() as u32;
    for q in &pts {
        let f = patch.frame(*q, 0.0);
        m.vertex(patch.map(q.extend(w.1)), f.transform_vector3(Vec3::Z), f.transform_vector3(Vec3::X), *q, floor.mat, floor.part);
    }
    tris.iter().for_each(|t| m.tri(base + t[0], base + t[1], base + t[2]));
}

/// Turn the last `tris` triangles and their vertices inside out.
pub fn flip_last(m: &mut MeshBuffer, tris: usize) {
    let from = m.indices.len() - tris * 3;
    let lo = *m.indices[from..].iter().min().unwrap() as usize;
    m.indices[from..].chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
    for v in &mut m.vertices[lo..] {
        v.normal = oct_encode(-v.n());
    }
}

/// Remove the surface inside a convex outline. Works on triangles `range` (positions in the index
/// buffer) that face the frame's +Z and lie between the heights `z`; triangles across the border
/// are split exactly on it.
pub fn cut(m: &mut MeshBuffer, range: Range<usize>, at: Mat4, outline: &[Vec2], z: (f32, f32)) {
    cuts(m, range, at, &[outline.to_vec()], z);
}

/// One `cut` after the other, but with only one walk over the whole surface.
pub fn cuts(m: &mut MeshBuffer, range: Range<usize>, at: Mat4, outlines: &[Vec<Vec2>], z: (f32, f32)) {
    let inv = at.inverse();
    let (lo, hi) = outlines.iter().flatten().fold((Vec2::MAX, Vec2::MIN), |(l, u), q| (l.min(*q), u.max(*q)));
    // What lies near none of them stays. Pieces of a triangle never reach further than the triangle; the slack is for rounding.
    let near = |t: &[u32]| {
        let q = [0, 1, 2].map(|k| inv.transform_point3(m.vertices[t[k] as usize].pos()));
        let (a, b) = (q[0].min(q[1]).min(q[2]) - 1e-4, q[0].max(q[1]).max(q[2]) + 1e-4);
        !(a.x > hi.x || a.y > hi.y || b.x < lo.x || b.y < lo.y || b.z < z.0 || a.z > z.1)
    };
    let mut places: Vec<(usize, Vec<u32>)> = m.indices[range.clone()].chunks_exact(3).enumerate().filter(|(_, t)| near(t)).map(|(i, t)| (range.start + i * 3, t.to_vec())).collect();
    for outline in outlines {
        let outline = ccw(outline.clone());
        places.iter_mut().for_each(|(_, tris)| *tris = without(m, tris, inv, &outline, z));
    }
    let old = m.indices[range.start..].to_vec();
    m.indices.truncate(range.start);
    let mut from = 0;
    for (i, tris) in places {
        m.indices.extend_from_slice(&old[from..i - range.start]);
        m.indices.extend(tris);
        from = i - range.start + 3;
    }
    m.indices.extend_from_slice(&old[from..]);
}

/// The triangles `old` without what lies inside the outline.
fn without(m: &mut MeshBuffer, old: &[u32], inv: Mat4, outline: &[Vec2], z: (f32, f32)) -> Vec<u32> {
    let (lo, hi) = outline.iter().fold((Vec2::MAX, Vec2::MIN), |(l, u), q| (l.min(*q), u.max(*q)));
    let mut new = Vec::with_capacity(old.len());
    for t in old.chunks_exact(3) {
        let v = [0, 1, 2].map(|k| m.vertices[t[k] as usize]);
        let q = v.map(|v| inv.transform_point3(v.pos()));
        let (a, b) = (q[0].min(q[1]).min(q[2]), q[0].max(q[1]).max(q[2]));
        let away = a.x > hi.x || a.y > hi.y || b.x < lo.x || b.y < lo.y || b.z < z.0 || a.z > z.1;
        if away || (q[1] - q[0]).cross(q[2] - q[0]).z <= 0.0 {
            new.extend_from_slice(t);
            continue;
        }
        // Corners as (position in the frame's plane, weights of the three vertices).
        let mut left: Vec<(Vec2, Vec3)> = (0..3).map(|k| (q[k].truncate(), Vec3::AXES[k])).collect();
        let mut keep = vec![];
        for i in 0..outline.len() {
            let (c, d) = (outline[i], outline[(i + 1) % outline.len()]);
            let (inside, outside) = split(&left, c, d);
            if outside.len() > 2 {
                keep.push(outside);
            }
            left = inside;
            if left.len() < 3 {
                break;
            }
        }
        if left.len() < 3 {
            new.extend_from_slice(t);
            continue;
        }
        for piece in keep {
            let ids: Vec<u32> = piece
                .iter()
                .map(|(_, w)| match Vec3::AXES.iter().position(|a| a == w) {
                    Some(k) => t[k],
                    None => {
                        m.vertices.push(blend(&v, *w));
                        m.vertices.len() as u32 - 1
                    }
                })
                .collect();
            for k in 1..ids.len() - 1 {
                new.extend_from_slice(&[ids[0], ids[k], ids[k + 1]]);
            }
        }
    }
    new
}

type Corner = (Vec2, Vec3);
fn split(q: &[Corner], a: Vec2, b: Vec2) -> (Vec<Corner>, Vec<Corner>) {
    let side = |c: Vec2| {
        let d = (b - a).normalize().perp_dot(c - a);
        if d.abs() < 1e-6 { 0.0 } else { d }
    };
    let (mut inside, mut outside) = (vec![], vec![]);
    for i in 0..q.len() {
        let (c, d) = (q[i], q[(i + 1) % q.len()]);
        let (sc, sd) = (side(c.0), side(d.0));
        if sc >= 0.0 {
            inside.push(c);
        }
        if sc <= 0.0 {
            outside.push(c);
        }
        if sc * sd < 0.0 {
            let t = sc / (sc - sd);
            let e = (c.0.lerp(d.0, t), c.1.lerp(d.1, t));
            inside.push(e);
            outside.push(e);
        }
    }
    (inside, outside)
}

fn blend(v: &[SurfaceVertex; 3], w: Vec3) -> SurfaceVertex {
    let mix = |f: &dyn Fn(&SurfaceVertex) -> Vec3| f(&v[0]) * w.x + f(&v[1]) * w.y + f(&v[2]) * w.z;
    SurfaceVertex {
        position: mix(&|v| v.pos()).to_array(),
        normal: oct_encode(mix(&|v| v.n())),
        tangent: oct_encode(mix(&|v| v.t())),
        uv: mix(&|v| p(v.uv[0], v.uv[1], 0.0)).truncate().to_array(),
        ..v[0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_removes_exactly_the_outline() {
        let s = Surf::new(MaterialId::GlossBlack, PartId::ShellStatic);
        let mut m = MeshBuffer::default();
        grid(&mut m, s, 9, 9, false, |i, j| (p(i as f32, j as f32, 0.0), v2(i as f32, j as f32)));
        let hole = [v2(1.3, 1.2), v2(6.4, 2.1), v2(5.2, 6.7), v2(2.1, 5.5)];
        let all = 0..m.indices.len();
        cut(&mut m, all, Mat4::IDENTITY, &hole, (-1.0, 1.0));
        m.validate().unwrap();
        let left: f32 = m.indices.chunks(3).map(|t| area(&[0, 1, 2].map(|k| m.vertices[t[k] as usize].pos().truncate()))).sum();
        assert!((left - (64.0 - area(&hole))).abs() < 1e-3, "{left}");
    }

    #[test]
    fn patches_reproduce_a_quadratic() {
        let f = |x: f32, y: f32| 0.1 + 0.2 * x - 0.3 * y + 0.5 * x * x - 0.2 * x * y;
        let pts: Vec<Vec3> = (0..25).map(|i| ((i % 5) as f32 * 0.1, (i / 5) as f32 * 0.1)).map(|(x, y)| p(x, y, f(x, y))).collect();
        let q = Patch::through(Mat4::IDENTITY, &pts).map(p(0.33, 0.21, 0.0));
        assert!((q.z - f(0.33, 0.21)).abs() < 1e-4);
    }
}
