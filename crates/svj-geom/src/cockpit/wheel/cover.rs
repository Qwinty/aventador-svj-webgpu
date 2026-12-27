//! Cover of the airbag with the crest, and the trim that closes the hub behind it.
//!
//! All numbers were solved from six photographs together (wheel frame, metres): the cover stands 50 mm
//! deep, a domed field in front and broad flanks that run back to a seam behind the plane of the rim.
use super::super::cut::traced;
use super::super::glyph::glyph;
use super::super::kit::*;
use crate::hardware::*;
use crate::wheels::crest;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

/// Height of the crest and of its middle over the hub.
const CREST_H: f32 = 0.0395;
const CREST: f32 = 0.0025;
/// Floor of the dish the crest lies in.
const DISH: f32 = 0.0229;
/// Added to `uv.x` of the cover's skin: `MOULDED` in bsdf_materials.wgsl.
const MOULDED: f32 = 20.0;
/// Half width of the polished strip along a fold.
const FOLD: f32 = 0.0032;
/// Points on every straight run of the outlines.
const PER: usize = 8;

/// Corner of the cover on the driver's right, from the tip at the foot round to the top. The three
/// outlines have the same corners, so that every edge between two faces runs from corner to corner.
struct Edge {
    /// Where the field ends and the bevel to its edge begins, and how far the edge lies under the dome.
    inner: Vec2,
    drop: f32,
    /// Edge of the field.
    field: Vec2,
    /// Seam behind, with its distance from the plane of the rim.
    seam: Vec2,
    depth: f32,
    round: f32,
}

const fn edge(inner: [f32; 2], drop: f32, field: [f32; 2], seam: [f32; 2], depth: f32, round: f32) -> Edge {
    Edge { inner: Vec2::new(inner[0], inner[1]), drop, field: Vec2::new(field[0], field[1]), seam: Vec2::new(seam[0], seam[1]), depth, round }
}

const EDGES: [Edge; 8] = [
    edge([0.0, -0.0950], 0.0002, [0.0, -0.0985], [0.0, -0.1150], -0.0210, 0.006),
    edge([0.0395, -0.0680], 0.0006, [0.0435, -0.0705], [0.0530, -0.0970], -0.0330, 0.005),
    edge([0.0452, -0.0600], 0.0012, [0.0495, -0.0615], [0.0762, -0.0690], -0.0350, 0.005),
    edge([0.0505, -0.0185], 0.0028, [0.0625, -0.0190], [0.0915, -0.0240], -0.0350, 0.030),
    edge([0.0525, 0.0140], 0.0032, [0.0672, 0.0155], [0.0895, 0.0233], -0.0335, 0.005),
    edge([0.0508, 0.0298], 0.0008, [0.0540, 0.0322], [0.0620, 0.0545], -0.0330, 0.005),
    edge([0.0290, 0.0360], 0.0002, [0.0300, 0.0392], [0.0305, 0.0617], -0.0325, 0.016),
    edge([0.0, 0.0395], 0.0001, [0.0, 0.0425], [0.0, 0.0636], -0.0325, 0.016),
];

/// Whole outline through one point of every edge, with a height for each.
fn outline(point: impl Fn(&Edge) -> (Vec2, f32)) -> Vec<Vec3> {
    let last = EDGES.len() - 1;
    let all: Vec<(Vec3, f32)> = (0..=last).map(|i| (i, 1.0)).chain((1..last).rev().map(|i| (i, -1.0))).map(|(i, side)| { let (p, z) = point(&EDGES[i]); (v(p.x * side, p.y, z), EDGES[i].round) }).collect();
    let counts = vec![PER; all.len()];
    round_row(&all, true, &counts)
}

/// The field without its bevelled edge: domed, falling away towards the tip.
fn dome(p: Vec2) -> f32 {
    0.0243 - 0.45 * p.x * p.x - 1.30 * p.y.max(0.0).powi(2) + 20.0 * (p.y + 0.020).min(0.0).powi(3)
}

/// Distance from the crest's outline, near enough: an arched top, two bowed sides down to the tip.
fn from_crest(p: Vec2) -> f32 {
    let q = v2(p.x.abs(), p.y - CREST);
    let side = if q.y < 0.0085 { (q - v2(0.0168 - 0.0316, 0.0085)).length() - 0.0316 } else { q.x - 0.0168 };
    side.max((q - v2(0.0, -0.0230)).length() - 0.0428)
}

