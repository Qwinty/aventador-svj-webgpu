//! Takes out triangles nobody can ever see: those that lie wholly inside another closed solid of the same part.
//!
//! Generators build a part as a union of overlapping solids: a bolt sunk in a plate, a rib that starts inside a tube.
//! What is inside stays inside in every pose, opening and view, because one part moves and disappears as one, and no
//! light gets there. Nothing else is touched: every triangle that stays keeps its corners.
//!
//! Not for parts that turn to glass in the look inside (`GlassShell`, `GlassCasing`), and not for what lies in a solid of
//! glass or in one that is inside out (a room seen from within): all that is left as it is.
use crate::MeshBuffer;
use glam::{DVec2, DVec3, Mat4, Vec3, Vec3A};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use svj_core::{MaterialId as M, PartId, SurfaceVertex, XrayRole};

type Tri = [DVec3; 3];

/// How deep inside a triangle has to lie. Surfaces that touch, and two solids in one place, both stay.
const DEEP: f64 = 2e-5;

/// Materials one looks through.
const CLEAR: [M; 8] = [M::WindowGlass, M::WindowGlassTinted, M::DoorGlass, M::EngineGlass, M::LampLensClear, M::LampLensRed, M::LampCell, M::ProjectorLens];

/// Places are many and nobody chooses them to collide: the standard hash costs more than all the geometry here.
#[derive(Default)]
struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 29)
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|&b| self.write_u64(b as u64));
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(23) ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

/// A piece of surface connected by shared edges.
struct Solid {
    part: PartId,
    tris: Vec<u32>,
    lo: DVec3,
    hi: DVec3,
    /// Closed, opaque and with its faces outwards: hides what is in it.
    hides: bool,
    volume: f64,
}

/// A closed solid sorted into columns along its shortest side, to count what a ray that way goes through. That side
/// becomes X here: `turn` says how often the axes move on by one.
struct Columns {
    turn: usize,
    tris: Vec<Tri>,
    /// Lowest and highest corner of each triangle.
    bounds: Vec<[DVec3; 2]>,
    /// The triangles of all columns one after another, and where each column starts.
    cells: Vec<u32>,
    starts: Vec<u32>,
    n: usize,
    lo: DVec2,
    size: DVec2,
}

impl Columns {
    fn new(s: &Solid, all: &[Tri]) -> Self {
        let long = s.hi - s.lo;
        let turn = if long.x <= long.y && long.x <= long.z { 0 } else { 1 + (long.z < long.y) as usize };
        let tris: Vec<Tri> = s.tris.iter().map(|&t| all[t as usize].map(|p| turned(p, turn))).collect();
        let n = ((tris.len() as f64).sqrt() * 0.6).ceil().clamp(1.0, 64.0) as usize;
        let lo = flat(turned(s.lo, turn));
        let size = ((flat(turned(s.hi, turn)) - lo) / n as f64).max(DVec2::splat(1e-9));
        let bounds = tris.iter().map(bounds).collect();
        let mut c = Self { turn, tris, bounds, cells: Vec::new(), starts: vec![0; n * n + 1], n, lo, size };
        let ranges: Vec<_> = c.tris.iter().map(|t| c.range(t)).collect();
        let each = |f: &mut dyn FnMut(usize, u32)| {
            for (i, [a, b]) in ranges.iter().enumerate() {
                for y in a[0]..=b[0] {
                    (a[1]..=b[1]).for_each(|x| f(y * n + x, i as u32));
                }
            }
        };
        each(&mut |cell, _| c.starts[cell + 1] += 1);
        for i in 0..n * n {
            c.starts[i + 1] += c.starts[i];
        }
        let mut at = c.starts.clone();
        c.cells = vec![0; c.starts[n * n] as usize];
        each(&mut |cell, i| {
            c.cells[at[cell] as usize] = i;
            at[cell] += 1;
        });
        c
    }

    fn column(&self, y: usize, x: usize) -> &[u32] {
        let i = y * self.n + x;
        &self.cells[self.starts[i] as usize..self.starts[i + 1] as usize]
    }

