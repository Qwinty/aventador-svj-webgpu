//! Central fin of the wing: painted body with flat sides on a hollow foot, carbon cap over the plane.
//!
//! Its corners were solved from six photographs and two video frames of eight cars (2 to 5 mm), in the
//! body's own coordinates. The side face is one plane: `SIDE` predicts the corners that were not used
//! for it within 2 mm.
use super::super::solid::both;
use super::super::trace::Trace;
use super::carbon;
use super::kit::*;
use crate::hardware::{frame, grid, text, Surf, TextStyle};
use crate::MeshBuffer;
use glam::Vec3;
use svj_core::{MaterialId as M, PartId as P};

const CARBON: Surf = Surf::new(M::CarbonTwillGloss, P::RearWingStatic);
const PAINT: Surf = CARBON.with(M::BodyPaint);

/// Left half of a section: edge of the narrow front face, front and rear edge of the side face, edge
/// at the back on the centreline.
type Half = [Vec3; 4];

/// The front edges, from the foot to the seam under the cap.
const FRONT: [Vec3; 2] = [p(0.0135, 0.9445, -1.8570), p(0.0135, 1.0265, -1.9620)];
const EDGE: [Vec3; 2] = [p(0.0474, 0.9430, -1.9363), p(0.0364, 1.0220, -2.0130)];
/// Above the step, by height: z of the side's rear edge and of the centre edge.
const SIDE_REAR: [(f32, f32); 8] =
    [(0.9349, -2.0690), (0.9550, -2.0747), (0.9700, -2.0806), (0.9850, -2.0876), (1.0000, -2.0955), (1.0100, -2.1008), (1.0200, -2.1050), (1.0320, -2.1090)];
const REAR: [(f32, f32); 9] = [
    (0.9352, -2.1110), (0.9550, -2.1147), (0.9700, -2.1194), (0.9850, -2.1266), (1.0000, -2.1356), (1.0100, -2.1435), (1.0200, -2.1538), (1.0300, -2.1655),
    (1.0420, -2.1850),
];
/// Below the step both edges run out backwards: height and z of the side's lowest corner, z of the tail
/// on the deck.
const HEEL: (f32, f32) = (0.9010, -2.1210);
const TAIL: f32 = -2.1940;
/// Share of the front edges' height that belongs to the part below the step.
const BELOW: f32 = 0.10;
/// Half length of the bend at the step, as a share of the part below and above it.
const STEP_BEND: f32 = 0.045;

/// Plane of the side face: x at a height and z.
fn side(y: f32, z: f32) -> f32 {
    0.0321 - 0.0268 * (y - 0.9349) + 0.1154 * (z + 2.0705)
}

/// Section at `v`: -1 on the foot, 0 at the step, 1 at the seam under the cap.
fn section(v: f32, tail: Vec3) -> Half {
    let share = if v < 0.0 { BELOW * (1.0 + v) } else { BELOW + (1.0 - BELOW) * v };
    let line = |e: [Vec3; 2]| e[0] + (e[1] - e[0]) * share;
    let step = |k: &[(f32, f32)]| p(0.0, k[0].0, k[0].1);
    let edge = |k: &[(f32, f32)], low: Vec3, v: f32| {
        if v < 0.0 {
            return step(k) + (step(k) - low) * v;
        }
        let y = k[0].0 + (k[k.len() - 1].0 - k[0].0) * v;
        p(0.0, y, curve(k, y))
    };
    let bent = |k: &[(f32, f32)], low: Vec3| {
        if v.abs() >= STEP_BEND {
            return edge(k, low, v);
        }
        bow(edge(k, low, -STEP_BEND), step(k), edge(k, low, STEP_BEND), 0.5 + 0.5 * v / STEP_BEND)
    };
    let back = bent(&SIDE_REAR, p(0.0, HEEL.0, HEEL.1));
    [line(FRONT), line(EDGE), back.with_x(side(back.y, back.z)), bent(&REAR, tail)]
}

/// Quadratic arc from `a` to `c` with its corner at `b`.
fn bow(a: Vec3, b: Vec3, c: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t).lerp(b.lerp(c, t), t)
}

