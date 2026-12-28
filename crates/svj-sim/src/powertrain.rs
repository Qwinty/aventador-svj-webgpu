//! Everything that turns or slides because the crank does. All of it is geared from the snapshot's
//! crank and wheel angles, so the picture cannot drift away from the sound.
use crate::drives::rear_turns;
use crate::linkage::carry;
use crate::rotate_about;
use core::f32::consts::PI;
use svj_core::crank::{self, CRANK_Y, ENGINE_MID_Z};
use svj_core::gearbox::{self, RING_PLAY, ROD_TRAVEL, SWAP, SYNCHRO};
use svj_core::glam::{Mat4, Vec3};
use svj_core::{hardpoints as hp, AudioStateSnapshot, PartId};

/// Tooth counts (input shaft, output shaft) for R, 1..7. They give the factory ratios exactly, and
/// keep the gears in mesh when the crank angle wraps after two turns.
pub const GEAR_TEETH: [[u32; 2]; 8] = [[14, 41], [11, 43], [16, 39], [21, 38], [24, 35], [27, 32], [30, 29], [32, 27]];

/// The pressure plate lifts this far off the discs.
pub const CLUTCH_LIFT: f32 = 0.0015;
/// Way of the release bearing and of the fingers it presses, from open to closed, towards the gearbox.
pub const RELEASE_TRAVEL: f32 = 0.0030;

/// Valve stems lean this far from the bore axis.
pub const VALVE_ANGLE: f32 = 0.20;
/// Camshaft centres: along the bore axis from the crank, and across it.
pub const CAM_HEIGHT: f32 = 0.355;
pub const CAM_OFFSET: f32 = 0.066;

/// Unit vector across bank `b` (0 = A, left), pointing at the intake side, which is the vee.
fn towards_vee(bank: usize) -> Vec3 {
    let up = crank::bore_axis(bank * 6);
    let side = if bank == 0 { 1.0 } else { -1.0 };
    Vec3::new(-up.y * side, up.x * side, 0.0)
}

/// A point on camshaft `i` (A intake, A exhaust, B intake, B exhaust); all run parallel to Z.
pub fn cam_axis(i: usize) -> Vec3 {
    let bank = i / 2;
    let across = if i % 2 == 0 { CAM_OFFSET } else { -CAM_OFFSET };
    Vec3::new(0.0, CRANK_Y, ENGINE_MID_Z) + crank::bore_axis(bank * 6) * CAM_HEIGHT + towards_vee(bank) * across
}

/// Direction from valve head to stem tip.
pub fn valve_axis(cyl: usize, intake: bool) -> Vec3 {
    let lean = if intake { VALVE_ANGLE } else { -VALVE_ANGLE };
    crank::bore_axis(cyl) * lean.cos() + towards_vee(cyl / 6) * lean.sin()
}

fn about_z(at: [f32; 2], angle: f32) -> Mat4 {
    rotate_about(Vec3::new(at[0], at[1], 0.0), Vec3::Z, angle)
}

