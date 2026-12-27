//! Placing small parts on the finished shell: rays against the triangles already built.
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use std::f32::consts::FRAC_PI_4;

/// Neighbours in the mesh lie close together, so a ray first asks for whole runs of triangles.
const RUN: usize = 8;
/// Balls that share a larger one.
const FAN: usize = 8;

/// Triangle soup in runs with a ball round each, and larger balls round those.
pub struct Trace {
    tris: Vec<[Vec3; 3]>,
    /// Centre, and the squared radius with some slack: per run, then per `FAN` balls of the level before.
    levels: Vec<Vec<(Vec3, f32)>>,
}

impl Trace {
    pub fn new(m: &MeshBuffer) -> Trace {
        let at = |i: u32| m.vertices[i as usize].pos();
        let tris: Vec<[Vec3; 3]> = m.indices.chunks(3).map(|t| [at(t[0]), at(t[1]), at(t[2])]).collect();
        let ball = |run: &[[Vec3; 3]]| {
            let points = || run.iter().flatten();
            let (lo, hi) = points().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            let c = (lo + hi) * 0.5;
            let r = points().map(|p| p.distance(c)).fold(0.0, f32::max);
            (c, (r * 1.01 + 1e-4).powi(2))
        };
        let around = |balls: &[(Vec3, f32)]| {
            let (lo, hi) = balls.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), b| (lo.min(b.0), hi.max(b.0)));
            let c = (lo + hi) * 0.5;
            let r = balls.iter().map(|b| b.0.distance(c) + b.1.sqrt()).fold(0.0, f32::max);
            (c, (r * 1.001 + 1e-4).powi(2))
        };
        let mut levels: Vec<Vec<(Vec3, f32)>> = vec![tris.chunks(RUN).map(ball).collect()];
        while levels[levels.len() - 1].len() > FAN {
            levels.push(levels[levels.len() - 1].chunks(FAN).map(around).collect());
        }
        Trace { tris, levels }
    }

    /// Hands over the runs that the line comes near, in their order: of two hits at one distance the first counts.
    fn near(&self, o: Vec3, d: Vec3, level: usize, from: usize, see: &mut impl FnMut(&[[Vec3; 3]])) {
        let balls = &self.levels[level];
        for i in from..(from + if level + 1 == self.levels.len() { balls.len() } else { FAN }).min(balls.len()) {
            let (c, r) = balls[i];
            if (c - o).cross(d).length_squared() > r {
                continue;
            }
            if level > 0 {
                self.near(o, d, level - 1, i * FAN, see);
            } else {
                see(&self.tris[i * RUN..((i + 1) * RUN).min(self.tris.len())]);
            }
        }
    }

    fn hit(&self, o: Vec3, d: Vec3) -> Option<(f32, Vec3)> {
        let mut best: Option<(f32, Vec3)> = None;
        self.near(o, d, self.levels.len() - 1, 0, &mut |run| {
            for [a, b, c] in run {
                // Cheap reject: the ray passes further away than the triangle is large.
                let r = (*a - o).cross(d).length_squared();
                let (e1, e2) = (*b - *a, *c - *a);
                if r > (e1.length_squared() + e2.length_squared()) * 2.0 {
                    continue;
                }
                let h = d.cross(e2);
                let det = e1.dot(h);
                if det.abs() < 1e-14 {
                    continue;
                }
                let s = o - *a;
                let (u, q) = (s.dot(h) / det, s.cross(e1));
                let (v, t) = (d.dot(q) / det, e2.dot(q) / det);
                if u >= -1e-5 && v >= -1e-5 && u + v <= 1.0 + 1e-5 && t > 0.0 && best.is_none_or(|b| t < b.0) {
                    best = Some((t, e1.cross(e2).normalize()));
                }
            }
        });
        best
    }

    /// First point of the shell along a ray. A ray that falls into a shutline gets the depth beside it.
    pub fn along(&self, o: Vec3, d: Vec3) -> Vec3 {
        let d = d.normalize();
        let (u, v) = d.any_orthonormal_pair();
        let around = (0..8).map(|k| Vec2::from_angle(k as f32 * FRAC_PI_4) * 0.004).map(|q| u * q.x + v * q.y);
        let t = std::iter::once(Vec3::ZERO).chain(around).filter_map(|s| self.hit(o + s, d)).map(|h| h.0).next();
        o + d * t.unwrap_or_else(|| panic!("nothing on the shell along {o} {d}"))
    }

    /// Whether a ray meets anything at all.
    pub fn meets(&self, o: Vec3, d: Vec3) -> bool {
        self.hit(o, d.normalize()).is_some()
    }

    /// Outward normal at a point returned by `along`.
    pub fn normal(&self, p: Vec3) -> Vec3 {
        [Vec3::Y, Vec3::Z, Vec3::NEG_Z, Vec3::X]
            .iter()
            .filter_map(|&d| self.hit(p + d * 0.02, -d).filter(|h| (h.0 - 0.02).abs() < 0.004 && h.1.dot(d) > 0.25))
            .map(|h| h.1)
            .next()
            .unwrap_or_else(|| panic!("no surface at {p}"))
    }
}
