//! Counts the triangles a surface needs: takes out points that say nothing, in the middle of a flat or evenly bent piece
//! or on a straight edge. The surface, its normals, its cloth and its seams stay as they are to within `Limits`, measured
//! at every point that goes and summed over all that go near it. For the census only: over the whole body it takes 10 to
//! 20 s, and all the car has is 3 % within `TIGHT`, 13 % within 0.05 mm and 1.5 degrees (2026-12-25).
use glam::{DVec3, Vec2, Vec3};
use svj_core::SurfaceVertex;

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// How far the surface may move, metres.
    pub place: f32,
    /// How far normals and tangents may turn, radians.
    pub turn: f32,
    /// How far the cloth may slide, metres.
    pub cloth: f32,
    /// No edge gets longer than this, metres: light is kept per corner on the small renderer.
    pub edge: f32,
}

impl Limits {
    /// Nothing that could be seen from anywhere.
    pub const TIGHT: Limits = Limits { place: 2e-6, turn: 2e-3, cloth: 1e-5, edge: 0.06 };
    /// What may go from paint, glass and everything seen from the seat.
    pub const UNSEEN: Limits = Limits { place: 5e-5, turn: 2.6e-2, cloth: 1e-4, edge: 0.06 };
}

const GONE: u32 = u32::MAX;

struct Work<'a> {
    v: &'a [SurfaceVertex],
    place: Vec<Vec3>,
    /// Point of every vertex.
    of: Vec<u32>,
    tris: Vec<[u32; 3]>,
    /// Triangles round every point.
    round: Vec<Vec<u32>>,
    /// What has been spent of the limit at every point.
    spent: Vec<f32>,
}

/// Leaves the vertices alone and returns the triangles that are needed, in their old order.
pub fn needed(vertices: &[SurfaceVertex], tris: Vec<[u32; 3]>, limits: Limits) -> Vec<[u32; 3]> {
    // Adding zero makes one of both zeros.
    let bits: Vec<[u32; 3]> = vertices.iter().map(|v| v.position.map(|c| (c + 0.0).to_bits())).collect();
    let mut order: Vec<u32> = (0..bits.len() as u32).collect();
    order.sort_unstable_by_key(|&i| (bits[i as usize], i));
    let mut of = vec![0u32; bits.len()];
    let mut place = Vec::new();
    for same in order.chunk_by(|&a, &b| bits[a as usize] == bits[b as usize]) {
        same.iter().for_each(|&i| of[i as usize] = place.len() as u32);
        place.push(vertices[same[0] as usize].pos());
    }
    drop((bits, order));
    let mut round = vec![Vec::new(); place.len()];
    for (i, t) in tris.iter().enumerate() {
        t.iter().for_each(|&c| round[of[c as usize] as usize].push(i as u32));
    }
    let spent = vec![0.0; place.len()];
    let mut w = Work { v: vertices, place, of, tris, round, spent };
    let mut todo: Vec<u32> = (0..w.place.len() as u32).collect();
    for _ in 0..12 {
        let mut again = Vec::new();
        let mut gone = 0;
        for p in todo {
            if !w.round[p as usize].is_empty() && w.remove(p, &limits, &mut again) {
                gone += 1;
            }
        }
        again.sort_unstable();
        again.dedup();
        todo = again;
        if gone == 0 {
            break;
        }
    }
    w.tris.into_iter().filter(|t| t[0] != GONE).collect()
}

struct Neighbour {
    at: u32,
    /// Triangles at the edge.
    tris: u32,
    /// Vertices at this end and at the other, of the first triangle.
    here: u32,
    there: u32,
    /// The cloth, a material or the surface itself ends here.
    seam: bool,
}

