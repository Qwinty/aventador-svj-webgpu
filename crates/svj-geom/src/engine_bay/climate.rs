//! What leads from the two machines behind the belt: refrigerant lines of the compressor to the tub (plates 145 02, 260 01,
//! 260 02), coolant hoses and cable of the alternator (plate 145 03).
//!
//! No photograph shows their ways: they were found by a path search over the free room, with the engine rolled by 0.03 rad
//! both ways and the wheels at both ends of their travel.
use super::ancillaries::stub;
use super::{PATH_STEP, ROUND_PIPE};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::TAU;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};
use svj_sim::drives::PULLEYS;

const RUBBER: Surf = Surf { mat: M::HoseRubber, part: PartId::EngineExternal };
const CAST: Surf = Surf { mat: M::AluminumCast, part: PartId::EngineExternal };
const STEEL: Surf = Surf { mat: M::HardwareZinc, part: PartId::EngineExternal };
/// Suction line and pressure line.
const LINES: [f32; 2] = [0.0095, 0.0080];
/// Where the lines leave the engine's side, each into a boot of its own: suction into the tub's rear wall, pressure into the
/// drum of `condenser.rs`. With the engine rolled by 0.03 rad they move by 8 and 12 mm here.
pub const BOOTS: [Vec3; 2] = [v(0.2605, 0.3520, -0.6134), v(0.3850, 0.3720, -0.6490)];

pub fn build(m: &mut MeshBuffer) {
    refrigerant(m);
    alternator_water(m);
    alternator_cable(m);
}

/// Top of the compressor's connection block, middle between its two unions, which stand `UNION` to either side in X.
pub const PORTS: Vec3 = v(PULLEYS[3].0.x + 0.0040, PULLEYS[3].0.y + 0.0565, -1.4900);
pub const UNION: f32 = 0.0130;

/// Both lines side by side: up from the compressor, outside the left timing cover, over the exhaust. Ahead of it they part:
/// suction goes down into the tunnel of the tub, pressure across to the condenser.
fn refrigerant(m: &mut MeshBuffer) {
    let way = [
        PORTS + Vec3::Y * 0.0060, v(PORTS.x, 0.6220, -1.4930), v(0.2080, 0.6240, -1.4960), v(0.2560, 0.5760, -1.4480), v(0.3120, 0.5520, -1.3520), v(0.3360, 0.5540, -1.1300), v(0.3540, 0.5540, -1.1080), v(0.3850, 0.5210, -1.0680), v(0.3840, 0.4880, -0.9900),
        v(0.3840, 0.4880, -0.9000),
    ];
    let mid = bend(&way, 0.0450, 9);
    let n = mid.len();
    let mut side = Vec3::X;
    let mut run = 0.0;
    let mut lines = [Vec::with_capacity(n), Vec::with_capacity(n)];
    for i in 0..n {
        let along = (mid[(i + 1).min(n - 1)] - mid[i.saturating_sub(1)]).normalize();
        side = (side - along * side.dot(along)).normalize();
        run += mid[i].distance(mid[i.saturating_sub(1)]);
        // They draw together behind the unions.
        let apart = UNION + (0.0095 - UNION) * ((run - 0.0200) / 0.0500).clamp(0.0, 1.0);
        lines[0].push(mid[i] + side * apart);
        lines[1].push(mid[i] - side * apart);
    }
    let [suction, pressure] = BOOTS;
    let on = [
        vec![v(0.3745, 0.4880, -0.8560), v(0.3720, 0.4280, -0.7800), v(0.3280, 0.3800, -0.7300), suction + v(0.0020, 0.0030, -0.0830), suction - Vec3::Z * 0.0150],
        vec![v(0.3935, 0.4880, -0.8560), v(0.4000, 0.4250, -0.7790), pressure - v(-0.0010, 0.0, 0.0680), pressure - Vec3::Z * 0.0150],
    ];
    let ways = [0, 1].map(|k| {
        // The straight piece before the parting belongs to the first bend after it.
        let (from, both) = lines[k].split_at(n - 2);
        let way: Vec<Vec3> = both.iter().chain(&on[k]).copied().collect();
        [from, &bend(&way, 0.0400, 9)].concat()
    });
    for (line, r) in ways.iter().zip(LINES) {
        // Metal from the union round the first bends, crimped, then hose.
        let k = line.iter().position(|p| p.x > 0.2150).unwrap();
        tube(m, CAST.with(M::AluminumMachined), &line[..=k], r - 0.0020, 14);
        tube(m, RUBBER, &line[k..], r, 12);
        let d = (line[k + 1] - line[k]).normalize();
        pin(m, STEEL, axis(line[k] - d * 0.0060, d), r + 0.0014, 0.0240, 0.0010, 20);
        let foot = axis(line[0] - Vec3::Y * 0.0062, Vec3::Y);
        ring(m, CAST, foot, r - 0.0030, 0.0112, 0.0080, 0.0010, 24);
    }
    // One bolt between the unions holds the flanges of both.
    hex_bolt(m, STEEL, axis(PORTS + v(0.0, -0.0002, 0.0110), Vec3::Y), 0.0070, true);
    // Double clips. The one at the timing cover is bolted to its rim.
    let clip = RUBBER.with(M::SatinBlackPlastic);
    for t in [0.54, 0.78, 0.96] {
        let want = t * run;
        let mut s = 0.0;
        let i = (1..n).find(|&i| { s += mid[i].distance(mid[i - 1]); s > want }).unwrap();
        let k = (mid[i].distance(mid[i - 1]) - (s - want)) / mid[i].distance(mid[i - 1]);
        let [p, q] = [0, 1].map(|j: usize| lines[j][i - 1].lerp(lines[j][i], k));
        let along = (mid[i] - mid[i - 1]).normalize();
        let x = (p - q).normalize();
        bevel_box(m, clip, Mat4::from_cols(x.extend(0.0), along.cross(x).extend(0.0), along.extend(0.0), ((p + q) * 0.5).extend(1.0)), v(0.0410, 0.0220, 0.0120), 0.0020);
    }
    let i = mid.iter().rposition(|p| p.z < -1.3180).unwrap();
    let on = mid[i].lerp(mid[i + 1], (-1.3180 - mid[i].z) / (mid[i + 1].z - mid[i].z));
    let along = (mid[i + 1] - mid[i]).normalize();
    bevel_box(m, clip, frame(on, along, Vec3::Y), v(0.0400, 0.0400, 0.0120), 0.0030);
    let rim = v(0.2900, 0.5640, -1.3180);
    sweep(m, STEEL.with(M::HardwareBlackOxide), &[on - Vec3::X * 0.0170, rim], &rect(0.0140, 0.0030, 0.0006), Vec3::Z);
    BOOTS.into_iter().for_each(|p| boot(m, p));
}

