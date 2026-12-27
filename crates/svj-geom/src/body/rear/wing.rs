//! ALA 2.0 rear wing: main plane, endplates that turn into the side pylons, outlet slots, flaps at the
//! foot of the fin (fin.rs).
use super::super::solid::{both, pair};
use super::super::trace::Trace;
use super::carbon;
use super::kit::*;
use crate::hardware::{axis, bend, extrude_warped, frame, offset, pin, torx_bolt, washer, Surf};
use crate::MeshBuffer;
use glam::Vec3;
use svj_core::hardpoints::ALA_REAR_L;
use svj_core::{MaterialId as M, PartId as P};

/// Points round the main plane's section and stations across its span.
const PLANE_AROUND: usize = 76;
const PLANE_SPAN: usize = 150;
/// Points round the pylon and fin sections; longest step along them.
const PYLON_AROUND: usize = 40;
const PYLON_STEP: f32 = 0.010;

const CARBON: Surf = Surf::new(M::CarbonTwillGloss, P::RearWingStatic);

/// Main plane by distance from the centreline: leading edge z, y; trailing edge z, y; thickness.
/// All wing coordinates are those of the photographs (`Photo` in kit.rs maps them to the body).
const PLANE: [(f32, [f32; 5]); 8] = [
    (0.00, [-2.108, 1.041, -2.288, 1.068, 0.0270]),
    (0.14, [-2.108, 1.041, -2.287, 1.067, 0.0270]),
    (0.27, [-2.086, 1.037, -2.270, 1.062, 0.0265]),
    (0.38, [-2.052, 1.031, -2.244, 1.055, 0.0260]),
    (0.50, [-2.014, 1.024, -2.210, 1.047, 0.0250]),
    (0.63, [-1.982, 1.017, -2.170, 1.038, 0.0235]),
    (0.77, [-1.946, 1.009, -2.109, 1.027, 0.0215]),
    (0.86, [-1.918, 1.003, -2.062, 1.018, 0.0200]),
];
/// The plane ends inside the wall of the endplate.
const PLANE_END: f32 = 0.8565;

fn plane(x: f32, k: usize) -> f32 {
    let mut keys: Vec<(f32, f32)> = PLANE[1..].iter().rev().map(|s| (-s.0, s.1[k])).collect();
    keys.extend(PLANE.iter().map(|s| (s.0, s.1[k])));
    soft(&keys, x, 0.09)
}

/// Point of the section at `x`: `s` runs from the leading (0) to the trailing edge (1).
/// The section is an inverted aerofoil: flat to hollow on top, full underneath.
fn section(x: f32, s: f32, top: bool) -> Vec3 {
    let le = p(x, plane(x, 1), plane(x, 0));
    let te = p(x, plane(x, 3), plane(x, 2));
    let chord = te - le;
    let c = chord.length();
    let up = chord.cross(Vec3::X).normalize();
    let up = if up.y < 0.0 { -up } else { up };
    let t = plane(x, 4) / c;
    let thick = 5.0 * t * (0.2969 * s.sqrt() - 0.1260 * s - 0.3516 * s * s + 0.2843 * s * s * s - 0.1036 * s * s * s * s) * c + 0.0012 * s;
    let camber = -0.034 * 4.0 * s * (1.0 - s) * c;
    // A short upturned lip along the trailing edge.
    let lip = 0.006 * ((s - 0.90) / 0.10).max(0.0).powi(2);
    le + chord * s + up * (camber + lip + if top { thick } else { -thick })
}

pub fn build(m: &mut MeshBuffer, body: &Trace, cage: &Anchors, photo: Photo) {
    main_plane(m, photo);
    both(m, P::RearWingStatic, |m| pylon(m, body, photo));
    super::fin::build(m, body, cage, photo);
    scoop(m, body, cage);
    pair(m, (P::AlaRearL, P::AlaRearR), flap);
}

