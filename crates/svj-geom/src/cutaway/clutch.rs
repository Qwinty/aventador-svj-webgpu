//! Twin-plate clutch with its release bearing, the bell housing round it, and the starter on the right. After parts diagrams
//! 141 01 and 911 01. The discs have the real 235 mm; the ring gear is about 1 cm smaller than usual, so that the open shaft
//! to the rear axle passes between it and the tub's tunnel.
use super::skin::{outline, pin, ring, skin};
use super::steel::{grind_teeth, BODY, GROUND};
use super::ROUND;
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::crank::CRANK_Y;
use svj_core::hardpoints::{v, CLUTCH_Z, INPUT_SHAFT, REAR_SHAFT};
use svj_core::{MaterialId as M, PartId};
use svj_sim::powertrain::CLUTCH_LIFT;

const AXIS: Vec2 = v2(0.0, CRANK_Y);
const SHAFT: Vec2 = Vec2::from_array(REAR_SHAFT);
/// Back face of the ring gear; heights in the clutch count from here towards the gearbox.
const BACK: f32 = CLUTCH_Z - 0.0600;
/// Teeth of ring gear and starter pinion, and their module: 150 mm from axis to axis.
const RING_TEETH: usize = 102;
const PINION_TEETH: usize = 11;
const MODULE: f32 = 2.0 * 0.1501 / (RING_TEETH + PINION_TEETH) as f32;
const RING_W: f32 = 0.0090;
/// Discs: outer radius, front faces of the two from the ring gear's back, and how thick they are.
const DISC_R: f32 = 0.1175;
const DISCS: [f32; 2] = [0.0141, 0.0239];
const DISC_W: f32 = 0.0046;
/// Bolts that hold the cover to the flywheel and carry the floating plate.
const STUD_R: f32 = 0.1215;
/// Radius of the finger tips, where the release bearing presses.
const TIP_R: f32 = 0.0360;

/// Drum of the bell: over the ring gear, and over the clutch, where the liner of the bay leaves less room above.
const BELL_R: [f32; 2] = [0.1480, 0.1345];
const BELL_Z: [f32; 2] = [-0.6155, -0.5330];
/// Highest point of its front end: the cabin's rear wall arches over it at 0.4300.
const BELL_TOP: f32 = 0.4272;

/// Axis of the starter's pinion, beside the ring gear, of its motor, and of its solenoid: that one hangs outboard and below
/// the motor (plate 911 01).
const PINION: Vec2 = v2(-0.1300, 0.2250);
const MOTOR: Vec2 = v2(-0.1600, 0.2580);
const SOLENOID: Vec2 = v2(-0.1977, 0.2203);

fn on(c: Vec2, z: f32) -> Mat4 {
    Mat4::from_translation(c.extend(z))
}

/// Bell housing and starter.
pub fn build(m: &mut MeshBuffer) {
    bell(m);
    starter(m);
}

pub fn internals(m: &mut MeshBuffer) {
    flywheel(m);
    discs(m);
    fingers(m);
    release(m);
    pinion(m);
}

