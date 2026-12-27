//! Air outlets in the lip, one a side: a flat painted hood that rises towards a black opening facing backwards, and a recess behind it.
use super::super::solid::polygon;
use super::kit::*;
use crate::hardware::{offset, Surf};
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::{MaterialId as M, PartId as P};

/// Corners (x, z) solved from seven photographs, 3 mm across and 6 mm along the car: outboard tip, front pair where the hood starts, inboard tip, rear pair.
const RECESS: [(f32, f32); 6] = [(0.4205, -2.0850), (0.4185, -1.9240), (0.1930, -1.8190), (0.1530, -1.9760), (0.1700, -2.0340), (0.3740, -2.1260)];
/// The same corners of the opening, with the depth below the deck: the hood lifts the front pair over it.
const OPENING: [(f32, f32, f32); 6] =
    [(0.3966, -2.0550, 0.0020), (0.3820, -2.0210, -0.0040), (0.1960, -1.9470, -0.0045), (0.1746, -1.9600, 0.0020), (0.1870, -1.9775, 0.0105), (0.3795, -2.0680, 0.0070)];
/// Half width of the rounded edges, corner radii of both rings (tight: folds run from each corner of the recess to one of the
/// mouth, and both ends are pointed), height of the black duct.
const EDGE: f32 = 0.0025;
const MOUTH_EDGE: f32 = 0.0012;
const CORNERS: (f32, f32) = (0.0020, 0.0022);
const DUCT: f32 = 0.022;
/// Points along a long side, along a short one and around a corner.
const STEPS: (usize, usize, usize) = (18, 6, 4);

const PAINT: Surf = Surf::new(M::BodyPaint, P::ShellStatic);

pub fn build(m: &mut MeshBuffer) {
    for side in [1.0, -1.0] {
        let from = |x: f32, z: f32| over(&[(x * side, z)])[0];
        outlet(m, &Skin::new(m, side), from);
    }
}

fn outlet(m: &mut MeshBuffer, shell: &Skin, from: impl Fn(f32, f32) -> Vec2) {
    // Matching corners of both rings, counter-clockwise seen from above.
    let mut corners: Vec<(Vec3, Vec3)> = RECESS.iter().zip(&OPENING).map(|(o, i)| (from(o.0, o.1).extend(0.0), from(i.0, i.1).extend(-i.2))).collect();
    if ccw(corners.iter().map(|c| c.0.truncate()).collect())[0] != corners[0].0.truncate() {
        corners.reverse();
    }
    let n = corners.len();
    let steps: Vec<usize> = (0..n).map(|i| if corners[i].0.distance(corners[(i + 1) % n].0) > 0.1 { STEPS.0 } else { STEPS.1 }).collect();
    let ring = |at: &dyn Fn(usize) -> Vec3, r: f32| -> Vec<Vec3> {
        let mut out = vec![];
        for i in 0..n {
            let (a, b, c) = (at((i + n - 1) % n), at(i), at((i + 1) % n));
            let (u, w) = (b + (a - b).normalize() * r, b + (c - b).normalize() * r);
            out.extend((0..=STEPS.2).map(|k| bow(u, b, w, k as f32 / STEPS.2 as f32)));
            let end = c + (b - c).normalize() * r;
            out.extend((1..steps[i]).map(|j| w.lerp(end, j as f32 / steps[i] as f32)));
        }
        out
    };
    let outer: Vec<Vec2> = ring(&|i| corners[i].0, CORNERS.0).iter().map(|q| q.truncate()).collect();
    let inner = ring(&|i| corners[i].1, CORNERS.1);
    let border = offset(&outer, EDGE);
    let start: Vec<(Vec3, Vec3)> = border.iter().map(|q| shell.at(*q)).collect();
    let bend: Vec<Vec3> = outer.iter().map(|q| shell.at(*q).0).collect();
    let mouth: Vec<Vec3> = inner.iter().map(|q| shell.at(q.truncate()).0 + Vec3::Y * q.z).collect();
    let all = 0..m.indices.len();
    // Only true corners: points in line would split the surface along noise.
    let turn = |i: usize| {
        let (a, b, c) = (border[(i + border.len() - 1) % border.len()], border[i], border[(i + 1) % border.len()]);
        (b - a).normalize().perp_dot((c - b).normalize())
    };
    let hull: Vec<Vec2> = (0..border.len()).filter(|i| turn(*i) > 1e-2).map(|i| border[i]).collect();
    cut(m, all, from_above(), &hull, (0.83, 0.92));
    clear(m, &hull);

    let k = outer.len();
    let down: Vec<Vec3> = (0..k).map(|i| (mouth[i] - bend[i]).normalize()).collect();
    let row = |f: &dyn Fn(usize) -> Vec3| (0..k).map(f).collect::<Vec<_>>();
    let mut rows = vec![row(&|i| start[i].0)];
    let thirds = [1.0 / 3.0, 2.0 / 3.0, 1.0];
    rows.extend(thirds.map(|t| row(&|i| bow(start[i].0, bend[i], bend[i] + down[i] * EDGE, t))));
    rows.extend(thirds.map(|t| row(&|i| (bend[i] + down[i] * EDGE).lerp(mouth[i] - down[i] * MOUTH_EDGE, t))));
    rows.extend([0.5, 1.0].map(|t| row(&|i| bow(mouth[i] - down[i] * MOUTH_EDGE, mouth[i], mouth[i] - Vec3::Y * MOUTH_EDGE, t))));

    let base = m.vertices.len() as u32;
    for (j, r) in rows.iter().enumerate() {
        for i in 0..k {
            let along = (r[(i + 1) % k] - r[(i + k - 1) % k]).normalize();
            let step = |j: usize| (rows[j + 1][i] - rows[j][i]).normalize();
            let across = if j == 0 { step(0) } else if j + 1 == rows.len() { step(j - 1) } else { step(j - 1) + step(j) };
            let normal = if j == 0 { start[i].1 } else { along.cross(across).normalize() };
            m.vertex(r[i], normal, along, v2(r[i].x, r[i].z), PAINT.mat, PAINT.part);
        }
    }
    let k = k as u32;
    for j in 0..rows.len() as u32 - 1 {
        for i in 0..k {
            let (a, next) = (base + j * k, (i + 1) % k);
            m.quad(a + i, a + next, a + k + next, a + k + i);
        }
    }
    // Level floor below the lowest point of the opening.
    let rim = &rows[rows.len() - 1];
    let y = rim.iter().map(|q| q.y).fold(f32::MAX, f32::min) - DUCT;
    let floor: Vec<Vec3> = rim.iter().map(|q| q.with_y(y)).collect();
    tunnel(m, PAINT.with(M::SatinBlackPlastic), rim, &floor);
    polygon(m, &floor, M::MatteBlackCavity, P::ShellStatic);
}