/// Bellows round a line, bolted to the car: open towards the engine, its hollow ends at a dark floor.
fn boot(m: &mut MeshBuffer, at: Vec3) {
    let s = Surf::new(M::HoseRubber, PartId::MonocoqueStatic);
    let (inner, len, folds) = (0.0285, 0.0440, 4);
    let mut p = vec![v2(0.0, 0.0), v2(0.0400, 0.0), v2(0.0400, 0.0040), v2(0.0325, 0.0055)];
    p.extend((0..=folds * 4).map(|i| { let t = i as f32 / (folds * 4) as f32; v2(0.0320 + 0.0018 * (1.0 - (t * folds as f32 * TAU).cos()), 0.0070 + (len - 0.0090) * t) }));
    p.extend([v2(0.0315, len), v2(inner, len), v2(inner, 0.0040), v2(0.0, 0.0040)]);
    lathe(m, s, axis(at, -Vec3::Z), &p, 28);
    for k in 0..3 {
        let e = Vec2::from_angle(0.5 + k as f32 / 3.0 * TAU) * 0.0364;
        hex_bolt(m, s.with(M::HardwareZinc), axis(at + v(e.x, e.y, -0.0040), -Vec3::Z), 0.0050, false);
    }
}

/// Coolant of the alternator: from the thermostat's housing, and back into the hose of the right bank.
fn alternator_water(m: &mut MeshBuffer) {
    let r = 0.0085;
    let (y, z) = (PULLEYS[2].0.y - 0.0290, -1.5480);
    let feed = [v(-0.1660, y, z), v(-0.1660, y, -1.5720), v(-0.1540, 0.5280, -1.5890), v(-0.1400, 0.5500, -1.5840), v(-0.1290, 0.5670, -1.5620), v(-0.1220, 0.6240, -1.4460), v(-0.0760, 0.6530, -1.3960), v(-0.0400, 0.6530, -1.3620)];
    hose(m, RUBBER, &spline(&feed, PATH_STEP - 2), r);
    stub(m, CAST, feed[7], v(0.727, 0.0, 0.687), r, 0.0380);
    // The tee sits on the hose of `plumbing` where that runs level.
    let tee = v(-0.1300, 0.7374, -1.3340);
    let d = v(0.0, 0.66, 0.75);
    let end = tee - d * 0.0300;
    let back = [v(-0.1900, y, z), v(-0.1900, y, -1.5720), v(-0.1780, 0.5440, -1.5870), v(-0.1630, 0.5980, -1.5320), v(-0.1620, 0.6220, -1.4520), v(-0.1460, 0.6800, -1.3880), end - d * 0.0100, end];
    hose(m, RUBBER, &spline(&back, PATH_STEP - 2), r);
    stub(m, CAST, end, d, r, 0.0180);
    let along = v(-0.99, 0.13, 0.0);
    ring(m, CAST, axis(tee - along * 0.0150, along), 0.0160, 0.0186, 0.0300, 0.0010, ROUND_PIPE);
}

/// Main cable of the alternator: round its outer side and up to the main conduit behind the engine, which leads to the
/// battery on the right. The right flank of the block is no way: there the differential's outputs turn.
fn alternator_cable(m: &mut MeshBuffer) {
    let dark = RUBBER.with(M::SatinBlackPlastic);
    let post = v(PULLEYS[2].0.x + 0.0260, PULLEYS[2].0.y - 0.0120, -1.5310);
    // Boot over the lug on the post.
    extrude(m, dark, frame(post + Vec3::Z * 0.0050, -Vec3::Z, Vec3::Y), &hull(&[(v2(0.0, 0.0), 0.0095), (v2(0.0, -0.0200), 0.0076)], 28), &[], 0.0110, 0.0020);
    // Where it joins the conduit of `harness.rs`, under a moulded sleeve.
    let join = v(-0.2400, 0.8290, -1.2705);
    let way = [post - Vec3::Y * 0.0180, v(-0.1500, 0.4800, -1.5370), v(-0.2000, 0.4800, -1.5400), v(-0.2370, 0.5240, -1.5210), v(-0.2400, 0.7120, -1.3340), v(-0.2400, 0.7360, -1.2960), v(-0.2400, 0.7900, -1.2900), join];
    tube(m, RUBBER, &bend(&way, 0.0300, 5), 0.0060, 12);
    let along = v(-0.99, -0.07, 0.17);
    ring(m, dark, axis(join - along.normalize() * 0.0140, along), 0.0104, 0.0128, 0.0280, 0.0008, 20);
    let up = (join - way[6]).normalize();
    pin(m, dark, axis(join - up * 0.0240, up), 0.0082, 0.0160, 0.0010, 16);
}