fn flywheel(m: &mut MeshBuffer) {
    let s = Surf::new(GROUND, PartId::ClutchFlywheel);
    let f = on(AXIS, BACK);
    let r = RING_TEETH as f32 * MODULE * 0.5;
    let from = m.vertices.len();
    extrude(m, s.with(BODY), f, &toothed(RING_TEETH, r - 1.15 * MODULE, r + 0.80 * MODULE, 0.29, 0.13), &[circle(Vec2::ZERO, 0.1255, 72)], RING_W, 0.0005);
    grind_teeth(m, from, f);
    // Thin in the middle, where its bolts sit; the first disc runs on the raised ring.
    let wheel = [
        (v2(0.0, 0.0002), 0.0), (v2(0.1262, 0.0002), 0.0005), (v2(0.1262, 0.0110), 0.001), (v2(0.1200, 0.0140), 0.001), (v2(0.0700, 0.0140), 0.001), (v2(0.0640, 0.0062), 0.003), (v2(0.0, 0.0062), 0.0),
    ];
    lathe(m, s, f, &fillet(&wheel, 1, false), 64);
    for i in 0..10 {
        let e = Vec2::from_angle(i as f32 / 10.0 * TAU) * 0.0365;
        pin(m, s.with(M::HardwareBlackOxide), shift(f, e.x, e.y, 0.0060), 0.0048, 0.0055, 0.0006, 12);
    }
    // Steel plate between the two discs, with an ear on every second bolt.
    let ears: Vec<Vec2> = (0..6).map(|i| Vec2::from_angle(i as f32 / 6.0 * TAU) * STUD_R).collect();
    let plate = shift(f, 0.0, 0.0, DISCS[1] - 0.0048);
    ring(m, s, plate, 0.0720, 0.1181, 0.0046, 0.0005, 64);
    for e in &ears {
        ring(m, s, shift(plate, e.x, e.y, 0.0), 0.0030, 0.0060, 0.0046, 0.0004, 14);
    }
    // The pressure plate stands lifted off the discs; it slides on the same bolts.
    let plate = Surf::new(M::SteelDark, PartId::ClutchPlate);
    let back = DISCS[1] + DISC_W + 0.0001 + CLUTCH_LIFT;
    ring(m, plate, shift(f, 0.0, 0.0, back), 0.0720, 0.1181, 0.0085, 0.0008, 64);
    ring(m, plate, shift(f, 0.0, 0.0, back + 0.0084), 0.0985, 0.1025, 0.0028, 0.0008, 64);
    // Cooling ribs on its back.
    for i in 0..18 {
        let a = (i as f32 + 0.5) / 18.0 * TAU;
        bevel_box(m, plate, shift(f, 0.0, 0.0, back + 0.0092) * Mat4::from_rotation_z(a) * Mat4::from_translation(v(0.1100, 0.0, 0.0)), v(0.0120, 0.0030, 0.0022), 0.0005);
    }
    // Pressed cover: a ring over the studs, stepped up round the fingers.
    let alu = s.with(M::AluminumMachined);
    let cover = [
        (v2(0.0930, 0.0520), 0.0), (v2(0.1060, 0.0500), 0.002), (v2(0.1130, 0.0440), 0.002), (v2(0.1255, 0.0440), 0.0008), (v2(0.1255, 0.0480), 0.0010), (v2(0.1165, 0.0485), 0.002), (v2(0.1085, 0.0560), 0.003), (v2(0.0930, 0.0570), 0.001), (v2(0.0930, 0.0520), 0.0),
    ];
    lathe(m, alu, f, &fillet(&cover, 1, false), 64);
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU;
        let e = Vec2::from_angle(a) * STUD_R;
        pin(m, alu, shift(f, e.x, e.y, 0.0100), 0.0030, 0.0400, 0.0006, 12);
        hex_bolt(m, s.with(M::HardwareZinc), shift(f, e.x, e.y, 0.0480), 0.0054, false);
        // Leaf springs that lift the plate, tangential between two studs.
        if i % 4 == 1 {
            let (p, q) = (Vec2::from_angle(a + 0.02) * 0.1200, Vec2::from_angle(a + 0.42) * 0.1200);
            sweep(m, s, &[f.transform_point3(p.extend(0.0428)), f.transform_point3(q.extend(0.0428))], &rect(0.0060, 0.0010, 0.0003), Vec3::Z);
        }
    }
}

/// The two carbon discs with their splined hub: they turn with the gearbox input.
fn discs(m: &mut MeshBuffer) {
    let s = Surf::new(BODY, PartId::ClutchDiscs);
    let f = on(Vec2::from(INPUT_SHAFT), BACK);
    for (k, z) in DISCS.into_iter().enumerate() {
        ring(m, s.with(M::CarbonForged), shift(f, 0.0, 0.0, z), 0.0730, DISC_R, DISC_W, 0.0005, 64);
        // Spider with a window for each damper spring, riveted to the friction ring.
        let at = |i: usize, r: f32| Vec2::from_angle((i as f32 + 0.5 * k as f32) / 6.0 * TAU) * r;
        let windows: Vec<Vec<Vec2>> = (0..6).map(|i| circle(at(i, 0.0470), 0.0085, 16)).chain([circle(Vec2::ZERO, 0.0195, 32)]).collect();
        extrude(m, s, shift(f, 0.0, 0.0, z + 0.0014), &circle(Vec2::ZERO, 0.0800, 56), &windows, DISC_W - 0.0028, 0.0003);
        for i in 0..6 {
            let c = at(i, 0.0470);
            let along = c.perp().normalize() * 0.0074;
            let middle = f.transform_point3((c - along).extend(z + DISC_W * 0.5));
            pin(m, s.with(GROUND), axis(middle, along.extend(0.0)), 0.0021, along.length() * 2.0, 0.0006, 12);
        }
        ring(m, s.with(M::SteelDark), shift(f, 0.0, 0.0, z), 0.0129, 0.0200, DISC_W, 0.0004, ROUND);
    }
}

