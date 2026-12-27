//! Upholstery tools: sheets with thickness, stuffed pads, stitches and piping laid on a surface.
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{FRAC_PI_2, PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use std::collections::HashMap;
use svj_core::{MaterialId as M, PartId};

pub use svj_core::hardpoints::v;

/// Segments across a rounded corner of a section.
const CORNER: usize = 4;
/// Stitch length, distance from one stitch to the next and thread radius.
const STITCH: [f32; 3] = [0.0048, 0.0068, 0.00062];

pub const fn surf(mat: M) -> Surf {
    Surf::new(mat, PartId::InteriorStatic)
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Piecewise linear lookup in a table sorted by its first column.
pub fn lookup<const N: usize>(table: &[[f32; N]], x: f32, column: usize) -> f32 {
    let last = table.len() - 1;
    let x = x.clamp(table[0][0], table[last][0]);
    let i = table.windows(2).position(|w| x <= w[1][0]).unwrap_or(last - 1);
    let (a, b) = (&table[i], &table[i + 1]);
    mix(a[column], b[column], (x - a[0]) / (b[0] - a[0]))
}

/// Corner of a section with the distance from it at which rounding starts.
pub type Corner = (Vec3, f32);

pub(super) fn round_row(p: &[Corner], closed: bool, counts: &[usize]) -> Vec<Vec3> {
    let n = p.len();
    let corner = |i: usize| -> Vec<Vec3> {
        let (q, r) = p[i];
        if r <= 0.0 || !closed && (i == 0 || i == n - 1) {
            return vec![q];
        }
        let cut = |d: Vec3| q + d.normalize_or_zero() * r.min(d.length() * 0.48);
        let (a, b) = (cut(p[(i + n - 1) % n].0 - q), cut(p[(i + 1) % n].0 - q));
        (0..=CORNER)
            .map(|k| {
                let t = k as f32 / CORNER as f32;
                a.lerp(q, t).lerp(q.lerp(b, t), t)
            })
            .collect()
    };
    let mut out = Vec::new();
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

/// Point grid `[row][column]` through sections with rounded corners, smooth from row to row.
pub fn net(rows: &[Vec<Corner>], closed: bool, step: f32, per: usize) -> Vec<Vec<Vec3>> {
    let n = rows[0].len();
    let edges = if closed { n } else { n - 1 };
    let counts: Vec<usize> = (0..edges)
        .map(|i| {
            let longest = rows.iter().map(|r| r[i].0.distance(r[(i + 1) % n].0)).fold(0.0, f32::max);
            ((longest / step).ceil() as usize).clamp(1, 60)
        })
        .collect();
    let fine: Vec<Vec<Vec3>> = rows.iter().map(|r| round_row(r, closed, &counts)).collect();
    if per <= 1 {
        return fine;
    }
    let columns: Vec<Vec<Vec3>> = (0..fine[0].len()).map(|i| spline(&fine.iter().map(|r| r[i]).collect::<Vec<_>>(), per)).collect();
    (0..columns[0].len()).map(|j| columns.iter().map(|c| c[j]).collect()).collect()
}

/// Surface coordinates in metres along rows and columns.
fn lengths(g: &[Vec<Vec3>], closed: bool) -> Vec<Vec<Vec2>> {
    let nu = g[0].len();
    let w = if closed { nu + 1 } else { nu };
    let mut uv = vec![vec![Vec2::ZERO; w]; g.len()];
    for j in 0..g.len() {
        for i in 0..w {
            let x = if i > 0 { uv[j][i - 1].x + g[j][i - 1].distance(g[j][i % nu]) } else { 0.0 };
            let y = if j > 0 { uv[j - 1][i].y + g[j - 1][i % nu].distance(g[j][i % nu]) } else { 0.0 };
            uv[j][i] = v2(x, y);
        }
    }
    // Rings that narrow share the widest one's spacing: their own would shear the weave round the loop.
    if closed {
        let widest = (0..g.len()).max_by(|&a, &b| uv[a][w - 1].x.total_cmp(&uv[b][w - 1].x)).unwrap();
        let across: Vec<f32> = uv[widest].iter().map(|q| q.x).collect();
        for r in &mut uv {
            r.iter_mut().zip(&across).for_each(|(q, x)| q.x = *x);
        }
    }
    uv
}

fn write(m: &mut MeshBuffer, s: Surf, g: &[Vec<Vec3>], closed: bool, flip: bool) {
    let uv = lengths(g, closed);
    let (nu, nv) = (g[0].len(), g.len());
    let row = |j: usize| if flip { nv - 1 - j } else { j };
    grid(m, s, nu, nv, closed, |i, j| (g[row(j)][i % nu], uv[row(j)][i]));
}

/// Open point grid as a sheet of `thickness` with a rolled edge; its face looks towards `front`.
pub fn sheet(m: &mut MeshBuffer, s: Surf, g: &[Vec<Vec3>], thickness: f32, front: Vec3) {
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
    write(m, s, g, false, flip);
    write(m, s, &back, false, !flip);
    let mut border: Vec<[usize; 4]> = Vec::new();
    border.extend((0..nu - 1).map(|i| [i, 0, i, 1]));
    border.extend((0..nv - 1).map(|j| [nu - 1, j, nu - 2, j]));
    border.extend((1..nu).rev().map(|i| [i, nv - 1, i, nv - 2]));
    border.extend((1..nv).rev().map(|j| [0, j, 1, j]));
    let k = border.len();
    let mut along = 0.0;
    let dist: Vec<f32> = (0..=k)
        .map(|i| {
            let (a, b) = (border[i % k], border[(i + k - 1) % k]);
            if i > 0 {
                along += g[a[1]][a[0]].distance(g[b[1]][b[0]]);
            }
            along
        })
        .collect();
    let outs: Vec<Vec3> = border.iter().map(|&[i, j, a, b]| (g[j][i] - g[b][a]).normalize_or_zero()).collect();
    grid(m, s, k, 5, true, |i, j| {
        let [a, b, ..] = border[i % k];
        let out = (outs[i % k] + outs[(i + k - 1) % k] * 0.5).normalize_or_zero();
        let t = if flip { 4 - j } else { j } as f32 / 4.0;
        (back[b][a].lerp(g[b][a], t) + out * ((t * PI).sin() * thickness * 0.40), v2(dist[i], t * thickness))
    });
}

/// A [`sheet`] that lies against the tub, on foam or on cloth: without its back, which nobody can see.
pub fn lining(m: &mut MeshBuffer, s: Surf, g: &[Vec<Vec3>], thickness: f32, front: Vec3) {
    let mut q = part(|m| sheet(m, s, g, thickness, front));
    let n = g.len() * g[0].len();
    // The face comes first, then as many points for the back, then the rolled edge.
    let back = n as u32..2 * n as u32;
    q.indices = q.indices.chunks_exact(3).filter(|t| !t.iter().all(|i| back.contains(i))).flatten().map(|&i| if i < back.start { i } else { i - n as u32 }).collect();
    q.vertices.drain(n..2 * n);
    m.append(&q, Mat4::IDENTITY);
}

/// The face of a [`sheet`] for a band whose long edges run under the cloth sewn over them, or into a wall. `ends`: it shows its rolled
/// edge at the first and the last row.
pub fn veneer(m: &mut MeshBuffer, s: Surf, g: &[Vec<Vec3>], thickness: f32, front: Vec3, ends: bool) {
    let q = part(|m| sheet(m, s, g, thickness, front));
    let (nu, nv) = (g[0].len(), g.len());
    // Face, back, then the edge: once round from the first row, one column more than it has points.
    let (n, round) = (nu * nv, 2 * (nu + nv) - 4);
    let column = |i: u32| (i as usize).checked_sub(2 * n).map(|i| i % (round + 1));
    let shown = |t: &&[u32]| match t.iter().filter_map(|i| column(*i)).min() {
        Some(c) => ends && (c < nu - 1 || (nu + nv - 2..2 * nu + nv - 3).contains(&c)),
        None => t.iter().all(|i| (*i as usize) < n),
    };
    let first = m.vertices.len() as u32;
    let mut place = std::collections::BTreeMap::new();
    for &i in q.indices.chunks_exact(3).filter(shown).flatten() {
        let next = first + place.len() as u32;
        m.indices.push(*place.entry(i).or_insert_with(|| {
            m.vertices.push(q.vertices[i as usize]);
            next
        }));
    }
}

/// The rows of a point grid that it needs: without the others no point would lie further than `off` from its place.
pub fn needed(rows: Vec<Vec<Vec3>>, off: f32) -> Vec<Vec<Vec3>> {
    let beside = |p: Vec3, a: Vec3, b: Vec3| {
        let ab = b - a;
        p.distance(a + ab * ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0))
    };
    let spare = |a: usize, b: usize| (a + 1..b).all(|i| (0..rows[i].len()).all(|k| beside(rows[i][k], rows[a][k], rows[b][k]) <= off));
    let mut keep = vec![0];
    for b in 2..rows.len() {
        if !spare(keep[keep.len() - 1], b) {
            keep.push(b - 1);
        }
    }
    keep.push(rows.len() - 1);
    rows.into_iter().enumerate().filter(|(i, _)| keep.binary_search(i).is_ok()).map(|q| q.1).collect()
}

/// Lay the grain of everything from vertex `first` on flat in a frame. Rings that close to a point
/// have no usable direction of their own.
pub fn flat_grain(m: &mut MeshBuffer, first: usize, at: Mat4) {
    let inv = at.inverse();
    let (mut face, mut count) = (0.0f32, 0.0f32);
    for q in m.vertices[first..].iter().filter(|q| inv.transform_vector3(q.n()).z.abs() > 0.9) {
        face += inv.transform_point3(q.pos()).z;
        count += 1.0;
    }
    let face = face / count.max(1.0);
    for q in &mut m.vertices[first..] {
        let p = inv.transform_point3(q.pos());
        // Walls fold out flat from the edge of the face.
        let n = q.n();
        let w = inv.transform_vector3(n);
        q.uv = (p.truncate() + w.truncate() * ((p.z - face).abs() / (1.0 + w.z.abs()))).to_array();
        q.tangent = svj_core::vertex::oct_encode(at.x_axis.truncate().reject_from(n).normalize_or(n.any_orthonormal_vector()));
    }
}

/// Grain of a ring surface that folds away on both sides of a flat ring `face`: laid flat in the frame
/// there, then unrolled column by column.
pub fn folded_grain(m: &mut MeshBuffer, first: usize, at: Mat4, rings: &[Vec<Vec3>], face: usize) {
    let inv = at.inverse();
    let key = |p: Vec3| p.to_array().map(f32::to_bits);
    let mut uv = HashMap::new();
    for i in 0..rings[0].len() {
        let column: Vec<Vec3> = rings.iter().map(|r| inv.transform_point3(r[i])).collect();
        // Across the flat band, pointing down the rings.
        let across = (column[face + 1] - column[face]).truncate().normalize_or_zero();
        let mut q = column[face].truncate();
        uv.insert(key(rings[face][i]), q);
        for j in face + 1..rings.len() {
            q += across * column[j].distance(column[j - 1]);
            uv.insert(key(rings[j][i]), q);
        }
        let mut q = column[face].truncate();
        for j in (0..face).rev() {
            q -= across * column[j].distance(column[j + 1]);
            uv.insert(key(rings[j][i]), q);
        }
    }
    for q in &mut m.vertices[first..] {
        q.uv = uv[&key(q.pos())].to_array();
        let n = q.n();
        q.tangent = svj_core::vertex::oct_encode(at.x_axis.truncate().reject_from(n).normalize_or(n.any_orthonormal_vector()));
    }
}

/// Which way a ring surface looks, relative to a point.
#[derive(Clone, Copy)]
pub enum Facing {
    Away(Vec3),
    Towards(Vec3),
    /// Out of rings that run counter-clockwise about the way they are stacked. For thin or bent bands,
    /// where no single point lies inside.
    Rings,
}

/// Surface through closed rings that all have the same number of points.
pub fn loops(m: &mut MeshBuffer, s: Surf, rings: &[Vec<Vec3>], facing: Facing) {
    let n = rings[0].len();
    let (centre, sign) = match facing {
        Facing::Away(c) => (c, 1.0),
        Facing::Towards(c) => (c, -1.0),
        Facing::Rings => return write(m, s, rings, true, false),
    };
    let mut sum = 0.0;
    for w in rings.windows(2) {
        for i in 0..n {
            let (a, b, c) = (w[0][i], w[0][(i + 1) % n], w[1][i]);
            sum += (b - a).cross(c - a).dot(a - centre);
        }
    }
    write(m, s, rings, true, sum * sign < 0.0);
}

/// Key with a flat face and one wide flat bevel all round, `wide` across and `fall` deep: in the photographs each bevel is
/// a shade of its own beside the face. Corners with their radii.
pub fn cap(m: &mut MeshBuffer, f: Mat4, corners: &[(Vec2, f32)], h: f32, wide: f32, fall: f32) {
    let mut c = corners.to_vec();
    if area(&c.iter().map(|q| q.0).collect::<Vec<_>>()) < 0.0 {
        c.reverse();
    }
    let sharp: Vec<Vec2> = c.iter().map(|q| q.0).collect();
    let at = |d: f32| fillet(&offset(&sharp, -d).into_iter().zip(&c).map(|(p, q)| (p, q.1 * (1.0 - 0.3 * d / wide))).collect::<Vec<_>>(), 3, true);
    // A soft edge of a fifth of a millimetre where bevel and face meet.
    const SOFT: f32 = 0.0002;
    let rings: Vec<Vec<Vec3>> = [(0.0, 0.0), (0.0, h - fall - SOFT), (SOFT, h - fall), (wide - SOFT, h - SOFT), (wide, h)]
        .iter()
        .map(|&(d, z)| at(d).iter().map(|p| f.transform_point3(p.extend(z))).collect())
        .collect();
    let first = m.vertices.len();
    loops(m, surf(M::SatinBlackPlastic), &rings, Facing::Rings);
    extrude(m, surf(M::SatinBlackPlastic), shift(f, 0.0, 0.0, h - 0.0006), &at(wide), &[], 0.0006, 0.0);
    weld_normals(m, first, 40.0);
}

/// Outline resampled at `n` even angles about its centre, so that differing outlines can be joined.
pub fn polar(outline: &[Vec2], n: usize) -> Vec<Vec2> {
    polar_about(outline, outline.iter().sum::<Vec2>() / outline.len() as f32, n)
}

/// `polar` about a given centre, for a hole that does not sit in the middle.
pub fn polar_about(outline: &[Vec2], c: Vec2, n: usize) -> Vec<Vec2> {
    (0..n)
        .map(|i| {
            let d = Vec2::from_angle(i as f32 / n as f32 * TAU);
            let mut best = 0.0f32;
            for k in 0..outline.len() {
                let (a, b) = (outline[k] - c, outline[(k + 1) % outline.len()] - c);
                let e = b - a;
                let det = d.perp_dot(e);
                if det.abs() < 1e-12 {
                    continue;
                }
                let (t, u) = (a.perp_dot(e) / det, a.perp_dot(d) / det);
                if (-1e-4..=1.0001).contains(&u) {
                    best = best.max(t);
                }
            }
            c + d * best
        })
        .collect()
}

/// Stuffed form through closed sections: smooth both ways, ends rounded by `round`. `mats` colours
/// the section: (first control point, material), in order, starting at 0.
pub fn pad(m: &mut MeshBuffer, mats: &[(usize, M)], sections: &[Vec<Vec3>], pu: usize, pv: usize, round: f32) {
    pad_with(m, mats, sections, pu, pv, round, |p| p);
}

/// `pad` whose skin is moved by `relief`: seams drawn in, folds of the cloth.
pub fn pad_with(m: &mut MeshBuffer, mats: &[(usize, M)], sections: &[Vec<Vec3>], pu: usize, pv: usize, round: f32, relief: impl Fn(Vec3) -> Vec3) {
    let n = sections[0].len();
    let columns: Vec<Vec<Vec3>> = (0..n).map(|i| spline(&sections.iter().map(|r| r[i]).collect::<Vec<_>>(), pv)).collect();
    let mut rows: Vec<Vec<Vec3>> = (0..columns[0].len())
        .map(|j| {
            let ring: Vec<Vec3> = columns.iter().map(|c| c[j]).collect();
            let mut around = vec![ring[n - 1]];
            around.extend(&ring);
            around.extend(&ring[..2]);
            spline(&around, pu)[pu..pu * (n + 1)].to_vec()
        })
        .collect();
    let middle = |r: &[Vec3]| r.iter().sum::<Vec3>() / r.len() as f32;
    let end = |ring: &[Vec3], inner: &[Vec3]| -> Vec<Vec<Vec3>> {
        let c = middle(ring);
        // Square to the end section; sections that shift against each other must not tilt the end.
        let square = ring.iter().zip(ring.iter().cycle().skip(1)).map(|(p, q)| (*p - c).cross(*q - c)).sum::<Vec3>().normalize_or_zero();
        let out = square * square.dot(c - middle(inner)).signum();
        // Drawn in by the same distance along both main axes of the section. Towards its middle, the long side of a flat
        // pad would move sideways and leave its edge standing; along the normals, narrow ends would fold.
        let (a, b) = out.any_orthonormal_pair();
        let (aa, ab, bb) = ring.iter().map(|p| { let q = *p - c; (q.dot(a), q.dot(b)) }).fold((0.0, 0.0, 0.0), |s, (x, y)| (s.0 + x * x, s.1 + x * y, s.2 + y * y));
        let (sn, cs) = (0.5 * f32::atan2(2.0 * ab, aa - bb)).sin_cos();
        let axes = [a * cs + b * sn, b * cs - a * sn].map(|e| (e, ring.iter().map(|p| (*p - c).dot(e).abs()).fold(1e-6, f32::max)));
        let mut e: Vec<Vec<Vec3>> = (1..=4)
            .map(|k| {
                let (sn, cs) = (k as f32 / 4.0 * FRAC_PI_2).sin_cos();
                let drawn = round * (1.0 - cs);
                ring.iter().map(|p| *p - axes.iter().map(|&(e, half)| e * ((*p - c).dot(e) * (drawn / half).min(0.7))).sum::<Vec3>() + out * round * sn).collect()
            })
            .collect();
        let rim: Vec<Vec3> = e[3].clone();
        let c = middle(&rim);
        e.extend([0.62, 0.28, 0.0].map(|k: f32| rim.iter().map(|p| c + (*p - c) * k + out * round * 0.12 * (1.0 - k)).collect()));
        e
    };
    let last = rows.len() - 1;
    let (head, tail) = (end(&rows[0], &rows[1]), end(&rows[last], &rows[last - 1]));
    let mut all: Vec<Vec<Vec3>> = head.into_iter().rev().collect();
    all.append(&mut rows);
    all.extend(tail);
    for p in all.iter_mut().flatten() {
        *p = relief(*p);
    }
    let c = middle(&all.iter().map(|r| middle(r)).collect::<Vec<_>>());
    let w = n * pu;
    let mut volume = 0.0;
    for r in all.windows(2) {
        for i in 0..w {
            volume += (r[0][(i + 1) % w] - c).cross(r[1][i] - c).dot(r[0][i] - c);
        }
    }
    let uv = lengths(&all, true);
    let nv = all.len();
    let row = |j: usize| if volume < 0.0 { nv - 1 - j } else { j };
    for (k, &(from, mat)) in mats.iter().enumerate() {
        let to = mats.get(k + 1).map_or(n, |q| q.0);
        let (a, b) = (from * pu, to * pu);
        if mats.len() == 1 {
            grid(m, surf(mat), w, nv, true, |i, j| (all[row(j)][i % w], uv[row(j)][i]));
        } else {
            grid(m, surf(mat), b - a + 1, nv, false, |i, j| (all[row(j)][(a + i) % w], uv[row(j)][a + i]));
        }
    }
}

/// Point on a surface with its normal.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub p: Vec3,
    pub n: Vec3,
}

/// First surface met when looking along one direction, for laying seams and lettering.
pub struct Skin {
    dir: Vec3,
    a: Vec3,
    b: Vec3,
    cells: HashMap<(i32, i32), Vec<[usize; 3]>>,
    p: Vec<Vec3>,
    n: Vec<Vec3>,
}

const CELL: f32 = 0.012;

impl Skin {
    pub fn new(m: &MeshBuffer, dir: Vec3) -> Self {
        let dir = dir.normalize();
        let a = dir.any_orthonormal_vector();
        let b = dir.cross(a);
        let p: Vec<Vec3> = m.vertices.iter().map(|q| q.pos()).collect();
        let n: Vec<Vec3> = m.vertices.iter().map(|q| q.n()).collect();
        let mut cells: HashMap<(i32, i32), Vec<[usize; 3]>> = HashMap::new();
        for t in m.indices.chunks_exact(3) {
            let t = [0, 1, 2].map(|k| t[k] as usize);
            if (p[t[1]] - p[t[0]]).cross(p[t[2]] - p[t[0]]).dot(dir) >= 0.0 {
                continue;
            }
            let q = t.map(|i| v2(p[i].dot(a), p[i].dot(b)) / CELL);
            let (lo, hi) = (q[0].min(q[1]).min(q[2]).floor().as_ivec2(), q[0].max(q[1]).max(q[2]).floor().as_ivec2());
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    cells.entry((x, y)).or_default().push(t);
                }
            }
        }
        Self { dir, a, b, cells, p, n }
    }

    /// Direction of view, into the surface.
    pub fn looks(&self) -> Vec3 {
        self.dir
    }

    pub fn on(&self, q: Vec3) -> Option<Contact> {
        let f = v2(q.dot(self.a), q.dot(self.b));
        let c = (f / CELL).floor().as_ivec2();
        let mut best: Option<(f32, Contact)> = None;
        for t in self.cells.get(&(c.x, c.y))? {
            let [i, j, k] = t.map(|i| v2(self.p[i].dot(self.a), self.p[i].dot(self.b)));
            let whole = (j - i).perp_dot(k - i);
            if whole.abs() < 1e-14 {
                continue;
            }
            let (u, w) = ((k - j).perp_dot(f - j) / whole, (i - k).perp_dot(f - k) / whole);
            if u < -1e-3 || w < -1e-3 || u + w > 1.001 {
                continue;
            }
            let at = |x: &[Vec3]| x[t[0]] * u + x[t[1]] * w + x[t[2]] * (1.0 - u - w);
            let p = at(&self.p);
            let depth = p.dot(self.dir);
            if best.is_none_or(|b| depth < b.0) {
                best = Some((depth, Contact { p, n: at(&self.n).normalize_or(-self.dir) }));
            }
        }
        best.map(|b| b.1)
    }

    /// The surface right below or above a point, looked up along the normal `n` there instead of along the view.
    pub fn near(&self, q: Vec3, n: Vec3) -> Option<Contact> {
        const REACH: f32 = 0.004;
        let c = (v2(q.dot(self.a), q.dot(self.b)) / CELL).floor().as_ivec2();
        let mut best: Option<(f32, Contact)> = None;
        for t in self.cells.get(&(c.x, c.y))? {
            let [i, j, k] = t.map(|i| self.p[i]);
            let whole = (j - i).cross(k - i);
            let facing = whole.dot(n);
            if facing <= 0.3 * whole.length() {
                continue;
            }
            let h = (i - q).dot(whole) / facing;
            let p = q + n * h;
            let (u, w) = ((k - j).cross(p - j).dot(whole) / whole.length_squared(), (i - k).cross(p - k).dot(whole) / whole.length_squared());
            if h.abs() > REACH || u < -1e-3 || w < -1e-3 || u + w > 1.001 || best.is_some_and(|b| b.0 <= h.abs()) {
                continue;
            }
            best = Some((h.abs(), Contact { p, n: (self.n[t[0]] * u + self.n[t[1]] * w + self.n[t[2]] * (1.0 - u - w)).normalize_or(n) }));
        }
        best.map(|b| b.1)
    }

    /// A polyline dropped on the surface with a point every `step`.
    pub fn trace(&self, line: &[Vec3], step: f32) -> Vec<Contact> {
        let mut out = Vec::new();
        for w in line.windows(2) {
            let n = (w[0].distance(w[1]) / step).ceil().max(1.0) as usize;
            out.extend((0..n).filter_map(|k| self.on(w[0].lerp(w[1], k as f32 / n as f32))));
        }
        out.extend(line.last().and_then(|p| self.on(*p)));
        out
    }
}

