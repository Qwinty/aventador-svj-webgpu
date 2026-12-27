//! A moulded or pressed sheet with clean openings: the smooth skin is cut along the outline of every
//! opening, and a rounded rim with walls and a floor is set into the cut.
use crate::body::trace::Trace;
use crate::hardware::{area, circle, grid, offset, triangulate, Surf};
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::vertex::SurfaceVertex;

/// Sheet over the (x, z) plane, seen from above or, for the lid, from below.
pub struct Sheet {
    skin: MeshBuffer,
    trace: Trace,
    /// +1 seen from above, -1 from below.
    up: f32,
    cuts: Vec<Vec<Vec2>>,
}

/// Rim and walls of an opening.
#[derive(Clone, Copy)]
pub struct Rim {
    /// Radius of the rounded edge.
    pub round: f32,
    /// How far the edge stands proud of the sheet.
    pub proud: f32,
    /// How much narrower the floor is than the opening.
    pub draft: f32,
}

impl Sheet {
    pub fn new(skin: MeshBuffer, up: f32) -> Sheet {
        Sheet { trace: Trace::new(&skin), skin, up, cuts: vec![] }
    }

    /// Point of the uncut sheet at (x, z).
    pub fn at(&self, q: Vec2) -> Vec3 {
        self.trace.along(Vec3::new(q.x, 0.65 + self.up, q.y), Vec3::Y * -self.up)
    }

    /// Direction in which the sheet is seen at (x, z).
    pub fn normal(&self, q: Vec2) -> Vec3 {
        let d = 0.004;
        let [e, w, n, s] = [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y].map(|v| self.at(q + v * d));
        let v = (n - s).cross(e - w).normalize();
        if v.y * self.up < 0.0 { -v } else { v }
    }

    /// Takes a counter-clockwise outline out of the sheet, in convex pieces.
    fn cut(&mut self, o: &[Vec2]) {
        let n = o.len();
        if (0..n).all(|i| (o[(i + 1) % n] - o[i]).perp_dot(o[(i + 2) % n] - o[(i + 1) % n]) > -1e-8) {
            self.cuts.push(o.to_vec());
        } else {
            let (p, tris) = triangulate(o, &[]);
            self.cuts.extend(tris.iter().map(|t| t.map(|k| p[k as usize]).to_vec()).filter(|t| area(t) > 1e-10));
        }
    }

    /// Opening with a rounded rim, walls and a floor at height `depth(x, z)`.
    pub fn well(&mut self, m: &mut MeshBuffer, outline: &[Vec2], rim: Rim, wall: Surf, floor: Surf, depth: &dyn Fn(Vec2) -> f32) {
        let mut o = outline.to_vec();
        if area(&o) < 0.0 {
            o.reverse();
        }
        let o = dense(&o);
        self.cut(&o);
        let (r, h) = (rim.round, rim.proud);
        // Outwards from the cut, and up from the sheet.
        let top = [(r * 1.4, -h - 0.0002), (r * 0.9, h * 0.55), (r * 0.4, h), (-r * 0.15, h - r * 0.10), (-r * 0.62, h - r * 0.42), (-r * 0.85, h - r)];
        let foot = r * 0.6;
        let deep = [(-r * 0.85 - rim.draft, foot), (-r * 0.85 - rim.draft - foot * 0.3, foot * 0.3), (-r * 0.85 - rim.draft - foot, 0.0)];
        let sheet = self.up;
        let ground = |q: Vec2, own: f32| {
            let f = depth(q);
            // Never through the sheet at a shallow end.
            if (own - f) * sheet < r + foot { own - sheet * (r + foot) } else { f }
        };
        let mut rows: Vec<Vec<Vec3>> = vec![];
        for (d, y) in top {
            rows.push(offset(&o, d).into_iter().map(|q| self.at(q) + Vec3::Y * (y * sheet)).collect());
        }
        for (d, y) in deep {
            rows.push(offset(&o, d).into_iter().map(|q| Vec3::new(q.x, ground(q, self.at(q).y) + y * sheet, q.y)).collect());
        }
        if sheet > 0.0 {
            rows.iter_mut().for_each(|r| r.reverse());
        }
        let n = rows[0].len();
        let mut s = vec![0.0; n + 1];
        for i in 0..n {
            s[i + 1] = s[i] + rows[0][i].distance(rows[0][(i + 1) % n]);
        }
        let mut t = vec![0.0; rows.len()];
        for j in 1..rows.len() {
            t[j] = t[j - 1] + rows[j - 1][0].distance(rows[j][0]);
        }
        grid(m, wall, n, rows.len(), true, |i, j| (rows[j][i % n], Vec2::new(s[i], t[j])));
        let last: Vec<Vec2> = rows[rows.len() - 1].iter().map(|q| Vec2::new(q.x, q.z)).collect();
        let (mut pts, mut tris) = triangulate(&last, &[]);
        turn_slivers(&pts, &mut tris);
        while split_long(&mut pts, &mut tris) {}
        let first: Vec<u32> = pts
            .iter()
            .map(|q| {
                let y = |q: Vec2| ground(q, self.at(q).y);
                let e = 0.002;
                let nrm = Vec3::new(y(*q - Vec2::X * e) - y(*q + Vec2::X * e), 2.0 * e, y(*q - Vec2::Y * e) - y(*q + Vec2::Y * e)).normalize() * sheet;
                m.vertex(Vec3::new(q.x, y(*q), q.y), nrm, Vec3::X, *q, floor.mat, floor.part)
            })
            .collect();
        for [a, b, c] in tris {
            let [a, b, c] = [a, b, c].map(|k| first[k as usize]);
            if sheet > 0.0 { m.tri(a, c, b) } else { m.tri(a, b, c) }
        }
    }

