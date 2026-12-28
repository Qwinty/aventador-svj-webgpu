//! Black frame ahead of the tub, as photographs of a stripped LP700-4 show it from below and from the side: a drilled cross
//! member at the lower wishbones, two broad box rails from there to the crash boxes, the carriers ahead of the front wheels
//! that hold lamp and washer tank, and the tubes over the dampers. No opening of the closed car shows it: `TubFrame`.
use super::FRAME;
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::PI;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};

const S: Surf = Surf { mat: FRAME, part: PartId::TubFrame };
/// Underside and top of cross member and rails.
const LOW: [f32; 2] = [0.1660, 0.2260];
/// Middle of the rail and half its width.
const RAIL: [f32; 2] = [0.3380, 0.0440];
const CROSS_Z: [f32; 2] = [1.5860, 1.6560];
/// The rails start at the frame of the lower wishbones.
const BACK: f32 = 1.5480;
/// Back of the plate that carries the crash box.
const PLATE_Z: f32 = 1.9215;

/// Local x to the left, local y to the front, seen from below: solids grow downwards from height `y`.
fn from_below(y: f32) -> Mat4 {
    Mat4::from_cols(Vec3::X.extend(0.0), Vec3::Z.extend(0.0), (-Vec3::Y).extend(0.0), (Vec3::Y * y).extend(1.0))
}

fn slot(x: f32, y: f32, long: f32, wide: f32) -> Vec<Vec2> {
    let (a, b) = (long * 0.5, wide * 0.5);
    rounded(&[v2(x - a, y - b), v2(x + a, y - b), v2(x + a, y + b), v2(x - a, y + b)], b * 0.98, 6)
}

/// In one piece from side to side.
pub fn cross_member(m: &mut MeshBuffer) {
    let end = RAIL[0] + RAIL[1] + 0.0060;
    let o = [v2(-end, CROSS_Z[0]), v2(end, CROSS_Z[0]), v2(end, CROSS_Z[1]), v2(-end, CROSS_Z[1])];
    let mid = (CROSS_Z[0] + CROSS_Z[1]) * 0.5;
    let holes = [-0.2150, -0.0720, 0.0720, 0.2150].map(|x| slot(x, mid, 0.0700, 0.0260));
    extrude(m, S, from_below(LOW[1]), &rounded(&o, 0.0060, 3), &holes, LOW[1] - LOW[0], 0.0030);
    // Tube over the dampers from side to side.
    tube(m, S, &[v(-0.3600, 0.6500, 1.5400), v(0.0, 0.6500, 1.5400), v(0.3600, 0.6500, 1.5400)], 0.0110, 14);
}

/// The left half.
pub fn build(m: &mut MeshBuffer) {
    rail(m);
    carrier(m);
    tubes(m);
}

fn rail(m: &mut MeshBuffer) {
    let (x0, x1) = (RAIL[0] - RAIL[1], RAIL[0] + RAIL[1]);
    let o = [v2(x0, BACK), v2(x1, BACK), v2(x1, PLATE_Z + 0.0010), v2(x0, PLATE_Z + 0.0010)];
    let holes = [circle(v2(RAIL[0], 1.7000), 0.0080, 16), circle(v2(RAIL[0] + 0.0200, 1.7900), 0.0060, 14), circle(v2(RAIL[0] - 0.0200, 1.8600), 0.0060, 14)];
    extrude(m, S, from_below(LOW[1] - 0.0020), &rounded(&o, 0.0040, 3), &holes, LOW[1] - LOW[0] - 0.0040, 0.0030);
    // Weld where the two boxes meet.
    let bead = [v2(x0 - 0.0010, CROSS_Z[1] - 0.0030), v2(x1 + 0.0010, CROSS_Z[1] - 0.0030), v2(x1 + 0.0010, CROSS_Z[1] + 0.0040), v2(x0 - 0.0010, CROSS_Z[1] + 0.0040)];
    extrude(m, S, from_below(LOW[1] - 0.0010), &rounded(&bead, 0.0030, 3), &[], LOW[1] - LOW[0] - 0.0020, 0.0024);
    // Plate up to the crash box, with a web behind it.
    let front = Mat4::from_translation(Vec3::Z * (PLATE_Z - 0.0006));
    let plate = [v2(x0 + 0.0060, LOW[0] - 0.0040), v2(x1 + 0.0060, LOW[0] - 0.0040), v2(x1 + 0.0160, 0.4000), v2(0.3040, 0.4000), v2(0.3040, 0.2500)];
    extrude(m, S, front, &rounded(&plate, 0.0060, 3), &[circle(v2(RAIL[0] + 0.0150, 0.2620), 0.0130, 20)], 0.0070, 0.0014);
    let web = [v2(-PLATE_Z - 0.0010, 0.2230), v2(-1.8000, 0.2230), v2(-PLATE_Z - 0.0010, 0.3100)];
    let side = Mat4::from_cols((-Vec3::Z).extend(0.0), Vec3::Y.extend(0.0), Vec3::X.extend(0.0), (Vec3::X * (RAIL[0] - 0.0030)).extend(1.0));
    extrude(m, S, side, &rounded(&web, 0.0020, 2), &[], 0.0060, 0.0010);
    // Jacking lug under the rail.
    let lug = [v2(RAIL[0] - 0.0170, 1.7300), v2(RAIL[0] + 0.0170, 1.7300), v2(RAIL[0] + 0.0170, 1.7700), v2(RAIL[0] - 0.0170, 1.7700)];
    extrude(m, S, from_below(LOW[0] + 0.0030), &rounded(&lug, 0.0050, 3), &[], 0.0160, 0.0016);
    hex_bolt(m, S.with(M::HardwareZinc), axis(v(RAIL[0], LOW[0] - 0.0130, 1.7500), -Vec3::Y), 0.0100, true);
}

