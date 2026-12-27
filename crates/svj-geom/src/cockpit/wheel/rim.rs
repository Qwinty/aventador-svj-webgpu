//! Rim of the steering wheel: suede and leather over a grip, laced along the inside.
use super::super::kit::*;
use super::{FLAT, RIM, RIM_D, RIM_W};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

/// Centre line of the rim, clockwise from the top.
fn rim_line(n: usize) -> Vec<Vec2> {
    let foot = (FLAT / RIM).acos();
    let mut c: Vec<(Vec2, f32)> = (0..=96)
        .map(|i| {
            let a = mix(-foot, foot, i as f32 / 96.0);
            (v2(a.sin(), a.cos()) * RIM, 0.0)
        })
        .collect();
    c[0].1 = 0.060;
    c[96].1 = 0.060;
    // The bends at the foot need room, so points close to them go.
    let keep = |p: Vec2| p.y > FLAT + 0.034;
    let (a, b) = (c[0], c[96]);
    c.retain(|q| keep(q.0));
    c.push((v2(b.0.x + 0.012, FLAT), 0.044));
    c.push((v2(a.0.x - 0.012, FLAT), 0.044));
    let p = fillet(&c, 14, true);
    // Even spacing from the top.
    let k = p.len();
    let start = (0..k).max_by(|&i, &j| (p[i].y - p[i].x.abs()).total_cmp(&(p[j].y - p[j].x.abs()))).unwrap();
    let mut d = vec![0.0f32];
    for i in 0..k {
        d.push(d[i] + p[(start + i) % k].distance(p[(start + i + 1) % k]));
    }
    (0..n)
        .map(|i| {
            let s = d[k] * i as f32 / n as f32;
            let j = d.partition_point(|x| *x <= s).clamp(1, k);
            p[(start + j - 1) % k].lerp(p[(start + j) % k], (s - d[j - 1]) / (d[j] - d[j - 1]).max(1e-9))
        })
        .collect()
}

/// Joints in the rim's covering, degrees clockwise from the top: suede above and below, leather where the hands lie.
/// The last angle is the end of the suede at the clasp.
const JOINTS: [f32; 3] = [49.4, 122.2, 168.7];
/// The same end as a distance from the middle of the wheel, how far it leans outwards from the centre line to the inner
/// edge, and the half width of the rim inwards there.
pub const END: f32 = 0.0316;
pub const END_LEAN: f32 = 0.0038;
pub const RIM_IN: f32 = 0.0120;
/// Half width of the marker at twelve o'clock.
const MARK: f32 = 0.0045;
/// Fold of a covering at a joint: distance from it, depth.
const FOLD: [[f32; 2]; 5] = [[0.0, 0.0021], [0.0004, 0.0010], [0.0010, 0.0003], [0.0020, 0.0000], [0.0034, 0.0]];
/// From the centre line to the inner edge by degrees from the top, read off a wheel photographed straight
/// on: slim above, the ball of the thumb, the notch, then the leather runs in along the top of the spoke,
/// down beside the pod and back out below it.
const INNER: [[f32; 2]; 32] = [
    [0.0, 0.0166], [10.0, 0.0158], [19.5, 0.0148], [28.6, 0.0137], [38.5, 0.0130], [46.7, 0.0138], [50.0, 0.0146], [53.2, 0.0160], [57.2, 0.0201], [60.0, 0.0227], [63.0, 0.0248], [66.5, 0.0260], [70.9, 0.0229], [74.5, 0.0185], [77.3, 0.0157], [80.0, 0.0138],
    [82.4, 0.0148], [84.4, 0.0187], [85.4, 0.0238], [86.0, 0.0340], [87.6, 0.0330], [90.5, 0.0290], [93.3, 0.0272], [100.0, 0.0268], [107.3, 0.0258], [110.6, 0.0272], [111.3, 0.0258], [112.1, 0.0213], [113.5, 0.0174], [115.3, 0.0147], [117.5, 0.0131], [121.0, RIM_IN],
];
/// Where the lacing runs round the section, degrees from the outside towards the driver: along the line
/// nearest to the hub.
const LACE: f32 = 183.0;

