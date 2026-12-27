//! Faceted lofts: castings, covers and carbon panels given as a coarse grid of corner points.
//! Every crease of the grid becomes a small radius, everything between stays flat.
use crate::hardware::{grid, triangulate, v2, Surf};
use crate::MeshBuffer;
use glam::{Vec2, Vec3};

/// Segments across every rounded crease.
pub const CREASE_SEGS: usize = 3;

/// How to turn a corner grid into a surface.
#[derive(Clone, Copy, Debug)]
pub struct Facets {
    /// Edge radius across each row, and from row to row, as the distance from the corner at which
    /// rounding starts.
    pub ru: f32,
    pub rv: f32,
    /// Longest flat piece; twisted facets need it to shade smoothly.
    pub step: f32,
}

impl Facets {
    pub const fn new(ru: f32, rv: f32) -> Self {
        Self { ru, rv, step: 0.08 }
    }
    pub const fn step(self, step: f32) -> Self {
        Self { step, ..self }
    }
}

fn pieces(a: Vec3, b: Vec3, step: f32) -> usize {
    ((a.distance(b) / step).ceil() as usize).clamp(1, 64)
}

/// Round the corners of a polyline. The point count depends only on `counts`, so neighbouring
/// lines stay connected.
fn refine(p: &[Vec3], closed: bool, r: f32, counts: &[usize]) -> Vec<Vec3> {
    let n = p.len();
    let mut out: Vec<Vec3> = Vec::new();
    let corner = |i: usize| -> Vec<Vec3> {
        if !closed && (i == 0 || i == n - 1) {
            return vec![p[i]];
        }
        let (a, b) = (p[(i + n - 1) % n] - p[i], p[(i + 1) % n] - p[i]);
        let cut = |d: Vec3| d.normalize_or_zero() * r.min(d.length() * 0.45);
        let (a, b) = (p[i] + cut(a), p[i] + cut(b));
        (0..=CREASE_SEGS)
            .map(|k| {
                let t = k as f32 / CREASE_SEGS as f32;
                a.lerp(p[i], t).lerp(p[i].lerp(b, t), t)
            })
            .collect()
    };
    let edges = if closed { n } else { n - 1 };
    for i in 0..n {
        let c = corner(i);
        let from = *c.last().unwrap();
        out.extend(c);
        if i < edges {
            let to = corner((i + 1) % n)[0];
            out.extend((1..counts[i]).map(|k| from.lerp(to, k as f32 / counts[i] as f32)));
        }
    }
    out
}

/// Refined point grid `[row][column]`.
pub fn refined(rows: &[Vec<Vec3>], closed: bool, f: Facets) -> Vec<Vec<Vec3>> {
    let n = rows[0].len();
    let edges = if closed { n } else { n - 1 };
    let cu: Vec<usize> = (0..edges).map(|i| rows.iter().map(|r| pieces(r[i], r[(i + 1) % n], f.step)).max().unwrap()).collect();
    let fine: Vec<Vec<Vec3>> = rows.iter().map(|r| refine(r, closed, f.ru, &cu)).collect();
    let cv: Vec<usize> = fine.windows(2).map(|w| w[0].iter().zip(&w[1]).map(|(a, b)| pieces(*a, *b, f.step)).max().unwrap()).collect();
    let columns: Vec<Vec<Vec3>> = (0..fine[0].len()).map(|i| refine(&fine.iter().map(|r| r[i]).collect::<Vec<_>>(), false, f.rv, &cv)).collect();
    (0..columns[0].len()).map(|j| columns.iter().map(|c| c[j]).collect()).collect()
}

/// Write a point grid as a surface, uv running along rows and columns in metres.
fn write(m: &mut MeshBuffer, s: Surf, g: &[Vec<Vec3>], closed: bool, flip: bool) {
    let (nu, nv) = (g[0].len(), g.len());
    let w = if closed { nu + 1 } else { nu };
    let mut uv = vec![Vec2::ZERO; w * nv];
    for j in 0..nv {
        for i in 0..w {
            let u = if i > 0 { uv[j * w + i - 1].x + g[j][i - 1].distance(g[j][i % nu]) } else { 0.0 };
            let v = if j > 0 { uv[(j - 1) * w + i].y + g[j - 1][i % nu].distance(g[j][i % nu]) } else { 0.0 };
            uv[j * w + i] = v2(u, v);
        }
    }
    // Reversing the rows, not the columns, turns the surface over and keeps u along the row.
    let row = |j: usize| if flip { nv - 1 - j } else { j };
    grid(m, s, nu, nv, closed, |i, j| (g[row(j)][i % nu], uv[row(j) * w + i]));
}

/// Flat cap on a closed ring, facing `out`.
pub fn cap(m: &mut MeshBuffer, s: Surf, ring: &[Vec3], out: Vec3) {
    let n = out.normalize();
    let x = n.any_orthonormal_vector();
    let y = n.cross(x);
    let flat: Vec<Vec2> = ring.iter().map(|p| v2(p.dot(x), p.dot(y))).collect();
    let (pts, tris) = triangulate(&flat, &[]);
    let base = m.vertices.len() as u32;
    for (p, q) in ring.iter().zip(&pts) {
        m.vertex(*p, n, x, *q, s.mat, s.part);
    }
    for t in tris {
        m.tri(base + t[0], base + t[1], base + t[2]);
    }
}

