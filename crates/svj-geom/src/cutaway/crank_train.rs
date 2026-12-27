//! Crankshaft, main bearings, rods, pistons and the cut-open liners. After OEM diagrams 01 and 02.
use super::steel::{BODY, GROUND};
use super::ROUND;
use crate::engine_bay::DECK_H;
use super::lean::{collar, shell};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::crank::{self, BANK_HALF_ANGLE, BORE_PITCH, CRANK_RADIUS, CRANK_Y, ENGINE_MID_Z};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};
use svj_sim::drives::CRANK_SPROCKET;

const MAIN_R: f32 = 0.0290;
const PIN_R: f32 = 0.0245;
/// Webs, measured from the middle of their crankpin.
const WEB: [f32; 2] = [0.0226, 0.0374];
const COUNTERWEIGHT_R: f32 = 0.0670;
/// Slack in every plain bearing; larger than life so that no facet of a journal can touch.
const OIL_FILM: f32 = 0.0003;
/// Axial width of a rod.
const ROD_W: f32 = 0.0205;
/// Crown above the wrist pin.
const COMPRESSION_H: f32 = 0.0310;
const PISTON_R: f32 = 0.0471;
const WRIST_R: f32 = 0.0110;
/// Segments round the crown and the ring belt: one looks straight at their outline.
const CROWN: usize = 64;
/// Chain planes of bank A and bank B on the crank nose and on the cams.
pub const CHAIN_Z: [f32; 2] = [-1.3050, -1.3270];

pub fn build(m: &mut MeshBuffer) {
    crankshaft(m);
    main_bearings(m);
    for cyl in 0..12 {
        piston(m, cyl);
        rod(m, cyl);
        liner(m, cyl);
    }
}

/// Middle of the crankpin shared by cylinders `row` and `row + 6`.
fn pin_z(row: usize) -> f32 {
    ENGINE_MID_Z + (2.5 - row as f32) * BORE_PITCH
}

fn on_crank(z: f32) -> Mat4 {
    Mat4::from_translation(v(0.0, CRANK_Y, z))
}

fn crankshaft(m: &mut MeshBuffer) {
    let s = Surf::new(GROUND, PartId::Crankshaft);
    let forged = s.with(M::SteelDark);
    for row in 0..6 {
        let z = pin_z(row);
        // The throw points along local +Y.
        let throw = Mat4::from_rotation_z(crank::pin_angle(row, 0.0));
        let at = on_crank(z) * throw;
        pin(m, s, shift(at, 0.0, CRANK_RADIUS, -WEB[0]), PIN_R, WEB[0] * 2.0, 0.0, ROUND);
        let cheek = hull(&[(v2(0.0, CRANK_RADIUS), 0.0305), (Vec2::ZERO, 0.0360)], 56);
        let span = 64f32.to_radians();
        let mut weight: Vec<Vec2> = (0..=28).map(|i| Vec2::from_angle(-PI * 0.5 - span + 2.0 * span * i as f32 / 28.0) * COUNTERWEIGHT_R).collect();
        weight.extend([v2(0.0340, 0.0060), v2(-0.0340, 0.0060)]);
        let weight = rounded(&weight, 0.004, 2);
        for near in [WEB[0], -WEB[1]] {
            let t = WEB[1] - WEB[0];
            extrude(m, s.with(BODY), shift(at, 0.0, 0.0, near), &cheek, &[], t, 0.0016);
            extrude(m, forged, shift(at, 0.0, 0.0, near + 0.0005), &weight, &[], t - 0.0010, 0.0016);
        }
        // Drilled oil way and its plug on the outer cheek.
        for k in [-1.0f32, 1.0] {
            let face = at * Mat4::from_translation(v(0.0, CRANK_RADIUS, WEB[1] * k)) * if k < 0.0 { Mat4::from_rotation_x(PI) } else { Mat4::IDENTITY };
            pin(m, s.with(M::MatteBlackCavity), shift(face, 0.0, 0.0, -0.0010), 0.0060, 0.0014, 0.0003, 20);
        }
    }
    for k in 0..7 {
        let z = ENGINE_MID_Z + (3.0 - k as f32) * BORE_PITCH;
        let (a, b) = (if k == 6 { -0.0180 } else { -BORE_PITCH * 0.5 + WEB[1] }, if k == 0 { 0.0180 } else { BORE_PITCH * 0.5 - WEB[1] });
        pin(m, s, on_crank(z + a), MAIN_R, b - a, 0.0, ROUND);
    }
    // Flywheel flange at the cabin end, stepped nose with two chain sprockets at the tail end.
    let front = ENGINE_MID_Z + 3.0 * BORE_PITCH + 0.0170;
    lathe(m, s, on_crank(front), &fillet(&[(v2(0.0, 0.0), 0.0), (v2(0.0330, 0.0), 0.001), (v2(0.0330, 0.0100), 0.002), (v2(0.0440, 0.0130), 0.001), (v2(0.0440, 0.0220), 0.001), (v2(0.0, 0.0220), 0.0)], 2, false), ROUND);
    let rear = ENGINE_MID_Z - 3.0 * BORE_PITCH - 0.0170;
    let nose = on_crank(rear) * Mat4::from_rotation_y(PI);
    let end = rear + 1.3540;
    lathe(m, s, nose, &fillet(&[(v2(0.0, 0.0), 0.0), (v2(0.0240, 0.0), 0.001), (v2(0.0240, 0.0120), 0.001), (v2(0.0160, 0.0140), 0.002), (v2(0.0160, end), 0.0015), (v2(0.0, end), 0.0)], 2, false), ROUND);
    for z in CHAIN_Z {
        sprocket(m, forged, on_crank(z), CRANK_SPROCKET, 0.0150);
    }
}

