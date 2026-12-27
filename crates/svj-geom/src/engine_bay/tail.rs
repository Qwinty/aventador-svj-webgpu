//! Tail of the engine behind the belt: cast bracket on posts, alternator and compressor flanged to its
//! back, oil pump housing in the middle and the rear mount below it.
//!
//! After `real_l539_engine_standalone3` and `real_l539_engine_3` (LP700-4, engine on a stand). The struts of our
//! rear frame and the anti-roll bar stand where the bracket's long arm is there, so both machines sit closer to
//! the engine here.
use super::loft::*;
use super::{ROUND_LARGE, ROUND_PIPE};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};
use svj_sim::drives::PULLEYS;

const CAST: Surf = Surf { mat: M::AluminumCast, part: PartId::EngineExternal };
const BOLT: Surf = Surf { mat: M::HardwareZinc, part: PartId::EngineExternal };
const DARK: Surf = Surf { mat: M::SatinBlackPlastic, part: PartId::EngineExternal };
/// Bracket plate along Z: face towards the belt, face the machines are flanged to.
const PLATE: [f32; 2] = [-1.4120, -1.4420];
/// Radius of the rollers inside the belt.
const ROLLER_R: f32 = 0.0200;

/// Local +Z towards the tail, local X = car −X.
fn tailwards(p: Vec2, z: f32) -> Mat4 {
    Mat4::from_translation(p.extend(z)) * Mat4::from_rotation_y(PI)
}

pub fn build(m: &mut MeshBuffer) {
    bracket(m);
    alternator(m, PULLEYS[2].0);
    compressor(m, PULLEYS[3].0);
    pump_and_mount(m);
}

/// Middle of the roller that runs on the inner side of the belt between the water pump and machine `i`.
fn roller(i: usize) -> Vec2 {
    let ((a, ra), (b, rb)) = (PULLEYS[0], PULLEYS[i]);
    let d = (b - a).normalize();
    let up = if d.x > 0.0 { d.perp() } else { -d.perp() };
    (a + b) * 0.5 + up * ((ra + rb) * 0.5 - ROLLER_R - 0.0006)
}

