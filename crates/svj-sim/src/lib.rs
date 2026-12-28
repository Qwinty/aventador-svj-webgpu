//! Pose: a pure function of the shared state. Owner: worker-audio-sim.
//!
//! The floor stays at Y = 0 and the tyres stay on it, unless the studio's lift holds the car up. Wheel travel therefore moves the BODY: every
//! sprung part is carried by one body transform, and the linkage is solved so the hubs keep their
//! height. Pivots that `svj-core` does not define are public constants here; geometry builds to them.
pub mod drives;
pub mod flaps;
pub mod linkage;
pub mod powertrain;
pub mod steering;

use linkage::{rack_for, solve, telescope};
use svj_core::glam::{Mat4, Quat, Vec3};
use svj_core::hardpoints::{self as hp, Hinge};
use svj_core::{dims, lift, AudioStateSnapshot, ControlState, PartId, PART_COUNT};

pub type Pose = [Mat4; PART_COUNT];

/// The start button sinks into the console.
pub const BUTTON_TRAVEL: f32 = 0.0025;
/// Shift paddles are fixed to the column and pivot where their arm enters its shroud. Left one shown.
pub const PADDLE_DOWN: Hinge = Hinge { pivot: hp::v(0.438, 0.7343, 0.5676), axis: hp::v(0.0, 0.9563, 0.2924), angle_deg: 7.0 };
/// Floor-hinged accelerator; the top edge moves forward.
pub const THROTTLE_PEDAL: Hinge = Hinge { pivot: hp::v(0.3415, 0.215, 0.908), axis: hp::v(1.0, 0.0, 0.0), angle_deg: 7.0 };
/// The brake pedal hangs from above (parts plate 723 02): its pad moves forward by 12 mm, as far as our wall allows.
pub const BRAKE_PEDAL: Hinge = Hinge { pivot: hp::v(0.4005, 0.620, 0.975), axis: hp::v(1.0, 0.0, 0.0), angle_deg: -2.9 };
/// Largest rear-wheel steering angle.
const REAR_STEER_LIMIT: f32 = 3.0 * core::f32::consts::PI / 180.0;

/// What the body does not carry along.
const OF_THE_FLOOR: [PartId; 4] = [PartId::TestRig, PartId::LiftRing, PartId::LiftRam, PartId::LiftPad];

pub fn rest_pose() -> Pose {
    [Mat4::IDENTITY; PART_COUNT]
}

pub fn rotate_about(pivot: Vec3, axis: Vec3, radians: f32) -> Mat4 {
    Mat4::from_translation(pivot)
        * Mat4::from_quat(Quat::from_axis_angle(axis.normalize(), radians))
        * Mat4::from_translation(-pivot)
}

fn swing(h: Hinge, openness: f32) -> Mat4 {
    rotate_about(h.pivot, h.axis, h.angle_deg.to_radians() * openness)
}

/// The same hinge on the right-hand side: a rotation axis is a pseudovector, so mirroring X
/// flips its Y and Z.
fn mirrored(h: Hinge) -> Hinge {
    Hinge {
        pivot: hp::mirror(h.pivot, -1.0),
        axis: Vec3::new(h.axis.x, -h.axis.y, -h.axis.z),
        ..h
    }
}

/// Sprung mass from the four wheel travels (positive in bump) and the nose lift.
fn body_transform(travel: [f32; 4], nose_lift: f32) -> Mat4 {
    // The lift raises the splitter tip by its full amount and leaves the rear axle where it is.
    let at_axle = dims::NOSE_LIFT * nose_lift * dims::WHEELBASE / (dims::NOSE_Z - dims::REAR_AXLE_Z);
    let rise = [at_axle - travel[0], at_axle - travel[1], -travel[2], -travel[3]];
    let (front, rear) = (0.5 * (rise[0] + rise[1]), 0.5 * (rise[2] + rise[3]));
    let left = 0.5 * (rise[0] + rise[2]);
    let right = 0.5 * (rise[1] + rise[3]);
    let pitch = -((front - rear) / dims::WHEELBASE).atan();
    let roll = ((left - right) / (dims::FRONT_HUB_X + dims::REAR_HUB_X)).atan();
    Mat4::from_translation(Vec3::Y * (0.5 * (front + rear))) * Mat4::from_rotation_x(pitch) * Mat4::from_rotation_z(roll)
}

