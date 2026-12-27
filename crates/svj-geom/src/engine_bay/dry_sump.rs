//! Oil tank of the dry sump behind the engine, and its filler; the pipes to the coolers are
//! in `radiators.rs`. All of it hangs on the rear frame, not on the engine.
use super::dressing::tag;
use super::loft::*;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};

/// Opaque in x-ray, unlike the trim of the bay.
const PART: PartId = PartId::MonocoqueStatic;
/// Middle of the swirl pot on top of the box; the anti-roll bar passes right behind it.
const POT: Vec3 = v(0.0, 0.4500, -1.6775);
const POT_TOP: f32 = 0.6380;

pub fn build(m: &mut MeshBuffer) {
    tank(m);
    filler(m);
    tag(m, Surf::new(M::PlaqueSilver, PART), frame(v(-0.0600, 0.3700, -1.7981), -Vec3::Z, Vec3::Y), v2(0.0460, 0.0240));
}

fn tank(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumMachined, PART);
    let weld = s.with(M::AluminumCast);
    let row = |y: f32, w: f32, front: f32, back: f32| [(-w, back), (w, back), (w, front), (-w, front)].map(|(x, z)| v(x, y, z)).to_vec();
    let rows = [row(0.2060, 0.1180, -1.6680, -1.7400), row(0.2160, 0.1380, -1.6580, -1.7480), row(0.3150, 0.1480, -1.6520, -1.7980), row(0.4440, 0.1480, -1.6520, -1.7980), row(0.4540, 0.1420, -1.6580, -1.7920)];
    solid(m, s, &rows, Facets::new(0.0100, 0.0050).step(0.08));
    // Welded edges of the box, standing a little proud.
    for (y, w, f, b) in [(0.3150, 0.1484, -1.6516, -1.7984), (0.4440, 0.1484, -1.6516, -1.7984)] {
        let mut p = bend(&[v(0.0, y, b), v(w, y, b), v(w, y, f), v(-w, y, f), v(-w, y, b), v(0.0, y, b)], 0.0100, 3);
        p.dedup_by(|a, b| a.distance(*b) < 1e-5);
        sweep(m, weld, &p, &circle(Vec2::ZERO, 0.0022, 6), Vec3::Y);
    }
    // Pressed stiffeners in the face towards the bumper.
    let slope = v(0.0, 0.0990, -0.0500).normalize();
    for (x, y, turn, low) in [(-0.0780, 0.3950, 0.0, false), (0.0780, 0.3950, 0.0, false), (-0.0620, 0.2620, 0.75, true), (0.0620, 0.2620, -0.75, true)] {
        let n = if low { v(0.0, -0.0500, -0.0990).normalize() } else { -Vec3::Z };
        let at = if low { v(x, y, -1.7480 - (y - 0.2160) * 0.0500 / 0.0990) } else { v(x, y, -1.7980) };
        let f = frame(at - n * 0.0006, n, if low { slope } else { Vec3::Y }) * Mat4::from_rotation_z(turn);
        extrude(m, s, f, &hull(&[(v2(-0.0120, 0.0), 0.0050), (v2(0.0120, 0.0), 0.0050)], 16), &[], 0.0026, 0.0012);
    }
    // Drain block with its plug.
    bevel_box(m, weld, Mat4::from_translation(v(0.0, 0.2000, -1.7040)), Vec3::new(0.0900, 0.0160, 0.0480), 0.0030);
    hex_bolt(m, s.with(M::HardwareZinc), axis(v(0.0300, 0.1920, -1.7040), -Vec3::Y), 0.0140, true);

    // Oval swirl pot, weld at its foot, domed lid.
    let oval = |y: f32, k: f32| -> Vec<Vec3> { circle(Vec2::ZERO, 1.0, 40).iter().map(|p| v(POT.x + p.x * 0.0560 * k, y, POT.z + p.y * 0.0320 * k)).collect() };
    solid(m, s, &[oval(POT.y, 1.0), oval(POT_TOP - 0.006, 1.0), oval(POT_TOP, 0.90), oval(POT_TOP + 0.0040, 0.60)], Facets::new(0.0005, 0.0030).step(0.2));
    for (y, k, r) in [(0.4550, 1.03, 0.0030), (POT_TOP - 0.0070, 1.01, 0.0018)] {
        let mut p = oval(y, k);
        p.push(p[0]);
        sweep(m, weld, &p, &circle(Vec2::ZERO, r, 6), Vec3::Y);
    }
    // Breather nipple with its corrugated hose to the filler pipe.
    let nipple = v(0.0260, POT_TOP + 0.0020, POT.z);
    pin(m, s, axis(nipple, Vec3::Y), 0.0085, 0.0220, 0.0012, 20);
    let rubber = s.with(M::HoseRubber);
    let up = [nipple + Vec3::Y * 0.0120, nipple + Vec3::Y * 0.0340, v(0.0100, 0.6900, POT.z), v(-0.0350, 0.6930, -1.6780), v(-0.0850, 0.6760, -1.6810), v(-0.1230, 0.6500, -1.6800)];
    super::ancillaries::conduit(m, rubber, &up, 0.0104);
    hose_clamp(m, s.with(M::HardwareZinc), axis(nipple + Vec3::Y * 0.0125, Vec3::Y), 0.0106, 0.0070);
    // Lugs on the rails beside the tank.
    for side in [-1.0f32, 1.0] {
        bevel_box(m, s.with(M::HardwareBlackOxide), Mat4::from_translation(v(0.1830 * side, 0.2164, -1.6660)), Vec3::new(0.0920, 0.0080, 0.0200), 0.0016);
        hex_bolt(m, s.with(M::HardwareZinc), axis(v(0.2150 * side, 0.2204, -1.6660), Vec3::Y), 0.0100, true);
    }
}

/// Aluminium filler pipe from the box, between swirl pot and right exhaust pipe, up to the neck in the
/// bay.
fn filler(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumMachined, PART);
    let p = [v(-0.1180, 0.4500, -1.6880), v(-0.1240, 0.6500, -1.6800), super::trim::OIL_NECK - Vec3::Y * 0.0560, super::trim::OIL_NECK - Vec3::Y * 0.0004];
    tube(m, s, &bend(&p, 0.0300, 6), 0.0155, 24);
    ring(m, s.with(M::AluminumCast), axis(v(-0.1180, 0.4520, -1.6880), Vec3::Y), 0.0150, 0.0185, 0.0040, 0.0014, 24);
    // Rubber sleeve below the neck, so that the pipe can be taken off.
    let c = super::trim::OIL_NECK - Vec3::Y * 0.0420;
    lathe(m, s.with(M::HoseRubber), axis(c, Vec3::Y), &fillet(&[(v2(0.0150, 0.0), 0.0), (v2(0.0185, 0.0), 0.001), (v2(0.0185, 0.0360), 0.001), (v2(0.0150, 0.0360), 0.0)], 2, false), 24);
    for y in [0.0030, 0.0260] {
        hose_clamp(m, s.with(M::HardwareZinc), axis(c + Vec3::Y * y, Vec3::Y), 0.0187, 0.0070);
    }
}
