//! Steering column: shroud from behind the wheel into the dash, and the stalks.
use super::glyph::glyph;
use super::kit::*;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::{self, STEERING_AXIS, STEERING_WHEEL};
use svj_core::MaterialId as M;

pub fn build(m: &mut MeshBuffer) {
    // Wheel frame: x to the driver's right, y up the wheel, z towards the driver.
    let f = frame(STEERING_WHEEL, STEERING_AXIS, Vec3::Y);
    // Cowl of two shells. It starts behind the leather trim that turns with the wheel, and its deep lower shell widens until
    // it fills the gap in the dash. By row: z, then half width and height of the top, of its shoulder, half width at the
    // split line, and the foot. Solved from a photograph past the open door.
    const ROWS: [[f32; 7]; 6] = [
        [-0.0920, 0.0380, 0.0460, 0.0700, 0.0240, 0.0830, -0.0850], [-0.0970, 0.0420, 0.0520, 0.0740, 0.0270, 0.0880, -0.0920], [-0.1420, 0.0460, 0.0480, 0.0810, 0.0230, 0.1040, -0.1090],
        [-0.1900, 0.0500, 0.0400, 0.0860, 0.0130, 0.1170, -0.1250], [-0.2400, 0.0500, 0.0260, 0.0880, 0.0040, 0.1180, -0.1290], [-0.2900, 0.0500, 0.0120, 0.0880, -0.0060, 0.1160, -0.1290],
    ];
    // The split line sinks a little towards the dash.
    let split = |z: f32| 0.0020 - 0.120 * (-0.0920 - z);
    let rows: Vec<Vec<Corner>> = ROWS
        .iter()
        .map(|&[z, top, high, shoulder, low, wide, foot]| {
            let half = [(top, high, 0.018), (shoulder, low, 0.020), (wide, split(z), 0.010), (wide * 0.95, foot * 0.58, 0.040), (wide * 0.62, foot, 0.040)];
            let ring = half.iter().map(|&(x, y, r)| (-x, y, r)).chain(half.iter().rev().copied());
            ring.map(|(x, y, r)| (f.transform_point3(v(x, y, z)), r)).collect()
        })
        .collect();
    let mut g = net(&rows, true, 0.012, 5);
    let c = g[0].iter().sum::<Vec3>() / g[0].len() as f32;
    g.insert(0, g[0].iter().map(|p| c.lerp(*p, 0.5)).collect());
    g.insert(0, g[0].iter().map(|_| c).collect());
    loops(m, surf(M::InteriorPlastic), &g, Facing::Away(f.transform_point3(v(0.0, -0.030, -0.19))));
    // Split line of the two shells.
    for side in [1.0f32, -1.0] {
        let p: Vec<Vec3> = ROWS[1..5].iter().map(|r| f.transform_point3(v((r[5] - 0.0008) * side, split(r[0]), r[0]))).collect();
        tube(m, surf(M::MatteBlackCavity), &spline(&p, 5), 0.0010, 6);
    }
    tube(m, surf(M::SteelDark), &[f.transform_point3(v(0.0, 0.0, -0.0950)), f.transform_point3(v(0.0, 0.0, -0.0450))], 0.0170, 40);
    lathe(m, surf(M::MatteBlackCavity), shift(f, 0.0, 0.0, -0.0922), &ring_profile(0.0168, 0.0300, 0.0, 0.0012, 0.0003), 40);
    // Stalks: indicators and lights on the left, wipers on the right.
    for side in [1.0f32, -1.0] {
        let p = [v(0.0880 * side, 0.0030, -0.1400), v(0.1200 * side, -0.0080, -0.1220), v(0.1420 * side, -0.0270, -0.1040), v(0.1500 * side, -0.0310, -0.1000)].map(|p| f.transform_point3(p));
        let path = spline(&p, 6);
        sweep_scaled(m, surf(M::SatinBlackPlastic), &path, &rounded(&[v2(-0.0085, -0.0060), v2(0.0085, -0.0060), v2(0.0105, 0.0), v2(0.0085, 0.0060), v2(-0.0085, 0.0060), v2(-0.0105, 0.0)], 0.003, 3), Vec3::Y, |t| Vec2::splat(1.0 + 0.10 * t));
        // Long round grip; its end turns.
        let end = axis(p[2], f.transform_point3(v(0.1950 * side, -0.0500, -0.0820)) - p[2]);
        let grip = [(v2(0.0, -0.0060), 0.0), (v2(0.0070, -0.0060), 0.003), (v2(0.0116, 0.0060), 0.006), (v2(0.0118, 0.0420), 0.0004), (v2(0.0112, 0.0424), 0.0), (v2(0.0112, 0.0432), 0.0), (v2(0.0118, 0.0436), 0.0004), (v2(0.0116, 0.0590), 0.0014), (v2(0.0, 0.0596), 0.0)];
        lathe(m, surf(M::SatinBlackPlastic), end, &fillet(&grip, 4, false), 48);
        if side < 0.0 {
            // Print on the light stalk, along the grip on the side the driver sees: a line, lamps, OFF.
            let along = end.z_axis.truncate();
            let eye = (hardpoints::DRIVER_EYE - end.w_axis.truncate()).reject_from(along).normalize();
            let print = |z: f32, turn: f32| {
                let n = (eye * turn.cos() + along.cross(eye) * turn.sin()).normalize();
                Mat4::from_cols(along.extend(0.0), n.cross(along).extend(0.0), n.extend(0.0), (end.w_axis.truncate() + along * z + n * 0.01175).extend(1.0))
            };
            let white = surf(M::SatinGreyPlastic);
            extrude(m, white, print(0.0270, 0.16), &rect(0.0260, 0.0006, 0.0), &[], 0.0002, 0.0);
            text(m, white, print(0.0200, -0.10), "OFF", &TextStyle { tracking: 0.08, ..TextStyle::block(0.0030, 0.0002) });
            glyph(m, print(0.0285, -0.10), "lamp", 0.0048, M::SatinGreyPlastic);
            glyph(m, print(0.0360, -0.10), "headlamp", 0.0048, M::SatinGreyPlastic);
        }
    }
}
