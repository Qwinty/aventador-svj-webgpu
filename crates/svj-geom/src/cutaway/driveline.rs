//! Propeller shaft, Haldex Gen-IV coupling, both final drives. The shaft climbs from the gearbox to the front axle drive.
//! That is one bolted unit (diagram 521 01): the differential's case in front (`suspension::front_differential`), behind it
//! the coupling. The ribbed drum of diagram 409 02 is the coupling's clutch basket and stands inside, on the pinion shaft.
use super::gearbox::{mesh_turn, CROWN_R};
use super::steel::{grind_teeth, BODY, GROUND};
use super::ROUND;
use super::lean::collar;
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::{FRONT_DIFF, HALDEX, REAR, REAR_FINAL_DRIVE};
use svj_core::{MaterialId as M, PartId};
use svj_sim::drives::{prop_line, CROWN_TEETH, DROP_TEETH, FRONT_BEVEL_TEETH};

/// First plate of the clutch pack, and the end wall of its basket, just behind the case of the crown wheel.
const PACK: f32 = 1.1600;
const BASKET_END: f32 = 1.2505;
/// Tail end of the coupling's case, and the joint where it is bolted to the differential's.
const CASE_TAIL: f32 = 0.9580;
pub const CASE_JOINT: f32 = 1.2050;
/// Pitch radius of the front crown wheel.
const FRONT_CROWN_R: f32 = 0.0520;
/// Drop gears of the rear axle: middle plane, and half their width.
const DROP_X: f32 = 0.1283;
const DROP_W: f32 = 0.0036;

fn on_shaft(z: f32) -> Mat4 {
    Mat4::from_translation(HALDEX.with_z(z))
}

/// Propeller shaft and cases.
pub fn build(m: &mut MeshBuffer) {
    prop_shaft(m);
    haldex_flange(m);
    haldex_casing(m);
    drop_case(m, 1.0);
    drop_case(m, -1.0);
}

pub fn internals(m: &mut MeshBuffer) {
    haldex(m);
    rear_final_drive(m);
    front_internals(m);
}

/// Straight bevel gear whose pitch cone has its tip at `apex` and opens along `axis`. `mate` is the
/// axis of the other gear, `r` and `mate_r` are the pitch radii of both, `face` the tooth length.
/// At rest the teeth of the `lead` gear point at the mate's gaps.
#[allow(clippy::too_many_arguments)]
pub fn bevel(m: &mut MeshBuffer, s: Surf, apex: Vec3, axis: Vec3, mate: Vec3, teeth: usize, r: f32, mate_r: f32, face: f32, lead: bool) {
    let long = r.hypot(mate_r);
    let (sin, cos) = (r / long, mate_r / long);
    let md = 2.0 * r / teeth as f32;
    let f = Mat4::from_cols(mate.extend(0.0), axis.cross(mate).extend(0.0), axis.extend(0.0), apex.extend(1.0));
    let turn = Vec2::from_angle(if lead { 0.0 } else { PI / teeth as f32 });
    let outline = toothed(teeth, r - 1.22 * md, r + 0.92 * md, 0.285, 0.095);
    let from = m.vertices.len();
    extrude_warped(m, s, &outline, &[circle(Vec2::ZERO, r - 2.4 * md, 40)], face, 0.0003, 2, |p| {
        let k = 1.0 - (face - p.z) / long;
        let q = turn.rotate(p.truncate());
        let out = q.length() - r;
        f.transform_point3((q.normalize() * (r + out * cos) * k).extend((mate_r - out * sin) * k))
    });
    grind_teeth(m, from, f);
}

/// Outer race of a joint of the propeller shaft with its bolted flange, open along local Z; `mouth` is its depth.
pub fn joint_flange(m: &mut MeshBuffer, part: PartId, f: Mat4, mouth: f32) {
    let s = Surf::new(M::SteelDark, part);
    let race = [
        (v2(0.0, 0.0), 0.0), (v2(0.0500, 0.0), 0.0010), (v2(0.0500, 0.0110), 0.0015), (v2(0.0360, 0.0125), 0.002), (v2(0.0330, 0.0160), 0.002), (v2(0.0330, mouth), 0.0010), (v2(0.0295, mouth), 0.0008), (v2(0.0295, 0.0060), 0.002), (v2(0.0, 0.0060), 0.0),
    ];
    lathe(m, s, f, &fillet(&race, 2, false), ROUND);
    for i in 0..6 {
        let e = Vec2::from_angle(i as f32 / 6.0 * TAU) * 0.0440;
        socket_bolt(m, s.with(M::HardwareZinc), f * Mat4::from_translation(e.extend(0.0110)), 0.0036);
    }
}

