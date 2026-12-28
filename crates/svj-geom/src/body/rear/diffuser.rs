//! Diffuser: strakes, side ducts with their shelves, parking sensors, plate, tow-eye
//! cover. Positions are triangulated from up to five photographs in the frame of
//! `tools/shape/solved.json`; everything that touches the floor or the lip is traced onto it.
use super::super::solid::{both, polygon};
use super::super::trace::Trace;
use super::carbon;
use super::kit::*;
use crate::hardware::{
    axis, circle, extrude, extrude_warped, frame, grid, hull, lathe, rounded, shift, spline, Surf,
};
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::{MaterialId as M, PartId as P};

const CARBON: Surf = Surf::new(M::CarbonTwillGloss, P::ShellStatic);

/// Rear edges measured in two photographs from straight behind: 9.5 and 12 mm.
const STRAKE_THICKNESS: f32 = 0.0100;
/// Its corners are small: the flat face between them is what mirrors the lamp behind the car as a thin bright line.
const STRAKE_EDGE: f32 = 0.0028;
/// Radii of its knee and of the wide sweep at its lower corner, and the slope of the twill's lines on its sides: they run along the car, a little
/// upwards to the front, so the cloth lies at 45 degrees (all from `r1/diffuser/svj_red_fins_close`, spectrum of the weave).
const STRAKE_ROUND: (f32, f32) = (0.020, 0.060);
const STRAKE_LINES: f32 = 0.10;
/// Radius of the sweep from a strake into the floor.
const SWEEP: f32 = 0.0260;
/// How far a strake reaches into the floor.
const ROOT: f32 = 0.016;
/// Each strake: x, then its free edge as (y, z) from the lip down and forwards along the bottom. Tops and knees of the first three from five photographs,
/// to 3 mm. Their upper edges lean 16 degrees there, give or take 3; here 18, for below 17 they mirror the lamp's dim rim instead of its bright core.
const STRAKES: [(f32, &[(f32, f32)]); 4] = [
    (0.2340, &[(0.4151, -2.2085), (0.3466, -2.2303), (0.205, -2.135), (0.176, -1.960)]),
    (0.3910, &[(0.4154, -2.2432), (0.3418, -2.2670), (0.205, -2.176), (0.170, -1.950)]),
    (0.5380, &[(0.4044, -2.1982), (0.3370, -2.2200), (0.199, -2.131), (0.165, -1.930)]),
    (0.7000, &[(0.306, -2.034), (0.168, -1.925), (0.160, -1.850)]),
];

/// Free edge of the shelf under the side duct, from the lip outwards.
const SHELF: [Vec3; 3] = [p(0.617, 0.431, -2.222), p(0.714, 0.313, -2.054), p(0.911, 0.3005, -1.930)];
/// Mouth of the duct as (x, y) seen from behind, one opening down to the shelf and out to the fold (`B1`, `V4`, `G`).
const DUCT: [(f32, f32); 5] = [(0.634, 0.424), (0.874, 0.414), (0.899, 0.368), (0.911, 0.299), (0.722, 0.310)];
const DUCT_DEPTH: f32 = 0.115;

/// Between the two middle strakes the floor is open under the plate: windows between ribs, then a bar from strake to
/// strake whose underside runs down into the floor (`r1/diffuser/svj_blue_day`, `diffuser_12uHkk5SEw8_0032`,
/// `diffuser_t8H2iQAirOs_0102`). No SVJ photographed has a rain light there, European plates included. Windows (x, y) seen from behind; their lower
/// corners are cut off, so that the ribs between them grow wider to the foot (first photograph).
const WINDOWS: [&[(f32, f32)]; 3] = [
    &[(-0.1980, 0.3620), (-0.0800, 0.3620), (-0.0800, 0.2640), (-0.1720, 0.2640), (-0.1980, 0.2920)],
    &[(-0.0600, 0.3620), (0.0600, 0.3620), (0.0600, 0.2920), (0.0360, 0.2640), (-0.0360, 0.2640), (-0.0600, 0.2920)],
    &[(0.1980, 0.3620), (0.0800, 0.3620), (0.0800, 0.2640), (0.1720, 0.2640), (0.1980, 0.2920)],
];
const WINDOW_CORNER: f32 = 0.0050;
const WINDOW_DEPTH: f32 = 0.0900;
/// Rear edge of the bar (y, z), height at which its top leaves the floor under the windows, where its underside meets the floor (z), half its length.
const BAR_EDGE: (f32, f32) = (0.2380, -1.9980);
const BAR_SILL: f32 = 0.2620;
const BAR_ROOT: f32 = -1.8350;
const BAR_HALF: f32 = 0.2310;
/// Its rear face: a flat strip this high that leans like the strakes' upper edges and mirrors the lamp behind the car (the bright line in two
/// photographs), and the radius of its edges.
const BAR_FACE: (f32, f32) = (0.0050, 0.34);
const BAR_NOSE: f32 = 0.0012;

