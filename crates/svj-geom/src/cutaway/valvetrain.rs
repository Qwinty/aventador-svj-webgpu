//! Four camshafts, 48 valves with fingers, retainers and double springs, guides, cam chains.
//!
//! The cam profile is computed from `crank::valve_lift`, so lobe and roller stay in contact at
//! every crank angle; the fingers between them pivot on fixed shafts (`svj_sim::drives`). The valve
//! parts slide along their stems as one body, which is why the inner
//! spring hangs from the retainer and the outer one stands on the seat: they slide past each other.
use super::crank_train::{bore_frame, sprocket, CHAIN_Z};
use super::steel::{BODY, GROUND};
use super::{LOBE, ROUND};
use super::lean::collar;
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::crank::{self, cylinder_z, BORE_PITCH};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};
use svj_sim::drives::{self, chain_run, chain_wheels, follower, CAM_BASE_R, CAM_SPROCKET, CHAIN_PITCH, FOLLOWER_PIVOT, PAD_R, ROLLER_R, VALVE_TIP as TIP};
use svj_sim::powertrain::cam_axis;

/// Half spacing of a pair of valves along the crank.
const SEAT_Z: f32 = 0.0178;
const HEAD_R: [f32; 2] = [0.0163, 0.0152];
const STEM_R: f32 = 0.0029;
/// Stations along the stem from the valve head.
const SPRING_SEAT: f32 = 0.0570;
const RETAINER: f32 = 0.0900;
/// Shaft the fingers pivot on.
const FINGER_SHAFT_R: f32 = 0.0042;

const LOBE_W: f32 = 0.0090;
const JOURNAL_R: f32 = 0.0125;
/// Air between lobe and roller.
const LASH: f32 = 0.0001;

pub fn build(m: &mut MeshBuffer) {
    (0..4).for_each(|i| camshaft(m, i));
    for cyl in 0..12 {
        for intake in [true, false] {
            valves(m, cyl, intake);
        }
        spark_plug(m, cyl);
    }
    cam_caps(m);
    finger_shafts(m);
    (0..2).for_each(|b| chain(m, b));
}

/// Of the head casting: what stands round guides, ports and plugs.
pub fn bosses(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PartId::EngineCasing);
    for cyl in 0..12 {
        for intake in [true, false] {
            let r = HEAD_R[usize::from(!intake)];
            for k in [-1.0f32, 1.0] {
                let rest = stem_frame(cyl, intake, k);
                collar(m, s, shift(rest, 0.0, 0.0, 0.0380), 0.0057, 0.0120, SPRING_SEAT - 0.0397, 0.0010, 20);
                // End of the port above the seat ring. Its outside lies in the head.
                let bowl = [(v2(0.0057, 0.0325), 0.0), (v2(0.0076, 0.0325), 0.002), (v2(r + 0.0004, 0.0210), 0.004), (v2(r + 0.0004, 0.0091), 0.0)];
                lathe(m, s, rest, &fillet(&bowl, 2, false), 24);
            }
        }
        // Tapped, for the plug.
        collar(m, s, shift(plug_frame(cyl), 0.0, 0.0, 0.0060), 0.0052, 0.0130, 0.0129, 0.0010, 24);
    }
}

/// Frame at the seat with local Z up the stem and local X from the stem towards the camshaft's side;
/// `k` = ±1 picks the valve towards the cabin or the tail.
fn stem_frame(cyl: usize, intake: bool, k: f32) -> Mat4 {
    let [base, x, z] = drives::stem_frame(cyl, intake);
    Mat4::from_cols(x.extend(0.0), z.cross(x).extend(0.0), z.extend(0.0), (base + Vec3::Z * SEAT_Z * k).extend(1.0))
}

/// Roller centre in the stem frame while the valve is shut.
fn roller(cyl: usize, intake: bool) -> Vec2 {
    let cam = cam_axis(cyl / 6 * 2 + usize::from(!intake));
    let rest = stem_frame(cyl, intake, 0.0);
    let p = rest.inverse().transform_point3(cam.with_z(rest.w_axis.z));
    v2(p.x, p.z - CAM_BASE_R - ROLLER_R)
}