fn field(p: Vec2) -> f32 {
    let t = (1.0 - (from_crest(p) - 0.0010) / 0.0046).clamp(0.0, 1.0);
    // Below the crest two planes meet in a hardly visible ridge.
    let ridge = 0.0005 * (1.0 - (p.y + 0.052).abs() / 0.030).max(0.0) * (1.0 - p.x.abs() / 0.016).max(0.0);
    mix(dome(p) + ridge, DISH, t * t * (3.0 - 2.0 * t))
}

pub fn build(m: &mut MeshBuffer, f: Mat4) {
    let inner: Vec<Vec2> = outline(|e| (e.inner, 0.0)).iter().map(|p| p.truncate()).collect();
    let rim = outline(|e| (e.field, dome(e.field) - e.drop));
    let seam = outline(|e| (e.seam, e.depth));
    let n = rim.len();
    let put = |r: Vec<Vec3>| -> Vec<Vec3> { r.into_iter().map(|p| f.transform_point3(p)).collect() };
    let ring = |g: &dyn Fn(usize) -> Vec3| put((0..n).map(g).collect());
    // Point of the field on the way from the crest's middle to `inner`, `d` outside the crest.
    let middle = v2(0.0, CREST);
    let beside = |i: usize, d: f32| {
        let (mut a, mut b) = (0.0f32, 1.0f32);
        for _ in 0..24 {
            let t = (a + b) * 0.5;
            if from_crest(middle.lerp(inner[i], t)) < d { a = t } else { b = t }
        }
        middle.lerp(inner[i], a)
    };
    let on = |p: Vec2| p.extend(field(p));
    // A flank: from the edge of the field back to the seam, hardly bowed.
    let flank = |i: usize, t: f32| {
        let (a, b) = (rim[i], seam[i]);
        let d = b - a;
        let out = d.truncate().normalize_or_zero();
        let up = (out * -d.z).extend(d.truncate().length()).normalize_or_zero();
        a.lerp(b, t) + up * 0.0018 * (4.0 * t * (1.0 - t)).powf(0.8)
    };
    // The edge between bevel and flank is a bend from 2.6 mm inside it to 2.6 mm behind it.
    let start = |i: usize| (1.0 - 0.0026 / on(inner[i]).distance(rim[i])).max(0.35);
    let bend = |i: usize, t: f32| {
        let (a, c) = (on(inner[i]).lerp(rim[i], start(i)), flank(i, 0.045));
        let corner = rim[i];
        a.lerp(corner, t).lerp(corner.lerp(c, t), t)
    };
    let sunk = |i: usize, k: f32, z: f32| { let q = seam[i]; (q.truncate() * k).extend(q.z + z) };
    let mut rings = vec![ring(&|i| sunk(i, 0.930, 0.0010)), ring(&|i| sunk(i, 0.975, 0.0004)), ring(&|i| sunk(i, 0.990, 0.0002)), ring(&|i| sunk(i, 0.998, 0.0010))];
    rings.extend([0.965, 0.90, 0.80, 0.68, 0.56, 0.44, 0.32, 0.20, 0.12, 0.07].map(|t| ring(&|i| flank(i, t))));
    rings.extend([1.0, 0.82, 0.64, 0.46, 0.28, 0.0].map(|t| ring(&|i| bend(i, t))));
    rings.extend([0.70, 0.35, 0.08].map(|t| ring(&|i| on(inner[i]).lerp(rim[i], t * start(i)))));
    rings.extend([0.985, 0.94, 0.86, 0.72, 0.58, 0.44, 0.30, 0.18, 0.08].map(|t| ring(&|i| on(beside(i, 0.0056).lerp(inner[i], t)))));
    rings.extend([0.0056, 0.0049, 0.0042, 0.0035, 0.0028, 0.0021, 0.0014, 0.0006, -0.0010].map(|d| ring(&|i| on(beside(i, d)))));
    rings.push(ring(&|_| middle.extend(DISH)));
    let leather = surf(M::LeatherBlack);
    let first = m.vertices.len();
    loops(m, leather, &rings, Facing::Away(f.transform_point3(v(0.0, 0.0, -0.010))));
    weld_normals(m, first, 38.0);
    flat_grain(m, first, f);

    crest(m, surf(M::BadgeGold), shift(f, 0.0, CREST, DISH - 0.0003), CREST_H);
    let at = |y: f32, lean: f32| shift(f, 0.0, y, field(v2(0.0, y)) - 0.0003) * Mat4::from_rotation_x(lean);
    text(m, leather, shift(at(-0.0798, 0.21), 0.0, 0.0, 0.0002), "AIRBAG", &TextStyle { tracking: 0.25, ..TextStyle::block(0.0036, 0.0005) });
    glyph(m, shift(at(-0.0687, 0.14), 0.0, 0.0, 0.0002), "horns", 0.0056, M::LeatherBlack);
    // The shader knows the moulded skin by this step in u; hides have none. v says how near a fold is, where hands have
    // polished the skin: the edge of the field, and the edges that run from its corners back to the seam.
    let back = f.inverse();
    let to_segment = |p: Vec3, a: Vec3, b: Vec3| { let d = b - a; p.distance(a + d * ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)) };
    let mut folds: Vec<(Vec3, Vec3)> = (0..n).map(|i| (rim[i], rim[(i + 1) % n])).collect();
    for e in &EDGES[1..5] {
        folds.extend([1.0f32, -1.0].map(|k| (v(e.field.x * k, e.field.y, dome(e.field) - e.drop), v(e.seam.x * k, e.seam.y, e.depth))));
    }
    for q in m.vertices[first..].iter_mut().filter(|q| q.material() == M::LeatherBlack as u32) {
        let p = back.transform_point3(q.pos());
        let near = folds.iter().map(|&(a, b)| to_segment(p, a, b)).fold(f32::MAX, f32::min);
        q.uv = [q.uv[0] + MOULDED, (-(near / FOLD).powi(2)).exp()];
    }

    // Glossy frame in the depth of the seam, all round.
    let behind = |k: f32, z: f32| ring(&|i| (seam[i].truncate() * k).extend(z));
    let first = m.vertices.len();
    loops(m, surf(M::SwitchGloss), &[behind(0.0, -0.0300), behind(0.930, -0.0300), behind(0.972, -0.0345), behind(0.986, -0.0365), behind(0.976, -0.0430), behind(0.940, -0.0478), behind(0.0, -0.0478)], Facing::Away(f.transform_point3(v(0.0, 0.0, -0.041))));
    weld_normals(m, first, 30.0);
    trim(m, f);
}