/// Diaphragm spring: a belt under the cover and eighteen fingers towards the middle. At rest the bearing holds them down.
fn fingers(m: &mut MeshBuffer) {
    let s = Surf::new(BODY, PartId::ClutchFingers);
    let f = on(AXIS, BACK);
    let slots = toothed(18, TIP_R, 0.0760, 0.19, 0.095);
    let cone = |p: Vec3| {
        let r = p.truncate().length();
        f.transform_point3(p + Vec3::Z * (0.0432 + 0.0040 * (r - TIP_R) / (0.0895 - TIP_R)))
    };
    extrude_warped(m, s, &circle(Vec2::ZERO, 0.0895, 72), &[slots], 0.0024, 0.0003, 1, cone);
}

/// Release bearing round the input shaft: ring, bearing and piston slide out of the cylinder, which is bolted to the gearbox.
fn release(m: &mut MeshBuffer) {
    let s = Surf::new(GROUND, PartId::ClutchRelease);
    let f = on(Vec2::from(INPUT_SHAFT), BACK);
    let nose = [
        (v2(0.0352, 0.0530), 0.0), (v2(0.0368, 0.0470), 0.001), (v2(0.0395, 0.0459), 0.0010), (v2(0.0425, 0.0470), 0.001), (v2(0.0440, 0.0530), 0.0010), (v2(0.0440, 0.0590), 0.001), (v2(0.0300, 0.0600), 0.001), (v2(0.0300, 0.0530), 0.0005), (v2(0.0352, 0.0530), 0.0),
    ];
    lathe(m, s, f, &fillet(&nose, 2, false), ROUND);
    ring(m, s.with(M::RubberSeal), shift(f, 0.0, 0.0, 0.0540), 0.0438, 0.0444, 0.0020, 0.0002, ROUND);
    ring(m, s.with(M::AluminumMachined), shift(f, 0.0, 0.0, 0.0598), 0.0240, 0.0326, 0.0190, 0.0006, ROUND);
    // The cylinder and the tube the piston runs on stand still.
    let still = Surf::new(M::AluminumMachined, PartId::EngineInternalStatic);
    ring(m, still, shift(f, 0.0, 0.0, 0.0672), 0.0333, 0.0420, 0.0198, 0.0010, ROUND);
    ring(m, still, shift(f, 0.0, 0.0, 0.0490), 0.0172, 0.0230, 0.0378, 0.0006, ROUND);
    for i in 0..3 {
        let e = Vec2::from_angle(PI * 0.5 + i as f32 / 3.0 * TAU) * 0.0465;
        ring(m, still, shift(f, e.x, e.y, 0.0800), 0.0028, 0.0070, 0.0060, 0.0006, 16);
        socket_bolt(m, still.with(M::HardwareBlackOxide), shift(f, e.x, e.y, 0.0800) * Mat4::from_rotation_x(PI), 0.0034);
    }
    // Pressure line up to the wall of the bell.
    let at = |x: f32, y: f32, z: f32| f.transform_point3(v(x, y, z));
    tube(m, still.with(M::SteelPolished), &bend(&[at(0.0260, 0.0310, 0.0760), at(0.0400, 0.0480, 0.0760), at(0.0460, 0.0600, 0.0760)], 0.0060, 5), 0.0028, 12);
}