    /// Round opening.
    pub fn hole(&mut self, m: &mut MeshBuffer, c: Vec2, r: f32, depth: f32, wall: Surf, floor: Surf) {
        let y = self.at(c).y - depth * self.up;
        self.well(m, &circle(c, r, 20), Rim { round: (r * 0.25).min(0.0012), proud: 0.0002, draft: 0.0002 }, wall, floor, &|_| y);
    }

    /// Adds the sheet without its openings.
    pub fn write(self, m: &mut MeshBuffer) {
        let boxes: Vec<(Vec2, Vec2)> = self.cuts.iter().map(|c| c.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), q| (a.min(*q), b.max(*q)))).collect();
        let base = m.vertices.len() as u32;
        m.vertices.extend_from_slice(&self.skin.vertices);
        for t in self.skin.indices.chunks_exact(3) {
            let own = [0, 1, 2].map(|k| self.skin.vertices[t[k] as usize]);
            let flat = own.map(|v| Vec2::new(v.position[0], v.position[2]));
            let (lo, hi) = (flat[0].min(flat[1]).min(flat[2]), flat[0].max(flat[1]).max(flat[2]));
            let near: Vec<usize> = (0..self.cuts.len()).filter(|&i| boxes[i].0.cmple(hi).all() && boxes[i].1.cmpge(lo).all()).collect();
            let whole = vec![own.map(|v| Corner::of(&v)).to_vec()];
            let left = near.iter().fold(whole, |pieces, &i| pieces.into_iter().flat_map(|q| outside(q, &self.cuts[i])).collect());
            // Untouched by any cut.
            if near.is_empty() || (left.len() == 1 && left[0].len() == 3 && (0..3).all(|k| left[0][k].p == own[k].pos())) {
                m.tri(base + t[0], base + t[1], base + t[2]);
                continue;
            }
            for q in left {
                let size: f32 = (1..q.len() - 1).map(|i| (q[i].p - q[0].p).cross(q[i + 1].p - q[0].p).length()).sum();
                if size < 2e-8 {
                    continue;
                }
                let v = own[0];
                let ids: Vec<u32> = q
                    .iter()
                    .map(|c| {
                        m.vertices.push(SurfaceVertex { position: c.p.to_array(), normal: svj_core::vertex::oct_encode(c.n.normalize()), uv: c.uv.to_array(), ..v });
                        m.vertices.len() as u32 - 1
                    })
                    .collect();
                for i in 1..ids.len() - 1 {
                    if (q[i].p - q[0].p).cross(q[i + 1].p - q[0].p).length() > 2e-9 {
                        m.tri(ids[0], ids[i], ids[i + 1]);
                    }
                }
            }
        }
    }
}

/// Longest piece of an outline, and longest side of a triangle in a floor: short enough to follow the sheet.
const STEP: f32 = 0.0120;

/// Outline with its long sides divided.
fn dense(o: &[Vec2]) -> Vec<Vec2> {
    let n = o.len();
    let side = |i: usize| {
        let (a, b) = (o[i], o[(i + 1) % n]);
        let k = (a.distance(b) / STEP).ceil().max(1.0) as usize;
        (0..k).map(move |j| a.lerp(b, j as f32 / k as f32))
    };
    (0..n).flat_map(side).collect()
}

/// Points in a row on a straight side give triangles without any width, and these would stand on end where the
/// floor bends. Each gives its long side to the triangle behind it.
fn turn_slivers(pts: &[Vec2], tris: &mut [[u32; 3]]) {
    let at = |i: u32| pts[i as usize];
    // Turned so that the longest side runs from the third point to the first; whether it has no width.
    let turned = |t: &[u32; 3]| {
        let side = |r: usize| at(t[r]).distance(at(t[(r + 2) % 3]));
        let r = (0..3).max_by(|&r, &s| side(r).total_cmp(&side(s))).unwrap();
        let [a, b, c] = [0, 1, 2].map(|k| t[(r + k) % 3]);
        let long = at(c) - at(a);
        ([a, b, c], (at(b) - at(a)).perp_dot(long).abs() < long.length() * 2e-5)
    };
    loop {
        // Only where both halves come out as proper triangles: there is one narrow triangle less every time.
        let next = (0..tris.len()).find_map(|i| {
            let ([a, b, c], narrow) = turned(&tris[i]);
            let j = narrow.then(|| tris.iter().position(|o| (0..3).any(|k| o[k] == a && o[(k + 1) % 3] == c)))??;
            let d = *tris[j].iter().find(|&&k| k != a && k != c)?;
            let halves = [[a, b, d], [b, c, d]];
            halves.iter().all(|t| !turned(t).1).then_some((i, j, halves))
        });
        let Some((i, j, halves)) = next else { return };
        (tris[i], tris[j]) = (halves[0], halves[1]);
    }
}