/// Outline of a lobe in the rest pose: what the roller of the swinging finger leaves of the cam.
fn lobe_outline(cyl: usize, intake: bool) -> Vec<Vec2> {
    let cam = cam_axis(cyl / 6 * 2 + usize::from(!intake)).truncate();
    let r = roller(cyl, intake);
    let shut = stem_frame(cyl, intake, 0.0).transform_point3(v(r.x, 0.0, r.y));
    let pitch = |turn: f32| {
        let lift = crank::valve_lift(cyl, (-2.0 * turn).rem_euclid(4.0 * PI), intake);
        Vec2::from_angle(turn).rotate(follower(cyl, intake, lift).transform_point3(shut).truncate() - cam)
    };
    (0..LOBE)
        .map(|i| {
            let t = i as f32 / LOBE as f32 * TAU;
            let d = (pitch(t + 1e-3) - pitch(t - 1e-3)).normalize();
            pitch(t) - v2(d.y, -d.x) * (ROLLER_R + LASH)
        })
        .collect()
}

/// Cam journal `k` of 7. The first one is drawn in, to stay inside the head.
fn journal_z(bank: usize, k: usize) -> f32 {
    cylinder_z(bank * 6) + ((0.5 - k as f32) * BORE_PITCH).min(0.0405)
}

fn camshaft(m: &mut MeshBuffer, i: usize) {
    let s = Surf::new(GROUND, PartId::Camshaft.nth(i));
    let (bank, intake) = (i / 2, i % 2 == 0);
    let c = cam_axis(i);
    let at = |z: f32| Mat4::from_translation(v(c.x, c.y, z));
    let (front, chain) = (cylinder_z(bank * 6) + 0.0500, CHAIN_Z[bank]);
    let end = chain - 0.0040;
    // Hollow-looking shaft with journals between the cylinders.
    pin(m, s.with(M::SteelDark), at(end), 0.0098, front - end, 0.0010, 32);
    for k in 0..7 {
        pin(m, s, at(journal_z(bank, k) - 0.0085), JOURNAL_R, 0.0170, 0.0008, ROUND);
    }
    for row in 0..6 {
        let cyl = bank * 6 + row;
        let outline = lobe_outline(cyl, intake);
        for k in [-1.0f32, 1.0] {
            extrude(m, s, at(cylinder_z(cyl) + SEAT_Z * k - LOBE_W * 0.5), &outline, &[], LOBE_W, 0.0004);
        }
    }
    sprocket(m, s.with(M::SteelDark), at(chain), CAM_SPROCKET, 0.0090);
    // Variable-timing phaser on the tail side of the chain wheel.
    let f = at(chain - 0.0034) * Mat4::from_rotation_y(PI);
    let body = [(v2(0.0, 0.0), 0.0), (v2(0.0350, 0.0), 0.001), (v2(0.0350, 0.0150), 0.002), (v2(0.0240, 0.0170), 0.001), (v2(0.0220, 0.0200), 0.001), (v2(0.0, 0.0200), 0.0)];
    lathe(m, s.with(BODY), f, &fillet(&body, 2, false), ROUND);
    for j in 0..5 {
        let e = Vec2::from_angle(j as f32 / 5.0 * TAU) * 0.0290;
        socket_bolt(m, s.with(M::HardwareBlackOxide), shift(f, e.x, e.y, 0.0150), 0.0034);
    }
    hex_bolt(m, s.with(M::HardwareZinc), shift(f, 0.0, 0.0, 0.0200), 0.0120, false);
}