/// Closed ring through both halves. Every corner is rounded over `round` on either side of it, the
/// faces between them stay flat.
fn ring(h: Half, round: [f32; 4]) -> Vec<Vec3> {
    const ARC: usize = 5;
    const FLAT: usize = 3;
    let mirror = |q: Vec3| p(-q.x, q.y, q.z);
    let corners = [h[0], h[1], h[2], h[3], mirror(h[2]), mirror(h[1]), mirror(h[0])];
    let round = [round[0], round[1], round[2], round[3], round[2], round[1], round[0]];
    let n = corners.len();
    let end = |i: usize, other: usize| {
        let d = corners[other] - corners[i];
        corners[i] + d * (round[i] / d.length().max(1e-6)).min(0.45)
    };
    let mut out = vec![];
    for i in 0..n {
        let (last, next) = ((i + n - 1) % n, (i + 1) % n);
        let (a, b) = (end(i, last), end(i, next));
        out.extend((0..=ARC).map(|k| bow(a, corners[i], b, k as f32 / ARC as f32)));
        let far = end(next, i);
        out.extend((1..FLAT).map(|k| b.lerp(far, k as f32 / FLAT as f32)));
    }
    out
}

/// Radii of the painted edges; the centre edge is sharp below the step and soft above it.
fn paint_round(v: f32) -> [f32; 4] {
    let soft = ((v + 0.05) / 0.25).clamp(0.0, 1.0);
    [0.0055, 0.0030, 0.0035, 0.0032 + 0.0090 * soft * soft * (3.0 - 2.0 * soft)]
}

pub fn build(m: &mut MeshBuffer, body: &Trace, cage: &Anchors, photo: Photo) {
    // In front of the lip's edge there is no deck: the foot ends under the engine cover's scoop.
    let (middle, corner) = (cage.at("lc0"), cage.at("P1"));
    let deck = |x: f32, z: f32| {
        let edge = middle.lerp(corner, (x / corner.x).clamp(0.0, 1.0)).z - 0.0020;
        body.along(p(x, 1.03, z.min(edge)), -Vec3::Y).y
    };
    let tail = p(0.0, deck(0.0, TAIL), TAIL);

    let mut at: Vec<f32> = vec![-1.05, -1.0, -0.8, -0.6, -0.4, -0.2, -0.09];
    at.extend((0..=6).map(|k| STEP_BEND * (k as f32 / 3.0 - 1.0)));
    at.push(0.09);
    at.extend((2..=14).map(|k| k as f32 / 14.0));
    let first = m.indices.len();
    skin(m, PAINT, at.iter().map(|&v| ring(section(v, tail), paint_round(v))).collect(), (false, true));
    recess(m, first);
    both(m, P::RearWingStatic, |m| flank(m, &deck, tail));
    saddle(m);
    cap(m, tail, photo);
}

/// Black half-moon in the rear face, close under the cap (two cars).
fn recess(m: &mut MeshBuffer, first: usize) {
    const TOP: f32 = 1.0270;
    let own = MeshBuffer { vertices: m.vertices.clone(), indices: m.indices[first..].to_vec() };
    let fin = Trace::new(&own);
    let arc = (0..=10).map(|k| (std::f32::consts::PI * k as f32 / 10.0).sin_cos()).map(|(s, c)| (0.0092 * c, TOP - 0.0105 * s));
    let outline: Vec<(f32, f32)> = arc.collect();
    let end = m.indices.len();
    cut(m, first..end, from_behind(), &seen(&outline), (2.05, 2.25));
    let rim: Vec<Vec3> = dense(&seen(&outline), 0.002).iter().map(|q| fin.along(p(-q.x, q.y, -2.4), Vec3::Z)).collect();
    pocket(m, PAINT, CARBON.with(M::MatteBlackCavity), &rim, p(0.0, 0.0, 0.0060));
}

/// Where the foot meets the deck, from the tail to the scoop of the engine cover (x, z): seven photographs.
const CREASE: [(f32, f32); 10] = [
    (0.000, TAIL), (0.020, -2.1860), (0.040, -2.1650), (0.060, -2.1310), (0.080, -2.0930), (0.100, -2.0420), (0.120, -1.9800), (0.138, -1.9020), (0.150, -1.8380),
    (0.157, -1.7800),
];
/// Paint along the scoop's rear edge, from the front face outwards: share of the way, z.
const SEAM: [(f32, f32); 6] = [(0.0, -1.8580), (0.18, -1.8528), (0.37, -1.8380), (0.60, -1.8205), (0.86, -1.7950), (1.0, -1.7800)];
/// How far the paint runs on under the scoop.
const UNDER: f32 = 0.0120;
/// Fillet between the foot and the fin's faces, and between the foot and the deck.
const FILLET: f32 = 0.0060;
const RIM: f32 = 0.0040;
/// Depth of the hollow as a share of the foot's width, at the back; it fades out towards the scoop.
const HOLLOW: f32 = 0.055;