/// Quadratic curve from `a` to `c`, tangent to the corner `b`.
fn bow(a: Vec3, b: Vec3, c: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t).lerp(b.lerp(c, t), t)
}

/// Upper side of the painted lip around one outlet, with its shading normals.
struct Skin(Vec<Tile>);

struct Tile {
    /// Corners with their normals, and the corners seen from above.
    v: [(Vec3, Vec3); 3],
    c: [Vec2; 3],
    /// Twice the area seen from above, with its sign.
    whole: f32,
    /// Everything of it lies within this distance from its middle.
    reach: f32,
}

impl Tile {
    fn new(v: [(Vec3, Vec3); 3]) -> Tile {
        let c = v.map(|v| v2(v.0.x, -v.0.z));
        let mid = (c[0] + c[1] + c[2]) / 3.0;
        Tile { v, c, whole: (c[1] - c[0]).perp_dot(c[2] - c[0]), reach: c.map(|c| c.distance(mid)).into_iter().fold(0.0, f32::max) * 1.01 + 1e-4 }
    }
}

impl Skin {
    fn new(m: &MeshBuffer, side: f32) -> Skin {
        let near = |q: Vec3| (0.10..0.47).contains(&(q.x * side)) && (-2.18..-1.80).contains(&q.z) && q.y > 0.84;
        let paint = |t: &&[u32]| m.vertices[t[0] as usize].material() == M::BodyPaint as u32;
        let tris = m.indices.chunks_exact(3).filter(paint).map(|t| [0, 1, 2].map(|k| &m.vertices[t[k] as usize]).map(|v| (v.pos(), v.n())));
        let tiles = tris.filter(|t| t.iter().any(|q| near(q.0)) && t.iter().all(|q| q.1.y > 0.9)).map(Tile::new);
        // Slivers have no reliable plane.
        Skin(tiles.filter(|t| t.whole.abs() >= 1e-7).collect())
    }

    /// Point and normal at a place seen from above; over an opening the nearest triangle is extended.
    fn at(&self, q: Vec2) -> (Vec3, Vec3) {
        let mut best = (f32::MAX, Vec3::ZERO, Vec3::Y);
        for Tile { v: t, c, whole, reach } in &self.0 {
            // From its middle, and at least from the triangle if the point is not on it.
            let far = (c[0] + c[1] + c[2] - q * 3.0).length() / 3.0;
            let least = far - whole.abs().sqrt();
            if far > *reach && least >= best.0 {
                continue;
            }
            let w = [1, 2, 0].map(|k| (c[k] - q).perp_dot(c[(k + 1) % 3] - q) / whole);
            // Distance to the lines of the sides, or to the middle when it lies past a corner.
            let side = |k: usize| -w[k] * whole.abs() / c[(k + 1) % 3].distance(c[(k + 2) % 3]);
            let beyond = (0..3).map(side).fold(0.0, f32::max);
            let beyond = if beyond > 1e-6 { beyond.max(least) } else { 0.0 };
            if beyond < best.0 {
                let mix = |f: fn(&(Vec3, Vec3)) -> Vec3| f(&t[0]) * w[0] + f(&t[1]) * w[1] + f(&t[2]) * w[2];
                best = (beyond, mix(|v| v.0), mix(|v| v.1).normalize());
            }
        }
        (best.1, best.2)
    }
}

/// Drop what a cut leaves inside its outline: rolled edges and flanges that hang there, slivers without an area.
fn clear(m: &mut MeshBuffer, outline: &[Vec2]) {
    let n = outline.len();
    let sides: Vec<(Vec2, Vec2)> = (0..n).map(|i| (outline[i], (outline[(i + 1) % n] - outline[i]).normalize())).collect();
    let depth = |q: Vec3| sides.iter().map(|(a, d)| d.perp_dot(v2(q.x, -q.z) - *a)).fold(f32::MAX, f32::min);
    let hangs = |t: &[u32]| {
        // Hardly any triangle lies this high, so this goes first.
        if !t.iter().all(|&i| (0.82..0.92).contains(&m.vertices[i as usize].position[1])) {
            return false;
        }
        let q = [0, 1, 2].map(|k| m.vertices[t[k] as usize].pos());
        let inside = q.map(depth);
        let thin = (q[1] - q[0]).cross(q[2] - q[0]).length() < 1e-9;
        inside.iter().all(|d| *d > if thin { -0.02 } else { -1e-5 })
    };
    m.indices = m.indices.chunks_exact(3).filter(|t| !hangs(t)).flatten().copied().collect();
}