fn bracket(m: &mut MeshBuffer) {
    let (r, l) = (PULLEYS[2].0, PULLEYS[3].0);
    let half = |c: Vec2, p: Vec2, s: f32| -> Vec<Vec2> {
        [(0.0400, 0.5280), (0.0760, p.y - 0.0060), (0.0900, p.y + 0.0160), (0.1060, p.y + 0.0140), (0.1420, c.y + 0.0500), (0.1900, c.y + 0.0460), (0.2160, c.y + 0.0100), (0.2120, c.y - 0.0300), (0.1840, c.y - 0.0500), (0.1120, 0.4640), (0.0580, 0.4020)]
            .iter()
            .map(|&(x, y)| v2(x * s, y))
            .collect()
    };
    let (pr, pl) = (roller(2), roller(3));
    let mut outline = half(l, pl, 1.0);
    outline.extend(half(r, pr, -1.0).into_iter().rev());
    // Counter-clockwise.
    outline.reverse();
    let area: f32 = (0..outline.len()).map(|i| outline[i].perp_dot(outline[(i + 1) % outline.len()])).sum();
    if area < 0.0 {
        outline.reverse();
    }
    let shape = rounded(&outline, 0.0060, 4);
    let mut holes = Vec::new();
    for (s, c) in [(1.0f32, l), (-1.0, r)] {
        holes.push(circle(c, 0.0210, 28));
        let mut h: Vec<Vec2> = [(0.0660, 0.4760), (0.1080, 0.5000), (0.1130, 0.5480), (0.0900, 0.5560)].iter().map(|&(x, y)| v2(x * s, y)).collect();
        if s < 0.0 {
            h.reverse();
        }
        holes.push(rounded(&h, 0.0060, 4));
    }
    let at = Mat4::from_translation(Vec3::Z * PLATE[1]);
    extrude(m, CAST, at, &shape, &holes, PLATE[0] - PLATE[1], 0.0024);
    // Rim and ribs that stand proud on the back.
    let rib = |m: &mut MeshBuffer, p: &[Vec2], h: f32| {
        let path: Vec<Vec3> = p.iter().map(|p| p.extend(PLATE[1] - h * 0.5 + 0.0010)).collect();
        sweep(m, CAST, &path, &rect(h + 0.0020, 0.0056, 0.0012), Vec3::Z);
    };
    let c = v2(0.0, 0.5000);
    let mut rim: Vec<Vec2> = shape.iter().map(|&p| p + (c - p).normalize() * 0.0050).collect();
    rim.push(rim[0]);
    rib(m, &rim, 0.0080);
    for (s, c, p) in [(1.0f32, l, pl), (-1.0, r, pr)] {
        rib(m, &[v2(0.0480 * s, 0.4900), v2(c.x - 0.0520 * s, c.y - 0.0130)], 0.0120);
        rib(m, &[v2(0.0500 * s, 0.5140), v2(p.x, p.y - 0.0100)], 0.0060);
        // Post through the belt to the timing cover, with the roller on it.
        let f = tailwards(p, -1.3440);
        pin(m, CAST, f, 0.0085, -PLATE[0] - 1.3440 + 0.0020, 0.0010, ROUND_PIPE);
        lathe(m, CAST, f, &fillet(&[(v2(0.0085, 0.0050), 0.0), (v2(0.0170, 0.0050), 0.0), (v2(0.0130, 0.0220), 0.003), (v2(0.0085, 0.0300), 0.0)], 3, false), ROUND_PIPE);
        let wheel = [(v2(0.0080, 0.0380), 0.0), (v2(ROLLER_R - 0.0040, 0.0380), 0.001), (v2(ROLLER_R, 0.0396), 0.001), (v2(ROLLER_R, 0.0610), 0.001), (v2(ROLLER_R - 0.0040, 0.0620), 0.001), (v2(0.0080, 0.0600), 0.0)];
        lathe(m, DARK, f, &fillet(&wheel, 2, false), 40);
        hex_bolt(m, BOLT, tailwards(p, PLATE[1] + 0.0002), 0.0110, true);
    }
}

/// Bolt eyes round a machine, seated on the bracket.
fn eyes(m: &mut MeshBuffer, f: Mat4, r: f32, angles: &[f32], h: f32) {
    for a in angles {
        let g = shift(f, a.cos() * r, a.sin() * r, -0.0004);
        pin(m, CAST, g, 0.0100, h, 0.0020, 24);
        hex_bolt(m, BOLT, shift(g, 0.0, 0.0, h), 0.0100, true);
    }
}

/// Water-cooled alternator: smooth drum, clamped seam, two bright coolant necks at the tail.
fn alternator(m: &mut MeshBuffer, c: Vec2) {
    let f = tailwards(c, PLATE[1] + 0.0006);
    let drum = [
        (v2(0.0, 0.0), 0.0), (v2(0.0480, 0.0), 0.003), (v2(0.0540, 0.0060), 0.004), (v2(0.0540, 0.0360), 0.001), (v2(0.0565, 0.0375), 0.001), (v2(0.0565, 0.0465), 0.001), (v2(0.0540, 0.0480), 0.001), (v2(0.0540, 0.0680), 0.005), (v2(0.0470, 0.0740), 0.002),
        (v2(0.0470, 0.0800), 0.003), (v2(0.0300, 0.0840), 0.002), (v2(0.0, 0.0840), 0.0),
    ];
    lathe(m, CAST, f, &fillet(&drum, 3, false), ROUND_LARGE);
    eyes(m, f, 0.0560, &[0.5, 2.5, 4.4], 0.0300);
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU + 0.2;
        torx_bolt(m, BOLT, shift(f, a.cos() * 0.0420, a.sin() * 0.0420, 0.0800), 0.0040);
    }
    for x in [-0.0040, 0.0200] {
        let g = shift(f, x, -0.0290, 0.0826);
        ring(m, CAST, g, 0.0050, 0.0095, 0.0050, 0.0012, 20);
        let neck = [(v2(0.0, 0.0), 0.0), (v2(0.0066, 0.0), 0.0), (v2(0.0066, 0.0270), 0.0006), (v2(0.0076, 0.0290), 0.0006), (v2(0.0066, 0.0330), 0.0006), (v2(0.0040, 0.0330), 0.0), (v2(0.0040, 0.0200), 0.0), (v2(0.0, 0.0200), 0.0)];
        lathe(m, CAST.with(M::SteelPolished), g, &fillet(&neck, 2, false), 20);
    }
    // Cable post under its cap.
    pin(m, DARK, shift(f, -0.0260, -0.0120, 0.0800), 0.0090, 0.0120, 0.0020, 20);
}

