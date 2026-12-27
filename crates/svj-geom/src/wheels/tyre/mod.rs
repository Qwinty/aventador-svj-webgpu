//! Pirelli P Zero Corsa PZC4 with the mark L1, made for the SVJ: 255/30 ZR20 in front, 355/25 ZR21 behind.
//!
//! an unpublished file says how it differs from its brothers. The tread is in `tread.rs`, what stands on the wall
//! in `wall.rs`; here is the section they share.
//!
//! # Contact patch
//! A rigid spinning part cannot carry a flat: it would go round with the wheel. So the spinning
//! tyre keeps its true unloaded radius, 8.5 mm (front) or 9.5 mm (rear) more than the hub height,
//! and the floor plane at Y = 0 cuts it. That leaves a flat, stationary footprint about 150 mm long,
//! which is what a loaded tyre has. The other visible sign of load, the sidewall bulging over the
//! footprint, is [`contact_bulge`]: a smooth sector on the `Upright` part that does not spin. It
//! has the sidewall's own ribs and dives under the spinning surface at its borders, so lettering
//! rolls into it and out again.
mod tread;
mod wall;

use super::Spec;
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::PI;
use glam::{Mat4, Vec2, Vec3};
use svj_core::{MaterialId as M, PartId};

/// Half the angle covered by the static bulge. The small print near it ends before it.
const BULGE_HALF: f32 = 0.27;
/// How far the loaded wall stands out more than the resting one.
const BULGE: f32 = 0.0052;

// Places between the rim's edge (0) and the tread (1), from the unrolled photograph of an SVJ's front tyre.
/// Width of the dark ring beside the rim. It lies 2.4 mm lower than the wall; from its step on the wall is one round
/// belly, which is what catches the light from above.
const BAND: f32 = 0.18;
/// Length of the step along the radius.
const STEP: f32 = 0.0011;
/// The two fine ribs between the lettering and the shoulder.
const RIBS: [f32; 2] = [0.465, 0.495];
/// Where the tread's rubber begins, just above the ribs.
const WALL_END: f32 = 0.515;
/// Where the slots of the shoulder end.
const SLOT_END: f32 = 0.565;

/// The line where the wall meets the shoulder: radius, axial distance from the centre plane.
fn shoulder(s: &Spec) -> Vec2 {
    v2(s.flange_r() + WALL_END * (s.tyre_r - s.flange_r()), s.tyre_half - 0.0030)
}

/// Section of tread and shoulders from the inside wall to the outside one: radius and axial place, normal and length.
struct Section {
    p: Vec<Vec2>,
    n: Vec<Vec2>,
    s: Vec<f32>,
    /// Where the tread leaves the road.
    edge: f32,
}

impl Section {
    fn new(spec: &Spec) -> Self {
        let (r, w) = (spec.tyre_r, spec.tyre_half);
        // A slight crown, then a soft shoulder that ends in the direction of the wall.
        let top = w - 0.085 * w - 0.0150;
        let drop = 0.0290 * top + 0.0014;
        let crown = |z: f32| v2(r - drop * (z / top).powi(2), z);
        let mut half: Vec<Vec2> = (0..=10).map(|i| crown(top * i as f32 / 10.0)).collect();
        let (a, b) = (crown(top), shoulder(spec));
        let (da, db) = (v2(-2.0 * drop / top, 1.0) * (b.y - a.y) * 0.60, v2(1.0, -0.26) * (a.x - b.x) * 0.52);
        let n = 10;
        half.extend((1..=n).map(|i| {
            let (t, u) = (i as f32 / n as f32, 1.0 - i as f32 / n as f32);
            a * (u * u * u) + (a + da) * (3.0 * u * u * t) + (b + db) * (3.0 * u * t * t) + b * (t * t * t)
        }));
        // Tucked under the wall, so that nothing gapes between two meshes of different fineness.
        half.push(b + v2(-0.0010, -0.0006));
        let p: Vec<Vec2> = half[1..].iter().rev().map(|q| v2(q.x, -q.y)).chain(half.iter().copied()).collect();
        let k = p.len();
        let n = (0..k).map(|i| (p[(i + 1).min(k - 1)] - p[i.saturating_sub(1)]).normalize()).map(|t| v2(t.y, -t.x)).collect();
        let mut s = vec![0.0; k];
        for i in 1..k {
            s[i] = s[i - 1] + p[i].distance(p[i - 1]);
        }
        let middle = s[k / 2];
        s.iter_mut().for_each(|s| *s -= middle);
        let mut sec = Self { p, n, s, edge: 0.0 };
        sec.edge = sec.s_at_z(w - 0.0125);
        sec
    }