fn main_plane(m: &mut MeshBuffer, photo: Photo) {
    let section = |x: f32, s: f32, top: bool| photo.at(section(x, s, top));
    let first = m.indices.len();
    let n = PLANE_AROUND / 2;
    let ease = |i: usize| 0.5 - 0.5 * (i as f32 / n as f32 * std::f32::consts::PI).cos();
    let rings = (0..=PLANE_SPAN)
        .map(|j| {
            let x = PLANE_END * (2.0 * j as f32 / PLANE_SPAN as f32 - 1.0);
            let top = (0..=n).map(|i| section(x, 1.0 - ease(i), true));
            top.chain((1..=n).map(|i| section(x, ease(i), false))).collect()
        })
        .collect();
    skin(m, CARBON, rings, (true, true));
    carbon::chordwise(m, first);

    // Outlet slots: air from the pylons leaves here and separates the flow under the plane.
    let below = frame(Vec3::ZERO, -Vec3::Y, Vec3::Z);
    let inv = below.inverse();
    for (x0, x1) in [(0.045, 0.200), (0.220, 0.375), (0.395, 0.560), (0.580, 0.760)] {
        for side in [-1.0, 1.0] {
            let k = 8;
            let at = |i: usize, s: f32| section(side * (x0 + (x1 - x0) * i as f32 / k as f32), s, false);
            let corners: Vec<_> = [at(0, 0.26), at(k, 0.26), at(k, 0.345), at(0, 0.345)].iter().map(|q| inv.transform_point3(*q).truncate()).collect();
            let end = m.indices.len();
            cut(m, first..end, below, &corners, (-photo.y(1.09), -photo.y(0.97)));
            let q = |t: f32, a: usize, b: usize| {
                let (c, d) = (corners[a].lerp(corners[b], t), 0.0);
                below.transform_point3(c.extend(d))
            };
            // The rim follows the straight cut on the curved underside.
            let drop = |w: Vec3| {
                let s = (w.z - photo.z(plane(w.x, 0))) / (plane(w.x, 2) - plane(w.x, 0));
                section(w.x, s, false)
            };
            let mut rim: Vec<Vec3> = vec![];
            for (a, b, n) in [(0, 1, k), (1, 2, 2), (2, 3, k), (3, 0, 2)] {
                rim.extend((0..n).map(|i| drop(q(i as f32 / n as f32, a, b))));
            }
            pocket(m, CARBON, CARBON.with(M::MatteBlackCavity), &rim, p(0.0, 0.0105, 0.004));
        }
    }
}