/// Refrigerant compressor: clutch housing, ribbed block with four long bolts, connection block on top.
fn compressor(m: &mut MeshBuffer, c: Vec2) {
    let f = tailwards(c, PLATE[1] + 0.0006);
    let body = [(v2(0.0, 0.0), 0.0), (v2(0.0440, 0.0), 0.003), (v2(0.0470, 0.0050), 0.003), (v2(0.0470, 0.0170), 0.002), (v2(0.0400, 0.0190), 0.0), (v2(0.0400, 0.0800), 0.006), (v2(0.0300, 0.0880), 0.004), (v2(0.0, 0.0880), 0.0)];
    lathe(m, CAST, f, &fillet(&body, 3, false), ROUND_LARGE);
    // Square block in three slices.
    for (z0, z1, h) in [(0.0200, 0.0420, 0.0430), (0.0430, 0.0600, 0.0440), (0.0610, 0.0800, 0.0420)] {
        extrude(m, CAST, shift(f, 0.0, 0.0, z0), &rounded(&[v2(-h, -h), v2(h, -h), v2(h, h), v2(-h, h)], 0.0160, 6), &[], z1 - z0, 0.0024);
    }
    for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        pin(m, CAST, shift(f, x * 0.0340, y * 0.0340, 0.0170), 0.0080, 0.0640, 0.0016, 20);
        hex_bolt(m, BOLT, shift(f, x * 0.0340, y * 0.0340, 0.0808), 0.0080, false);
    }
    eyes(m, f, 0.0530, &[0.0, PI, PI * 1.5], 0.0150);
    // Connection block with both unions and the plug of the clutch.
    let top = Mat4::from_translation(v(c.x + 0.0040, c.y + 0.0480, -1.4900));
    bevel_box(m, CAST, top, v(0.0500, 0.0180, 0.0340), 0.0030);
    for x in [-0.0130, 0.0130] {
        let g = top * Mat4::from_translation(v(x, 0.0085, 0.0)) * Mat4::from_rotation_x(-PI * 0.5);
        ring(m, CAST.with(M::AluminumMachined), g, 0.0060, 0.0100, 0.0070, 0.0012, 20);
        pin(m, DARK, g, 0.0070, 0.0060, 0.0010, 20);
    }
    bevel_box(m, DARK, Mat4::from_translation(v(c.x - 0.0300, c.y + 0.0420, -1.4640)), v(0.0180, 0.0160, 0.0200), 0.0020);
}