/// Lamborghini Rear-wheel Steering: against the front wheels in town, with them at speed.
fn rear_steer(front: f32, speed_kmh: f32) -> f32 {
    let t = ((speed_kmh - 60.0) / 60.0).clamp(0.0, 1.0);
    let phase = -1.0 + 2.0 * t * t * (3.0 - 2.0 * t);
    (front * 0.12 * phase).clamp(-REAR_STEER_LIMIT, REAR_STEER_LIMIT)
}

/// The rams of the studio's lift. None of it is there while the car stands on its wheels.
fn rams(l: &lift::Lift, mut set: impl FnMut(PartId, Mat4)) {
    // A part of no height would be a sheet on the floor.
    let tall = |k: f32| if k > 0.0 { Mat4::from_scale(Vec3::new(1.0, k, 1.0)) } else { Mat4::ZERO };
    set(PartId::LiftRing, tall(l.ring));
    let foot = l.pad - lift::PAD;
    set(PartId::LiftRam, tall(foot / lift::RAM));
    // It comes out of the floor before it leaves it.
    set(PartId::LiftPad, if foot > 0.0 { Mat4::from_translation(Vec3::Y * foot) } else { tall(l.pad / lift::PAD) });
}

/// Maps rest-pose car space to current car space for every part.
pub fn compute_pose(c: &ControlState, s: &AudioStateSnapshot, out: &mut Pose) {
    *out = rest_pose();
    let mut set = |p: PartId, m: Mat4| out[p.0 as usize] = m;

    let doors = [swing(hp::DOOR_L, c.door[0]), swing(mirrored(hp::DOOR_L), c.door[1])];
    set(PartId::DoorL, doors[0]);
    set(PartId::DoorR, doors[1]);
    set(PartId::EngineDeck, hp::cover_pose(c.engine_deck[0]));
    let [hood, front_link, rear_link] = hp::hood_pose(c.front_hood[0]);
    set(PartId::FrontHood, hood);
    set(PartId::HoodLinkFront, front_link);
    set(PartId::HoodLinkRear, rear_link);
    let [body, rod] = telescope(hp::HOOD_STRUT, [hp::HOOD_STRUT[0], hood.transform_point3(hp::HOOD_STRUT[1])]);
    set(PartId::HoodStrutBody, body);
    set(PartId::HoodStrutRod, rod);
    for (i, door) in doors.iter().enumerate() {
        let rest = hp::DOOR_STRUT_L.map(|p| hp::mirror(p, hp::corner_side(i)));
        let [body, rod] = telescope(rest, [rest[0], door.transform_point3(rest[1])]);
        set(PartId::DoorStrutBody.nth(i), body);
        set(PartId::DoorStrutRod.nth(i), rod);
    }
    set(PartId::AlaFrontL, swing(hp::ALA_FRONT_L, c.ala[0]));
    set(PartId::AlaFrontR, swing(mirrored(hp::ALA_FRONT_L), c.ala[1]));
    set(PartId::AlaRearL, swing(hp::ALA_REAR_L, c.ala[2]));
    set(PartId::AlaRearR, swing(mirrored(hp::ALA_REAR_L), c.ala[3]));
    set(PartId::SideIntakeL, swing(hp::SIDE_INTAKE_L, c.side_intake[0]));
    set(PartId::SideIntakeR, swing(mirrored(hp::SIDE_INTAKE_L), c.side_intake[0]));

    set(PartId::StartCover, swing(hp::START_COVER, c.start_cover[0]));
    set(PartId::StartButton, Mat4::from_translation(Vec3::NEG_Y * BUTTON_TRAVEL * c.start_button[0]));
    // Counter-clockwise for the driver, whom the axis points at.
    set(PartId::SteeringWheel, rotate_about(hp::STEERING_WHEEL, hp::STEERING_AXIS, c.steer[0] * hp::STEERING_RATIO));
    let [upper, shaft, lower, pinion] = steering::pose(c.steer[0] * hp::STEERING_RATIO);
    set(PartId::SteeringJointUpper, upper);
    set(PartId::SteeringShaft, shaft);
    set(PartId::SteeringJointLower, lower);
    set(PartId::SteeringPinion, pinion);
    set(PartId::ThrottlePedal, swing(THROTTLE_PEDAL, c.throttle[0].clamp(0.0, 1.0)));
    let brake = c.brake[0].clamp(0.0, 1.0);
    set(PartId::BrakePedal, swing(BRAKE_PEDAL, brake));
    let pull = (s.shift_progress[0].clamp(0.0, 1.0) * core::f32::consts::PI).sin();
    let (up, down) = if s.shift_cut[0] > 0.0 { (pull, 0.0) } else { (0.0, pull) };
    set(PartId::PaddleDown, swing(PADDLE_DOWN, down));
    let right_paddle = Hinge {
        pivot: Vec3::new(2.0 * hp::STEERING_WHEEL.x - PADDLE_DOWN.pivot.x, PADDLE_DOWN.pivot.y, PADDLE_DOWN.pivot.z),
        axis: -PADDLE_DOWN.axis,
        ..PADDLE_DOWN
    };
    set(PartId::PaddleUp, swing(right_paddle, up));

    powertrain::engine(s, &mut set);
    powertrain::driveline(s, &mut set);
    // After `driveline`: the prop shaft climbs to the Haldex, which `drives` accounts for.
    drives::pose(s, &mut set);
    flaps::pose(s, &mut set);

    let up = lift::at(c.lift[0].clamp(0.0, 1.0));
    rams(&up, &mut set);
    // What the pads carry neither rocks nor bows.
    let on_wheels = 1.0 - up.carried;
    let travel = s.suspension_travel.map(|t| t * on_wheels - (up.body - up.wheels));
    let body = Mat4::from_translation(Vec3::Y * up.wheels) * body_transform(travel, c.nose_lift[0].clamp(0.0, 1.0) * on_wheels);
    let racks = [rack_for(0, c.steer[0]), rack_for(1, rear_steer(c.steer[0], s.road_speed_kmh[0]))];
    set(PartId::SteeringRack, Mat4::from_translation(Vec3::X * racks[0]));
    let mounts = rotate_about(Vec3::Y * svj_core::crank::CRANK_Y, Vec3::Z, s.engine_roll[0]);
    for i in 0..4 {
        let h = hp::corner(i);
        let inboard = if i < 2 { h.halfshaft_inboard } else { mounts.transform_point3(h.halfshaft_inboard) };
        let k = solve(i, &body, racks[i / 2], up.wheels, inboard);
        set(PartId::Upright.nth(i), k.upright);
        // Both pads of a disc close in on its middle plane, until a hair's breadth is left.
        let plane = h.hub + Vec3::X * hp::corner_side(i) * hp::ROTOR_PLANE[i / 2];
        let squeeze = 1.0 - brake * hp::PAD_AIR * 0.95 / (0.5 * dims::ROTOR_THICKNESS + hp::PAD_AIR);
        set(PartId::BrakePads.nth(i), k.upright * Mat4::from_translation(plane) * Mat4::from_scale(Vec3::new(squeeze, 1.0, 1.0)) * Mat4::from_translation(-plane));
        // Rolling forward (+Z) turns the wheel about +X.
        set(PartId::WheelSpin.nth(i), k.upright * rotate_about(h.hub, Vec3::X, s.wheel_angle[i]));
        let shaft = (linkage::outer_joint(i) - h.halfshaft_inboard) * hp::corner_side(i);
        set(PartId::Halfshaft.nth(i), k.halfshaft * rotate_about(h.halfshaft_inboard, shaft, s.wheel_angle[i]));
        set(PartId::LowerWishbone.nth(i), k.lower);
        set(PartId::UpperWishbone.nth(i), k.upper);
        set(PartId::Pushrod.nth(i), k.pushrod);
        set(PartId::Rocker.nth(i), k.rocker);
        set(PartId::DamperBody.nth(i), k.damper[0]);
        set(PartId::DamperRod.nth(i), k.damper[1]);
        set(PartId::Spring.nth(i), k.spring);
        set(PartId::TieRod.nth(i), k.tie);
        set(PartId::DropLink.nth(i), k.link);
        set(PartId::AntiRollBar.nth(i), k.bar);
    }
    for (id, m) in out.iter_mut().enumerate() {
        if !OF_THE_FLOOR.contains(&PartId(id as u16)) {
            *m = body * *m;
        }
    }
}

#[cfg(test)]
mod tests;
