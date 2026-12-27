//! CFRP tub: floor with box sills, tunnel, two bulkheads, roof frame; bolted black frames that
//! carry the suspension, the engine and the nose. Owner: worker-engine-monocoque.
//!
//! The tunnel skins are a part of their own, `TubTunnel`, so that "See inside" shows the gearbox in them; the carbon is
//! `Tub`, the frames bolted to it `MonocoqueStatic`: they stay when the body goes.
mod nose;
mod rear;
mod sheet;
mod shell;

use crate::engine_bay::{both_sides, loft::*};
use crate::hardware::*;
use crate::{door_opening as opening, MeshBuffer};
use core::f32::consts::PI;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::{v, CornerHardpoints, FRONT, REAR, STEERING_AXIS, STEERING_WHEEL};
use svj_core::{MaterialId as M, PartId};

const PART: PartId = PartId::Tub;
const CARBON: Surf = Surf { mat: M::MonocoqueCarbonMatte, part: PART };

/// Outer wall of the sill by Z and its top behind the door opening. The door jamb of the body stands on its tail end; the
/// inner wall, the top along the opening and the climb into the hinge pillar come from `door_opening`.
const SILL: [(f32, f32, f32); 6] = [(-0.606, 0.688, 0.368), (-0.460, 0.746, 0.368), (-0.360, 0.768, 0.366), (-0.100, OUTER - opening::shift(-0.100), opening::TUB_TOP), (0.850, OUTER, opening::TUB_TOP), (0.926, 0.842, opening::TUB_TOP)];
/// Outer wall at the front corner of the opening; behind it the wall follows `door_opening::shift`.
const OUTER: f32 = 0.8560;
/// Glossy powder coat of the frames bolted to the tub.
const FRAME: M = M::GlossBlack;
const FLOOR: [f32; 2] = [0.1280, 0.1650];
/// The floor starts here; the tunnel skin stands beside it.
const FLOOR_X: f32 = 0.1680;
/// Tunnel by Z: half width at the foot, at Y 0.205, at Y 0.300 and at the shoulder, half width of the roof, height of shoulder
/// and roof. Beside the seats it runs close round the gearbox, whose flanges reach out to X 0.130.
const TUNNEL: [[f32; 8]; 10] = [
    [-0.6120, 0.1650, 0.1625, 0.1605, 0.1580, 0.1180, 0.4200, 0.4720],
    [-0.4200, 0.1610, 0.1585, 0.1568, 0.1540, 0.1150, 0.4100, 0.4640],
    [-0.3900, 0.1605, 0.1550, 0.1520, 0.1460, 0.1110, 0.4090, 0.4635],
    [-0.3000, 0.1600, 0.1392, 0.1346, 0.1255, 0.1050, 0.4080, 0.4625],
    [0.0800, 0.1590, 0.1392, 0.1346, 0.1255, 0.1050, 0.4050, 0.4580],
    [0.2400, 0.1590, 0.1392, 0.1335, 0.1310, 0.0950, 0.3200, 0.3620],
    [0.3300, 0.1580, 0.1392, 0.1335, 0.1310, 0.0950, 0.3190, 0.3600],
    [0.4300, 0.1550, 0.1525, 0.1500, 0.1480, 0.0950, 0.3180, 0.3585],
    [0.7400, 0.1550, 0.1525, 0.1500, 0.1480, 0.0950, 0.3150, 0.3560],
    [1.0420, 0.1610, 0.1585, 0.1560, 0.1540, 0.1050, 0.3250, 0.3700],
];
/// Behind the engine only the front skin of the rear bulkhead stands, `REAR_SKIN` thick: heads and plenum
/// reach right up to it. Below them and beside them it has its full depth.
const REAR_WALL: [f32; 2] = [-0.6100, -0.5640];
const REAR_SKIN: f32 = 0.0140;
const RECESS: Vec2 = v2(0.4950, 0.4080);
/// The wall behind the pedals, measured in photographs of the footwells, and its half width.
const FRONT_WALL: [f32; 2] = [1.0100, 1.0340];
const FRONT_HALF: f32 = 0.5820;
/// Beside it the wall slants back to the sill, just behind the reach of the inside tyre at full lock (`SWEEP` in
/// `body::flank::under`): X, its inner face, its outer face.
const FRONT_SLANT: [[f32; 3]; 6] = [[0.5700, 1.0120, 1.0300], [0.6120, 1.0100, 1.0200], [0.6600, 0.9820, 0.9920], [0.7000, 0.9600, 0.9700], [0.7400, 0.9370, 0.9470], [0.7720, 0.9180, 0.9280]];
/// Beam over the mouth of the footwell, and height of the roof over the pedals.
const FRONT_FRAME: [f32; 2] = [0.9110, 0.9350];
const FRONT_ROOF: [f32; 2] = [0.6520, 0.6600];