    fn cell(&self, p: DVec2) -> [usize; 2] {
        let q = (p - self.lo) / self.size;
        [q.x, q.y].map(|c| (c.max(0.0) as usize).min(self.n - 1))
    }

    fn range(&self, t: &Tri) -> [[usize; 2]; 2] {
        let p = t.map(flat);
        [self.cell(p[0].min(p[1]).min(p[2])), self.cell(p[0].max(p[1]).max(p[2]))]
    }

    fn inside(&self, p: DVec3) -> bool {
        // Off the lattice the generators work on, so that no ray runs along an edge.
        let q = flat(p) + DVec2::new(1.37e-7, 0.83e-7);
        let [y, x] = self.cell(q);
        let hits = self.column(y, x).iter().filter(|&&i| {
            let [lo, hi] = &self.bounds[i as usize];
            if hi.x < p.x || q.x < lo.y || q.x > hi.y || q.y < lo.z || q.y > hi.z {
                return false;
            }
            let t = &self.tris[i as usize];
            let [a, b, c] = t.map(flat);
            let (u, v, w) = (side(b, c, q), side(c, a, q), side(a, b, q));
            if !((u > 0.0 && v > 0.0 && w > 0.0) || (u < 0.0 && v < 0.0 && w < 0.0)) {
                return false;
            }
            (t[0].x * u + t[1].x * v + t[2].x * w) / (u + v + w) > p.x
        });
        hits.count() % 2 == 1
    }

    /// Whether the whole triangle is inside, with room to spare on both faces.
    fn holds(&self, t: &Tri) -> bool {
        let t = &t.map(|p| turned(p, self.turn));
        let deep = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero() * DEEP;
        let middle = (t[0] + t[1] + t[2]) / 3.0;
        if !self.inside(middle + deep) || !self.inside(middle - deep) {
            return false;
        }
        // Its middle is inside, so all of it is, unless it meets the skin somewhere.
        let [from, to] = self.range(t);
        let [lo, hi] = bounds(t);
        let free = |i: usize| self.bounds[i][0].cmpgt(hi).any() || self.bounds[i][1].cmplt(lo).any() || !cross(t, &self.tris[i]);
        let rows = from[0]..=to[0];
        // The columns of a row lie one after another. A long triangle meets the same ones again and again: then rather each once.
        let row = |y: usize| self.starts[y * self.n + from[1]] as usize..self.starts[y * self.n + to[1] + 1] as usize;
        if rows.clone().map(|y| row(y).len()).sum::<usize>() > self.tris.len() {
            return (0..self.tris.len()).all(free);
        }
        rows.flat_map(|y| &self.cells[row(y)]).all(|&i| free(i as usize))
    }
}

fn bounds(t: &Tri) -> [DVec3; 2] {
    [t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2])]
}

fn turned(p: DVec3, by: usize) -> DVec3 {
    let p = p.to_array();
    DVec3::new(p[by], p[(by + 1) % 3], p[(by + 2) % 3])
}

fn flat(p: DVec3) -> DVec2 {
    DVec2::new(p.y, p.z)
}

/// On which side of a line a point lies. The same line drawn backwards gives exactly the opposite.
fn side(a: DVec2, b: DVec2, p: DVec2) -> f64 {
    if (a.x, a.y) <= (b.x, b.y) { (b - a).perp_dot(p - a) } else { -(a - b).perp_dot(p - b) }
}

/// Whether two triangles cut each other.
fn cross(a: &Tri, b: &Tri) -> bool {
    let through = |p: DVec3, q: DVec3, t: &Tri| {
        let (e1, e2, d) = (t[1] - t[0], t[2] - t[0], q - p);
        let h = d.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-20 {
            return false;
        }
        let r = p - t[0];
        let g = r.cross(e1);
        let (u, v, at) = (r.dot(h) / det, d.dot(g) / det, e2.dot(g) / det);
        u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&at)
    };
    (0..3).any(|k| through(a[k], a[(k + 1) % 3], b) || through(b[k], b[(k + 1) % 3], a))
}