impl Work<'_> {
    fn neighbours(&self, p: u32) -> Vec<Neighbour> {
        let mut out: Vec<Neighbour> = Vec::with_capacity(8);
        for &t in &self.round[p as usize] {
            let t = self.tris[t as usize];
            let here = t.into_iter().find(|&c| self.of[c as usize] == p).unwrap();
            for there in t {
                let at = self.of[there as usize];
                if at == p {
                    continue;
                }
                match out.iter_mut().find(|n| n.at == at) {
                    Some(n) => {
                        n.tris += 1;
                        n.seam = n.here != here || n.there != there;
                    }
                    None => out.push(Neighbour { at, tris: 1, here, there, seam: true }),
                }
            }
        }
        out
    }

    /// Joins `p` to one of its neighbours if nothing changes by it.
    fn remove(&mut self, p: u32, limits: &Limits, again: &mut Vec<u32>) -> bool {
        // A triangle that has the point twice, or crowded edges: leave it.
        if self.round[p as usize].iter().any(|&t| self.tris[t as usize].iter().filter(|&&c| self.of[c as usize] == p).count() != 1) {
            return false;
        }
        let mut near = self.neighbours(p);
        if near.iter().any(|n| n.tris > 2) {
            return false;
        }
        let seams: Vec<u32> = near.iter().filter(|n| n.seam).map(|n| n.at).collect();
        if !(seams.is_empty() || seams.len() == 2) {
            return false;
        }
        let here = self.place[p as usize];
        if let [a, b] = seams[..] {
            // Only along a straight line.
            if off_line(here, self.place[a as usize], self.place[b as usize]) + self.spent[p as usize] > limits.place {
                return false;
            }
            near.retain(|n| n.seam);
        }
        near.sort_by(|a, b| self.place[a.at as usize].distance_squared(here).total_cmp(&self.place[b.at as usize].distance_squared(here)).then(a.at.cmp(&b.at)));
        for n in &near {
            if let Some(moved) = self.fits(p, n.at, limits) {
                self.join(p, n.at, moved, again);
                return true;
            }
        }
        false
    }

    /// What `p` would leave behind if it went to `q`: how far the surface moves, and which vertex takes the place of which.
    fn fits(&self, p: u32, q: u32, limits: &Limits) -> Option<(f32, Vec<(u32, u32)>)> {
        let round = &self.round[p as usize];
        let mut to: Vec<(u32, u32)> = Vec::new();
        let mut shared = 0;
        for &t in round {
            let t = self.tris[t as usize];
            if let Some(&there) = t.iter().find(|&&c| self.of[c as usize] == q) {
                let here = *t.iter().find(|&&c| self.of[c as usize] == p).unwrap();
                shared += 1;
                match to.iter().find(|x| x.0 == here) {
                    Some(x) if x.1 != there => return None,
                    Some(_) => {}
                    None => to.push((here, there)),
                }
            }
        }
        // Points beside both of them: more than the triangles at the edge, and the surface would fold onto itself.
        let beside = |x: u32, y: u32| self.round[x as usize].iter().any(|&t| self.tris[t as usize].iter().any(|&c| self.of[c as usize] == y));
        let mut common: Vec<u32> = Vec::new();
        for &t in round {
            for c in self.tris[t as usize] {
                let n = self.of[c as usize];
                if n != p && n != q && !common.contains(&n) && beside(n, q) {
                    common.push(n);
                }
            }
        }
        if common.len() != shared {
            return None;
        }

        let budget = limits.place - self.spent[p as usize].max(self.spent[q as usize]);
        // Old and new triangles beside each other, by the vertex they had at `p`.
        let mut new: Vec<(u32, [u32; 3])> = Vec::with_capacity(round.len());
        for &t in round {
            let old = self.tris[t as usize];
            if old.iter().any(|&c| self.of[c as usize] == q) {
                continue;
            }
            let k = old.iter().position(|&c| self.of[c as usize] == p).unwrap();
            let there = to.iter().find(|x| x.0 == old[k])?.1;
            let mut t = old;
            t[k] = there;
            let [a, b, c] = t.map(|c| self.v[c as usize].pos());
            let (before, after) = (self.normal(old), (b - a).cross(c - a));
            let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
            // Not turned over, no needle, and no longer than allowed unless it was before.
            if after.dot(before) <= 0.9 * after.length() * before.length() || after.length() < longest * longest * 0.02 || longest > limits.edge {
                return None;
            }
            new.push((old[k], t));
        }
        let mut moved: f32 = 0.0;
        let turn = limits.turn.cos();
        for &t in round {
            let old = self.tris[t as usize];
            let k = old.iter().position(|&c| self.of[c as usize] == p).unwrap();
            let own = &self.v[old[k] as usize];
            for far in [None, Some(old[(k + 1) % 3]), Some(old[(k + 2) % 3])] {
                // The point itself and the middle of each edge that leaves it.
                let at = match far {
                    None => Look::at(own),
                    Some(f) => Look::between(own, &self.v[f as usize]),
                };
                let mut best = f32::MAX;
                let mut like = Look::at(own);
                for (_, t) in new.iter().filter(|n| n.0 == old[k]) {
                    let corners = t.map(|c| &self.v[c as usize]);
                    let (d, w) = nearest(at.p, corners.map(|c| c.pos()));
                    if d < best {
                        (best, like) = (d, Look::mix(corners, w));
                    }
                }
                if best == f32::MAX {
                    // All triangles of this side go: it was a strip without width beside a straight seam.
                    continue;
                }
                if best > budget || at.n.dot(like.n) < turn || at.t.dot(like.t) < turn || at.uv.distance(like.uv) > limits.cloth {
                    return None;
                }
                moved = moved.max(best);
            }
        }
        Some((moved, to))
    }

    fn normal(&self, t: [u32; 3]) -> Vec3 {
        let [a, b, c] = t.map(|c| self.v[c as usize].pos());
        (b - a).cross(c - a)
    }

    fn join(&mut self, p: u32, q: u32, (moved, to): (f32, Vec<(u32, u32)>), again: &mut Vec<u32>) {
        let spent = self.spent[p as usize].max(self.spent[q as usize]) + moved;
        for t in std::mem::take(&mut self.round[p as usize]) {
            let old = self.tris[t as usize];
            for c in old {
                let n = self.of[c as usize];
                if n != p {
                    self.spent[n as usize] = self.spent[n as usize].max(spent);
                    again.push(n);
                }
            }
            if old.iter().any(|&c| self.of[c as usize] == q) {
                for c in old {
                    let n = self.of[c as usize] as usize;
                    self.round[n].retain(|&x| x != t);
                }
                self.tris[t as usize] = [GONE; 3];
            } else {
                self.tris[t as usize] = old.map(|c| to.iter().find(|x| x.0 == c).map_or(c, |x| x.1));
                self.round[q as usize].push(t);
            }
        }
    }
}