fn prop_shaft(m: &mut MeshBuffer) {
    let s = Surf::new(M::SteelDark, PartId::PropShaft);
    let [a, b] = prop_line();
    let n = a.distance(b);
    let f = frame(a, b - a, Vec3::Y);
    // Inner joint, slim neck, thick tube with a stepped end, and the same again; the outer races belong to the shafts it links.
    let half = [
        (-0.0100, 0.0230, 0.004), (0.0100, 0.0230, 0.004), (0.0130, 0.0120, 0.002), (0.0560, 0.0120, 0.002), (0.0590, 0.0230, 0.003), (0.0660, 0.0300, 0.004), (0.0700, 0.0330, 0.0015), (0.0780, 0.0330, 0.0010), (0.0790, 0.0315, 0.0005),
    ];
    let mut p = vec![(v2(0.0, half[0].0), 0.0)];
    p.extend(half.iter().map(|&(z, r, b)| (v2(r, z), b)));
    p.extend(half.iter().rev().map(|&(z, r, b)| (v2(r, n - z), b)));
    p.push((v2(0.0, n - half[0].0), 0.0));
    lathe(m, s, f, &fillet(&p, 3, false), ROUND);
    // Rubber boots over the joints.
    for (z, turn) in [(0.0090, 0.0), (n - 0.0090, PI)] {
        bellows(m, s.with(M::HoseRubber), shift(f, 0.0, 0.0, z) * Mat4::from_rotation_x(turn), 0.0352, 0.0205, 0.0430, 3, 0.0035);
    }
    ring(m, s.with(M::AnodizedGold), shift(f, 0.0, 0.0, n * 0.5), 0.0313, 0.0320, 0.0300, 0.0002, ROUND);
}

/// Wet clutch pack: bronze discs on the hub that the prop shaft turns, steel plates in the ribbed basket of the pinion shaft.
fn haldex_flange(m: &mut MeshBuffer) {
    // Race of the prop shaft's front joint, the unit's flange and the neck that runs into the case.
    let [_, joint] = prop_line();
    let tail = HALDEX.z - 0.0040;
    let turned = on_shaft(tail) * Mat4::from_rotation_y(PI);
    joint_flange(m, PartId::DriveFlangeFront, turned, tail - joint.z + 0.0140);
    let flange = Surf::new(M::SteelPolished, PartId::DriveFlangeFront);
    let neck = [
        (v2(0.0, tail + 0.0004), 0.0), (v2(0.0500, tail + 0.0004), 0.001), (v2(0.0500, tail + 0.0100), 0.002), (v2(0.0400, tail + 0.0130), 0.005), (v2(0.0250, tail + 0.0300), 0.008), (v2(0.0185, tail + 0.0420), 0.004), (v2(0.0185, CASE_TAIL + 0.0120), 0.0), (v2(0.0, CASE_TAIL + 0.0120), 0.0),
    ];
    lathe(m, flange, on_shaft(0.0), &fillet(&neck, 3, false), ROUND);
}

