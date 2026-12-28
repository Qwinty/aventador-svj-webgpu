//! Rear axle: three equal wheels carry the drive from the gearbox's output to an open shaft along the engine's right side
//! (parts diagram 521 02, `real_l539_engine_3.jpg`); in the snout of the differential's case a pair of wheels hands it to the
//! bevel pinion, from the crown wheel under the crank it goes to both flanks and up to the driveshafts.
use super::driveline::bevel;
use super::skin::{outline, pin, ring, skin};
use super::steel::{grind_teeth, BODY, GROUND};
use super::ROUND;
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::{v, INPUT_SHAFT, OUTPUT_SHAFT, REAR, REAR_FINAL_DRIVE, REAR_PINION, REAR_SHAFT, REAR_SHAFT_Z, REAR_STEP_IDLER};
use svj_core::{MaterialId as M, PartId};
use svj_sim::drives::{CROWN_TEETH, DROP_TEETH, SIDE_TEETH, STEP_TEETH};

const OUT: Vec2 = Vec2::from_array(OUTPUT_SHAFT);
const IDLER: Vec2 = Vec2::from_array(REAR_STEP_IDLER);
const SHAFT: Vec2 = Vec2::from_array(REAR_SHAFT);
const PINION: Vec2 = Vec2::from_array(REAR_PINION);
/// The three equal wheels between clutch and gearbox: tail-side face and width.
const SIDE_Z: f32 = -0.5300;
const SIDE_W: f32 = 0.0165;
/// The pair in the snout of the differential.
const STEP_Z: f32 = -1.1655;
const STEP_W: f32 = 0.0165;
/// Helix advance of a driving wheel over its width, radians.
const HELIX: f32 = 0.14;
/// Pitch radius of the crown wheel, as large as the crank leaves room for, and length of its teeth.
const CROWN_R: f32 = 0.0310;
const CROWN_FACE: f32 = 0.0105;
/// Drop gears: middle plane, and half their width.
const DROP_X: f32 = 0.1283;
const DROP_W: f32 = 0.0036;
/// Tail end of the bell and front of the differential's snout: between them the shaft lies open.
const SNOUT_Z: f32 = -1.1200;

fn on(c: Vec2, z: f32) -> Mat4 {
    Mat4::from_translation(c.extend(z))
}

/// Open shaft, output flanges and the casings.
pub fn build(m: &mut MeshBuffer) {
    shaft(m);
    side_case(m);
    snout(m);
    bridge(m);
    for (i, side) in [1.0f32, -1.0].into_iter().enumerate() {
        flank(m, side);
        // Housing of the driveshaft's inner joint, bolted to the output; the driveshaft leaves it at an angle.
        let at = REAR.halfshaft_inboard;
        crate::suspension::joint_housing(m, Surf::new(M::SteelDark, PartId::RearAxleFlange.nth(i)), frame(at.with_x(at.x * side), Vec3::X * side, Vec3::Y), 0.0430);
    }
}

pub fn internals(m: &mut MeshBuffer) {
    side_wheels(m);
    step(m);
    final_drive(m);
}

/// Helical wheel; `turn` is where a tooth points at rest, `twist` the advance over its width.
#[allow(clippy::too_many_arguments)]
fn wheel(m: &mut MeshBuffer, part: PartId, c: Vec2, z: f32, width: f32, teeth: usize, module: f32, turn: f32, twist: f32, bore: f32) {
    let s = Surf::new(BODY, part);
    let r = teeth as f32 * module * 0.5;
    let f = on(c, z) * Mat4::from_rotation_z(turn);
    let from = m.vertices.len();
    let rim = r - 3.0 * module;
    extrude_warped(m, s, &toothed(teeth, r - 1.22 * module, r + 0.92 * module, 0.285, 0.095), &[circle(Vec2::ZERO, rim, 40)], width, 0.0004, 2, |p| {
        f.transform_point3(Vec2::from_angle(twist * p.z / width).rotate(p.truncate()).extend(p.z))
    });
    grind_teeth(m, from, f);
    ring(m, s, on(c, z + 0.0030), bore, rim + 0.0004, width - 0.0060, 0.0006, 40);
    if rim - bore > 0.0050 {
        ring(m, s.with(GROUND), on(c, z + 0.0004), bore, bore + 0.0040, width - 0.0008, 0.0005, 40);
    }
}