    fn between(&self, i: usize, t: f32) -> (Vec2, Vec2) {
        (self.p[i].lerp(self.p[i + 1], t), self.n[i].lerp(self.n[i + 1], t).normalize())
    }

    /// Point and normal at a length from the middle, outside positive.
    fn at(&self, s: f32) -> (Vec2, Vec2) {
        let i = self.s.partition_point(|&k| k <= s).clamp(1, self.s.len() - 1) - 1;
        self.between(i, ((s - self.s[i]) / (self.s[i + 1] - self.s[i])).clamp(0.0, 1.0))
    }

    /// Length at an axial place on the tread.
    fn s_at_z(&self, z: f32) -> f32 {
        let i = self.p.partition_point(|p| p.y <= z).clamp(1, self.p.len() - 1) - 1;
        self.s[i] + (self.s[i + 1] - self.s[i]) * (z - self.p[i].y) / (self.p[i + 1].y - self.p[i].y)
    }

    /// Length at a radius on the outside shoulder.
    fn s_at_r(&self, r: f32) -> f32 {
        let i = (self.p.len() / 2..self.p.len() - 1).find(|&i| self.p[i + 1].x < r).unwrap();
        self.s[i] + (self.s[i + 1] - self.s[i]) * (r - self.p[i].x) / (self.p[i + 1].x - self.p[i].x)
    }

    fn edge(&self) -> f32 {
        self.edge
    }

    fn ends(&self) -> (f32, f32) {
        (self.s[0], self.s[self.s.len() - 1])
    }

    /// Its own points between two places.
    fn rings(&self, from: f32, to: f32) -> Vec<f32> {
        self.s.iter().copied().filter(|&s| s > from && s < to).collect()
    }
}

/// Sidewall section as (radius, axial distance from the centre plane), from bead to shoulder.
fn sidewall(s: &Spec, ribs: bool) -> Vec<Vec2> {
    let (rf, w, end) = (s.flange_r(), s.tyre_half, shoulder(s));
    let h = s.tyre_r - rf;
    let band = BAND * h;
    let ctrl = [
        v2(rf - 0.006, s.rim_half + 0.0020),
        v2(rf + 0.0006, s.lip_z() - 0.0062),
        v2(rf + 0.0030, w - 0.0046),
        v2(rf + band, w - 0.0034),
        v2(rf + band + STEP, w - 0.0010),
        v2(rf + h * 0.33, w),
        v2(rf + h * 0.43, w - 0.0009),
        end,
    ]
    .map(|p| p.extend(0.0));
    let base: Vec<Vec2> = spline(&ctrl, 6).iter().map(|p| p.truncate()).collect();
    if !ribs {
        return base;
    }
    let ribs = [rf + band * 0.52, rf + RIBS[0] * h, rf + RIBS[1] * h];
    let mut out: Vec<Vec2> = base.iter().copied().filter(|p| ribs.iter().all(|r| (r - p.x).abs() > 0.0009)).collect();
    for r in ribs {
        out.extend([(-0.0007, 0.0), (-0.00025, 0.00045), (0.00025, 0.00045), (0.0007, 0.0)].map(|(d, up)| v2(r + d, wall_at(&base, r + d).0 + up)));
    }
    out.sort_by(|a, b| a.x.total_cmp(&b.x));
    out
}

