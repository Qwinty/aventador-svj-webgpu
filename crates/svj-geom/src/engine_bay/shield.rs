//! Heat shield behind the silencer: one thin dimpled sheet, 43 cm high and 76 cm wide, pressed over a
//! raised middle field, leaning forward at its shoulders and rolled over all round, with a torn collar
//! wired on round either pipe. After a photograph of the tail without bumper; the depth of its relief
//! is judged by eye.
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{FRAC_PI_2, PI, TAU};
use glam::{Quat, Vec2, Vec3};
use svj_core::hardpoints::{v, TAILPIPE_L};
use svj_core::{MaterialId as M, PartId};

/// Height of the sheet where it lies flat, round the pipes.
const SHIELD_Z: f32 = -2.0290;
const PART: PartId = PartId::ExhaustStatic;
/// Where the rolled edges end, ahead of the face.
const EDGE_Z: f32 = -1.9040;
const THICK: f32 = 0.0014;
/// Half of the outline from the middle of the lower edge round to the middle of the upper one.
const OUTLINE: [Vec2; 9] =
    [v2(0.0, 0.3940), v2(0.1500, 0.3940), v2(0.2100, 0.4060), v2(0.3370, 0.4400), v2(0.3690, 0.4700), v2(0.3850, 0.6000), v2(0.3000, 0.7450), v2(0.2820, 0.8190), v2(0.0, 0.8190)];
const HOLE: Vec2 = v2(TAILPIPE_L.x, 0.6000);
const HOLE_R: f32 = 0.0520;
const COLLAR_R: f32 = 0.0780;
/// Folds and dents: middle, half length and half width, direction in degrees, depth (rearward positive).
const DENTS: [(Vec2, Vec2, f32, f32); 12] = [
    (v2(-0.2350, 0.7180), v2(0.0750, 0.0170), 118.0, 0.0085),
    (v2(-0.2050, 0.7000), v2(0.0800, 0.0160), 112.0, -0.0070),
    (v2(0.2450, 0.7120), v2(0.0800, 0.0180), 58.0, 0.0075),
    (v2(0.2060, 0.7150), v2(0.0600, 0.0170), 74.0, -0.0080),
    (v2(-0.0700, 0.7480), v2(0.1100, 0.0200), 4.0, 0.0060),
    (v2(0.1250, 0.7600), v2(0.0700, 0.0180), -9.0, 0.0050),
    (v2(0.0600, 0.5600), v2(0.0550, 0.0800), 12.0, -0.0040),
    (v2(-0.0900, 0.5000), v2(0.0700, 0.0500), 30.0, 0.0040),
    (v2(0.1900, 0.4700), v2(0.0700, 0.0180), 62.0, -0.0055),
    (v2(-0.1850, 0.4600), v2(0.0600, 0.0170), 121.0, -0.0050),
    (v2(0.1000, 0.4350), v2(0.0800, 0.0200), 6.0, 0.0035),
    (v2(-0.3300, 0.4750), v2(0.0350, 0.0160), 35.0, -0.0040),
];

