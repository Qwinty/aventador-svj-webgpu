//! Sheets of `engine_bay::loft::panel` in matte materials without the rows and columns of the fine grid that lie on the faces
//! between their neighbours.
use crate::engine_bay::loft::{panel, refined, Facets};
use crate::hardware::Surf;
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::{MaterialId as M, SurfaceVertex};

/// How far a matte sheet with fewer faces may stray from the fine one: metres, metres of slipped texture, degrees of the threads.
const OFF: f32 = 0.000_05;
const SLIP: f32 = 0.000_2;
const TURN: f32 = 1.5;
/// Rows and columns both take their share of what is allowed.
const SHARE: f32 = 0.75;

/// What is compared, as squares; of angles that of the sine.
#[derive(Clone, Copy)]
struct Limits {
    off: f32,
    tilt: f32,
    slip: f32,
    turn: f32,
}

impl Limits {
    /// None for what shines: its shading normals decide what it mirrors, so it keeps every face.
    fn of(mat: M) -> Option<Limits> {
        let tilt = match mat {
            M::CarbonTwillSatin => 0.3,
            M::AlcantaraBlack | M::RubberSeal | M::SatinBlackPlastic | M::MatteBlackCavity => 0.6,
            _ => return None,
        };
        Some(Limits { off: (OFF * SHARE).powi(2), tilt: sine(tilt), slip: (SLIP * SHARE).powi(2), turn: sine(TURN) })
    }
    /// Where the place has to be right and hardly the shading: backs and rolled edges.
    fn loose(self) -> Limits {
        Limits { tilt: sine(8.0), turn: sine(8.0), ..self }
    }
    /// Whether `v` looks the same as `on`, the point of the coarse surface next to it.
    fn hold(&self, on: &Spot, v: &Spot) -> bool {
        let near = |a: Vec3, b: Vec3, limit: f32| a.dot(b) > 0.0 && a.cross(b).length_squared() <= limit * a.length_squared();
        on.p.distance_squared(v.p) <= self.off && near(on.n, v.n, self.tilt) && on.uv.distance_squared(v.uv) <= self.slip && near(on.t, v.t, self.turn)
    }
}

fn sine(degrees: f32) -> f32 {
    (degrees * (SHARE * std::f32::consts::PI / 180.0)).powi(2)
}

/// A point of a surface as it is shaded.
#[derive(Clone, Copy)]
struct Spot {
    p: Vec3,
    n: Vec3,
    t: Vec3,
    uv: Vec2,
}

impl From<&SurfaceVertex> for Spot {
    fn from(v: &SurfaceVertex) -> Spot {
        Spot { p: v.pos(), n: v.n(), t: v.t(), uv: v.uv.into() }
    }
}

impl Spot {
    fn lerp(&self, o: &Spot, k: f32) -> Spot {
        Spot { p: self.p.lerp(o.p, k), n: self.n.lerp(o.n, k), t: self.t.lerp(o.t, k), uv: self.uv.lerp(o.uv, k) }
    }
}

/// Points across the rolled edge.
const ROLL: usize = 5;
/// Rows or columns left out side by side at most.
const MOST: usize = 24;

/// The fine sheet. Texture and tangents may still be changed.
pub struct Sheet {
    pub mesh: MeshBuffer,
    nu: usize,
    nv: usize,
    /// The rows of the front run from the last to the first, or else those of the back.
    flip: bool,
}

impl Sheet {
    pub fn new(s: Surf, rows: &[Vec<Vec3>], f: Facets, thickness: f32, front: Vec3) -> Sheet {
        let g = refined(rows, false, f);
        let mut mesh = MeshBuffer::default();
        panel(&mut mesh, s, rows, f, thickness, front);
        Sheet { flip: mesh.vertices[0].pos() != g[0][0], mesh, nu: g[0].len(), nv: g.len() }
    }

    pub fn add(&self, m: &mut MeshBuffer) {
        let (nu, nv) = (self.nu, self.nv);
        let (front, rest) = self.mesh.vertices.split_at(nu * nv);
        let (behind, roll) = rest.split_at(nu * nv);
        let round = 2 * (nu + nv) - 3;
        // Places on the front; across them, after the lines of the front itself, those of the back and of the rolled edges.
        let place = |i: usize, j: usize| &front[j * nu + i];
        let under = |i: usize, j: usize| &behind[(nv - 1 - j) * nu + i];
        let own = |j: usize| if self.flip { nv - 1 - j } else { j };
        let rolled = |a: usize, b: usize, k: usize| &roll[k % ROLL * round + if k < ROLL { a } else { b }];
        let limits = Limits::of(M::ALL[front[0].material() as usize].0);
        let Some(limits) = limits else {
            m.append(&self.mesh, glam::Mat4::IDENTITY);
            return;
        };
        let columns = thinned(nu, [nv, 2 * nv + 2 * ROLL], limits, |i, k| match k {
            k if k < nv => place(i, k),
            k if k < 2 * nv => under(i, k - nv),
            k => rolled(i, nu + nv - 2 + (nu - 1 - i), k - 2 * nv),
        }, |_, _| true);
        let n = columns.len();
        let rows = thinned(nv, [n, 2 * n + 2 * ROLL], limits, |j, k| match k {
            k if k < n => place(columns[k], j),
            k if k < 2 * n => under(columns[k - n], j),
            k => rolled(nu - 1 + own(j), 2 * nu + nv - 3 + (nv - 1 - own(j)), k - 2 * n),
        }, |from, to| {
            // A twisted face is folded along its diagonal.
            columns.windows(2).all(|c| {
                let p = |i: usize, j: usize| place(c[i], j).pos();
                (p(0, from) + p(1, to) - p(1, from) - p(0, to)).length_squared() <= 16.0 * limits.off
            })
        });
        let turned: Vec<usize> = rows.iter().rev().map(|j| nv - 1 - j).collect();
        take(m, front, nu, &columns, &rows);
        take(m, behind, nu, &columns, &turned);
        // Once round the grid, as `panel` goes.
        let rows = if self.flip { &turned } else { &rows };
        let mut edge: Vec<usize> = columns.clone();
        edge.extend(rows[1..].iter().map(|j| nu - 1 + j));
        edge.extend(columns.iter().rev().skip(1).map(|i| nu + nv - 2 + (nu - 1 - i)));
        edge.extend(rows.iter().rev().skip(1).map(|j| 2 * nu + nv - 3 + (nv - 1 - j)));
        take(m, roll, round, &edge, &[0, 1, 2, 3, 4]);
    }
}