/// Ball bearing that stands still round a shaft of radius `r`; `z` is its tail-side face.
fn bearing(m: &mut MeshBuffer, c: Vec2, z: f32, r: f32, outer: f32) {
    let s = Surf::new(GROUND, PartId::EngineInternalStatic);
    let (w, f) = (0.0100, on(c, z));
    let third = (outer - r) / 3.0;
    ring(m, s, f, outer - third, outer, w, 0.0007, 32);
    ring(m, s, f, r + 0.0003, r + third, w, 0.0007, 32);
    for i in 0..10 {
        let e = Vec2::from_angle(i as f32 / 10.0 * TAU) * (r + 1.5 * third);
        sphere(m, s, shift(f, e.x, e.y, w * 0.5), third * 0.85, 10);
    }
}

/// Dark steel shaft with a splined end in either casing; at the tail a sleeve couples it to the differential.
fn shaft(m: &mut MeshBuffer) {
    let s = Surf::new(M::SteelDark, PartId::RearShaft);
    let [front, tail] = REAR_SHAFT_Z;
    let p = [
        (v2(0.0, tail), 0.0), (v2(0.0118, tail), 0.0010), (v2(0.0118, -1.1360), 0.0), (v2(0.0128, -1.1350), 0.0005), (v2(0.0128, -1.1180), 0.0), (v2(0.0148, -1.1150), 0.001), (v2(0.0148, -0.8800), 0.0), (v2(0.0162, -0.8780), 0.001), (v2(0.0162, -0.8620), 0.001), (v2(0.0148, -0.8600), 0.0),
        (v2(0.0148, -0.6000), 0.001), (v2(0.0140, -0.5980), 0.001), (v2(0.0140, -0.5340), 0.001), (v2(0.0118, -0.5320), 0.0005), (v2(0.0118, front), 0.0010), (v2(0.0, front), 0.0),
    ];
    lathe(m, s, on(SHAFT, 0.0), &fillet(&p, 2, false), density::round(40));
    // Sleeve with a rolled bead at each end.
    let sleeve = [
        (v2(0.0140, -1.1165), 0.0), (v2(0.0196, -1.1165), 0.0010), (v2(0.0196, -1.1100), 0.0006), (v2(0.0186, -1.1090), 0.0006), (v2(0.0186, -1.0420), 0.0006), (v2(0.0196, -1.0410), 0.0006), (v2(0.0196, -1.0350), 0.0010), (v2(0.0140, -1.0340), 0.0),
    ];
    lathe(m, s.with(M::HardwareBlackOxide), on(SHAFT, 0.0), &fillet(&sleeve, 2, false), density::round(40));
    ring(m, s.with(M::AnodizedGold), on(SHAFT, -0.7350), 0.0146, 0.0150, 0.0160, 0.0001, 40);
}

/// Wheels between gearbox output and shaft, side by side.
fn side_wheels(m: &mut MeshBuffer) {
    let n = SIDE_TEETH;
    let module = 2.0 * OUT.distance(IDLER) / (2 * n) as f32;
    let turn = |t: f32| super::gearbox::mesh_turn(t, n as u32, SHAFT - OUT, n as u32);
    let (first, second) = (0.0, turn(0.0));
    wheel(m, PartId::GearOutputShaft, OUT, SIDE_Z, SIDE_W, n, module, first, HELIX, 0.0160);
    wheel(m, PartId::RearStepIdler, IDLER, SIDE_Z, SIDE_W, n, module, second, -HELIX, 0.0152);
    wheel(m, PartId::RearShaftGears, SHAFT, SIDE_Z, SIDE_W, n, module, turn(second), HELIX, 0.0116);
    // The middle one runs on a pin between the walls.
    let still = Surf::new(M::SteelDark, PartId::EngineInternalStatic);
    pin(m, still, on(IDLER, -0.5329), 0.0090, 0.0207, 0.0006, 28);
    ring(m, Surf::new(M::AnodizedGold, PartId::RearStepIdler), on(IDLER, SIDE_Z + 0.0006), 0.0093, 0.0153, SIDE_W - 0.0012, 0.0005, ROUND);
    bearing(m, SHAFT, -0.5475, 0.0140, 0.0206);
}