/// Both intake or both exhaust valves of a cylinder with everything that slides along, and the
/// guides and outer springs that stay put.
fn valves(m: &mut MeshBuffer, cyl: usize, intake: bool) {
    let part = if intake { PartId::IntakeValves } else { PartId::ExhaustValves }.nth(cyl);
    let s = Surf::new(if intake { M::TitaniumRaw } else { GROUND }, part);
    let still = Surf::new(M::AnodizedGold, PartId::EngineInternalStatic);
    let r = HEAD_R[usize::from(!intake)];
    let open = crank::valve_lift(cyl, 0.0, intake);
    for k in [-1.0f32, 1.0] {
        let rest = stem_frame(cyl, intake, k);
        let f = shift(rest, 0.0, 0.0, -open);
        let head = [
            (v2(0.0, -0.0004), 0.0), (v2(r * 0.70, -0.0004), 0.001), (v2(r * 0.94, 0.0), 0.0004), (v2(r, 0.0006), 0.0003), (v2(r, 0.0018), 0.0002), (v2(r - 0.0022, 0.0038), 0.0010), (v2(r * 0.36, 0.0098), 0.008), (v2(STEM_R, 0.0190), 0.012), (v2(STEM_R, TIP), 0.0004), (v2(0.0, TIP), 0.0),
        ];
        lathe(m, s, f, &fillet(&head, 3, false), 28);
        // Retainer, collets, inner spring.
        let cup = [(v2(STEM_R - 0.0002, RETAINER - 0.0030), 0.0), (v2(0.0060, RETAINER - 0.0030), 0.0008), (v2(0.0064, RETAINER), 0.0004), (v2(0.0116, RETAINER), 0.0006), (v2(0.0116, RETAINER + 0.0026), 0.0008), (v2(0.0062, RETAINER + 0.0040), 0.001), (v2(STEM_R - 0.0002, RETAINER + 0.0040), 0.0)];
        lathe(m, s.with(M::TitaniumRaw), f, &fillet(&cup, 2, false), 28);
        let travel = 0.0120;
        let inner = RETAINER - SPRING_SEAT - travel - 0.0010;
        valve_spring(m, s.with(BODY), shift(f, 0.0, 0.0, RETAINER - inner), 0.0088, 0.0011, inner, 6.0);
        finger(m, rest, cyl, intake);

        let guide = [(v2(STEM_R + 0.0004, 0.0290), 0.0), (v2(0.0056, 0.0290), 0.0006), (v2(0.0056, SPRING_SEAT + 0.0060), 0.001), (v2(STEM_R + 0.0004, SPRING_SEAT + 0.0060), 0.0)];
        lathe(m, still, rest, &fillet(&guide, 2, false), 20);
        // Washer that carries the outer spring.
        ring(m, still.with(BODY), shift(rest, 0.0, 0.0, SPRING_SEAT - 0.0016), 0.0052, 0.0150, 0.0016, 0.0004, 28);
        valve_spring(m, still.with(M::SteelDark), shift(rest, 0.0, 0.0, SPRING_SEAT - 0.0001), 0.0128, 0.0016, RETAINER - SPRING_SEAT - travel, 5.0);
        // Hardened seat ring in the chamber roof.
        ring(m, still.with(M::SteelDark), shift(rest, 0.0, 0.0, 0.0042), r - 0.0012, r + 0.0022, 0.0048, 0.0004, 28);
    }
}

/// `coil_spring` with a quarter of its triangles: 96 of them stand in the heads, seen only in x-ray.
#[allow(clippy::too_many_arguments)]
fn valve_spring(m: &mut MeshBuffer, s: Surf, at: Mat4, r: f32, wire: f32, length: f32, turns: f32) {
    let n = (turns * 18.0) as usize;
    let path: Vec<Vec3> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            // The end coils lie flat.
            let rise = ((t * turns - 0.6) / (turns - 1.2)).clamp(0.0, 1.0);
            let (sn, cs) = (t * turns * TAU).sin_cos();
            at.transform_point3(v(r * cs, r * sn, wire + rise * (length - 2.0 * wire)))
        })
        .collect();
    sweep(m, s, &path, &circle(Vec2::ZERO, wire, 6), at.transform_vector3(Vec3::Z));
}