/// Left half of the foot: from the lower edge of the fin's faces out to the deck.
fn flank(m: &mut MeshBuffer, deck: &dyn Fn(f32, f32) -> f32, tail: Vec3) {
    // Lower corners of the fin, and the way up on the face behind each stretch between them.
    let low = section(-1.0, tail);
    let path = [low[3], low[2], low[1], low[0].with_z(SEAM[0].1)];
    let up = section(-0.8, tail);
    let rise = [(up[3] + up[2] - low[3] - low[2]).normalize(), (up[2] + up[1] - low[2] - low[1]).normalize(), (up[1] + up[0] - low[1] - low[0]).normalize()];
    // Stations: share of the run along the path and along the crease. Both corners fall on a station.
    const RUN: [f32; 4] = [0.0, 0.26, 0.74, 1.0];
    let stations: Vec<f32> = (0..=50).map(|k| k as f32 / 50.0).collect();
    let inner = |s: f32| {
        let i = (1..3).find(|&i| s <= RUN[i]).unwrap_or(3);
        let q = path[i - 1].lerp(path[i], (s - RUN[i - 1]) / (RUN[i] - RUN[i - 1]));
        // The way up turns over a short stretch at the corners.
        let side = |k: usize| smooth((s - RUN[k]) / 0.05 + 0.5);
        (q, rise[0].lerp(rise[1], side(1)).lerp(rise[2], side(2)).normalize())
    };
    let length: Vec<(f32, f32)> = CREASE.iter().scan((0.0, CREASE[0]), |(far, last), q| {
        *far += (q.0 - last.0).hypot(q.1 - last.1);
        *last = *q;
        Some((*far, 0.0))
    }).collect();
    let total = length[length.len() - 1].0;
    let along = |k: usize| -> Vec<(f32, f32)> { length.iter().zip(&CREASE).map(|(l, q)| (l.0 / total, [q.0, q.1][k])).collect() };
    let (xs, zs) = (along(0), along(1));
    let outer = |s: f32| {
        let (x, z) = (soft(&xs, s, 0.08), soft(&zs, s, 0.08));
        p(x, deck(x, z), z)
    };
    // Surface between the two lines, `t` from the fin outwards.
    let end = (path[3], outer(1.0));
    let surface = |s: f32, t: f32| {
        let ((a, _), b) = (inner(s), outer(s));
        let q = a.lerp(b, t);
        let sag = HOLLOW * a.distance(b) * 4.0 * t * (1.0 - t) * (1.0 - smooth((s - 0.55) / 0.45));
        let bulge = (curve(&SEAM, t) - end.0.lerp(end.1, t).z) * smooth((s - RUN[2]) / (1.0 - RUN[2]));
        q + p(0.0, -sag, bulge)
    };
    const ROUND: usize = 5;
    const WIDE: usize = 14;
    let row = |s: f32| -> Vec<Vec3> {
        let ((a, up), b) = (inner(s), outer(s));
        let wide = a.distance(b);
        // Tight at the end of the side face, and gone where the front face runs into the scoop.
        let tight = 1.0 - 0.7 * (-((s - RUN[1]) / 0.05).powi(2)).exp();
        let r = FILLET.min(0.30 * wide) * tight * (1.0 - smooth((s - 0.86) / 0.14)) + 0.0002;
        let share = (r / wide.max(1e-6)).min(0.3);
        let lift = up * r * 0.9;
        let mut out: Vec<Vec3> = (0..=ROUND).map(|k| bow(a + lift, a, surface(s, share), k as f32 / ROUND as f32)).collect();
        let rim = (RIM / wide.max(1e-6)).min(0.25);
        out.extend((1..=WIDE).map(|k| surface(s, share + (1.0 - rim - share) * k as f32 / WIDE as f32)));
        // Out on the deck: square to the crease, and down through it at the end.
        let ds = 0.01;
        let run = (outer((s + ds).min(1.0)) - outer((s - ds).max(0.0))).with_y(0.0).normalize();
        let away = p(-run.z, 0.0, run.x) * -1.0;
        let away = if away.x < 0.0 { -away } else { away };
        let on = |d: f32, h: f32| {
            let q = b + away * d;
            p(q.x, deck(q.x, q.z) + h, q.z)
        };
        let from = *out.last().unwrap();
        let reach = RIM.min(0.5 * wide + 0.0015);
        out.extend((1..=ROUND).map(|k| bow(from, b, on(reach, 0.0001), k as f32 / ROUND as f32)));
        out.push(on(reach + 0.0015, -0.0010));
        out
    };
    let mut rows: Vec<Vec<Vec3>> = stations.iter().map(|&s| row(s)).collect();
    let last = rows[rows.len() - 1].clone();
    rows.push(last.iter().map(|q| *q + p(0.0, -0.0010, UNDER)).collect());
    let n = rows[0].len();
    // Rows run forwards, points outwards: that way round the surface looks up.
    grid(m, PAINT, rows.len(), n, false, |i, j| (rows[i][j], v2(i as f32 * 0.01, j as f32 * 0.005)));
    debug_assert!((rows[21][8] - rows[20][8]).cross(rows[20][9] - rows[20][8]).y > 0.0);
}

