//! Cylinder heads, cam covers, coils and the timing covers at the tail end.
use super::loft::*;
use super::{bank, open, DECK_H, ROUND_LARGE};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::PI;
use glam::{Mat4, Vec2, Vec3};
use svj_core::crank::{cylinder_z, BORE_PITCH};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};
use svj_sim::powertrain::{CAM_HEIGHT, CAM_OFFSET};

/// Joint between head and cam cover, along the bore.
const SPLIT: f32 = 0.337;
/// Outer face of the exhaust port pads across the bank, and the port centre along the bore.
pub const PORT_X: f32 = 0.0975;
pub const PORT_H: f32 = 0.267;
/// Cam cover radius about the cam centres.
const COVER_R: f32 = 0.0378;
pub const HEAD_FRONT_Z: f32 = -0.622;
pub const HEAD_REAR_Z: f32 = -1.273;
/// Depth of the timing covers behind the heads. Bank B sits further back, so its cover is shallower
/// and both end just about where the lower cover does.
const CHEST: [f32; 2] = [0.074, 0.064];
/// Where the chains cross from the lower cover into the upper ones, both walls are left out.
const LOWER_COVER: (f32, f32) = (0.004, 0.0800);

/// Wall between cylinder `i − 1` and `i`, 0..=6.
fn wall_z(i: usize) -> f32 {
    cylinder_z(0) + (0.5 - i as f32) * BORE_PITCH
}

pub fn build(m: &mut MeshBuffer) {
    let mut c = MeshBuffer::default();
    head(&mut c);
    cover(&mut c);
    (0..6).for_each(|i| coil(&mut c, cylinder_z(i)));
    loom(&mut c);
    for b in 0..2 {
        m.append(&c, bank(b));
        let mut t = MeshBuffer::default();
        timing_cover(&mut t, CHEST[b]);
        let from = m.indices.len();
        m.append(&t, bank(b));
        let inner = lower_outline(-0.0030);
        let face = bank(b).w_axis.z + HEAD_REAR_Z - CHEST[b];
        open(m, from, |p, _| p.z > face + 0.0010 && within(&inner, p.truncate()));
    }
    lower_timing_cover(m);
}

fn head(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PartId::EngineCasing);
    let sec = |b: f32| {
        [
            (-0.088, DECK_H), (0.088, DECK_H), (0.0940 + b, 0.226), (0.0940 + b, 0.306), (0.1100, 0.319), (0.1100, SPLIT), (-0.1100, SPLIT), (-0.1100, 0.319), (-0.0930 - b, 0.302), (-0.0930 - b, 0.230),
        ]
    };
    let mut rows = vec![ring_at(&sec(0.0), HEAD_FRONT_Z)];
    for i in 0..6 {
        // Port pads stand proud of the flanks.
        for (dz, b) in [(0.0400, 0.0), (0.0360, 0.0035), (-0.0360, 0.0035), (-0.0400, 0.0)] {
            rows.push(ring_at(&sec(b), cylinder_z(i) + dz));
        }
    }
    rows.push(ring_at(&sec(0.0), HEAD_REAR_Z));
    let from = m.indices.len();
    solid(m, s, &rows, Facets::new(0.0040, 0.0020));
    open(m, from, |p, n| n.y.abs() > 0.99 && (p.y < DECK_H + 0.001 || p.y > SPLIT - 0.001) || (n.z < -0.9 && p.z < HEAD_REAR_Z + 0.001));
    // Head gasket edge.
    let gasket = m.indices.len();
    let g = [(-0.0895, DECK_H - 0.0006), (0.0895, DECK_H - 0.0006), (0.0895, DECK_H + 0.0008), (-0.0895, DECK_H + 0.0008)];
    solid(m, s.with(M::SteelDark), &[ring_at(&g, HEAD_FRONT_Z - 0.001), ring_at(&g, HEAD_REAR_Z + 0.001)], Facets::new(0.0003, 0.0003).step(1.0));
    open(m, gasket, |_, n| n.y.abs() > 0.9 || n.z < -0.9);
    for i in 0..7 {
        hex_bolt(m, s.with(M::HardwareZinc), axis(v(0.0942, 0.292, wall_z(i).clamp(HEAD_REAR_Z + 0.008, HEAD_FRONT_Z - 0.008)), Vec3::X), 0.0090, true);
    }
    // Lifting eye at the cabin end.
    let plate = hull(&[(v2(0.0, 0.0), 0.012), (v2(0.0, 0.040), 0.014)], 24);
    extrude(m, s.with(M::HardwareZinc), Mat4::from_translation(v(0.060, 0.330, HEAD_FRONT_Z + 0.0004)), &plate, &[circle(v2(0.0, 0.042), 0.0075, 24)], 0.0040, 0.0006);
}