/// Chain wheel centred on the frame.
pub fn sprocket(m: &mut MeshBuffer, s: Surf, at: Mat4, (teeth, r): (usize, f32), bore: f32) {
    extrude(m, s, shift(at, 0.0, 0.0, -0.0030), &toothed(teeth, r - 0.0028, r + 0.0022, 0.33, 0.12), &[circle(Vec2::ZERO, bore, 40)], 0.0060, 0.0005);
}

/// Lower caps with their bolts and the bearing shells, one per main journal.
fn main_bearings(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumMachined, PartId::EngineInternalStatic);
    let half = 0.0118;
    for k in 0..7 {
        let at = on_crank(ENGINE_MID_Z + (3.0 - k as f32) * BORE_PITCH - half);
        let r = MAIN_R + OIL_FILM;
        ring(m, s.with(M::AnodizedGold), shift(at, 0.0, 0.0, 0.0006), r, r + 0.0022, half * 2.0 - 0.0012, 0.0003, ROUND);
        let mut cap: Vec<Vec2> = (0..=24).map(|i| Vec2::from_angle(PI + PI * i as f32 / 24.0) * (r + 0.0020)).collect();
        cap.extend(fillet(&[(v2(0.0560, 0.0), 0.0), (v2(0.0560, -0.0260), 0.005), (v2(0.0340, -0.0540), 0.006), (v2(-0.0340, -0.0540), 0.006), (v2(-0.0560, -0.0260), 0.005), (v2(-0.0560, 0.0), 0.0)], 3, false));
        extrude(m, s, at, &cap, &[], half * 2.0, 0.0012);
        for x in [-0.0440, 0.0440] {
            let b = axis(at.transform_point3(v(x, -0.0400, half)), -Vec3::Y);
            pin(m, s, shift(b, 0.0, 0.0, -0.0080), 0.0090, 0.0100, 0.0010, 24);
            hex_bolt(m, s.with(M::HardwareZinc), shift(b, 0.0, 0.0, 0.0020), 0.0110, true);
        }
    }
}

/// Frame of cylinder `cyl` at height `h` above the crank: local Y up the bore, local Z = car Z.
pub fn bore_frame(cyl: usize, h: f32) -> Mat4 {
    let lean = if cyl < 6 { -BANK_HALF_ANGLE } else { BANK_HALF_ANGLE };
    on_crank(crank::cylinder_z(cyl)) * Mat4::from_rotation_z(lean) * Mat4::from_translation(Vec3::Y * h)
}

/// Turns a lathe frame so that it revolves about local Y.
fn about_y(f: Mat4) -> Mat4 {
    f * Mat4::from_rotation_x(-PI * 0.5)
}

