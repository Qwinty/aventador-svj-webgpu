//! The studio's lift in the floor: per jacking point a flanged ring, a chromed ram and a pad with a rubber on it. Authored
//! as it stands on the floor; `svj_core::lift` says how high it goes.
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::TAU;
use glam::{Vec2, Vec3};
use svj_core::lift::{points, PAD, RAM};
use svj_core::{MaterialId as M, PartId};

const fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// Radius of a ram.
const R: f32 = 0.0320;
const SEGS: usize = 72;
/// Each lower face lies this much higher than the one round it, or the two would share a plane.
const CLEAR: f32 = 0.0004;

pub fn build(m: &mut MeshBuffer) {
    let ring_of = Surf::new(M::AluminumMachined, PartId::LiftRing);
    let pad = Surf::new(M::HardwareBlackOxide, PartId::LiftPad);
    for p in points() {
        let at = axis(p.with_y(0.0), Vec3::Y);
        // Flange with a wide chamfer, screws in counterbores of its own height, and the wiper that keeps the ram clean.
        let flange = [(v2(R + 0.0085, 0.0), 0.0), (v2(0.0840, 0.0), 0.0), (v2(0.0840, 0.0022), 0.0006), (v2(0.0780, 0.0060), 0.0014), (v2(R + 0.0085, 0.0060), 0.0008), (v2(R + 0.0085, 0.0), 0.0)];
        lathe(m, ring_of, at, &fillet(&flange, 3, false), SEGS);
        let wiper = [(v2(R + 0.0003, CLEAR), 0.0), (v2(R + 0.0088, CLEAR), 0.0), (v2(R + 0.0088, 0.0064), 0.0008), (v2(R + 0.0040, 0.0074), 0.0010), (v2(R + 0.0003, 0.0092), 0.0004), (v2(R + 0.0003, CLEAR), 0.0)];
        lathe(m, ring_of.with(M::RubberSeal), at, &fillet(&wiper, 2, false), SEGS);
        for i in 0..6 {
            let (sin, cos) = (TAU * (i as f32 + 0.5) / 6.0).sin_cos();
            socket_bolt(m, ring_of.with(M::HardwareBlackOxide), shift(at, 0.0590 * cos, 0.0590 * sin, 0.0052), 0.0052);
        }

        lathe(m, Surf::new(M::Chrome, PartId::LiftRam), at, &[v2(R, 0.0), v2(R, RAM)], SEGS);

        // Head of the ram, a saddle on it, and the rubber that reaches through the hole in the floor panel.
        let saddle = [(v2(0.0, 2.0 * CLEAR), 0.0), (v2(R + 0.0020, 2.0 * CLEAR), 0.0010), (v2(R + 0.0020, 0.0060), 0.0010), (v2(0.0500, 0.0095), 0.0020), (v2(0.0500, 0.0190), 0.0020), (v2(0.0330, 0.0190), 0.0006), (v2(0.0330, 0.0165), 0.0), (v2(0.0, 0.0165), 0.0)];
        lathe(m, pad, at, &fillet(&saddle, 3, false), SEGS);
        let rubber = [(v2(0.0310, 0.0160), 0.0), (v2(0.0310, PAD - 0.0030), 0.0030), (v2(0.0240, PAD), 0.0014), (v2(0.0, PAD), 0.0)];
        lathe(m, pad.with(M::RubberSeal), at, &fillet(&rubber, 3, false), SEGS);
        // Grooves across the rubber are what one sees of it before it touches.
        for k in -2..=2 {
            let x = k as f32 * 0.0080;
            let half = (0.0225f32.powi(2) - x * x).sqrt();
            bevel_box(m, pad.with(M::MatteBlackCavity), shift(at, x, 0.0, PAD), Vec3::new(0.0014, 2.0 * half, 0.0006), 0.0002);
        }
    }
}