fn root(up: &mut [u32], mut i: u32) -> u32 {
    while up[i as usize] != i {
        up[i as usize] = up[up[i as usize] as usize];
        i = up[i as usize];
    }
    i
}

fn solids(m: &MeshBuffer, tris: &[Tri]) -> Vec<Solid> {
    // Corners at one place belong together, whatever their normals.
    let mut places: HashMap<[u64; 2], u32, BuildHasherDefault<Quick>> = HashMap::with_capacity_and_hasher(m.vertices.len() / 2, Default::default());
    let place: Vec<u32> = m
        .vertices
        .iter()
        .map(|v| {
            let next = places.len() as u32;
            let [x, y, z] = v.position.map(|c| (c * 2e5).round() as i32 as u32 as u64);
            *places.entry([x << 32 | y, z << 32 | v.part().0 as u64]).or_insert(next)
        })
        .collect();
    let mut up: Vec<u32> = (0..places.len() as u32).collect();
    for t in m.indices.chunks_exact(3) {
        for k in [1, 2] {
            let (a, b) = (root(&mut up, place[t[0] as usize]), root(&mut up, place[t[k] as usize]));
            up[a as usize] = b;
        }
    }
    let clear: Vec<bool> = M::ALL.iter().map(|m| CLEAR.contains(&m.0)).collect();
    let mut out: Vec<Solid> = Vec::new();
    let mut known = vec![u32::MAX; up.len()];
    // Every edge as a number, minus the same number for its other direction: in a closed solid they add up to nothing.
    let mut open: Vec<u64> = Vec::new();
    for (i, t) in m.indices.chunks_exact(3).enumerate() {
        let p = [0, 1, 2].map(|k| place[t[k] as usize]);
        let r = root(&mut up, p[0]) as usize;
        if known[r] == u32::MAX {
            known[r] = out.len() as u32;
            let part = m.vertices[t[0] as usize].part();
            open.push(0);
            out.push(Solid { part, tris: Vec::new(), lo: DVec3::MAX, hi: DVec3::MIN, hides: matches!(part.info().2, XrayRole::Opaque | XrayRole::XrayOnly), volume: 0.0 });
        }
        let s = &mut out[known[r] as usize];
        s.tris.push(i as u32);
        s.hides &= !clear[m.vertices[t[0] as usize].material() as usize];
        let [a, b, c] = tris[i];
        s.volume += a.dot(b.cross(c));
        for q in tris[i] {
            s.lo = s.lo.min(q);
            s.hi = s.hi.max(q);
        }
        for k in 0..3 {
            let (a, b) = (p[k], p[(k + 1) % 3]);
            let mut edge = Quick::default();
            edge.write_u64((a.min(b) as u64) << 32 | a.max(b) as u64);
            edge.write_u64(1);
            let sum = &mut open[known[r] as usize];
            *sum = match a.cmp(&b) {
                Ordering::Less => sum.wrapping_add(edge.finish()),
                Ordering::Equal => *sum,
                Ordering::Greater => sum.wrapping_sub(edge.finish()),
            };
        }
    }
    out.iter_mut().zip(open).for_each(|(s, open)| s.hides &= open == 0 && s.volume > 0.0);
    out
}

/// Where a triangle of a turned piece lies in its own frame: lowest and highest radius and height of its corners.
pub struct Span {
    pub r: [f32; 2],
    pub z: [f32; 2],
}

/// Rounding of places in [`Span`]s.
pub const NEAR: f32 = 1e-5;

