//! Intake: two wrinkle-finish plenums, the carbon spine with the firing-order plaque, runners,
//! four throttle bodies, and on either side two rubber elbows that meet in the air box.
use super::loft::*;
use super::{both_sides, even, mirror_x, ROUND_LARGE, ROUND_PIPE};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::PI;
use glam::{Mat4, Vec2, Vec3};
use svj_core::crank::cylinder_z;
use svj_core::hardpoints::v;
use std::collections::HashMap;
use svj_core::{MaterialId as M, PartId, SurfaceVertex};

const PART: PartId = PartId::EngineExternal;
/// Throttle bodies: axis height, positions along the car, face of the plenum lobe.
pub const THROTTLE_Y: f32 = 0.807;
pub const THROTTLE_Z: [f32; 2] = [-0.675, -1.010];
pub const LOBE_X: f32 = 0.200;
/// Bore of the throttle bodies, open from the lobe to the elbow: the plates turn in it.
pub const BORE_R: f32 = 0.036;
/// The whole intake stands this far to the car's left of the crank and the brace, as on the real car.
pub const MID_X: f32 = 0.029;
/// Neck of the air box between the elbows: axis, height, and its two mouths.
pub const DUCT_X: f32 = 0.4370;
pub const DUCT_Y: f32 = 0.8380;
pub const DUCT_Z: [f32; 2] = [-0.7440, -0.8620];
pub const ELBOW_R: f32 = 0.0415;

/// One station of a left-hand plenum.
struct Station {
    z: f32,
    /// Inner and outer flank.
    xi: f32,
    xo: f32,
    /// Height of the top edge at the outer flank.
    yo: f32,
    /// How far the whole top has fallen towards the ends.
    drop: f32,
}
const fn st(z: f32, xi: f32, xo: f32, yo: f32, drop: f32) -> Station {
    Station { z, xi, xo, yo, drop }
}

const STATIONS: [Station; 13] = [
    st(-0.587, 0.0460, 0.106, 0.838, 0.026),
    st(-0.604, 0.0480, 0.146, 0.846, 0.008),
    st(-0.625, 0.0480, LOBE_X, 0.8490, 0.0),
    st(-0.725, 0.0480, LOBE_X, 0.8490, 0.0),
    st(-0.752, 0.0480, 0.168, 0.8260, 0.0),
    st(-0.932, 0.0480, 0.168, 0.8260, 0.0),
    st(-0.960, 0.0480, LOBE_X, 0.8490, 0.0),
    st(-1.060, 0.0480, LOBE_X, 0.8490, 0.0),
    st(-1.094, 0.0480, 0.184, 0.8320, 0.0),
    st(-1.140, 0.0490, 0.168, 0.8240, 0.0),
    st(-1.190, 0.0820, 0.150, 0.8160, 0.004),
    st(-1.220, 0.0870, 0.132, 0.8060, 0.022),
    st(-1.242, 0.0830, 0.112, 0.7980, 0.056),
];
const BOTTOM: f32 = 0.756;
/// The flat that carries the script falls outwards at this slope.
const SLOPE: f32 = 0.085;

fn top(x: f32) -> f32 {
    0.862 - SLOPE * (x - 0.05)
}

/// Half width and top height of the carbon spine along Z.
const SPINE: [[f32; 3]; 8] = [
    [-0.587, 0.0390, 0.8300],
    [-0.602, 0.0440, 0.8540],
    [-0.700, 0.0450, 0.8600],
    [-1.120, 0.0455, 0.8600],
    [-1.150, 0.0500, 0.8570],
    [-1.166, 0.0640, 0.8520],
    [-1.226, 0.0830, 0.8080],
    [-1.250, 0.0690, 0.7680],
];

pub fn build(m: &mut MeshBuffer) {
    let mut half = MeshBuffer::default();
    shell(&mut half);
    for (i, z) in THROTTLE_Z.into_iter().enumerate() {
        throttle(&mut half, z);
        elbow(&mut half, z, DUCT_Z[i]);
    }
    let mut top = MeshBuffer::default();
    both_sides(&mut top, &half);
    badge(&mut top, 1.0);
    badge(&mut top, -1.0);
    spine(&mut top);
    plaque(&mut top);
    m.append(&top, Mat4::from_translation(Vec3::X * MID_X));
    runners(m);
    vacuum_units(m);
}

