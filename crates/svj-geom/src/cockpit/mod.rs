//! Cabin of the Aventador SVJ. Owner: cockpit worker.
//!
//! Shapes follow photographs of real SVJs; outlines are proportions read off them. Nothing here is
//! factory data; positions are fitted between the tub (`monocoque.rs`), the steering hardpoints and
//! the eye point.
//!
//! In frames made with [`crate::hardware::frame`] local +X is the driver's right, which is car −X.
mod centre_vents;
mod cluster;
mod column;
mod console;
pub(crate) mod cut;
mod dash;
mod fittings;
mod glyph;
pub(crate) mod kit;
mod pad;
mod roof;
mod seats;
pub(crate) mod stitch;
mod switches;
mod trim;
mod unseen;
mod vents;
mod wheel;

use crate::MeshBuffer;

pub fn build(m: &mut MeshBuffer) {
    dash::build(m);
    cluster::build(m);
    console::build(m);
    wheel::build(m);
    column::build(m);
    seats::build(m);
    trim::build(m);
    roof::build(m);
    fittings::build(m);
}
