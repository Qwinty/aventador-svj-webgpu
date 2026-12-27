//! Inside of the front mouth, in layers. Above the blade: outer wall with the cover of the towing eye, the duct behind its
//! rounded edge, and a middle wall that sweeps back into it. Below the blade: the tray with a raised strip on each side,
//! and upright behind it a plate with hexagonal holes. Places from six photographs, most of them good to 10 mm; what lies
//! deeper than the first 150 mm of the ducts no photograph shows.
use super::solid::*;
use super::trace::Trace;
use crate::hardware::{area, extrude, extrude_warped, frame, rounded, spline, torx_bolt, Surf};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_3, PI};
use svj_core::{MaterialId as M, PartId};

const PART: PartId = PartId::ShellStatic;
const BLACK: M = M::SatinBlackPlastic;
const DARK: M = M::MatteBlackCavity;
/// The ducts end here in the dark.
const DEEP: f32 = 1.918;

const fn p(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Left half; the strips lie on the splitter's `tray`.
pub fn build(m: &mut MeshBuffer, tray: &Trace) {
    outer_walls(m);
    bowl(m);
    lower_duct(m);
    grille(m);
    cove(m);
    strip(m, tray);
}

/// Line through `q` whose inner corners are rounded, always with the same number of points.
fn soft(q: &[Vec3], radius: &[f32]) -> Vec<Vec3> {
    const SEGS: usize = 6;
    let mut out = vec![q[0]];
    for (w, r) in q.windows(3).zip(radius) {
        let back = |to: Vec3| w[1] + (to - w[1]).normalize_or_zero() * r.min(w[1].distance(to) * 0.48);
        let (a, b) = (back(w[0]), back(w[2]));
        out.extend((0..=SEGS).map(|i| i as f32 / SEGS as f32).map(|t| a.lerp(w[1], t).lerp(w[1].lerp(b, t), t)));
    }
    out.push(q[q.len() - 1]);
    out
}

/// The wall from the tip of the mouth to the duct, above and below the blade. At the duct it rolls round and runs back,
/// below the blade clear of the ALA flap.
fn outer_walls(m: &mut MeshBuffer) {
    let mut built = MeshBuffer::default();
    const STEPS: usize = 12;
    const ROLL: f32 = 0.007;
    let wall = |m: &mut MeshBuffer, outer: [Vec3; 3], inner: [Vec3; 3], hollow: Vec3, lean: f32| {
        let line = |q: &[Vec3; 3], t: f32| if t < 0.5 { q[0].lerp(q[1], t * 2.0) } else { q[1].lerp(q[2], t * 2.0 - 1.0) };
        let part = |i: usize| i as f32 / STEPS as f32;
        let row = |s: f32| -> Vec<Vec3> { (0..=STEPS).map(|j| line(&outer, part(j)).lerp(line(&inner, part(j)), s) + hollow * (4.0 * s * (1.0 - s))).collect() };
        let mut rows: Vec<Vec<Vec3>> = (0..=STEPS).map(|i| row(part(i))).collect();
        let (edge, before) = (rows[STEPS].clone(), rows[STEPS - 1].clone());
        let back = |q: Vec3| p(q.x + lean, q.y, DEEP);
        for i in 1..=5 {
            let (s, c) = (i as f32 / 5.0 * PI / 2.0).sin_cos();
            rows.push(edge.iter().zip(&before).map(|(e, b)| *e + (*e - *b).normalize() * ROLL * s + (back(*e) - *e).normalize() * ROLL * (1.0 - c)).collect());
        }
        rows.push(edge.iter().zip(&before).map(|(e, b)| back(*e + (*e - *b).normalize() * ROLL)).collect());
        loft(m, &rows, false, BLACK, PART);
    };
    let (tip, inner) = ([p(0.858, 0.268, 1.972), p(0.822, 0.340, 2.040), p(0.778, 0.402, 2.112)], [p(0.744, 0.275, 2.128), p(0.700, 0.330, 2.184), p(0.648, 0.398, 2.236)]);
    wall(&mut built, tip, inner, p(0.003, 0.0, -0.010), 0.035);
    let on_wall = Trace::new(&built);
    m.append(&built, Mat4::IDENTITY);
    wall(m, [p(0.803, 0.178, 2.050), p(0.832, 0.228, 2.014), p(0.858, 0.284, 1.972)], [p(0.659, 0.181, 2.204), p(0.688, 0.228, 2.168), p(0.728, 0.284, 2.112)], p(0.002, 0.0, -0.006), 0.085);

    // Cover of the towing eye: a fine gap round it, its face 1.4 mm over the wall.
    let on = Plane::new(p(0.734, 0.3740, 2.1525), inner[1] - tip[1], area_normal(&[inner[0], tip[0], tip[2], inner[2]]));
    let shape = |by: f32| rounded(&[(-0.034, -0.021), (0.029, -0.021), (0.034, 0.018), (-0.029, 0.018)].map(|(x, y): (f32, f32)| Vec2::new(x + by * x.signum(), y + by * y.signum())), 0.008 + by, 6);
    for (by, from, thick, mat) in [(0.0009, -0.0016, 0.0022, DARK), (0.0, -0.0010, 0.0024, BLACK)] {
        extrude_warped(m, Surf::new(mat, PART), &shape(by), &[], thick, 0.0005, 2, |q| on_wall.along(on.at(q.x, q.y, 0.05), -on.n) + on.n * (q.z + from));
    }
    torx_bolt(m, Surf::new(M::HardwareBlackOxide, PART), frame(on_wall.along(p(0.7180, 0.2960, 2.1500) + on.n * 0.05, -on.n), on.n, Vec3::Y), 0.0045);
}

/// Middle wall and duct in one skin. A section starts at the rear edge of the blade, runs back over the floor, climbs the
/// wall and comes forward again under the edge of the nose; from the middle outwards the wall falls back until floor, wall
/// and roof are the duct.
fn bowl(m: &mut MeshBuffer) {
    /// Floor in front, foot of the wall, head of the wall, roof in front.
    const STATIONS: [[Vec3; 4]; 12] = [
        [p(0.000, 0.274, 2.305), p(0.000, 0.274, 2.286), p(0.000, 0.343, 2.286), p(0.000, 0.3560, 2.440)],
        [p(0.078, 0.275, 2.300), p(0.078, 0.275, 2.281), p(0.078, 0.343, 2.281), p(0.078, 0.3565, 2.426)],
        [p(0.196, 0.277, 2.292), p(0.196, 0.277, 2.274), p(0.196, 0.347, 2.274), p(0.196, 0.3600, 2.404)],
        [p(0.314, 0.279, 2.285), p(0.314, 0.279, 2.265), p(0.314, 0.352, 2.265), p(0.314, 0.3665, 2.376)],
        [p(0.392, 0.281, 2.285), p(0.392, 0.281, 2.260), p(0.392, 0.358, 2.258), p(0.400, 0.3740, 2.348)],
        [p(0.470, 0.283, 2.302), p(0.462, 0.280, 2.250), p(0.462, 0.366, 2.246), p(0.485, 0.3860, 2.318)],
        [p(0.545, 0.284, 2.286), p(0.518, 0.277, 2.222), p(0.514, 0.373, 2.216), p(0.565, 0.3960, 2.280)],
        [p(0.625, 0.286, 2.243), p(0.556, 0.274, 2.178), p(0.550, 0.380, 2.170), p(0.625, 0.4020, 2.246)],
        [p(0.700, 0.287, 2.165), p(0.578, 0.276, 2.125), p(0.573, 0.384, 2.118), p(0.662, 0.4030, 2.190)],
        [p(0.752, 0.283, 2.085), p(0.590, 0.276, 2.060), p(0.587, 0.386, 2.060), p(0.690, 0.4010, 2.090)],
        [p(0.772, 0.279, 2.000), p(0.596, 0.276, 1.990), p(0.595, 0.386, 1.990), p(0.705, 0.3995, 2.000)],
        [p(0.784, 0.277, DEEP), p(0.600, 0.276, DEEP), p(0.600, 0.386, DEEP), p(0.715, 0.3990, DEEP)],
    ];
    /// Steps between two stations, and the stations at both ends of the slot in the wall.
    const FINE: usize = 5;
    const SLOT: [usize; 2] = [FINE, 3 * FINE];
    /// Lower and upper edge of the slot, as shares of the wall's height.
    const SLOT_Y: [f32; 2] = [0.48, 0.82];
    let line = |k: usize| spline(&STATIONS.map(|s| s[k]), FINE);
    let [front, foot, head, roof] = [0, 1, 2, 3].map(line);
    let n = front.len();
    let section = |i: usize| -> [Vec<Vec3>; 3] {
        let [a, b] = SLOT_Y.map(|t| foot[i].lerp(head[i], t));
        // The deeper the wall lies, the rounder it turns into floor and roof.
        let deep = (front[i].distance(foot[i]) / 0.15).clamp(0.0, 1.0);
        let steps = |a: Vec3, b: Vec3, n: usize| (1..n).map(move |j| a.lerp(b, j as f32 / n as f32));
        let mut low = soft(&[front[i], foot[i], a], &[0.006 + 0.022 * deep]);
        low.splice(1..1, steps(front[i], low[1], 4).collect::<Vec<_>>());
        let mut high = soft(&[b, head[i], roof[i]], &[0.016 + 0.014 * deep]);
        let k = high.len();
        high.splice(k - 1..k - 1, steps(high[k - 2], roof[i], 4).collect::<Vec<_>>());
        [low, vec![a, b], high]
    };
    let sections: Vec<[Vec<Vec3>; 3]> = (0..n).map(section).collect();
    let part = |k: usize, from: usize, to: usize| sections[from..=to].iter().map(|s| s[k].iter().rev().copied().collect()).collect::<Vec<Vec<Vec3>>>();
    for (k, from, to) in [(0, 0, n - 1), (2, 0, n - 1), (1, 0, SLOT[0]), (1, SLOT[1], n - 1)] {
        loft(m, &part(k, from, to), false, BLACK, PART);
    }
    let end: Vec<Vec3> = sections[n - 1].iter().flatten().copied().collect();
    polygon(m, &end, DARK, PART);

    // Slot: its lower lip is round, stands 5 mm proud and slopes back into the recess.
    let rim = |k: usize| sections[SLOT[0]..=SLOT[1]].iter().map(move |s| s[1][k]);
    let lip = |out: f32, up: f32| -> Vec<Vec3> { rim(0).map(|q| q + p(0.0, up, out)).collect() };
    let mut rows: Vec<Vec<Vec3>> = vec![lip(-0.002, -0.0025)];
    rows.extend((0..=6).map(|i| (i as f32 / 6.0 * PI).sin_cos()).map(|(s, c)| lip(0.005 * s, 0.0030 - 0.0045 * c)));
    rows.push(lip(-0.040, 0.0020));
    loft(m, &rows.into_iter().map(|r| r.into_iter().rev().collect()).collect::<Vec<_>>(), false, BLACK, PART);
    let deep = p(0.0, 0.0, -0.040);
    let (low, high): (Vec<Vec3>, Vec<Vec3>) = (rim(0).collect(), rim(1).collect());
    let back = |q: &[Vec3]| q.iter().map(|q| *q + deep).collect::<Vec<_>>();
    loft(m, &[high.clone(), back(&high)], false, BLACK, PART);
    loft(m, &[back(&high), back(&low)], false, DARK, PART);
    for (i, turn) in [(0, false), (low.len() - 1, true)] {
        let mut side = [low[i], low[i] + deep, high[i] + deep, high[i]];
        if turn {
            side.reverse();
        }
        quad(m, side, BLACK, PART);
    }

    // Cover with cut lower corners, and the plinth where the wall stands on the blade.
    let pl = Plane::new(p(0.4600, 0.3190, 2.2485), p(0.90, 0.0, -0.36), p(0.36, 0.05, 0.90));
    for (by, up, thick, mat) in [(0.0010, 0.0012, 0.004, DARK), (0.0, 0.0024, 0.005, BLACK)] {
        let shape: [(f32, f32); 6] = [(-0.018, -0.019), (0.018, -0.019), (0.026, -0.011), (0.026, 0.019), (-0.026, 0.019), (-0.026, -0.011)];
        prism(m, &shape.map(|(x, y)| pl.at(x + by * x.signum(), y + by * y.signum(), up)), thick, 0.0008, mat, PART);
    }
    let foot = [(0.322, 2.275), (0.334, 2.288), (0.404, 2.288), (0.418, 2.274), (0.418, 2.250), (0.322, 2.250)].map(|(x, z)| p(x, 0.2855, z));
    prism(m, &foot, 0.012, 0.0030, BLACK, PART);
}

/// Duct below the blade: its floor carries the ALA flap, which swings up to 1 mm under the roof.
fn lower_duct(m: &mut MeshBuffer) {
    /// Foot and head of the inner wall, head and foot of the outer one, which starts behind the wall beside the mouth.
    const RINGS: [[Vec3; 4]; 3] = [
        [p(0.500, 0.178, 2.318), p(0.468, 0.262, 2.330), p(0.772, 0.274, 2.052), p(0.772, 0.180, 2.062)],
        [p(0.490, 0.174, 2.170), p(0.485, 0.2695, 2.180), p(0.772, 0.2695, 2.010), p(0.772, 0.176, 2.000)],
        [p(0.545, 0.170, DEEP), p(0.545, 0.2685, DEEP), p(0.772, 0.2685, DEEP), p(0.772, 0.170, DEEP)],
    ];
    let rows = RINGS.map(|r| soft(&[r[3].lerp(r[0], 0.5), r[0], r[1], r[2], r[3], r[3].lerp(r[0], 0.5)], &[0.018; 4]));
    let columns: Vec<Vec<Vec3>> = (0..rows[0].len()).map(|j| spline(&rows.each_ref().map(|r| r[j]), 5)).collect();
    let fine: Vec<Vec<Vec3>> = (0..columns[0].len()).map(|i| columns.iter().map(|c| c[i]).collect()).collect();
    loft(m, &fine, false, BLACK, PART);
    polygon(m, &RINGS[2].map(|q| q + p(0.0, 0.0, 0.0005)).into_iter().rev().collect::<Vec<_>>(), DARK, PART);
}

/// Plate with hexagonal holes under the middle of the blade, dark behind. The holes at its ends are whole ones.
fn grille(m: &mut MeshBuffer) {
    /// Between two cells, and the bar left between them.
    const PITCH: f32 = 0.0265;
    const BAR: f32 = 0.0030;
    // It leans back by 6 degrees.
    let at = frame(p(0.0, 0.1700, 2.352), p(0.0, 0.105, 0.9945), Vec3::Y);
    let outline = [(0.0, 0.0), (0.272, 0.004), (0.299, 0.089), (0.0, 0.087)].map(|(x, y)| Vec2::new(x, y));
    let r = PITCH / 3f32.sqrt();
    let mut holes = vec![];
    for column in 0..8 {
        for row in 0..4 {
            let c = Vec2::new(0.0420 + r * 1.5 * column as f32, 0.0070 + PITCH * (row as f32 + 0.5 * (column % 2) as f32));
            let cell = rounded(&(0..6).map(|k| c + Vec2::from_angle(k as f32 * FRAC_PI_3) * (r - BAR / 3f32.sqrt())).collect::<Vec<_>>(), 0.0022, 2);
            // Above and below only as much of a cell as the plate has room for.
            let cell = cut(&cut(&cell, |q| q.y - 0.0065), |q| 0.0810 - q.y);
            if cell.len() > 3 && area(&cell) > 4e-5 {
                holes.push(cell);
            }
        }
    }
    extrude(m, Surf::new(BLACK, PART), at, &outline, &holes, 0.0070, 0.0006);
    // The dark box behind.
    let ring = outline.map(|q| at.transform_point3(q.extend(0.0005)));
    let back = |q: Vec3| q.with_z(2.215);
    for (a, b) in [(0, 1), (1, 2), (2, 3)] {
        quad(m, [ring[b], ring[a], back(ring[a]), back(ring[b])], BLACK, PART);
    }
    polygon(m, &ring.map(back), DARK, PART);
}

/// Part of a convex outline where `keep` is positive.
fn cut(q: &[Vec2], keep: impl Fn(Vec2) -> f32) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = vec![];
    for i in 0..q.len() {
        let (a, b) = (q[i], q[(i + 1) % q.len()]);
        let (ka, kb) = (keep(a), keep(b));
        if ka >= 0.0 {
            out.push(a);
        }
        if (ka >= 0.0) != (kb >= 0.0) {
            out.push(a.lerp(b, ka / (ka - kb)));
        }
    }
    out.dedup_by(|a, b| a.distance(*b) < 2e-4);
    out
}

