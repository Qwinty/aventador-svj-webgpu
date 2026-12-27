//! Steering wheel and the shift paddles behind it.
mod cover;
mod paddle;
mod rim;
mod spokes;

use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec3};
use svj_core::hardpoints::{STEERING_AXIS, STEERING_WHEEL};
use svj_core::PartId;

/// Rim centre line radius, height of the flat at the foot, half width and half depth of the rim.
const RIM: f32 = 0.1700;
const FLAT: f32 = -0.1580;
const RIM_W: f32 = 0.0168;
const RIM_D: f32 = 0.0190;

/// Wheel frame: x to the driver's right, y up the wheel, z towards the driver.
fn hub() -> Mat4 {
    frame(STEERING_WHEEL, STEERING_AXIS, Vec3::Y)
}

pub fn build(m: &mut MeshBuffer) {
    let mut wheel = MeshBuffer::default();
    let f = hub();
    rim::build(&mut wheel, f);
    spokes::build(&mut wheel, f);
    cover::build(&mut wheel, f);
    wheel.set_part(PartId::SteeringWheel);
    m.append(&wheel, Mat4::IDENTITY);
    for (side, part) in [(-1.0, PartId::PaddleDown), (1.0, PartId::PaddleUp)] {
        let mut p = MeshBuffer::default();
        paddle::build(&mut p, f, side);
        p.set_part(part);
        m.append(&p, Mat4::IDENTITY);
    }
}
