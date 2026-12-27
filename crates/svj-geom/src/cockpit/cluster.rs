//! Instrument hood and its three screens.
//!
//! The hood is solved from four photographs of the driver's side: a carbon band runs from its rear edge forward and out
//! to a leather side with a soft roll in front, and behind the band a second carbon hump rises between the two cords and
//! runs out on the padded top. The outlines of the screens are traced from a straight-on photograph.
use super::cut::{mirror, punch, whole};
use super::glyph::glyph;
use super::kit::*;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

/// Middle of the hood across the car.
const CX: f32 = 0.391;
/// Centre of the middle screen, and size of the traced outlines. The screens stand almost upright, deep under the brow.
const CENTRE: Vec3 = v(0.397, 0.783, 0.756);
const SCALE: f32 = 1.10;

/// Edge of the hood on the driver's left: distance from its middle, height, Z, radius. From the middle of the foot,
/// which steps up over the column, by way of the outermost corner to the middle of the brow.
type Edge = [[f32; 4]; 8];
/// Where the band meets leather and hump.
const JOINT: Edge = [
    [0.0, 0.711, 0.700, 0.0], [0.066, 0.711, 0.700, 0.010], [0.092, 0.690, 0.700, 0.010], [0.176, 0.692, 0.699, 0.020], [0.215, 0.773, 0.712, 0.030], [0.124, 0.864, 0.768, 0.014], [0.062, 0.879, 0.757, 0.040], [0.0, 0.884, 0.750, 0.0],
];
/// Sharp bend of the band.
const CREASE: Edge = [
    [0.0, 0.722, 0.684, 0.0], [0.061, 0.722, 0.684, 0.008], [0.087, 0.701, 0.684, 0.008], [0.178, 0.701, 0.685, 0.012], [0.193, 0.757, 0.679, 0.018], [0.098, 0.868, 0.652, 0.030], [0.048, 0.887, 0.607, 0.040], [0.0, 0.892, 0.592, 0.0],
];
/// Rear edge.
const MOUTH: Edge = [
    [0.0, 0.729, 0.673, 0.0], [0.057, 0.729, 0.673, 0.007], [0.083, 0.708, 0.673, 0.007], [0.173, 0.708, 0.674, 0.010], [0.1865, 0.757, 0.660, 0.018], [0.0895, 0.862, 0.637, 0.030], [0.044, 0.878, 0.600, 0.040], [0.0, 0.8835, 0.586, 0.0],
];
/// Outline of the dark floor round the screens, in their plane, corner for corner with the edges above.
const FLOOR: [[f32; 3]; 8] = [
    [0.0, -0.0650, 0.0], [0.0480, -0.0650, 0.006], [0.0720, -0.0850, 0.006], [0.1410, -0.0850, 0.010], [0.1760, -0.0450, 0.012], [0.1180, 0.0420, 0.014], [0.0600, 0.0690, 0.016], [0.0, 0.0690, 0.0],
];
/// Pieces from corner to corner.
const PER: [usize; 7] = [4, 3, 6, 6, 9, 6, 5];

