//! Carbon scoops on the shoulder: the blister behind the quarter glass, and the rim and duct of the
//! intake on the haunch. The shell brings their large surfaces, this file the rolled lips and what
//! lies behind them.
use super::super::sheet::{sheet, Sheet};
use super::super::solid::{area_normal, inset, polygon, quad};
use super::facing;
use super::kit::{spread, Anchors, Field};
use crate::engine_bay::loft::Facets;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::Vec3;
use svj_core::{MaterialId as M, PartId as P};

const PART: P = P::ShellStatic;

/// From the mouth of the channel under the buttress to its closed end.
pub const CHANNEL: Vec3 = Vec3::new(-0.030, -0.050, -0.150);

fn between(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t)
}

/// Scoop between the quarter glass and the buttress: a flat top and a flat side that meet in one
/// crease, behind a lip of even width. The side stands on the edge of the haunch. Corners from two
/// close views of the real part.
pub fn quarter(m: &mut MeshBuffer, cage: &Anchors) {
    const BAND: f32 = 0.0085;
    let [glass, foot, low, back, roof] = ["qgT", "B1", "B2", "sX", "bD"].map(|n| cage.at(n));
    let normal = |a: Vec3, b: Vec3, c: Vec3| {
        let n = (b - a).cross(c - a).normalize();
        n * n.x.signum()
    };
    // Lip from the roof over the knee and the corner down to the haunch.
    let start = between(glass, roof, 0.24) + Vec3::new(0.0024, -0.0024, 0.0);
    let knee = Vec3::new(0.6560, 1.0380, -0.5450);
    let corner = Vec3::new(0.7350, 0.9390, -0.6200);
    let end = between(foot, low, 0.10) + Vec3::new(0.0010, 0.0016, 0.0);
    let tail = between(low, back, 0.05) + Vec3::new(0.0016, 0.0010, 0.0);
    let (top, side) = (normal(knee, corner, tail), normal(end, corner, tail));
    // The skin covers all of the shell's sheet under it, up to the roof and to the buttress, and runs
    // on into the channel there.
    let over = |p: Vec3| p + top * 0.0016;
    let ridge = (top + side).normalize();
    // (corner of the lip, where its row leaves the light, how far it runs into the dark, direction
    // square to both faces, drop of the lip)
    let rows = [
        (start, over(between(glass, roof, 0.93)) - Vec3::Y * 0.0026, 0.02, top, 0.0012),
        (knee, over(between(roof, back, 0.12)), 0.20, top, 0.0050),
        (between(knee, corner, 0.45), over(between(roof, back, 0.80)), 1.0, top, 0.0050),
        (corner, tail, 1.0, ridge, 0.0055),
        (end, low + Vec3::new(0.0014, 0.0004, -0.001), 1.0, side, 0.0022),
    ];
    let lip = rows.map(|r| r.0);
    let last = rows.len() - 1;
    let grid: Vec<Vec<Vec3>> = (0..=last)
        .map(|i| {
            let (p, far, deep, out, drop) = rows[i];
            let into = (far - p).normalize();
            let slant = |j: usize| into.cross((lip[j] - p).normalize()).length();
            let sine = if i == 0 { slant(1) } else if i == last { slant(i - 1) } else { 0.5 * (slant(i - 1) + slant(i + 1)) };
            let edge = p - out * drop;
            [edge + into * 0.020 - out * drop * 0.6, edge, p + into * (BAND / sine.max(0.45)), far, far + CHANNEL * 0.42 * deep + out * 0.0060 * deep].to_vec()
        })
        .collect();
    let mut scoop = Sheet::new(Surf::new(M::CarbonTwillGloss, PART), &grid, Facets { ru: 0.0016, rv: 0.0030, step: 0.022 }, 0.0016, top);
    // One piece of cloth folded over the crease.
    let fold = (tail - corner).normalize();
    for v in &mut scoop.mesh.vertices {
        let (p, n) = (v.pos() - corner, v.n());
        let face = if p.dot(top.cross(fold)).abs() > p.dot(side.cross(fold)).abs() { top } else { side };
        v.uv = [p.dot(fold) + face.dot(p).min(0.0), p.dot(face.cross(fold))];
        v.tangent = svj_core::vertex::oct_encode((fold - n * n.dot(fold)).normalize_or(n.any_orthonormal_vector()));
    }
    scoop.add(m);
}

