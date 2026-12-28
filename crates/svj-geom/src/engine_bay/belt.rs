//! The belt at the tail of the engine and what it runs round: four ribbed pulleys, two guide rollers and the tensioner on
//! its back, and the steering pump it drives.
//!
//! After plates 145 01 to 145 03 and `real_l539_engine_standalone3`. The path is `svj_sim::drives::belt_run`; the machines
//! and the bracket that carries them are in `tail.rs`.
use super::tail::PLATE;
use super::ROUND_LARGE;
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};
use svj_sim::drives::{belt_radius, belt_run, belt_wheels, BELT, PULLEYS, ROLLERS};

const CAST: Surf = Surf { mat: M::AluminumCast, part: PartId::EngineExternal };
const BOLT: Surf = Surf { mat: M::HardwareZinc, part: PartId::EngineExternal };
/// Segments round posts, necks and hubs.
const ROUND: usize = 22;
/// Belt plane: front edge, width and number of ribs.
const BELT_Z: f32 = -1.3840;
const BELT_W: f32 = 0.0200;
const RIBS: usize = 6;
const RIB_H: f32 = 0.0014;
/// Tail faces of steering pump and crank, where the pulley shafts start. Alternator and compressor stand behind the belt.
const NOSES: [f32; 2] = [-1.3780, -1.3540];
/// Pivot of the tensioner's arm, outside the belt.
pub const TENSIONER: Vec2 = v2(0.1580, 0.4250);

/// Local +Z towards the tail, local X = car −X.
fn tailwards(c: Vec2, z: f32) -> Mat4 {
    Mat4::from_translation(c.extend(z)) * Mat4::from_rotation_y(PI)
}

pub fn build(m: &mut MeshBuffer) {
    belt(m);
    PULLEYS.into_iter().enumerate().for_each(|(i, p)| pulley(m, i, p));
    ROLLERS.into_iter().enumerate().for_each(|(i, (c, r, _))| roller(m, i, c, r));
    tensioner(m);
    steering_pump(m);
}

/// One closed run, ribs inside. Its seam lies in the middle of the run between alternator and crank.
fn belt(m: &mut MeshBuffer) {
    let wheels = belt_wheels();
    let n = wheels.len();
    let z = BELT_Z - BELT_W * 0.5;
    let start = belt_run(n - 1, BELT[0]);
    let seam = (start[0] + start[1]) * 0.5;
    let mut path = vec![seam];
    for (i, w) in wheels.into_iter().enumerate() {
        let (arrive, leave) = (belt_run((i + n - 1) % n, BELT[0])[1] - w.0, belt_run(i, BELT[0])[0] - w.0);
        let turn = arrive.angle_to(leave);
        let r = belt_radius(w, BELT[0]).abs();
        // Over half a turn round the crank would come out the short way: no wheel has that much.
        // Fine enough for its chords to stay out of the grooves.
        let k = ((turn.abs() / 0.12).ceil() as usize).max(3);
        path.extend((0..=k).map(|j| w.0 + Vec2::from_angle(turn * j as f32 / k as f32).rotate(arrive.normalize()) * r));
    }
    path.push(seam);
    let path: Vec<Vec3> = path.into_iter().map(|p| p.extend(z)).collect();
    // Section: x towards the pulleys, y towards the nose.
    let (h, back, pitch) = (BELT_W * 0.5, BELT[0] - BELT[1], BELT_W / RIBS as f32);
    let mut section = vec![v2(0.0, h), v2(back + 0.0005, h), v2(back, h - 0.0005), v2(back, -h + 0.0005), v2(back + 0.0005, -h), v2(0.0, -h)];
    for k in 0..RIBS {
        let y = -h + k as f32 * pitch;
        section.extend([v2(0.0, y + 0.0004), v2(RIB_H, y + 0.0012), v2(RIB_H, y + pitch - 0.0012), v2(0.0, y + pitch - 0.0004)]);
    }
    sweep(m, Surf::new(M::RubberSeal, PartId::AccessoryDrive.nth(PULLEYS.len())), &path, &section, Vec3::Z);
}