fn haldex(m: &mut MeshBuffer) {
    let s = Surf::new(GROUND, PartId::HaldexClutch);
    let plates = 17;
    let last = PACK + plates as f32 * 0.0046;
    let start = CASE_TAIL + 0.0124;
    let hub = [
        (v2(0.0, start), 0.0), (v2(0.0185, start), 0.0), (v2(0.0185, PACK - 0.0220), 0.001), (v2(0.0260, PACK - 0.0200), 0.001), (v2(0.0260, last + 0.0060), 0.001), (v2(0.0, last + 0.0060), 0.0),
    ];
    lathe(m, s, on_shaft(0.0), &fillet(&hub, 2, false), 40);
    let out = Surf::new(GROUND, PartId::FrontInputShaft);
    for i in 0..plates {
        let at = on_shaft(PACK + i as f32 * 0.0046);
        // Behind the first two one sees only the rims, through the gap round the piston: no rounded edges there.
        let edge = if i < 2 { 0.0003 } else { 0.0 };
        if i % 2 == 0 {
            extrude(m, out, at, &toothed(18, 0.0480, 0.0512, 0.30, 0.22), &[circle(Vec2::ZERO, 0.0290, 40)], 0.0026, edge);
        } else {
            collar(m, s.with(M::AnodizedGold), at, 0.0255, 0.0470, 0.0030, edge, ROUND);
        }
    }
    // Piston that presses the pack, on its tail side.
    let piston = [(v2(0.0262, 0.0), 0.0), (v2(0.0490, 0.0), 0.001), (v2(0.0490, -0.0080), 0.001), (v2(0.0300, -0.0100), 0.001), (v2(0.0262, -0.0100), 0.0)].map(|(p, r)| (v2(p.x, p.y - 0.0010), r));
    let piston: Vec<_> = piston.into_iter().rev().collect();
    lathe(m, s.with(M::AluminumMachined), on_shaft(PACK), &fillet(&piston, 2, false), ROUND);
    // Basket round the plates with the ribs of diagram 409 02, its end wall, and the pinion shaft.
    let mouth = PACK - 0.0020;
    let basket = [(v2(0.0510, mouth), 0.0), (v2(0.0535, mouth), 0.0006), (v2(0.0535, BASKET_END + 0.0050), 0.002), (v2(0.0130, BASKET_END + 0.0060), 0.0), (v2(0.0, BASKET_END + 0.0060), 0.0)];
    lathe(m, out, on_shaft(0.0), &fillet(&basket, 2, false), ROUND);
    let inside = [(v2(0.0, BASKET_END), 0.0), (v2(0.0510, BASKET_END), 0.001), (v2(0.0510, mouth), 0.0)];
    lathe(m, out, on_shaft(0.0), &fillet(&inside, 2, false), ROUND);
    extrude(m, out, on_shaft(mouth + 0.0060), &toothed(44, 0.0534, 0.0562, 0.30, 0.22), &[circle(Vec2::ZERO, 0.0516, 48)], BASKET_END - mouth - 0.0080, 0.0003);
    let [pinion, crown] = FRONT_BEVEL_TEETH;
    let r = FRONT_CROWN_R * pinion as f32 / crown as f32;
    let heel = FRONT_DIFF.z - FRONT_CROWN_R;
    // Slim enough to end inside the pinion, below the roots of its teeth.
    pin(m, out, on_shaft(BASKET_END + 0.0040), 0.0105, heel + 0.0020 - BASKET_END, 0.0010, 32);
    bevel(m, out.with(M::SteelDark), FRONT_DIFF, -Vec3::Z, -Vec3::X, pinion, r, FRONT_CROWN_R, 0.0150, true);
}

