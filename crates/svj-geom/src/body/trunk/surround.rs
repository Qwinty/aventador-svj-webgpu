//! Black moulding between the seal and the panels, with everything set into it: wells for hinges and strut,
//! grilles, latch, screws, plugs, the filler cap of the washer.
use super::sheet::{Rim, Sheet};
use super::{p, skin, v2, whole, LidEdge, SealLine, EDGE_STEPS, N, STATIC};
use crate::hardware::{axis, bevel_box, fillet, frame, grid, hex_bolt, lathe, pin, rounded, sweep, torx_bolt, tube, Surf};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

/// Where it ends under the carbon ramp of the vent instead of the panels: number of the point, place.
const RAMP: [(usize, Vec3); 4] = [(6, p(0.540, 0.7820, 1.479)), (7, p(0.606, 0.7840, 1.500)), (8, p(0.611, 0.7465, 1.588)), (9, p(0.796, 0.7585, 1.463))];
/// Elsewhere it reaches a little under the panels, and lies this far under them; less over the headlamp.
const LAP: f32 = 0.0055;
const UNDER: f32 = 0.0190;
const LAMP: [(usize, f32); 5] = [(12, 0.002), (13, 0.003), (14, 0.003), (15, 0.003), (16, 0.002)];
/// The surround starts this far under the middle of the seal.
const FOOT: f32 = 0.0085;

const SOFT: Rim = Rim { round: 0.0022, proud: 0.0004, draft: 0.0010 };
const DARK: Surf = STATIC.with(M::MatteBlackCavity);
const BLACK: Surf = STATIC.with(M::HardwareBlackOxide);

/// Height at `z` on a line of (z, y) points, falling z.
fn on(line: &[Vec2], z: f32) -> f32 {
    let i = (1..line.len() - 1).find(|&i| z > line[i].x).unwrap_or(line.len() - 1);
    let (a, b) = (line[i - 1], line[i]);
    a.y + (b.y - a.y) * ((z - a.x) / (b.x - a.x)).clamp(0.0, 1.0)
}

/// The moulding, and its rear edge from right to left.
fn sheet(line: &SealLine, lid: &LidEdge, top: &dyn Fn(Vec2) -> f32) -> (Sheet, Vec<Vec3>) {
    const PER: usize = EDGE_STEPS;
    const ACROSS: usize = 20;
    let (seal, _) = line.thin(PER);
    let set = |k: usize| RAMP.iter().find(|r| r.0 == k).map(|r| r.1);
    let lift = |k: usize| LAMP.iter().find(|r| r.0 == k).map_or(0.0, |r| r.1);
    let free: Vec<Vec3> = lid.moved(LAP).into_iter().map(|q| q.with_y(top(v2(q.x.max(1e-4), q.z)) - UNDER)).collect();
    let edge: Vec<Vec3> = (0..free.len())
        .map(|i| {
            let k = (i / PER).min(N - 2);
            let t = i as f32 / PER as f32 - k as f32;
            match (set(k), set(k + 1)) {
                (None, None) => free[i] + Vec3::Y * (lift(k) * (1.0 - t) + lift(k + 1) * t),
                (a, b) => a.unwrap_or(free[k * PER]).lerp(b.unwrap_or(free[(k + 1) * PER]), t),
            }
        })
        .collect();
    let rows: Vec<Vec<Vec3>> = (0..ACROSS)
        .map(|j| {
            let t = j as f32 / (ACROSS - 1) as f32;
            whole((0..edge.len()).map(|i| (seal[i] - Vec3::Y * FOOT).lerp(edge[i], t) - Vec3::Y * (0.0320 * t * (1.0 - t))).collect())
        })
        .collect();
    let mut m = MeshBuffer::default();
    skin(&mut m, STATIC, &rows);
    // As far as the hinge wells.
    let rear = &edge[..=5 * PER];
    let rear = rear[1..].iter().rev().map(|q| q.with_x(-q.x)).chain(rear.iter().copied()).collect();
    (Sheet::new(m, 1.0), rear)
}

/// Dark strip from the rear edge back under the panel below the windscreen: no view into the car there. It lies
/// flat: falling backwards it would run along the line of sight and hide nothing.
fn apron(m: &mut MeshBuffer, rear: &[Vec3]) {
    const DOWN: [Vec3; 4] = [p(0.0, -0.0012, 0.0040), p(0.0, -0.0030, -0.0040), p(0.0, -0.0050, -0.0320), p(0.0, -0.0060, -0.0740)];
    grid(m, DARK, rear.len(), DOWN.len(), false, |i, j| (rear[i] + DOWN[j], v2(rear[i].x, DOWN[j].z)));
}