/// Ribbed pulley `i`: grooved rim, dished web, hub, and the shaft into the machine it drives.
fn pulley(m: &mut MeshBuffer, i: usize, (c, r): (Vec2, f32)) {
    let s = Surf::new(M::HardwareBlackOxide, PartId::AccessoryDrive.nth(i));
    let zinc = s.with(M::HardwareZinc);
    let f = tailwards(c, BELT_Z + 0.0020);
    let w = BELT_W + 0.0040;
    let mut p = vec![v2(0.0, 0.0), v2(r + 0.0010, 0.0), v2(r + 0.0010, 0.0012), v2(r, 0.0020)];
    let pitch = BELT_W / RIBS as f32;
    for k in 0..RIBS {
        let z = 0.0020 + k as f32 * pitch;
        let deep = r - RIB_H - 0.0001;
        p.extend([v2(r, z + 0.0002), v2(deep, z + 0.0010), v2(deep, z + pitch - 0.0010)]);
    }
    p.extend([v2(r, w - 0.0020), v2(r + 0.0010, w - 0.0010), v2(r + 0.0010, w), v2(r - 0.0050, w), v2(r - 0.0070, w - 0.0110), v2(0.0160, w - 0.0080), v2(0.0150, w - 0.0010), v2(0.0, w - 0.0010)]);
    lathe(m, s, f, &p, 56);
    let steel = s.with(M::SteelPolished);
    if i >= NOSES.len() {
        pin(m, steel, tailwards(c, BELT_Z - 0.0100), 0.0120, 0.0466, 0.0, 28);
        hex_bolt(m, zinc, axis(v(c.x, c.y, BELT_Z + 0.0020), Vec3::Z), 0.0150, true);
        return;
    }
    pin(m, steel, tailwards(c, NOSES[i] - 0.0001), 0.0120, NOSES[i] - BELT_Z, 0.0, 28);
    if i == 0 {
        // Steering pump: end of its shaft in the hub, three long bolts and three holes between them.
        ring(m, s.with(M::AluminumMachined), shift(f, 0.0, 0.0, w - 0.0012), 0.0050, 0.0125, 0.0040, 0.0008, ROUND);
        pin(m, steel, shift(f, 0.0, 0.0, w - 0.0012), 0.0052, 0.0026, 0.0006, 20);
        for k in 0..6 {
            let e = Vec2::from_angle(PI * 0.5 + k as f32 / 6.0 * TAU) * r * 0.50;
            if k % 2 == 0 {
                pin(m, s.with(M::SteelPolished), shift(f, e.x, e.y, w - 0.0100), 0.0052, 0.0080, 0.0006, 20);
                torx_bolt(m, zinc, shift(f, e.x, e.y, w - 0.0022), 0.0046);
            } else {
                pin(m, s.with(M::MatteBlackCavity), shift(f, e.x, e.y, w - 0.0106), 0.0060, 0.0022, 0.0, 20);
            }
        }
    } else {
        hex_bolt(m, zinc, shift(f, 0.0, 0.0, w - 0.0010), 0.0150, true);
        for k in 0..6 {
            let e = Vec2::from_angle(k as f32 / 6.0 * TAU) * r * 0.52;
            socket_bolt(m, zinc, shift(f, e.x, e.y, w - 0.0100), 0.0040);
        }
    }
}