/// Haunch intake: rolled rim round the opening and a black duct behind the carbon floor. `lid` is the
/// field of the scoop itself, which moves, so its lip belongs to that part.
pub fn haunch(m: &mut MeshBuffer, cage: &Anchors, top: &Field, lid: &Field) {
    // Outer and inner side of the floor.
    let (tip, outer, tail) = (cage.at("bR1"), cage.at("sfB"), cage.at("sf2"));
    let carbon = Surf::new(M::CarbonTwillGloss, PART);
    let line = spread(&[tip, outer], 12);
    let across = (outer - tip).cross(Vec3::Y).normalize();
    let across = across * across.dot(cage.at("sf1") - outer).signum();
    let rows: Vec<Vec<Vec3>> = line[1..12]
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (w, k) = (0.014 * ((i as f32 + 1.0) / 4.0).min(1.0), ((10.5 - i as f32) / 2.5).min(1.0));
            let on = |d: f32, h: f32| { let c = top.on(*p + across * d); c.p + c.n * h };
            [on(0.0012, 0.0010), on(0.0026, 0.0046 * k), on(0.0030 + w * 0.55, 0.0056 * k), on(0.0030 + w, 0.0006)].to_vec()
        })
        .collect();
    sheet(m, carbon, &rows, Facets { ru: 0.0016, rv: 0.004, step: 0.030 }, 0.0010, Vec3::Y);

    // Duct: from the rear edge of the floor and the underside of the lid down into the dark.
    let sill = cage.at("sf1");
    let (inner, crown) = (cage.at("scT"), cage.at("scK"));
    // Close under the lid, which only ever lifts away, and hidden behind its lip.
    let centre = between(cage.at("dkA"), cage.at("dkB"), 0.5);
    let under = |t: f32, back: f32, down: f32| {
        let p = between(inner, crown, t);
        let c = lid.on(p + (centre - p).normalize() * back);
        c.p - c.n * down
    };
    let ring = facing(vec![sill + Vec3::new(0.002, -0.008, -0.002), tail + Vec3::new(-0.004, -0.006, 0.004), under(0.950, 0.017, 0.0070), under(0.09, 0.014, 0.0045), cage.at("sfT").lerp(sill, 0.12) + Vec3::new(0.004, -0.008, -0.004)], Vec3::new(0.2, 0.4, 1.0));
    // Outboard of the seal under the engine cover.
    let away = Vec3::new(0.006, -0.045, -0.115);
    let deep: Vec<Vec3> = inset(&ring, 0.010).iter().map(|p| *p + away).collect();
    let mid: Vec<Vec3> = ring.iter().zip(&deep).map(|(a, b)| a.lerp(*b, 0.35)).collect();
    for (a, b, mat) in [(&ring, &mid, M::SatinBlackPlastic), (&mid, &deep, M::MatteBlackCavity)] {
        for i in 0..a.len() {
            let j = (i + 1) % a.len();
            quad(m, [a[j], a[i], b[i], b[j]], mat, PART);
        }
    }
    // Cheek between the end of the floor and the side of the lid.
    let front = between(outer, tail, 0.28) - Vec3::Y * 0.003;
    let cheek = [front, tail + Vec3::new(-0.004, -0.006, 0.004), under(0.950, 0.017, 0.0070), between(front, under(0.965, 0.014, 0.0045), 0.88)];
    polygon(m, &facing(cheek.to_vec(), -Vec3::X), M::SatinBlackPlastic, PART);
    polygon(m, &facing(cheek.map(|p| p + Vec3::new(0.0012, 0.0, -0.0006)).to_vec(), Vec3::X), M::SatinBlackPlastic, PART);
    debug_assert!(area_normal(&ring).z > 0.0);
    polygon(m, &deep, M::MatteBlackCavity, PART);
}

/// Rolled lip on the front edges of the moving scoop.
pub fn lid_lip(m: &mut MeshBuffer, cage: &Anchors, lid: &Field, part: P) {
    let [inner, crown, outer] = ["scT", "scK", "bR2"].map(|n| cage.at(n));
    // Clear of the engine cover, which swings past the inner corner.
    let path = [spread(&[between(inner, crown, 0.08), crown], 10), spread(&[crown, outer], 5)[1..].to_vec()].concat();
    let k = path.len() - 1;
    let centre = between(cage.at("dkA"), cage.at("dkB"), 0.5);
    let rows: Vec<Vec<Vec3>> = (0..=k)
        .map(|i| {
            let d = (path[(i + 1).min(k)] - path[i.saturating_sub(1)]).normalize();
            let c = lid.on(path[i] + (centre - path[i]).normalize() * 0.0075);
            // Into the lid, square to its edge.
            let inward = c.n.cross(d).normalize();
            let inward = inward * inward.dot(centre - path[i]).signum();
            let taper = (i.min(k - i) as f32 / 2.0).clamp(0.35, 1.0);
            let e = c.p - inward * 0.0062;
            [(0.0068, -0.0085 * taper), (-0.0004, -0.0070 * taper), (-0.0018, -0.0002), (0.0010, 0.0022), (0.0076, 0.0024), (0.0098, 0.0004)].map(|(u, h)| e + inward * u + c.n * h).to_vec()
        })
        .collect();
    sheet(m, Surf::new(M::CarbonTwillGloss, part), &rows, Facets { ru: 0.0016, rv: 0.005, step: 0.030 }, 0.0008, Vec3::new(0.0, 1.0, 0.5));
}