/// Recess for the number plate in the lip, from strake to strake: half of its outline (x, y) seen from behind. Upper edge and both corners are
/// triangulated from `rear34_right_black.jpg` and `real_svj_rear34.jpg`, their slant from `r1/diffuser/svj_blue_day`; below the fold it ends behind the plate.
const RECESS: [(f32, f32); 3] = [(0.2430, 0.4830), (0.2880, 0.4370), (0.2430, 0.3770)];
/// Its back wall: z, heights of its upper and lower edge. The inner strake's end, at y = 0.420, z = -2.222, hangs on the ceiling.
const RECESS_BACK: (f32, f32, f32) = (-2.1900, 0.4020, 0.3800);
/// Radius of the roll at its edge.
const RECESS_ROLL: f32 = 0.0025;

pub fn build(m: &mut MeshBuffer, body: &Trace) {
    // The openings go first: they may only touch the shell.
    recess(m, body);
    for side in [1.0, -1.0] {
        let mouth: Vec<Vec2> = DUCT.iter().map(|&(x, y)| v2(-x * side, y)).collect();
        let all = 0..m.indices.len();
        cut(m, all, from_behind(), &mouth, (1.80, 2.30));
    }
    let windows = WINDOWS.map(|q| rounded(&seen(q), WINDOW_CORNER, 4));
    for w in &windows {
        let all = 0..m.indices.len();
        cut(m, all, from_behind(), w, (1.80, 2.30));
    }
    for w in &windows {
        let rim: Vec<Vec3> = dense(w, 0.012).iter().map(|q| body.along(p(-q.x, q.y, -2.7), Vec3::Z)).collect();
        pocket(m, CARBON.with(M::SatinBlackPlastic), CARBON.with(M::MatteBlackCavity), &rim, p(0.0, 0.010, WINDOW_DEPTH));
    }
    bar(m, body);
    both(m, P::ShellStatic, |m| {
        for (x, edge) in STRAKES {
            strake(m, body, x, edge);
        }
        duct(m, body);
        sensor(m, body, 0.287, 0.478);
        sensor(m, body, 0.782, 0.452);
    });
    plate(m);
    tow_eye(m, body);
}

/// Height of the floor or of the lip's underside at (x, z).
fn floor(body: &Trace, x: f32, z: f32) -> f32 {
    if x.abs() < RECESS[0].0 && z < RECESS_BACK.0 {
        return ceiling(z);
    }
    body.along(p(x, 0.02, z), Vec3::Y).y
}

/// Height of the recess's ceiling: from its upper edge in the lip straight down to the back wall.
fn ceiling(z: f32) -> f32 {
    let (back, top, _) = RECESS_BACK;
    top + (RECESS[0].1 - top) * (back - z) / (back + 2.3360)
}