/// Height of the plenum's top at (x, z), left half in its own frame.
fn skin(x: f32, z: f32) -> f32 {
    let i = STATIONS.windows(2).position(|w| z >= w[1].z).unwrap_or(STATIONS.len() - 2);
    let (a, b) = (&STATIONS[i], &STATIONS[i + 1]);
    let t = (z - a.z) / (b.z - a.z);
    let mix = |f: fn(&Station) -> f32| f(a) + (f(b) - f(a)) * t;
    let (xo, yo) = (mix(|q| q.xo) - 0.014, mix(|q| q.yo));
    let xm = mix(ridge);
    if x < xm { top(x) } else { top(xm) + (yo - top(xm)) * (x - xm) / (xo - xm) }
}

/// Edge between the flat with the script and the outer slope.
fn ridge(q: &Station) -> f32 {
    0.150f32.min(q.xi + (q.xo - q.xi) * 0.72)
}

fn shell(m: &mut MeshBuffer) {
    let s = Surf::new(M::MagnesiumWrinkleBronze, PART);
    let rows: Vec<Vec<Vec3>> = STATIONS
        .iter()
        .map(|q| {
            let xm = ridge(q);
            let ring = [
                (q.xi, BOTTOM), (q.xo - 0.016, BOTTOM), (q.xo, BOTTOM + 0.014), (q.xo, q.yo - q.drop - 0.012), (q.xo - 0.014, q.yo - q.drop), (xm, top(xm) - q.drop), (q.xi + 0.007, top(q.xi) - q.drop), (q.xi, top(q.xi) - q.drop - 0.010),
            ];
            ring_at(&ring, q.z)
        })
        .collect();
    let from = m.indices.len();
    solid_rounded(m, s, &rows, Facets::new(0.0100, 0.0120).step(0.03), 0.012);
    for z in THROTTLE_Z {
        cut_bore(m, from, z);
        inside(m, z);
    }

    // Parting line of the mould along the flanks, from pad to pad past the openings, and pads the throttle bodies are bolted to.
    let plan: Vec<Vec2> = STATIONS.iter().map(|q| v2(q.xo, -q.z)).chain(STATIONS.iter().rev().map(|q| v2(q.xi, -q.z))).collect();
    let line = offset(&rounded(&plan, 0.012, 3), -0.0024);
    let n = line.len();
    let at = |p: Vec2| v(p.x, 0.7742, -p.y);
    for [a, b] in [[THROTTLE_Z[0], THROTTLE_Z[1]], [THROTTLE_Z[1], THROTTLE_Z[0]]] {
        let (from, to) = (v2(LOBE_X - 0.0024, 0.0450 - a), v2(LOBE_X - 0.0024, -0.0450 - b));
        // Round the plan from behind one opening to ahead of the next.
        let i = (0..n).find(|&i| line[i].x > 0.15 && line[i].y > from.y && line[(i + n - 1) % n].y <= from.y).unwrap();
        let mut run = vec![at(from)];
        for p in (0..n).map(|k| line[(i + k) % n]) {
            if p.x > 0.15 && p.y > to.y && p.y < to.y + 0.1200 {
                break;
            }
            run.push(at(p));
        }
        run.push(at(to));
        run.dedup_by(|p, q| p.distance(*q) < 1e-4);
        sweep(m, s, &run, &rect(0.0072, 0.0024, 0.0008), Vec3::Y);
    }
    for z in THROTTLE_Z {
        extrude(m, s, frame(v(LOBE_X - 0.0080, THROTTLE_Y, z), Vec3::X, Vec3::Y), &rect(0.1010, 0.0920, 0.0160), &[circle(Vec2::ZERO, MOUTH_R + 0.0004, ROUND_LARGE)], 0.0090, 0.0030);
    }
    // Thin slot in the tail shoulder.
    let slot = spline(&[(0.1060, -1.0980), (0.1180, -1.1130), (0.1260, -1.1320)].map(|(x, z)| v(x, skin(x, z) - 0.0030, z)), 5);
    sweep(m, s.with(M::MatteBlackCavity), &slot, &rect(0.0018, 0.0080, 0.0), Vec3::Y);
}

/// Bore through the wall of the plenum, a step wider than that of the throttle body: the open plates reach 6.5 mm into it.
const MOUTH_R: f32 = 0.0364;