/// The step at the shaft's tail end, and the pinion shaft beside it.
fn step(m: &mut MeshBuffer) {
    let [a, b] = STEP_TEETH;
    let module = 2.0 * SHAFT.distance(PINION) / (a + b) as f32;
    wheel(m, PartId::RearShaftGears, SHAFT, STEP_Z, STEP_W, a, module, 0.0, HELIX, 0.0116);
    let turn = super::gearbox::mesh_turn(0.0, a as u32, PINION - SHAFT, b as u32);
    wheel(m, PartId::RearPinion, PINION, STEP_Z, STEP_W, b, module, turn, -HELIX * a as f32 / b as f32, 0.0123);
    let s = Surf::new(GROUND, PartId::RearPinion);
    let [n, crown] = CROWN_TEETH;
    let r = CROWN_R * n as f32 / crown as f32;
    let heel = REAR_FINAL_DRIVE.z + CROWN_R;
    let p = [
        (v2(0.0, heel - 0.0050), 0.0), (v2(0.0125, heel - 0.0050), 0.0006), (v2(0.0125, -1.1345), 0.0008), (v2(0.0, -1.1345), 0.0),
    ];
    lathe(m, s, on(PINION, 0.0), &fillet(&p, 2, false), ROUND);
    bevel(m, s.with(M::SteelDark), apex(), Vec3::Z, Vec3::X, n, r, CROWN_R, CROWN_FACE, true);
    bearing(m, PINION, heel + 0.0170, 0.0125, 0.0240);
    bearing(m, PINION, STEP_Z + STEP_W + 0.0020, 0.0125, 0.0240);
    bearing(m, SHAFT, STEP_Z + STEP_W + 0.0140, 0.0128, 0.0250);
}

/// Where the axes of pinion and crown wheel meet.
fn apex() -> Vec3 {
    PINION.extend(REAR_FINAL_DRIVE.z)
}

/// Frame in the plane of the drop gears: local X up, local Y forward, local Z to the car's left.
fn across(p: Vec3, x: f32) -> Mat4 {
    Mat4::from_cols(Vec3::Y.extend(0.0), Vec3::Z.extend(0.0), Vec3::X.extend(0.0), p.with_x(x).extend(1.0))
}

