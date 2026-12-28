//! Visible engine bay: L539 V12 dressed for the bay, exhaust, X-brace, bay liners.
//! Owner: worker-engine-monocoque.
//!
//! Left-hand things are authored at +X and mirrored. Whatever belongs to a cylinder bank is
//! authored in the frame of [`bank`]: local X outboard, local Y up the bores, local Z = car Z.
mod airbox;
mod ancillaries;
mod belt;
mod block;
mod brace;
mod climate;
mod condenser;
mod coolant_pump;
pub mod dressing;
mod dry_sump;
mod exhaust;
mod harness;
mod heads;
pub mod loft;
mod oil_lines;
pub(crate) mod plenum;
mod radiators;
mod shield;
mod tail;
mod trim;

use crate::MeshBuffer;
use glam::{Mat4, Vec3};
use svj_core::crank::{BANK_HALF_ANGLE, BANK_STAGGER, CRANK_Y};

/// Segments round castings, pipes and hoses of the bay.
pub const ROUND_LARGE: usize = 48;
pub const ROUND_PIPE: usize = 32;
pub const ROUND_HOSE: usize = 18;
/// Segments between two control points of a hose or pipe.
pub const PATH_STEP: usize = 8;

/// Height of the block deck along the bore axis.
pub const DECK_H: f32 = 0.2092;

pub fn mirror_x() -> Mat4 {
    Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0))
}

/// Frame of bank 0 (left, cylinders 1–6) or 1 (right). Cylinder Z values of bank 0 are used for
/// both: the frame of bank 1 carries the stagger.
pub fn bank(b: usize) -> Mat4 {
    let left = Mat4::from_translation(Vec3::Y * CRANK_Y) * Mat4::from_rotation_z(-BANK_HALF_ANGLE);
    if b == 0 { left } else { Mat4::from_translation(-Vec3::Z * BANK_STAGGER) * mirror_x() * left }
}

/// Append a left-hand mesh and its mirror image.
pub fn both_sides(m: &mut MeshBuffer, half: &MeshBuffer) {
    m.append(half, Mat4::IDENTITY);
    m.append(half, mirror_x());
}

/// `n` + 1 points at equal distances along a path.
pub fn even(path: &[Vec3], n: usize) -> Vec<Vec3> {
    let total: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let (mut i, mut run) = (0, 0.0);
    (0..=n)
        .map(|k| {
            let want = total * k as f32 / n as f32;
            while i + 2 < path.len() && run + path[i].distance(path[i + 1]) < want {
                run += path[i].distance(path[i + 1]);
                i += 1;
            }
            path[i].lerp(path[i + 1], ((want - run) / path[i].distance(path[i + 1])).clamp(0.0, 1.0))
        })
        .collect()
}

/// Take away the triangles added since index `from` for which `hidden(centre, normal)` holds: joints
/// between castings, where the real ones are open and moving parts pass through.
pub fn open(m: &mut MeshBuffer, from: usize, hidden: impl Fn(Vec3, Vec3) -> bool) {
    let mut keep = Vec::with_capacity(m.indices.len() - from);
    for t in m.indices[from..].chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| m.vertices[t[k] as usize].pos());
        if !hidden((a + b + c) / 3.0, (b - a).cross(c - a).normalize_or_zero()) {
            keep.extend_from_slice(t);
        }
    }
    m.indices.truncate(from);
    m.indices.extend(keep);
}

pub fn build(m: &mut MeshBuffer) {
    block::build(m);
    heads::build(m);
    plenum::build(m);
    airbox::build(m);
    ancillaries::build(m);
    belt::build(m);
    tail::build(m);
    coolant_pump::build(m);
    climate::build(m);
    condenser::build(m);
    exhaust::build(m);
    brace::build(m);
    trim::build(m);
    dry_sump::build(m);
    oil_lines::build(m);
    radiators::build(m);
    dressing::build(m);
    harness::build(m);
}
