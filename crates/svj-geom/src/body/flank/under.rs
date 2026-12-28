//! Wheel-arch liners and the flat floor.
//!
//! The liners fill the space left by the swept tyre (`tests.rs` holds the margin), the lip of the
//! arch, the tub, the engine bay's walls and the suspension, which passes through their open middle.
use super::super::sheet::sheet;
use super::BLADE;
use crate::engine_bay::loft::{refined, Facets};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::dims::{FRONT_AXLE_Z, REAR_AXLE_Z};
use svj_core::{lift, MaterialId as M, PartId as P, SurfaceVertex};

const PART: P = P::UnderbodyStatic;
/// Steps round the wheel between the grooves of a liner, in degrees.
const ROUND: i32 = 6;
const SHEET: f32 = 0.0022;
/// Upper face of the floor panels; the tub's own floor lies 2.6 mm above it.
const FLOOR: f32 = 0.1254;
/// Angle between the pressed grooves of a liner, in degrees.
const GROOVES: usize = 15;
/// Smallest radius of the body's arch edge, measured on the finished surface, for each of these steps.
const LIP_STEP: f32 = 3.0;

/// One wheel arch. Angles in degrees: 0 points to the nose, 90 up, 180 to the tail.
struct Arch {
    /// Height and position of the wheel centre.
    hub: Vec2,
    radius: f32,
    /// Inboard wall, and the radius of the opening in it for arms, driveshaft and brake air.
    wall: f32,
    opening: f32,
    from: f32,
    to: f32,
    /// The liner lies flat here (x, Z) instead of going round.
    flat: &'static [[f32; 2]],
    /// Height and position of a flange after the last row, towards the bodywork behind.
    foot: Option<Vec2>,
}

const FRONT: Arch = Arch { hub: Vec2::new(0.322, FRONT_AXLE_Z), radius: 0.430, wall: 0.5435, opening: 0.255, from: -22.0, to: 206.0, flat: &SWEEP, foot: None };
const REAR: Arch = Arch { hub: Vec2::new(0.346, REAR_AXLE_Z), radius: 0.410, wall: 0.628, opening: 0.268, from: -32.0, to: 206.0, flat: &[], foot: Some(Vec2::new(0.1560, -1.752)) };

/// Just behind the reach of the front tyre, taken over full steering and travel (5 mm of air). The corner of the tread that
/// swings furthest in stays furthest forward. The slanted front wall of the tub (`monocoque`) stands 2 mm behind it.
const SWEEP: [[f32; 2]; 8] = [[0.5435, 1.0640], [0.5800, 1.0480], [0.6200, 1.0190], [0.6600, 0.9950], [0.7000, 0.9730], [0.7400, 0.9500], [0.7650, 0.9385], [0.9500, 0.9385]];

/// Edge of the body round a wheel: (x, radius, x of the paint beside it) for every `LIP_STEP` degrees.
pub struct Lip(Vec<Option<(f32, f32, f32)>>);

impl Lip {
    fn new(of: &[SurfaceVertex], hub: Vec2) -> Lip {
        let mut bins = vec![None; (360.0 / LIP_STEP) as usize];
        let near = |v: &SurfaceVertex| {
            let p = v.pos();
            let d = Vec2::new(p.z - hub.y, p.y - hub.x);
            let bin = (d.y.atan2(d.x).to_degrees().rem_euclid(360.0) / LIP_STEP) as usize;
            (v.part() == P::ShellStatic && p.x >= 0.955 && (0.34..0.47).contains(&d.length())).then_some((bin, p.x, d.length()))
        };
        for (bin, x, r) in of.iter().filter_map(near) {
            if bins[bin].is_none_or(|b: (f32, f32, f32)| r < b.1) {
                bins[bin] = Some((x, r, x));
            }
        }
        for (bin, x, r) in of.iter().filter_map(near) {
            if let Some(b) = bins[bin].as_mut().filter(|b| r < b.1 + 0.012) {
                b.2 = b.2.max(x);
            }
        }
        Lip(bins)
    }

    /// Averaged over three steps; past the ends of the arch the nearest value holds.
    fn at(&self, angle: f32) -> (f32, f32, f32) {
        let n = self.0.len() as i32;
        let get = |i: i32| self.0[i.rem_euclid(n) as usize];
        let i = (angle.rem_euclid(360.0) / LIP_STEP) as i32;
        let near = (0..n / 2).flat_map(|k| [i + k, i - k]).find(|&k| get(k).is_some()).expect("the arch has an edge");
        let all: Vec<(f32, f32, f32)> = (near - 1..=near + 1).filter_map(get).collect();
        let k = all.len() as f32;
        (all.iter().map(|a| a.0).sum::<f32>() / k, all.iter().map(|a| a.1).sum::<f32>() / k, all.iter().map(|a| a.2).fold(f32::MAX, f32::min))
    }
}

pub fn lips(of: &[SurfaceVertex]) -> [Lip; 2] {
    [&FRONT, &REAR].map(|a| Lip::new(of, a.hub))
}