/// Covering of the rim: a point for every distance along the centre line and angle round the section.
struct Rim {
    f: Mat4,
    line: Vec<Vec2>,
    length: f32,
    joints: Vec<f32>,
    /// `INNER` smoothed over 12 degrees to each side, one value per degree.
    soft: Vec<[f32; 2]>,
}

impl Rim {
    fn new(f: Mat4) -> Self {
        let line = rim_line(960);
        let length = (0..line.len()).map(|i| line[i].distance(line[(i + 1) % line.len()])).sum();
        let mut r = {
            let soft = (0..=180)
                .map(|a| {
                    let near = (-11..=11).map(|k: i32| (12.0 - k.abs() as f32, lookup(&INNER, (a + k) as f32, 1)));
                    [a as f32, near.map(|(w, x)| w * x).sum::<f32>() / 144.0]
                })
                .collect();
            Self { f, line, length, joints: Vec::new(), soft }
        };
        let [a, b, c] = JOINTS.map(|q| r.find(q));
        r.joints = vec![-MARK, MARK, a, b, c, length - c, length - b, length - a, length - MARK];
        r
    }

    /// Distance along the right half at which an angle is reached.
    fn find(&self, degrees: f32) -> f32 {
        let i = self.line.iter().position(|p| p.x >= 0.0 && p.x.atan2(p.y).to_degrees() >= degrees).unwrap();
        i as f32 / self.line.len() as f32 * self.length
    }

    /// Place on the centre line, and the way out from it.
    fn centre(&self, s: f32) -> (Vec2, Vec2) {
        let n = self.line.len();
        let x = (s / self.length).rem_euclid(1.0) * n as f32;
        let (i, t) = (x as usize % n, x.fract());
        let q = |k: usize| self.line[(i + n + k - 1) % n];
        let d = (q(2) - q(0)).lerp(q(3) - q(1), t).normalize();
        (q(1).lerp(q(2), t), v2(-d.y, d.x))
    }

    fn degrees(&self, s: f32) -> f32 {
        let p = self.centre(s).0;
        p.x.atan2(p.y).to_degrees().abs()
    }

    fn at(&self, s: f32, phi: f32) -> Vec3 {
        let (sn, cs) = phi.to_radians().sin_cos();
        let gap = |s: f32| self.joints.iter().map(|j| (s - j).abs()).fold(f32::MAX, f32::min);
        // The upper joints are cut straight across the wheel, not square to the rim; the ends at the clasp
        // follow its sides.
        let mut moved = s;
        for (j, way) in [(self.joints[2], -0.0142f32), (self.joints[7], 0.0142), (self.joints[4], END_LEAN), (self.joints[5], -END_LEAN)] {
            moved += way * cs * (1.0 - (s - j).abs() / 0.040).max(0.0);
        }
        let (p, out) = self.centre(moved);
        let a = self.degrees(moved);
        let bump = |c: f32, w: f32| (1.0 - ((a - c) / w).powi(2)).max(0.0);
        // The notch is sharp along the inside only; in front and behind the leather runs over it smoothly.
        let sharp = lookup(&INNER, a, 1);
        let inner = if cs < 0.0 {
            mix(lookup(&self.soft, a, 1), sharp, (-cs * 1.05).min(1.0).powi(4))
        } else {
            sharp
        };
        // Fuller than an ellipse on the side of the palm.
        let x = if cs > 0.0 { (RIM_W + 0.0016 * bump(98.0, 26.0)) * cs } else { inner * cs };
        let z = RIM_D * (1.0 + 0.09 * bump(63.0, 16.0) + 0.04 * bump(108.0, 18.0)) * sn;
        let lace = (1.0 - ((phi - LACE) / 9.0).powi(2)).max(0.0) * 0.0013;
        let sunk = 1.0 - (lookup(&FOLD, gap(s), 1) + lace) / v2(x, z).length();
        self.f.transform_point3((p + out * x * sunk).extend(z * sunk))
    }
}