/// Halves every side longer than the walls' own steps, in all triangles that share it. False once there is none.
fn split_long(pts: &mut Vec<Vec2>, tris: &mut Vec<[u32; 3]>) -> bool {
    let mut middle = std::collections::HashMap::new();
    let mut out = vec![];
    for t in tris.iter() {
        let half: Vec<Option<u32>> = (0..3)
            .map(|k| {
                let (a, b) = (t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]));
                let (p, q) = (pts[a as usize], pts[b as usize]);
                (p.distance(q) > STEP * 1.6).then(|| {
                    *middle.entry((a, b)).or_insert_with(|| {
                        pts.push((p + q) * 0.5);
                        pts.len() as u32 - 1
                    })
                })
            })
            .collect();
        // Turn the triangle until its divided sides come first.
        let n = half.iter().flatten().count();
        let r = (0..3).find(|&r| (0..n).all(|k| half[(r + k) % 3].is_some())).unwrap_or(0);
        let [a, b, c] = [0, 1, 2].map(|k| t[(r + k) % 3]);
        let h = |k: usize| half[(r + k) % 3].unwrap();
        match n {
            0 => out.push([a, b, c]),
            1 => out.extend([[a, h(0), c], [h(0), b, c]]),
            2 => out.extend([[h(0), b, h(1)], [a, h(0), h(1)], [a, h(1), c]]),
            _ => out.extend([[a, h(0), h(2)], [h(0), b, h(1)], [h(2), h(1), c], [h(0), h(1), h(2)]]),
        }
    }
    *tris = out;
    !middle.is_empty()
}

#[derive(Clone, Copy)]
struct Corner {
    p: Vec3,
    n: Vec3,
    uv: Vec2,
}

impl Corner {
    fn of(v: &SurfaceVertex) -> Corner {
        Corner { p: v.pos(), n: v.n(), uv: Vec2::from(v.uv) }
    }
    fn mix(&self, o: &Corner, t: f32) -> Corner {
        Corner { p: self.p.lerp(o.p, t), n: self.n.lerp(o.n, t), uv: self.uv.lerp(o.uv, t) }
    }
}

/// What is left of a convex piece outside a counter-clockwise convex outline, in convex pieces.
fn outside(piece: Vec<Corner>, hole: &[Vec2]) -> Vec<Vec<Corner>> {
    let mut out = vec![];
    let mut rest = piece.clone();
    for i in 0..hole.len() {
        let (a, b) = (hole[i], hole[(i + 1) % hole.len()]);
        // Positive inside.
        let side = |c: &Corner| (b - a).perp_dot(Vec2::new(c.p.x, c.p.z) - a);
        let part = |keep: f32| -> Vec<Corner> {
            let mut q = vec![];
            for k in 0..rest.len() {
                let (c, d) = (&rest[k], &rest[(k + 1) % rest.len()]);
                let (s, t) = (side(c) * keep, side(d) * keep);
                if s >= 0.0 {
                    q.push(*c);
                }
                if (s > 0.0 && t < 0.0) || (s < 0.0 && t > 0.0) {
                    q.push(c.mix(d, s / (s - t)));
                }
            }
            q
        };
        let (off, inner) = (part(-1.0), part(1.0));
        if off.len() > 2 {
            out.push(off);
        }
        if inner.len() < 3 {
            // Nothing lies inside: keep the piece as it was.
            return vec![piece];
        }
        rest = inner;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use svj_core::{MaterialId, PartId};

    #[test]
    fn a_cut_takes_out_its_own_area() {
        let mut skin = MeshBuffer::default();
        let s = Surf::new(MaterialId::SatinBlackPlastic, PartId::ShellStatic);
        grid(&mut skin, s, 21, 21, false, |i, j| (Vec3::new(j as f32 * 0.05, 0.6, i as f32 * 0.05), Vec2::ZERO));
        let hole = circle(Vec2::new(0.51, 0.47), 0.2, 40);
        let mut sheet = Sheet::new(skin, 1.0);
        sheet.cut(&hole);
        let mut m = MeshBuffer::default();
        sheet.write(&mut m);
        let up: f32 = m.indices.chunks(3).map(|t| { let p = |k: usize| m.vertices[t[k] as usize].pos(); (p(1) - p(0)).cross(p(2) - p(0)).y * 0.5 }).sum();
        assert!((up - (1.0 - area(&hole))).abs() < 1e-4, "{up}");
    }
}