/// Gloss flank between the tray and the painted corner beside it: a ramp up to a crease that runs from the tip of the paint
/// back to the plate, and over the crease a wall up to the blade.
fn cove(m: &mut MeshBuffer) {
    /// On the tray, on the crease, under the blade: each one arc from the paint to the plate, drawn towards its middle point.
    /// More points than that and the gloss shows every one of them. The upper one runs 7 mm under the edge of the paint
    /// (`fgB` to `fgT` in `shell.rs`), which hangs over it.
    const LINES: [[Vec3; 3]; 3] = [
        [p(0.478, 0.150, 2.424), p(0.372, 0.168, 2.412), p(0.258, 0.172, 2.340)],
        [p(0.486, 0.151, 2.418), p(0.392, 0.200, 2.412), p(0.286, 0.238, 2.342)],
        [p(0.4902, 0.1569, 2.4172), p(0.382, 0.2166, 2.3838), p(0.290, 0.259, 2.332)],
    ];
    const FINE: usize = 24;
    let [low, crease, high] = LINES.map(|[a, b, c]| (0..=FINE).map(|i| i as f32 / FINE as f32).map(|t| a.lerp(b, t).lerp(b.lerp(c, t), t)).collect::<Vec<Vec3>>());
    let rows = |a: &[Vec3], b: &[Vec3], sink: f32| -> Vec<Vec<Vec3>> {
        (0..=6).rev().map(|i| i as f32 / 6.0).map(|t| (0..a.len()).rev().map(|j| a[j].lerp(b[j], t) - Vec3::Y * sink * 4.0 * t * (1.0 - t)).collect()).collect()
    };
    loft(m, &rows(&low, &crease, 0.002), false, M::GlossBlack, PART);
    loft(m, &rows(&crease, &high, 0.0), false, M::GlossBlack, PART);
}

/// Raised strip on the tray, from beside the upright to its outer end. Five photographs agree to 5 mm.
fn strip(m: &mut MeshBuffer, tray: &Trace) {
    let corners = [(0.046, 2.431), (0.305, 2.440), (0.307, 2.397), (0.045, 2.383)].map(|(x, z)| Vec2::new(x, -z));
    // Points along the long sides, for the tray is hollow.
    let side = |i: usize| {
        let n = if i % 2 == 0 { 12 } else { 2 };
        (0..n).map(move |j| corners[i].lerp(corners[(i + 1) % 4], j as f32 / n as f32))
    };
    let outline: Vec<Vec2> = (0..4).flat_map(side).collect();
    extrude_warped(m, Surf::new(M::GlossBlack, PART), &outline, &[], 0.0055, 0.0011, 3, |q| tray.along(p(q.x, 0.240, -q.y), -Vec3::Y) + Vec3::Y * (q.z - 0.0020));
}