pub fn build(m: &mut MeshBuffer, lips: &[Lip; 2]) {
    liner(m, &FRONT, &lips[0]);
    liner(m, &REAR, &lips[1]);
    // Upstand between the floor and the front liner, inboard of the splitter's corner.
    let rows: Vec<Vec<Vec3>> = [FRONT.wall + 0.001, 0.722].iter().map(|&x| [(FLOOR - 0.0003, 1.7940), (FLOOR - 0.0003, 1.7530), (0.1800, 1.7495)].map(|(y, z)| Vec3::new(x, y, z)).to_vec()).collect();
    sheet(m, Surf::new(M::SatinBlackPlastic, PART), &rows, Facets { ru: 0.010, rv: 0.004, step: BLADE }, SHEET, Vec3::new(0.0, 0.3, -1.0));
    floor(m);
}

/// Value of a table (x, value) at `x`.
fn along(t: &[[f32; 2]], x: f32) -> f32 {
    let i = t[1..t.len() - 1].iter().take_while(|p| p[0] < x).count();
    t[i][1] + (t[i + 1][1] - t[i][1]) * ((x - t[i][0]) / (t[i + 1][0] - t[i][0])).clamp(0.0, 1.0)
}

fn liner(m: &mut MeshBuffer, a: &Arch, lip: &Lip) {
    let s = Surf::new(M::SatinBlackPlastic, PART);
    let place = |x: f32, r: f32, deg: f32| {
        let (sin, cos) = deg.to_radians().sin_cos();
        let z = a.hub.y + r * cos;
        Vec3::new(x, a.hub.x + r * sin, if a.flat.is_empty() { z } else { z.max(along(a.flat, x)) })
    };
    let row = |deg: f32, groove: f32| {
        let (x, r, paint) = lip.at(deg);
        let big = a.radius + groove;
        // Starts behind the end of the body's flange, so that nobody looks past it, and under the paint.
        let mut p = vec![((x + 0.002).min(paint - 0.002), r + 0.005), (x - 0.018, r + 0.009), (x - 0.050, (r + 0.024).min(big)), (0.880, big), (0.765, big)];
        p.extend(a.flat.iter().rev().filter(|q| q[0] > a.wall && q[0] < 0.760).map(|q| (q[0], big)));
        p.extend([(a.wall, big), (a.wall - groove, (a.radius + a.opening) * 0.5), (a.wall, a.opening), (a.wall - 0.007, a.opening - 0.0015)]);
        p.into_iter().map(|(x, r)| place(x, r, deg)).collect::<Vec<Vec3>>()
    };
    let mut rows = vec![];
    let (from, to) = (a.from as i32, a.to as i32);
    for deg in from..=to {
        let d = deg as f32;
        if deg.rem_euclid(GROOVES as i32) == 7 && deg > from + 3 && deg < to - 3 {
            for (o, g) in [(-0.95, 0.0), (-0.8, 0.0006), (-0.45, 0.0034), (-0.3, 0.0038), (0.3, 0.0038), (0.45, 0.0034), (0.8, 0.0006), (0.95, 0.0)] {
                rows.push(row(d + o, g));
            }
        } else if deg.rem_euclid(ROUND) == 0 || deg == from || deg == to {
            rows.push(row(d, 0.0));
        }
    }
    if let Some(foot) = a.foot {
        let mut last = rows[rows.len() - 1].clone();
        for (i, p) in last.iter_mut().enumerate() {
            // The wall ends where the barrel does.
            if i < 6 {
                *p = Vec3::new(p.x, foot.x, foot.y);
            }
        }
        rows.push(last);
    }
    // One skin: its back is never seen. Only the corners across a row need rounding.
    let mut g: Vec<Vec<Vec3>> = rows.iter().map(|r| refined(&[r.clone(), r.clone()], false, Facets { ru: 0.014, rv: 0.004, step: 0.2 }).swap_remove(0)).collect();
    let (i, j) = (g.len() / 2, g[0].len() / 2);
    let out = (g[i][j + 1] - g[i][j]).cross(g[i + 1][j] - g[i][j]);
    if out.dot(Vec3::new(0.0, a.hub.x, a.hub.y) - g[i][j] * Vec3::new(0.0, 1.0, 1.0)) < 0.0 {
        g.reverse();
    }
    let mut along = vec![0.0; g.len()];
    for i in 1..g.len() {
        along[i] = along[i - 1] + g[i][j].distance(g[i - 1][j]);
    }
    let across: Vec<Vec<f32>> = g.iter().map(|r| r.iter().scan((0.0, r[0]), |s, p| { s.0 += p.distance(s.1); s.1 = *p; Some(s.0) }).collect()).collect();
    grid(m, s, g[0].len(), g.len(), false, |i, j| (g[j][i], v2(across[j][i], along[j])));

    // Push clips: along the barrel, and round the opening of the wall. None where the tyre comes close.
    let clip = |m: &mut MeshBuffer, p: Vec3, n: Vec3| {
        let dome = [v2(0.0105, 0.0), v2(0.0098, 0.0016), v2(0.0050, 0.0030), v2(0.0, 0.0032)];
        lathe(m, s.with(M::RubberSeal), axis(p - n * 0.0004, n), &dome, 14);
    };
    for k in 0..12 {
        let deg = a.from + 12.0 + 18.0 * k as f32;
        if deg > a.to - 6.0 || !a.flat.is_empty() && deg > 140.0 {
            break;
        }
        let (sin, cos) = deg.to_radians().sin_cos();
        let to_hub = Vec3::new(0.0, -sin, -cos);
        clip(m, place(0.850, a.radius, deg), to_hub);
        clip(m, place(a.wall + 0.060, a.radius, deg), to_hub);
        clip(m, place(a.wall, a.opening + 0.030, deg), Vec3::X);
    }
}