/// Finger follower: pivots on its shaft, carries the roller under the lobe, pushes the stem tip.
fn finger(m: &mut MeshBuffer, rest: Mat4, cyl: usize, intake: bool) {
    let part = if intake { PartId::IntakeFollowers } else { PartId::ExhaustFollowers }.nth(cyl);
    let s = Surf::new(BODY, part);
    let roller = roller(cyl, intake);
    // The side profile lies in the frame's XZ plane and is extruded along the crank.
    let turned = follower(cyl, intake, crank::valve_lift(cyl, 0.0, intake)) * rest;
    let side = turned * Mat4::from_cols(Vec3::X.extend(0.0), Vec3::Z.extend(0.0), -Vec3::Y.extend(0.0), glam::Vec4::W);
    let pad = v2(0.0, TIP + PAD_R + 0.00005);
    let mut beam: Vec<Vec2> = (0..=8).map(|i| pad + Vec2::from_angle(-PI * 0.5 + (i as f32 / 4.0 - 1.0) * 0.62) * PAD_R).collect();
    beam.extend((0..=12).map(|i| FOLLOWER_PIVOT + Vec2::from_angle(-1.75 + i as f32 / 12.0 * 3.35) * 0.0070));
    beam.extend([v2(-0.0040, TIP + 0.0064), v2(-0.0056, TIP + 0.0050)]);
    extrude(m, s, shift(side, 0.0, 0.0, -0.0062), &beam, &[circle(FOLLOWER_PIVOT, FINGER_SHAFT_R + 0.0003, 28)], 0.0124, 0.0007);
    let cheek = hull(&[(roller, 0.0042), (v2(roller.x - 0.0060, TIP + 0.0040), 0.0022), (v2(roller.x + 0.0070, TIP + 0.0036), 0.0022)], 20);
    for z in [-0.0070, 0.0050] {
        extrude(m, s, shift(side, 0.0, 0.0, z), &cheek, &[], 0.0020, 0.0005);
    }
    let axle = shift(side, roller.x, roller.y, 0.0);
    ring(m, s.with(GROUND), shift(axle, 0.0, 0.0, -0.0046), 0.0034, ROLLER_R, 0.0092, 0.0006, 36);
    pin(m, s.with(M::SteelDark), shift(axle, 0.0, 0.0, -0.0074), 0.0032, 0.0148, 0.0004, 16);
}

/// Fixed shafts along both sides of each head that the fingers pivot on.
fn finger_shafts(m: &mut MeshBuffer) {
    let s = Surf::new(M::SteelDark, PartId::EngineInternalStatic);
    for (bank, intake) in [(0, true), (0, false), (1, true), (1, false)] {
        let (first, last) = (bank * 6, bank * 6 + 5);
        let p = stem_frame(first, intake, 0.0).transform_point3(v(FOLLOWER_PIVOT.x, 0.0, FOLLOWER_PIVOT.y));
        let (front, tail) = (journal_z(bank, 0) + 0.0060, cylinder_z(last) - 0.0400);
        pin(m, s, Mat4::from_translation(p.with_z(tail)), FINGER_SHAFT_R, front - tail, 0.0006, 24);
    }
}

fn plug_frame(cyl: usize) -> Mat4 {
    bore_frame(cyl, 0.2190) * Mat4::from_rotation_x(-PI * 0.5)
}

fn spark_plug(m: &mut MeshBuffer, cyl: usize) {
    let s = Surf::new(BODY, PartId::EngineInternalStatic);
    let f = plug_frame(cyl);
    thread(m, s, f, 0.0050, 0.0190, 0.0016);
    hex_bolt(m, s, shift(f, 0.0, 0.0, 0.0190), 0.0130, false);
    let body = [(v2(0.0046, 0.0260), 0.0), (v2(0.0046, 0.0480), 0.0010), (v2(0.0026, 0.0520), 0.0006), (v2(0.0026, 0.0580), 0.0006), (v2(0.0, 0.0580), 0.0)];
    lathe(m, s.with(M::TestWhite), f, &fillet(&body, 2, false), 24);
    // Coil stem that meets the plug.
    pin(m, s.with(M::SatinBlackPlastic), shift(f, 0.0, 0.0, 0.0578), 0.0085, 0.0847, 0.0015, 28);
}

