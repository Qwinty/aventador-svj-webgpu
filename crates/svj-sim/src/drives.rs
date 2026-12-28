//! Secondary drives: cam followers, timing chains, belt, reverse idler, both final drives, and the
//! exhaust that rolls with the engine. Owner: worker-engine-monocoque.
//!
//! The geometry in `svj-geom` is built from the same constants, so contacts stay closed in motion.
use crate::linkage::carry;
use crate::powertrain::{cam_axis, valve_axis, output_angle, rear_axle, CAM_OFFSET, GEAR_TEETH};
use crate::rotate_about;
use core::f32::consts::{PI, TAU};
use svj_core::crank::{self, CRANK_Y};
use svj_core::glam::{Mat4, Vec2, Vec3};
use svj_core::{hardpoints as hp, AudioStateSnapshot, PartId};

const fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// Valve seat: height along the bore, offset across the bank.
pub const SEAT_H: f32 = 0.2165;
pub const SEAT_X: f32 = 0.0255;
/// Stem tip above the valve head.
pub const VALVE_TIP: f32 = 0.1000;
pub const CAM_BASE_R: f32 = 0.0170;
pub const ROLLER_R: f32 = 0.0095;
/// Follower in the stem frame (x towards the cam, z up the stem, valve shut): the shaft it pivots on
/// and the radius of the pad that pushes the stem tip.
pub const FOLLOWER_PIVOT: Vec2 = v2(0.0275, 0.0990);
pub const PAD_R: f32 = 0.0090;

/// Stem frame of a cylinder's intake or exhaust valves: seat centre, x, z.
pub fn stem_frame(cyl: usize, intake: bool) -> [Vec3; 3] {
    let cam = cam_axis(cyl / 6 * 2 + usize::from(!intake));
    let up = crank::bore_axis(cyl);
    let mid = Vec3::new(0.0, CRANK_Y, cam.z);
    let across = (cam - mid - up * (cam - mid).dot(up)) / CAM_OFFSET;
    let base = Vec3::new(0.0, CRANK_Y, crank::cylinder_z(cyl)) + up * SEAT_H + across * SEAT_X;
    let z = valve_axis(cyl, intake);
    let to = (cam - base).with_z(0.0);
    [base, (to - z * to.dot(z)).normalize(), z]
}

/// How far a follower has turned about its shaft at `lift`, in the stem frame, x towards z.
pub fn follower_angle(lift: f32) -> f32 {
    let arm = v2(-FOLLOWER_PIVOT.x, VALVE_TIP + PAD_R - FOLLOWER_PIVOT.y);
    let at = |lift: f32| PI - ((arm.y - lift) / arm.length()).asin();
    at(lift) - at(0.0)
}

/// Turn of the follower from valve shut to `lift`, in car space.
pub fn follower(cyl: usize, intake: bool, lift: f32) -> Mat4 {
    let [base, x, z] = stem_frame(cyl, intake);
    let pivot = base + x * FOLLOWER_PIVOT.x + z * FOLLOWER_PIVOT.y;
    rotate_about(pivot, z.cross(x), -follower_angle(lift))
}

/// Teeth and pitch radius of the chain wheels.
pub const CRANK_SPROCKET: (usize, f32) = (18, 0.0229);
pub const CAM_SPROCKET: (usize, f32) = (36, 0.0458);
pub const CHAIN_PITCH: f32 = TAU * CRANK_SPROCKET.1 / CRANK_SPROCKET.0 as f32;

/// Chain wheels of a bank in the order the chain visits them, counter-clockwise seen from the nose.
pub fn chain_wheels(bank: usize) -> [(Vec2, (usize, f32)); 3] {
    let cam = |i: usize| (cam_axis(bank * 2 + i).truncate(), CAM_SPROCKET);
    let crank = (v2(0.0, CRANK_Y), CRANK_SPROCKET);
    if bank == 0 { [crank, cam(1), cam(0)] } else { [crank, cam(0), cam(1)] }
}

/// Straight run from wheel `i` to the next one: where it leaves the one and meets the other.
pub fn chain_run(bank: usize, i: usize) -> [Vec2; 2] {
    let w = chain_wheels(bank);
    let ((a, (_, ra)), (b, (_, rb))) = (w[i], w[(i + 1) % 3]);
    tangent((a, ra), (b, rb))
}

/// Line that leaves a wheel turning counter-clockwise and meets the next one; a negative radius turns the other way.
fn tangent((a, ra): (Vec2, f32), (b, rb): (Vec2, f32)) -> [Vec2; 2] {
    let d = b - a;
    let sin = (ra - rb) / d.length();
    let d = d.normalize();
    let n = v2(d.y, -d.x) * (1.0 - sin * sin).sqrt() + d * sin;
    [a + n * ra, b + n * rb]
}