fn sheet() -> Surf {
    Surf::new(M::MonocoqueCarbonMatte, PART)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Half width of the sheet at a height.
fn half_width(y: f32) -> f32 {
    let side = &OUTLINE[1..8];
    let y = y.clamp(side[0].y, side[side.len() - 1].y);
    side.windows(2).find(|w| y <= w[1].y).map_or(0.0, |w| w[0].lerp(w[1], (y - w[0].y) / (w[1].y - w[0].y)).x)
}

/// The pressed relief: how far the sheet stands ahead of (+) or behind (-) its flat height.
fn relief(p: Vec2) -> f32 {
    let ax = p.x.abs();
    let bell = |d: f32, w: f32| (-(d / w).powi(2)).exp();
    let field = smooth((0.2150 - ax) / 0.0550) * smooth((0.7520 - p.y) / 0.0500);
    let mut back = 0.0130 * field + 0.0025 * bell(p.x - 0.0120, 0.0100) * smooth((p.y - 0.4300) / 0.0600);
    back -= 0.0060 * bell(ax - 0.2150, 0.0200) * smooth((0.7400 - p.y) / 0.0800);
    for (c, half, turn, depth) in DENTS {
        let d = Vec2::from_angle(-turn.to_radians()).rotate(p - c);
        back += depth * bell(d.x, half.x) * bell(d.y, half.y);
    }
    let shoulder = smooth((0.0850 - (half_width(p.y) - ax)) / 0.0850) * smooth((p.y - 0.6700) / 0.0800);
    let lean = 0.0170 * smooth((p.y - 0.7300) / 0.0800) + 0.0300 * shoulder;
    let near = p.distance(v2(HOLE.x.copysign(p.x), HOLE.y));
    (lean - back) * smooth((near - COLLAR_R - 0.0020) / 0.0450)
}

fn on_sheet(p: Vec2) -> Vec3 {
    v(p.x, p.y, SHIELD_Z + relief(p))
}

/// Normal of the face, rearwards.
fn normal(p: Vec2) -> Vec3 {
    const H: f32 = 0.0015;
    let slope = |d: Vec2| (relief(p + d) - relief(p - d)) / (2.0 * H);
    v(slope(v2(H, 0.0)), slope(v2(0.0, H)), -1.0).normalize()
}

/// Points at even distances along a line, both ends included.
fn spaced(line: &[Vec2], step: f32) -> Vec<Vec2> {
    let total: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    let n = (total / step).ceil();
    let at = |mut s: f32| {
        for w in line.windows(2) {
            let l = w[0].distance(w[1]);
            if s <= l {
                return w[0].lerp(w[1], s / l.max(1e-6));
            }
            s -= l;
        }
        line[line.len() - 1]
    };
    (0..=n as usize).map(|i| at(total * i as f32 / n)).collect()
}

struct Point {
    at: Vec3,
    n: Vec3,
    uv: Vec2,
}

/// Rows of the face from the hole to the rolled edge, and over that edge.
const FACE: usize = 20;
const ROLL: usize = 5;

/// One half of the sheet: rays from the pipe's hole to the rim, over its rolled edge, and back inside.
fn half(m: &mut MeshBuffer, side: f32) {
    let corners: Vec<(Vec2, f32)> = OUTLINE.iter().enumerate().map(|(i, &p)| (p, if i == 0 || i == 8 { 0.0 } else { 0.0360 })).collect();
    let rim = spaced(&fillet(&corners, 6, false), 0.0125);
    let last = rim.len() - 1;
    let outward: Vec<Vec2> = (0..=last)
        .map(|i| {
            if i == 0 || i == last {
                return v2(0.0, if i == 0 { -1.0 } else { 1.0 });
            }
            let d = rim[(i + 2).min(last)] - rim[i.saturating_sub(2)];
            v2(d.y, -d.x).normalize()
        })
        .collect();
    let roll: Vec<f32> = outward.iter().map(|o| 0.0150 + 0.0150 * smooth(o.y) - 0.0060 * smooth(-o.y)).collect();
    let mut ends: Vec<Vec2> = (0..=last).map(|i| rim[i] - outward[i] * roll[i]).collect();
    let middle = spaced(&[ends[last], ends[0]], 0.0150);
    ends.extend(&middle[1..middle.len() - 1]);

    let x = |p: Vec2| v2(p.x * side, p.y);
    let column = |i: usize| -> Vec<Point> {
        let from = HOLE + (ends[i] - HOLE).normalize() * HOLE_R;
        let mut c: Vec<Point> = (0..=FACE)
            .map(|k| {
                let p = x(from.lerp(ends[i], k as f32 / FACE as f32));
                Point { at: on_sheet(p), n: normal(p), uv: p }
            })
            .collect();
        if i <= last {
            let (e, o) = (x(ends[i]), x(outward[i]));
            let (start, n0, out) = (on_sheet(e), normal(e), v(o.x, o.y, 0.0));
            for k in 1..=ROLL {
                let a = k as f32 / ROLL as f32 * FRAC_PI_2;
                let at = start + out * roll[i] * a.sin() + Vec3::Z * roll[i] * (1.0 - a.cos());
                c.push(Point { at, n: (n0 * a.cos() + out * a.sin()).normalize(), uv: e + o * roll[i] * a });
            }
            let turn = start + out * roll[i] + Vec3::Z * roll[i];
            for k in 1..=3 {
                let z = (EDGE_Z - turn.z) * k as f32 / 3.0;
                c.push(Point { at: turn + Vec3::Z * z, n: out, uv: e + o * (roll[i] * FRAC_PI_2 + z) });
            }
        }
        for k in (0..c.len()).rev() {
            c.push(Point { at: c[k].at - c[k].n * THICK, n: -c[k].n, uv: c[k].uv });
        }
        c
    };
    let columns: Vec<Vec<Point>> = (0..ends.len()).map(column).collect();
    let first: Vec<u32> = columns
        .iter()
        .map(|c| {
            let base = m.vertices.len() as u32;
            for p in c {
                let face = if p.n.z > 0.5 { Vec3::Z } else { -Vec3::Z };
                m.vertex(p.at, p.n, Quat::from_rotation_arc(face, p.n) * Vec3::X, p.uv, M::MonocoqueCarbonMatte, PART);
            }
            base
        })
        .collect();
    // Along the middle line, where the other half goes on, only the two faces have neighbours.
    let inner = FACE + 1;
    let n = columns.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (&columns[i], &columns[j]);
        let rolled = i < last;
        let rows: Vec<(usize, usize)> = if rolled {
            (0..a.len()).map(|k| (k, k)).collect()
        } else {
            (0..=FACE).map(|k| (k, k)).chain((0..inner).map(|k| (a.len() - inner + k, b.len() - inner + k))).collect()
        };
        // The cut edges between the two sides get points of their own, to stay sharp.
        let front = if rolled { FACE + ROLL + 3 } else { FACE };
        let mut rim = |p: (usize, usize), q: (usize, usize), n: Vec3| {
            let [pa, pb, qa, qb] = [a[p.0].at, b[p.1].at, a[q.0].at, b[q.1].at];
            let along = (pb - pa).normalize_or(Vec3::X);
            let base = m.vertices.len() as u32;
            for (at, uv) in [(pa, v2(0.0, 0.0)), (pb, v2(pa.distance(pb), 0.0)), (qb, v2(pa.distance(pb), THICK)), (qa, v2(0.0, THICK))] {
                m.vertex(at, n, along, uv, M::MonocoqueCarbonMatte, PART);
            }
            if (qb - pa).cross(qa - pb).dot(n) > 0.0 {
                m.quad(base, base + 1, base + 2, base + 3);
            } else {
                m.quad(base, base + 3, base + 2, base + 1);
            }
        };
        let hole = a[0].at + b[0].at;
        rim(rows[0], rows[rows.len() - 1], v(2.0 * HOLE.x * side - hole.x, 2.0 * HOLE.y - hole.y, 0.0).normalize());
        if rolled {
            rim(rows[front], rows[front + 1], Vec3::Z);
        }
        for k in (0..rows.len() - 1).filter(|k| *k != front) {
            let (p, q) = (rows[k], rows[k + 1]);
            let (pa, pb, qa, qb) = (&a[p.0], &b[p.1], &a[q.0], &b[q.1]);
            let facing = (qb.at - pa.at).cross(pb.at - qa.at).dot(pa.n + pb.n + qa.n + qb.n);
            let [pa, pb, qa, qb] = [first[i] + p.0 as u32, first[j] + p.1 as u32, first[i] + q.0 as u32, first[j] + q.1 as u32];
            if facing < 0.0 {
                m.quad(pa, pb, qb, qa);
            } else {
                m.quad(pa, qa, qb, pb);
            }
        }
    }
}

