//! Everything mounted on the sides and below: mirrors, skirts, intakes, door inners, liners, floor.
//!
//! Parts hang on named cage points (`Anchors`) and on the finished surface (`Field`), never on
//! fixed coordinates of their own, because the surface keeps being corrected.
mod cloth;
mod door;
mod door_edge;
mod door_pillar;
mod frit;
mod intake;
mod kit;
mod latch_box;
mod mirror;
mod opening;
pub mod plates;
mod shoulder;
mod shut_pillar;
mod skirt;
mod speaker;
#[cfg(test)]
mod tests;
mod trim;
mod under;

use super::solid::{area_normal, both, pair};
use crate::MeshBuffer;
use glam::Vec3;
use kit::{Anchors, Field};
use svj_core::PartId as P;

/// Longest flat piece on small curved parts, and on long blades and panels.
const FINE: f32 = 0.012;
const BLADE: f32 = 0.040;

const DOORS: (P, P) = (P::DoorL, P::DoorR);

/// Where the front ends in the body's indices: nothing before that is this module's.
#[cfg(test)]
pub static OWN_FROM: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Everything but the liners, on the shell alone.
pub fn build(m: &mut MeshBuffer) {
    let cage = Anchors::new();
    let door_top = Field::new(m, -Vec3::Y, |p, _| p == P::DoorL);
    let side = Field::new(m, -Vec3::X, |p, _| p == P::ShellStatic);
    let top = Field::new(m, -Vec3::Y, |p, _| p == P::ShellStatic);
    let lid = Field::new(m, -Vec3::Y, |p, _| p == P::SideIntakeL);
    let screen = Field::new(m, Vec3::new(0.0, -0.75, -0.66), |p, _| matches!(p, P::GlazingStatic | P::ShellStatic | P::FrontHood));
    let door_side = Field::new(m, -Vec3::X, |p, _| p == P::DoorL);
    let glass_side = Field::new(m, -Vec3::X, |p, _| p == P::GlazingStatic);
    pair(m, DOORS, |m| mirror::build(m, &door_top));
    pair(m, DOORS, |m| door::build(m, &cage, &door_side));
    speaker::badges(m, &cage);
    door_edge::placard(m);
    let (mut body, mut rod) = (MeshBuffer::default(), MeshBuffer::default());
    door::strut(&mut body, &mut rod);
    pair(m, (P::DoorStrutBody, P::DoorStrutBody.nth(1)), |m| *m = body);
    pair(m, (P::DoorStrutRod, P::DoorStrutRod.nth(1)), |m| *m = rod);
    both(m, P::ShellStatic, |m| opening::build(m, &cage));
    opening::sill_name(m, &cage);
    both(m, P::ShellStatic, |m| skirt::build(m, &cage, &side));
    both(m, P::ShellStatic, |m| intake::build(m, &cage, &side));
    plates::rocker(m, &side);
    trim::badges(m, &cage, &side);
    both(m, P::ShellStatic, |m| shoulder::quarter(m, &cage));
    both(m, P::ShellStatic, |m| shoulder::haunch(m, &cage, &top, &lid));
    pair(m, (P::SideIntakeL, P::SideIntakeR), |m| shoulder::lid_lip(m, &cage, &lid, P::SideIntakeL));
    trim::lettering(m);
    both(m, P::LampStatic, |m| trim::rear_marker(m, &side));
    trim::fuel_flap(m, &cage, &top);
    trim::wipers(m, &cage, &screen);
    trim::dividers(m, &cage, &door_side, &glass_side);
    frit::build(m, &cage, &screen, &door_side, &glass_side);
}

/// The wheel arches' liners and the floor. They follow the edges of the arches, and the splitter's corner is part of one:
/// these are measured on the first `front` vertices, shell and front.
pub fn liners(m: &mut MeshBuffer, front: usize) {
    let lips = under::lips(&m.vertices[..front]);
    both(m, P::UnderbodyStatic, |m| under::build(m, &lips));
}

/// The outline turned so that its right-hand normal looks along `dir`.
fn facing(mut p: Vec<Vec3>, dir: Vec3) -> Vec<Vec3> {
    if area_normal(&p).dot(dir) < 0.0 {
        p.reverse();
    }
    p
}