/// Smooth line through a few points, as input for [`Skin::trace`].
pub fn curve(p: &[Vec3]) -> Vec<Vec3> {
    spline(p, 10)
}

/// Shift a line on its surface sideways by `d`, to the left of its direction seen from outside.
pub fn beside(line: &[Contact], d: f32) -> Vec<Contact> {
    let n = line.len();
    (0..n)
        .map(|i| {
            let t = line[(i + 1).min(n - 1)].p - line[i.saturating_sub(1)].p;
            Contact { p: line[i].p + line[i].n.cross(t).normalize_or_zero() * d, n: line[i].n }
        })
        .collect()
}

/// Row of single stitches along a line. Every stitch is a closed grain whose ends dive in.
pub fn stitches(m: &mut MeshBuffer, line: &[Contact]) {
    slanted(m, line, 0.0);
}

/// `stitches` with each one turned out of the line by `lean` metres at its ends, alternating.
pub fn slanted(m: &mut MeshBuffer, line: &[Contact], lean: f32) {
    sew(m, line, STITCH[1], |m, k, q| grain(m, q, if k % 2 == 0 { lean } else { -lean }));
}

/// Cross-stitched seam, as along the dash, the sills and the seats.
pub fn crosses(m: &mut MeshBuffer, line: &[Contact]) {
    sew(m, line, 0.0056, |m, _, q| {
        grain(m, q, 0.0023);
        grain(m, q, -0.0023);
    });
}

