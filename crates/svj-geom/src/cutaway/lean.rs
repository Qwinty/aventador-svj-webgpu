//! Shapes without the faces that lie against another part. Never count on a casing to hide a face: casings turn to
//! glass in See inside. What is left is exactly the shape of `hardware`, with as many sides.
use crate::hardware::{fillet, lathe, v2, Surf};
use crate::MeshBuffer;
use glam::Mat4;

/// Bearing shell pressed into a bore and round a journal: of a ring only the two end faces with their inner edges can be seen.
#[allow(clippy::too_many_arguments)]
pub fn shell(m: &mut MeshBuffer, s: Surf, at: Mat4, r0: f32, r1: f32, h: f32, bevel: f32, segs: usize) {
    // Down into the gap, far enough that nobody looks past the end of the wall.
    let deep = 0.0030;
    lathe(m, s, at, &fillet(&[(v2(r0, deep), 0.0), (v2(r0, 0.0), bevel), (v2(r1, 0.0), 0.0)], 2, false), segs);
    lathe(m, s, at, &fillet(&[(v2(r1, h), 0.0), (v2(r0, h), bevel), (v2(r0, h - deep), 0.0)], 2, false), segs);
}

/// `ring` without its bore: something that never leaves it fills that.
/// Not where the mouth of the bore can be seen: the missing rounded edge shows as a line on polished metal.
#[allow(clippy::too_many_arguments)]
pub fn collar(m: &mut MeshBuffer, s: Surf, at: Mat4, r0: f32, r1: f32, h: f32, bevel: f32, segs: usize) {
    lathe(m, s, at, &fillet(&[(v2(r0, 0.0), 0.0), (v2(r1, 0.0), bevel), (v2(r1, h), bevel), (v2(r0, h), 0.0)], 2, false), segs);
}