/// Take the round opening of the throttle at `z` out of the wall, the triangles since index `from`: those it touches are laid
/// anew round it, on the same outer rim. The pad covers the place.
fn cut_bore(m: &mut MeshBuffer, from: usize, z: f32) {
    let edge = circle(Vec2::ZERO, MOUTH_R + 0.0008, ROUND_LARGE);
    // As one looks at the flank from outside: tail to the right.
    let flat = |q: &SurfaceVertex| v2(-(q.position[2] - z), q.position[1] - THROTTLE_Y);
    let (mut touched, mut rest) = (Vec::new(), Vec::new());
    for t in m.indices.split_off(from).chunks_exact(3) {
        let c = [0, 1, 2].map(|k| m.vertices[t[k] as usize]);
        let p = c.map(|q| flat(&q));
        // Apart when a side of one of the two has all of the other beyond it.
        let beyond = |a: Vec2, b: Vec2, of: &[Vec2]| of.iter().all(|&q| (b - a).perp_dot(q - a) <= 0.0);
        let facing = (p[1] - p[0]).perp_dot(p[2] - p[0]) > 1e-9 && c.iter().all(|q| q.position[0] > 0.1);
        let apart = (0..3).any(|k| beyond(p[k], p[(k + 1) % 3], &edge)) || (0..edge.len()).any(|k| beyond(edge[k], edge[(k + 1) % edge.len()], &p));
        if facing && !apart { touched.push([t[0], t[1], t[2]]) } else { rest.extend_from_slice(t) }
    }
    m.indices.extend(rest);
    // Rim of the patch: sides that only one of its triangles has.
    let sides: Vec<(u32, u32)> = touched.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).collect();
    let next: HashMap<u32, u32> = sides.iter().copied().filter(|&(a, b)| !sides.contains(&(b, a))).collect();
    let first = *next.keys().min().unwrap();
    let mut rim = vec![first];
    while next[rim.last().unwrap()] != first {
        rim.push(next[rim.last().unwrap()]);
    }
    let outer: Vec<Vec2> = rim.iter().map(|&i| flat(&m.vertices[i as usize])).collect();
    let (points, tris) = triangulate(&outer, &[edge]);
    let base = m.vertices.len() as u32;
    for &p in &points {
        // On the wall as it was.
        let (share, t) = touched.iter().map(|t| {
            let [a, b, c] = t.map(|i| flat(&m.vertices[i as usize]));
            let whole = (b - a).perp_dot(c - a);
            ([(b - p).perp_dot(c - p) / whole, (c - p).perp_dot(a - p) / whole, (a - p).perp_dot(b - p) / whole], t)
        }).max_by(|x, y| x.0.iter().copied().fold(1.0, f32::min).total_cmp(&y.0.iter().copied().fold(1.0, f32::min))).unwrap();
        let q = t.map(|i| m.vertices[i as usize]);
        let mix = |f: fn(&SurfaceVertex) -> Vec3| f(&q[0]) * share[0] + f(&q[1]) * share[1] + f(&q[2]) * share[2];
        let uv = mix(|q| Vec2::from(q.uv).extend(0.0)).truncate();
        m.vertex(mix(SurfaceVertex::pos), mix(SurfaceVertex::n).normalize(), mix(SurfaceVertex::t).normalize(), uv, M::MagnesiumWrinkleBronze, PART);
    }
    for t in tris {
        m.tri(base + t[0], base + t[1], base + t[2]);
    }
}

/// What one sees through the bore: the turned edge of the wall and behind it the plenum, wide and dark.
fn inside(m: &mut MeshBuffer, z: f32) {
    let s = Surf::new(M::AluminumCast, PART);
    let at = frame(v(0.0, THROTTLE_Y, z), Vec3::X, Vec3::Y);
    let lip = [(v2(MOUTH_R, 0.2000), 0.0), (v2(MOUTH_R, 0.1900), 0.0006), (v2(MOUTH_R + 0.0014, 0.1880), 0.0)];
    lathe(m, s, at, &fillet(&lip, 2, false), ROUND_LARGE);
    // From the round mouth to a room between floor, roof and inner flank.
    const ROWS: [[f32; 2]; 5] = [[0.1880, 0.0], [0.1740, 0.75], [0.1560, 1.0], [0.0800, 1.0], [0.0660, 0.90]];
    let (floor, roof) = (BOTTOM + 0.0115, 0.8430);
    let room = v2(0.0470, (roof - floor) * 0.5);
    let point = |i: usize, j: usize| {
        let a = Vec2::from_angle(2.0 * PI * i as f32 / ROUND_LARGE as f32);
        // Square with wide corners.
        let k = (a.x.abs().powi(6) + a.y.abs().powi(6)).powf(-1.0 / 6.0);
        let p = (a * (MOUTH_R + 0.0014)).lerp(a * k * room + v2(0.0, (roof + floor) * 0.5 - THROTTLE_Y), ROWS[j][1]);
        v(ROWS[j][0], THROTTLE_Y + p.y, z - p.x)
    };
    let dark = s.with(M::MatteBlackCavity);
    grid(m, dark, ROUND_LARGE, ROWS.len(), true, |i, j| (point(i % ROUND_LARGE, j), v2(i as f32 * 0.005, ROWS[j][0])));
    let end: Vec<Vec3> = (0..ROUND_LARGE).map(|i| point(i, ROWS.len() - 1)).collect();
    cap(m, dark, &end, Vec3::X);
}

