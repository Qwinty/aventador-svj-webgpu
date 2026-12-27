//! Air box on either side of the engine. Way of the air: channel under the flying buttress (body),
//! horn, rear chamber of the base, up through the flat filter, lid, two spigots for the elbows.
//!
//! Lid and spigots after four photographs of the open bay, the horn after two of a stripped LP700-4.
//! What lies under the battery, where horn and base meet, no photograph shows.
use super::loft::*;
use super::plenum::{DUCT_X, DUCT_Y, DUCT_Z, ELBOW_R, MID_X};
use super::ROUND_LARGE;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};

/// Moves with the engine like the elbows, so that no joint of the path opens when it rolls.
const PART: PartId = PartId::EngineExternal;
const BLACK: Surf = Surf { mat: M::SatinBlackPlastic, part: PART };

/// Joint between lid and base; the filter lies in it.
const SPLIT_Y: f32 = 0.7360;
/// Lid and base at the joint: inner and outer side, front and rear.
const RIM: [f32; 4] = [0.3560, 0.6040, -0.6570, -0.8820];
/// Floor and roof of the rear chamber: it passes under the battery.
const CHAMBER_Y: [f32; 2] = [0.5900, 0.6540];

pub fn build(m: &mut MeshBuffer) {
    for side in [1.0f32, -1.0] {
        let mut half = MeshBuffer::default();
        // The box hangs on the chassis' middle, its neck follows the intake, which stands off it.
        lid(&mut half, DUCT_X + MID_X * side);
        if side < 0.0 {
            shelf(&mut half);
        }
        base(&mut half);
        horn(&mut half);
        filter(&mut half);
        m.append(&half, Mat4::from_scale(Vec3::new(side, 1.0, 1.0)));
    }
}

/// Level ring with cut corners between two sides, front and rear.
fn level(y: f32, [x0, x1, z0, z1]: [f32; 4], cut: f32) -> Vec<Vec3> {
    [(x1, z0 - cut), (x1, z1 + cut), (x1 - cut, z1), (x0 + cut, z1), (x0, z1 + cut), (x0, z0 - cut), (x0 + cut, z0), (x1 - cut, z0)].map(|(x, z)| v(x, y, z)).to_vec()
}

fn grown([x0, x1, z0, z1]: [f32; 4], d: f32) -> [f32; 4] {
    [x0 - d, x1 + d, z0 + d, z1 - d]
}