fn piston(m: &mut MeshBuffer, cyl: usize) {
    let s = Surf::new(M::AluminumMachined, PartId::Piston.nth(cyl));
    let f = bore_frame(cyl, crank::wrist_pin_height(cyl, 0.0));
    let r = PISTON_R;
    let top = COMPRESSION_H;
    // Ring belt with three grooves, open underneath.
    let mut belt = vec![(v2(0.0, top - 0.0065), 0.0), (v2(0.0400, top - 0.0065), 0.003), (v2(0.0425, top - 0.0240), 0.001), (v2(r, top - 0.0240), 0.0006)];
    let grooves = [(0.0185, 0.0026), (0.0110, 0.0014), (0.0060, 0.0013)];
    for (d, w) in grooves {
        belt.extend([(v2(r, top - d), 0.0), (v2(r - 0.0022, top - d), 0.0), (v2(r - 0.0022, top - d + w), 0.0), (v2(r, top - d + w), 0.0)]);
    }
    belt.extend([(v2(r, top - 0.0008), 0.0), (v2(r - 0.0008, top), 0.0)]);
    lathe(m, s, about_y(f), &fillet(&belt, 2, false), CROWN);
    for (d, w) in grooves {
        // Its inner side lies in the groove.
        collar(m, s.with(GROUND), about_y(f * Mat4::from_translation(Vec3::Y * (top - d + 0.0001))), r - 0.0018, r + 0.0002, w - 0.0002, 0.0002, CROWN);
    }
    crown(m, s, f, cyl);

    // Slipper skirts on the thrust faces, wrapped on the bore radius.
    for turn in [0.0, PI] {
        let g = f * Mat4::from_rotation_y(turn);
        let half = r * 0.66;
        let outline = rounded(&[v2(-half * 0.80, -0.0225), v2(half * 0.80, -0.0225), v2(half, -0.0060), v2(half, 0.0085), v2(-half, 0.0085), v2(-half, -0.0060)], 0.004, 3);
        extrude_wrapped(m, s, g, &outline, r - 0.0034, 0.0033);
    }
    // Pin bosses, braced to the skirts, and the hollow wrist pin with its circlips.
    for k in [-1.0f32, 1.0] {
        let (a, b) = (0.0120, 0.0345);
        let at = f * Mat4::from_translation(Vec3::Z * if k > 0.0 { a } else { -b });
        let boss = hull(&[(Vec2::ZERO, 0.0165), (v2(0.0, 0.0120), 0.0185)], 32);
        extrude(m, s, at, &boss, &[circle(Vec2::ZERO, WRIST_R + 0.0001, 32)], b - a, 0.0014);
        for sx in [-1.0f32, 1.0] {
            let web = [f.transform_point3(v(0.0120 * sx, 0.0020, 0.0220 * k)), f.transform_point3(v(0.0400 * sx, 0.0010, 0.0200 * k))];
            sweep(m, s, &web, &rect(0.0040, 0.0140, 0.0010), f.transform_vector3(Vec3::Y));
        }
    }
    ring(m, s.with(GROUND), f * Mat4::from_translation(-Vec3::Z * 0.0330), 0.0066, WRIST_R, 0.0660, 0.0008, 40);
}

/// Extrude an outline drawn as (arc length, height) onto a cylinder of radius `r` about local Y.
fn extrude_wrapped(m: &mut MeshBuffer, s: Surf, f: Mat4, outline: &[Vec2], r: f32, thickness: f32) {
    // Strips keep the flat triangulation from cutting through the curve.
    let (nu, nv) = (18, 6);
    let edge = |x: f32| {
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for i in 0..outline.len() {
            let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
            if (a.x - x) * (b.x - x) <= 0.0 && (a.x - b.x).abs() > 1e-7 {
                let y = a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x);
                (lo, hi) = (lo.min(y), hi.max(y));
            }
        }
        (lo, hi)
    };
    let half = outline.iter().map(|p| p.x).fold(0.0, f32::max) - 1e-4;
    let at = |i: usize, j: usize, rr: f32| {
        let x = -half + 2.0 * half * i as f32 / nu as f32;
        let (lo, hi) = edge(x);
        let y = lo + (hi - lo) * j as f32 / nv as f32;
        let a = x / (r + thickness);
        (f.transform_point3(v(rr * a.cos(), y, -rr * a.sin())), v2(x, y))
    };
    grid(m, s, nu + 1, nv + 1, false, |i, j| at(i, j, r + thickness));
    grid(m, s, nu + 1, nv + 1, false, |i, j| at(nu - i, j, r));
    // Rim, running round the border.
    let mut border: Vec<(usize, usize)> = (0..nu).map(|i| (i, 0)).collect();
    border.extend((0..nv).map(|j| (nu, j)));
    border.extend((1..=nu).rev().map(|i| (i, nv)));
    border.extend((1..=nv).rev().map(|j| (0, j)));
    let n = border.len();
    grid(m, s, n, 2, true, |i, j| at(border[i % n].0, border[i % n].1, if j == 0 { r } else { r + thickness }));
}