/// `panel`, thinned.
pub fn sheet(m: &mut MeshBuffer, s: Surf, rows: &[Vec<Vec3>], f: Facets, thickness: f32, front: Vec3) {
    Sheet::new(s, rows, f, thickness, front).add(m);
}

/// The lines of `n` that have to stay: at each of the `across` places on them the others lie on the faces between. From place `front` on
/// it is back or rolled edge, where the place has to be right and hardly the shading. `fits` has a say about each pair that would be neighbours.
fn thinned<'a>(n: usize, [front, across]: [usize; 2], limits: Limits, at: impl Fn(usize, usize) -> &'a SurfaceVertex, fits: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    let loose = limits.loose();
    let spans = |from: usize, to: usize| {
        fits(from, to) && (0..across).all(|k| {
            let (a, b) = (Spot::from(at(from, k)), Spot::from(at(to, k)));
            let way = b.p - a.p;
            let limits = if k < front { &limits } else { &loose };
            (from + 1..to).all(|i| {
                let v = Spot::from(at(i, k));
                limits.hold(&a.lerp(&b, ((v.p - a.p).dot(way) / way.length_squared().max(1e-20)).clamp(0.0, 1.0)), &v)
            })
        })
    };
    let mut kept = vec![0];
    let mut from = 0;
    while from < n - 1 {
        let mut to = from + 1;
        while to + 1 < n && to + 1 - from <= MOST && spans(from, to + 1) {
            to += 1;
        }
        kept.push(to);
        from = to;
    }
    kept
}

/// Writes the chosen columns and rows of a grid `w` wide.
fn take(m: &mut MeshBuffer, grid: &[SurfaceVertex], w: usize, columns: &[usize], rows: &[usize]) {
    let (first, wide) = (m.vertices.len(), columns.len());
    m.vertices.extend(rows.iter().flat_map(|j| columns.iter().map(move |i| grid[j * w + i])));
    for j in 0..rows.len() - 1 {
        for i in 0..wide - 1 {
            let q = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| first + j * wide + i);
            for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                let p = t.map(|k| m.vertices[k].position);
                if p[0] != p[1] && p[1] != p[2] && p[0] != p[2] {
                    m.tri(t[0] as u32, t[1] as u32, t[2] as u32);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use svj_core::PartId;

    /// A sheet bent in one direction, with a crease, facing either way.
    fn bent(front: Vec3) -> Sheet {
        let rows: Vec<Vec<Vec3>> = (0..=12).map(|j| { let a = j as f32 * 0.05; [0.0, 0.1, 0.25].map(|x| Vec3::new(x, 0.2 * a.cos() + if x == 0.1 { 0.03 } else { 0.0 }, 0.2 * a.sin())).to_vec() }).collect();
        Sheet::new(Surf::new(M::SatinBlackPlastic, PartId::ShellStatic), &rows, Facets { ru: 0.004, rv: 0.004, step: 0.01 }, 0.002, front)
    }

    #[test]
    fn closed_and_where_it_was() {
        for front in [Vec3::Y, -Vec3::Y] {
            let fine = bent(front);
            let mut m = MeshBuffer::default();
            fine.add(&mut m);
            m.validate().unwrap();
            assert!(m.indices.len() * 3 < fine.mesh.indices.len(), "{} of {}", m.indices.len(), fine.mesh.indices.len());
            // Every edge has a face on both sides, going by the places.
            let mut edges = std::collections::HashMap::new();
            for t in m.indices.chunks_exact(3) {
                let p = [0, 1, 2].map(|k| m.vertices[t[k] as usize].position.map(|x| (x * 1e6).round() as i64));
                (0..3).for_each(|k| *edges.entry((p[k], p[(k + 1) % 3])).or_insert(0) += 1);
            }
            assert!(edges.iter().all(|((a, b), n)| edges.get(&(*b, *a)) == Some(n)), "open");
            // Its vertices lie near the coarse faces.
            for v in &fine.mesh.vertices {
                let far = m.indices.chunks_exact(3).map(|t| {
                    let [a, b, c] = [0, 1, 2].map(|k| m.vertices[t[k] as usize].pos());
                    let n = (b - a).cross(c - a).normalize();
                    let out = [(a, b), (b, c), (c, a)].iter().map(|(p, q)| (*q - *p).cross(v.pos() - *p).dot(n) / p.distance(*q)).fold(0.0f32, |far, side| far.max(-side));
                    (v.pos() - a).dot(n).abs().max(out)
                });
                assert!(far.fold(f32::MAX, f32::min) < 0.000_06);
            }
        }
    }
}