/// Bell housing: a drum with bulges for the shaft to the rear axle and for the starter's pinion, a wall towards the gearbox
/// and one towards the engine.
fn bell(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PartId::GearboxCasing);
    let zinc = s.with(M::HardwareZinc);
    let row = |z: f32, drum: f32, shaft: f32, pinion: Option<f32>| -> (f32, Vec<Vec2>) {
        let mut c = vec![(AXIS, drum), (SHAFT, shaft)];
        c.extend(pinion.map(|r| (PINION, r)));
        let top = if z > -0.5590 { BELL_TOP } else { 1.0 };
        (z, outline(AXIS, &c).into_iter().map(|p| v2(p.x, p.y.min(top))).collect())
    };
    let [wide, slim] = BELL_R;
    let [tail, front] = BELL_Z;
    let rows = [
        row(tail, wide - 0.0012, 0.0248, Some(0.0206)), row(tail + 0.0012, wide, 0.0260, Some(0.0218)), row(-0.5925, wide, 0.0260, Some(0.0218)), row(-0.5900, wide - 0.0020, 0.0255, Some(0.0200)),
        row(-0.5866, slim + 0.0015, 0.0250, None), row(-0.5845, slim, 0.0250, None), row(-0.5605, slim, 0.0250, None), row(-0.5585, slim, 0.0220, None), row(front - 0.0040, slim, 0.0220, None), row(front - 0.0010, slim - 0.0025, 0.0212, None), row(front, slim - 0.0060, 0.0195, None),
    ];
    skin(m, s, Mat4::IDENTITY, &rows);
    extrude(m, s, on(Vec2::ZERO, tail), &rows[0].1, &[circle(AXIS, 0.0780, 64), circle(SHAFT, 0.0172, 32), circle(PINION, 0.0186, 32)], 0.0030, 0.0);
    extrude(m, s, on(Vec2::ZERO, front - 0.0024), &rows[10].1, &[circle(AXIS, 0.0550, 56), circle(SHAFT, 0.0165, 32)], 0.0024, 0.0);
    // Ribs along the drum. None on top, where the liner's edge is close, and none on the shaft's bulge.
    for deg in [-52.0f32, -38.0, -24.0, -10.0, 4.0, 18.0, 32.0, 46.0, 134.0, 148.0, 162.0, 176.0, -76.0, -92.0] {
        let e = Vec2::from_angle(deg.to_radians());
        let p = |r: f32, z: f32| (AXIS + e * r).extend(z);
        sweep(m, s, &[p(slim + 0.0070, -0.5880), p(slim + 0.0005, -0.5760), p(slim + 0.0005, front - 0.0050)], &rect(0.0045, 0.0070, 0.0012), e.extend(0.0));
    }
    // Lugs with the bolts into the block.
    for deg in [24.0f32, 44.0, 64.0, 116.0, 136.0, 156.0, -28.0, -60.0, -92.0] {
        let c = AXIS + Vec2::from_angle(deg.to_radians()) * 0.1540;
        pin(m, s, on(c, tail + 0.0002), 0.0095, 0.0205, 0.0014, 20);
        hex_bolt(m, zinc, on(c, tail + 0.0206), 0.0084, true);
    }
    // Snout with the seal where the shaft leaves it.
    let snout = [(v2(0.0158, 0.0), 0.0), (v2(0.0184, 0.0), 0.0008), (v2(0.0184, -0.0130), 0.0008), (v2(0.0158, -0.0130), 0.0)];
    let snout: Vec<_> = snout.into_iter().rev().collect();
    lathe(m, s, on(SHAFT, tail + 0.0004), &fillet(&snout, 2, false), ROUND);
    ring(m, s.with(M::RubberSeal), on(SHAFT, tail - 0.0132), 0.0153, 0.0176, 0.0020, 0.0004, ROUND);
}

/// The pinion waits behind the ring gear; only while the engine is cranked would it move 13 mm forward into the teeth.
fn pinion(m: &mut MeshBuffer) {
    let s = Surf::new(BODY, PartId::EngineInternalStatic);
    let r = PINION_TEETH as f32 * MODULE * 0.5;
    let f = on(PINION, -0.6170) * Mat4::from_rotation_z(0.14);
    let from = m.vertices.len();
    extrude(m, s, f, &toothed(PINION_TEETH, r - 1.15 * MODULE, r + 0.80 * MODULE, 0.29, 0.13), &[circle(Vec2::ZERO, 0.0055, 20)], 0.0130, 0.0008);
    grind_teeth(m, from, f);
    pin(m, s.with(GROUND), on(PINION, -0.6232), 0.0060, 0.0210, 0.0008, 20);
    pin(m, s, on(PINION, -0.6237), 0.0125, 0.0070, 0.0008, 28);
}