/// Pulleys of the belt: centre and running radius of steering pump, crank, alternator, climate compressor (plate 145 03). The
/// pump turns 7 times for 6 of the crank: its three bolts stand as before when the crank's angle starts over.
pub const PULLEYS: [(Vec2, f32); 4] = [(v2(0.0, 0.613), 0.36 / 7.0), (v2(0.0, CRANK_Y), 0.0600), (v2(-0.170, 0.530), 0.0300), (v2(0.170, 0.530), 0.0400)];

/// Smooth rollers of the belt: centre, running radius, and which way they turn: 1 with the crank (inside the belt), -1
/// against it. All three press on its back: guide on the right, guide on the left, and the tensioner on the slack side behind
/// the crank, which turns towards the compressor.
pub const ROLLERS: [(Vec2, f32, f32); 3] = [(v2(-0.0940, 0.6000), 0.0240, -1.0), (v2(0.0940, 0.6000), 0.0240, -1.0), (v2(0.1180, 0.3960), 0.0240, -1.0)];

/// Belt over the running radius of a ribbed pulley: valleys between its ribs, and its back. As much air is left on a roller.
pub const BELT: [f32; 2] = [0.0002, 0.0032];

/// What the belt runs round, in its order, counter-clockwise seen from the nose: centre, running radius, 1 inside, -1 on its back.
pub fn belt_wheels() -> [(Vec2, f32, f32); 7] {
    let [pump, crank, alternator, compressor] = PULLEYS.map(|(c, r)| (c, r, 1.0));
    [crank, ROLLERS[2], compressor, ROLLERS[1], pump, ROLLERS[0], alternator]
}

/// Radius of the belt round a wheel at height `d` over the running surface of the ribbed pulleys, negative on its back.
pub fn belt_radius((_, r, side): (Vec2, f32, f32), d: f32) -> f32 {
    if side > 0.0 { r + d } else { d - r - BELT[0] - BELT[1] }
}

/// Straight run of the belt at height `d` from wheel `i` to the next one.
pub fn belt_run(i: usize, d: f32) -> [Vec2; 2] {
    let w = belt_wheels();
    let (a, b) = (w[i], w[(i + 1) % w.len()]);
    tangent((a.0, belt_radius(a, d)), (b.0, belt_radius(b, d)))
}

/// Turns of the coolant pump for one of the crank. A guess; whole or half numbers keep the wrap of the crank's angle unseen.
pub const COOLANT_PUMP_TURNS: f32 = 1.0;

/// Third gear of reverse, between the two others, in the plane of the gearbox shafts.
pub const REVERSE_IDLER: Vec2 = v2(0.03442, 0.28035);
pub const REVERSE_IDLER_TEETH: usize = 14;

/// From the gearbox output three equal wheels carry the drive out to the open shaft on the right; the pair at its tail end is
/// the step `dims::REAR_STEP`.
pub const SIDE_TEETH: usize = 21;
pub const STEP_TEETH: [usize; 2] = [21, 26];
/// Rear axle: bevel pinion 13 → crown wheel 21 under the crank, then 22 → 39 up to the driveshafts: the factory's 2.867 (2.864
/// here, so that the whole way with the step is 39 to 11 and all wheels stand alike when the wheels' angle starts over).
pub const CROWN_TEETH: [usize; 2] = [13, 21];
pub const DROP_TEETH: [usize; 2] = [22, 39];
/// Front axle: bevel pinion and crown wheel, 3.273.
pub const FRONT_BEVEL_TEETH: [usize; 2] = [11, 36];

/// Turns of the gearbox output for one of the rear wheels.
pub fn rear_turns() -> f64 {
    [STEP_TEETH, CROWN_TEETH, DROP_TEETH].map(|[driver, driven]| driven as f64 / driver as f64).iter().product()
}

fn about_z(at: Vec2, angle: f32) -> Mat4 {
    rotate_about(at.extend(0.0), Vec3::Z, angle)
}

/// Propeller shaft line: middle of its joint at the gearbox to that at the Haldex.
pub fn prop_line() -> [Vec3; 2] {
    let reach = Vec3::Z * 0.0240;
    [Vec3::new(hp::OUTPUT_SHAFT[0], hp::OUTPUT_SHAFT[1], hp::GEARBOX_FRONT_Z) + reach, hp::HALDEX - reach]
}