/// Light angle frame ahead of the front wheel: two struts from the rail, an upright, a seat for the lamp on it.
fn carrier(m: &mut MeshBuffer) {
    let x = 0.6300;
    let angle = [v2(-0.0140, -0.0140), v2(0.0140, -0.0140), v2(0.0140, -0.0105), v2(-0.0105, -0.0105), v2(-0.0105, 0.0140), v2(-0.0140, 0.0140)];
    let outer = RAIL[0] + RAIL[1] - 0.0040;
    for (from, to) in [(v(outer, 0.2000, 1.6950), v(x, 0.2100, 1.8180)), (v(outer, 0.2000, 1.8450), v(x, 0.2100, 1.8400))] {
        sweep(m, S, &[from, to], &angle, Vec3::Y);
    }
    // Gusset between rail and rear strut.
    let gusset = [v2(outer, 1.6620), v2(outer, 1.7450), v2(0.4550, 1.7350), v2(0.4450, 1.7180)];
    extrude(m, S, from_below(0.1900), &rounded(&gusset, 0.0030, 3), &[], 0.0040, 0.0010);
    // Upright: a pressed strip with lightening holes, its flange towards the wheel.
    let face = Mat4::from_translation(Vec3::Z * 1.8300);
    let strip = [v2(x - 0.0240, 0.1750), v2(x + 0.0240, 0.1750), v2(x + 0.0340, 0.5000), v2(x - 0.0140, 0.5000)];
    let holes: Vec<Vec<Vec2>> = [0.2700, 0.3300, 0.3900].iter().map(|&y| circle(v2(x + 0.0010 + (y - 0.1750) * 0.0310, y), 0.0110, 18)).collect();
    extrude(m, S, face, &rounded(&strip, 0.0060, 3), &holes, 0.0035, 0.0010);
    let flange = Mat4::from_translation(v(x - 0.0190, 0.3370, 1.8180));
    bevel_box(m, S, flange, Vec3::new(0.0035, 0.3200, 0.0280), 0.0008);
    // Seat of the lamp: a lug bent forward at the top.
    let lug = [v2(x - 0.0080, 1.8280), v2(x + 0.0320, 1.8280), v2(x + 0.0320, 1.8800), v2(x - 0.0080, 1.8800)];
    extrude(m, S, from_below(0.4960), &rounded(&lug, 0.0080, 3), &[], 0.0040, 0.0010);
    pin(m, S.with(M::RubberSeal), axis(v(x + 0.0120, 0.4950, 1.8600), Vec3::Y), 0.0100, 0.0090, 0.0015, 18);
    // Shelf of the washer tank, on the left only in the car; the bracket is on both sides.
    let shelf = [v2(0.5400, 1.8280), v2(0.6700, 1.8280), v2(0.6700, 1.8850), v2(0.5400, 1.8850)];
    extrude(m, S, from_below(0.2330), &rounded(&shelf, 0.0080, 3), &[], 0.0030, 0.0010);
}

/// Tubes over the damper from the wall of the tub to the upper nose rail, and a tie to the middle of the wall.
fn tubes(m: &mut MeshBuffer) {
    let wall = 1.0330;
    // The left foot stands between the steering column and the brake's reservoir.
    let feet = [v(0.3600, 0.6320, wall), v(0.0900, 0.6250, wall)];
    let top = v(0.3600, 0.6500, 1.5400);
    let main = [feet[0], v(0.3600, 0.6320, 1.0650), v(0.3500, 0.6950, 1.1700), v(0.3560, 0.6950, 1.4200), top, v(0.3400, 0.4020, 1.7080)];
    tube(m, S, &bend(&main, 0.060, 4), 0.0130, 16);
    let tie = [feet[1], v(0.0900, 0.6250, 1.0750), v(0.1250, 0.6950, 1.2000), v(0.2700, 0.6950, 1.4200), top];
    tube(m, S, &bend(&tie, 0.060, 4), 0.0110, 14);
    for (foot, r) in [(feet[0], 0.0130), (feet[1], 0.0110)] {
        let f = Mat4::from_translation(foot);
        extrude(m, S, f, &rounded(&[v2(-0.0280, -0.0220), v2(0.0280, -0.0220), v2(0.0280, 0.0220), v2(-0.0280, 0.0220)], 0.0080, 4), &[], 0.0060, 0.0012);
        ring(m, S, shift(f, 0.0, 0.0, 0.0055), r - 0.0010, r + 0.0030, 0.0030, 0.0014, 16);
        for x in [-0.0210, 0.0210] {
            hex_bolt(m, S.with(M::HardwareZinc), shift(f, x, 0.0140 * x.signum(), 0.0060), 0.0080, true);
        }
    }
    // Mount of the cowl on the front end.
    let seat = frame(top + Vec3::Y * 0.0080, Vec3::Y, Vec3::Z) * Mat4::from_rotation_z(PI * 0.5);
    pin(m, S, seat, 0.0170, 0.0120, 0.0020, 24);
    pin(m, S.with(M::RubberSeal), shift(seat, 0.0, 0.0, 0.0115), 0.0140, 0.0080, 0.0020, 24);
}