/// Endplate, lower arm and foot in one piece, left side. The path runs down the endplate, inwards
/// along the arm and down to the deck.
fn pylon(m: &mut MeshBuffer, body: &Trace, photo: Photo) {
    let foot = body.along(p(0.514, 1.3, photo.z(-2.075)), -Vec3::Y);
    let turns = [photo.at(p(0.8640, 1.0410, 0.0)), photo.at(p(0.8590, 0.9445, 0.0)), photo.at(p(0.5190, 0.9010, 0.0)), foot].map(|q| q.with_z(0.0));
    let path = refine(&bend(&turns, 0.014, 7), PYLON_STEP);
    let mut far = vec![0.0; path.len()];
    for i in 1..path.len() {
        far[i] = far[i - 1] + path[i].distance(path[i - 1]);
    }
    let total = far[path.len() - 1];
    let elbow = turns[0].distance(turns[1]) - 0.008;
    let knee = elbow + turns[1].distance(turns[2]) - 0.02;
    // Front and rear edge along the path: chamfered upper corner, raked rear edge, swept arm.
    // The arm's edges are straight: from up to 20 views each, about 3 mm (tools/shape/outline.py). As one soft curve with
    // the endplate the arm was 45 mm too deep behind the elbow.
    let front = [(0.0, -1.888), (0.012, -1.866), (0.046, -1.818), (elbow - 0.010, -1.811), (elbow + 0.047, -1.838), (elbow + 0.088, -1.871), (elbow + 0.289, -1.981), (knee, -1.984), (total, -1.980)];
    let rear = [(0.0, -2.072), (0.030, -2.062), (elbow, -2.025), (elbow + 0.078, -2.026), (knee, -2.156), (total, -2.166)];
    // Its nose hangs lower than its tail there.
    let droop = [(0.0, 0.0), (elbow - 0.040, 0.0), (elbow, 0.0110), (elbow + 0.120, 0.0110), (elbow + 0.180, 0.0030), (knee, 0.0), (total, 0.0)];
    // About 20 mm of arm and foot show from straight behind, in three photographs.
    let half = [(0.0, 0.0050), (elbow - 0.03, 0.0052), (elbow + 0.05, 0.0095), (total, 0.0105)];

    // Extra stations round off the upper edge of the endplate.
    let mut stations: Vec<(f32, f32)> = [(0.0, 0.35), (0.0006, 0.62), (0.0018, 0.86), (0.0036, 1.0)].to_vec();
    stations.extend(far.iter().filter(|s| **s > 0.007).map(|s| (*s, 1.0)));
    let point = |s: f32| {
        let i = (1..path.len() - 1).find(|&i| far[i] >= s).unwrap_or(path.len() - 1);
        let t = (s - far[i - 1]) / (far[i] - far[i - 1]);
        let tangent = |i: usize| (path[(i + 1).min(path.len() - 1)] - path[i.saturating_sub(1)]).normalize();
        (path[i - 1].lerp(path[i], t), tangent(i - 1).lerp(tangent(i), t).normalize())
    };
    let n = PYLON_AROUND / 2;
    let rings: Vec<Vec<Vec3>> = stations
        .iter()
        .map(|&(s, scale)| {
            let (c, t) = point(s);
            let side = t.cross(Vec3::Z);
            let (zf, zr) = (photo.z(soft(&front, s, 0.024)), photo.z(soft(&rear, s, 0.024)));
            let h = soft(&half, s, 0.040);
            let low = soft(&droop, s, 0.040);
            let sink = ((s - (total - 0.035)) / 0.035).clamp(0.0, 1.0);
            let at = |i: usize, w: f32| {
                // Rounded nose, long flat, slimmer tail.
                let u = 0.5 - 0.5 * (i as f32 / n as f32 * std::f32::consts::PI).cos();
                let nose = (1.0 - (1.0 - (u / 0.09).min(1.0)).powi(2)).sqrt();
                let tail = (1.0 - (1.0 - ((1.0 - u) / 0.03).min(1.0)).powi(2)).sqrt();
                let taper = 1.0 - 0.12 * ((u - 0.25) / 0.75).max(0.0).powi(3);
                let q = c + side * (w * h * scale * nose * tail * taper) + Vec3::Z * (zf + (zr - zf) * u) - Vec3::Y * (low * (1.0 - u));
                if sink == 0.0 { q } else { q.with_y(q.y + (deck(body, q) - foot.y) * sink) }
            };
            (0..=n).map(|i| at(i, 1.0)).chain((1..n).rev().map(|i| at(i, -1.0))).collect()
        })
        .collect();
    let last = rings.last().unwrap().clone();
    skin(m, CARBON, rings, (true, false));

    // Rubber gasket between the foot and the painted deck.
    let centre = last.iter().copied().sum::<Vec3>() / last.len() as f32;
    let grow = |d: f32, h: f32| -> Vec<Vec3> {
        last.iter()
            .map(|q| {
                let out = p(q.x - centre.x, 0.0, (q.z - centre.z) * 0.08).normalize_or_zero();
                p(q.x, deck(body, *q) + h, q.z) + out * d
            })
            .collect()
    };
    skin(m, CARBON.with(M::RubberSeal), vec![grow(0.0022, -0.002), grow(0.0022, 0.0012), grow(0.0014, 0.0022), grow(-0.001, 0.0022)], (false, false));

    // Two screws hold the plane from outside.
    let dark = CARBON.with(M::HardwareBlackOxide);
    let out = (turns[0] - turns[1]).cross(Vec3::Z).normalize();
    for z in [-1.882, -1.940] {
        let c = turns[0].lerp(turns[1], 0.53).with_z(photo.z(z));
        let seat = frame(c + out * 0.0036, out, Vec3::Y);
        washer(m, dark, seat, 0.004, 0.0105, 0.0011);
        torx_bolt(m, dark, crate::hardware::shift(seat, 0.0, 0.0, 0.0009), 0.0078);
    }
}

fn deck(body: &Trace, q: Vec3) -> f32 {
    body.along(q.with_y(1.03), -Vec3::Y).y
}

fn refine(path: &[Vec3], step: f32) -> Vec<Vec3> {
    let mut out = vec![path[0]];
    for w in path.windows(2) {
        let k = (w[0].distance(w[1]) / step).ceil().max(1.0) as usize;
        out.extend((1..=k).map(|i| w[0].lerp(w[1], i as f32 / k as f32)));
    }
    out
}

/// Air scoop ahead of the fin, half of each edge from the centreline out: its front lip, and the
/// rear edge that follows the painted lip and the foot of the fin. Solved from three video frames
/// of two cars.
const SCOOP_LIP: [Vec3; 4] = [p(0.0, 0.967, -1.757), p(0.030, 0.962, -1.757), p(0.110, 0.945, -1.702), p(0.162, 0.923, -1.624)];
const SCOOP_REAR: [(f32, f32); 4] = [(0.0, -1.8590), (0.038, -1.8530), (0.110, -1.815), (0.188, -1.758)];
/// It is part of the engine cover and comes off with it.
const SCOOP: Surf = Surf::new(M::CarbonTwillGloss, P::EngineDeck);
const SCOOP_SHEET: f32 = 0.0030;
/// Greatest height of the rubber under its rear edge: the black strip before the lip runs on here (T1, H1).
const SCOOP_SEAL: f32 = 0.0220;
/// Half its length.
const SCOOP_SEAL_X: f32 = 0.1580;
const SCOOP_STEPS: usize = 14;
const SCOOP_CELLS: Hexes = Hexes { rise: 0.0205, wall: 0.0030, stretch: 0.0030, round: 0.0018, origin: v2(0.0, 1.7120) };
/// Front edge of the mesh in the scoop's mouth.
const SCOOP_MESH_Z: f32 = -1.6850;