/// Sections of leather and hump going forward: distance from the middle, height, Z. From the middle of the foot over the
/// low corner, the outermost line and the flank to the cord (`CORD`), then over the hump to its ridge. The cord is met
/// from three photographs: level to its bend at Z 0.865, then down and outwards; it never comes nearer to the middle.
type Section = [[f32; 3]; 9];
const CORD: usize = 6;
const ROUND: [f32; 9] = [0.0, 0.012, 0.012, 0.026, 0.050, 0.045, 0.0, 0.060, 0.060];
const BODY: [Section; 7] = [
    [[0.0, 0.698, 0.702], [0.070, 0.698, 0.702], [0.097, 0.677, 0.702], [0.186, 0.679, 0.702], [0.231, 0.774, 0.713], [0.190, 0.826, 0.742], [0.142, 0.875, 0.767], [0.070, 0.8885, 0.764], [0.0, 0.8930, 0.757]],
    [[0.0, 0.690, 0.765], [0.070, 0.690, 0.765], [0.100, 0.671, 0.765], [0.198, 0.672, 0.765], [0.218, 0.757, 0.780], [0.186, 0.820, 0.792], [0.1415, 0.8705, 0.800], [0.072, 0.8890, 0.800], [0.0, 0.8950, 0.800]],
    [[0.0, 0.690, 0.852], [0.070, 0.690, 0.852], [0.100, 0.678, 0.852], [0.198, 0.678, 0.852], [0.2115, 0.745, 0.859], [0.180, 0.806, 0.862], [0.140, 0.8595, 0.862], [0.072, 0.8800, 0.862], [0.0, 0.8880, 0.862]],
    [[0.0, 0.690, 0.895], [0.070, 0.690, 0.895], [0.100, 0.690, 0.895], [0.190, 0.690, 0.895], [0.202, 0.745, 0.900], [0.179, 0.792, 0.907], [0.1475, 0.8370, 0.907], [0.080, 0.8650, 0.907], [0.0, 0.8790, 0.907]],
    [[0.0, 0.700, 0.940], [0.070, 0.700, 0.940], [0.100, 0.700, 0.940], [0.180, 0.700, 0.940], [0.194, 0.750, 0.945], [0.183, 0.772, 0.948], [0.1665, 0.7955, 0.948], [0.090, 0.8480, 0.948], [0.0, 0.8680, 0.948]],
    [[0.0, 0.700, 1.010], [0.070, 0.700, 1.010], [0.100, 0.700, 1.010], [0.175, 0.700, 1.010], [0.188, 0.740, 1.010], [0.186, 0.770, 1.010], [0.178, 0.790, 1.010], [0.095, 0.8300, 1.010], [0.0, 0.8500, 1.010]],
    [[0.0, 0.700, 1.090], [0.070, 0.700, 1.090], [0.100, 0.700, 1.090], [0.170, 0.700, 1.090], [0.180, 0.735, 1.090], [0.178, 0.765, 1.090], [0.170, 0.785, 1.090], [0.095, 0.8060, 1.090], [0.0, 0.8160, 1.090]],
];

/// Frame that holds the screens, from the foot upwards.
const FRAME: [Vec2; 6] = [Vec2::new(0.0470, -0.0660), Vec2::new(0.0720, -0.0830), Vec2::new(0.1400, -0.0830), Vec2::new(0.1735, -0.0450), Vec2::new(0.1160, 0.0400), Vec2::new(0.0720, 0.0670)];
const MIDDLE: [Vec2; 7] = [
    Vec2::new(0.0170, -0.0450), Vec2::new(0.0240, -0.0385), Vec2::new(0.0370, -0.0385), Vec2::new(0.0550, -0.0460), Vec2::new(0.0865, -0.0420), Vec2::new(0.0880, 0.0120), Vec2::new(0.0780, 0.0470),
];
const SIDE: [Vec2; 6] = [Vec2::new(0.1000, -0.0580), Vec2::new(0.1055, -0.0640), Vec2::new(0.1380, -0.0635), Vec2::new(0.1600, -0.0290), Vec2::new(0.1410, 0.0), Vec2::new(0.0985, 0.0)];

/// How far the rim round the screens and the keys in it stand before them.
const LEDGE: f32 = 0.0320;

/// How far the black border of the cover glass reaches in from the frame.
const PRINT: f32 = 0.0013;

/// Frame of the screens. One unit in it is one of the traced outlines.
fn place() -> Mat4 {
    frame(CENTRE, v(0.0, 0.090, -0.996), Vec3::Y) * Mat4::from_scale(Vec3::splat(SCALE))
}