fn recess(m: &mut MeshBuffer, body: &Trace) {
    let half: Vec<(f32, f32)> = RECESS.iter().rev().copied().chain(RECESS.iter().map(|&(x, y)| (-x, y))).collect();
    let outline = dense(&rounded(&seen(&half), 0.0060, 3), 0.012);
    // Rolls from the lip into the ceiling and the slanted ends.
    let inner = crate::hardware::offset(&outline, -RECESS_ROLL);
    let rim: Vec<Vec3> = outline.iter().map(|q| body.along(p(-q.x, q.y, -2.8), Vec3::Z)).collect();
    let all = 0..m.indices.len();
    cut(m, all, from_behind(), &outline, (1.90, 2.40));
    let (back, top, foot) = RECESS_BACK;
    let (lo, hi) = (RECESS[2].1, RECESS[0].1);
    let end = |i: usize| p(-outline[i].x * 0.96, foot + (top - foot) * (outline[i].y - lo) / (hi - lo), back);
    let first = m.indices.len();
    let (n, rows) = (outline.len(), 7);
    // Satin cloth: a gloss ceiling mirrors the plate.
    grid(m, CARBON.with(M::CarbonTwillSatin), n, rows, true, |i, j| {
        let k = i % n;
        let (a, b) = (rim[k], end(k));
        let low = p(-inner[k].x, inner[k].y, a.z + RECESS_ROLL);
        let q = match j {
            0 => b,
            1 => low.lerp(b, 0.5),
            2 => low,
            _ => {
                let t = std::f32::consts::FRAC_PI_2 * (j - 2) as f32 / (rows - 3) as f32;
                p(low.x + (a.x - low.x) * (1.0 - t.cos()), low.y + (a.y - low.y) * (1.0 - t.cos()), low.z + (a.z - low.z) * t.sin())
            }
        };
        (q, Vec2::ZERO)
    });
    flip_last(m, n * (rows - 1) * 2);
    let down = p(0.0, -(back + 2.3360).abs(), -(hi - top));
    carbon::facets(m, first, &[down, p(-1.0, -0.5, -0.3), p(1.0, -0.5, -0.3), Vec3::Y]);
    polygon(m, &(0..n).map(end).collect::<Vec<_>>(), M::SatinBlackPlastic, P::ShellStatic);

    // Housing of the plate's lamps under the ceiling, held by two bolts.
    let n = down.normalize();
    let z = -2.2980;
    let at = frame(p(0.0, ceiling(z), z), n, Vec3::Y);
    extrude(m, CARBON.with(M::SatinBlackPlastic), shift(at, 0.0, 0.0, -0.0010), &rounded(&crate::hardware::rect(0.330, 0.0420, 0.0), 0.0150, 6), &[], 0.0090, 0.0025);
    for x in [-0.105, 0.105] {
        lathe(m, CARBON.with(M::SatinBlackPlastic), shift(at, x, 0.0, 0.0078), &[v2(0.0052, 0.0), v2(0.0052, 0.0014), v2(0.0042, 0.0022), v2(0.0, 0.0024)], 20);
    }
}

fn strake(m: &mut MeshBuffer, body: &Trace, x: f32, edge: &[(f32, f32)]) {
    let front = edge.last().unwrap().1;
    // Where the bottom edge runs into the floor.
    let mut nose = front;
    while nose < -1.79 && floor(body, x, nose) > edge.last().unwrap().0 + 0.004 {
        nose += 0.01;
    }
    let rear = edge[0].1;
    let n = 24;
    // The floor turns up steeply under the lip; the root need not follow it there.
    let root = (0..=n).map(|i| nose + (rear - nose) * i as f32 / n as f32).map(|z| v2(-z, floor(body, x, z).min(edge[0].0 - 0.006) + ROOT));
    let mut outline: Vec<Vec2> = root.collect();
    let round = |i: usize| if i == 1 { STRAKE_ROUND.0 } else { STRAKE_ROUND.1 };
    let corner = crate::hardware::fillet(&edge.iter().enumerate().map(|(i, &(y, z))| (v2(-z, y), round(i))).collect::<Vec<_>>(), 14, false);
    outline.extend(corner);
    let body_from = m.indices.len();
    extrude(m, CARBON, frame(p(x - STRAKE_THICKNESS * 0.5, 0.0, 0.0), Vec3::X, Vec3::Y), &ccw(outline), &[], STRAKE_THICKNESS, STRAKE_EDGE);
    let lines = p(0.0, STRAKE_LINES, 1.0).normalize();
    carbon::facets_along(m, body_from, &[Vec3::X, -Vec3::X, -Vec3::Z, -Vec3::Y, Vec3::Y], |f| if f.x.abs() > 0.7 { lines + f.cross(lines) } else { Vec3::X });

    // Both sides sweep into the floor, less and less towards the ends.
    let high = |z: f32| {
        let i = (1..edge.len() - 1).find(|&i| edge[i].1 >= z).unwrap_or(edge.len() - 1);
        let ((y0, z0), (y1, z1)) = (edge[i - 1], edge[i]);
        floor(body, x, z) - (y0 + (y1 - y0) * ((z - z0) / (z1 - z0)).clamp(0.0, 1.0))
    };
    let half = STRAKE_THICKNESS * 0.5;
    // Behind the end of the strake's body, and short of the steep face under the lip.
    let first = nose + (rear - nose) * 0.07;
    let steep = |z: f32| (floor(body, x, z) - floor(body, x, z + 0.004)).abs() > 0.008;
    let mut last = rear + 0.004;
    while steep(last) && last < first - 0.05 {
        last += 0.004;
    }
    for side in [-1.0f32, 1.0] {
        let (steps, k) = (n + 1, 8);
        let point = |i: usize, j: usize| {
            let t = i as f32 / n as f32;
            let z = first + (last - first) * t;
            let r = SWEEP.min(0.45 * high(z).max(0.0)).min(SWEEP * 6.0 * t).min(SWEEP * (0.12 + 5.0 * (1.0 - t))).max(0.0010);
            let a = std::f32::consts::FRAC_PI_2 * j as f32 / (k - 1) as f32;
            // Both edges lie half a millimetre under the skins they join.
            let at = x + side * (half - 0.0005 + r * (1.0 - a.cos()));
            p(at, floor(body, at, z) - r * (1.0 - a.sin()) + 0.0005, z)
        };
        let points: Vec<Vec<Vec3>> = (0..steps).map(|i| (0..k).map(|j| point(i, j)).collect()).collect();
        // Seen from the side and from below.
        let q = |i: usize, j: usize| points[i][if side > 0.0 { j } else { k - 1 - j }];
        let at = |i: usize, j: usize| {
            let length = (last - first).abs() * i as f32 / n as f32;
            (q(i, j), v2(length, q(i, j).distance(q(i, 0))))
        };
        grid(m, CARBON, k, steps, false, |j, i| at(i, j));
    }
}