/// Three silver ribs, the script, three ribs, readable from the car's own side.
fn badge(m: &mut MeshBuffer, side: f32) {
    let s = Surf::new(M::PlaqueSilver, PART);
    let n = v(SLOPE * side, 1.0, 0.0).normalize();
    let up = v(-side, SLOPE, 0.0).normalize();
    let at = |x: f32, z: f32| frame(v(x * side, top(x), z), n, up);
    let mut script = TextStyle::script(0.050, 0.0016);
    let k = 0.215 / text_width("Lamborghini", &script);
    script.height *= k;
    text(m, s, at(0.1020, -0.8750), "Lamborghini", &script);
    for (from, to) in [(-0.656, -0.750), (-1.000, -1.086)] {
        for i in 0..3 {
            // The ribs step back like the pen stroke of the script.
            let x = 0.0660 + 0.0170 * i as f32;
            let lean = 0.007 * (i as f32 - 1.0);
            let c = at(x, (from + to) * 0.5 + lean);
            bevel_box(m, s, shift(c, 0.0, 0.0, 0.0004), Vec3::new(from - to, 0.0056, 0.0042), 0.0016);
        }
    }
}

fn spine(m: &mut MeshBuffer) {
    let s = Surf::new(M::CarbonTwillGloss, PART);
    let rows: Vec<Vec<Vec3>> = SPINE
        .iter()
        .map(|&[z, w, y]| {
            let b = 0.7480;
            ring_at(&[(-w, b), (w, b), (w, y - 0.0120), (w - 0.0120, y), (0.0, y + 0.0012), (-w + 0.0120, y), (-w, y - 0.0120)], z)
        })
        .collect();
    solid_rounded(m, s, &rows, Facets::new(0.0045, 0.0060).step(0.03), 0.006);
    for z in [-0.745, -0.905, -1.110] {
        let at = axis(v(-0.0040, 0.8610, z), Vec3::Y);
        washer(m, s.with(M::HardwareBlackOxide), at, 0.0040, 0.0112, 0.0016);
        torx_bolt(m, s.with(M::HardwareBlackOxide), shift(at, 0.0, 0.0, 0.0012), 0.0066);
    }
}

/// Dark hexagon with silver lettering on the tail facet of the spine.
fn plaque(m: &mut MeshBuffer) {
    let (a, b) = (SPINE[5], SPINE[6]);
    let (p, q) = (v(0.0, a[2] + 0.0008, a[0]), v(0.0, b[2] + 0.0008, b[0]));
    let up = (p - q).normalize();
    let n = up.cross(Vec3::X).normalize();
    let n = if n.y < 0.0 { -n } else { n };
    let at = frame(p.lerp(q, 0.46) + n * 0.0004, n, up);
    let s = Surf::new(M::PlaqueSilver, PART);
    let at = at * Mat4::from_scale(Vec3::new(1.12, 1.12, 1.0));
    let hexagon = rounded(&[v2(-0.030, -0.020), v2(0.0, -0.0275), v2(0.030, -0.020), v2(0.0385, 0.0060), v2(0.0290, 0.0230), v2(-0.0290, 0.0230), v2(-0.0385, 0.0060)], 0.0020, 3);
    // Not `PlaqueInk`: the phone's renderer draws ink in front of silver, and the letters were gone.
    extrude(m, s.with(M::InteriorPlastic), at, &hexagon, &[], 0.0022, 0.0006);
    // Its raised edge is as black as the plate, on all cars photographed.
    extrude(m, s.with(M::SatinBlackPlastic), shift(at, 0.0, 0.0, 0.0010), &offset(&hexagon, -0.0012), &[offset(&hexagon, -0.0021)], 0.0016, 0.0003);
    let ink = s;
    let face = shift(at, 0.0, 0.0, 0.0021);
    text(m, ink, shift(face, 0.0, 0.0110, 0.0), "V12", &TextStyle { weight: 0.24, width: 1.55, slant: 0.18, tracking: 0.10, ..TextStyle::block(0.0125, 0.0005) });
    let mut fine = TextStyle { weight: 0.19, width: 1.05, tracking: 0.12, ..TextStyle::block(0.0042, 0.0003) };
    for (y, line, wide) in [(-0.0030, "ORDINE DI ACCENSIONE", 0.0600), (-0.0118, "1 12 4 9 2 11 6 7 3 10 5 8", 0.0580)] {
        fine.height = 0.0042;
        fine.height *= wide / text_width(line, &fine);
        text(m, ink, shift(face, 0.0, y, 0.0), line, &fine);
    }
}