/// Leather trim behind the upper half of the cover, back to the column.
fn trim(m: &mut MeshBuffer, f: Mat4) {
    const SILL: f32 = 0.0132;
    let half = [(v2(0.0878, SILL), 0.002), (EDGES[4].seam, 0.006), (EDGES[5].seam, 0.008), (EDGES[6].seam, 0.016)];
    let mut corners = half.to_vec();
    corners.push((EDGES[7].seam, 0.016));
    corners.extend(half.iter().rev().map(|&(q, r)| (v2(-q.x, q.y), r)));
    // The lower edge arches over the shaft.
    corners.extend([(v2(-0.0320, SILL), 0.003), (v2(-0.0175, 0.0202), 0.003), (v2(0.0175, 0.0202), 0.003), (v2(0.0320, SILL), 0.003)]);
    let line = traced(&corners, 6);
    // The far end is narrower and lower.
    let ring = |k: f32, z: f32, inset: f32| -> Vec<Vec3> {
        let (c, middle) = (v2(0.0, SILL), v2(0.0, 0.0330));
        line.iter().map(|p| { let q = c + (*p - c) * v2(mix(1.0, 0.930, k), mix(1.0, 0.880, k)); f.transform_point3(q.lerp(middle, inset).extend(z)) }).collect()
    };
    let rows = [(0.0, -0.0360, 1.0), (0.0, -0.0360, 0.10), (0.0, -0.0341, 0.030), (0.0, -0.0338, 0.010), (0.0, -0.0345, 0.0), (0.3, -0.0520, 0.0), (0.65, -0.0700, 0.0), (0.96, -0.0860, 0.0), (1.0, -0.0880, 0.012), (1.0, -0.0888, 0.040), (1.0, -0.0888, 1.0)];
    let rings: Vec<Vec<Vec3>> = rows.iter().map(|&(k, z, inset)| ring(k, z, inset)).collect();
    let first = m.vertices.len();
    loops(m, surf(M::LeatherBlack), &rings, Facing::Away(f.transform_point3(v(0.0, 0.032, -0.060))));
    weld_normals(m, first, 34.0);
    flat_grain(m, first, f);
}