/// Bar under the windows, lofted across the car. Its two roots lie inside the floor, its ends inside the strakes.
fn bar(m: &mut MeshBuffer, body: &Trace) {
    let n = 24;
    let ring = |i: usize| {
        let x = BAR_HALF * (2.0 * i as f32 / n as f32 - 1.0);
        let (y, z) = BAR_EDGE;
        let under = v2(BAR_ROOT, floor(body, x, BAR_ROOT) + 0.0040);
        let sill = v2(body.along(p(x, BAR_SILL, -2.7), Vec3::Z).z + 0.0040, BAR_SILL);
        let (high, lean) = BAR_FACE;
        let foot = v2(z, y - high);
        let brow = foot + v2(lean.sin(), lean.cos()) * high;
        let below = foot + v2(0.0060, -0.0040);
        let nose = crate::hardware::fillet(&[(sill, 0.0), (brow, BAR_NOSE), (foot, BAR_NOSE), (below, 0.0)], 4, false);
        // The underside bulges a little, so that it mirrors a gradient.
        let belly = (1..6).map(|k| k as f32 / 6.0).map(|t| below.lerp(under, t) - Vec2::Y * 0.0060 * (std::f32::consts::PI * t).sin());
        nose.into_iter().chain(belly).chain([under]).map(|q| p(x, q.y, q.x)).collect()
    };
    skin(m, CARBON, (0..=n).map(ring).collect(), (true, true));
}

fn duct(m: &mut MeshBuffer, body: &Trace) {
    let mouth = dense(&seen(&DUCT), 0.012);
    let rim: Vec<Vec3> = mouth.iter().map(|q| body.along(p(-q.x, q.y, -2.7), Vec3::Z)).collect();
    pocket(m, CARBON.with(M::SatinBlackPlastic), CARBON.with(M::MatteBlackCavity), &rim, p(0.0, 0.012, DUCT_DEPTH));

    // Shelf: closed loft between the free edge and a line inside the duct.
    let edge = spline(&[SHELF[0], SHELF[0].lerp(SHELF[1], 0.55), SHELF[1], SHELF[1].lerp(SHELF[2], 0.35), SHELF[2]], 10);
    let inner = |q: Vec3| {
        let k = ((q.x - SHELF[0].x) / (SHELF[1].x - SHELF[0].x)).clamp(0.0, 1.0);
        q + p(0.022 * k, 0.004 + 0.006 * k, 0.030 + 0.085 * k)
    };
    let rings = edge
        .iter()
        .enumerate()
        .map(|(i, &e)| {
            let along = (edge[(i + 1).min(edge.len() - 1)] - edge[i.saturating_sub(1)]).normalize();
            let deep = inner(e);
            let into = (deep - e).normalize();
            let up = into.cross(along).normalize();
            let up = if up.y < 0.0 { -up } else { up };
            let t = 0.0030;
            // Its nose leans like the strakes' edges: upright, it mirrored the dark floor.
            vec![e + into * 0.0021 + up * t * 0.8, e + into * 0.0032 + up * t, deep + up * t, deep - up * t, e + into * 0.0010 - up * t, e - up * t * 0.75]
        })
        .collect();
    skin(m, CARBON, rings, (true, true));
}