/// Case of the coupling with its pump, control motor and filter; bolted to the differential.
fn haldex_casing(m: &mut MeshBuffer) {
    let g = Surf::new(M::AluminumCast, PartId::HaldexCasing);
    let z = |at: f32| at - CASE_TAIL;
    let case = [
        (v2(0.0195, 0.0160), 0.0), (v2(0.0195, 0.0), 0.0005), (v2(0.0330, 0.0), 0.002), (v2(0.0380, 0.0240), 0.006), (v2(0.0580, 0.0380), 0.008), (v2(0.0620, 0.0600), 0.006), (v2(0.0640, z(CASE_JOINT) - 0.0140), 0.0010),
        (v2(0.0760, z(CASE_JOINT) - 0.0140), 0.001), (v2(0.0760, z(CASE_JOINT) - 0.0002), 0.0008), (v2(0.0590, z(CASE_JOINT) - 0.0002), 0.0),
    ];
    lathe(m, g, on_shaft(CASE_TAIL), &fillet(&case, 3, false), ROUND);
    ring(m, g.with(M::RubberSeal), on_shaft(CASE_TAIL - 0.0012), 0.0189, 0.0280, 0.0030, 0.0005, ROUND);
    let beside = |x: f32, y: f32, z: f32| Vec3::new(HALDEX.x + x, HALDEX.y + y, z);
    for i in 0..10 {
        let e = Vec2::from_angle((i as f32 + 0.5) / 10.0 * TAU);
        hex_bolt(m, g.with(M::HardwareZinc), on_shaft(CASE_JOINT - 0.0138) * Mat4::from_translation((e * 0.0700).extend(0.0)) * Mat4::from_rotation_x(PI), 0.0060, true);
        // Ribs along the case, between the bolts.
        let q = |r: f32, z: f32| beside(e.x * r, e.y * r, z);
        sweep(m, g, &[q(0.0570, 1.0060), q(0.0625, 1.0300), q(0.0640, 1.1680)], &rect(0.0050, 0.0080, 0.0012), e.extend(0.0));
    }
    let along = |x: f32, y: f32, z: f32| frame(beside(x, y, z), -Vec3::Z, Vec3::Y);
    // Control motor over it on the right, with the ribbed cap of the diagram.
    let can = along(-0.0400, 0.0480, 1.1500);
    pin(m, g, can, 0.0270, 0.0980, 0.0040, 40);
    pin(m, g.with(M::SatinBlackPlastic), shift(can, 0.0, 0.0, 0.0976), 0.0235, 0.0060, 0.0012, 36);
    for i in 0..3 {
        bevel_box(m, g.with(M::SatinBlackPlastic), shift(can, 0.0, 0.0, 0.1040) * Mat4::from_rotation_z(i as f32 * PI / 3.0), Vec3::new(0.0420, 0.0040, 0.0050), 0.0008);
    }
    // Filter with its screwed cap on the left, pump under the case with its plug, the valve plate below.
    let filter = along(0.0540, 0.0040, 1.0900);
    pin(m, g, filter, 0.0215, 0.0560, 0.0030, 36);
    pin(m, g.with(M::SatinBlackPlastic), shift(filter, 0.0, 0.0, 0.0550), 0.0185, 0.0340, 0.0025, 36);
    let pump = along(0.0260, -0.0580, 1.1240);
    pin(m, g, pump, 0.0250, 0.0520, 0.0030, 36);
    pin(m, g.with(M::SatinBlackPlastic), shift(pump, 0.0, 0.0, 0.0510), 0.0225, 0.0620, 0.0040, 36);
    pin(m, g.with(M::SteelPolished), shift(pump, 0.0, 0.0, 0.1120), 0.0070, 0.0120, 0.0015, 20);
    bevel_box(m, g, Mat4::from_translation(beside(-0.0130, -0.0760, 1.0600)), Vec3::new(0.0780, 0.0220, 0.1000), 0.0050);
    bevel_box(m, g.with(M::InteriorPlastic), Mat4::from_translation(beside(-0.0330, -0.0660, 1.0050)), Vec3::new(0.0260, 0.0180, 0.0260), 0.0030);
}

/// Frame in the plane of the drop gears: local X up, local Y forward, local Z to the car's left.
fn across(p: Vec3, x: f32) -> Mat4 {
    Mat4::from_cols(Vec3::Y.extend(0.0), Vec3::Z.extend(0.0), Vec3::X.extend(0.0), p.with_x(x).extend(1.0))
}