/// Cast throttle body on the plenum lobe, with an open bore.
fn throttle(m: &mut MeshBuffer, z: f32) {
    let s = Surf::new(M::AluminumForged, PART);
    let f = frame(v(LOBE_X, THROTTLE_Y, z), Vec3::X, Vec3::Y);
    extrude(m, s, shift(f, 0.0, 0.0, -0.004), &rect(0.0960, 0.0880, 0.0140), &[circle(Vec2::ZERO, BORE_R, ROUND_LARGE)], 0.0150, 0.0022);
    let body = [
        (v2(0.0420, 0.0100), 0.0), (v2(0.0420, 0.0150), 0.002), (v2(0.0445, 0.0190), 0.002), (v2(0.0445, 0.0390), 0.002), (v2(0.0415, 0.0430), 0.002), (v2(0.0415, 0.0520), 0.001), (v2(0.0435, 0.0540), 0.001), (v2(0.0435, 0.0580), 0.001),
        (v2(0.0400, 0.0600), 0.001), (v2(0.0400, 0.0720), 0.001), (v2(BORE_R, 0.0720), 0.0005), (v2(BORE_R, 0.0), 0.0),
    ];
    lathe(m, s, f, &fillet(&body, 3, false), ROUND_LARGE);
    for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        // Long bolt towers along the barrel.
        let t = shift(f, 0.0385 * sx, 0.0345 * sy, 0.0100);
        pin(m, s, t, 0.0088, 0.0300, 0.0020, 24);
        hex_bolt(m, s.with(M::HardwareZinc), shift(t, 0.0, 0.0, 0.0300), 0.0078, true);
    }
    // Spindle boss.
    let spindle = shift(f, 0.0, 0.0, 0.0290) * Mat4::from_rotation_y(PI * 0.5);
    pin(m, s, shift(spindle, 0.0, 0.0, 0.0380), 0.0125, 0.0160, 0.0020, 28);
    pin(m, s.with(M::SteelPolished), shift(spindle, 0.0, 0.0, 0.0535), 0.0065, 0.0030, 0.0006, 20);
    // Drive and electronics under a black cover on the tail side: round head, square foot.
    let black = s.with(M::SatinBlackPlastic);
    let g = frame(v(LOBE_X + 0.0300, THROTTLE_Y - 0.0050, z - 0.0496), -Vec3::Z, Vec3::Y);
    let mut cover: Vec<Vec2> = (0..=16).map(|i| v2(0.0, 0.0060) + Vec2::from_angle(PI * i as f32 / 16.0) * 0.0350).collect();
    cover.extend([v2(-0.0350, -0.0300), v2(-0.0270, -0.0460), v2(0.0270, -0.0460), v2(0.0350, -0.0300)]);
    extrude(m, black, shift(g, 0.0, 0.0, -0.0030), &rounded(&cover, 0.0030, 2), &[], 0.0230, 0.0024);
    extrude(m, black, shift(g, 0.0, 0.0, 0.0195), &offset(&rounded(&cover, 0.0030, 2), -0.0075), &[], 0.0030, 0.0010);
    for i in 0..9 {
        let a = PI * (0.5 + i as f32) / 9.0;
        bevel_box(m, black, shift(g, a.cos() * 0.0345, 0.0060 + a.sin() * 0.0345, 0.0100) * Mat4::from_rotation_z(a), Vec3::new(0.0044, 0.0040, 0.0190), 0.0);
    }
    for (x, y) in [(-0.0220, -0.0360), (0.0220, -0.0360), (0.0, 0.0290), (-0.0180, 0.0), (0.0180, 0.0)] {
        pin(m, black, shift(g, x, y, 0.0220), 0.0042, 0.0016, 0.0005, 12);
    }
    bevel_box(m, black, shift(g, -0.0120, -0.0520, 0.0100), Vec3::new(0.0280, 0.0160, 0.0180), 0.0020);
}