/// Parking sensor in an oval bezel on the underside of the lip.
fn sensor(m: &mut MeshBuffer, body: &Trace, x: f32, y: f32) {
    let c = body.along(p(x, y, -2.8), Vec3::Z);
    let n = facing(body, x, y);
    let at = frame(c, n, Vec3::Y);
    let oval = hull(&[(v2(-0.0085, 0.0), 0.0115), (v2(0.0085, 0.0), 0.0115), (v2(0.0, 0.0), 0.0150)], 40);
    let hole = circle(Vec2::ZERO, 0.0108, 32);
    extrude(m, CARBON.with(M::SatinBlackPlastic), shift(at, 0.0, 0.0, -0.004), &oval, &[hole], 0.0058, 0.0010);
    let face = [v2(0.0, 0.0012), v2(0.0070, 0.0010), v2(0.0094, 0.0002), v2(0.0098, -0.0010), v2(0.0098, -0.0050)];
    lathe(m, CARBON.with(M::GlossBlack), at, &face.iter().rev().copied().collect::<Vec<_>>(), 32);
}

/// Rearward normal of the shell from three close rays.
fn facing(body: &Trace, x: f32, y: f32) -> Vec3 {
    let f = |dx: f32, dy: f32| body.along(p(x + dx, y + dy, -2.8), Vec3::Z);
    let n = (f(0.006, 0.0) - f(-0.006, 0.0)).cross(f(0.0, 0.006) - f(0.0, -0.006)).normalize();
    if n.z > 0.0 { -n } else { n }
}

/// The number plate: a Swedish personal one, 520 x 110 mm (Maxim, 2026-12-28; the car carried its show plate before). It hangs where the show plate
/// does in `rear34_right_green_a.jpg`, solved there with camera `G` to 2 pixels.
const PLATE: Vec2 = v2(0.5200, 0.1100);
/// Its middle, and how far it leans: it looks a little upwards (at 0 the corners miss by 5 pixels, at 10.5 degrees by 1.5).
const PLATE_AT: Vec3 = p(0.0, 0.3774, -2.2675);
const PLATE_LEAN: f32 = 0.1836;
const PLATE_THICK: f32 = 0.0014;
/// How far its ends lie ahead of its middle.
const PLATE_BOW: f32 = 0.0020;
/// How full it is from top to bottom. Flat, it mirrored one even grey; so its top sees the lamp behind the car and its foot the dark below.
const PLATE_FULL: f32 = 0.0016;
const PLATE_CORNER: f32 = 0.0085;
/// Pressed rim, printed black, as (distance from the edge, height over the field).
const PLATE_RIM: [(f32, f32); 10] = [
    (0.0004, -PLATE_THICK), (0.0, -PLATE_THICK + 0.0004), (0.0, 0.0001), (0.0003, 0.0005), (0.0008, 0.0008), (0.0018, 0.0010), (0.0026, 0.0008),
    (0.0033, 0.0002), (0.0036, 0.0), (0.0041, -0.0001),
];
/// Pressed letters, and what is only printed: how high they stand over the field, and how deep their foot lies in it.
const PLATE_LETTER: (f32, f32) = (0.0009, 0.0003);
const PLATE_PRINT: (f32, f32) = (0.0002, 0.0003);
/// All of the following in millimetres from its upper left corner, measured in the pictures of the Swedish Transport Agency and in photographs of plates of
/// 2014 and later. The blue band ends here; its ring of twelve stars: middle, radius, size of a star; its S: middle, size, stroke.
const PLATE_BAND: f32 = 51.5;
const PLATE_STARS: (Vec2, f32, f32) = (v2(28.5, 36.0), 15.4, 2.5);
const PLATE_S: (Vec2, Vec2, f32) = (v2(28.5, 77.0), v2(14.6, 19.0), 4.0);
/// Letters: top, height, stroke, radius of their corners, space between two.
const PLATE_TEXT: (f32, f32, f32, f32, f32) = (16.5, 77.0, 11.0, 1.2, 18.0);
/// Each with its width. The Q is an O (`plate_q`), whose tail only comes on here.
const PLATE_NAME: [(f32, &[(f32, f32)]); 6] = [
    (47.0, &[]),
    (58.0, &[(0.0, 0.0), (11.1, 0.0), (17.4, 51.3), (23.4, 30.0), (34.6, 30.0), (40.6, 51.3), (46.9, 0.0), (58.0, 0.0), (48.5, 77.0), (36.7, 77.0), (29.0, 49.6), (21.3, 77.0), (9.5, 77.0)]),
    (11.0, &[(0.0, 0.0), (11.0, 0.0), (11.0, 77.0), (0.0, 77.0)]),
    (47.0, &[(0.0, 0.0), (11.5, 0.0), (36.0, 51.0), (36.0, 0.0), (47.0, 0.0), (47.0, 77.0), (35.5, 77.0), (11.0, 26.0), (11.0, 77.0), (0.0, 77.0)]),
    (44.0, &[(0.0, 0.0), (44.0, 0.0), (44.0, 11.0), (27.5, 11.0), (27.5, 77.0), (16.5, 77.0), (16.5, 11.0), (0.0, 11.0)]),
    (50.0, &[(0.0, 0.0), (12.3, 0.0), (25.0, 32.5), (37.7, 0.0), (50.0, 0.0), (30.5, 46.0), (30.5, 77.0), (19.5, 77.0), (19.5, 46.0)]),
];