/// Walk along a line in even steps; `put` gets the start, middle and end of each stitch.
fn sew(m: &mut MeshBuffer, line: &[Contact], pitch: f32, put: impl Fn(&mut MeshBuffer, usize, [Contact; 3])) {
    let mut dist = vec![0.0f32];
    for w in line.windows(2) {
        dist.push(dist.last().unwrap() + w[0].p.distance(w[1].p));
    }
    let total = *dist.last().unwrap();
    if line.len() < 2 || total < pitch {
        return;
    }
    let at = |d: f32| {
        let i = dist.partition_point(|x| *x <= d).clamp(1, line.len() - 1);
        let t = ((d - dist[i - 1]) / (dist[i] - dist[i - 1]).max(1e-9)).clamp(0.0, 1.0);
        Contact { p: line[i - 1].p.lerp(line[i].p, t), n: line[i - 1].n.lerp(line[i].n, t).normalize_or(line[i].n) }
    };
    let count = (total / pitch) as usize;
    let half = STITCH[0] * 0.5;
    for k in 0..count {
        let d = (k as f32 + 0.5) * total / count as f32;
        put(m, k, [at(d - half), at(d), at(d + half)]);
    }
}

fn grain(m: &mut MeshBuffer, [a, c, b]: [Contact; 3], lean: f32) {
    let r = STITCH[2];
    let side = c.n.cross(b.p - a.p).normalize_or_zero() * lean;
    yarn(m, a.p - side - a.n * r * 0.9, b.p + side - b.n * r * 0.9, c.n, r, r * 1.35);
}