/// Axial position and outward slope of the sidewall at radius `r`.
fn wall_at(profile: &[Vec2], r: f32) -> (f32, f32) {
    let i = profile.windows(2).position(|w| r <= w[1].x).unwrap_or(profile.len() - 2);
    let (a, b) = (profile[i], profile[i + 1]);
    let k = (b.y - a.y) / (b.x - a.x);
    (a.y + k * (r - a.x), k)
}

/// Maps text space onto the outboard sidewall: x runs clockwise from `a0`, y outwards about `r0`.
fn on_wall(profile: &[Vec2], a0: f32, r0: f32) -> impl Fn(Vec3) -> Vec3 + '_ {
    move |p| {
        let r = r0 + p.y;
        let (z, k) = wall_at(profile, r);
        let n = v2(-k, 1.0).normalize();
        let (sn, cs) = (a0 + p.x / r0).sin_cos();
        let q = v2(r, z) + n * (p.z - 0.0001);
        Vec3::new(sn * q.x, cs * q.x, q.y)
    }
}

/// The spinning tyre in the wheel frame (+Z outboard).
pub fn build(m: &mut MeshBuffer, s: &Spec, part: PartId) {
    let rubber = Surf::new(M::TireSidewall, part);
    let flip = Mat4::from_rotation_x(PI);
    // Drawn outwards from the bead, the section has the rubber on its right: reverse it.
    let up: Vec<Vec2> = sidewall(s, true).into_iter().rev().collect();
    let step = up.partition_point(|p| p.x > s.flange_r() + BAND * (s.tyre_r - s.flange_r()) + STEP + 1e-5);
    for (at, segs) in [(Mat4::IDENTITY, density::SIDEWALL), (flip, density::SIDEWALL_INBOARD)] {
        lathe(m, rubber, at, &up[..=step], segs);
        lathe(m, rubber.with(M::RubberSeal), at, &up[step..], segs);
    }
    let sec = Section::new(s);
    tread::build(m, s, &sec, rubber.with(M::TireTread));

    // Bead to shoulder and on over it, for what stands there.
    let mut profile = sidewall(s, false);
    let top = profile[profile.len() - 1].x;
    profile.extend(sec.p.iter().skip(sec.p.len() / 2).rev().filter(|p| p.x > top + 1e-5).take(12));
    wall::outside(m, s, &sec, &profile, rubber);
    let mut back = MeshBuffer::default();
    wall::inside(&mut back, s, &profile, rubber);
    m.append(&back, flip);
}

/// Static sidewall bulge over the footprint, both sides. Goes on `Upright`; see the module docs.
/// It grows out of the wall without an edge, just under it at its borders, and leaves the ring beside the rim alone.
pub fn contact_bulge(m: &mut MeshBuffer, s: &Spec, part: PartId, frame: Mat4) {
    let from = s.flange_r() + BAND * (s.tyre_r - s.flange_r()) + STEP;
    let profile: Vec<Vec2> = sidewall(s, true).into_iter().filter(|p| p.x > from - 1e-5).collect();
    let n = profile.len();
    let (r0, r1) = (profile[0].x, profile[n - 1].x);
    let surf = Surf::new(M::TireSidewall, part);
    let mut local = MeshBuffer::default();
    for side in [1.0f32, -1.0] {
        grid(&mut local, surf, 33, n, false, |i, j| {
            let j = if side > 0.0 { j } else { n - 1 - j };
            let u = i as f32 / 32.0 * 2.0 - 1.0;
            let p = profile[j];
            let t = ((p.x - r0) / (r1 - r0)).clamp(0.0, 1.0);
            let around = (1.0 - u * u).powi(2);
            let q = p + v2(0.0, BULGE * around * 6.75 * t * (1.0 - t) * (1.0 - t) - 0.00015);
            let a = PI + u * BULGE_HALF;
            // Same uv as the resting tyre: arc length round, section length across.
            (Vec3::new(a.sin() * q.x, a.cos() * q.x, q.y * side), v2((PI * 0.5 - a) * r1, p.x))
        });
    }
    m.append(&local, frame);
}