/// The Q as outline and hole: two half circles with straight sides between them. Its tail runs through the middle of the lower circle at 45 degrees
/// (y down), so the angles where it leaves the ring are known, and it joins the ring without a second face over it.
fn plate_q(width: f32) -> [Vec<Vec2>; 2] {
    use std::f32::consts::{FRAC_PI_4, PI};
    let (_, high, stroke, ..) = PLATE_TEXT;
    let r = width * 0.5;
    let low = v2(r, high - r);
    let tail = |far: f32, side: f32| low + Vec2::from_angle(FRAC_PI_4) * far + Vec2::from_angle(FRAC_PI_4 * 3.0) * side;
    let ring = |r: f32, end: f32| {
        let open = (stroke * 0.5 / r).asin();
        let arc = |c: Vec2, a: f32, b: f32, n: usize| (0..=n).map(move |i| c + Vec2::from_angle(a + (b - a) * i as f32 / n as f32) * r);
        // Clockwise as seen: right side down, tail, lower half, left side up, upper half.
        arc(low, 0.0, FRAC_PI_4 - open, 6).chain([tail(end, -stroke * 0.5), tail(end, stroke * 0.5)]).chain(arc(low, FRAC_PI_4 + open, PI, 20)).chain(arc(v2(low.x, width * 0.5), PI, 2.0 * PI, 28)).collect()
    };
    [ring(r, 32.5), ring(r - stroke, 3.0)]
}

/// The S of the blue band: a stroke along two half ellipses, one above the other.
fn plate_s() -> Vec<Vec2> {
    let (c, size, stroke) = PLATE_S;
    let r = v2(size.x - stroke, (size.y - stroke) * 0.5) * 0.5;
    let n = 16;
    let line = |i: i32| {
        // The upper one from its open end at the right over the top to the middle, then the lower one, turning the other way.
        let t = i as f32 / n as f32;
        let (up, a) = if t <= 1.0 { (-1.0, -30.0 - 240.0 * t) } else { (1.0, -90.0 + 240.0 * (t - 1.0)) };
        c + v2(0.0, up * r.y) + Vec2::from_angle(a.to_radians()) * r
    };
    let side = |i: i32, by: f32| line(i) + (line((i + 1).min(2 * n)) - line((i - 1).max(0))).normalize().perp() * by * stroke * 0.5;
    (0..=2 * n).map(|i| side(i, 1.0)).chain((0..=2 * n).rev().map(|i| side(i, -1.0))).collect()
}

