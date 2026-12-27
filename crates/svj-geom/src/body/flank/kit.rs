//! Anchoring: named points of the master cage, and fast surface lookups along one direction.
use super::super::{cabin, finish::Style, shell, side, solid, tail};
use crate::MeshBuffer;
use glam::{Mat4, UVec2, Vec2, Vec3};
use std::collections::HashMap;
use std::fmt::Write;
use svj_core::vertex::oct_decode;
use svj_core::{MaterialId, PartId};

/// Points of the master cage by name, so that parts follow when the cage is corrected.
pub struct Anchors(HashMap<&'static str, Vec3>);

impl Anchors {
    pub fn new() -> Anchors {
        let all = [
            shell::HOOD, shell::NOSE, shell::FENDER, side::DOOR, side::ROCKER, side::HAUNCH, side::BUTTRESS, cabin::ROOF, cabin::GLASS, tail::DECK, tail::TAIL,
        ];
        let point = |l: &'static str| {
            let mut w = l.strip_prefix("v ")?.split_whitespace();
            let name = w.next()?;
            let q: Vec<f32> = w.take(3).map(|x| x.parse().unwrap()).collect();
            Some((name, Vec3::from_slice(&q)))
        };
        Anchors(all.iter().flat_map(|s| s.lines()).filter_map(point).collect())
    }
    pub fn at(&self, name: &str) -> Vec3 {
        *self.0.get(name).unwrap_or_else(|| panic!("the cage has no point {name}"))
    }
    pub fn all(&self, names: &str) -> Vec<Vec3> {
        names.split_whitespace().map(|n| self.at(n)).collect()
    }
}

#[derive(Clone, Copy)]
pub struct Contact {
    pub p: Vec3,
    pub n: Vec3,
}

/// First surface met along a fixed direction, on the parts chosen at construction.
pub struct Field {
    dir: Vec3,
    u: Vec3,
    v: Vec3,
    /// Lowest cell and their number each way; `first[i]..first[i + 1]` of `ids` are the triangles in cell `i`, in their order.
    low: Vec2,
    size: UVec2,
    first: Vec<u32>,
    ids: Vec<u32>,
    /// Corners: place and packed normal.
    tris: Vec<[(Vec3, u32); 3]>,
}

const CELL: f32 = 0.02;
/// How far `on` looks for a surface, in steps of 2.5 mm.
const REACH: usize = 16;