pub fn build(m: &mut MeshBuffer, f: Mat4) {
    let r = Rim::new(f);
    let mut phi: Vec<f32> = (0..=10).map(|i| i as f32 * 14.0).collect();
    phi.extend([-26.0, -16.0, -9.0, -4.5, 0.0, 4.5, 9.0, 16.0, 26.0].map(|d| LACE + d));
    phi.extend((0..10).map(|i| 217.0 + i as f32 * 14.3));
    let k = phi.len();
    let girth = 0.1125 / 360.0;
    let mats = [Some(M::LeatherAccent), Some(M::AlcantaraBlack), Some(M::LeatherBlack), Some(M::AlcantaraBlack), None, Some(M::AlcantaraBlack), Some(M::LeatherBlack), Some(M::AlcantaraBlack)];
    for (w, mat) in r.joints.windows(2).zip(mats) {
        let Some(mat) = mat else { continue };
        // Rows stand close at the joints and where the leather turns in to the spoke.
        let step = |s: f32| match r.degrees(s) {
            a if (82.5..88.0).contains(&a) || (109.0..113.0).contains(&a) => 0.0012,
            a if (72.0..115.0).contains(&a) => 0.0036,
            a if (45.0..72.0).contains(&a) => 0.0060,
            _ => 0.0085,
        };
        let edge = FOLD[4][0];
        let mut s: Vec<f32> = FOLD.iter().map(|q| w[0] + q[0]).collect();
        if w[1] - w[0] > 0.020 {
            while s[s.len() - 1] + step(s[s.len() - 1]) * 1.4 < w[1] - edge {
                s.push(s[s.len() - 1] + step(s[s.len() - 1]));
            }
        }
        s.extend(FOLD.iter().rev().map(|q| w[1] - q[0]));
        // Texture in metres: u round the section, v along the rim, so that a nap can run one way.
        grid(m, surf(mat), k, s.len(), true, |i, j| (r.at(s[j], phi[i % k]), v2(if i == k { 360.0 } else { phi[i] } * girth, s[j])));
    }
    lacing(m, &r);
}

/// Crossed thread in the channel along the inside, in four runs between marker, spokes and clasp. It
/// spreads where the leather is drawn round the hollow for the thumb.
fn lacing(m: &mut MeshBuffer, r: &Rim) {
    for (from, to) in [(3.0f32, 85.2f32), (111.6, 166.5)] {
        for left in [false, true] {
            let place = |s: f32, d: f32| {
                let s = if left { r.length - s } else { s };
                let on = |s: f32, phi: f32| r.at(s, phi);
                let p = on(s, LACE + d);
                let n = (on(s + 0.001, LACE + d) - on(s - 0.001, LACE + d)).cross(on(s, LACE + d + 2.0) - on(s, LACE + d - 2.0)).normalize();
                Contact { p, n: if n.dot(p - r.f.transform_point3(r.centre(s).0.extend(0.0))) < 0.0 { -n } else { n } }
            };
            let (mut s, end) = (r.find(from), r.find(to));
            while s < end {
                let a = r.degrees(s);
                let wide = (1.0 - ((a - 72.0) / 20.0).powi(2)).max(0.0);
                let half = mix(4.6, 7.5, wide);
                // Where the leather turns, a step along the centre line is a long way on the surface.
                let long = place(s, 0.0).p.distance(place(s + 0.002, 0.0).p) / 0.002;
                let pitch = mix(0.0062, 0.0074, wide) / long.max(1.0);
                for way in [half, -half] {
                    let (a, b) = (place(s, -way), place(s + pitch, way));
                    yarn(m, a.p, b.p, a.n.lerp(b.n, 0.5).normalize(), 0.00042, 0.0008);
                }
                s += pitch;
            }
        }
    }
}
