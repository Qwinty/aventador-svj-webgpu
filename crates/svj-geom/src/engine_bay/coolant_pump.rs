//! Coolant pump on the left flank of the engine at the clutch end, the long shaft that drives it from the tail (plates 121 01,
//! 199 01, 100 01), and the two hoses between the rolling engine and the pipes of the side radiators.
//!
//! The boss at the tail end of the shaft belongs to the rear differential (`cutaway::driveline`).
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::{v, COOLANT_HOSES, COOLANT_PUMP, COOLANT_PUMP_Z};
use svj_core::{MaterialId as M, PartId};

const CAST: Surf = Surf { mat: M::AluminumCast, part: PartId::EngineExternal };
const BOLT: Surf = Surf { mat: M::HardwareZinc, part: PartId::EngineExternal };
/// Segments round necks and shaft.
const ROUND: usize = 24;
/// Radius of the lower coolant hoses, and of the metal necks inside them.
pub const HOSE_R: f32 = 0.0185;
/// The fixed neck keeps more air in the hose: that end moves by 2 mm when the engine rolls.
pub const NECK_R: f32 = 0.0148;

pub fn build(m: &mut MeshBuffer) {
    pump(m);
    shaft(m);
    (0..2).for_each(|i| flexible(m, i));
}

/// Local +Z towards the tail, local X = car −X, on the pump's axis.
fn tailwards(z: f32) -> Mat4 {
    Mat4::from_translation(Vec2::from(COOLANT_PUMP).extend(z)) * Mat4::from_rotation_y(PI)
}

fn pump(m: &mut MeshBuffer) {
    let end = COOLANT_PUMP_Z[0];
    // Suction chamber ahead, wheel housing with its bolted rim, bearing neck round the shaft.
    let f = tailwards(-0.6550);
    let l = -0.6550 - end;
    let body = [
        (v2(0.0, 0.0), 0.0), (v2(0.0270, 0.0), 0.004), (v2(0.0340, 0.0080), 0.006), (v2(0.0340, 0.0300), 0.003), (v2(0.0440, 0.0360), 0.004), (v2(0.0440, 0.0480), 0.001), (v2(0.0490, 0.0490), 0.001), (v2(0.0490, 0.0620), 0.001), (v2(0.0440, 0.0630), 0.001),
        (v2(0.0420, 0.0760), 0.006), (v2(0.0260, 0.0860), 0.005), (v2(0.0200, 0.1080), 0.002), (v2(0.0200, l - 0.0080), 0.001), (v2(0.0170, l - 0.0060), 0.001), (v2(0.0170, l), 0.001), (v2(0.0, l), 0.0),
    ];
    lathe(m, CAST, f, &fillet(&body, 2, false), 40);
    // Bolts and ribs on the side away from the block.
    for k in 0..5 {
        let e = Vec2::from_angle(PI * 0.62 + k as f32 * PI * 0.24);
        pin(m, CAST, shift(f, e.x * 0.0462, e.y * 0.0462, 0.0440), 0.0066, 0.0200, 0.0012, 20);
        hex_bolt(m, BOLT, shift(f, e.x * 0.0462, e.y * 0.0462, 0.0640), 0.0070, true);
    }
    for k in 0..8 {
        let e = Vec2::from_angle((k as f32 + 0.5) / 8.0 * TAU);
        let rib = [f.transform_point3((e * 0.0190).extend(0.1080)), f.transform_point3((e * 0.0260).extend(0.0880)), f.transform_point3((e * 0.0390).extend(0.0780))];
        sweep(m, CAST, &rib, &rect(0.0036, 0.0060, 0.0008), f.transform_vector3(e.extend(0.4)));
    }
    ring(m, BOLT.with(M::RubberSeal), shift(f, 0.0, 0.0, l - 0.0004), 0.0100, 0.0150, 0.0016, 0.0004, ROUND);
    // Inlet: a cast neck towards the left radiator's hose.
    let [engine, body] = COOLANT_HOSES[0];
    let d = (body - engine).normalize();
    let root = v(0.1600, 0.3260, -0.7180);
    tube(m, CAST, &bend(&[root, engine - d * 0.0240, engine - d * 0.0064], 0.0240, 6), 0.0200, 28);
    neck(m, CAST, engine, d);
    // Outlet: the elbow up into the water jacket of the block, on a flange with two bolts.
    let (n, seat) = (v(0.66, -0.75, 0.0), v(0.1330, 0.3830, -0.6920));
    let elbow = [v(0.1640, 0.3500, -0.6720), seat + n * 0.0200, seat - n * 0.0040];
    tube(m, CAST, &bend(&elbow, 0.0180, 6), 0.0170, 28);
    let g = frame(seat - n * 0.0040, n, Vec3::Z);
    extrude(m, CAST, g, &hull(&[(v2(0.0, 0.0), 0.0205), (v2(0.0, 0.0270), 0.0080), (v2(0.0, -0.0270), 0.0080)], 36), &[], 0.0100, 0.0014);
    for y in [-0.0270, 0.0270] {
        hex_bolt(m, BOLT, shift(g, 0.0, y, 0.0098), 0.0080, true);
    }
    // Ears that hold the pump on the flank.
    for (y, z) in [(0.2930, -0.7100), (0.2930, -0.7500)] {
        sweep(m, CAST, &[v(0.1100, y, z), v(0.1420, 0.3180, z)], &rect(0.0120, 0.0140, 0.0020), Vec3::Z);
    }
    hex_bolt(m, BOLT, axis(v(0.1180, 0.3015, -0.7300), Vec3::X), 0.0090, true);
}