/// Bearing caps over every cam journal.
fn cam_caps(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumMachined, PartId::EngineInternalStatic);
    for i in 0..4 {
        let bank = i / 2;
        let c = cam_axis(i);
        let up = crank::bore_axis(bank * 6);
        let x = up.cross(Vec3::Z);
        for k in 0..7 {
            let z = journal_z(bank, k) - 0.0065;
            let f = Mat4::from_cols(x.extend(0.0), up.extend(0.0), Vec3::Z.extend(0.0), v(c.x, c.y, z).extend(1.0));
            let r = JOURNAL_R + 0.0003;
            let mut o: Vec<Vec2> = (0..=20).map(|j| Vec2::from_angle(PI - PI * j as f32 / 20.0) * r).collect();
            o.extend(fillet(&[(v2(0.0250, 0.0), 0.0), (v2(0.0250, 0.0090), 0.002), (v2(0.0150, 0.0120), 0.003), (v2(0.0080, 0.0175), 0.004), (v2(-0.0080, 0.0175), 0.004), (v2(-0.0150, 0.0120), 0.003), (v2(-0.0250, 0.0090), 0.002), (v2(-0.0250, 0.0), 0.0)], 3, false));
            extrude(m, s, f, &o, &[], 0.0130, 0.0008);
            for side in [-1.0f32, 1.0] {
                hex_bolt(m, s.with(M::HardwareZinc), axis(f.transform_point3(v(0.0200 * side, 0.0090, 0.0065)), up), 0.0070, true);
            }
        }
    }
}

/// Points per chain link.
const LINK: usize = 6;

/// A stretch of chain along evenly spaced points, `LINK` to a link: waisted side plates on both sides
/// of the sprocket and a pin at every joint. `ends` says whether the stretch owns its first and last pin.
fn links(m: &mut MeshBuffer, s: Surf, path: &[Vec2], z: f32, ends: bool) {
    let n = path.len();
    let edge = |sign: f32| -> Vec<Vec2> {
        (0..n)
            .map(|k| {
                let d = (path[(k + 1).min(n - 1)] - path[k.saturating_sub(1)]).normalize();
                let w = 0.0026 + 0.0007 * (k as f32 / LINK as f32 * TAU).cos();
                path[k] + v2(d.y, -d.x) * w * sign
            })
            .collect()
    };
    let (outer, inner) = (edge(1.0), edge(-1.0));
    let step = CHAIN_PITCH / LINK as f32;
    for low in [0.0034, -0.0034 - 0.0014] {
        // Built as four strips: ear clipping a loop this fine would leave slivers.
        let at = |p: Vec2, dz: f32| p.extend(z + low + dz);
        let mut band = |a: &[Vec2], az: f32, b: &[Vec2], bz: f32| {
            grid(m, s, n, 2, false, |i, j| (at(if j == 0 { a[i] } else { b[i] }, if j == 0 { az } else { bz }), v2(i as f32 * step, j as f32 * 0.005)));
        };
        band(&outer, 0.0, &outer, 0.0014);
        band(&outer, 0.0014, &inner, 0.0014);
        band(&inner, 0.0014, &inner, 0.0);
        band(&inner, 0.0, &outer, 0.0);
        for (k, turn) in [(0, false), (n - 1, true)] {
            let (a, b) = if turn { (outer[k], inner[k]) } else { (inner[k], outer[k]) };
            grid(m, s, 2, 2, false, |i, j| (at(if i == 0 { a } else { b }, 0.0014 * j as f32), v2(i as f32 * 0.005, j as f32 * 0.0014)));
        }
    }
    let joints = (n - 1) / LINK;
    for k in if ends { 0..joints + 1 } else { 1..joints } {
        pin(m, s, Mat4::from_translation(path[k * LINK].extend(z - 0.0052)), 0.0017, 0.0104, 0.0003, 12);
    }
}