/// Inner face of the tub's front wall at `x`.
pub fn front_wall(x: f32) -> f32 {
    let w = FRONT_SLANT.windows(2).find(|w| x <= w[1][0]).unwrap_or(&FRONT_SLANT[4..]);
    (w[0][1] + (w[1][1] - w[0][1]) * (x - w[0][0]) / (w[1][0] - w[0][0])).min(FRONT_WALL[0])
}

pub fn build(m: &mut MeshBuffer) {
    let (mut half, mut frames) = (MeshBuffer::default(), MeshBuffer::default());
    floor_and_sill(&mut half);
    roof_side(&mut half);
    rear_frame(&mut frames);
    front_frame(&mut frames);
    nose::build(&mut half);
    rear::build(&mut half, rail_end(REAR.upper_inboard, false));
    both_sides(m, &half);
    let mut bolted = MeshBuffer::default();
    both_sides(&mut bolted, &frames);
    nose_beam(&mut bolted);
    bolted.set_part(PartId::MonocoqueStatic);
    m.append(&bolted, Mat4::IDENTITY);
    tunnel(m);
    rear_bulkhead(m);
    front_bulkhead(m);
    shell::build(m);
    nose::cross_member(m);
}

fn floor_and_sill(m: &mut MeshBuffer) {
    let outer = |z: f32| {
        if (-0.100..0.850).contains(&z) {
            return OUTER - opening::shift(z);
        }
        let i = SILL.windows(2).position(|w| z <= w[1].0).unwrap_or(SILL.len() - 2);
        let (a, b) = (SILL[i], SILL[i + 1]);
        a.1 + (b.1 - a.1) * ((z - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
    };
    let wall = |z: f32| opening::inner(z, FRONT_FRAME[0]);
    // The floor runs into the sills, flat: the board behind the pedals is trim.
    let rows: Vec<Vec<Vec3>> = [-0.606, -0.460, -0.360, -0.250, -0.160, -0.100, 0.0, 0.100, 0.200, 0.300, 0.400, 0.500, 0.600, 0.700, 0.850, 0.907, 0.926]
        .map(|z| {
            let x = wall(z) + 0.012;
            ring_at(&[(FLOOR_X, FLOOR[0]), (x, FLOOR[0]), (x, FLOOR[1]), (FLOOR_X, FLOOR[1])], z)
        })
        .to_vec();
    solid(m, CARBON, &rows, Facets::new(0.0060, 0.0600).step(0.05));
    // Hollow of the sill, one section after the other round the front corner of the door opening.
    let level = |z: f32, top: f32| opening::Place { at: Vec2::new(z, top + opening::TUB), out: Vec2::new(0.0, -1.0) };
    let mut places: Vec<opening::Place> = SILL[..3].iter().map(|s| level(s.0, s.2)).collect();
    // Two more where the inner wall bends, or the straight line between them comes through the lining.
    places.extend([level(-0.250, 0.3580), level(-0.160, 0.3510)]);
    places.extend(opening::places(&[-0.100, 0.0, 0.100, 0.200, 0.300, 0.400, 0.500, 0.580], 8, 2));
    places.push(opening::towards(0.926, FLOOR[0]));
    places.sort_by(|a, b| (a.at.x + a.at.y).total_cmp(&(b.at.x + b.at.y)));
    let rows: Vec<Vec<Vec3>> = places
        .iter()
        .map(|q| {
            let end = q.reach(0.926, FLOOR[0]);
            let deep = end - opening::TUB;
            // Distances from the top and from the foot, both shorter where the section is.
            let (top, foot) = (|d: f32| opening::TUB + d.min(deep * d / 0.150), |d: f32| end - d.min(deep * d / 0.260));
            let lean = |p: Vec3| Vec3::new(p.x - opening::lean(p.y), p.y, p.z);
            let out = |x: f32, d: f32| { let p = q.p(0.0, d); lean(Vec3::new(outer(p.z) - x, p.y, p.z)) };
            let inn = |x: f32, d: f32| { let p = q.p(0.0, d); lean(Vec3::new(wall(p.z) + x, p.y, p.z)) };
            vec![
                out(0.050, end), out(0.006, foot(0.0280)), out(0.0, foot(0.1020)), out(0.004, top(0.0700)), out(0.030, top(0.0060)), out(0.054, top(0.0)),
                inn(0.024, top(0.0)), inn(0.004, top(0.0200)), inn(-0.008, foot(0.1020)), inn(-0.020, foot(0.0440)), inn(-0.022, foot(0.0190)), inn(-0.030, end),
            ]
        })
        .collect();
    solid(m, CARBON, &rows, Facets::new(0.0100, 0.0300).step(0.05));

    // Raised field along the outer wall, with the holes for the skirt.
    let mut field = MeshBuffer::default();
    let side = frame(v(0.8546, 0.2700, 0.4100), Vec3::X, Vec3::Y);
    extrude(&mut field, CARBON, side, &rounded(&[v2(-0.480, -0.060), v2(0.130, -0.060), v2(0.130, 0.048), v2(-0.480, 0.048)], 0.024, 6), &[], 0.0050, 0.0022);
    for i in 0..4 {
        let f = shift(side, -0.4500 + 0.180 * i as f32, -0.0060, 0.0048);
        ring(&mut field, CARBON.with(M::AluminumMachined), f, 0.0042, 0.0090, 0.0014, 0.0004, 24);
        pin(&mut field, CARBON.with(M::MatteBlackCavity), f, 0.0043, 0.0004, 0.0, 16);
    }
    opening::bend(&mut field, |p| opening::shift(p.z));
    m.append(&field, Mat4::IDENTITY);

    // Seat cross members with bonded inserts.
    for z in [-0.300, 0.080] {
        let sec = |x: f32| [v(x, FLOOR[1] - 0.004, z - 0.040), v(x, FLOOR[1] + 0.030, z - 0.030), v(x, FLOOR[1] + 0.030, z + 0.030), v(x, FLOOR[1] - 0.004, z + 0.040)].to_vec();
        solid(m, CARBON, &[sec(FLOOR_X + 0.001), sec(0.5750)], Facets::new(0.0080, 0.0080).step(0.10));
        for x in [0.225, 0.515] {
            insert(m, v(x, FLOOR[1] + 0.0298, z), Vec3::Y, 0.0130);
        }
    }
    // Footrest inserts and jacking point under the sill.
    for x in [0.230, 0.420] {
        insert(m, v(x, FLOOR[1] - 0.0002, 0.560), Vec3::Y, 0.0100);
    }
    for z in [-0.250, 0.480] {
        let f = axis(v(0.740 - opening::shift(z), FLOOR[0] + 0.0010, z), -Vec3::Y);
        ring(m, CARBON.with(M::AluminumMachined), f, 0.0130, 0.0320, 0.0070, 0.0015, 40);
        pin(m, CARBON.with(M::MatteBlackCavity), f, 0.0132, 0.0030, 0.0, 28);
    }
}

/// Threaded aluminium insert bonded into the laminate, with its bolt.
fn insert(m: &mut MeshBuffer, p: Vec3, n: Vec3, r: f32) {
    let s = CARBON.with(M::AluminumMachined);
    let f = axis(p, n);
    lathe(m, s, f, &fillet(&[(v2(r + 0.0050, -0.001), 0.0), (v2(r + 0.0040, 0.0020), 0.0008), (v2(r - 0.001, 0.0030), 0.0008), (v2(0.0, 0.0030), 0.0)], 2, false), 32);
    hex_bolt(m, s.with(M::HardwareBlackOxide), shift(f, 0.0, 0.0, 0.0028), r * 0.95, true);
}

fn tunnel(m: &mut MeshBuffer) {
    let s = Surf::new(M::MonocoqueCarbonMatte, PartId::TubTunnel);
    let rows: Vec<Vec<Vec3>> = TUNNEL
        .iter()
        .map(|&[z, foot, low, mid, wide, sw, shoulder, roof]| {
            let half = [(foot, FLOOR[0] + 0.004), (foot - 0.0010, FLOOR[1]), (low, 0.2050), (mid, 0.3000), (wide, shoulder), (sw, roof)];
            half.iter().map(|&(x, y)| v(x, y, z)).chain(half.iter().rev().map(|&(x, y)| v(-x, y, z))).collect()
        })
        .collect();
    panel(m, s, &rows, Facets::new(0.0120, 0.0350).step(0.04), 0.0030, Vec3::Y);
    // Access panel over the actuators of the gearbox.
    let lid = Mat4::from_translation(v(0.0, 0.4603, -0.1300)) * Mat4::from_rotation_x(-PI * 0.5 + 0.012);
    let outline = rounded(&[v2(-0.085, -0.150), v2(0.085, -0.150), v2(0.085, 0.150), v2(-0.085, 0.150)], 0.020, 5);
    extrude(m, s.with(M::CarbonTwillSatin), lid, &outline, &[], 0.0050, 0.0014);
    for (x, y) in [(-0.072, -0.137), (0.072, -0.137), (-0.072, 0.0), (0.072, 0.0), (-0.072, 0.137), (0.072, 0.137)] {
        socket_bolt(m, s.with(M::HardwareBlackOxide), shift(lid, x, y, 0.0048), 0.0040);
    }
}

/// Arch over the tunnel for a wall, from the left foot over the top to the right one.
fn mouth(w: f32, shoulder: f32, sw: f32, roof: f32, foot: f32) -> [(Vec2, f32); 6] {
    [(v2(w, foot), 0.0), (v2(w, shoulder), 0.020), (v2(sw, roof), 0.020), (v2(-sw, roof), 0.020), (v2(-w, shoulder), 0.020), (v2(-w, foot), 0.0)]
}

fn rear_bulkhead(m: &mut MeshBuffer) {
    let mut o = vec![(v2(-0.650, FLOOR[0] + 0.004), 0.020), (v2(-0.686, 0.180), 0.020), (v2(-0.682, 0.3600), 0.030), (v2(-0.636, 0.5000), 0.080), (v2(-0.560, 0.8300), 0.030), (v2(-0.530, 0.8560), 0.020)];
    o.extend(o.clone().iter().rev().map(|&(p, r)| (v2(-p.x, p.y), r)));
    o.extend(mouth(0.1650, 0.4210, 0.1190, 0.4730, FLOOR[0] + 0.004));
    let outline = fillet(&o, 5, true);
    extrude(m, CARBON, Mat4::from_translation(Vec3::Z * (REAR_WALL[1] - REAR_SKIN)), &outline, &[], REAR_SKIN, 0.0050);
    let mut deep = vec![(v2(-0.650, FLOOR[0] + 0.004), 0.020), (v2(-0.686, 0.180), 0.020), (v2(-0.682, 0.3600), 0.030), (v2(-0.636, 0.5000), 0.040), (v2(-0.6050, 0.6200), 0.020), (v2(-RECESS.x, 0.6200), 0.014), (v2(-RECESS.x, RECESS.y), 0.024)];
    // The recess ends right and left of the tunnel's mouth.
    deep.push((v2(-0.1950, RECESS.y), 0.010));
    deep.extend(deep.clone().iter().rev().map(|&(p, r)| (v2(-p.x, p.y), r)));
    let mut halves: Vec<(Vec2, f32)> = deep[..8].to_vec();
    halves.push((v2(-0.1650, RECESS.y - 0.020), 0.006));
    halves.push((v2(-0.1650, FLOOR[0] + 0.004), 0.0));
    for side in [1.0f32, -1.0] {
        let mut half: Vec<(Vec2, f32)> = halves.iter().map(|&(p, r)| (v2(p.x * side, p.y), r)).collect();
        if side > 0.0 {
            half.reverse();
        }
        extrude(m, CARBON, Mat4::from_translation(Vec3::Z * REAR_WALL[0]), &fillet(&half, 5, true), &[], REAR_WALL[1] - REAR_WALL[0] - 0.0060, 0.0080);
    }
    // Raised fields on both faces, the lay-up steps of the sandwich panel.
    for (z, turn) in [(REAR_WALL[0], PI), (REAR_WALL[1], 0.0)] {
        let f = Mat4::from_translation(Vec3::Z * z) * Mat4::from_rotation_y(turn);
        for side in [-1.0f32, 1.0] {
            let low = [v2(0.215, 0.200), v2(0.560, 0.200), v2(0.560, 0.380), v2(0.215, 0.380)].map(|p| v2(p.x * side, p.y));
            extrude(m, CARBON, shift(f, 0.0, 0.0, -0.002), &rounded(&low, 0.026, 5), &[], 0.0060, 0.0022);
            if turn > 0.0 {
                continue;
            }
            let field = [v2(0.215, 0.520), v2(0.560, 0.520), v2(0.510, 0.800), v2(0.215, 0.800)].map(|p| v2(p.x * side, p.y));
            extrude(m, CARBON, shift(f, 0.0, 0.0, -0.002), &rounded(&field, 0.030, 5), &[], 0.0060, 0.0022);
        }
        if turn > 0.0 {
            continue;
        }
        let middle = [v2(-0.170, 0.530), v2(0.170, 0.530), v2(0.170, 0.800), v2(-0.170, 0.800)];
        extrude(m, CARBON, shift(f, 0.0, 0.0, -0.002), &rounded(&middle, 0.030, 5), &[], 0.0060, 0.0022);
    }
    // Harness bar brackets on the cabin side.
    for x in [-0.480, -0.260, 0.260, 0.480] {
        insert(m, v(x, 0.8280, REAR_WALL[1] - 0.0002), Vec3::Z, 0.0100);
    }
}

/// The outline, counter-clockwise.
fn turned(mut o: Vec<Vec2>) -> Vec<Vec2> {
    if area(&o) < 0.0 {
        o.reverse();
    }
    o
}

fn front_bulkhead(m: &mut MeshBuffer) {
    let (w, foot, [under, roof]) = (FRONT_HALF, FLOOR[0] + 0.004, FRONT_ROOF);
    let beam = [v2(-0.585, roof - 0.002), v2(0.585, roof - 0.002), v2(0.520, 0.7000), v2(-0.520, 0.7000)];
    extrude(m, CARBON, Mat4::from_translation(Vec3::Z * FRONT_FRAME[0]), &rounded(&beam, 0.010, 4), &[], FRONT_FRAME[1] - FRONT_FRAME[0], 0.0060);
    // Slanted walls, and floor and roof up to them. Local y runs to the tail.
    let level = |y: f32| Mat4::from_cols(Vec3::X.extend(0.0), (-Vec3::Z).extend(0.0), Vec3::Y.extend(0.0), (Vec3::Y * y).extend(1.0));
    let inside: Vec<Vec2> = FRONT_SLANT[1..5].iter().map(|p| v2(p[0], -p[1] - 0.0040)).collect();
    for side in [1.0f32, -1.0] {
        let rows: Vec<Vec<Vec3>> = FRONT_SLANT.iter().map(|&[x, near, far]| [(foot, near), (0.6900, near), (0.6900, far), (foot, far)].map(|(y, z)| v(x * side, y, z)).to_vec()).collect();
        solid(m, CARBON, &rows, Facets::new(0.0020, 0.0300).step(0.05));
        let mut floor = vec![v2(FLOOR_X, -0.9200), v2(0.7650, -0.9200)];
        floor.extend(inside.iter().rev());
        floor.push(v2(FLOOR_X, -FRONT_WALL[0] - 0.0040));
        extrude(m, CARBON, level(FLOOR[0]), &turned(floor.iter().map(|p| v2(p.x * side, p.y)).collect()), &[], FLOOR[1] - FLOOR[0], 0.0010);
    }
    let mut lid = vec![v2(0.7100, 0.0100 - FRONT_FRAME[1]), inside[2], inside[1], inside[0]];
    lid.extend(lid.clone().iter().rev().map(|p| v2(-p.x, p.y)));
    extrude(m, CARBON, level(under), &turned(lid), &[], roof - under, 0.0010);
    let mut o = vec![(v2(-w, foot), 0.010), (v2(-w, roof), 0.010), (v2(w, roof), 0.010), (v2(w, foot), 0.010)];
    o.extend(mouth(0.1610, 0.3260, 0.1060, 0.3710, foot));
    let outline = fillet(&o, 5, true);
    // The steering column passes through a sealed hole.
    let along = (FRONT_WALL[1] - STEERING_WHEEL.z) / STEERING_AXIS.z;
    let column = (STEERING_WHEEL + STEERING_AXIS * along).truncate();
    extrude(m, CARBON, Mat4::from_translation(Vec3::Z * FRONT_WALL[0]), &outline, &[circle(column, 0.0400, 40)], FRONT_WALL[1] - FRONT_WALL[0], 0.0060);
    let f = Mat4::from_translation(column.extend(FRONT_WALL[0] - 0.0010));
    ring(m, CARBON.with(M::AluminumMachined), shift(f, 0.0, 0.0, FRONT_WALL[1] - FRONT_WALL[0] - 0.001), 0.0360, 0.0540, 0.0060, 0.0014, 48);
    ring(m, CARBON.with(M::RubberSeal), shift(f, 0.0, 0.0, 0.0080), 0.0150, 0.0398, 0.0120, 0.0030, 40);
    for i in 0..4 {
        let e = Vec2::from_angle((i as f32 + 0.5) * PI * 0.5) * 0.0475;
        socket_bolt(m, CARBON.with(M::HardwareZinc), shift(f, e.x, e.y, FRONT_WALL[1] - FRONT_WALL[0] + 0.0048), 0.0034);
    }
    for (x0, x1, y0, y1) in [(-0.505, -0.200, 0.215, 0.360), (0.200, 0.505, 0.215, 0.360), (-0.505, -0.030, 0.500, 0.640), (0.030, 0.310, 0.500, 0.640), (0.450, 0.505, 0.500, 0.640)] {
        let field = rounded(&[v2(x0, y0), v2(x1, y0), v2(x1, y1), v2(x0, y1)], 0.026, 5);
        extrude(m, CARBON, Mat4::from_translation(Vec3::Z * (FRONT_WALL[1] - 0.002)), &field, &[], 0.0060, 0.0022);
    }
    // Master cylinder pad ahead of the pedals, and cowl beam between the pillars.
    bevel_box(m, CARBON.with(M::AluminumMachined), Mat4::from_translation(v(0.2550, 0.4300, FRONT_WALL[1] + 0.0025)), Vec3::new(0.0900, 0.0720, 0.0080), 0.0020);
    for (x, y) in [(-0.034, -0.026), (0.034, -0.026), (-0.034, 0.026), (0.034, 0.026)] {
        hex_bolt(m, CARBON.with(M::HardwareZinc), Mat4::from_translation(v(0.2550 + x, 0.4300 + y, FRONT_WALL[1] + 0.0065)), 0.0090, true);
    }
    // Its ends stay clear of the ducts of the outer vents.
    let sec = |x: f32, y: f32| [v(x, y - 0.034, 0.840), v(x, y + 0.004, 0.830), v(x, y + 0.014, 0.884), v(x, y, 0.928), v(x, y - 0.034, 0.922)].to_vec();
    solid(m, CARBON, &[sec(-0.590, 0.691), sec(-0.300, 0.704), sec(0.300, 0.704), sec(0.590, 0.691)], Facets::new(0.0090, 0.0400).step(0.06));
}

/// Hollow-section member of the roof frame along a spline.
fn member(m: &mut MeshBuffer, p: &[Vec3], w: f32, t: f32, up: Vec3) {
    sweep(m, CARBON, &spline(p, 8), &rounded(&[v2(-w * 0.5, -t * 0.5), v2(w * 0.5, -t * 0.5), v2(w * 0.38, t * 0.5), v2(-w * 0.38, t * 0.5)], t * 0.32, 4), up);
}

fn roof_side(m: &mut MeshBuffer) {
    // The frame opens into a triangle round the corner glass: a leg along the windscreen, an upright behind the glass,
    // and a tie under the dash from the foot of the leg back to the hinge pillar.
    let leg = [v(0.7750, 0.7700, 1.2200), v(0.7550, 0.8050, 1.1500), v(0.7300, 0.8420, 1.0500), v(0.7000, 0.8820, 0.9500), v(0.6800, 0.9220, 0.8500), v(0.6720, 0.9550, 0.7500), v(0.6480, 0.9560, 0.6900)];
    member(m, &leg, 0.0450, 0.0260, v(0.45, 0.89, 0.0));
    // Flat enough for the slim bar the photographs show (`cockpit::trim::divider`), then under the leather, outside the outer
    // vent of the dash.
    let upright = [v(0.6900, 0.9300, 0.7900), v(0.7270, 0.9000, 0.8120), v(0.7665, 0.8600, 0.8120), v(0.7970, 0.8200, 0.8120), v(0.8220, 0.7800, 0.8160), v(0.8340, 0.7430, 0.8290), v(0.8310, 0.7080, 0.8520), v(0.8240, 0.7000, 0.9050), v(0.8210, 0.7040, 0.9600), v(0.8120, 0.7020, 1.0250), v(0.7900, 0.6960, 1.0550), v(0.7500, 0.6700, 1.0100), v(0.7140, 0.6450, 0.9180)];
    member(m, &upright, 0.0240, 0.0100, v(0.80, 0.50, 0.0));
    member(m, &[v(0.7740, 0.7620, 1.2150), v(0.7700, 0.7360, 1.1400), v(0.7500, 0.6900, 1.0500), v(0.7120, 0.6500, 0.9200)], 0.0400, 0.0240, v(0.45, 0.89, 0.0));
}

/// End of a rail of the suspension's side frames, `rear` or front end, with the outward direction.
/// The same construction as in `suspension::side_brackets`.
fn rail_end(p: [Vec3; 2], tailward: bool) -> (Vec3, Vec3) {
    let (a, b) = if (p[0].z < p[1].z) == tailward { (p[0], p[1]) } else { (p[1], p[0]) };
    let d = (a - b).normalize();
    (a - Vec3::X * 0.0660 + d * 0.050, d)
}

/// Black square tube with a bolted plate at either end.
fn frame_rail(m: &mut MeshBuffer, p: &[Vec3], ends: [Vec3; 2], w: f32, h: f32, plate: [f32; 2]) {
    let s = CARBON.with(FRAME);
    // Both ends run straight into their plates.
    let last = p.len() - 1;
    let mut path = vec![p[0] - ends[0] * 0.0030, p[0] - ends[0] * 0.0350];
    path.extend(&p[1..last]);
    path.extend([p[last] - ends[1] * 0.0320, p[last] - ends[1] * 0.0030]);
    let path = bend(&path, 0.028, 6);
    sweep(m, s, &path, &rect(w, h, 0.0060), Vec3::Y);
    for (q, n, size) in [(p[0], ends[0], plate[0]), (p[p.len() - 1], ends[1], plate[1])] {
        let f = frame(q - n * 0.0080, n, Vec3::Y);
        let half = size * 0.5;
        extrude(m, s, f, &rounded(&[v2(-half, -half), v2(half, -half), v2(half, half), v2(-half, half)], 0.008, 4), &[], 0.0080, 0.0014);
        // Bolts are driven from the rail's side.
        let back = f * Mat4::from_rotation_y(PI);
        for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            hex_bolt(m, s.with(M::HardwareZinc), shift(back, x * (half - 0.0100), y * (half - 0.0100), 0.0), 0.0085, true);
        }
        // Weld bead round the root.
        let bead = rect(w + 0.0060, h + 0.0060, 0.0080);
        extrude(m, s, shift(back, 0.0, 0.0, -0.001), &bead, &[], 0.0040, 0.0028);
    }
}

fn rear_frame(m: &mut MeshBuffer) {
    let (up, d_up) = rail_end(REAR.upper_inboard, false);
    let (lo, d_lo) = rail_end(REAR.lower_inboard, false);
    let wall = REAR_WALL[0];
    // Upper rail passes outside the headers, then cuts in behind them to the wishbone frame.
    let a = up + d_up * 0.0001;
    frame_rail(m, &[v(0.5700, 0.4300, wall + 0.0004), v(0.5560, 0.4220, a.z + 0.1450), a], [Vec3::Z, -d_up], 0.0340, 0.0440, [0.0900, 0.0620]);
    let b = lo + d_lo * 0.0001;
    frame_rail(m, &[v(0.3100, 0.1960, wall - 0.0036), v(0.2960, 0.1920, -0.8600), b + d_lo * 0.090, b], [Vec3::Z, -d_lo], 0.0400, 0.0440, [0.0860, 0.0640]);
    tail_frame(m);
    // Pedestal under the engine mount.
    let s = CARBON.with(FRAME);
    // The disc stays clear of the mount while the engine rolls; the stud stands in the rubber.
    let top = v(0.2160, 0.2510, -0.8850);
    let foot = v(0.2620, 0.1980, -0.8850);
    sweep(m, s, &[foot, top - Vec3::Y * 0.0300 + Vec3::X * 0.006], &rect(0.0440, 0.0200, 0.0040), Vec3::Z.cross(foot - top).normalize());
    lathe(m, s, axis(top - Vec3::Y * 0.0380, Vec3::Y), &fillet(&[(v2(0.0, 0.0), 0.0), (v2(0.0260, 0.0), 0.003), (v2(0.0290, 0.0320), 0.003), (v2(0.0250, 0.0370), 0.001), (v2(0.0082, 0.0370), 0.001), (v2(0.0082, 0.0870), 0.001), (v2(0.0, 0.0870), 0.0)], 3, false), 40);
}

/// Uprights under the tail beam of the bay and the rails that tie them to the suspension frame. The
/// oil tank stands between the rails, the coolers hang on the uprights.
fn tail_frame(m: &mut MeshBuffer) {
    let s = CARBON.with(FRAME);
    let (x, z) = (0.4500, -1.8530);
    let foot = 0.3000;
    sweep(m, s, &[v(x, foot - 0.0180, z), v(x, 0.6860, z)], &rect(0.0360, 0.0360, 0.0050), Vec3::Z);
    bevel_box(m, s, Mat4::from_translation(v(x, 0.6869, z)), Vec3::new(0.0760, 0.0060, 0.0360), 0.0010);
    // Half of the lower cross tube; its mirror image meets it in the middle.
    sweep(m, s, &[v(0.0, foot, z), v(x, foot, z)], &rect(0.0320, 0.0320, 0.0050), Vec3::Y);
    let rail = [v(0.2150, 0.1980, -1.6243), v(0.2150, 0.1980, -1.7050), v(0.2150, 0.2960, -1.8180), v(0.2150, 0.2990, -1.8400)];
    sweep(m, s, &bend(&rail, 0.0280, 6), &rect(0.0280, 0.0260, 0.0045), Vec3::Y);
    // Gusset in the corner and the bolts of the upper plate.
    let g = Mat4::from_translation(v(x - 0.0160, foot + 0.0140, z + 0.0030)) * Mat4::from_rotation_y(PI);
    extrude(m, s, g, &rounded(&[v2(0.0, 0.0), v2(0.0800, 0.0), v2(0.0, 0.0800)], 0.004, 3), &[], 0.0060, 0.0012);
    for dx in [-0.0280, 0.0280] {
        hex_bolt(m, s.with(M::HardwareZinc), axis(v(x + dx, 0.6839, z), -Vec3::Y), 0.0085, true);
    }
}

fn front_frame(m: &mut MeshBuffer) {
    let h: CornerHardpoints = FRONT;
    let wall = FRONT_WALL[1];
    for (p, root, size) in [(h.lower_inboard, v(0.3000, 0.2050, wall + 0.0036), 0.0840), (h.upper_inboard, v(0.3900, 0.4350, wall - 0.0004), 0.0880)] {
        let (end, d) = rail_end(p, true);
        let e = end + d * 0.0001;
        frame_rail(m, &[root, e], [-Vec3::Z, -d], 0.0360, 0.0420, [size, 0.0620]);
    }
    // Upper tube from the wall past the diff to the nose rail.
    let stay = [v(0.2250, 0.4320, FRONT_WALL[1] - 0.0010), v(0.2250, 0.4320, 1.6000), v(0.3330, 0.4020, 1.7000)];
    tube(m, CARBON.with(FRAME), &bend(&stay, 0.060, 6), 0.0130, 24);
    ring(m, CARBON.with(FRAME), axis(stay[0], Vec3::Z), 0.0125, 0.0270, 0.0070, 0.0012, 28);
    // Nose rails: from the wishbone frame to the crash boxes.
    let (end, d) = rail_end(h.upper_inboard, false);
    let e = end + d * 0.0001;
    let tip = v(NOSE_X, 0.3500, 1.9300);
    frame_rail(m, &[e, e + d * 0.060, v(NOSE_X - 0.004, 0.3600, 1.8000), tip], [-d, Vec3::Z], 0.0400, 0.0520, [0.0620, 0.0960]);
    // Crash box: folded pyramid with trigger beads.
    let s = CARBON.with(M::AluminumMachined);
    let sec = |w: f32, h: f32, z: f32| ring_at(&[(tip.x - w, tip.y - h), (tip.x + w, tip.y - h), (tip.x + w, tip.y + h), (tip.x - w, tip.y + h)], z);
    let mut rows = Vec::new();
    for i in 0..5 {
        let z = tip.z - 0.0004 + i as f32 * 0.0228;
        let k = 1.0 - 0.05 * i as f32;
        rows.extend([sec(0.0380 * k, 0.0420 * k, z), sec(0.0380 * k, 0.0420 * k, z + 0.0150), sec(0.0345 * k, 0.0385 * k, z + 0.0195)]);
    }
    solid(m, s, &rows, Facets::new(0.0080, 0.0020));
}

/// The crash boxes stand between the intake ducts of the front bumper.
const NOSE_X: f32 = 0.3500;

/// Hollow cross beam ahead of the crash boxes, swept with the nose.
fn nose_beam(m: &mut MeshBuffer) {
    let s = CARBON.with(M::AluminumCast);
    let mid = |x: f32| v(x, 0.3500, 2.0668 - 0.010 * (x / NOSE_X).powi(2));
    let p: Vec<Vec3> = (0..=20).map(|i| mid(-0.400 + 0.800 * i as f32 / 20.0)).collect();
    let chamber = |y: f32| rounded(&[v2(-0.0170, y - 0.0220), v2(0.0170, y - 0.0220), v2(0.0170, y + 0.0220), v2(-0.0170, y + 0.0220)], 0.0050, 3);
    for y in [-0.0230, 0.0230] {
        sweep(m, s, &p, &chamber(y), Vec3::Y);
    }
    for side in [-1.0f32, 1.0] {
        for (x, y) in [(-0.024, 0.022), (0.024, 0.022), (-0.024, -0.022), (0.024, -0.022)] {
            hex_bolt(m, s.with(M::HardwareZinc), Mat4::from_translation(mid(NOSE_X * side + x) + v(0.0, y, 0.0168)), 0.0090, true);
        }
    }
}