/// Draws something and leaves out the faces that others cover, though not by lying inside them: the bore of a washer under
/// the head of its bolt, the side a flange stands on. `at` is the frame of the spans.
pub fn without(m: &mut MeshBuffer, at: Mat4, covered: impl Fn(Span) -> bool, draw: impl FnOnce(&mut MeshBuffer)) {
    let mut all = MeshBuffer::default();
    draw(&mut all);
    let own = at.inverse();
    let span = |t: &[u32]| {
        let p = [0, 1, 2].map(|k| own.transform_point3(all.vertices[t[k] as usize].pos()));
        let ends = |f: fn(Vec3) -> f32| [f32::min, f32::max].map(|pick| pick(f(p[0]), pick(f(p[1]), f(p[2]))));
        Span { r: ends(|p| p.truncate().length()), z: ends(|p| p.z) }
    };
    let mut to = vec![u32::MAX; all.vertices.len()];
    for t in all.indices.chunks_exact(3).filter(|t| !covered(span(t))) {
        keep(m, &all.vertices, &mut to, t);
    }
}

/// Adds a triangle whose corners are numbered in `old`; `to` remembers what they are called in `m`.
fn keep(m: &mut MeshBuffer, old: &[SurfaceVertex], to: &mut [u32], t: &[u32]) {
    for &i in t {
        let new = &mut to[i as usize];
        if *new == u32::MAX {
            *new = m.vertices.len() as u32;
            m.vertices.push(old[i as usize]);
        }
        m.indices.push(*new);
    }
}

