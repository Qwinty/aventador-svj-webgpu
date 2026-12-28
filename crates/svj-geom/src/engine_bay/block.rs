//! Crankcase, bedplate and dry sump of the V12.
use super::loft::*;
use super::{open, ROUND_LARGE};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec3};
use svj_core::crank::{BORE_PITCH, ENGINE_MID_Z};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};

pub const FRONT_Z: f32 = -0.616;
pub const REAR_Z: f32 = -1.278;

/// Main bearing `k` of 7, counted from the cabin end.
pub fn main_z(k: usize) -> f32 {
    ENGINE_MID_Z + (3.0 - k as f32) * BORE_PITCH
}

/// Beside the step of the rear drive the sump leaves room for its wheels; the neck of the differential's case closes it.
/// Between the big ends of two throws: they reach further out than the counterweights.
const STEP_Z: [f32; 2] = [-1.1312, -1.1757];

/// Crankcase section from the left half of the sump up to the valley and down on the right; `b` swells the main webs. The
/// right edge of the sump stands back from the open shaft to the rear axle, at the step it goes in under the crank; behind it the sump is as wide as on the left.
fn section(b: f32, z: f32) -> Vec<(f32, f32)> {
    let half = [
        (0.066, 0.166 - b * 0.5), (0.096 + b, 0.184), (0.100 + b, 0.262), (0.1140 + b, 0.272), (0.1140 + b, 0.312), (0.1020 + b, 0.326),
        (0.1090 + b, 0.3536), (0.1808, 0.4372), (0.0284, 0.5252), (0.016, 0.500),
    ];
    let mut p = half.to_vec();
    p.extend(half[3..].iter().rev().map(|&(x, y)| (-x, y)));
    let step = z < STEP_Z[0] + 1e-4 && z > STEP_Z[1] - 1e-4;
    p.extend(if z < STEP_Z[1] - 1e-4 { [(-0.100 - b, 0.262), (-0.0985 - b, 0.222), (-0.0960 - b, 0.184), (-0.066, 0.166 - b * 0.5)] } else if step { [(-0.100 - b, 0.262), (-0.0225, 0.2352), (-0.0205, 0.2000), (-0.0200, 0.166 - b * 0.5)] } else { [(-0.100 - b, 0.262), (-0.0860 - b, 0.222), (-0.0800 - b * 0.5, 0.180), (-0.066, 0.166 - b * 0.5)] });
    p
}

pub fn build(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PartId::EngineCasing);
    let mut places = vec![(FRONT_Z, 0.0), (STEP_Z[0] + 0.0022, 0.0), (STEP_Z[0], 0.0), (STEP_Z[1], 0.0), (STEP_Z[1] - 0.0030, 0.0), (REAR_Z, 0.0)];
    for k in 0..7 {
        for (dz, b) in [(0.0185, 0.0), (0.0120, 0.0050), (-0.0120, 0.0050), (-0.0185, 0.0)] {
            let z = main_z(k) + dz;
            if z < FRONT_Z - 0.003 && z > REAR_Z + 0.003 {
                places.push((z, b));
            }
        }
    }
    places.sort_by(|a, b| b.0.total_cmp(&a.0));
    places.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-3);
    let rows: Vec<Vec<Vec3>> = places.into_iter().map(|(z, b)| ring_at(&section(b, z), z)).collect();
    let from = m.indices.len();
    solid(m, s, &rows, Facets::new(0.0060, 0.0030));
    // Decks under the heads, clutch end and timing end.
    open(m, from, |p, n| n.z.abs() > 0.9 || (n.y > 0.5 && n.x.abs() > 0.3 && p.y > 0.44));

    let zinc = s.with(M::HardwareZinc);
    for side in [-1.0f32, 1.0] {
        let out = Vec3::X * side;
        for k in 0..7 {
            // Cross bolts of the main bearing caps (the last sits behind the final-drive cover), and the vertical bedplate bolts.
            for y in if k < 6 { &[0.281f32, 0.303][..] } else { &[] } {
                hex_bolt(m, zinc, axis(v(0.1190 * side, *y, main_z(k)), out), 0.0100, true);
            }
            if k < 6 {
                let z = main_z(k) - BORE_PITCH * 0.5;
                hex_bolt(m, zinc, axis(v(0.1075 * side, 0.2660, z), -Vec3::Y), 0.0080, true);
                // Core plug in the water jacket and a stiffening rib below it.
                let n = v(0.866 * side, -0.5, 0.0);
                let c = v(0.1430 * side, 0.3935, z);
                ring(m, s, axis(c - n * 0.004, n), 0.0170, 0.0215, 0.0075, 0.0012, 32);
                lathe(m, s.with(M::SteelPolished), axis(c, n), &fillet(&[(v2(0.0170, 0.0020), 0.0), (v2(0.0150, 0.0020), 0.001), (v2(0.0140, -0.0010), 0.001), (v2(0.0, -0.0010), 0.0)], 2, false), 32);
                let foot = if side > 0.0 { v(0.0965, 0.196, z) } else { v(-0.0880, 0.224, z) };
                sweep(m, s, &[v(0.1000 * side, 0.250, z), foot], &rect(0.0060, 0.0140, 0.0015), out);
            }
        }
        // Rail between block and bedplate.
        sweep(m, s, &[v(0.1145 * side, 0.2920, FRONT_Z - 0.004), v(0.1145 * side, 0.2920, REAR_Z + 0.004)], &rect(0.0060, 0.0050, 0.0012), Vec3::Y);
        engine_mount(m, side);
    }
    // Cooling fins and plugs under the sump.
    for i in 0..7 {
        let x = (i as f32 - 3.0) * 0.0185;
        sweep(m, s, &[v(x, 0.1650, FRONT_Z - 0.050), v(x, 0.1650, REAR_Z + 0.110)], &rect(0.0040, 0.0110, 0.0010), Vec3::Y);
    }
    for z in [-0.700, -1.120] {
        hex_bolt(m, zinc, axis(v(0.045, 0.1610, z), -Vec3::Y), 0.0190, true);
    }
}

/// Bonded mount on a triangular bracket at mid block.
fn engine_mount(m: &mut MeshBuffer, side: f32) {
    let s = Surf::new(M::AluminumCast, PartId::EngineCasing);
    let z = -0.885;
    let at = Mat4::from_cols((Vec3::X * side).extend(0.0), Vec3::Y.extend(0.0), (Vec3::Z * side).extend(0.0), v(0.118 * side, 0.292, z - 0.020 * side).extend(1.0));
    let web = rounded(&[v2(0.0, -0.046), v2(0.030, -0.040), v2(0.0740, -0.0200), v2(0.0740, 0.0100), v2(0.0, 0.026)], 0.006, 3);
    let hole = rounded(&[v2(0.016, -0.028), v2(0.052, -0.014), v2(0.016, 0.008)], 0.005, 3);
    extrude(m, s, at, &web, &[hole], 0.040, 0.003);
    let b = axis(v(0.216 * side, 0.260, z), Vec3::Y);
    ring(m, s, b, 0.0200, 0.0270, 0.046, 0.002, ROUND_LARGE);
    ring(m, s.with(M::HoseRubber), shift(b, 0.0, 0.0, 0.002), 0.0090, 0.0205, 0.044, 0.003, ROUND_LARGE);
    hex_bolt(m, s.with(M::HardwareZinc), shift(b, 0.0, 0.0, 0.046), 0.0190, true);
}