fn volume_sign(g: &[Vec<Vec3>]) -> f32 {
    let n = g[0].len();
    let centre = g.iter().flatten().sum::<Vec3>() / (g.len() * n) as f32;
    let mut sum = 0.0;
    for j in 0..g.len() - 1 {
        for i in 0..n {
            let (a, b, c, d) = (g[j][i] - centre, g[j][(i + 1) % n] - centre, g[j + 1][(i + 1) % n] - centre, g[j + 1][i] - centre);
            sum += a.dot(b.cross(c)) + a.dot(c.cross(d));
        }
    }
    sum
}

/// Closed solid through `rows` of corner rings, both ends capped. Either winding works.
pub fn solid(m: &mut MeshBuffer, s: Surf, rows: &[Vec<Vec3>], f: Facets) {
    let g = refined(rows, true, f);
    write(m, s, &g, true, volume_sign(&g) < 0.0);
    let last = g.len() - 1;
    let middle = |r: &Vec<Vec3>| r.iter().sum::<Vec3>() / r.len() as f32;
    let along = middle(&g[last]) - middle(&g[0]);
    let normal = |r: &Vec<Vec3>, want: Vec3| {
        let c = middle(r);
        let n: Vec3 = (0..r.len()).map(|i| (r[i] - c).cross(r[(i + 1) % r.len()] - c)).sum();
        n * n.dot(want).signum()
    };
    cap(m, s, &g[0], normal(&g[0], -along));
    cap(m, s, &g[last], normal(&g[last], along));
}

/// `solid` whose ends are drawn in: the end rings shrink by `inset` over the length `round`, which
/// gives the ends a radius too.
pub fn solid_rounded(m: &mut MeshBuffer, s: Surf, rows: &[Vec<Vec3>], f: Facets, inset: f32) {
    let mut all = rows.to_vec();
    let shrink = |r: &Vec<Vec3>, inner: &Vec<Vec3>| -> Vec<Vec3> {
        let c = r.iter().sum::<Vec3>() / r.len() as f32;
        let d = (r.iter().sum::<Vec3>() - inner.iter().sum::<Vec3>()).normalize_or_zero();
        r.iter().map(|p| *p + (c - *p).normalize_or_zero() * inset + d * inset * 0.02).collect()
    };
    let n = rows.len();
    all.insert(0, shrink(&rows[0], &rows[1]));
    all.push(shrink(&rows[n - 1], &rows[n - 2]));
    solid(m, s, &all, f);
}

/// Sheet of `thickness` through an open grid of corner points, front side towards `front`, with a
/// rolled edge all round.
pub fn panel(m: &mut MeshBuffer, s: Surf, rows: &[Vec<Vec3>], f: Facets, thickness: f32, front: Vec3) {
    let g = refined(rows, false, f);
    let (nu, nv) = (g[0].len(), g.len());
    let mut normals = vec![vec![Vec3::ZERO; nu]; nv];
    for j in 0..nv - 1 {
        for i in 0..nu - 1 {
            let n = (g[j + 1][i + 1] - g[j][i]).cross(g[j + 1][i] - g[j][i + 1]);
            for (a, b) in [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)] {
                normals[b][a] += n;
            }
        }
    }
    let flip = normals.iter().flatten().sum::<Vec3>().dot(front) < 0.0;
    let sign = if flip { -1.0 } else { 1.0 };
    for n in normals.iter_mut().flatten() {
        *n = n.normalize_or(front) * sign;
    }
    let back: Vec<Vec<Vec3>> = (0..nv).map(|j| (0..nu).map(|i| g[j][i] - normals[j][i] * thickness).collect()).collect();
    write(m, s, &g, false, flip);
    write(m, s, &back, false, !flip);
    let mut border: Vec<(usize, usize, usize, usize)> = Vec::new();
    border.extend((0..nu - 1).map(|i| (i, 0, i, 1)));
    border.extend((0..nv - 1).map(|j| (nu - 1, j, nu - 2, j)));
    border.extend((1..nu).rev().map(|i| (i, nv - 1, i, nv - 2)));
    border.extend((1..nv).rev().map(|j| (0, j, 1, j)));
    let k = border.len();
    let mut along = 0.0;
    let lengths: Vec<f32> = (0..=k)
        .map(|i| {
            let (a, b) = (border[i % k], border[(i + k - 1) % k]);
            if i > 0 {
                along += g[a.1][a.0].distance(g[b.1][b.0]);
            }
            along
        })
        .collect();
    let outs: Vec<Vec3> = border.iter().map(|&(i, j, a, b)| (g[j][i] - g[b][a]).normalize_or_zero()).collect();
    grid(m, s, k, 5, true, |i, j| {
        let (a, b, _, _) = border[i % k];
        // Corners lean both ways.
        let out = (outs[i % k] + outs[(i + k - 1) % k] * 0.5).normalize_or_zero();
        let t = if flip { 4 - j } else { j } as f32 / 4.0;
        let bulge = (t * core::f32::consts::PI).sin() * thickness * 0.35;
        (back[b][a].lerp(g[b][a], t) + out * bulge, v2(lengths[i], t * thickness))
    });
}

/// Ring in the XY plane at height `z`.
pub fn ring_at(p: &[(f32, f32)], z: f32) -> Vec<Vec3> {
    p.iter().map(|&(x, y)| Vec3::new(x, y, z)).collect()
}