/// Cover section: flange, exhaust cam arch, valley, intake cam arch. `r` is the arch radius.
fn cover_section(r: f32) -> Vec<(f32, f32)> {
    let arch = |side: f32| -> Vec<(f32, f32)> {
        (0..=6)
            .map(|k| {
                let a = (2.0 + 146.0 * k as f32 / 6.0).to_radians();
                (side * (CAM_OFFSET + r * a.cos()), CAM_HEIGHT + r * a.sin())
            })
            .collect()
    };
    let foot = CAM_OFFSET + r + 0.0002;
    let mut p = vec![(-0.1130, SPLIT + 0.0002), (0.1130, SPLIT + 0.0002), (0.1130, SPLIT + 0.0085), (foot, SPLIT + 0.0095)];
    p.extend(arch(1.0));
    p.extend([(0.0240, 0.3660), (-0.0240, 0.3660)]);
    p.extend(arch(-1.0).into_iter().rev());
    p.extend([(-foot, SPLIT + 0.0095), (-0.1130, SPLIT + 0.0085)]);
    p
}

fn cover(m: &mut MeshBuffer) {
    let s = Surf::new(M::MagnesiumWrinkleBlack, PartId::EngineCasing);
    let mut rows = vec![ring_at(&cover_section(COVER_R - 0.008), HEAD_FRONT_Z + 0.001), ring_at(&cover_section(COVER_R), HEAD_FRONT_Z - 0.007)];
    for i in 0..7 {
        for (dz, r) in [(0.0115, COVER_R), (0.0075, COVER_R + 0.0036), (-0.0075, COVER_R + 0.0036), (-0.0115, COVER_R)] {
            let z = wall_z(i) + dz;
            if z < HEAD_FRONT_Z - 0.010 && z > HEAD_REAR_Z + 0.004 {
                rows.push(ring_at(&cover_section(r), z));
            }
        }
    }
    rows.push(ring_at(&cover_section(COVER_R), HEAD_REAR_Z));
    let from = m.indices.len();
    solid(m, s, &rows, Facets::new(0.0045, 0.0018));
    open(m, from, |p, n| (n.y < -0.99 && p.y < SPLIT + 0.001) || (n.z < -0.9 && p.z < HEAD_REAR_Z + 0.001));

    let bolt = s.with(M::HardwareZinc);
    for i in 0..=12 {
        let z = (wall_z(0) - 0.008 - i as f32 * (6.0 * BORE_PITCH - 0.016) / 12.0).max(HEAD_REAR_Z + 0.006);
        for side in [-1.0f32, 1.0] {
            let at = axis(v(0.1085 * side, SPLIT + 0.0060, z), Vec3::Y);
            pin(m, s, at, 0.0068, 0.0068, 0.0012, 24);
            hex_bolt(m, bolt, shift(at, 0.0, 0.0, 0.0068), 0.0070, true);
        }
    }
    for i in 0..6 {
        // Bronze accent plate over each exhaust cam bay.
        let z = cylinder_z(i);
        let arch = Mat4::from_translation(v(CAM_OFFSET, CAM_HEIGHT, z - 0.0365));
        let plate = ring_profile(COVER_R - 0.0004, COVER_R + 0.0018, 0.0, 0.0730, 0.0007);
        lathe_arc(m, s.with(M::WheelBronzeSatin), arch, &plate, 20, 28f32.to_radians(), 112f32.to_radians());
        for k in [-1.0f32, 1.0] {
            let d = v(70f32.to_radians().cos(), 70f32.to_radians().sin(), 0.0);
            torx_bolt(m, bolt, axis(v(CAM_OFFSET, CAM_HEIGHT, z + 0.028 * k) + d * (COVER_R + 0.0016), d), 0.0044);
        }
    }
    // Oil filler neck on the exhaust arch, breather on the intake arch.
    let up = v(0.35, 0.937, 0.0);
    let neck = axis(v(CAM_OFFSET, CAM_HEIGHT, wall_z(6) + 0.006) + up * (COVER_R - 0.003), up);
    ring(m, s, neck, 0.0060, 0.0085, 0.0100, 0.0012, 28);
    pin(m, s.with(M::SatinBlackPlastic), shift(neck, 0.0, 0.0, 0.0090), 0.0095, 0.0070, 0.0014, 28);
    let up = v(-0.35, 0.937, 0.0);
    let port = axis(v(-CAM_OFFSET, CAM_HEIGHT, wall_z(0) - 0.045) + up * (COVER_R - 0.004), up);
    pin(m, s.with(M::AluminumMachined), port, 0.0080, 0.0110, 0.0010, 24);
}