/// One pull of thread between two places it dives into, `lift` above the skin in between.
pub fn yarn(m: &mut MeshBuffer, from: Vec3, to: Vec3, n: Vec3, r: f32, lift: f32) {
    const SIDES: u32 = 4;
    let s = surf(M::StitchAccent);
    let long = from.distance(to);
    let t = (to - from).normalize_or(Vec3::X);
    let x = n.cross(t).normalize_or(Vec3::X);
    let y = t.cross(x);
    let first = m.vertices.len() as u32;
    m.vertex(from, -t, t, Vec2::ZERO, s.mat, s.part);
    for f in [0.22, 0.78] {
        for i in 0..SIDES {
            let (sn, cs) = (i as f32 / SIDES as f32 * TAU).sin_cos();
            let o = x * cs * 1.15 + y * sn * 0.85;
            let q = from.lerp(to, f) + n * lift + o * r;
            m.vertex(q, o.normalize(), t, v2(f * long, i as f32 * r), s.mat, s.part);
        }
    }
    m.vertex(to, t, t, v2(long, 0.0), s.mat, s.part);
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        let (p, q) = (first + 1, first + 1 + SIDES);
        m.tri(first, p + j, p + i);
        m.quad(p + i, p + j, q + j, q + i);
        m.tri(first + 1 + 2 * SIDES, q + i, q + j);
    }
}

