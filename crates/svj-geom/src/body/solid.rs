//! Building blocks for everything that is not the master surface: thick curved plates, bevelled
//! prisms, tubes, turned parts, cups behind openings, honeycomb mesh.
use super::finish::{finish, Style};
use super::subd::Cage;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::{MaterialId, PartId};

const PLATE_LEVEL: usize = 3;

/// A curved plate from an open cage: the authored side is the outer face, `thickness` goes inwards.
pub fn plate(out: &mut MeshBuffer, src: &str, mirror: bool, thickness: f32, bevel: f32, mat: MaterialId, part: PartId) {
    let style = Style { flange: thickness - bevel, open_bevel: bevel, deep: mat, skin: Some((thickness, mat)), ..Style::panel(part, mat) };
    cage(out, src, mirror, PLATE_LEVEL, |_| style);
}

/// A cage of its own, closed or open.
pub fn cage(out: &mut MeshBuffer, src: &str, mirror: bool, level: usize, style: impl Fn(&str) -> Style) {
    let c = Cage::parse(&[src], mirror);
    let styles: Vec<Style> = c.groups.iter().map(|g| style(g)).collect();
    finish(&c.refine(level), &c.holes, &styles, out);
}

/// Build the left part, add it and its mirror image.
pub fn pair(out: &mut MeshBuffer, parts: (PartId, PartId), build: impl FnOnce(&mut MeshBuffer)) {
    let mut m = MeshBuffer::default();
    build(&mut m);
    m.set_part(parts.0);
    out.append(&m, Mat4::IDENTITY);
    m.set_part(parts.1);
    out.append(&m, Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)));
}

/// Same, for a part shared by both sides.
pub fn both(out: &mut MeshBuffer, part: PartId, build: impl FnOnce(&mut MeshBuffer)) {
    pair(out, (part, part), build);
}

/// A flat frame: `at(u, v, d)` is `d` metres in front of it.
#[derive(Clone, Copy)]
pub struct Plane {
    pub o: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    pub n: Vec3,
}

impl Plane {
    /// `u` along `right`, normal towards `front`.
    pub fn new(o: Vec3, right: Vec3, front: Vec3) -> Plane {
        let n = front.normalize();
        let u = (right - n * right.dot(n)).normalize();
        Plane { o, u, v: n.cross(u), n }
    }
    pub fn at(&self, u: f32, v: f32, d: f32) -> Vec3 {
        self.o + self.u * u + self.v * v + self.n * d
    }
    pub fn uv(&self, p: Vec3) -> Vec2 {
        Vec2::new((p - self.o).dot(self.u), (p - self.o).dot(self.v))
    }
    pub fn shifted(&self, d: f32) -> Plane {
        Plane { o: self.o + self.n * d, ..*self }
    }
}

pub fn quad(out: &mut MeshBuffer, p: [Vec3; 4], mat: MaterialId, part: PartId) {
    let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or(Vec3::Y);
    let t = (p[1] - p[0]).normalize_or(Vec3::X);
    let b = n.cross(t);
    let i = p.map(|q| out.vertex(q, n, t, Vec2::new((q - p[0]).dot(t), (q - p[0]).dot(b)), mat, part));
    out.quad(i[0], i[1], i[2], i[3]);
}

/// Flat polygon, any winding-consistent simple outline, facing its right-hand normal.
pub fn polygon(out: &mut MeshBuffer, p: &[Vec3], mat: MaterialId, part: PartId) {
    let n = area_normal(p);
    let t = (p[1] - p[0]).normalize_or(Vec3::X);
    let b = n.cross(t);
    let flat: Vec<Vec2> = p.iter().map(|q| Vec2::new((*q - p[0]).dot(t), (*q - p[0]).dot(b))).collect();
    let ids: Vec<u32> = p.iter().zip(&flat).map(|(q, uv)| out.vertex(*q, n, t, *uv, mat, part)).collect();
    for [a, b, c] in ears(&flat) {
        out.tri(ids[a], ids[b], ids[c]);
    }
}

pub fn area_normal(p: &[Vec3]) -> Vec3 {
    (1..p.len() - 1).map(|i| (p[i] - p[0]).cross(p[i + 1] - p[0])).sum::<Vec3>().normalize_or(Vec3::Y)
}

/// Ear clipping of a counter-clockwise outline.
fn ears(p: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..p.len()).collect();
    let mut out = vec![];
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (p[left[(i + n - 1) % n]], p[left[i]], p[left[(i + 1) % n]]);
            let inside = |q: Vec2| (b - a).perp_dot(q - a) > 0.0 && (c - b).perp_dot(q - b) > 0.0 && (a - c).perp_dot(q - c) > 0.0;
            (b - a).perp_dot(c - b) > 0.0 && !left.iter().any(|&j| inside(p[j]))
        });
        let i = ear.unwrap_or(0);
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    out.push([left[0], left[1], left[2]]);
    out
}