pub fn pose(s: &AudioStateSnapshot, mut set: impl FnMut(PartId, Mat4)) {
    let theta = s.crank_theta[0];
    let mounts = about_z(v2(0.0, CRANK_Y), s.engine_roll[0]);

    for cyl in 0..12 {
        for (intake, part) in [(true, PartId::IntakeFollowers), (false, PartId::ExhaustFollowers)] {
            let at = |theta: f32| follower(cyl, intake, crank::valve_lift(cyl, theta, intake));
            set(part.nth(cyl), mounts * at(theta) * at(0.0).inverse());
        }
    }

    // All links look alike, so each piece of chain moves within half a pitch and starts over.
    let passed = theta * CRANK_SPROCKET.0 as f32 / TAU + 0.5;
    let link = passed - passed.floor() - 0.5;
    for bank in 0..2 {
        let wheels = chain_wheels(bank);
        for (i, (c, (teeth, _))) in wheels.into_iter().enumerate() {
            let part = PartId::TimingChain.nth(bank * 6 + i);
            set(part, mounts * about_z(c, link * TAU / teeth as f32));
            let [from, to] = chain_run(bank, i);
            let along = (to - from).normalize() * link * CHAIN_PITCH;
            set(part.nth(3), mounts * Mat4::from_translation(along.extend(0.0)));
        }
    }

    for (i, (c, r)) in PULLEYS.into_iter().enumerate() {
        set(PartId::AccessoryDrive.nth(i), mounts * about_z(c, theta * PULLEYS[1].1 / r));
    }
    // The belt is smooth outside and its ribs run lengthwise: moving, it looks the same.
    set(PartId::AccessoryDrive.nth(4), mounts);

    for (i, (c, r, way)) in ROLLERS.into_iter().enumerate() {
        set(PartId::BeltRoller.nth(i), mounts * about_z(c, way * theta * PULLEYS[1].1 / r));
    }
    set(PartId::CoolantPumpShaft, mounts * about_z(Vec2::from(hp::COOLANT_PUMP), theta * COOLANT_PUMP_TURNS));

    let driver = GEAR_TEETH[0][0] as f32;
    set(PartId::ReverseIdler, mounts * about_z(REVERSE_IDLER, -s.input_theta[0] * driver / REVERSE_IDLER_TEETH as f32));

    final_drives(s, &mounts, &mut set);

    set(PartId::ExhaustHeaders, mounts);
    // One end rolls with the engine, the other stands still.
    let mut flexible = |part: PartId, [engine, body]: [Vec3; 2]| set(part, carry(engine, body, mounts.transform_point3(engine), body));
    for i in 0..2 {
        flexible(PartId::ExhaustFlex.nth(i), hp::EXHAUST_FLEX_L.map(|p| hp::mirror(p, hp::corner_side(i))));
        flexible(PartId::CoolantHose.nth(i), hp::COOLANT_HOSES[i]);
    }
    for (i, ends) in hp::OIL_HOSES.into_iter().enumerate() {
        flexible(PartId::OilHose.nth(i), ends);
    }
}

fn final_drives(s: &AudioStateSnapshot, mounts: &Mat4, mut set: impl FnMut(PartId, Mat4)) {
    // Bevel pinions turn against the crank when the car rolls forward.
    let (rear, output) = (rear_axle(s), output_angle(s));
    let [pinion, crown] = FRONT_BEVEL_TEETH.map(|n| n as f32);
    let front = -(0.5 * (s.wheel_angle[0] + s.wheel_angle[1]) * crown / pinion) % TAU;
    let [rear_end, front_end] = prop_line();
    let held = mounts.transform_point3(rear_end);
    set(PartId::PropShaft, carry(rear_end, front_end, held, front_end) * rotate_about(rear_end, front_end - rear_end, output));
    // The clutch pack slips: its two halves follow their own axle.
    set(PartId::HaldexClutch, about_z(hp::HALDEX.truncate(), output));
    set(PartId::DriveFlangeFront, about_z(hp::HALDEX.truncate(), output));
    set(PartId::DriveFlangeRear, *mounts * about_z(Vec2::from(hp::OUTPUT_SHAFT), output));
    for i in 0..2 {
        set(PartId::FrontAxleFlange.nth(i), rotate_about(hp::FRONT.halfshaft_inboard, Vec3::X, s.wheel_angle[i]));
    }
    set(PartId::FrontInputShaft, about_z(hp::HALDEX.truncate(), front));

    // Three equal wheels in a row: the shaft turns with the gearbox output, the idler between them against it.
    let side = *mounts * about_z(Vec2::from(hp::REAR_SHAFT), output);
    set(PartId::RearShaft, side);
    set(PartId::RearShaftGears, side);
    set(PartId::RearStepIdler, *mounts * about_z(Vec2::from(hp::REAR_STEP_IDLER), -output));
    let [driver, driven] = STEP_TEETH.map(|n| n as f32);
    // From the axle, not from `output`: that starts over after every turn, and this wheel is not at a whole turn then.
    let pinion = (rear * rear_turns() as f32 * driver / driven) % TAU;
    set(PartId::RearPinion, *mounts * about_z(Vec2::from(hp::REAR_PINION), pinion));

    let drop = DROP_TEETH[1] as f32 / DROP_TEETH[0] as f32;
    let under = |angle: f32| *mounts * rotate_about(hp::REAR_FINAL_DRIVE, Vec3::X, -angle * drop);
    set(PartId::RearFinalDrive, under(rear));
    for i in 0..2 {
        let wheel = s.wheel_angle[2 + i] + s.shaft_twist[0];
        set(PartId::RearFinalDrive.nth(1 + i), under(wheel));
        let axle = *mounts * rotate_about(hp::REAR.halfshaft_inboard, Vec3::X, wheel);
        set(PartId::RearFinalDrive.nth(3 + i), axle);
        set(PartId::RearAxleFlange.nth(i), axle);
    }
}