/// Collar of the same sheet round a pipe, its inner edge torn, held by twisted wires.
fn collar(m: &mut MeshBuffer, side: f32) {
    let c = v(HOLE.x * side, HOLE.y, SHIELD_Z);
    const N: usize = 72;
    // Profile from the torn inner edge to the outer one: radius, height behind the sheet, share of the tear.
    let profile = [(0.0480, 0.0190, 0.0022), (0.0510, 0.0135, 0.0014), (0.0540, 0.0100, 0.0008), (0.0590, 0.0066, 0.0003), (0.0640, 0.0044, 0.0), (0.0710, 0.0026, 0.0), (COLLAR_R, 0.0017, 0.0006)];
    let at = |i: usize, (r, back, tear): (f32, f32, f32), ahead: f32| -> Vec3 {
        let a = (i % N) as f32 / N as f32 * TAU;
        let wave = (a * 5.0 + side).sin() * 0.5 + (a * 11.0).sin() * 0.3 + (a * 23.0 + side * 2.0).sin() * 0.35;
        let d = Vec2::from_angle(a) * (r + wave * tear - ahead * 0.7);
        c + v(d.x, d.y, ahead - back - wave * tear)
    };
    let (inner, outer, k) = (profile[0], profile[profile.len() - 1], profile.len());
    let flat = |p: Vec3| (p, v2(p.x, p.y));
    let edge = |i: usize, e: (f32, f32, f32), t: f32| (at(i, e, t), v2(i as f32 / N as f32 * TAU * e.0, t));
    const DEEP: f32 = 0.0010;
    grid(m, sheet(), N, k, true, |i, j| flat(at(i, profile[j], 0.0)));
    grid(m, sheet(), N, k, true, |i, j| flat(at(i, profile[k - 1 - j], DEEP)));
    grid(m, sheet(), N, 2, true, |i, j| edge(i, outer, j as f32 * DEEP));
    grid(m, sheet(), N, 2, true, |i, j| edge(i, inner, (1 - j) as f32 * DEEP));
    let wire = sheet().with(M::SteelPolished);
    for k in 0..8 {
        let a = (k as f32 + 0.35 + 0.12 * (k as f32 * 2.3 + side).sin()) / 8.0 * TAU;
        let (out, along) = (Vec2::from_angle(a), Vec2::from_angle(a + PI * 0.5));
        let p = |r: f32, t: f32, back: f32| c + v(out.x * r + along.x * t, out.y * r + along.y * t, -back);
        let twist = p(COLLAR_R + 0.0020, 0.0, 0.0045);
        tube(m, wire, &[p(COLLAR_R - 0.0050, 0.0, 0.0012), p(COLLAR_R - 0.0020, 0.0, 0.0042), twist], 0.0011, 6);
        for t in [-1.0f32, 1.0] {
            tube(m, wire, &[p(COLLAR_R + 0.0010, 0.0, 0.0045), p(COLLAR_R + 0.0060, 0.0030 * t, 0.0055), p(COLLAR_R + 0.0100, 0.0065 * t, 0.0050)], 0.0008, 6);
        }
    }
}