/// Smooth roller with webs between rim and hub, on a ball bearing, and the bolt that holds it on its post.
fn roller(m: &mut MeshBuffer, i: usize, c: Vec2, r: f32) {
    let s = Surf::new(M::SatinBlackPlastic, PartId::BeltRoller.nth(i));
    let f = tailwards(c, BELT_Z + 0.0015);
    let w = BELT_W + 0.0030;
    let rim = [(v2(r - 0.0032, 0.0), 0.0004), (v2(r - 0.0008, 0.0), 0.0006), (v2(r, 0.0010), 0.0004), (v2(r, w - 0.0010), 0.0004), (v2(r - 0.0008, w), 0.0006), (v2(r - 0.0032, w), 0.0004)];
    lathe(m, s, f, &fillet(&rim, 1, true), ROUND_LARGE);
    // Disc in the middle of the width, hub, webs to both sides.
    ring(m, s, shift(f, 0.0, 0.0, w * 0.5 - 0.0012), 0.0120, r - 0.0030, 0.0024, 0.0, ROUND_LARGE);
    ring(m, s, shift(f, 0.0, 0.0, 0.0010), 0.0112, 0.0134, w - 0.0020, 0.0006, ROUND);
    for k in 0..10 {
        let g = f * Mat4::from_rotation_z(k as f32 / 10.0 * TAU) * Mat4::from_translation(v((r - 0.0032 + 0.0134) * 0.5, 0.0, w * 0.5));
        bevel_box(m, s, g, v(r - 0.0032 - 0.0134 + 0.0010, 0.0016, w - 0.0040), 0.0);
    }
    ring(m, s.with(M::SteelPolished), shift(f, 0.0, 0.0, 0.0030), 0.0062, 0.0114, w - 0.0060, 0.0006, ROUND);
    // Stands still: the post behind it, the bolt through both.
    let seat = if i == 2 { ARM[0] } else { PLATE[0] };
    pin(m, CAST, tailwards(c, BELT_Z + 0.0015 - w + 0.0020), 0.0090, BELT_Z + 0.0015 - w + 0.0020 - seat + 0.0006, 0.0008, ROUND);
    pin(m, BOLT, tailwards(c, BELT_Z - 0.0010), 0.0060, w - 0.0040, 0.0, 20);
    washer(m, BOLT, axis(v(c.x, c.y, BELT_Z - 0.0014), Vec3::Z), 0.0040, 0.0098, 0.0014);
    hex_bolt(m, BOLT, axis(v(c.x, c.y, BELT_Z - 0.0001), Vec3::Z), 0.0100, false);
    if i != 2 {
        hex_bolt(m, BOLT, tailwards(c, PLATE[1] + 0.0002), 0.0110, true);
    }
}

/// Arm of the tensioner along Z: it passes between roller and bracket.
const ARM: [f32; 2] = [-1.4066, -1.4116];

/// Spring drum on the bracket's ear with the arm that presses the roller on the belt.
fn tensioner(m: &mut MeshBuffer) {
    let (p, c) = (TENSIONER, ROLLERS[2].0);
    let arm = hull(&[(p, 0.0170), (c, 0.0118)], 40);
    extrude(m, CAST, Mat4::from_translation(Vec3::Z * ARM[1]), &arm, &[], ARM[0] - ARM[1], 0.0010);
    let drum = [(v2(0.0, 0.0), 0.0), (v2(0.0150, 0.0), 0.002), (v2(0.0185, 0.0040), 0.002), (v2(0.0185, 0.0200), 0.001), (v2(0.0, 0.0200), 0.0)];
    lathe(m, CAST, tailwards(p, ARM[0] + 0.0198), &fillet(&drum, 3, false), ROUND_LARGE);
    ring(m, BOLT.with(M::HardwareBlackOxide), tailwards(p, ARM[0] + 0.0050), 0.0180, 0.0194, 0.0036, 0.0006, ROUND_LARGE);
    // Lug for the spanner that takes the load off the belt, stop between drum and arm.
    hex_bolt(m, BOLT, axis(p.extend(ARM[0] + 0.0196), Vec3::Z), 0.0130, true);
    let d = (c - p).normalize();
    bevel_box(m, CAST, Mat4::from_translation((p + d * 0.0200).extend(ARM[0] + 0.0036)) * Mat4::from_rotation_z(d.to_angle()), v(0.0060, 0.0100, 0.0080), 0.0010);
    hex_bolt(m, BOLT, tailwards(p, PLATE[1] + 0.0002), 0.0130, true);
}