/// Rubber elbow from a throttle body round to the mouth of the duct: narrow ribs on a plain wall.
fn elbow(m: &mut MeshBuffer, z: f32, mouth: f32) {
    let s = Surf::new(M::HoseRubber, PART);
    let steel = s.with(M::SteelPolished);
    let towards = (mouth - z).signum();
    let start = v(LOBE_X + 0.0610, THROTTLE_Y, z);
    let path = bend(&[start, v(DUCT_X, THROTTLE_Y + 0.0120, z), v(DUCT_X, DUCT_Y, mouth + 0.0160 * towards)], 0.0560, 14);
    let total: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    // Ribs a few millimetres wide, plain cuffs at the ends.
    const PITCH: f32 = 0.0270;
    const ROWS: usize = 11;
    let n = (total / PITCH * ROWS as f32).round() as usize;
    let line = even(&path, n);
    // As a grid, whose normals follow the ribs; those of a scaled sweep do not.
    const ROUND: usize = 40;
    grid(m, s, ROUND, n + 1, true, |i, j| {
        let d = (line[(j + 1).min(n)] - line[j.max(1) - 1]).normalize();
        let x = Vec3::Y.cross(d).normalize();
        let along = total * j as f32 / n as f32;
        let rib = along.min(total - along) > 0.0220 && j % ROWS == 0;
        let a = Vec2::from_angle(2.0 * PI * i as f32 / ROUND as f32) * if rib { ELBOW_R + 0.0017 } else { ELBOW_R };
        (line[j] + x * a.x + d.cross(x) * a.y, v2(along, ELBOW_R * 2.0 * PI * i as f32 / ROUND as f32))
    });
    let end = line[n];
    for (p, d, turn) in [(start, Vec3::X, 0.9f32), (end, -Vec3::Z * towards, 2.2)] {
        hose_clamp(m, steel, axis(p + d * 0.0045, d) * Mat4::from_rotation_z(turn), ELBOW_R + 0.0006, 0.0110);
    }
}

/// Twelve intake runners from the plenum floors down into the vee.
fn runners(m: &mut MeshBuffer) {
    let s = Surf::new(M::MagnesiumWrinkleBronze, PART);
    let xf = [Mat4::IDENTITY, mirror_x()];
    for cyl in 0..12 {
        let z = cylinder_z(cyl);
        let mut c = MeshBuffer::default();
        // The port stands beside the crank's middle, the plenum beside its own.
        let mid = if cyl < 6 { MID_X } else { -MID_X };
        let path = spline(&[v(0.0780 + mid, BOTTOM + 0.004, z), v(0.0700 + mid * 0.9, 0.7300, z), v(0.0520 + mid * 0.5, 0.6860, z), v(0.0400 + mid * 0.1, 0.6400, z), v(0.0440, 0.6030, z), v(0.0560, 0.5830, z)], 8);
        sweep_scaled(&mut c, s, &path, &circle(Vec2::ZERO, 0.0200, ROUND_PIPE), Vec3::Z, |t| Vec2::splat(1.12 - 0.18 * t));
        ring(&mut c, s, axis(v(0.0525 + mid * 0.5, 0.6880, z), v(-0.37 - mid * 4.0, -0.93, 0.0)), 0.0190, 0.0265, 0.0080, 0.0015, ROUND_PIPE);
        // Injector and its lead.
        let q = v(0.0190, 0.6260, z);
        let d = v(-0.62, 0.78, 0.0).normalize();
        pin(&mut c, s.with(M::SteelPolished), axis(q, d), 0.0062, 0.0160, 0.0010, 18);
        m.append(&c, xf[cyl / 6]);
    }
    // Two fuel rails joined at the tail.
    let rail = [v(0.0100, 0.6420, -0.635), v(0.0100, 0.6420, -1.272), v(-0.0100, 0.6420, -1.272), v(-0.0100, 0.6420, -0.635)];
    tube(m, s.with(M::AluminumMachined), &bend(&rail, 0.0090, 6), 0.0070, 20);
}