/// Black carrier behind the plate (`rear34_right_black.jpg`, camera `B1`, scaled from the 520 mm of its British plate): it stands 40 mm out on both
/// sides, here too, which also keeps it clear of the walls of the recess. Size, how far its middle lies under the plate's, its corners, thickness, and how far its face
/// lies behind the plate's: the bowed plate just clears it at the corners.
const CARRIER: Vec2 = v2(0.5660, 0.1190);
const CARRIER_LOW: f32 = 0.0020;
const CARRIER_CORNER: f32 = 0.0045;
const CARRIER_THICK: f32 = 0.0060;
const CARRIER_BACK: f32 = 0.0054;
/// Raised rim: width and height.
const CARRIER_RIM: (f32, f32) = (0.0030, 0.0022);
/// Its two screws, beside the plate: distance from the middle and radius of the head.
const CARRIER_SCREW: (f32, f32) = (0.2700, 0.0052);

/// A thin pressed sheet that stands free under the lip: white reflective film, a raised black rim, the blue band with the stars of Europe and the S, and
/// raised black letters. No screws in its face: the black carrier behind it is screwed on.
fn plate(m: &mut MeshBuffer) {
    let n = p(0.0, PLATE_LEAN.sin(), -PLATE_LEAN.cos());
    let at = frame(PLATE_AT, n, Vec3::Y);
    let bent = |q: Vec3| at.transform_point3(p(q.x, q.y, q.z - PLATE_BOW * (2.0 * q.x / PLATE.x).powi(2) - PLATE_FULL * (2.0 * q.y / PLATE.y).powi(2)));
    // Outline `inset` from the edge, always with the same number of points.
    let (arc, sides) = (6, [6, 24, 6, 24]);
    let outline = |inset: f32| {
        let r = (PLATE_CORNER - inset).max(0.0012);
        let c = PLATE * 0.5 - Vec2::splat(inset + r);
        let corner = move |k: usize| v2([c.x, -c.x, -c.x, c.x][k % 4], [c.y, c.y, -c.y, -c.y][k % 4]);
        let on = move |k: usize, i: usize| corner(k) + Vec2::from_angle((k as f32 + i as f32 / arc as f32) * std::f32::consts::FRAC_PI_2) * r;
        (0..4).flat_map(move |k| {
            let n = sides[(k + 1) % 4];
            (0..=arc).map(move |i| on(k, i)).chain((1..n).map(move |i| on(k, arc).lerp(on(k + 1, 0), i as f32 / n as f32)))
        }).collect::<Vec<Vec2>>()
    };
    let rings = PLATE_RIM.map(|(inset, up)| (outline(inset), up));
    let count = rings[0].0.len();
    // The cut edge is bare.
    let ink = CARBON.with(M::PlaqueInk);
    for (surf, from, to) in [(CARBON.with(M::AluminumMachined), 0, 2), (ink, 2, rings.len() - 1)] {
        grid(m, surf, count, to - from + 1, true, |i, j| {
            let (ring, up) = &rings[from + j];
            (bent(ring[i % count].extend(*up)), ring[i % count])
        });
    }
    let field = PLATE * 0.5 - Vec2::splat(PLATE_RIM[8].0);
    let band = PLATE_BAND * 0.001 - PLATE.x * 0.5;
    for (mat, from, to, nx) in [(M::AnodizedBlue, -field.x, band, 4), (M::CaliperLogo, band, field.x, 30)] {
        let ny = 9;
        let on = |i: usize, n: usize, a: f32, b: f32| a + (b - a) * i as f32 / (n - 1) as f32;
        grid(m, CARBON.with(mat), nx, ny, false, |i, j| {
            let q = v2(on(i, nx, from, to), on(j, ny, -field.y, field.y));
            (bent(q.extend(0.0)), q)
        });
    }
    polygon(m, &rings[0].0.iter().rev().map(|q| bent(q.extend(-PLATE_THICK))).collect::<Vec<_>>(), M::AluminumMachined, P::ShellStatic);
    let mm = |q: Vec2| v2(q.x * 0.001 - PLATE.x * 0.5, PLATE.y * 0.5 - q.y * 0.001);
    let mut print = |mat: M, (rise, sunk): (f32, f32), outer: Vec<Vec2>, holes: &[Vec<Vec2>]| {
        extrude_warped(m, CARBON.with(mat), &ccw(outer.into_iter().map(mm).collect()), holes, rise + sunk, 0.0001, 1, |q| bent(q - Vec3::Z * sunk));
    };
    let (top, _, _, corner, space) = PLATE_TEXT;
    let long = PLATE_NAME.iter().map(|l| l.0 + space).sum::<f32>() - space;
    let mut x = (PLATE_BAND + PLATE.x * 1000.0 - PLATE_RIM[8].0 * 1000.0 - long) * 0.5;
    for (width, letter) in PLATE_NAME {
        let place = |q: Vec<Vec2>| q.into_iter().map(|q| q + v2(x, top)).collect::<Vec<_>>();
        if letter.is_empty() {
            let [outer, hole] = plate_q(width).map(place);
            print(M::PlaqueInk, PLATE_LETTER, outer, &[ccw(hole.into_iter().map(mm).collect())]);
        } else {
            print(M::PlaqueInk, PLATE_LETTER, place(rounded(&letter.iter().map(|&(x, y)| v2(x, y)).collect::<Vec<_>>(), corner, 3)), &[]);
        }
        x += width + space;
    }
    let (middle, ring, size) = PLATE_STARS;
    for i in 0..12 {
        let c = middle + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 12.0) * ring;
        let point = |k: usize| c + Vec2::from_angle((k as f32 * 36.0 - 90.0).to_radians()) * size * if k % 2 == 0 { 1.0 } else { 0.4 };
        print(M::SpringOhlinsYellow, PLATE_PRINT, (0..10).map(point).collect(), &[]);
    }
    print(M::CaliperLogo, PLATE_PRINT, plate_s(), &[]);

    // Carrier: a gloss black board with a raised rim, a shadow gap behind the plate, a screw on each side of it.
    let board = |by: f32| rounded(&crate::hardware::rect(CARRIER.x - 2.0 * by, CARRIER.y - 2.0 * by, 0.0), CARRIER_CORNER - by * 0.5, 4);
    let face = shift(at, 0.0, -CARRIER_LOW, -CARRIER_BACK);
    let black = CARBON.with(M::GlossBlack);
    extrude(m, black, shift(face, 0.0, 0.0, -CARRIER_THICK), &board(0.0004), &[], CARRIER_THICK, 0.0004);
    extrude(m, black, shift(face, 0.0, 0.0, -CARRIER_THICK * 0.5), &board(0.0), &[board(CARRIER_RIM.0)], CARRIER_THICK * 0.5 + CARRIER_RIM.1, 0.0008);
    for x in [-CARRIER_SCREW.0, CARRIER_SCREW.0] {
        crate::hardware::torx_bolt(m, CARBON.with(M::AluminumMachined), shift(face, x, CARRIER_LOW, 0.0), CARRIER_SCREW.1);
    }

    // A rail runs from strake to strake over the strip of floor between the recess and the windows, which would shine as a lone light dash.
    let rail = rounded(&crate::hardware::rect(0.4600, 0.0260, 0.0), 0.0040, 3);
    extrude(m, CARBON.with(M::SatinBlackPlastic), frame(p(0.0, 0.3710, -2.2120), Vec3::Z, Vec3::Y), &rail, &[], 0.0500, 0.0020);
    // Two brackets hold the carrier off the bumper.
    for x in [-0.150, 0.150] {
        let c = at.transform_point3(p(-x, 0.012, -CARRIER_BACK - CARRIER_THICK + 0.0006));
        let bar = rounded(&crate::hardware::rect(0.050, 0.0140, 0.0), 0.0030, 3);
        extrude(m, CARBON.with(M::SatinBlackPlastic), frame(c, Vec3::Z, Vec3::Y), &bar, &[], RECESS_BACK.0 - c.z + 0.004, 0.0010);
    }
}

/// Cover of the towing eye in the lip, right of the plate.
fn tow_eye(m: &mut MeshBuffer, body: &Trace) {
    let (x, y) = (-0.470, 0.462);
    let at = axis(body.along(p(x, y, -2.8), Vec3::Z), facing(body, x, y));
    let r = 0.0215;
    lathe(m, CARBON.with(M::MatteBlackCavity), at, &[v2(r + 0.0014, 0.0003), v2(r - 0.0006, 0.0003)], 48);
    lathe(m, CARBON, at, &[v2(r - 0.0002, -0.0010), v2(r - 0.0002, 0.0007), v2(r - 0.0010, 0.0014), v2(0.0, 0.0016)], 48);
    let notch = hull(&[(v2(-0.0045, -r + 0.0040), 0.0014), (v2(0.0045, -r + 0.0040), 0.0014)], 12);
    extrude(m, CARBON.with(M::MatteBlackCavity), shift(at, 0.0, 0.0, 0.0012), &notch, &[], 0.0006, 0.0);
}
