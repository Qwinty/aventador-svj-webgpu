//! Fasteners, hoses, fittings, springs, gears. Fasteners sit on their frame: the seat is z = 0,
//! the head grows towards local +Z.
use super::{density, shape::*, solid::*};
use crate::MeshBuffer;
use core::f32::consts::TAU;
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId;

/// Hex head bolt. `af` is the width across flats; `flange` adds the wide flange of a chassis bolt.
pub fn hex_bolt(m: &mut MeshBuffer, s: Surf, at: Mat4, af: f32, flange: bool) {
    let z0 = if flange {
        let r = af * 0.80;
        lathe(m, s, at, &fillet(&[(v2(r, 0.0), 0.0), (v2(r, af * 0.10), af * 0.05), (v2(af * 0.52, af * 0.20), 0.0)], 2, false), density::round(20));
        af * 0.12
    } else {
        0.0
    };
    hex_prism(m, s, shift(at, 0.0, 0.0, z0), af, af * 0.62, true);
}

/// Hex prism with the turned chamfer of a real bolt head and an optional dished top.
fn hex_prism(m: &mut MeshBuffer, s: Surf, at: Mat4, af: f32, h: f32, dish: bool) {
    let r_flat = af * 0.5;
    let r_corner = r_flat / (TAU / 12.0).cos();
    // Radii by row; the chamfer cone cuts the corners lower than the flats.
    let k = 24;
    let hex = |i: usize| {
        let a = i as f32 / k as f32 * TAU;
        let d = (a + TAU / 12.0).rem_euclid(TAU / 6.0) - TAU / 12.0;
        (a, r_flat / d.cos())
    };
    let cham = |r: f32| h - (r - r_flat * 0.96).max(0.0) * 0.55;
    let top = v2(r_flat * 0.94, h);
    for f in 0..6 {
        grid(m, s, 5, 2, false, |i, j| {
            let (a, r) = hex((f * 4 + i + 22) % k);
            let p = Vec3::new(r * a.cos(), r * a.sin(), if j == 0 { 0.0 } else { cham(r) });
            (at.transform_point3(p), Vec2::new(i as f32 / 4.0 * af * 0.58, p.z))
        });
    }
    grid(m, s, k, 2, true, |i, j| {
        let (a, r) = hex(i % k);
        let (r, z) = if j == 0 { (r, cham(r)) } else { (top.x, top.y) };
        (at.transform_point3(Vec3::new(r * a.cos(), r * a.sin(), z)), Vec2::new(a * r_corner, z))
    });
    let mut cap = vec![(top, 0.0)];
    if dish {
        cap.extend([(v2(r_flat * 0.72, h), 0.0), (v2(r_flat * 0.62, h - af * 0.05), 0.0)]);
    }
    cap.push((v2(0.0, cap.last().unwrap().0.y), 0.0));
    lathe(m, s, at, &fillet(&cap, 1, false), k);
}

/// Hex nut with a protruding stud end. `d` is the thread diameter.
pub fn hex_nut(m: &mut MeshBuffer, s: Surf, at: Mat4, d: f32) {
    hex_prism(m, s, at, d * 1.6, d * 0.85, false);
    thread(m, s, shift(at, 0.0, 0.0, d * 0.8), d * 0.5, d * 0.45, d * 0.16);
}

/// Button head screw with a Torx recess. `r` is the head radius.
pub fn torx_bolt(m: &mut MeshBuffer, s: Surf, at: Mat4, r: f32) {
    let h = r * 0.62;
    let star = torx(r * 0.50);
    let dome = [(v2(r, 0.0), 0.0), (v2(r, h * 0.35), h * 0.2), (v2(r * 0.78, h), h * 0.3), (v2(r * 0.6, h), 0.0)];
    lathe(m, s, at, &fillet(&dome, 2, false), density::round(24));
    recess(m, s, at, r * 0.6, h, &star, h * 0.7);
}

/// Cylinder head cap screw with a hex socket. `r` is the head radius.
pub fn socket_bolt(m: &mut MeshBuffer, s: Surf, at: Mat4, r: f32) {
    let h = r * 1.15;
    let b = r * 0.12;
    lathe(m, s, at, &fillet(&[(v2(r, 0.0), 0.0), (v2(r, h), b), (v2(r * 0.76, h), 0.0)], 2, false), density::round(24));
    let hex: Vec<Vec2> = polygon(6, r * 1.0).iter().zip(polygon(6, r).iter().cycle().skip(1)).flat_map(|(&a, &b)| [a, a.lerp(b, 0.5)]).collect();
    recess(m, s, at, r * 0.76, h, &hex, h * 0.55);
}