/// What stands in the recess between the throttle bodies: on the left two cast pipes over a vacuum
/// capsule, on the right a square cast boss with the valve block on its end.
fn vacuum_units(out: &mut MeshBuffer) {
    let mut left = MeshBuffer::default();
    let m = &mut left;
    let s = Surf::new(M::SatinBlackPlastic, PART);
    let cast = s.with(M::MagnesiumWrinkleBronze);
    let rubber = s.with(M::HoseRubber);
    let at = frame(v(0.1930, 0.7440, -0.9180), v(0.98, 0.10, -0.10), Vec3::Y);
    let can = [
        (v2(0.0, -0.004), 0.0), (v2(0.0130, -0.004), 0.001), (v2(0.0130, 0.0180), 0.002), (v2(0.0240, 0.0230), 0.002), (v2(0.0255, 0.0260), 0.001), (v2(0.0255, 0.0300), 0.001), (v2(0.0235, 0.0330), 0.002), (v2(0.0170, 0.0410), 0.004),
        (v2(0.0060, 0.0430), 0.001), (v2(0.0050, 0.0540), 0.001), (v2(0.0, 0.0540), 0.0),
    ];
    lathe(m, s, at, &fillet(&can, 3, false), ROUND_PIPE);
    ring(m, s.with(M::HardwareZinc), shift(at, 0.0, 0.0, 0.0262), 0.0240, 0.0264, 0.0036, 0.0006, ROUND_PIPE);
    for (z, tip) in [(-0.8760, M::PlaqueSilver), (-0.9620, M::AnodizedGold)] {
        pin(m, cast, axis(v(0.1840, 0.7600, z), Vec3::X), 0.0095, 0.0480, 0.0015, 24);
        pin(m, s.with(tip), axis(v(0.2318, 0.7600, z), Vec3::X), 0.0060, 0.0110, 0.0012, 18);
    }
    let nib = at.transform_point3(Vec3::Z * 0.0500);
    tube(m, rubber, &spline(&[nib, nib + v(0.0180, 0.0040, -0.0060), v(0.2740, 0.7600, -0.9500), v(0.2600, 0.7640, -0.9630), v(0.2410, 0.7600, -0.9620)], 6), 0.0045, 12);

    out.append(&left, Mat4::from_translation(v(MID_X - 0.0200, 0.0500, 0.0750)));
    let mut right = MeshBuffer::default();
    let m = &mut right;
    bevel_box(m, cast, Mat4::from_translation(v(-0.2050, 0.7540, -0.9200)), Vec3::new(0.0480, 0.0340, 0.0720), 0.0040);
    let block = Mat4::from_translation(v(-0.2390, 0.7500, -0.9200));
    bevel_box(m, s, block, Vec3::new(0.0220, 0.0420, 0.0820), 0.0030);
    for i in 0..4 {
        bevel_box(m, s, block * Mat4::from_translation(v(0.0, 0.0220, -0.0290 + 0.0190 * i as f32)), Vec3::new(0.0190, 0.0080, 0.0070), 0.0010);
    }
    pin(m, s, axis(v(-0.2640, 0.7100, -0.9040), Vec3::Y), 0.0165, 0.0560, 0.0030, 24);
    let lead = [v(-0.2640, 0.7640, -0.9040), v(-0.2660, 0.7820, -0.9080), v(-0.2740, 0.7880, -0.9240), v(-0.2820, 0.7700, -0.9420), v(-0.2860, 0.7300, -0.9500), v(-0.2870, 0.6600, -0.9510), v(-0.2885, 0.5880, -0.9520)];
    tube(m, rubber, &spline(&lead, 6), 0.0050, 12);
    // Down onto the right cam cover.
    super::ancillaries::stub(m, s.with(M::HardwareZinc), lead[6], -Vec3::Y, 0.0050, 0.0300);
    ring(m, s.with(M::AnodizedRed), axis(v(-0.2662, 0.7820, -0.9080), v(-0.30, 0.75, -0.60).normalize()), 0.0046, 0.0060, 0.0050, 0.0004, 16);
    out.append(&right, Mat4::from_translation(v(MID_X + 0.0200, 0.0500, 0.0750)));
}