/// Crown with a slight dome and four valve reliefs. The mesh follows the edge of every relief: a net laid over them regardless
/// frays them.
fn crown(m: &mut MeshBuffer, s: Surf, f: Mat4, cyl: usize) {
    const RIM: f32 = PISTON_R - 0.0008;
    const DOME: f32 = 0.0012;
    const DEPTH: f32 = 0.0014;
    /// From the edge of a relief down to its floor.
    const WALL: f32 = 0.0012;
    let vee = if cyl < 6 { -1.0 } else { 1.0 };
    let both = |a: f32, b: f32| {
        let h = (0.0030 - (a - b).abs()).max(0.0);
        a.max(b) + h * h / 0.0120
    };
    let reliefs = [(vee, 0.0185), (-vee, 0.0172)].map(|(side, r)| [-1.0f32, 1.0].map(|k| (v2(side * 0.0265, k * 0.0178), r, k)));
    let reliefs = reliefs.as_flattened();
    // Distance to the edge, negative inside: round, but it leaves a land at the rim and a bridge to its neighbour.
    let edge = |&(c, r, k): &(Vec2, f32, f32), p: Vec2| both(both(p.distance(c) - r, p.length() - RIM + 0.0008), 0.0005 - p.y * k);
    let height = |p: Vec2| {
        let dome = DOME * (1.0 - p.length_squared() / (RIM * RIM));
        let t = reliefs.iter().map(|q| (-edge(q, p) / WALL).clamp(0.0, 1.0)).fold(0.0, f32::max);
        dome - t * t * (3.0 - 2.0 * t) * (DEPTH + dome)
    };
    let mut put = |m: &mut MeshBuffer, p: Vec2| {
        let e = 2e-5;
        let slope = |d: Vec2| (height(p + d) - height(p - d)) / (2.0 * e);
        let n = v(-slope(v2(e, 0.0)), 1.0, -slope(v2(0.0, e))).normalize();
        let t = (Vec3::X - n * n.x).normalize();
        m.vertex(f.transform_point3(v(p.x, COMPRESSION_H + height(p), p.y)), f.transform_vector3(n), f.transform_vector3(t), p, s.mat, s.part);
    };
    let mut face = |m: &mut MeshBuffer, outer: &[Vec2], holes: &[Vec<Vec2>]| {
        let (points, tris) = triangulate(outer, holes);
        let base = m.vertices.len() as u32;
        points.iter().for_each(|&p| put(m, p));
        tris.iter().for_each(|t| m.tri(base + t[0], base + t[2], base + t[1]));
    };
    const N: usize = 72;
    let loops = |q: &(Vec2, f32, f32), depth: f32| -> Vec<Vec2> {
        let reach = |a: f32| {
            let (mut lo, mut hi) = (0.0, q.1);
            for _ in 0..22 {
                let r = (lo + hi) * 0.5;
                if edge(q, q.0 + Vec2::from_angle(a) * r) < -depth { lo = r } else { hi = r }
            }
            q.0 + Vec2::from_angle(a) * lo
        };
        (0..N).map(|i| reach(i as f32 / N as f32 * TAU)).collect()
    };
    let edges: Vec<Vec<Vec2>> = reliefs.iter().map(|q| loops(q, 0.0)).collect();
    face(m, &circle(Vec2::ZERO, RIM, CROWN), &edges);
    for q in reliefs {
        let steps = [0.0, 0.15, 0.35, 0.65, 0.85, 1.0].map(|t| loops(q, t * WALL));
        face(m, steps.last().unwrap(), &[]);
        let base = m.vertices.len() as u32;
        steps.iter().flatten().for_each(|&p| put(m, p));
        for j in 0..steps.len() as u32 - 1 {
            for i in 0..N as u32 {
                let k = |i: u32, j: u32| base + j * N as u32 + i % N as u32;
                m.tri(k(i, j), k(i, j + 1), k(i + 1, j + 1));
                m.tri(k(i, j), k(i + 1, j + 1), k(i + 1, j));
            }
        }
    }
}