/// Flat annulus of radius `r` at height `h`, pierced by `hole` which drops to a floor `depth` below.
fn recess(m: &mut MeshBuffer, s: Surf, at: Mat4, r: f32, h: f32, hole: &[Vec2], depth: f32) {
    let up = at.transform_vector3(Vec3::Z).normalize();
    let x = at.transform_vector3(Vec3::X).normalize();
    let mut flat = |outer: &[Vec2], holes: &[Vec<Vec2>], z: f32| {
        let (p, t) = triangulate(outer, holes);
        let base = m.vertices.len() as u32;
        for q in &p {
            m.vertex(at.transform_point3(q.extend(z)), up, x, *q, s.mat, s.part);
        }
        t.iter().for_each(|t| m.tri(base + t[0], base + t[1], base + t[2]));
    };
    flat(&circle(Vec2::ZERO, r, density::round(24)), &[hole.to_vec()], h);
    flat(hole, &[], h - depth);
    let n = hole.len();
    grid(m, s, n, 2, true, |i, j| {
        let p = hole[(n - i % n) % n];
        (at.transform_point3(p.extend(if j == 0 { h - depth } else { h })), Vec2::new(i as f32 * r / n as f32, j as f32 * depth))
    });
}

/// Plain washer: outer radius `r`, hole radius `r0`, thickness `t`.
pub fn washer(m: &mut MeshBuffer, s: Surf, at: Mat4, r0: f32, r: f32, t: f32) {
    ring(m, s, at, r0, r, t, t * 0.25, density::round(24));
}

/// Bolt with washer and nut through a joint `grip` long: head at the frame, nut at z = −grip.
pub fn through_bolt(m: &mut MeshBuffer, s: Surf, at: Mat4, d: f32, grip: f32) {
    washer(m, s, at, d * 0.5, d * 1.05, d * 0.14);
    hex_bolt(m, s, shift(at, 0.0, 0.0, d * 0.14), d * 1.55, false);
    let back = shift(at, 0.0, 0.0, -grip) * Mat4::from_rotation_x(core::f32::consts::PI);
    washer(m, s, back, d * 0.5, d * 1.05, d * 0.14);
    hex_nut(m, s, shift(back, 0.0, 0.0, d * 0.14), d);
}

/// External thread as stacked ridges, radius `r`, along +Z. Ridges closer than 1.6 mm would only
/// shimmer, so finer threads are drawn at that pitch.
pub fn thread(m: &mut MeshBuffer, s: Surf, at: Mat4, r: f32, length: f32, pitch: f32) {
    let pitch = pitch.max(0.0016);
    let n = (length / pitch).round().max(1.0) as usize;
    let pitch = length / n as f32;
    let mut p = vec![Vec2::ZERO];
    for i in 0..n {
        let z = i as f32 * length / n as f32;
        p.extend([v2(r * 0.93, z), v2(r, z + pitch * 0.4), v2(r, z + pitch * 0.6)]);
    }
    p.extend([v2(r * 0.9, length), v2(0.0, length)]);
    lathe(m, s, at, &p, density::round(20));
}

/// Coil spring along local Z from 0 to `length`: coil centre radius `r`, wire radius `wire`,
/// `turns` in total. The last three quarters of a turn at each end lie closed, as if ground flat.
pub fn coil_spring(m: &mut MeshBuffer, s: Surf, at: Mat4, r: f32, wire: f32, length: f32, turns: f32) {
    let per = 28;
    let n = (turns * per as f32) as usize;
    let end = 0.75;
    let height = |t: f32| {
        // Closed coils advance by one wire diameter per turn, active coils share the rest.
        let slow = 2.0 * wire * 1.02;
        let fast = (length - 2.0 * wire - 2.0 * end * slow) / (turns - 2.0 * end);
        let a = t.min(end) * slow;
        let c = (t - (turns - end)).max(0.0) * slow;
        wire + a + (t.clamp(end, turns - end) - end) * fast + c
    };
    let path: Vec<Vec3> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32 * turns;
            let (sn, cs) = (t * TAU).sin_cos();
            at.transform_point3(Vec3::new(r * cs, r * sn, height(t)))
        })
        .collect();
    let up = at.transform_vector3(Vec3::Z);
    sweep(m, s, &path, &circle(Vec2::ZERO, wire, 11), up);
}

/// Spur or helical gear between z = 0 and `width`, bored to radius `bore`. `helix` is the twist
/// in radians over the width.
#[allow(clippy::too_many_arguments)]
pub fn gear_wheel(m: &mut MeshBuffer, s: Surf, at: Mat4, teeth: usize, module: f32, width: f32, bore: f32, helix: f32) {
    let layers = if helix == 0.0 { 1 } else { 6 };
    extrude_warped(m, s, &gear(teeth, module), &[circle(Vec2::ZERO, bore, 32)], width, module * 0.12, layers, |p| {
        let q = Vec2::from_angle(helix * p.z / width).rotate(p.truncate());
        at.transform_point3(q.extend(p.z))
    });
}