/// Paint between the two halves of the foot, from the front face on under the scoop.
fn saddle(m: &mut MeshBuffer) {
    let (low, x) = (FRONT[0], FRONT[0].x + 0.0004);
    let z = [low.z - 0.0050, low.z, SEAM[0].1 + 0.0040, SEAM[0].1 + UNDER];
    grid(m, PAINT, 5, z.len(), false, |i, j| {
        let q = p(x * (0.5 * i as f32 - 1.0), low.y - if j == 0 { 0.0010 } else { 0.0 }, z[z.len() - 1 - j]);
        (q, v2(q.x, q.z))
    });
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Sections of the carbon cap above the seam, up to its flat top; the first one is the fin's own.
const CAP: [Half; 5] = [
    [p(0.0130, 1.0520, -1.9960), p(0.0335, 1.0500, -2.0430), p(0.0275, 1.0520, -2.1350), p(0.0, 1.0560, -2.2150)],
    [p(0.0125, 1.0820, -2.0390), p(0.0285, 1.0815, -2.0920), p(0.0255, 1.0810, -2.1880), p(0.0, 1.0800, -2.2900)],
    [p(0.0115, 1.1030, -2.0690), p(0.0225, 1.1020, -2.1120), p(0.0225, 1.1000, -2.1940), p(0.0, 1.0990, -2.2830)],
    [p(0.0080, 1.1135, -2.0870), p(0.0150, 1.1125, -2.1210), p(0.0150, 1.1100, -2.1870), p(0.0, 1.1080, -2.2590)],
    [p(0.0020, 1.1148, -2.0970), p(0.0040, 1.1140, -2.1260), p(0.0040, 1.1120, -2.1850), p(0.0, 1.1093, -2.2490)],
];
const CAP_ROUND: [f32; 4] = [0.0030, 0.0016, 0.0030, 0.0022];
const CAP_STEPS: usize = 4;
/// Width of the seam between paint and carbon.
const GAP: f32 = 0.0016;

fn cap(m: &mut MeshBuffer, tail: Vec3, photo: Photo) {
    let top = section(1.0, tail);
    let raised = |h: f32, inset: f32| top.map(|q| p((q.x - inset).max(0.0), q.y + h, q.z));
    let dark = [raised(-0.0010, 0.0018), raised(GAP + 0.0010, 0.0018)].map(|h| ring(h, paint_round(1.0)));
    skin(m, CARBON.with(M::MatteBlackCavity), dark.to_vec(), (false, false));

    let mut keys = vec![raised(GAP, 0.0)];
    keys.extend(CAP);
    let mut rings = vec![];
    for (i, w) in keys.windows(2).enumerate() {
        let start = if i == 0 { paint_round(1.0) } else { CAP_ROUND };
        rings.extend((0..CAP_STEPS).map(|k| k as f32 / CAP_STEPS as f32).map(|t| ring(std::array::from_fn(|c| w[0][c].lerp(w[1][c], t)), std::array::from_fn(|c| start[c] + (CAP_ROUND[c] - start[c]) * t))));
    }
    rings.push(ring(keys[keys.len() - 1], CAP_ROUND.map(|r| r * 0.5)));
    let first = m.indices.len();
    skin(m, CARBON, rings, (true, true));
    carbon::facets(m, first, &[Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y]);

    let logo = TextStyle { slant: 0.28, weight: 0.16, width: 1.25, ..TextStyle::block(0.0125, 0.0009) };
    let own = MeshBuffer { vertices: m.vertices.clone(), indices: m.indices[first..].to_vec() };
    let surface = Trace::new(&own);
    for side in [-1.0f32, 1.0] {
        let hit = |y: f32, z: f32| surface.along(photo.at(p(side * 0.2, y, z)), -Vec3::X * side);
        let (c, a, b) = (hit(1.0740, -2.150), hit(1.0800, -2.150), hit(1.0740, -2.165));
        let n = (a - c).cross(b - c).normalize();
        let n = if n.x * side < 0.0 { -n } else { n };
        text(m, CARBON.with(M::PlaqueSilver), frame(c + n * 0.0004, n, Vec3::Y), "ALA", &logo);
    }
}
