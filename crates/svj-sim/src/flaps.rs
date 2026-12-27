//! Throttle plates and exhaust flaps: the drivetrain says how much of the bore is open, the plate turns until that much is.
use crate::linkage::carry;
use crate::rotate_about;
use svj_core::crank::CRANK_Y;
use svj_core::glam::{Mat4, Vec3};
use svj_core::hardpoints::{corner_side, EXHAUST_VALVE, EXHAUST_VALVE_WAY, THROTTLE_SPINDLE};
use svj_core::{AudioStateSnapshot, PartId};

/// Angle between a shut plate and the plane across its bore: it leans against the wall, so it cannot jam.
pub const SHUT: f32 = 0.10;

/// How far a round plate has turned out of its seat when the share `open` of the bore is free.
pub fn turn(open: f32) -> f32 {
    ((1.0 - open.clamp(0.0, 1.0)) * SHUT.cos()).acos() - SHUT
}

/// Lever of an exhaust flap: length, and its angle to the pipe's outer side when the flap is shut. It swings to the same
/// angle on the other side. The rod to the vacuum can runs in a plane this far below the pipe's middle.
pub const LEVER: f32 = 0.0220;
pub const LEVER_SHUT: f32 = 0.7354;
pub const ROD_PLANE: f32 = 0.0785;
/// The can's axis lies as far out as the lever's pin does on average; the rod ends on it.
pub const CAN_OUT: f32 = 0.0192;
pub const ROD: f32 = 0.0650;

/// Exhaust valve on the left: outwards, up along the spindle, with the gas.
pub fn valve_axes() -> [Vec3; 3] {
    let way = EXHAUST_VALVE_WAY.normalize();
    let up = (Vec3::Y - way * way.y).normalize();
    [way.cross(up), up, way]
}

/// Pin of the lever and the rod's end in the can when the flap has turned by `turned`, left side.
pub fn rod_ends(turned: f32) -> [Vec3; 2] {
    let [out, up, way] = valve_axes();
    let (sn, cs) = (LEVER_SHUT - turned).sin_cos();
    let along = LEVER * sn - (ROD * ROD - (LEVER * cs - CAN_OUT).powi(2)).sqrt();
    let plane = EXHAUST_VALVE - up * ROD_PLANE;
    [plane + (out * cs + way * sn) * LEVER, plane + out * CAN_OUT + way * along]
}

pub fn pose(s: &AudioStateSnapshot, mut set: impl FnMut(PartId, Mat4)) {
    let mounts = rotate_about(Vec3::new(0.0, CRANK_Y, 0.0), Vec3::Z, s.engine_roll[0]);
    let angle = if s.throttle_effective[0] > 0.0 { turn(s.throttle_effective[0]) } else { 0.0 };
    for (part, spindle, side) in [(PartId::ThrottlePlateA, THROTTLE_SPINDLE[0], 1.0), (PartId::ThrottlePlateB, THROTTLE_SPINDLE[1], -1.0)] {
        set(part, mounts * rotate_about(spindle, Vec3::Z, angle * side));
    }
    let angle = if s.exhaust_valve[0] > 0.0 { turn(s.exhaust_valve[0]) } else { 0.0 };
    let flap = rotate_about(EXHAUST_VALVE, valve_axes()[1], -angle);
    let ([pin, end], [now, end_now]) = (rod_ends(0.0), rod_ends(angle));
    let rod = carry(pin, end, now, end_now);
    for i in 0..2 {
        // The right side is the mirror image: mirrored there, moved, mirrored back.
        let mirror = Mat4::from_scale(Vec3::new(corner_side(i), 1.0, 1.0));
        set(PartId::ExhaustFlap.nth(i), mirror * flap * mirror);
        set(PartId::ExhaustRod.nth(i), mirror * rod * mirror);
    }
}