pub fn build(m: &mut MeshBuffer, line: &SealLine, lid: &LidEdge, top: &dyn Fn(Vec2) -> f32) {
    let (mut s, rear) = sheet(line, lid, top);
    apron(m, &rear);
    for x in [1.0, -1.0] {
        let side = |q: &[Vec2]| -> Vec<Vec2> { q.iter().map(|q| v2(q.x * x, q.y)).collect() };
        // Links of the hinge; the corner beside the seal is cut off.
        let hinge = [v2(0.4765, 1.4980), v2(0.5275, 1.4980), v2(0.5275, 1.7870), v2(0.5020, 1.7870), v2(0.4865, 1.7600), v2(0.4765, 1.7370)];
        s.well(m, &rounded(&side(&hinge), 0.0050, 4), SOFT, STATIC, DARK, &|q| on(&[v2(1.792, 0.638), v2(1.660, 0.630), v2(1.580, 0.670), v2(1.494, 0.698)], q.y));
        // Gas strut; the right side has the same slot.
        let slot = [v2(0.5385, 1.6380), v2(0.5700, 1.6380), v2(0.5700, 1.9120), v2(0.5385, 1.9120)];
        s.well(m, &rounded(&side(&slot), 0.0080, 5), SOFT, STATIC, DARK, &|q| on(&[v2(1.912, 0.604), v2(1.638, 0.686)], q.y));
        grille(m, &mut s, x);
        s.hole(m, v2(0.6250 * x, 1.7310), 0.0085, 0.0150, STATIC, DARK);
        s.hole(m, v2(0.5450 * x, 1.9810), 0.0095, 0.0150, STATIC, DARK);
        // Plug beside the open hole.
        let q = v2(0.6480 * x, 1.7550);
        pin(m, STATIC, axis(s.at(q) - s.normal(q) * 0.0010, s.normal(q)), 0.0115, 0.0024, 0.0008, 28);
        for q in [v2(0.1780, 2.2270), v2(0.0690, 2.1530), v2(0.4060, 2.1440), v2(0.5230, 2.0790), v2(0.6650, 1.8000), v2(0.4605, 1.6420)] {
            screw(m, &mut s, v2(q.x * x, q.y));
        }
        lug(m, &mut s, x);
        // Joint between the front and the side moulding.
        let seam: Vec<Vec3> = (0..=10).map(|i| v2(0.4180, 2.1200).lerp(v2(0.4700, 2.1700), i as f32 / 10.0)).map(|q| s.at(v2(q.x * x, q.y)) + Vec3::Y * 0.0001).collect();
        tube(m, DARK, &seam, 0.0010, 8);
    }
    flap(m, &s);
    cap(m, &s);
    latch(m, &mut s);
    s.write(m);
}

/// Air outlet beside the seal: slats along the car's width, ribs across them.
fn grille(m: &mut MeshBuffer, s: &mut Sheet, x: f32) {
    let q = [v2(0.316, 1.598), v2(0.448, 1.606), v2(0.448, 1.668), v2(0.316, 1.640)].map(|q| v2(q.x * x, q.y));
    let y = s.at(v2(0.38 * x, 1.63)).y;
    let slope = (s.at(v2(0.38 * x, 1.64)).y - s.at(v2(0.38 * x, 1.61)).y) / 0.03;
    s.well(m, &rounded(&q, 0.0035, 3), Rim { round: 0.0016, proud: 0.0003, draft: 0.0004 }, STATIC, DARK, &|q| y - 0.0160 + slope * (q.y - 1.63));
    let bar = |m: &mut MeshBuffer, a: Vec2, b: Vec2, w: f32, h: f32, down: f32| {
        let (a, b) = (s.at(v2(a.x * x, a.y)), s.at(v2(b.x * x, b.y)));
        let n = s.normal(v2((a.x + b.x) * 0.5, (a.z + b.z) * 0.5));
        let up = n.cross(b - a).normalize();
        bevel_box(m, STATIC, frame((a + b) * 0.5 - n * (down + h * 0.5), n, up), p(a.distance(b), w, h), 0.0004);
    };
    for i in 0..9 {
        let z = 1.6070 + i as f32 * 0.0066;
        let from = 0.3155 + ((z - 1.6395) / 0.0280).max(0.0) * 0.1320;
        let to = 0.4485;
        if to - from > 0.02 {
            bar(m, v2(from, z), v2(to, z), 0.0018, 0.0060, 0.0012);
        }
    }
    for (x, z1) in [(0.3600, 1.6485), (0.4040, 1.6580)] {
        bar(m, v2(x, 1.6020), v2(x, z1), 0.0030, 0.0060, 0.0008);
    }
}