/// Timing chain of a bank in six moving stretches, and its guide rails.
fn chain(m: &mut MeshBuffer, bank: usize) {
    let z = CHAIN_Z[bank];
    let wheels = chain_wheels(bank);
    let runs = [0, 1, 2].map(|i| chain_run(bank, i));
    // Pins sit in the gaps between the sprocket teeth.
    let wraps: Vec<(f32, f32)> = (0..3)
        .map(|i| {
            let (c, (teeth, _)) = wheels[i];
            let angle = |p: Vec2| (p.y - c.y).atan2(p.x - c.x);
            let step = TAU / teeth as f32;
            let (from, to) = (angle(runs[(i + 2) % 3][1]), angle(runs[i][0]));
            let turn = (to - from).rem_euclid(TAU);
            let first = ((from / step - 0.5).ceil() + 0.5) * step;
            (first, ((from + turn - first) / step).floor() * step)
        })
        .collect();
    for i in 0..3 {
        let part = PartId::TimingChain.nth(bank * 6 + i);
        let s = Surf::new(BODY, part);
        let (c, (teeth, r)) = wheels[i];
        let on = |a: f32| c + Vec2::from_angle(a) * r;
        let (first, turn) = wraps[i];
        let n = (turn * teeth as f32 / TAU).round() as usize * LINK;
        links(m, s, &(0..=n).map(|k| on(first + turn * k as f32 / n as f32)).collect::<Vec<_>>(), z, true);

        // The run takes over at the last pin of this wheel and hands over at the first of the next.
        let (next, (_, next_r)) = wheels[(i + 1) % 3];
        let end = (runs[i][0] - c).to_angle();
        let start = (runs[i][1] - next).to_angle();
        let rest = (end - first - turn).rem_euclid(TAU);
        let lead = (wraps[(i + 1) % 3].0 - start).rem_euclid(TAU);
        let mut dense: Vec<Vec2> = (0..4).map(|k| on(end - rest * (1.0 - k as f32 / 4.0))).collect();
        dense.extend(runs[i]);
        dense.extend((1..=4).map(|k| next + Vec2::from_angle(start + lead * k as f32 / 4.0) * next_r));
        let total: f32 = dense.windows(2).map(|w| w[0].distance(w[1])).sum();
        let n = (total / CHAIN_PITCH).round() as usize * LINK;
        let (mut j, mut run) = (0, 0.0);
        let even: Vec<Vec2> = (0..=n)
            .map(|k| {
                let want = total * k as f32 / n as f32;
                while j + 2 < dense.len() && run + dense[j].distance(dense[j + 1]) < want {
                    run += dense[j].distance(dense[j + 1]);
                    j += 1;
                }
                dense[j].lerp(dense[j + 1], ((want - run) / dense[j].distance(dense[j + 1])).clamp(0.0, 1.0))
            })
            .collect();
        links(m, Surf { part: part.nth(3), ..s }, &even, z, false);
    }
    // Guide rails along the two long runs.
    let dark = Surf::new(M::InteriorPlastic, PartId::EngineInternalStatic);
    for (wheel, sign) in [(1, -1.0f32), (2, 1.0)] {
        let (a, (_, ra)) = wheels[0];
        let (b, (_, rb)) = wheels[wheel];
        let d = (b - a).normalize();
        let nrm = v2(-d.y, d.x) * sign;
        let at = |t: f32| (a.lerp(b, t) + nrm * (ra + (rb - ra) * t + 0.0068)).extend(CHAIN_Z[bank]);
        sweep(m, dark, &[at(0.24), at(0.50), at(0.76)], &rect(0.0050, 0.0090, 0.0012), nrm.extend(0.0));
    }
}