/// Neck between the elbows that spreads into the lid, outboard as a long slope under the side rail.
fn lid(m: &mut MeshBuffer, x: f32) {
    let mid = (DUCT_Z[0] + DUCT_Z[1]) * 0.5;
    let neck = |a: f32, b: f32| [x - a, x + a, mid + b, mid - b];
    let y = DUCT_Y;
    // The wall towards the engine is one flat slope from the neck to the joint.
    let slope = |h: f32, a: f32, b: f32| { let [x0, x1, z0, z1] = neck(a, b); [x0.min(0.4100 - 0.49 * (y + 0.0300 - h)), x1, z0, z1] };
    let rows = [
        level(y + 0.0580, neck(0.0280, 0.0320), 0.0140), level(y + 0.0540, neck(0.0440, 0.0490), 0.0200), level(y + 0.0300, neck(0.0560, 0.0600), 0.0240), level(y - 0.0200, slope(y - 0.0200, 0.0590, 0.0630), 0.0240),
        level(0.7860, [slope(0.7860, 0.0640, 0.0)[0], 0.5450, mid + 0.0660, mid - 0.0660], 0.0240), level(0.7640, [0.3600, 0.5960, -0.6640, -0.8780], 0.0220), level(SPLIT_Y + 0.0020, RIM, 0.0200),
    ];
    solid(m, BLACK, &rows, Facets::new(0.0160, 0.0140).step(0.02));
    // Spigots with a bead behind each clamp.
    for (z, d) in [(DUCT_Z[0], Vec3::Z), (DUCT_Z[1], -Vec3::Z)] {
        let r = ELBOW_R + 0.0020;
        let lip = [(v2(0.0, -0.0300), 0.0), (v2(r + 0.0010, -0.0300), 0.0), (v2(r + 0.0010, -0.0040), 0.001), (v2(r + 0.0036, -0.0020), 0.001), (v2(r + 0.0036, 0.0020), 0.001), (v2(ELBOW_R - 0.0010, 0.0040), 0.001), (v2(0.0, 0.0040), 0.0)];
        lathe(m, BLACK, axis(v(x, y, z), d), &fillet(&lip, 3, false), ROUND_LARGE);
    }
    // Flanges of lid and base with the screws that hold them together.
    for (low, high) in [(SPLIT_Y - 0.0050, SPLIT_Y - 0.0008), (SPLIT_Y + 0.0008, SPLIT_Y + 0.0050)] {
        solid(m, BLACK, &[level(low, grown(RIM, 0.0100), 0.0220), level(high, grown(RIM, 0.0100), 0.0220)], Facets::new(0.0060, 0.0010).step(0.06));
    }
    let [x0, x1, z0, z1] = grown(RIM, 0.0045);
    let along = |a: f32, b: f32, t: f32| a + (b - a) * t;
    for t in [0.14, 0.50, 0.86] {
        for p in [v(x0, 0.0, along(z0, z1, t)), v(along(x0, x1, t), 0.0, z0), v(along(x0, x1, t), 0.0, z1)] {
            torx_bolt(m, BLACK.with(M::HardwareZinc), axis(p.with_y(SPLIT_Y + 0.0050), Vec3::Y), 0.0040);
        }
    }
}

/// On the car's right the neck runs on outboard, level, until it is under the rail, with a raised rim
/// along its front.
fn shelf(m: &mut MeshBuffer) {
    let ring = |x: f32, top: f32| [(top, -0.7520), (top, -0.8540), (0.7600, -0.8540), (0.7600, -0.7520)].map(|(y, z)| v(x, y, z)).to_vec();
    solid(m, BLACK, &[ring(0.4100, 0.8900), ring(0.5080, 0.8900), ring(0.5500, 0.8820), ring(0.5900, 0.8300)], Facets::new(0.0100, 0.0160).step(0.03));
    let edge = [v(0.4240, 0.8900, -0.7550), v(0.5080, 0.8950, -0.7550), v(0.5400, 0.8910, -0.7550)];
    sweep(m, BLACK, &spline(&edge, 4), &rect(0.0044, 0.0200, 0.0016), Vec3::Y);
}

/// Base between the engine and the sheet ahead of the wheel, and its low rear chamber.
fn base(m: &mut MeshBuffer) {
    let rows = [
        level(SPLIT_Y - 0.0020, RIM, 0.0200), level(0.6980, [0.3720, 0.6030, -0.6580, -0.8810], 0.0200), level(0.6200, [0.3900, 0.5850, -0.6600, -0.8780], 0.0200), level(0.5300, [0.4080, 0.5150, -0.6720, -0.8660], 0.0200), level(0.5000, [0.4120, 0.5000, -0.6760, -0.8620], 0.0200),
    ];
    solid(m, BLACK, &rows, Facets::new(0.0120, 0.0120).step(0.05));
    let [y0, y1] = CHAMBER_Y;
    let ring = |z: f32, d: f32| [(0.4500 + d, y0 + d), (0.5800 - d, y0 + d), (0.5800 - d, y1 - d), (0.4500 + d, y1 - d)].map(|(x, y)| v(x, y, z)).to_vec();
    solid(m, BLACK, &[ring(-0.8600, 0.0), ring(-1.0040, 0.0), ring(-1.0080, 0.0040)], Facets::new(0.0080, 0.0040).step(0.05));
    // Upright ribs on the wall towards the engine.
    for i in 0..5 {
        let z = -0.6980 - 0.0360 * i as f32;
        let p = [v(0.3710, 0.6980, z), v(0.3888, 0.6200, z), v(0.4068, 0.5320, z)];
        sweep(m, BLACK, &p, &rect(0.0040, 0.0100, 0.0010), Vec3::Z);
    }
}