/// Starter: nose casting with two ears bolted to the bell, motor behind it, solenoid outboard and below.
fn starter(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PartId::EngineExternal);
    let (zinc, black) = (s.with(M::HardwareZinc), s.with(M::HardwareBlackOxide));
    let flange = -0.6165;
    let back = |c: Vec2, z: f32| on(c, z) * Mat4::from_rotation_y(PI);
    // Nose: the foot on the bell, then the case of the reduction gear between pinion and motor.
    let ears = [v2(-0.1155, 0.2470), v2(-0.1370, 0.2960)];
    extrude(m, s, on(Vec2::ZERO, flange - 0.0085), &hull(&[(ears[0], 0.0085), (ears[1], 0.0085), (PINION, 0.0190)], 32), &[circle(PINION, 0.0174, 32)], 0.0085, 0.0004);
    extrude(m, s, on(Vec2::ZERO, flange - 0.0270), &hull(&[(PINION, 0.0165), (MOTOR, 0.0345)], 44), &[], 0.0195, 0.0035);
    for e in ears {
        hex_bolt(m, zinc, back(e, flange - 0.0085), 0.0100, true);
    }
    let motor = [
        (v2(0.0, 0.0), 0.0), (v2(0.0365, 0.0), 0.001), (v2(0.0365, 0.0050), 0.001), (v2(0.0352, 0.0062), 0.0005), (v2(0.0352, 0.1010), 0.0005), (v2(0.0365, 0.1022), 0.001), (v2(0.0365, 0.1220), 0.004), (v2(0.0300, 0.1280), 0.002), (v2(0.0145, 0.1280), 0.001), (v2(0.0135, 0.1330), 0.002), (v2(0.0, 0.1330), 0.0),
    ];
    let f = back(MOTOR, flange - 0.0265);
    lathe(m, s.with(M::SteelDark), f, &fillet(&motor, 2, false), density::round(56));
    ring(m, s, shift(f, 0.0, 0.0, 0.1012), 0.0340, 0.0370, 0.0180, 0.0008, density::round(56));
    // Through bolts from end cover to nose.
    for a in [0.9f32, 0.9 + PI] {
        let e = Vec2::from_angle(a) * 0.0250;
        hex_bolt(m, zinc, shift(f, e.x, e.y, 0.1278), 0.0070, false);
    }
    bevel_box(m, s.with(M::PlaqueSilver), on(MOTOR + v2(-0.0350, 0.0), flange - 0.0800), v(0.0012, 0.0180, 0.0460), 0.0003);
    // Solenoid with its cap, the two studs and the strap to the motor.
    // Its own Y points at the motor.
    let up = MOTOR - SOLENOID;
    let g = back(SOLENOID, flange - 0.0180) * Mat4::from_rotation_z(up.x.atan2(up.y));
    extrude(m, s, on(Vec2::ZERO, flange - 0.0264), &hull(&[(SOLENOID, 0.0175), (MOTOR - up.normalize() * 0.0200, 0.0170)], 32), &[], 0.0110, 0.0020);
    pin(m, s.with(M::SteelDark), g, 0.0165, 0.0720, 0.0015, 32);
    ring(m, zinc, shift(g, 0.0, 0.0, 0.0600), 0.0160, 0.0172, 0.0090, 0.0005, 32);
    pin(m, s.with(M::SatinBlackPlastic), shift(g, 0.0, 0.0, 0.0718), 0.0155, 0.0120, 0.0020, 32);
    let studs = [v2(0.0, 0.0085), v2(0.0, -0.0085)];
    for p in studs {
        pin(m, zinc, shift(g, p.x, p.y, 0.0836), 0.0030, 0.0130, 0.0006, 14);
        hex_bolt(m, zinc, shift(g, p.x, p.y, 0.0872), 0.0050, false);
    }
    let strap = |x: f32, y: f32, z: f32| g.transform_point3(v(x, y, z));
    sweep(m, s.with(M::AnodizedGold), &bend(&[strap(0.0, 0.0050, 0.0856), strap(0.0, 0.0150, 0.0856), strap(0.0, 0.0205, 0.0856)], 0.002, 2), &rect(0.0090, 0.0016, 0.0003), Vec3::Z);
    cable(m, strap(0.0, -0.0085, 0.0860), black);
}