fn scoop(m: &mut MeshBuffer, body: &Trace, cage: &Anchors) {
    let now = Trace::new(m);
    let floor = |x: f32, z: f32| now.along(p(x, 1.02, z), -Vec3::Y).y;
    let mut lip = SCOOP_LIP;
    lip[3].y = floor(lip[3].x, lip[3].z) + 0.0020;
    let both_sides = |half: &[Vec3]| -> Vec<Vec3> { half.iter().skip(1).rev().map(|q| *q * p(-1.0, 1.0, 1.0)).chain(half.iter().copied()).collect() };
    let round = |half: &[Vec3]| refine(&bend(&both_sides(half), 0.016, 8), 1.0);
    let front = round(&lip);
    let rear: Vec<Vec3> = round(&SCOOP_REAR.map(|(x, z)| p(x, 0.92, z)));
    let line = |q: &[Vec3], n: usize| -> Vec<Vec3> {
        // Same share of the length on both edges, so that the ruling lines do not twist.
        let mut far = vec![0.0];
        for w in q.windows(2) {
            far.push(far[far.len() - 1] + w[0].distance(w[1]));
        }
        (0..=n)
            .map(|k| {
                let s = far[far.len() - 1] * k as f32 / n as f32;
                let i = (1..q.len() - 1).find(|&i| far[i] >= s).unwrap_or(q.len() - 1);
                q[i - 1].lerp(q[i], ((s - far[i - 1]) / (far[i] - far[i - 1]).max(1e-9)).clamp(0.0, 1.0))
            })
            .collect()
    };
    let n = 72;
    let (front, rear) = (line(&front, n), line(&rear, n));
    // The rear edge lies on the paint with a gap of a millimetre.
    // The lip counts as it was before its front edge was folded down (panel.rs).
    let lip_edge = |x: f32| cage.at("lc0").lerp(cage.at("P1"), x.abs() / cage.at("P1").x).z - 0.0010;
    let mut seat: Vec<f32> = rear.iter().map(|q| floor(q.x, q.z).max(body.along(p(q.x, 1.02, q.z.min(lip_edge(q.x))), -Vec3::Y).y)).collect();
    // An even arch over the corners of the fin's foot, lifted until it clears them.
    let paint = seat.clone();
    for _ in 0..20 {
        seat = (0..=n).map(|i| (seat[i.saturating_sub(1)] + 2.0 * seat[i] + seat[(i + 1).min(n)]) * 0.25).collect();
    }
    let short = paint.iter().zip(&seat).map(|(p, s)| p - s).fold(0.0, f32::max);
    seat.iter_mut().for_each(|y| *y += short);
    let rear: Vec<Vec3> = rear.iter().zip(&seat).map(|(q, y)| q.with_y(y + SCOOP_SHEET + 0.0010)).collect();
    let surface = |i: usize, t: f32| front[i].lerp(rear[i], t) + Vec3::Y * (0.0060 * 4.0 * t * (1.0 - t));
    let normal = |i: usize, t: f32| {
        let (a, b) = (surface(i.saturating_sub(1), t), surface((i + 1).min(n), t));
        let v = (b - a).cross(surface(i, (t + 0.02).min(1.0)) - surface(i, (t - 0.02).max(0.0))).normalize();
        if v.y < 0.0 { -v } else { v }
    };
    // Both edges are rolled: the sheet thins out over the last millimetre.
    let mut stations = vec![(0.0, 0.25), (0.004, 0.75), (0.012, 1.0)];
    stations.extend((1..SCOOP_STEPS).map(|k| (k as f32 / SCOOP_STEPS as f32, 1.0)));
    stations.extend([(0.988, 1.0), (0.996, 0.75), (1.0, 0.25)]);
    let rings = stations
        .iter()
        .map(|&(t, thick)| {
            let half = SCOOP_SHEET * 0.5;
            let at = |i: usize, side: f32| surface(i, t) + normal(i, t) * (side * half * thick - half);
            (0..=n).map(|i| at(i, 1.0)).chain((0..=n).rev().map(|i| at(i, -1.0))).collect()
        })
        .collect();
    let sheet = m.indices.len();
    skin(m, SCOOP, rings, (true, true));
    let across = |i: usize| normal(i, 0.5);
    carbon::facets(m, sheet, &[across(n / 2), across(n / 8), across(n - n / 8), -across(n / 2), -across(n / 8), -across(n - n / 8)]);

    // Rubber under the rear edge: a black line along the paint, as on the real cars. Open, the slit is
    // under two pixels high at `cam_rear` and breaks into dashes.
    // Its foot follows the highest paint nearby, so that it clears the corners between two stations, and
    // it ends before the lip does.
    let under_edge = |i: usize| {
        let near = i.saturating_sub(1)..=(i + 1).min(n);
        near.flat_map(|k| [0.0, 0.0012, 0.0041, 0.0070].map(|back| floor(rear[k].x, rear[k].z + back)).into_iter().chain([paint[k]])).fold(f32::MIN, f32::max)
    };
    let seal = (0..=n)
        .filter(|&i| rear[i].x.abs() < SCOOP_SEAL_X)
        .map(|i| {
            let (q, top) = (rear[i], rear[i].y - SCOOP_SHEET * 0.5);
            let foot = (under_edge(i) + 0.0009).clamp(top - SCOOP_SEAL, top - 0.0003);
            [(0.0012, top), (0.0070, top), (0.0070, foot), (0.0012, foot)].iter().map(|&(back, y)| p(q.x, y, q.z + back)).collect()
        })
        .collect();
    skin(m, SCOOP.with(M::RubberSeal), seal, (true, true));

    // Hexagon mesh in the mouth, from the black frame up to just under the lip.
    let under = |x: f32| {
        let i = (1..n).find(|&i| front[i].x >= x).unwrap_or(n);
        front[i - 1].lerp(front[i], (x - front[i - 1].x) / (front[i].x - front[i - 1].x).max(1e-9))
    };
    let half: Vec<(f32, f32)> = [0.0, 0.030, 0.070, 0.108].iter().map(|&x| (x, under(x).z - 0.002)).collect();
    let wide = (0..60).map(|k| 0.1 + k as f32 * 0.001).find(|&x| under(x).z > SCOOP_MESH_Z).unwrap();
    let mut outline = vec![(0.0, SCOOP_MESH_Z), (wide - 0.001, SCOOP_MESH_Z)];
    outline.extend(half.iter().rev());
    let region = over(&mirrored(&outline));
    let holes = SCOOP_CELLS.fill(&offset(&region, -0.0022));
    let low = floor(0.0, SCOOP_MESH_Z + 0.004) - 0.0010;
    let flat = from_above();
    extrude_warped(m, SCOOP.with(M::GlossBlack), &dense(&region, 0.012), &holes, 0.0060, 0.0008, 1, |q| {
        let (x, z) = (flat.transform_point3(q).x, flat.transform_point3(q).z);
        let top = under(x);
        let t = ((SCOOP_MESH_Z - z) / (SCOOP_MESH_Z - top.z).max(0.004)).clamp(0.0, 1.0);
        p(x, low + (top.y - 0.0050 - low) * t + q.z - 0.0060, z)
    });
}