/// Crown wheel under the crank with the differential, side shafts, and in each flank a pair of gears up to the output.
fn final_drive(m: &mut MeshBuffer) {
    let (low, high) = (REAR_FINAL_DRIVE, REAR.halfshaft_inboard);
    let s = Surf::new(BODY, PartId::RearFinalDrive);
    let [pinion, crown] = CROWN_TEETH;
    // On the left of the pinion: that way round the wheels turn forward.
    bevel(m, s, apex(), Vec3::X, Vec3::Z, crown, CROWN_R, CROWN_R * pinion as f32 / crown as f32, CROWN_FACE, false);
    let half = |x: f32, r: f32, b: f32| (v2(r, x), b);
    let carrier = [
        half(-0.0480, 0.0, 0.0), half(-0.0480, 0.0125, 0.001), half(-0.0410, 0.0125, 0.001), half(-0.0404, 0.0240, 0.001), half(-0.0330, 0.0240, 0.002), half(-0.0300, 0.0215, 0.003), half(0.0060, 0.0215, 0.004), half(0.0075, 0.0125, 0.002), half(0.0140, 0.0125, 0.001), half(0.0140, 0.0, 0.0),
    ];
    lathe(m, s.with(M::AluminumMachined), across(low, 0.0), &fillet(&carrier, 2, false), ROUND);

    let teeth = DROP_TEETH.map(|n| n as u32);
    let (from, to) = (v2(low.y, low.z), v2(high.y, high.z));
    let md = 2.0 * from.distance(to) / (teeth[0] + teeth[1]) as f32;
    let turn = super::gearbox::mesh_turn(0.0, teeth[0], to - from, teeth[1]);
    for (i, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let gear = |m: &mut MeshBuffer, part: PartId, p: Vec3, n: u32, turn: f32| {
            let s = Surf::new(BODY, part);
            let r = n as f32 * md * 0.5;
            let f = across(p, DROP_X * side - DROP_W);
            let from = m.vertices.len();
            extrude(m, s, f * Mat4::from_rotation_z(turn), &toothed(n as usize, r - 1.22 * md, r + 0.92 * md, 0.285, 0.095), &[circle(Vec2::ZERO, r - 3.2 * md, 40)], 2.0 * DROP_W, 0.0004);
            grind_teeth(m, from, f);
            let web = r - 3.2 * md + 0.0004;
            let holes: Vec<Vec<Vec2>> = (0..6).map(|k| circle(Vec2::from_angle(k as f32 / 6.0 * TAU) * (web + 0.014) * 0.5, (web - 0.014) * 0.30, 16)).collect();
            extrude(m, s, shift(f, 0.0, 0.0, 0.0015), &circle(Vec2::ZERO, web, 40), &holes, 2.0 * DROP_W - 0.0030, 0.0004);
        };
        let shaft = PartId::RearFinalDrive.nth(1 + i);
        gear(m, shaft, low, teeth[0], 0.0);
        // The side shaft starts at the carrier, which reaches further out on the right.
        let start = if side > 0.0 { 0.0146 } else { 0.0486 };
        let f = frame(low.with_x(start * side), Vec3::X * side, Vec3::Y);
        pin(m, Surf::new(M::SteelDark, shaft), f, 0.0095, DROP_X + DROP_W + 0.0006 - start, 0.0008, 32);

        let axle = PartId::RearFinalDrive.nth(3 + i);
        gear(m, axle, high, teeth[1], turn);
        let f = frame(high.with_x((DROP_X - DROP_W - 0.0006) * side), Vec3::X * side, Vec3::Y);
        pin(m, Surf::new(M::SteelDark, axle), f, 0.0140, high.x - 0.0024 - (DROP_X - DROP_W - 0.0006), 0.0008, 32);
    }
}