/// Torx screw with its washer in a shallow round seat.
fn screw(m: &mut MeshBuffer, s: &mut Sheet, q: Vec2) {
    let n = s.normal(q);
    s.hole(m, q, 0.0105, 0.0026, STATIC, STATIC);
    let at = axis(s.at(q) - n * 0.0030, n);
    pin(m, BLACK, at, 0.0080, 0.0014, 0.0004, 24);
    torx_bolt(m, BLACK, at * Mat4::from_translation(Vec3::Z * 0.0013), 0.0055);
}

/// Painted tab of the fender, bolted down in a pocket of the moulding.
fn lug(m: &mut MeshBuffer, s: &mut Sheet, x: f32) {
    let pocket = [v2(0.6240, 1.8540), v2(0.6700, 1.8540), v2(0.6660, 1.8890), v2(0.6240, 1.8890)].map(|q| v2(q.x * x, q.y));
    let c = v2(0.6430 * x, 1.8710);
    let y = s.at(c).y - 0.0110;
    s.well(m, &rounded(&pocket, 0.0050, 4), SOFT, STATIC, DARK, &|_| y);
    let paint = STATIC.with(M::BodyPaint);
    let top = s.at(c).y - 0.0025;
    let outline = fillet(&[(v2(0.6320, 1.8610), 0.0080), (v2(0.6860, 1.8580), 0.0), (v2(0.6860, 1.8840), 0.0), (v2(0.6320, 1.8810), 0.0080)], 5, true);
    // Seen from above: x mirrored so that the outline keeps its sense.
    let at = Mat4::from_cols(Vec3::X.extend(0.0), Vec3::NEG_Z.extend(0.0), Vec3::Y.extend(0.0), p(0.0, top, 0.0).extend(1.0));
    let q: Vec<Vec2> = outline.iter().map(|q| v2(q.x * x, -q.y)).collect();
    crate::hardware::extrude(m, paint, at, &q, &[], 0.0020, 0.0006);
    let bolt = axis(p(c.x, top + 0.0019, c.y), Vec3::Y);
    pin(m, BLACK, bolt, 0.0090, 0.0014, 0.0004, 24);
    torx_bolt(m, BLACK, bolt * Mat4::from_translation(Vec3::Z * 0.0013), 0.0062);
    // Threaded boss under it.
    pin(m, STATIC, axis(p(c.x, y - 0.0005, c.y), Vec3::Y), 0.0070, top - y + 0.0007, 0.0004, 20);
}

/// Service flap in the middle of the trough behind the seal.
fn flap(m: &mut MeshBuffer, s: &Sheet) {
    let at = |z: f32| {
        let q = v2(0.0, z);
        frame(s.at(q), s.normal(q), Vec3::Z)
    };
    let up = |d: f32| Mat4::from_translation(Vec3::Z * d);
    bevel_box(m, STATIC, at(1.6640) * up(-0.0025), p(0.1560, 0.0230, 0.0120), 0.0022);
    bevel_box(m, STATIC, at(1.6320) * up(-0.0015), p(0.1480, 0.0390, 0.0130), 0.0022);
    for x in [-0.0480, 0.0480] {
        bevel_box(m, STATIC, at(1.6320) * Mat4::from_translation(p(x, 0.0, 0.0055)), p(0.0040, 0.0300, 0.0016), 0.0005);
    }
}

/// Filler cap of the screen washer, on the left.
fn cap(m: &mut MeshBuffer, s: &Sheet) {
    let q = v2(0.6030, 1.7970);
    let n = s.normal(q);
    let grey = STATIC.with(M::SatinGreyPlastic);
    let at = axis(s.at(q) - n * 0.0040, n);
    let profile = fillet(
        &[(v2(0.0, 0.0), 0.0), (v2(0.0235, 0.0), 0.0), (v2(0.0235, 0.0065), 0.0010), (v2(0.0212, 0.0075), 0.0006), (v2(0.0205, 0.0125), 0.0022), (v2(0.0120, 0.0138), 0.0), (v2(0.0, 0.0138), 0.0)],
        4,
        false,
    );
    lathe(m, grey, at, &profile, 48);
    let grip = frame(s.at(q) + n * 0.0110, n, Vec3::Z);
    bevel_box(m, grey, grip, p(0.0340, 0.0085, 0.0080), 0.0025);
    // Ribs along the grip's sides.
    for i in -4..=4 {
        for y in [-0.0072, 0.0072] {
            bevel_box(m, grey, grip * Mat4::from_translation(p(i as f32 * 0.0036, y, -0.0008)), p(0.0014, 0.0070, 0.0040), 0.0005);
        }
    }
}