/// Outline moved inwards by `d` in its own plane.
pub fn inset(p: &[Vec3], d: f32) -> Vec<Vec3> {
    let n = area_normal(p);
    let k = p.len();
    (0..k)
        .map(|i| {
            let (a, b) = ((p[i] - p[(i + k - 1) % k]).normalize_or_zero(), (p[(i + 1) % k] - p[i]).normalize_or_zero());
            let (ma, mb) = (n.cross(a), n.cross(b));
            let m = (ma + mb).normalize_or(ma);
            p[i] + m * (d / m.dot(ma).max(0.35))
        })
        .collect()
}

/// Bevelled prism: the outline is its front face (right-hand normal), `depth` goes behind it.
pub fn prism(out: &mut MeshBuffer, p: &[Vec3], depth: f32, bevel: f32, mat: MaterialId, part: PartId) {
    let n = area_normal(p);
    let top = inset(p, bevel);
    polygon(out, &top, mat, part);
    let back: Vec<Vec3> = inset(p, bevel).iter().rev().map(|q| *q - n * depth).collect();
    polygon(out, &back, mat, part);
    let down = |q: &[Vec3], d: f32| -> Vec<Vec3> { q.iter().map(|q| *q - n * d).collect() };
    for (a, b) in [(top.clone(), down(p, bevel)), (down(p, bevel), down(p, depth - bevel)), (down(p, depth - bevel), down(&top, depth))] {
        for i in 0..p.len() {
            let j = (i + 1) % p.len();
            quad(out, [a[i], b[i], b[j], a[j]], mat, part);
        }
    }
}

/// Dark recess behind an opening: walls from `ring` going back by `depth`, narrowed by `narrow`,
/// and a floor. The ring has its right-hand normal towards the viewer.
pub fn cup(out: &mut MeshBuffer, ring: &[Vec3], depth: Vec3, narrow: f32, wall: MaterialId, floor: MaterialId, part: PartId) {
    let deep: Vec<Vec3> = inset(ring, narrow).iter().map(|p| *p + depth).collect();
    for i in 0..ring.len() {
        let j = (i + 1) % ring.len();
        quad(out, [ring[j], ring[i], deep[i], deep[j]], wall, part);
    }
    polygon(out, &deep, floor, part);
}

/// Smooth skin over rings of equal length. Rings go around, sections go along; closed rings wrap.
pub fn loft(out: &mut MeshBuffer, rings: &[Vec<Vec3>], closed: bool, mat: MaterialId, part: PartId) {
    let (m, k) = (rings.len(), rings[0].len());
    let at = |i: usize, j: usize| rings[i][j % k];
    let cols = if closed { k + 1 } else { k };
    let mut ids = vec![];
    let mut along = vec![0.0; cols];
    for i in 0..m {
        let mut around = 0.0;
        for j in 0..cols {
            if i > 0 {
                along[j] += at(i, j).distance(at(i - 1, j));
            }
            if j > 0 {
                around += at(i, j).distance(at(i, j - 1));
            }
            let dv = at((i + 1).min(m - 1), j) - at(i.saturating_sub(1), j);
            let (a, b) = if closed { (at(i, j + k - 1), at(i, j + 1)) } else { (at(i, j.saturating_sub(1)), at(i, (j + 1).min(k - 1))) };
            let n = (b - a).cross(dv).normalize_or(Vec3::Y);
            ids.push(out.vertex(at(i, j), n, dv.normalize_or(Vec3::X), Vec2::new(along[j], around), mat, part));
        }
    }
    for i in 0..m - 1 {
        for j in 0..cols - 1 {
            let q = |a: usize, b: usize| ids[a * cols + b];
            out.quad(q(i, j), q(i, j + 1), q(i + 1, j + 1), q(i + 1, j));
        }
    }
}

fn ring(c: Vec3, axis: Vec3, up: Vec3, r: f32, segs: usize) -> Vec<Vec3> {
    let u = (up - axis * up.dot(axis)).normalize_or(axis.any_orthonormal_vector());
    let v = axis.cross(u);
    (0..segs).map(|i| (i as f32 / segs as f32 * std::f32::consts::TAU).sin_cos()).map(|(s, c2)| c + (u * c2 + v * s) * r).collect()
}

/// Round bar along a path, with flat ends.
pub fn tube(out: &mut MeshBuffer, path: &[Vec3], r: f32, segs: usize, mat: MaterialId, part: PartId) {
    let k = path.len();
    let dir = |i: usize| (path[(i + 1).min(k - 1)] - path[i.saturating_sub(1)]).normalize();
    let up = dir(0).any_orthonormal_vector();
    let rings: Vec<Vec<Vec3>> = (0..k).map(|i| ring(path[i], dir(i), up, r, segs)).collect();
    loft(out, &rings, true, mat, part);
    polygon(out, &rings[k - 1], mat, part);
    polygon(out, &rings[0].iter().rev().copied().collect::<Vec<_>>(), mat, part);
}