/// Casing between bell and gearbox: round the gearbox's tail and, on the right, round the three wheels.
fn side_case(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PartId::GearboxCasing);
    let centre = Vec2::from(INPUT_SHAFT) - Vec2::Y * 0.0400;
    let body = super::gearbox::section(0.0);
    let row = |z: f32, g: f32| {
        let mut c: Vec<(Vec2, f32)> = body.iter().map(|&(x, y)| (v2(x, y), 0.0005 + g)).collect();
        c.push((SHAFT, 0.0335 + g));
        // Never closer to the flat floor than the gearbox itself.
        (z, outline(centre, &c).into_iter().map(|p| v2(p.x, p.y.max(super::gearbox::LOW - 0.0006))).collect::<Vec<_>>())
    };
    let (tail, front) = (-0.5336, -0.5090);
    let rows = [row(tail, 0.0040), row(tail + 0.0008, 0.0050), row(-0.5290, 0.0050), row(-0.5270, 0.0), row(-0.5175, 0.0), row(-0.5155, 0.0045), row(front - 0.0008, 0.0045), row(front, 0.0036)];
    skin(m, s, Mat4::IDENTITY, &rows);
    // Front wall round the gearbox's own casing, with the cap over the shaft's bearing.
    let mouth: Vec<Vec2> = offset(&body.iter().map(|&(x, y)| v2(x, y)).collect::<Vec<_>>(), -0.0040);
    extrude(m, s, on(Vec2::ZERO, front - 0.0026), &rows[7].1, &[mouth, circle(SHAFT, 0.0135, 28)], 0.0026, 0.0);
    let cap = [(v2(0.0225, 0.0), 0.0), (v2(0.0215, 0.0050), 0.002), (v2(0.0160, 0.0090), 0.003), (v2(0.0, 0.0100), 0.0)];
    lathe(m, s, on(SHAFT, front - 0.0002), &fillet(&cap, 3, false), ROUND);
    for deg in [150.0f32, 185.0, 222.0, 262.0, 300.0] {
        let c = SHAFT + Vec2::from_angle(deg.to_radians()) * 0.0290;
        if c.y > super::gearbox::LOW + 0.0080 {
            hex_bolt(m, s.with(M::HardwareZinc), on(c, front - 0.0002), 0.0066, true);
        }
    }
    // Ribs from the flange to the bell.
    for deg in [140.0f32, 180.0, 216.0, 252.0] {
        let e = Vec2::from_angle(deg.to_radians());
        let p = SHAFT + e * 0.0374;
        sweep(m, s, &[p.extend(-0.5290), p.extend(-0.5160)], &rect(0.0045, 0.0060, 0.0008), e.extend(0.0));
    }
}

/// Neck of the differential's case round the shaft and the step, running into the right flank.
fn snout(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PartId::EngineCasing);
    let centre = SHAFT.lerp(PINION, 0.4);
    let row = |z: f32, a: f32, b: f32| (z, outline(centre, &[(SHAFT, a), (PINION, b)]));
    let rows = [
        row(-1.2280, 0.0150, 0.0290), row(-1.2050, 0.0245, 0.0360), row(-1.1780, 0.0330, 0.0395), row(-1.1500, 0.0345, 0.0395), row(-1.1330, 0.0345, 0.0395), row(-1.1310, 0.0320, 0.0370), row(SNOUT_Z + 0.0008, 0.0290, 0.0340), row(SNOUT_Z, 0.0280, 0.0330),
    ];
    skin(m, s, Mat4::IDENTITY, &rows);
    extrude(m, s, on(Vec2::ZERO, SNOUT_Z - 0.0026), &rows[7].1, &[circle(SHAFT, 0.0152, 32)], 0.0026, 0.0);
    // Collar with the seal; the shaft's sleeve ends before it.
    let collar = [(v2(0.0152, 0.0), 0.0), (v2(0.0250, 0.0), 0.002), (v2(0.0235, 0.0026), 0.001), (v2(0.0152, 0.0026), 0.0)];
    lathe(m, s.with(M::RubberSeal), on(SHAFT, SNOUT_Z - 0.0002), &fillet(&collar, 2, false), ROUND);
    // Ribs along the neck.
    for deg in [150.0f32, 185.0, 220.0, 255.0] {
        let e = Vec2::from_angle(deg.to_radians());
        let p = |r: f32, z: f32| (SHAFT + e * r).extend(z);
        sweep(m, s, &[p(0.0300, -1.1290), p(0.0350, -1.1380), p(0.0350, -1.1700), p(0.0270, -1.2000)], &rect(0.0045, 0.0060, 0.0010), e.extend(0.0));
    }
}