/// Outline in plan, (x, z), of the floor's left half and its three bays along the car.
fn floor(m: &mut MeshBuffer) {
    let carbon = Surf::new(M::CarbonTwillSatin, PART);
    let black = Surf::new(M::SatinBlackPlastic, PART);
    const GAP: f32 = 0.0015;
    // Under the tub: a middle row, and an outer row that reaches under the skirt.
    let bays = [(0.952, 0.430 - 0.030), (0.400, -0.100), (-0.100, -0.612)];
    for (z1, z0) in bays {
        let (z1, z0) = (z1 - GAP, z0 + GAP);
        plate(m, carbon, &[v2(GAP * 0.4, z0), v2(0.330 - GAP, z0), v2(0.330 - GAP, z1), v2(GAP * 0.4, z1)], &[]);
        let jack = lift::POINTS.iter().filter(|p| (z0..z1).contains(&p.z)).map(|p| (v2(p.x, p.z), 0.0350)).collect::<Vec<_>>();
        let mut outer = vec![v2(0.330 + GAP, z0), v2(0.850, z0), v2(0.850, z1)];
        if z1 > 0.9 {
            // Forward to the liner, beside the plate of the nose.
            let inner = FRONT.wall - 0.002 + GAP;
            outer.extend([v2(0.765, z1 - 0.0150), v2(0.735, 0.9470), v2(0.655, 0.9920), v2(0.576, 1.0450), v2(inner, 1.0590), v2(inner, z1)]);
        }
        outer.push(v2(0.330 + GAP, z1));
        plate(m, black, &outer, &jack);
        for (c, _) in jack {
            let at = frame(Vec3::new(c.x, FLOOR - SHEET + 0.0008, c.y), -Vec3::Y, Vec3::Z);
            ring(m, black.with(M::AluminumMachined), at, 0.0347, 0.0440, 0.0030, 0.0006, 32);
        }
    }
    // Nose: from the tub to the splitter, between the wheels.
    let wall = FRONT.wall - 0.002;
    plate(m, black, &[v2(GAP * 0.4, 0.952 + GAP), v2(wall, 0.952 + GAP), v2(wall, 1.500 - GAP), v2(GAP * 0.4, 1.500 - GAP)], &[]);
    let tail = [(0.0006, 2.1140), (0.150, 2.1080), (0.300, 2.0910), (0.400, 2.0720), (0.530, 2.0180), (0.600, 1.9760), (0.650, 1.9290), (0.700, 1.8420), (0.722, 1.7950)];
    let mut nose: Vec<Vec2> = tail.iter().rev().map(|&(x, z)| v2(x, z)).collect();
    nose.extend([v2(GAP * 0.4, 1.500 + GAP), v2(wall, 1.500 + GAP), v2(wall, 1.7950)]);
    plate(m, black, &nose, &[]);
    // Ahead of each rear wheel, between the tub, the undertray and the skirt.
    plate(m, black, &[v2(0.644, -1.0040), v2(0.930, -1.0040), v2(0.930, -0.9620), v2(0.850, -0.9300), v2(0.850, -0.612 - GAP), v2(0.644, -0.612 - GAP)], &[]);
}

/// Floor panel with quarter-turn fasteners along its edge.
fn plate(m: &mut MeshBuffer, s: Surf, outline: &[Vec2], holes: &[(Vec2, f32)]) {
    const PITCH: f32 = 0.17;
    let at = frame(Vec3::Y * FLOOR, -Vec3::Y, Vec3::Z);
    let holes: Vec<Vec<Vec2>> = holes.iter().map(|&(c, r)| circle(c, r, 32)).collect();
    extrude(m, s, at, &rounded(outline, 0.006, 3), &holes, SHEET, 0.0005);
    let row = offset(outline, -0.016);
    for i in 0..row.len() {
        let (a, b) = (row[i], row[(i + 1) % row.len()]);
        let n = (a.distance(b) / PITCH) as usize;
        for k in 0..n {
            let q = a.lerp(b, (k as f32 + 0.5) / n as f32);
            // The seam on the centreline is held by the neighbour's row.
            if q.x > 0.02 {
                // The shank reaches into the tub's floor.
                let head = [v2(0.0030, -0.0058), v2(0.0030, -0.0004), v2(0.0062, -0.0004), v2(0.0056, 0.0014), v2(0.0030, 0.0022), v2(0.0, 0.0022)];
                lathe(m, s.with(M::HardwareBlackOxide), shift(at, q.x, q.y, SHEET), &head, 12);
            }
        }
    }
}