/// Honeycomb of real bars inside `outline`, on a plane. `pitch` is the distance between cells.
pub struct Honeycomb {
    pub pitch: f32,
    pub bar: f32,
    pub depth: f32,
}

impl Honeycomb {
    pub fn build(&self, out: &mut MeshBuffer, pl: Plane, outline: &[Vec3], mat: MaterialId, part: PartId) {
        let poly: Vec<Vec2> = outline.iter().map(|p| pl.uv(*p)).collect();
        let (lo, hi) = poly.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let side = self.pitch / 3f32.sqrt();
        let row = side * 1.5;
        let (r0, r1) = ((lo.y / row).floor() as i32 - 1, (hi.y / row).ceil() as i32 + 1);
        let (c0, c1) = ((lo.x / self.pitch).floor() as i32 - 2, (hi.x / self.pitch).ceil() as i32 + 1);
        for r in r0..=r1 {
            for c in c0..=c1 {
                let o = Vec2::new((c as f32 + 0.5 * (r & 1) as f32) * self.pitch, r as f32 * row);
                // Three of the six sides; the neighbours own the others.
                let corner = |k: i32| o + Vec2::from_angle((k as f32 + 0.5) * std::f32::consts::FRAC_PI_3) * side;
                for k in 0..3 {
                    let (from, to) = (corner(k - 1), corner(k));
                    for (a, b) in clip(from, to, &poly) {
                        // A piece across a corner of the outline meets no other bar and would float.
                        if a != from && b != to {
                            continue;
                        }
                        self.bar(out, pl, a, b, mat, part);
                    }
                }
            }
        }
    }

    fn bar(&self, out: &mut MeshBuffer, pl: Plane, a: Vec2, b: Vec2, mat: MaterialId, part: PartId) {
        let d = (b - a).normalize_or(Vec2::X);
        let (w, e) = (d.perp() * self.bar * 0.5, d * self.bar * 0.28);
        let (a, b) = (a - e, b + e);
        let p = |q: Vec2, z: f32| pl.at(q.x, q.y, z);
        let slope = d.perp() * self.bar * 0.18;
        quad(out, [p(a - w + slope, 0.0), p(b - w + slope, 0.0), p(b + w - slope, 0.0), p(a + w - slope, 0.0)], mat, part);
        quad(out, [p(a - w, -self.depth), p(b - w, -self.depth), p(b - w + slope, 0.0), p(a - w + slope, 0.0)], mat, part);
        quad(out, [p(b + w, -self.depth), p(a + w, -self.depth), p(a + w - slope, 0.0), p(b + w - slope, 0.0)], mat, part);
    }
}

/// Pieces of segment ab inside a simple polygon.
fn clip(a: Vec2, b: Vec2, poly: &[Vec2]) -> Vec<(Vec2, Vec2)> {
    let mut t = vec![0.0, 1.0];
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        let den = (b - a).perp_dot(q - p);
        if den.abs() > 1e-12 {
            let (s, r) = ((p - a).perp_dot(q - p) / den, (p - a).perp_dot(b - a) / den);
            if s > 0.0 && s < 1.0 && (0.0..=1.0).contains(&r) {
                t.push(s);
            }
        }
    }
    t.sort_by(f32::total_cmp);
    let inside = |p: Vec2| {
        (0..poly.len()).fold(false, |c, i| {
            let (u, v) = (poly[i], poly[(i + 1) % poly.len()]);
            c ^ ((u.y > p.y) != (v.y > p.y) && p.x < (v.x - u.x) * (p.y - u.y) / (v.y - u.y) + u.x)
        })
    };
    t.windows(2).filter(|w| w[1] - w[0] > 1e-3 && inside(a.lerp(b, (w[0] + w[1]) * 0.5))).map(|w| (a.lerp(b, w[0]), a.lerp(b, w[1]))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solids_enclose_positive_volume() {
        let square = [Vec3::ZERO, Vec3::X, Vec3::ONE.with_z(0.0), Vec3::Y];
        let volume = |m: &MeshBuffer| -> f32 {
            m.indices.chunks(3).map(|t| { let p = |i: usize| m.vertices[t[i] as usize].pos(); p(0).dot(p(1).cross(p(2))) / 6.0 }).sum()
        };
        let mut m = MeshBuffer::default();
        prism(&mut m, &square, 0.2, 0.01, MaterialId::GlossBlack, PartId::ShellStatic);
        assert!((volume(&m) - 0.2).abs() < 0.01);
        let mut m = MeshBuffer::default();
        tube(&mut m, &[Vec3::ZERO, Vec3::Z], 0.1, 32, MaterialId::GlossBlack, PartId::ShellStatic);
        assert!((volume(&m) - 0.0312).abs() < 0.001, "{}", volume(&m));
    }
}