/// The case under the sump from flank to flank: a trough round the crown wheel, open above and, inside the sump, in front,
/// where the pinion comes in.
fn bridge(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PartId::EngineCasing);
    let c = REAR_FINAL_DRIVE;
    // Local X to the front of the car, Y up, Z to its right.
    let at = |x: f32| Mat4::from_cols(Vec3::Z.extend(0.0), Vec3::Y.extend(0.0), Vec3::NEG_X.extend(0.0), c.with_x(x).extend(1.0));
    let arc = |r: f32, i: usize| Vec2::from_angle((195.0 + 113.0 * i as f32 / 28.0).to_radians()) * r;
    let section = |out: f32, inner: f32| -> Vec<Vec2> { (0..=28).map(|i| arc(out, i)).chain((0..=28).rev().map(|i| arc(inner, i))).collect() };
    extrude(m, s, at(0.1000), &section(0.0480, 0.0420), &[], 0.2000, 0.0010);
    for x in [0.0860, 0.0430, 0.0, -0.0430, -0.0860] {
        extrude(m, s, at(x + 0.0025), &section(0.0508, 0.0470), &[], 0.0050, 0.0012);
    }
    let plug = axis(c + v(0.0215, -0.0476, 0.0), -Vec3::Y);
    pin(m, s, shift(plug, 0.0, 0.0, -0.0020), 0.0110, 0.0036, 0.0008, 28);
    socket_bolt(m, s.with(M::HardwareZinc), shift(plug, 0.0, 0.0, 0.0010), 0.0052);
}

/// One flank of the case, after photographs of the loose part: a round casting about the output, a scalloped cover with eight
/// bolts on its face, two eyes on webs, an oil plug and a type plate. Between the flanks the case runs under the sump.
fn flank(m: &mut MeshBuffer, side: f32) {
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
        let q = drum + Vec2::from_angle(if side > 0.0 { a } else { PI - a }) * 0.0965;
        let turn = Mat4::from_rotation_z(if side > 0.0 { a } else { PI - a });
        bevel_box(m, s, at(q, face - 0.0050) * turn, Vec3::new(0.0130, 0.0026, 0.0136), 0.0010);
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
    for (z, y, foot) in [(-1.1550, 0.3700, local(-1.1820, 0.3510)), (-1.3460, 0.3700, local(-1.3180, 0.3510))] {
        let eye = local(z, y);
        extrude(m, s, shift(f, 0.0, 0.0, wide + 0.0010), &hull(&[(eye, 0.0105), (foot, 0.0120)], 40), &[], 0.0090, 0.0020);
        crate::hardware::pin(m, s, at(eye, wide), 0.0130, 0.0160, 0.0016, density::round(32));
        hex_bolt(m, zinc, at(eye, wide + 0.0160), 0.0084, true);
    }
    // Oil plug on its boss, and the plate riveted to the back of the left case.
    let plug = local(-1.3180, 0.2230);
    crate::hardware::pin(m, s, at(plug, face - 0.0010), 0.0150, 0.0040, 0.0012, density::round(36));
    socket_bolt(m, zinc, at(plug, face + 0.0030), 0.0074);
    if side > 0.0 {
        let back = frame(Vec3::new(0.1256, 0.2840, high.z - 0.1038), -Vec3::Z, Vec3::Y);
        extrude(m, s.with(M::AluminumMachined), back, &rect(0.0080, 0.0400, 0.0008), &[], 0.0008, 0.0002);
        for [x, y] in [[0.0, 0.0178], [0.0, -0.0178]] {
            pin(m, zinc, shift(back, x, y, 0.0006), 0.0013, 0.0010, 0.0003, 10);
        }
        // Boss in front of the case that drives the coolant pump's long shaft.
        let c = svj_core::hardpoints::COOLANT_PUMP;
        let end = svj_core::hardpoints::COOLANT_PUMP_Z[1];
        let boss = on(Vec2::from(c), end - 0.0430);
        let shape = [(v2(0.0, 0.0), 0.0), (v2(0.0170, 0.0), 0.004), (v2(0.0185, 0.0160), 0.003), (v2(0.0180, 0.0430), 0.0012), (v2(0.0098, 0.0430), 0.0006), (v2(0.0098, 0.0300), 0.0), (v2(0.0, 0.0300), 0.0)];
        lathe(m, s, boss, &fillet(&shape, 3, false), 36);
        bevel_box(m, s, Mat4::from_translation(v(0.1330, c[1] - 0.0060, end - 0.0300)), v(0.0200, 0.0200, 0.0300), 0.0030);
    }
}