/// Closed row through a half given from the foot to the brow, mirrored about its first corner.
fn closed(half: &[Corner], per: &[usize]) -> Vec<Vec3> {
    let (n, middle) = (half.len(), half[0].0.x);
    let other = half[1..n - 1].iter().rev().map(|&(p, r)| (v(2.0 * middle - p.x, p.y, p.z), r));
    let row: Vec<Corner> = half.iter().copied().chain(other).collect();
    let counts: Vec<usize> = per.iter().chain(per.iter().rev()).copied().collect();
    round_row(&row, true, &counts)
}

fn edge(e: &Edge) -> Vec<Vec3> {
    closed(&e.map(|[x, y, z, r]| (v(CX + x, y, z), r)), &PER)
}

/// Opening for the hood in the dash, inside its walls. The step over the column makes it hollow, so it is cut in convex
/// pieces that overlap.
pub fn cut(dash: &mut MeshBuffer) {
    const FOOT: f32 = -0.0620;
    let upper = whole(&[v2(0.1560, FOOT), v2(0.1740, -0.0420), v2(0.1260, 0.0500), v2(0.0620, 0.0850)]);
    let lower = [v2(0.0560, FOOT), v2(0.0740, -0.0800), v2(0.1400, -0.0800), v2(0.1560, FOOT), v2(0.1500, FOOT + 0.0150), v2(0.0600, FOOT + 0.0150)];
    for hole in [upper, lower.to_vec(), mirror(&lower)] {
        punch(dash, place(), &hole, 0.080);
    }
}

pub fn build(m: &mut MeshBuffer) {
    let f = place();
    band(m, f);
    body(m);
    panel(m, f);
}

/// Carbon band from the joint back to the rear edge, and the dark throat from there down to the screens.
fn band(m: &mut MeshBuffer, f: Mat4) {
    let (joint, crease, mouth) = (edge(&JOINT), edge(&CREASE), edge(&MOUTH));
    let local: Vec<Corner> = FLOOR.iter().map(|&[x, y, r]| (f.transform_point3(v(-x, y, 0.0020)), r)).collect();
    let floor = closed(&local, &PER);
    let between = |a: &[Vec3], b: &[Vec3], t: f32| -> Vec<Vec3> { a.iter().zip(b).map(|(a, b)| a.lerp(*b, t)).collect() };
    let first = m.vertices.len();
    let inside = between(&mouth, &floor, 0.16);
    let under = between(&crease, &joint, 1.10);
    let mut rings = vec![under, joint.clone()];
    rings.extend([0.25, 0.5, 0.75, 0.96].map(|t| between(&joint, &crease, t)));
    rings.extend([0.08, 0.92].map(|t| between(&crease, &mouth, t)));
    rings.extend([between(&mouth, &floor, 0.012), inside.clone()]);
    let within = v(CX, 0.785, 0.700);
    loops(m, surf(M::CarbonTwillGloss), &rings, Facing::Away(within));
    weld_normals(m, first, 34.0);
    let first = m.vertices.len();
    let deep = |k: f32| -> Vec<Vec3> { floor.iter().map(|p| CENTRE.lerp(*p, k) + Vec3::Z * 0.0040).collect() };
    let throat = [inside.clone(), between(&inside, &floor, 0.33), between(&inside, &floor, 0.66), floor.clone(), deep(1.0), deep(0.5), deep(0.0)];
    loops(m, surf(M::SatinBlackPlastic), &throat, Facing::Towards(v(CX, 0.785, 0.560)));
    weld_normals(m, first, 34.0);
}

