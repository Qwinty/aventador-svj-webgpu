//! Column, two universal joints, pinion. A joint's cross has one pin in the yoke of each shaft, square to that shaft and to
//! the other pin: that alone says how far the second shaft has turned.
use crate::rotate_about;
use svj_core::glam::{Mat4, Vec3};
use svj_core::hardpoints::{PINION_AXIS, STEERING_AXIS, STEERING_JOINTS};

/// The three shafts, each pointing up towards the driver.
pub fn shafts() -> [Vec3; 3] {
    let [upper, lower] = STEERING_JOINTS;
    [STEERING_AXIS.normalize(), (upper - lower).normalize(), PINION_AXIS.normalize()]
}

/// Pins of both crosses at rest: in the yoke above and in the yoke below. The two yokes of the middle shaft are turned
/// against each other so that the lower joint takes back what it can of the unevenness of the upper one.
pub fn pins() -> [[Vec3; 2]; 2] {
    let [column, shaft, pinion] = shafts();
    let first = column.cross(shaft).normalize();
    let second = first.cross(shaft).normalize();
    // Seen along the middle shaft, the lower joint repeats the upper one, bend for bend.
    let bend = shaft.cross(pinion).normalize();
    let third = bend.cross(shaft).normalize();
    [[first, second], [third, third.cross(pinion).normalize()]]
}

fn frame(at: Vec3, [a, b]: [Vec3; 2]) -> Mat4 {
    Mat4::from_cols(a.extend(0.0), b.extend(0.0), a.cross(b).extend(0.0), at.extend(1.0))
}

/// Upper cross, middle shaft, lower cross and pinion when the column has turned by `angle`.
pub fn pose(angle: f32) -> [Mat4; 4] {
    if angle == 0.0 {
        return [Mat4::IDENTITY; 4];
    }
    let [column, shaft, pinion] = shafts();
    let [upper, lower] = STEERING_JOINTS;
    let rest = pins();
    let turned = |axis: Vec3, by: f32, p: Vec3| rotate_about(Vec3::ZERO, axis, by).transform_vector3(p);
    let joint = |at: Vec3, rest: [Vec3; 2], driver: Vec3, by: f32, next: Vec3| {
        let a = turned(driver, by, rest[0]);
        let b = a.cross(next).normalize();
        let turn = rest[1].cross(b).dot(next).atan2(rest[1].dot(b));
        (frame(at, [a, b]) * frame(at, rest).inverse(), turn)
    };
    let (cross, turn) = joint(upper, rest[0], column, angle, shaft);
    let (last, end) = joint(lower, rest[1], shaft, turn, pinion);
    [cross, rotate_about(upper, shaft, turn), last, rotate_about(lower, pinion, end)]
}