/// Pencil coil: rubber boot, finned head, connector and its bolt.
fn coil(m: &mut MeshBuffer, z: f32) {
    let s = Surf::new(M::SatinBlackPlastic, PartId::EngineExternal);
    ring(m, s.with(M::RubberSeal), axis(v(0.0, 0.3640, z), Vec3::Y), 0.0080, 0.0185, 0.0060, 0.0020, 32);
    let body = Mat4::from_translation(v(0.0, 0.3780, z));
    bevel_box(m, s, body, Vec3::new(0.0340, 0.0180, 0.0480), 0.0030);
    for i in 0..5 {
        bevel_box(m, s, body * Mat4::from_translation(v(0.0, 0.0095, (i as f32 - 2.0) * 0.0080)), Vec3::new(0.0290, 0.0050, 0.0032), 0.0008);
    }
    // Ear with bolt towards the tail, plug towards the cabin.
    bevel_box(m, s, body * Mat4::from_translation(v(0.0, -0.0040, -0.0300)), Vec3::new(0.0170, 0.0080, 0.0160), 0.0020);
    hex_bolt(m, s.with(M::HardwareZinc), axis(v(0.0, 0.3780, z - 0.0315), Vec3::Y), 0.0080, true);
    bevel_box(m, s.with(M::InteriorPlastic), body * Mat4::from_translation(v(-0.0040, 0.0020, 0.0290)), Vec3::new(0.0170, 0.0120, 0.0160), 0.0016);
    bevel_box(m, s.with(M::AnodizedRed), body * Mat4::from_translation(v(-0.0040, 0.0084, 0.0310)), Vec3::new(0.0070, 0.0020, 0.0070), 0.0005);
}

/// Conduit with a branch to every coil.
fn loom(m: &mut MeshBuffer) {
    let s = Surf::new(M::HoseRubber, PartId::EngineExternal);
    let (x, y) = (-0.0225, 0.3800);
    let main: Vec<Vec3> = (0..=24).map(|i| v(x + 0.0012 * (i as f32 * 1.7).sin(), y + 0.0010 * (i as f32 * 2.3).cos(), -0.635 - i as f32 * 0.0258)).collect();
    tube(m, s, &main, 0.0048, 14);
    // A plug at either end, on a foot from the arch of the intake cam.
    for p in [main[0], main[24]] {
        bevel_box(m, s.with(M::InteriorPlastic), Mat4::from_translation(p), Vec3::new(0.0190, 0.0160, 0.0240), 0.0018);
        pin(m, s.with(M::HardwareBlackOxide), axis(p, v(-0.866, -0.5, 0.0)), 0.0045, 0.0165, 0.0, 12);
    }
    for i in 0..6 {
        let z = cylinder_z(i);
        tube(m, s, &spline(&[v(x, y, z + 0.016), v(x + 0.004, y + 0.006, z + 0.030), v(-0.008, y + 0.004, z + 0.042), v(-0.0040, y, z + 0.0365)], 6), 0.0026, 10);
        ring(m, s.with(M::SatinBlackPlastic), axis(v(x, y, z - 0.034), Vec3::Z), 0.0040, 0.0062, 0.0050, 0.0008, 20);
    }
}