/// Crown wheel under the crank, side shafts, and on each flank a pair of gears up to the driveshaft
/// flange, in a flat case bolted to the block.
fn rear_final_drive(m: &mut MeshBuffer) {
    let (low, high) = (REAR_FINAL_DRIVE, REAR.halfshaft_inboard);
    let s = Surf::new(BODY, PartId::RearFinalDrive);
    let [pinion, crown] = CROWN_TEETH;
    let pinion_r = CROWN_R * pinion as f32 / crown as f32;
    bevel(m, s, low, -Vec3::X, Vec3::Z, crown, CROWN_R, pinion_r, 0.0110, false);
    // Crown carrier with the differential.
    let half = |x: f32, r: f32, b: f32| (v2(r, x), b);
    let carrier = [
        half(-0.0420, 0.0, 0.0), half(-0.0420, 0.0150, 0.001), half(-0.0300, 0.0150, 0.001), half(-0.0290, CROWN_R - 0.0040, 0.001), half(-0.0195, CROWN_R - 0.0040, 0.001), half(-0.0185, 0.0160, 0.004), half(0.0060, 0.0160, 0.002), half(0.0070, 0.0100, 0.001), half(0.0070, 0.0, 0.0),
    ];
    lathe(m, s.with(M::AluminumMachined), across(low, 0.0), &fillet(&carrier, 2, false), ROUND);

    let teeth = DROP_TEETH.map(|n| n as u32);
    let (from, to) = (v2(low.y, low.z), v2(high.y, high.z));
    let md = 2.0 * from.distance(to) / (teeth[0] + teeth[1]) as f32;
    let turn = mesh_turn(0.0, teeth[0], to - from, teeth[1]);
    for (i, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let gear = |m: &mut MeshBuffer, part: PartId, p: Vec3, n: u32, turn: f32| {
            let s = Surf::new(BODY, part);
            let r = n as f32 * md * 0.5;
            let f = across(p, DROP_X * side - DROP_W);
            let from = m.vertices.len();
            extrude(m, s, f * Mat4::from_rotation_z(turn), &toothed(n as usize, r - 1.22 * md, r + 0.92 * md, 0.285, 0.095), &[circle(Vec2::ZERO, r - 3.2 * md, 48)], 2.0 * DROP_W, 0.0004);
            grind_teeth(m, from, f);
            let web = r - 3.2 * md + 0.0004;
            let holes: Vec<Vec<Vec2>> = (0..6).map(|k| circle(Vec2::from_angle(k as f32 / 6.0 * TAU) * (web + 0.014) * 0.5, (web - 0.014) * 0.30, 20)).collect();
            extrude(m, s, shift(f, 0.0, 0.0, 0.0015), &circle(Vec2::ZERO, web, 48), &holes, 2.0 * DROP_W - 0.0030, 0.0004);
        };
        let shaft = PartId::RearFinalDrive.nth(1 + i);
        gear(m, shaft, low, teeth[0], 0.0);
        // The side shaft starts at the carrier, which reaches further out on the right.
        let start = if side > 0.0 { 0.0076 } else { 0.0426 };
        let f = frame(low.with_x(start * side), Vec3::X * side, Vec3::Y);
        pin(m, Surf::new(M::SteelDark, shaft), f, 0.0095, DROP_X + DROP_W + 0.0006 - start, 0.0008, 32);

        let axle = PartId::RearFinalDrive.nth(3 + i);
        gear(m, axle, high, teeth[1], turn);
        let f = frame(high.with_x((DROP_X - DROP_W - 0.0006) * side), Vec3::X * side, Vec3::Y);
        pin(m, Surf::new(M::SteelDark, axle), f, 0.0140, high.x - 0.0024 - (DROP_X - DROP_W - 0.0006), 0.0008, 32);

        // The housing of the driveshaft's inner joint turns with the axle; the shaft leaves it at an angle.
        crate::suspension::joint_housing(m, Surf::new(M::SteelDark, axle), frame(high.with_x(high.x * side), Vec3::X * side, Vec3::Y), 0.0430);
    }
}