pub fn build(m: &mut MeshBuffer) {
    let steel = sheet().with(M::SteelPolished);
    // Folded strip that stiffens the lower edge.
    let foot = SHIELD_Z + relief(v2(0.0, 0.4030));
    sweep(m, steel.with(M::SteelDark), &[v(-0.1450, 0.3950, foot + 0.0030), v(0.1450, 0.3950, foot + 0.0030)], &rect(0.0100, 0.0120, 0.0015), Vec3::Y);
    for side in [-1.0f32, 1.0] {
        half(m, side);
        collar(m, side);
        // Strap from the silencer to the top of the sheet.
        let strap = [v(0.1500, 0.7556, -1.8580), v(0.1500, 0.7556, -1.8810), v(0.1500, 0.8203, -1.8990), v(0.1500, 0.8203, -1.9300)].map(|p| v(p.x * side, p.y, p.z));
        sweep(m, steel.with(M::AluminumCast), &bend(&strap, 0.0080, 3), &rect(0.0340, 0.0028, 0.0008), Vec3::Y);
        for p in [strap[0], strap[3]] {
            hex_bolt(m, steel.with(M::HardwareZinc), axis(p + Vec3::Y * 0.0013 - Vec3::Z * 0.0040 * (p.z + 1.89).signum(), Vec3::Y), 0.0080, true);
        }
    }
}