/// Silver cover over the cam sprockets with one raised disc per cam.
/// Outline of the cover in the bank frame, mirrored in X or not: it is symmetrical.
fn upper_outline(grow: f32) -> Vec<Vec2> {
    let cams = [v2(CAM_OFFSET, CAM_HEIGHT), v2(-CAM_OFFSET, CAM_HEIGHT)];
    hull(&[(cams[0], 0.0530 + grow), (cams[1], 0.0530 + grow), (v2(0.0620, 0.2620), 0.0500 + grow), (v2(-0.0620, 0.2620), 0.0500 + grow)], 40)
}

/// The cover hugs the chain runs, reaches under the rear crown wheel, and stays narrow where the drop
/// gears sit beside it.
fn lower_outline(grow: f32) -> Vec<Vec2> {
    let right = [v2(0.0720, 0.1630), v2(0.0980, 0.2050), v2(0.0980, 0.3405), v2(0.2085, 0.4495), v2(0.0323, 0.5527)];
    let mut p = right.to_vec();
    p.push(v2(0.0, 0.5270));
    p.extend(right.iter().rev().map(|q| v2(-q.x, q.y)));
    let n = p.len();
    let grown: Vec<Vec2> = (0..n)
        .map(|i| {
            let (a, b) = ((p[i] - p[(i + n - 1) % n]).normalize(), (p[(i + 1) % n] - p[i]).normalize());
            let (na, nb) = (v2(a.y, -a.x), v2(b.y, -b.x));
            p[i] + (na + nb) * grow / (1.0 + na.dot(nb))
        })
        .collect();
    rounded(&grown, 0.018 + grow, 6)
}

fn timing_cover(m: &mut MeshBuffer, chest: f32) {
    let s = Surf::new(M::AluminumCast, PartId::EngineCasing);
    // Local +Z of the frame looks at the tail.
    let at = Mat4::from_translation(Vec3::Z * HEAD_REAR_Z) * Mat4::from_rotation_y(PI);
    let cams = [v2(CAM_OFFSET, CAM_HEIGHT), v2(-CAM_OFFSET, CAM_HEIGHT)];
    let shape = upper_outline;
    let from = m.indices.len();
    extrude(m, s, shift(at, 0.0, 0.0, -0.001), &shape(0.0065), &[], 0.0130, 0.0020);
    extrude(m, s, shift(at, 0.0, 0.0, 0.004), &shape(0.0), &[], chest - 0.004, 0.0070);
    // The flange is a rim round the wall of the cover.
    let inner = shape(-0.0010);
    open(m, from, |p, n| n.z > 0.9 || (p.z > HEAD_REAR_Z - 0.013 && within(&inner, v2(-p.x, p.y))));
    for c in cams {
        // Dome over the cam's wheel with a turned step round its crown.
        let dome = [(v2(0.0500, 0.0), 0.0), (v2(0.0470, 0.0060), 0.004), (v2(0.0440, 0.0105), 0.004), (v2(0.0405, 0.0112), 0.001), (v2(0.0390, 0.0138), 0.002), (v2(0.0200, 0.0150), 0.010), (v2(0.0, 0.0150), 0.0)];
        lathe(m, s, shift(at, c.x, c.y, chest - 0.0005), &fillet(&dome, 4, false), ROUND_LARGE);
        // Webs from the dome to the bolts at the rim.
        for a in [0.75f32, 1.45, 2.15] {
            let (e, x) = (v2(a.cos(), a.sin()), c.x.signum());
            let rib = [(0.0440, 0.0040), (0.0525, -0.0030)].map(|(r, z)| at.transform_point3(v(c.x + e.x * x * r, c.y + e.y * r, chest + z)));
            sweep(m, s, &rib, &rect(0.0070, 0.0080, 0.0020), at.transform_vector3(Vec3::Z));
        }
    }
    // The catalyst passes close by on the outboard side (local −X), the water pump in the vee.
    perimeter_bolts(m, s, at, &shape(0.0072), 14, chest * 0.55, |p| p.x.abs() > CAM_OFFSET + 0.030);
    for k in 0..3 {
        let x = (k as f32 - 1.0) * 0.022;
        sweep(m, s, &[at.transform_point3(v(x, 0.262, chest)), at.transform_point3(v(x * 0.6, 0.300, chest))], &rect(0.0040, 0.0050, 0.0010), at.transform_vector3(Vec3::Z));
    }
}