/// Parts that ride on the engine mounts.
pub fn engine(s: &AudioStateSnapshot, mut set: impl FnMut(PartId, Mat4)) {
    let theta = s.crank_theta[0];
    let mounts = about_z([0.0, CRANK_Y], s.engine_roll[0]);
    for p in [
        PartId::EngineExternal,
        PartId::EngineCasing,
        PartId::EngineInternalStatic,
        PartId::GearboxCasing,
    ] {
        set(p, mounts);
    }
    let spin = mounts * about_z([0.0, CRANK_Y], theta);
    set(PartId::Crankshaft, spin);
    set(PartId::ClutchFlywheel, spin);
    // The clutch stands between crank and gearbox: its discs belong to the input shaft, its plate to the flywheel.
    let input = s.input_theta[0];
    set(PartId::GearInputShaft, mounts * about_z(hp::INPUT_SHAFT, input));
    set(PartId::ClutchDiscs, mounts * about_z(hp::INPUT_SHAFT, input));
    let press = Mat4::from_translation(Vec3::NEG_Z * (s.clutch[0].clamp(0.0, 1.0) * CLUTCH_LIFT));
    set(PartId::ClutchPlate, spin * press);
    let release = Mat4::from_translation(Vec3::Z * (s.clutch[0].clamp(0.0, 1.0) * RELEASE_TRAVEL));
    set(PartId::ClutchRelease, mounts * release);
    set(PartId::ClutchFingers, spin * release);
    for i in 0..4 {
        set(PartId::Camshaft.nth(i), mounts * rotate_about(cam_axis(i), Vec3::Z, theta * 0.5));
    }
    for cyl in 0..12 {
        let slide = crank::wrist_pin_height(cyl, theta) - crank::wrist_pin_height(cyl, 0.0);
        set(PartId::Piston.nth(cyl), mounts * Mat4::from_translation(crank::bore_axis(cyl) * slide));
        let ends = |t: f32| (crank::pin_position(cyl, t), crank::wrist_pin_position(cyl, t));
        let ((pin0, wrist0), (pin, wrist)) = (ends(0.0), ends(theta));
        set(PartId::Conrod.nth(cyl), mounts * carry(pin0, wrist0, pin, wrist));
        for (intake, part) in [(true, PartId::IntakeValves), (false, PartId::ExhaustValves)] {
            let drop = crank::valve_lift(cyl, theta, intake) - crank::valve_lift(cyl, 0.0, intake);
            set(part.nth(cyl), mounts * Mat4::from_translation(-valve_axis(cyl, intake) * drop));
        }
    }

    // Idlers never leave mesh with the input shaft; only their coupling to the output changes.
    let output = output_angle(s);
    let shaft = mounts * about_z(hp::OUTPUT_SHAFT, output);
    set(PartId::GearOutputShaft, shaft);
    for (g, [driver, driven]) in GEAR_TEETH.into_iter().enumerate() {
        // Reverse runs through a third gear, so it turns the other way.
        let direction = if g == 0 { 1.0 } else { -1.0 };
        let angle = direction * input * driver as f32 / driven as f32;
        set(PartId::GearIdler.nth(g), mounts * about_z(hp::OUTPUT_SHAFT, angle));
    }
    for (i, place) in s.shift_rods.into_iter().enumerate() {
        let along = |z: f32| Mat4::from_translation(Vec3::Z * z);
        // Rod and fork only slide; the sleeve in the fork slides with them and turns with the shaft.
        set(PartId::ShiftRod.nth(i), mounts * along(place * ROD_TRAVEL));
        set(PartId::GearSleeve.nth(i), shaft * along(place * ROD_TRAVEL));
        for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
            let pressed = (place * side / SYNCHRO).clamp(0.0, 1.0);
            set(PartId::BlockerRing.nth(2 * i + k), shaft * along(side * pressed * RING_PLAY));
        }
    }
}

/// Mean angle of the two rear side shafts at the final drive: the wheels follow a little behind, by the twist of the
/// drive shafts.
pub fn rear_axle(s: &AudioStateSnapshot) -> f32 {
    0.5 * (s.wheel_angle[2] + s.wheel_angle[3]) + s.shaft_twist[0]
}

/// The output shaft turns against the crank; geared to the rear axle.
pub fn output_angle(s: &AudioStateSnapshot) -> f32 {
    -(rear_axle(s) * rear_turns() as f32) % (2.0 * PI)
}

/// Parts fixed to the chassis.
pub fn driveline(s: &AudioStateSnapshot, mut set: impl FnMut(PartId, Mat4)) {
    let prop = about_z(hp::OUTPUT_SHAFT, output_angle(s));
    set(PartId::PropShaft, prop);
    set(PartId::HaldexClutch, prop);
    let front = 0.5 * (s.wheel_angle[0] + s.wheel_angle[1]);
    set(PartId::FrontDiffInternals, rotate_about(hp::FRONT_DIFF, Vec3::X, front));
}

/// Puts `progress` 0..1 of a shift into a snapshot, for a shift that is shown and not driven: slow motion in See inside,
/// films, checks. Angles and revs stay the caller's.
pub fn show_shift(s: &mut AudioStateSnapshot, from: i32, to: i32, progress: f32) {
    s.gear = [if progress < SWAP { from } else { to }];
    s.shift_progress = [progress];
    s.shift_rods = gearbox::rods(gearbox::rods([0.0; 4], from, 1.0), to, progress);
}