/// Two parallel rows of stitches `gap` apart.
pub fn twin(m: &mut MeshBuffer, line: &[Contact], gap: f32) {
    stitches(m, &beside(line, gap * 0.5));
    stitches(m, &beside(line, -gap * 0.5));
}

/// Cord along a seam, half sunk into it.
pub fn piping(m: &mut MeshBuffer, mat: M, line: &[Contact], r: f32) {
    let path: Vec<Vec3> = line.iter().map(|c| c.p + c.n * r * 0.25).collect();
    if path.len() > 2 {
        tube(m, surf(mat), &path, r, 6);
    }
}

/// Raised lettering laid on a surface. `x` runs along the line, `up` across it.
pub fn letters(m: &mut MeshBuffer, mat: M, skin: &Skin, line: &str, st: &TextStyle, o: Vec3, x: Vec3, up: Vec3) {
    text_mapped(m, surf(mat), line, st, |q| {
        let at = o + x * q.x + up * q.y;
        skin.on(at).map_or(at, |c| c.p + c.n * (q.z - 0.0003))
    });
}

/// Elongated hexagon with points left and right: half length, half height, depth of the point.
pub fn hexagon(l: f32, h: f32, tip: f32) -> Vec<Vec2> {
    vec![v2(-l, 0.0), v2(-l + tip, -h), v2(l - tip, -h), v2(l, 0.0), v2(l - tip, h), v2(-l + tip, h)]
}

/// Mirror a mesh to the other side of the car, keeping the original.
pub fn both(m: &mut MeshBuffer, half: &MeshBuffer) {
    m.append(half, Mat4::IDENTITY);
    m.append(half, Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)));
}

/// Build something on its own first, so that seams can be dropped on it.
/// Added to `uv.x` of suede that is stretched and never touched: `TAUT` in bsdf_materials.wgsl.
const TAUT: f32 = 20.0;

/// The suede of this part is stretched over a panel that no hand wipes: no strokes in its nap.
pub fn taut(m: &mut MeshBuffer) {
    // Cloth along a seam counts its stitches in `uv.x` and stays as it is.
    for q in m.vertices.iter_mut().filter(|q| q.material() == svj_core::MaterialId::AlcantaraBlack as u32 && (q.uv[1] - 8.0).abs() > 0.02) {
        q.uv[0] += TAUT;
    }
}

pub fn part(f: impl FnOnce(&mut MeshBuffer)) -> MeshBuffer {
    let mut m = MeshBuffer::default();
    f(&mut m);
    m
}