/// What one sees at a point.
struct Look {
    p: Vec3,
    n: Vec3,
    t: Vec3,
    uv: Vec2,
}

impl Look {
    fn at(v: &SurfaceVertex) -> Self {
        Self { p: v.pos(), n: v.n(), t: v.t(), uv: Vec2::from(v.uv) }
    }
    fn between(a: &SurfaceVertex, b: &SurfaceVertex) -> Self {
        Self::mix([a, b, b], Vec3::new(0.5, 0.5, 0.0))
    }
    fn mix(c: [&SurfaceVertex; 3], w: Vec3) -> Self {
        let [a, b, c] = c.map(Self::at);
        Self {
            p: a.p * w.x + b.p * w.y + c.p * w.z,
            n: (a.n * w.x + b.n * w.y + c.n * w.z).normalize_or_zero(),
            t: (a.t * w.x + b.t * w.y + c.t * w.z).normalize_or_zero(),
            uv: a.uv * w.x + b.uv * w.y + c.uv * w.z,
        }
    }
}

fn off_line(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (p, a, b) = (p.as_dvec3(), a.as_dvec3(), b.as_dvec3());
    p.distance(a + (b - a) * along(p, a, b)) as f32
}

fn along(p: DVec3, a: DVec3, b: DVec3) -> f64 {
    ((p - a).dot(b - a) / (b - a).length_squared().max(1e-30)).clamp(0.0, 1.0)
}