/// Takes the buried triangles of the whole buffer out, and the vertices only they used.
pub fn drop_buried(m: &mut MeshBuffer) {
    let tris: Vec<Tri> = m.indices.chunks_exact(3).map(|t| [0, 1, 2].map(|k| m.vertices[t[k] as usize].pos().as_dvec3())).collect();
    let mut solids = solids(m, &tris);
    solids.sort_by(|a, b| a.part.0.cmp(&b.part.0).then(a.lo.x.total_cmp(&b.lo.x)));
    // How far the solids before this one reach at most, within the part: lets the search below start late.
    let mut reach: Vec<f64> = Vec::with_capacity(solids.len());
    for (i, s) in solids.iter().enumerate() {
        let before = if i > 0 && solids[i - 1].part == s.part { reach[i - 1] } else { f64::MIN };
        reach.push(before.max(s.hi.x));
    }
    // The first corner of every triangle, solid by solid: most are ruled out by it alone.
    let first: Vec<Vec<Vec3A>> = solids.iter().map(|s| s.tris.iter().map(|&t| tris[t as usize][0].as_vec3a()).collect()).collect();
    let mut gone = vec![false; tris.len()];
    for (i, s) in solids.iter().enumerate() {
        if !s.hides {
            continue;
        }
        let (lo, hi) = (s.lo.as_vec3a(), s.hi.as_vec3a());
        let mut columns = None;
        let from = (0..i).rev().find(|&k| solids[k].part != s.part || reach[k] <= s.lo.x).map_or(0, |k| k + 1);
        for (k, o) in solids.iter().enumerate().skip(from).take_while(|(_, o)| o.part == s.part && o.lo.x < s.hi.x) {
            if k == i || o.lo.cmpge(s.hi).any() || o.hi.cmple(s.lo).any() {
                continue;
            }
            for (&t, p) in o.tris.iter().zip(&first[k]) {
                if (p.cmplt(lo) | p.cmpgt(hi)).any() {
                    continue;
                }
                let tri = &tris[t as usize];
                if gone[t as usize] || tri.iter().any(|p| p.cmple(s.lo).any() || p.cmpge(s.hi).any()) {
                    continue;
                }
                gone[t as usize] = columns.get_or_insert_with(|| Columns::new(s, &tris)).holds(tri);
            }
        }
    }
    let mut to = vec![u32::MAX; m.vertices.len()];
    let old = std::mem::take(&mut m.vertices);
    let indices = std::mem::take(&mut m.indices);
    for t in indices.chunks_exact(3).zip(gone).filter(|(_, gone)| !gone).map(|(t, _)| t) {
        keep(m, &old, &mut to, t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::*;
    use svj_core::MaterialId;

    const PART: PartId = PartId::SuspensionStatic;

    fn count(draw: impl Fn(&mut MeshBuffer)) -> [usize; 2] {
        let mut m = MeshBuffer::default();
        draw(&mut m);
        let before = m.indices.len() / 3;
        drop_buried(&mut m);
        m.validate().unwrap();
        [before, m.indices.len() / 3]
    }

    fn cube(m: &mut MeshBuffer, part: PartId, x: f32, size: f32) {
        bevel_box(m, Surf::new(MaterialId::SteelDark, part), Mat4::from_translation(Vec3::X * x), Vec3::splat(size), 0.001);
    }

    #[test]
    fn only_what_is_sealed_inside_goes() {
        let one = count(|m| cube(m, PART, 0.0, 0.1))[0];
        // Wholly inside.
        assert_eq!(count(|m| { cube(m, PART, 0.0, 0.1); cube(m, PART, 0.0, 0.05) }), [2 * one, one]);
        // Two in one place, beside each other, and inside another part: all stay.
        assert_eq!(count(|m| { cube(m, PART, 0.0, 0.1); cube(m, PART, 0.0, 0.1) }), [2 * one; 2]);
        assert_eq!(count(|m| { cube(m, PART, 0.0, 0.1); cube(m, PART, 0.1, 0.1) }), [2 * one; 2]);
        assert_eq!(count(|m| { cube(m, PART, 0.0, 0.1); cube(m, PartId::SteeringRack, 0.0, 0.05) }), [2 * one; 2]);
        // Half in: only the near end goes.
        let [before, after] = count(|m| { cube(m, PART, 0.0, 0.1); cube(m, PART, 0.05, 0.05) });
        assert!(after < before && after > one + one / 3, "{before} {after}");
    }

    #[test]
    fn covered_faces_are_left_out() {
        let s = Surf::new(MaterialId::SteelDark, PART);
        let at = Mat4::from_translation(Vec3::X * 0.3);
        let draw = |m: &mut MeshBuffer| ring(m, s, at, 0.010, 0.020, 0.005, 0.001, 16);
        let (mut all, mut open) = (MeshBuffer::default(), MeshBuffer::default());
        draw(&mut all);
        without(&mut open, at, |t| t.r[1] < 0.010 + NEAR, draw);
        // The bore is one band of the ring's twelve.
        assert_eq!((all.indices.len() / 3, open.indices.len() / 3), (12 * 32, 11 * 32));
        open.validate().unwrap();
    }

    #[test]
    fn glass_and_rooms_seen_from_within_hide_nothing() {
        let one = count(|m| cube(m, PART, 0.0, 0.1))[0];
        let glass = Surf::new(MaterialId::EngineGlass, PART);
        assert_eq!(count(|m| { bevel_box(m, glass, Mat4::IDENTITY, Vec3::splat(0.1), 0.001); cube(m, PART, 0.0, 0.05) }), [2 * one; 2]);
        // A box with its faces inwards.
        let room = |m: &mut MeshBuffer| {
            let first = m.indices.len();
            cube(m, PART, 0.3, 0.1);
            m.indices[first..].chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
        };
        assert_eq!(count(|m| { room(m); cube(m, PART, 0.3, 0.05) }), [2 * one; 2]);
    }

    #[test]
    fn what_spans_the_bore_of_a_ring_stays() {
        let s = Surf::new(MaterialId::SteelDark, PART);
        // A plate as thin as a sheet whose corners all lie in the wall of a tube: it closes the bore and can be seen.
        let plate = |m: &mut MeshBuffer| extrude(m, s, Mat4::from_translation(Vec3::Z * 0.02), &polygon(3, 0.045), &[], 0.001, 0.0);
        let alone = count(plate)[0];
        let ring_alone = count(|m| ring(m, s, Mat4::IDENTITY, 0.038, 0.050, 0.05, 0.001, 32))[0];
        let [_, after] = count(|m| { ring(m, s, Mat4::IDENTITY, 0.038, 0.050, 0.05, 0.001, 32); plate(m) });
        assert_eq!(after, alone + ring_alone);
    }
}
