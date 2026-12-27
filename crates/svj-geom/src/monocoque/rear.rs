//! Black frame behind the tub, as the photographs of the bare chassis show it: a box rail from each corner of the roof down
//! over the engine bay, a tall rail below it past the headers, a strut between the two, and the tower at the rear axle that
//! ties both to the wishbone frame and the tail beam. No opening of the closed car shows it: `TubFrame`.
use super::FRAME;
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::PI;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};

const S: Surf = Surf { mat: FRAME, part: PartId::TubFrame };
/// Upper rail: inner and outer side, height of its top at the roof, fall towards the tail, both ends.
const RAIL_X: [f32; 2] = [0.5060, 0.5560];
const RAIL_TOP: f32 = 1.0300;
const RAIL_FALL: f32 = 0.1590;
const RAIL_Z: [f32; 2] = [-0.6150, -1.5200];

/// The left half; `end` is the front end of the suspension's upper rail and the way it points.
pub fn build(m: &mut MeshBuffer, end: (Vec3, Vec3)) {
    upper_rail(m);
    lower_rail(m, end);
    tower(m);
}

/// Points of the profile are (distance towards the tail, height): local X runs to the tail, so the rail grows inwards.
fn from_side(x: f32) -> Mat4 {
    Mat4::from_cols((-Vec3::Z).extend(0.0), Vec3::Y.extend(0.0), Vec3::X.extend(0.0), (Vec3::X * x).extend(1.0))
}

fn upper_rail(m: &mut MeshBuffer) {
    let top = |d: f32| RAIL_TOP + RAIL_FALL * (d + RAIL_Z[0]) * -1.0;
    let (a, step, b) = (-RAIL_Z[0], 1.0900, -RAIL_Z[1]);
    let w = RAIL_X[1] - RAIL_X[0];
    let profile = |a: f32, b: f32, h: f32, drop: f32| fillet(&[v2(a, top(a) - drop - h), v2(b, top(b) - drop - h), v2(b, top(b) - drop), v2(a, top(a) - drop)].map(|p| (p, 0.0030)), 2, true);
    let holes = |list: &[(f32, f32)], h: f32| -> Vec<Vec<Vec2>> { list.iter().map(|&(d, r)| circle(v2(d, top(d) - h * 0.5), r, 20)).collect() };
    // Two lengths, the front one pushed into the taller rear one and welded.
    extrude(m, S, from_side(RAIL_X[0] + 0.0030), &profile(a, step + 0.0200, 0.0550, 0.0030), &holes(&[(0.7000, 0.0090), (0.8600, 0.0140), (1.0200, 0.0090)], 0.0640), w - 0.0060, 0.0025);
    extrude(m, S, from_side(RAIL_X[0]), &profile(step, b, 0.0690, 0.0), &holes(&[(1.1500, 0.0090), (1.3100, 0.0140), (1.4200, 0.0090)], 0.0690), w, 0.0030);
    // Foot on the rear wall of the tub.
    let foot = [v2(-0.6040, 0.9080), v2(-0.5000, 0.9080), v2(-0.5000, 1.0340), v2(-0.6040, 1.0340)];
    let f = Mat4::from_translation(Vec3::Z * -0.6052) * Mat4::from_rotation_y(PI);
    extrude(m, S, f, &rounded(&foot, 0.0080, 4), &[], 0.0080, 0.0016);
    for (x, y) in [(0.5900, 0.9240), (0.5900, 1.0180), (0.5740, 0.9240), (0.5740, 1.0180)] {
        hex_bolt(m, S.with(M::HardwareZinc), shift(f, -x, y, 0.0080), 0.0100, true);
    }
}

/// Straight box between two points, its ends pushed into what it meets.
fn strut(m: &mut MeshBuffer, a: Vec3, b: Vec3, w: f32, h: f32, up: Vec3) {
    sweep(m, S, &[a, b], &rect(w, h, 0.0050), up);
}

fn lower_rail(m: &mut MeshBuffer, (end, way): (Vec3, Vec3)) {
    // Round the slimmer rail of the engine bay, from the tub past the headers to the wishbone frame.
    let p = [v(0.5700, 0.4300, -0.6170), v(0.5560, 0.4220, end.z + 0.1450), end + way * 0.0100];
    sweep(m, S, &bend(&p, 0.040, 5), &rect(0.0400, 0.0860, 0.0060), Vec3::Y);
    let f = Mat4::from_translation(Vec3::Z * -0.6088) * Mat4::from_rotation_y(PI);
    let plate = rounded(&[v2(-0.6280, 0.3640), v2(-0.5160, 0.3640), v2(-0.5160, 0.4980), v2(-0.6280, 0.4980)], 0.0100, 4);
    extrude(m, S, f, &plate, &[], 0.0090, 0.0016);
    for (x, y) in [(0.6140, 0.3780), (0.6140, 0.4840), (0.5300, 0.3780), (0.5300, 0.4840)] {
        hex_bolt(m, S.with(M::HardwareZinc), shift(f, -x, y, 0.0090), 0.0110, true);
    }
    strut(m, v(0.6400, 0.2900, -0.6080), v(0.5620, 0.3950, -0.9800), 0.0320, 0.0400, Vec3::Y);
    // Clear of the battery on the right, of the expansion tank on the left.
    strut(m, v(0.5550, 0.4450, -1.0300), v(0.5550, 0.8450, -1.4350), 0.0280, 0.0360, Vec3::X);
}

/// From the end of the upper rail down to the wishbone frame, behind the anti-roll bar, and on to the tail beam.
fn tower(m: &mut MeshBuffer) {
    let p = [v(0.5420, 0.8600, -1.4950), v(0.5420, 0.6400, -1.5050), v(0.3950, 0.4760, -1.6250), v(0.3300, 0.4760, -1.6000)];
    sweep(m, S, &bend(&p, 0.050, 5), &rect(0.0400, 0.0340, 0.0050), Vec3::Z);
    bevel_box(m, S, Mat4::from_translation(v(0.3460, 0.4800, -1.5760)), Vec3::new(0.0560, 0.0440, 0.1080), 0.0030);
    // Between the liner of the bay and the wiring, over the cooler, on to the bracket that holds it.
    strut(m, v(0.5310, 0.8480, -1.5050), v(0.5190, 0.7970, -1.8560), 0.0280, 0.0480, Vec3::Y);
    bevel_box(m, S, Mat4::from_translation(v(0.5210, 0.7710, -1.8300)), Vec3::new(0.0110, 0.0080, 0.0400), 0.0010);
}