/// Distance from `p` to a triangle, and the shares of its corners at the nearest place. In 64 bits: the distances are added
/// up, and the rounding of 32 would use up a small limit on a flat field.
fn nearest(p: Vec3, corners: [Vec3; 3]) -> (f32, Vec3) {
    let (p, [a, b, c]) = (p.as_dvec3(), corners.map(|c| c.as_dvec3()));
    let (u, v, w) = (b - a, c - a, p - a);
    let (uu, uv, vv, wu, wv) = (u.dot(u), u.dot(v), v.dot(v), w.dot(u), w.dot(v));
    let det = uu * vv - uv * uv;
    let (s, t) = ((vv * wu - uv * wv) / det, (uu * wv - uv * wu) / det);
    let inside = DVec3::new(1.0 - s - t, s, t);
    let (x, y, z) = (along(p, a, b), along(p, b, c), along(p, c, a));
    let edges = [DVec3::new(1.0 - x, x, 0.0), DVec3::new(0.0, 1.0 - y, y), DVec3::new(z, 0.0, 1.0 - z)];
    let shares = if s >= 0.0 && t >= 0.0 && s + t <= 1.0 { vec![inside] } else { edges.to_vec() };
    let far = shares.into_iter().map(|k| (p.distance(a * k.x + b * k.y + c * k.z), k));
    let (d, k) = far.min_by(|x, y| x.0.total_cmp(&y.0)).unwrap();
    (d as f32, k.as_vec3())
}

#[cfg(test)]
mod tests {
    use super::*;
    use svj_geom::hardware::{bevel_box, lathe, pin, v2, Surf};
    use glam::Mat4;
    use svj_geom::MeshBuffer;
    use svj_core::{MaterialId, PartId};

    const S: Surf = Surf::new(MaterialId::AluminumMachined, PartId::TestRig);

    fn count(make: impl Fn(&mut MeshBuffer), limits: Limits) -> (usize, usize) {
        let mut m = MeshBuffer::default();
        make(&mut m);
        let tris = m.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
        (m.indices.len() / 3, needed(&m.vertices, tris, limits).len())
    }

    #[test]
    fn a_flat_field_keeps_its_corners_and_edges_only() {
        let flat = |m: &mut MeshBuffer| m.surface(20, 20, S.mat, S.part, |u, v| (Vec3::new(u * 0.02, 0.0, -v * 0.02), Vec2::new(u, v) * 0.02));
        assert_eq!(count(flat, Limits::TIGHT), (800, 2));
        // No edge over the limit: a field of 10 cm keeps points inside.
        let (_, large) = count(|m| m.surface(20, 20, S.mat, S.part, |u, v| (Vec3::new(u * 0.1, 0.0, -v * 0.1), Vec2::new(u, v) * 0.1)), Limits::TIGHT);
        assert!((8..80).contains(&large), "{large}");
    }

    #[test]
    fn a_straight_pipe_loses_its_rings_and_keeps_its_roundness() {
        let profile: Vec<Vec2> = (0..=10).map(|i| v2(0.01, i as f32 * 0.004)).collect();
        let (before, after) = count(|m| lathe(m, S, Mat4::IDENTITY, &profile, 24), Limits::TIGHT);
        assert_eq!((before, after), (480, 48));
    }

    #[test]
    fn what_is_bent_stays() {
        let bent = |m: &mut MeshBuffer| m.surface(20, 20, S.mat, S.part, |u, v| (Vec3::new(u * 0.1, (u * 3.0).sin() * (v * 3.0).cos() * 0.01, -v * 0.1), Vec2::new(u, v) * 0.1));
        assert_eq!(count(bent, Limits::TIGHT), (800, 800));
        let (before, after) = count(|m| pin(m, S, Mat4::IDENTITY, 0.01, 0.03, 0.001, 32), Limits::TIGHT);
        assert!(after > before * 9 / 10, "{after} of {before}");
        let (before, after) = count(|m| bevel_box(m, S, Mat4::IDENTITY, Vec3::splat(0.03), 0.002), Limits::TIGHT);
        assert_eq!(before, after);
    }

    #[test]
    fn two_materials_keep_their_border() {
        let two = |m: &mut MeshBuffer| {
            for (k, mat) in [S.mat, MaterialId::Chrome].into_iter().enumerate() {
                m.surface(8, 8, mat, S.part, |u, v| (Vec3::new((u + k as f32) * 0.02, 0.0, -v * 0.02), Vec2::new(u + k as f32, v) * 0.02));
            }
        };
        assert_eq!(count(two, Limits::TIGHT), (256, 4));
    }
}