/// Battery cable: outboard from the solenoid's stud, up beside the motor in a loop that gives when the engine rocks, then
/// along the tub's rear wall and through it. The engine's end wears a loose boot over the end that is clipped to the tub;
/// that one counts as the tub's, so that it turns to glass together with the starter.
fn cable(m: &mut MeshBuffer, stud: Vec3, black: Surf) {
    let rubber = Surf::new(M::HoseRubber, PartId::EngineExternal);
    let (r, meet) = (0.0062, v(-0.2350, 0.3530, -0.6830));
    let way = v(-0.0200, 0.0080, 0.0165).normalize();
    // Eye on the stud with its crimped neck.
    ring(m, black.with(M::AnodizedGold), axis(stud - Vec3::Z * 0.0004, -Vec3::Z), 0.0031, 0.0072, 0.0016, 0.0003, 24);
    let neck = stud + v(-0.0120, 0.0, -0.0008);
    tube(m, black.with(M::AnodizedGold), &[stud + v(-0.0060, 0.0, -0.0012), neck], 0.0042, 14);
    let engine = spline(&[neck + Vec3::X * 0.0030, neck + v(-0.0040, 0.0002, -0.0006), v(-0.2330, 0.2235, -0.7215), v(-0.2375, 0.2420, -0.7215), v(-0.2270, 0.2800, -0.7200), v(-0.2120, 0.3180, -0.7150), v(-0.2140, 0.3420, -0.7020), meet - way * 0.0100], 5);
    tube(m, rubber, &engine, r, 14);
    let boot = frame(meet - way * 0.0160, way, Vec3::Y);
    let shape = [(v2(0.0058, 0.0), 0.0), (v2(0.0085, 0.0), 0.001), (v2(0.0100, 0.0080), 0.004), (v2(0.0165, 0.0150), 0.004), (v2(0.0165, 0.0400), 0.0010), (v2(0.0148, 0.0400), 0.0006), (v2(0.0148, 0.0160), 0.0)];
    lathe(m, rubber, boot, &fillet(&shape, 3, false), 32);
    let car = Surf::new(M::HoseRubber, PartId::MonocoqueStatic);
    let held = v(-0.3010, 0.3850, -0.6225);
    let wall = spline(&[meet + way * 0.0040, meet + way * 0.0300, v(-0.2900, 0.3720, -0.6270), held, v(-0.3100, 0.4100, -0.6190), v(-0.3150, 0.4360, -0.6120), v(-0.3165, 0.4510, -0.5950), v(-0.3165, 0.4530, -0.5760)], 5);
    tube(m, car, &wall, r, 14);
    // Clip on the wall and the grommet it leaves through.
    let clip = Surf::new(M::HardwareZinc, PartId::MonocoqueStatic);
    ring(m, clip, frame(held - v(-0.0060, 0.0140, 0.0010).normalize() * 0.0050, v(-0.0060, 0.0140, 0.0010), Vec3::Z), r - 0.0002, r + 0.0014, 0.0100, 0.0003, 24);
    bevel_box(m, clip, Mat4::from_translation(v(-0.2885, 0.3840, -0.6148)), v(0.0240, 0.0110, 0.0016), 0.0004);
    hex_bolt(m, clip, axis(v(-0.2830, 0.3840, -0.6156), -Vec3::Z), 0.0080, true);
    let grommet = [(v2(0.0060, 0.0), 0.0), (v2(0.0135, 0.0), 0.0010), (v2(0.0135, 0.0040), 0.0014), (v2(0.0085, 0.0090), 0.002), (v2(0.0060, 0.0090), 0.0)];
    lathe(m, car, axis(v(-0.3165, 0.4530, -0.5811), -Vec3::Z), &fillet(&grommet, 2, false), 28);
}