fn within(outline: &[Vec2], p: Vec2) -> bool {
    let n = outline.len();
    (0..n).filter(|&i| {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)
    }).count() % 2 == 1
}

/// Bosses with bolts spaced evenly along an outline.
fn perimeter_bolts(m: &mut MeshBuffer, s: Surf, at: Mat4, rim: &[Vec2], count: usize, h: f32, skip: impl Fn(Vec2) -> bool) {
    let n = rim.len();
    let total: f32 = (0..n).map(|i| rim[i].distance(rim[(i + 1) % n])).sum();
    let step = total / count as f32;
    let (mut next, mut run) = (step * 0.4, 0.0);
    for i in 0..n {
        let (a, b) = (rim[i], rim[(i + 1) % n]);
        let l = a.distance(b);
        while next < run + l {
            let p = a.lerp(b, (next - run) / l);
            next += step;
            if skip(p) {
                continue;
            }
            pin(m, s, shift(at, p.x, p.y, 0.004), 0.0088, h, 0.0020, 24);
            hex_bolt(m, s.with(M::HardwareZinc), shift(at, p.x, p.y, 0.004 + h), 0.0085, true);
        }
        run += l;
    }
}

/// Central cover between the banks, round the crank nose.
fn lower_timing_cover(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PartId::EngineCasing);
    let at = Mat4::from_translation(Vec3::Z * (super::block::REAR_Z + 0.001)) * Mat4::from_rotation_y(PI);
    let shape = lower_outline;
    let from = m.indices.len();
    extrude(m, s, at, &shape(0.006), &[], 0.0110, 0.0020);
    extrude(m, s, shift(at, 0.0, 0.0, LOWER_COVER.0), &shape(0.0), &[], LOWER_COVER.1, 0.0080);
    let inner = shape(-0.0010);
    open(m, from, |p, n| n.z > 0.9 || (p.z > super::block::REAR_Z - 0.011 && within(&inner, v2(-p.x, p.y))));
    let seal = [(v2(0.0520, 0.0), 0.0), (v2(0.0520, 0.0040), 0.0015), (v2(0.0360, 0.0060), 0.002), (v2(0.0, 0.0060), 0.0)];
    lathe(m, s, shift(at, 0.0, 0.300, 0.0835), &fillet(&seal, 3, false), ROUND_LARGE);
    perimeter_bolts(m, s, at, &shape(0.0), 16, 0.040, |p| p.y > 0.52);
    let above = upper_outline(-0.0030);
    let face = super::block::REAR_Z + 0.001 - LOWER_COVER.0 - LOWER_COVER.1;
    for b in 0..2 {
        let to_bank = bank(b).inverse();
        open(m, from, |p, _| p.z > face + 0.0010 && within(&above, to_bank.transform_point3(p).truncate()));
    }
}