fn rod(m: &mut MeshBuffer, cyl: usize) {
    let s = Surf::new(BODY, PartId::Conrod.nth(cyl));
    let forged = s.with(M::TitaniumRaw);
    let (big, small) = (crank::pin_position(cyl, 0.0), crank::wrist_pin_position(cyl, 0.0));
    let up = (small - big).normalize();
    // Local Y along the rod, local Z = car Z, origin at the big end.
    let f = Mat4::from_cols(up.cross(Vec3::Z).extend(0.0), up.extend(0.0), Vec3::Z.extend(0.0), big.extend(1.0));
    let len = big.distance(small);
    let half = ROD_W * 0.5;
    let bore = PIN_R + OIL_FILM + 0.0018;
    shell(m, s.with(M::AnodizedGold), shift(f, 0.0, 0.0, -half + 0.0008), PIN_R + OIL_FILM, bore + 0.0002, ROD_W - 0.0016, 0.0003, ROUND);
    // Rod half and cap, split across the bore; shoulders carry the bolts.
    let arc = |a0: f32, a1: f32| (0..=24).map(move |i| Vec2::from_angle(a0 + (a1 - a0) * i as f32 / 24.0) * bore);
    let gap = 0.00015;
    let mut top: Vec<Vec2> = arc(PI, 0.0).map(|p| p + v2(0.0, gap)).collect();
    top.extend(fillet(&[(v2(0.0365, gap), 0.0), (v2(0.0365, 0.0110), 0.004), (v2(0.0200, 0.0310), 0.006), (v2(0.0110, 0.0420), 0.004), (v2(-0.0110, 0.0420), 0.004), (v2(-0.0200, 0.0310), 0.006), (v2(-0.0365, 0.0110), 0.004), (v2(-0.0365, gap), 0.0)], 3, false));
    let mut cap: Vec<Vec2> = arc(0.0, -PI).map(|p| p - v2(0.0, gap)).collect();
    cap.extend(fillet(&[(v2(-0.0365, -gap), 0.0), (v2(-0.0365, -0.0130), 0.003), (v2(-0.0240, -0.0230), 0.004), (v2(-0.0130, -0.0310), 0.005), (v2(0.0130, -0.0310), 0.005), (v2(0.0240, -0.0230), 0.004), (v2(0.0365, -0.0130), 0.003), (v2(0.0365, -gap), 0.0)], 3, false));
    for outline in [&top, &cap] {
        extrude(m, forged, shift(f, 0.0, 0.0, -half), outline, &[], ROD_W, 0.0010);
    }
    for x in [-0.0318, 0.0318] {
        let b = axis(f.transform_point3(v(x, -0.0128, 0.0)), -up);
        hex_bolt(m, s.with(M::HardwareBlackOxide), b, 0.0072, true);
    }
    // Small end with bronze bush, tapering I-section between the eyes.
    let eye = shift(f, 0.0, len, -half);
    collar(m, forged, eye, WRIST_R + 0.0014, 0.0158, ROD_W, 0.0010, 40);
    shell(m, s.with(M::AnodizedGold), shift(eye, 0.0, 0.0, 0.0004), WRIST_R + OIL_FILM, WRIST_R + 0.0016, ROD_W - 0.0008, 0.0002, 40);
    let at = |t: f32| f.transform_point3(v(0.0, t, 0.0));
    let shank = [at(0.0390), at(0.0600), at(0.0850), at(len - 0.0140)];
    sweep_scaled(m, forged, &shank, &i_beam(0.0270, 0.0175, 0.0048), Vec3::Z, |t| v2(1.0 - 0.30 * t, 1.0 - 0.08 * t));
}

/// Liner opened on the side that faces the viewer: full collars top and bottom, wall on the vee
/// side only.
fn liner(m: &mut MeshBuffer, cyl: usize) {
    let s = Surf::new(M::AluminumCast, PartId::EngineInternalStatic);
    let f = bore_frame(cyl, 0.0);
    let r = crank::BORE * 0.5;
    let collar = |m: &mut MeshBuffer, h0: f32, h1: f32, t: f32| ring(m, s, about_y(f * Mat4::from_translation(Vec3::Y * h0)), r, r + t, h1 - h0, 0.0004, ROUND);
    collar(m, 0.1960, DECK_H - 0.0012, 0.0036);
    collar(m, 0.0980, 0.1050, 0.0030);
    // `about_y` keeps local X, and turns the lathe angle from X towards −Z.
    let vee = if cyl < 6 { PI } else { 0.0 };
    let (a0, a1) = (vee - 0.95, vee + 0.95);
    let wall = ring_profile(r, r + 0.0026, 0.1048, 0.1962, 0.0004);
    lathe_arc(m, s.with(GROUND), about_y(f), &wall, 28, a0, a1);
    for (a, flip) in [(a0, true), (a1, false)] {
        // Close the cut faces.
        let g = about_y(f) * Mat4::from_rotation_z(a);
        let q = [v(r, 0.0, 0.1048), v(r + 0.0026, 0.0, 0.1048), v(r + 0.0026, 0.0, 0.1962), v(r, 0.0, 0.1962)].map(|p| g.transform_point3(p));
        grid(m, s, 2, 2, false, |i, j| {
            let i = if flip { i } else { 1 - i };
            (if j == 0 { q[i] } else { q[3 - i] }, v2(i as f32 * 0.0026, j as f32 * 0.09))
        });
    }
}