/// Leather sides and the hump between the cords. Both start in a soft roll at the band.
fn body(m: &mut MeshBuffer) {
    let sections: Vec<Vec<Vec3>> = {
        let rows: Vec<Vec<Corner>> = BODY.iter().map(|s| s.iter().zip(ROUND).map(|(&[x, y, z], r)| (v(CX + x, y, z), r)).collect()).collect();
        let per: Vec<usize> = (0..8).map(|i| rows.iter().map(|r| (r[i].0.distance(r[i + 1].0) / 0.012).ceil() as usize).max().unwrap()).collect();
        rows.iter().map(|r| closed(r, &per)).collect()
    };
    let n = sections[0].len();
    let columns: Vec<Vec<Vec3>> = (0..n).map(|i| spline(&sections.iter().map(|r| r[i]).collect::<Vec<_>>(), 6)).collect();
    // The roll starts at the joint, right under the edge of the band.
    let joint = edge(&JOINT);
    let start: Vec<Vec3> = sections[0]
        .iter()
        .map(|p| {
            let q = (0..joint.len()).map(|i| { let (a, e) = (joint[i], joint[(i + 1) % joint.len()] - joint[i]); a + e * ((*p - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0) }).min_by(|a, b| a.distance(*p).total_cmp(&b.distance(*p))).unwrap();
            q + (v(CX, 0.785, q.z) - q).normalize() * 0.0015
        })
        .collect();
    const ROLL: usize = 9;
    let mut rows: Vec<Vec<Vec3>> = (0..ROLL)
        .map(|k| {
            let (s, c) = (k as f32 / ROLL as f32 * core::f32::consts::PI).sin_cos();
            (0..n).map(|i| { let (a, b) = (start[i], sections[0][i]); a.lerp(b, (1.0 - c) * 0.5) - Vec3::Z * (s * 0.45 * a.distance(b).min(0.018)) }).collect()
        })
        .collect();
    rows.extend((0..columns[0].len()).map(|j| columns.iter().map(|c| c[j]).collect::<Vec<_>>()));
    // The cord is the same column in every row.
    let near = |x: f32| { let q = BODY[0][CORD]; let p = v(CX + x, q[1], q[2]); (0..n).min_by(|&a, &b| sections[0][a].distance(p).total_cmp(&sections[0][b].distance(p))).unwrap() };
    let (left, right) = (near(BODY[0][CORD][0]), near(-BODY[0][CORD][0]));
    let part_of = |from: usize, to: usize| -> Vec<Vec<Vec3>> { rows.iter().map(|r| (from..=to).map(|i| r[i % n]).collect()).collect() };
    sheet(m, surf(M::LeatherBlack), &part_of(right, left + n), 0.0030, -Vec3::Y);
    let first = m.vertices.len();
    sheet(m, surf(M::CarbonTwillGloss), &part_of(left, right), 0.0020, Vec3::Y);
    // The weave runs straight along the car.
    flat_grain(m, first, frame(v(CX, 0.89, 0.80), Vec3::Y, Vec3::Z));
    for i in [left, right] {
        let line: Vec<Vec3> = rows[2..].iter().map(|r| r[i]).take_while(|p| p.z < 0.975).collect();
        let cord: Vec<Contact> = line.iter().map(|&p| Contact { p, n: v((p.x - CX) * 0.8, p.y - 0.780, 0.0).normalize() }).collect();
        piping(m, M::LeatherAccent, &cord, 0.0021);
    }
}

/// The frame with its three screens, the raised rim round it and the two keys at its foot.
fn panel(m: &mut MeshBuffer, f: Mat4) {
    let satin = surf(M::SatinBlackPlastic);
    let middle = rounded(&whole(&MIDDLE), 0.0025, 3);
    let right = rounded(&SIDE, 0.0025, 3);
    let left: Vec<Vec2> = mirror(&right);
    let outline = offset(&rounded(&whole(&FRAME), 0.008, 5), 0.0010);
    extrude(m, satin, shift(f, 0.0, 0.0, -0.0060), &outline, &[middle.clone(), right.clone(), left.clone()], 0.0090, 0.0012);

    // Screens. Each one has uv 0..1 across its box; the shader tells the side ones apart by whole steps
    // of u: 1..2 on the driver's left, 2..3 on the right.
    for (outline, step) in [(&middle, 0.0), (&left, 1.0), (&right, 2.0)] {
        let (lo, hi) = outline.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        // The whole picture lies inside the border.
        let (lo, hi) = (lo + PRINT, hi - PRINT);
        let first = m.vertices.len();
        extrude(m, surf(M::TftScreen), shift(f, 0.0, 0.0, -0.0050), &offset(outline, 0.0008), &[], 0.0040, 0.0);
        let to_panel = f.inverse();
        for q in &mut m.vertices[first..] {
            let p = to_panel.transform_point3(q.pos()).truncate();
            let t = ((p - lo) / (hi - lo)).clamp(Vec2::splat(0.001), Vec2::splat(0.999));
            q.uv = [t.x + step, t.y];
        }
        // Black print round the picture, on the glass.
        extrude(m, surf(M::SwitchGloss), shift(f, 0.0, 0.0, -0.0014), &offset(outline, 0.0008), &[offset(outline, -PRINT)], 0.0006, 0.0);
    }

    // Raised rim along the sides and the foot, stepping up over the column.
    let outer = [v2(0.0460, -0.0672), v2(0.0710, -0.0842), v2(0.1405, -0.0842), v2(0.1745, -0.0450), v2(0.1540, -0.0100)];
    let inner = [v2(0.1490, -0.0125), v2(0.1660, -0.0440), v2(0.1370, -0.0765), v2(0.0745, -0.0765), v2(0.0520, -0.0600), v2(0.0400, -0.0530), v2(0.0300, -0.0600)];
    let mut rim: Vec<Vec2> = outer.to_vec();
    rim.extend(inner);
    rim.extend(inner.iter().rev().map(|p| v2(-p.x, p.y)));
    rim.extend(outer.iter().rev().map(|p| v2(-p.x, p.y)));
    extrude(m, surf(M::InteriorPlastic), shift(f, 0.0, 0.0, 0.0010), &rounded(&rim, 0.0020, 3), &[], LEDGE - 0.0010, 0.0018);
    for (x, name) in [(-0.0400f32, "SET"), (0.0400, "0.0")] {
        let pad = [v2(x - 0.0125, -0.0635), v2(x + 0.0125, -0.0635), v2(x + 0.0105, -0.0600), v2(x + 0.0015, -0.0555), v2(x - 0.0015, -0.0555), v2(x - 0.0105, -0.0600)];
        extrude(m, surf(M::SwitchGloss), shift(f, 0.0, 0.0, LEDGE - 0.0004), &rounded(&pad, 0.0010, 2), &[], 0.0012, 0.0004);
        text(m, surf(M::StartButtonLit), shift(f, x, -0.0604, LEDGE + 0.0007), name, &TextStyle { tracking: 0.1, ..TextStyle::block(0.0036, 0.0003) });
        // Dark triangle between the rim and the screen above it.
        let k = x.signum();
        let tri = [v2(0.0905 * k, -0.0730), v2(0.0610 * k, -0.0560), v2(0.0640 * k, -0.0530), v2(0.0925 * k, -0.0560), v2(0.0945 * k, -0.0690)];
        let tri: Vec<Vec2> = if area(&tri) < 0.0 { tri.iter().rev().copied().collect() } else { tri.to_vec() };
        extrude(m, surf(M::SwitchGloss), shift(f, 0.0, 0.0, 0.0022), &rounded(&tri, 0.0012, 2), &[], 0.0016, 0.0005);
    }
    for k in [1.0f32, -1.0] {
        for (x, y) in [(0.1500, -0.0693), (0.1655, -0.0510)] {
            torx_bolt(m, surf(M::HardwareBlackOxide), shift(f, x * k, y, LEDGE - 0.0004), 0.0026);
        }
    }
    // Lamps in the dark parts of the frame: belt, and brake.
    glyph(m, shift(f, 0.1240, 0.0140, 0.0029), "belt", 0.0085, M::IndicatorAmber);
    let brake = shift(f, 0.0820, -0.0610, 0.0037);
    ring(m, surf(M::IndicatorAmber), brake, 0.0026, 0.0032, 0.0004, 0.0001, 28);
    text(m, surf(M::IndicatorAmber), brake, "P", &TextStyle::block(0.0030, 0.0003));
}