/// Left flap of the air box at the foot of the fin, hinged on its leading edge.
fn flap(m: &mut MeshBuffer) {
    let h = ALA_REAR_L.pivot;
    let s = Surf::new(M::CarbonForged, P::AlaRearL);
    let outline = over(&[(0.0045, h.z - 0.0020), (0.0925, h.z - 0.0020), (0.0925, h.z - 0.0200), (0.0680, h.z - 0.0520), (0.0045, h.z - 0.0520)]);
    let flat = from_above();
    extrude_warped(m, s, &outline, &[], 0.0040, 0.0009, 1, |q| flat.transform_point3(q) + Vec3::Y * (h.y - 0.0035));
    for x in [0.018, 0.040, 0.062] {
        let rib = over(&[(x - 0.0014, h.z - 0.010), (x + 0.0014, h.z - 0.010), (x + 0.0014, h.z - 0.044), (x - 0.0014, h.z - 0.044)]);
        extrude_warped(m, s, &rib, &[], 0.0050, 0.0004, 1, |q| flat.transform_point3(q) + Vec3::Y * (h.y - 0.0080));
    }
    for x in [0.0110, 0.0400, 0.0690] {
        pin(m, s.with(M::HardwareBlackOxide), axis(p(x, h.y - 0.0010, h.z), Vec3::X), 0.0034, 0.018, 0.0005, 18);
    }
}