/// Turned shaft with a splined sleeve at either end: round and smooth outside.
fn shaft(m: &mut MeshBuffer) {
    let s = Surf::new(M::SteelDark, PartId::CoolantPumpShaft);
    let [a, b] = COOLANT_PUMP_Z;
    let (f, l) = (tailwards(a - 0.0016), a - 0.0016 - (b + 0.0004));
    let line = [
        (v2(0.0, 0.0), 0.0), (v2(0.0095, 0.0), 0.0004), (v2(0.0135, 0.0004), 0.0008), (v2(0.0135, 0.0320), 0.0012), (v2(0.0090, 0.0380), 0.004), (v2(0.0090, l - 0.0560), 0.004), (v2(0.0140, l - 0.0500), 0.002), (v2(0.0140, l - 0.0040), 0.0010),
        (v2(0.0110, l - 0.0030), 0.0004), (v2(0.0110, l), 0.0004),
        // Tongue in the bore of the drive's boss (`cutaway::rear_axle`).
        (v2(0.0092, l), 0.0), (v2(0.0092, l + 0.0084), 0.0006), (v2(0.0, l + 0.0084), 0.0),
    ];
    lathe(m, s, f, &fillet(&line, 3, false), ROUND);
}

/// Metal end inside a coolant hose whose end is at `p`, `d` leading into the hose, with the bead before it.
fn neck(m: &mut MeshBuffer, s: Surf, p: Vec3, d: Vec3) {
    pin(m, s, axis(p - d * 0.0090, d), NECK_R, 0.0220, 0.0010, ROUND);
    ring(m, s, axis(p - d * 0.0060, d), 0.0120, HOSE_R * 1.10, 0.0036, 0.0012, ROUND);
}

/// Hose between engine and car, left or right. Its far end is a cuff over the fixed neck that `radiators.rs` builds.
fn flexible(m: &mut MeshBuffer, i: usize) {
    let [engine, body] = COOLANT_HOSES[i];
    let s = Surf::new(M::HoseRubber, PartId::CoolantHose.nth(i));
    let d = (body - engine).normalize();
    let sag = -Vec3::Y * 0.0040;
    let l = engine.distance(body);
    let path = spline(&[engine, engine + d * 0.0220, engine.lerp(body, 0.5) + sag, body - d * 0.0220, body], 5);
    // Open bore, a little wider than the necks: they stand free in it when the engine rolls.
    pipe(m, s, &path, HOSE_R, HOSE_R - NECK_R - 0.0014, ROUND);
    for t in [0.0060, l - 0.0160] {
        hose_clamp(m, s.with(M::HardwareZinc), axis(engine + d * t, d), HOSE_R + 0.0004, 0.0100);
    }
    if i == 1 {
        // Right: the inlet on the block.
        neck(m, CAST, engine, d);
        pin(m, CAST, axis(engine - d * 0.0050, -d), 0.0170, 0.0410, 0.0010, ROUND);
        ring(m, CAST, axis(v(-0.1300, engine.y, engine.z), Vec3::X), 0.0120, 0.0240, 0.0180, 0.0030, ROUND);
    }
}