/// Oil pump housing between the lower timing cover and the bracket, and the foot that rests on the mount.
fn pump_and_mount(m: &mut MeshBuffer) {
    let row = |w: f32, y0: f32, y1: f32, z: f32| [v(-w, y0, z), v(w, y0, z), v(w, y1, z), v(-w, y1, z)].to_vec();
    let housing = [row(0.0460, 0.3860, 0.4780, -1.3550), row(0.0460, 0.3860, 0.4780, -1.4460), row(0.0420, 0.3900, 0.4680, -1.4700), row(0.0300, 0.3840, 0.4440, -1.4960), row(0.0260, 0.3760, 0.4180, -1.5200)];
    solid(m, CAST, &housing, Facets::new(0.0100, 0.0050).step(0.03));
    for (x, y) in [(-0.0560, 0.4720), (0.0560, 0.4720), (-0.0540, 0.4240), (0.0540, 0.4240)] {
        hex_bolt(m, BOLT, tailwards(v2(x, y), PLATE[1] + 0.0002), 0.0090, true);
    }
    // Pressure relief valve on the left cheek.
    let valve = [(v2(0.0, 0.0), 0.0), (v2(0.0110, 0.0), 0.0), (v2(0.0110, 0.0100), 0.001), (v2(0.0080, 0.0130), 0.001), (v2(0.0, 0.0130), 0.0)];
    lathe(m, BOLT, axis(v(0.0440, 0.4280, -1.4300), Vec3::X), &fillet(&valve, 2, false), 24);

    // Three-lobed foot, its pockets open upwards and back.
    let n = v(0.0, 0.5500, -0.8350).normalize();
    let f = frame(v(0.0, 0.3930, -1.5250), n, Vec3::X.cross(n) * -1.0);
    let lobes: Vec<Vec2> = (0..6).map(|i| Vec2::from_angle(PI * 0.5 + i as f32 / 6.0 * TAU) * if i % 2 == 0 { 0.0500 } else { 0.0370 }).collect();
    let rim = rounded(&lobes, 0.0130, 5);
    extrude(m, CAST, f, &rim, &[], 0.0100, 0.0024);
    let pockets: Vec<Vec<Vec2>> = (0..3)
        .map(|i| {
            let a = PI * 0.5 + i as f32 / 3.0 * TAU;
            rounded(&[Vec2::from_angle(a - 0.62) * 0.0190, Vec2::from_angle(a - 0.40) * 0.0370, Vec2::from_angle(a + 0.40) * 0.0370, Vec2::from_angle(a + 0.62) * 0.0190], 0.0040, 3)
        })
        .collect();
    extrude(m, CAST, shift(f, 0.0, 0.0, 0.0090), &rim, &pockets, 0.0150, 0.0016);
    ring(m, CAST, shift(f, 0.0, 0.0, 0.0220), 0.0070, 0.0130, 0.0060, 0.0014, ROUND_PIPE);
    socket_bolt(m, BOLT, shift(f, 0.0, 0.0, 0.0236), 0.0060);
    // Its spigot stands in the rubber of the mount: close to the roll axis, where the engine hardly moves.
    let seat = v(0.0, 0.3560, -1.5480);
    pin(m, CAST, axis(seat - Vec3::Y * 0.0004, Vec3::Y), 0.0190, 0.0300, 0.0020, ROUND_PIPE);
    let fixed = Surf::new(M::HardwareBlackOxide, PartId::EngineBayTrim);
    lathe(m, fixed.with(M::HoseRubber), axis(v(seat.x, 0.3080, seat.z), Vec3::Y), &fillet(&[(v2(0.0, 0.0), 0.0), (v2(0.0300, 0.0), 0.003), (v2(0.0240, 0.0240), 0.006), (v2(0.0260, seat.y - 0.3080), 0.003), (v2(0.0, seat.y - 0.3080), 0.0)], 4, false), ROUND_LARGE);
    lathe(m, fixed, axis(v(seat.x, 0.2960, seat.z), Vec3::Y), &fillet(&[(v2(0.0, 0.0), 0.0), (v2(0.0340, 0.0), 0.002), (v2(0.0340, 0.0200), 0.001), (v2(0.0308, 0.0200), 0.001), (v2(0.0308, 0.0130), 0.0), (v2(0.0, 0.0130), 0.0)], 2, false), ROUND_LARGE);
    // Folded bracket down to the cross tube.
    for x in [-0.0260, 0.0260] {
        let leg = [v(x, 0.3000, seat.z + 0.0060), v(x, 0.2600, seat.z), v(x, 0.2050, -1.5880)];
        sweep(m, fixed, &bend(&leg, 0.0200, 4), &rect(0.0060, 0.0340, 0.0010), Vec3::X);
    }
}