impl Field {
    pub fn new(m: &MeshBuffer, dir: Vec3, keep: impl Fn(PartId, MaterialId) -> bool) -> Field {
        let dir = dir.normalize();
        let u = dir.any_orthonormal_vector();
        let mut f = Field { dir, u, v: dir.cross(u), low: Vec2::ZERO, size: UVec2::ZERO, first: vec![], ids: vec![], tris: vec![] };
        let mut boxes: Vec<(Vec2, Vec2)> = vec![];
        for t in m.indices.chunks_exact(3) {
            let v = [0, 1, 2].map(|k| &m.vertices[t[k] as usize]);
            if !keep(v[0].part(), MaterialId::ALL[v[0].material() as usize].0) {
                continue;
            }
            // Seen from the left, the right half could only be met through a hairline seam.
            if dir.x < -0.9 && v.iter().all(|v| v.pos().x < 0.0) {
                continue;
            }
            let q = v.map(|v| f.flat(v.pos()));
            let (lo, hi) = (q[0].min(q[1]).min(q[2]), q[0].max(q[1]).max(q[2]));
            boxes.push(((lo / CELL).floor(), (hi / CELL).floor()));
            f.tris.push(v.map(|v| (v.pos(), v.normal)));
        }
        if boxes.is_empty() {
            return f;
        }
        let (low, high) = boxes.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), b| (l.min(b.0), h.max(b.1)));
        (f.low, f.size) = (low, (high - low).as_uvec2() + 1);
        let width = f.size.x;
        let cells = |b: &(Vec2, Vec2)| {
            let (lo, hi) = ((b.0 - low).as_uvec2(), (b.1 - low).as_uvec2());
            (lo.y..=hi.y).flat_map(move |y| (lo.x..=hi.x).map(move |x| (y * width + x) as usize))
        };
        f.first = vec![0; (f.size.x * f.size.y) as usize + 1];
        boxes.iter().flat_map(cells).for_each(|c| f.first[c + 1] += 1);
        (1..f.first.len()).for_each(|c| f.first[c] += f.first[c - 1]);
        f.ids = vec![0; f.first[f.first.len() - 1] as usize];
        let mut next = f.first.clone();
        for (id, b) in boxes.iter().enumerate() {
            for c in cells(b) {
                f.ids[next[c] as usize] = id as u32;
                next[c] += 1;
            }
        }
        f
    }

    /// The triangles in the cell of a point, in their order.
    fn cell(&self, q: Vec2) -> &[u32] {
        let c = (q / CELL).floor() - self.low;
        if !(c.x >= 0.0 && c.y >= 0.0 && c.x < self.size.x as f32 && c.y < self.size.y as f32) {
            return &[];
        }
        let i = (c.y as u32 * self.size.x + c.x as u32) as usize;
        &self.ids[self.first[i] as usize..self.first[i + 1] as usize]
    }

    fn flat(&self, p: Vec3) -> Vec2 {
        Vec2::new(p.dot(self.u), p.dot(self.v))
    }

    /// The surface on the line through `p`, the hit nearest to where the direction comes from.
    pub fn try_on(&self, p: Vec3) -> Option<Contact> {
        let q = self.flat(p);
        let mut best: Option<(f32, Contact)> = None;
        for &i in self.cell(q) {
            let t = &self.tris[i as usize];
            let [a, b, c] = [0, 1, 2].map(|k| self.flat(t[k].0));
            let det = (b - a).perp_dot(c - a);
            if det.abs() < 1e-14 {
                continue;
            }
            let (s, r) = ((q - a).perp_dot(c - a) / det, (b - a).perp_dot(q - a) / det);
            if s < -1e-4 || r < -1e-4 || s + r > 1.0001 {
                continue;
            }
            let mix = |k: fn(&(Vec3, u32)) -> Vec3| k(&t[0]) * (1.0 - s - r) + k(&t[1]) * s + k(&t[2]) * r;
            let hit = mix(|x| x.0);
            let depth = hit.dot(self.dir);
            if best.is_none_or(|b| depth < b.0) {
                best = Some((depth, Contact { p: hit, n: mix(|x| oct_decode(x.1)).normalize_or(-self.dir) }));
            }
        }
        best.map(|b| b.1)
    }

    /// Just outside an edge or over a shutline, the plane of the nearest surface goes on.
    pub fn on(&self, p: Vec3) -> Contact {
        let near = |i: usize| {
            let (r, a) = (0.0025 * (1 + i / 12) as f32, (i % 12) as f32 * std::f32::consts::TAU / 12.0);
            self.try_on(p + self.u * r * a.cos() + self.v * r * a.sin()).filter(|c| c.n.dot(self.dir) < -0.15)
        };
        let c = self.try_on(p).or_else(|| (0..12 * REACH).find_map(near)).unwrap_or_else(|| panic!("no surface near {p} along {}", self.dir));
        Contact { p: p + self.dir * ((c.p - p).dot(c.n) / self.dir.dot(c.n)), n: c.n }
    }

    /// `on`, or the point itself where the surface has an opening.
    pub fn near(&self, p: Vec3) -> Vec3 {
        self.try_on(p).map_or(p, |c| c.p)
    }
}

/// A small subdivision cage put together in code.
#[derive(Default)]
pub struct Net {
    points: Vec<(String, Vec3)>,
    ops: String,
}

impl Net {
    pub fn point(&mut self, name: impl Into<String>, p: Vec3) {
        self.points.push((name.into(), p));
    }
    /// Lines of the cage language: `f`, `c`, `g`, `k`, `h`, `z`.
    pub fn ops(&mut self, lines: &str) {
        self.ops.push_str(lines);
        self.ops.push('\n');
    }
    /// Open cages face away from the car's axis. `inward` makes them face it instead.
    pub fn build(&self, out: &mut MeshBuffer, inward: bool, level: usize, style: impl Fn(&str) -> Style) {
        let shift = if inward { Vec3::X * 3.0 } else { Vec3::ZERO };
        let mut src = String::new();
        for (name, p) in &self.points {
            let q = *p - shift;
            writeln!(src, "v {name} {:.6} {:.6} {:.6}", q.x, q.y, q.z).unwrap();
        }
        src.push_str(&self.ops);
        let mut m = MeshBuffer::default();
        solid::cage(&mut m, &src, false, level, style);
        out.append(&m, Mat4::from_translation(shift));
    }
}

/// `n + 1` points spread evenly along a polyline.
pub fn spread(p: &[Vec3], n: usize) -> Vec<Vec3> {
    let total: f32 = p.windows(2).map(|w| w[0].distance(w[1])).sum();
    (0..=n)
        .map(|i| {
            let mut left = total * i as f32 / n as f32;
            for w in p.windows(2) {
                let d = w[0].distance(w[1]);
                if left <= d {
                    return w[0].lerp(w[1], left / d.max(1e-9));
                }
                left -= d;
            }
            p[p.len() - 1]
        })
        .collect()
}