/// One flank of the final drive's case, after photographs of the loose part: a round casting about the output, a scalloped
/// cover with eight bolts on its face, two eyes on webs, an oil plug and a type plate. The real case is one piece right across;
/// here the block fills its middle.
fn drop_case(m: &mut MeshBuffer, side: f32) {
    let s = Surf::new(M::AluminumCast, PartId::EngineCasing);
    let zinc = s.with(M::HardwareZinc);
    let (low, high) = (REAR_FINAL_DRIVE, REAR.halfshaft_inboard);
    // Local X forward on the left, backward on the right, so that both cases face outwards.
    let f = frame(Vec3::X * 0.0980 * side, Vec3::X * side, Vec3::Y);
    let local = |z: f32, y: f32| v2(-z * side, y);
    let out = local(high.z, high.y);
    let at = |p: Vec2, z: f32| shift(f, p.x, p.y, z);
    // Middle of the round case, a little below the output, and the depth of its face and of the cover's.
    let drum = local(high.z, 0.2840);
    let (face, cover, hub) = (0.0358, 0.0394, 0.0406);
    // The gears run just under the face. The wide part starts outside the cylinder liners, its foot on the block.
    let wide = 0.0200;
    let nose = (local(low.z, low.y), 0.0475);
    extrude(m, s, shift(f, 0.0, 0.0, wide), &hull(&[(drum, 0.1040), nose], 96), &[], face - wide, 0.0060);
    extrude(m, s, f, &hull(&[(out, 0.0675), nose], 72), &[], wide + 0.0020, 0.0008);
    // Cast ribs run over the edge of the face.
    for k in 0..11 {
        let a = 0.30 + 0.13 * k as f32;
        let q = drum + Vec2::from_angle(if side > 0.0 { a } else { PI - a }) * 0.0930;
        let turn = Mat4::from_rotation_z(if side > 0.0 { a } else { PI - a });
        bevel_box(m, s, at(q, face - 0.0050) * turn, Vec3::new(0.0200, 0.0026, 0.0136), 0.0010);
    }
    // Cover: a disc with a lug round each bolt, its machined hub and the shaft's seal.
    let lugs = 8;
    let edge: Vec<Vec2> = (0..160)
        .map(|i| {
            let a = i as f32 / 160.0 * TAU;
            let near = (a * lugs as f32 / TAU).rem_euclid(1.0) - 0.5;
            let lug = (1.0 - (near / 0.27).powi(2)).max(0.0).sqrt();
            out + Vec2::from_angle(a) * (0.0635 + 0.0115 * lug)
        })
        .collect();
    extrude(m, s, shift(f, 0.0, 0.0, face - 0.0006), &edge, &[], cover - face + 0.0006, 0.0014);
    for k in 0..lugs {
        let q = out + Vec2::from_angle((k as f32 + 0.5) / lugs as f32 * TAU) * 0.0660;
        hex_bolt(m, zinc, at(q, cover), 0.0072, true);
    }
    let seal = [(v2(0.0200, cover - 0.0006), 0.0), (v2(0.0480, cover - 0.0006), 0.0), (v2(0.0480, hub), 0.0010), (v2(0.0400, hub), 0.0006), (v2(0.0390, hub - 0.0014), 0.0006), (v2(0.0200, hub - 0.0014), 0.0004), (v2(0.0200, cover - 0.0006), 0.0)];
    lathe(m, s.with(M::AluminumMachined), at(out, 0.0), &fillet(&seal, 2, false), ROUND);
    let lip = [(v2(0.0146, cover - 0.0006), 0.0), (v2(0.0204, cover - 0.0006), 0.0), (v2(0.0204, hub - 0.0008), 0.0006), (v2(0.0146, hub - 0.0008), 0.0006), (v2(0.0146, cover - 0.0006), 0.0)];
    lathe(m, s.with(M::HoseRubber), at(out, 0.0), &fillet(&lip, 2, false), ROUND);
    // Eyes for the bolts to the block, each on an arm with a web. The feet stay off the upper gear inside.
    for (z, y, foot) in [(-1.1550, 0.3700, local(-1.1876, 0.3467)), (-1.3460, 0.3700, local(-1.3124, 0.3467))] {
        let eye = local(z, y);
        extrude(m, s, shift(f, 0.0, 0.0, wide + 0.0010), &hull(&[(eye, 0.0105), (foot, 0.0120)], 40), &[], 0.0090, 0.0020);
        pin(m, s, at(eye, wide), 0.0130, 0.0160, 0.0016, density::round(32));
        hex_bolt(m, zinc, at(eye, wide + 0.0160), 0.0084, true);
    }
    // Oil plug on its boss, and the plate riveted to the back of the left case.
    let plug = local(-1.3180, 0.2230);
    pin(m, s, at(plug, face - 0.0010), 0.0150, 0.0040, 0.0012, density::round(36));
    socket_bolt(m, zinc, at(plug, face + 0.0030), 0.0074);
    if side > 0.0 {
        let back = frame(Vec3::new(0.1256, 0.2840, high.z - 0.1038), -Vec3::Z, Vec3::Y);
        extrude(m, s.with(M::AluminumMachined), back, &rect(0.0080, 0.0400, 0.0008), &[], 0.0008, 0.0002);
        for [x, y] in [[0.0, 0.0178], [0.0, -0.0178]] {
            pin(m, zinc, shift(back, x, y, 0.0006), 0.0013, 0.0010, 0.0003, 10);
        }
    }
}

/// Crown wheel, carrier and flange stubs inside the case of the front differential.
fn front_internals(m: &mut MeshBuffer) {
    let s = Surf::new(BODY, PartId::FrontDiffInternals);
    let [pinion, crown] = FRONT_BEVEL_TEETH;
    let pinion_r = FRONT_CROWN_R * pinion as f32 / crown as f32;
    bevel(m, s, FRONT_DIFF, -Vec3::X, -Vec3::Z, crown, FRONT_CROWN_R, pinion_r, 0.0150, false);
    let half = |x: f32, r: f32, b: f32| (v2(r, x), b);
    let carrier = [
        half(-0.0940, 0.0, 0.0), half(-0.0940, 0.0200, 0.001), half(-0.0340, 0.0200, 0.002), half(-0.0330, FRONT_CROWN_R - 0.0050, 0.001), half(-0.0225, FRONT_CROWN_R - 0.0050, 0.001), half(-0.0215, 0.0310, 0.003), half(0.0300, 0.0310, 0.006), half(0.0340, 0.0200, 0.002), half(0.0940, 0.0200, 0.001), half(0.0940, 0.0, 0.0),
    ];
    lathe(m, s.with(M::AluminumMachined), across(FRONT_DIFF, FRONT_DIFF.x), &fillet(&carrier, 2, false), ROUND);
}
