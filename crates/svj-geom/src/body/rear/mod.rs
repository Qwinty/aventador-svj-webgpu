//! Everything mounted at the back: wing, grille and tailpipes, tail lamps, diffuser, engine deck
//! hardware, badges. Owner: worker-body-rear.
//!
//! Shapes come from two real photographs solved together (`kit::Photo`). Positions hang on the
//! cage's named points and on rays against the finished shell, never on fixed coordinates.
mod badges;
mod carbon;
pub mod cover;
mod deck;
mod diffuser;
mod fascia;
mod fin;
pub(super) mod kit;
mod lamps;
mod outlets;
mod panel;
#[cfg(test)]
mod tests;
mod wing;

use super::trace::Trace;
use crate::MeshBuffer;
use kit::{Anchors, Flanges, Photo};

/// Part of the shell: the intakes at the sides lie against it.
pub fn crown(m: &mut MeshBuffer) {
    carbon::crown(m, &Anchors::new());
}

pub fn build(m: &mut MeshBuffer) {
    let cage = Anchors::new();
    carbon::lay(m, &cage);
    let body = Trace::new(m);
    let photo = Photo::new();
    let shell = m.indices.len();
    let flanges = Flanges::new(m);
    diffuser::build(m, &body);
    deck::build(m, &cage);
    panel::build(m, &body, shell);
    cover::build(m, &body, &cage);
    outlets::build(m);
    wing::build(m, &body, &cage, photo);
    fascia::build(m, &cage, &flanges);
    lamps::build(m, &body, &cage);
    badges::build(m, &body);
}