/// Middle of the latch; the lid's hook drops in at `HOOK_X`.
pub const LATCH_Z: f32 = 2.2130;
pub const HOOK_X: f32 = -0.1120;

/// Pocket in the front moulding with the steel latch.
fn latch(m: &mut MeshBuffer, s: &mut Sheet) {
    let z = LATCH_Z;
    // A round bay on either long side leaves room for a finger.
    let mut outline = vec![v2(-0.1550, z - 0.0150), v2(-0.1200, z - 0.0150), v2(-0.1160, z - 0.0260), v2(-0.0420, z - 0.0260)];
    outline.extend((0..=8).map(|i| v2(-0.0280, z - 0.0260) + Vec2::from_angle(std::f32::consts::PI * (1.0 + i as f32 / 8.0)) * 0.0135));
    outline.extend([v2(-0.0140, z - 0.0260), v2(0.0660, z - 0.0260), v2(0.0660, z + 0.0270), v2(-0.1160, z + 0.0270), v2(-0.1200, z + 0.0180), v2(-0.1550, z + 0.0180)]);
    outline.dedup_by(|a, b| a.distance(*b) < 1e-3);
    let y = s.at(v2(-0.030, z)).y;
    let base = y - 0.0380;
    s.well(m, &rounded(&outline, 0.0043, 4), SOFT, STATIC, DARK, &|_| base);
    let block = |m: &mut MeshBuffer, s: Surf, x: [f32; 2], y: [f32; 2], z: [f32; 2]| {
        let (a, b) = (p(x[0], y[0], z[0]), p(x[1], y[1], z[1]));
        bevel_box(m, s, Mat4::from_translation((a + b) * 0.5), b - a, 0.0006);
    };
    let (lo, hi) = (base - 0.0005, base + 0.0290);
    block(m, BLACK, [-0.0900, 0.0520], [lo, lo + 0.0035], [z - 0.0232, z + 0.0245]);
    for d in [-0.0135, 0.0135] {
        block(m, BLACK, [-0.1400, -0.0840], [lo, hi], [z + d - 0.0010, z + d + 0.0010]);
        block(m, STATIC.with(M::SteelDark), [-0.0460, 0.0040], [lo + 0.0100, hi + 0.0010], [z + d * 0.4 - 0.0008, z + d * 0.4 + 0.0008]);
    }
    block(m, BLACK, [-0.0860, -0.0420], [lo + 0.0030, hi - 0.0010], [z - 0.0150, z + 0.0150]);
    block(m, BLACK, [0.0000, 0.0440], [lo + 0.0030, hi - 0.0010], [z - 0.0150, z + 0.0150]);
    // Roller at the open end, and the pawl between the blocks.
    pin(m, STATIC.with(M::SteelPolished), axis(p(-0.1330, lo + 0.0140, z - 0.0130), Vec3::Z), 0.0042, 0.0260, 0.0004, 24);
    pin(m, BLACK, axis(p(-0.0210, lo + 0.0170, z - 0.0060), Vec3::Z), 0.0050, 0.0120, 0.0004, 20);
    for (x, d) in [(-0.0640, -0.0193), (0.0220, -0.0193), (-0.0640, 0.0200), (0.0220, 0.0200)] {
        hex_bolt(m, STATIC.with(M::HardwareZinc), axis(p(x, lo + 0.0034, z + d), Vec3::Y), 0.0068, false);
    }
    // Release cable, off to the right.
    let path = [p(-0.0860, lo + 0.0140, z - 0.0100), p(-0.1000, lo + 0.0110, z - 0.0195), p(-0.1120, lo + 0.0030, z - 0.0200)];
    let round: Vec<Vec2> = crate::hardware::circle(Vec2::ZERO, 0.0020, 10);
    sweep(m, STATIC.with(M::HoseRubber), &crate::hardware::spline(&path, 6), &round, Vec3::Y);
}