/// Splined shaft end along +Z: outer radius `r`, `teeth` straight splines, `length` long.
pub fn spline_shaft(m: &mut MeshBuffer, s: Surf, at: Mat4, teeth: usize, r: f32, length: f32) {
    let depth = r * TAU / teeth as f32 * 0.35;
    extrude(m, s, at, &toothed(teeth, r - depth, r, 0.30, 0.18), &[], length, depth * 0.4);
}

/// Rubber bellows along +Z, `n` folds, radius running from `r0` to `r1`, fold depth `fold`.
#[allow(clippy::too_many_arguments)]
pub fn bellows(m: &mut MeshBuffer, s: Surf, at: Mat4, r0: f32, r1: f32, length: f32, n: usize, fold: f32) {
    let k = n * 6;
    let p: Vec<Vec2> = (0..=k)
        .map(|i| {
            let t = i as f32 / k as f32;
            let w = 0.5 - 0.5 * (t * n as f32 * TAU).cos();
            v2(r0 + (r1 - r0) * t + fold * w, t * length)
        })
        .collect();
    lathe(m, s, at, &p, density::round(32));
    for (r, z) in [(r0, 0.0), (r1, length - 0.006)] {
        hose_clamp(m, s.with(MaterialId::HardwareZinc), shift(at, 0.0, 0.0, z), r + 0.0006, 0.006);
    }
}

/// Worm-drive clamp band around radius `r`, from z = 0 to `width`, screw housing at local +X.
pub fn hose_clamp(m: &mut MeshBuffer, s: Surf, at: Mat4, r: f32, width: f32) {
    ring(m, s, at, r - 0.0005, r + 0.0008, width, 0.0003, density::round(28));
    let h = shift(at, r + width * 0.32, 0.0, width * 0.5);
    bevel_box(m, s, h, Vec3::new(width * 0.65, width * 1.5, width * 1.02), width * 0.12);
    let screw = h * Mat4::from_rotation_x(-core::f32::consts::FRAC_PI_2);
    hex_bolt(m, s, shift(screw, 0.0, 0.0, width * 0.75), width * 0.6, false);
}

/// Rubber hose along a path with a worm clamp near each end.
pub fn hose(m: &mut MeshBuffer, s: Surf, path: &[Vec3], r: f32) {
    tube(m, s, path, r, density::round(18));
    let n = path.len();
    let w = (r * 0.8).clamp(0.005, 0.012);
    for (a, b) in [(path[0], path[1]), (path[n - 1], path[n - 2])] {
        let d = (b - a).normalize();
        hose_clamp(m, s.with(MaterialId::HardwareZinc), axis(a + d * w * 0.6, d), r + 0.0004, w);
    }
}

/// Anodised AN swivel fitting along +Z: `r` is the hose radius, the nut starts at z = 0 and the
/// socket swallows the hose at `an_length(r)`.
pub fn an_fitting(m: &mut MeshBuffer, s: Surf, at: Mat4, r: f32) {
    let (nut, socket) = (s.with(MaterialId::AnodizedBlue), s.with(MaterialId::AnodizedRed));
    extrude(m, nut, at, &polygon(6, r * 2.7), &[], r * 1.5, r * 0.14);
    lathe(m, nut, at, &[v2(r * 1.1, r * 1.4), v2(r * 1.1, r * 1.9), v2(r * 0.9, r * 1.9)], density::round(24));
    hex_prism(m, socket, shift(at, 0.0, 0.0, r * 1.8), r * 2.6, r * 0.9, false);
    let p = [(v2(r * 1.24, r * 2.6), 0.0), (v2(r * 1.24, r * 4.0), r * 0.2), (v2(r * 0.95, r * 4.0), 0.0)];
    lathe(m, socket, at, &fillet(&p, 2, false), density::round(24));
}

/// Length of `an_fitting` for hose radius `r`.
pub fn an_length(r: f32) -> f32 {
    r * 4.0
}

/// Stainless braided line along a path with an AN fitting on both ends.
pub fn braided_line(m: &mut MeshBuffer, s: Surf, path: &[Vec3], r: f32) {
    tube(m, s.with(MaterialId::HoseBraided), path, r, density::round(16));
    let n = path.len();
    for (a, b) in [(path[0], path[1]), (path[n - 1], path[n - 2])] {
        an_fitting(m, s, axis(a - (b - a).normalize() * r, b - a), r);
    }
}