/// Stations of the horn from the base up to its mouth: middle, then the two half axes of its section.
/// The mouth stands right behind the closed end of the body's channel (z = -0.886) and beside the
/// channel's inner wall; further down the horn passes between the battery and the radiator's duct. All
/// of it keeps the 10 to 19 mm that the engine's roll moves it.
const HORN: [[Vec3; 3]; 7] = [
    [v(0.5780, 0.6220, -0.9440), v(0.0040, 0.0240, 0.0), v(0.0, 0.0, -0.0500)],
    [v(0.6120, 0.6340, -0.9560), v(-0.0160, 0.0180, 0.0), v(0.0, 0.0, -0.0540)],
    [v(0.6350, 0.6920, -0.9860), v(-0.0250, 0.0020, 0.0), v(0.0, 0.0030, -0.0430)],
    [v(0.6400, 0.7800, -0.9880), v(-0.0280, 0.0, 0.0), v(0.0, 0.0060, -0.0430)],
    [v(0.6460, 0.8440, -0.9560), v(-0.0340, 0.0, 0.0), v(0.0, 0.0360, -0.0400)],
    [v(0.6490, 0.8830, -0.9160), v(-0.0420, 0.0, 0.0), v(0.0, 0.0470, -0.0150)],
    [v(0.6460, 0.8920, -0.8920), v(-0.0460, 0.0, 0.0), v(0.0, 0.0480, 0.0)],
];

fn horn(m: &mut MeshBuffer) {
    let ring = |[c, a, b]: [Vec3; 3], wall: f32| -> Vec<Vec3> {
        let (a, b) = (a - a.normalize() * wall, b - b.normalize() * wall);
        const C: f32 = 0.52;
        [(1.0, -C), (1.0, C), (C, 1.0), (-C, 1.0), (-1.0, C), (-1.0, -C), (-C, -1.0), (C, -1.0)].map(|(p, q)| c + a * p + b * q).to_vec()
    };
    // Outside up to the mouth, then back down inside.
    let mut rows: Vec<Vec<Vec3>> = HORN.iter().map(|&q| ring(q, 0.0)).collect();
    rows.extend(HORN[3..].iter().rev().map(|&q| ring(q, 0.0032)));
    solid(m, BLACK, &rows, Facets::new(0.0120, 0.0100).step(0.02));
    // Rubber sleeve over the joint with the base.
    let wide = |i: usize, k: f32| {
        let [c, a, b] = HORN[i];
        ring([c, a * k, b * (1.0 + (k - 1.0) * 0.4)], 0.0)
    };
    solid(m, BLACK.with(M::HoseRubber), &[wide(0, 1.16), wide(1, 1.16)], Facets::new(0.0080, 0.0020).step(0.03));
}

/// Pleated paper just under the joint, seen in x-ray only.
fn filter(m: &mut MeshBuffer) {
    let s = Surf::new(M::SatinGreyPlastic, PartId::EngineInternalStatic);
    let [x0, x1, z0, z1] = [0.3800, 0.5920, -0.6740, -0.8650];
    const FOLDS: usize = 44;
    let at = |i: usize, j: usize, back: f32| {
        let p = v(if i == 0 { x0 } else { x1 }, SPLIT_Y - if j % 2 == 0 { 0.0100 } else { 0.0400 } - back, z0 + (z1 - z0) * j as f32 / (2 * FOLDS) as f32);
        (p, v2(p.x, j as f32 * 0.0302))
    };
    // Every flank by itself: the folds are sharp.
    for j in 0..2 * FOLDS {
        grid(m, s, 2, 2, false, |i, k| at(i, j + k, 0.0));
        grid(m, s, 2, 2, false, |i, k| at(1 - i, j + k, 0.0015));
    }
}