/// Where the pump's suction hose and the pressure line of the rack start: end of the neck and its direction.
pub const PUMP_SUCTION: [Vec3; 2] = [v(0.0540, 0.6500, -1.3620), v(0.70, 0.62, -0.30)];
pub const PUMP_PRESSURE: [Vec3; 2] = [v(0.0460, 0.6000, -1.3660), v(1.0, 0.0, 0.0)];

/// Vane pump of the steering in the vee between the timing covers: cast block, round nose behind the pulley, the valve's
/// plug across it, the triangular bracket on the right.
fn steering_pump(m: &mut MeshBuffer) {
    let c = PULLEYS[0].0;
    let f = tailwards(c, -1.3090);
    let nose = [(v2(0.0, 0.0), 0.0), (v2(0.0330, 0.0), 0.003), (v2(0.0330, 0.0420), 0.002), (v2(0.0410, 0.0440), 0.002), (v2(0.0410, 0.0540), 0.003), (v2(0.0250, 0.0570), 0.003), (v2(0.0220, 0.0675), 0.002), (v2(0.0, 0.0690), 0.0)];
    lathe(m, CAST, f, &fillet(&nose, 2, false), 40);
    // Block across the pump with the flow valve in it: hexagon plug to the right, the pressure union to the left.
    let y = PUMP_PRESSURE[0].y;
    let block = [v2(-0.0350, y - 0.0140), v2(0.0320, y - 0.0140), v2(0.0320, y + 0.0420), v2(-0.0350, y + 0.0420)];
    extrude(m, CAST, Mat4::from_translation(Vec3::Z * -1.3740), &rounded(&block, 0.0080, 3), &[], 0.0460, 0.0030);
    let valve = v(-0.0350, y, PUMP_PRESSURE[0].z);
    pin(m, CAST, axis(valve - Vec3::X * 0.0040, Vec3::X), 0.0110, 0.0710, 0.0015, ROUND);
    hex_bolt(m, BOLT.with(M::HardwareBlackOxide), axis(valve - Vec3::X * 0.0038, -Vec3::X), 0.0170, true);
    let [p, d] = PUMP_PRESSURE;
    extrude(m, BOLT, axis(p - d * 0.0110, d), &polygon(6, 0.0180), &[], 0.0110, 0.0010);
    // Suction neck out of the block, up to the reservoir.
    let [p, d] = PUMP_SUCTION;
    let d = d.normalize();
    pin(m, CAST, axis(p - d * 0.0380, d), 0.0110, 0.0260, 0.0016, ROUND);
    pin(m, CAST, axis(p - d * 0.0160, d), 0.0082, 0.0260, 0.0008, ROUND);
    // Bolts of the cover, and the legs that reach forward to the timing covers.
    for k in 0..5 {
        let e = Vec2::from_angle(0.45 + k as f32 / 5.0 * TAU) * 0.0360;
        hex_bolt(m, BOLT, shift(f, e.x, e.y, 0.0538), 0.0070, true);
    }
    let leg = [v2(-0.0340, 0.5760), v2(-0.0180, 0.5700), v2(-0.0180, 0.6500), v2(-0.0300, 0.6500)];
    for z in [-1.3240, -1.3480] {
        extrude(m, CAST, Mat4::from_translation(Vec3::Z * z), &rounded(&leg, 0.0040, 3), &[], 0.0060, 0.0012);
    }
    // Foot in the middle of the lower timing cover, which ends in the vee just below.
    bevel_box(m, CAST, Mat4::from_translation(v(0.0, 0.5620, -1.3260)), v(0.0360, 0.0560, 0.0300), 0.0040);
    for x in [-0.0120, 0.0120] {
        hex_bolt(m, BOLT, tailwards(v2(x, 0.5520), -1.3408), 0.0080, true);
    }
}
