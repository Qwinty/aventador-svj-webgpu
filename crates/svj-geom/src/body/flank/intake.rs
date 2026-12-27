//! Behind the side openings: honeycomb and radiator in the main intake, the meshed outlet ahead of
//! the rear wheel, the channel under the flying buttress.
use super::super::solid::{area_normal, inset, polygon, prism, quad, Honeycomb, Plane};
use super::facing;
use super::kit::{Anchors, Field};
use crate::engine_bay::loft::{panel, solid_rounded, Facets};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::{MaterialId as M, PartId as P};

const PART: P = P::ShellStatic;
/// Mesh to radiator face, and radiator face to the closed back.
const TO_CORE: f32 = 0.032;
/// How far the mesh lies behind the edge of the duct.
const RECESS: f32 = 0.012;
const TO_BACK: f32 = 0.030;
/// Radiator: distance between its bright upright fins, and between the tubes behind them.
const FIN: f32 = 0.0052;
const TUBE: f32 = 0.0150;

pub fn build(m: &mut MeshBuffer, cage: &Anchors, side: &Field) {
    main(m, cage);
    outlet(m, cage, side);
    channel(m, cage);
}

fn main(m: &mut MeshBuffer, cage: &Anchors) {
    let ring = facing(cage.all("n1 n2 n3 n3b n4 n5 n6"), Vec3::new(1.0, 0.0, 1.0));
    let n = area_normal(&ring);
    let centre = ring.iter().sum::<Vec3>() / ring.len() as f32;
    let flat = Plane::new(centre, Vec3::NEG_Z + Vec3::X, n);
    // The opening is not flat, so the mesh starts behind its deepest corner, wider than the opening.
    let deepest = ring.iter().map(|p| (*p - centre).dot(n)).fold(0.0, f32::min) - RECESS;
    let on = |p: &Vec3, d: f32| {
        let q = flat.uv(*p);
        flat.at(q.x, q.y, d)
    };
    let wide = inset(&ring.iter().map(|p| on(p, 0.0)).collect::<Vec<_>>(), -0.010);
    let layer = |d: f32| wide.iter().map(|p| *p + n * d).collect::<Vec<_>>();
    let walls = |m: &mut MeshBuffer, a: &[Vec3], b: &[Vec3], mat: M| {
        for i in 0..a.len() {
            let j = (i + 1) % a.len();
            quad(m, [a[j], a[i], b[i], b[j]], mat, PART);
        }
    };
    let rim: Vec<Vec3> = inset(&ring, -0.004).iter().map(|p| *p - n * 0.003).collect();
    walls(m, &rim, &layer(deepest), M::SatinBlackPlastic);
    let plane = flat.shifted(deepest);
    Honeycomb { pitch: 0.0245, bar: 0.0042, depth: 0.006 }.build(m, plane, &layer(deepest), M::MeshGrille, PART);
    let back = deepest - TO_CORE - TO_BACK;
    // Narrower at the back: the box leans down and outwards, and the rocker's skin is close there.
    let end = inset(&layer(back), 0.034);
    walls(m, &layer(deepest), &end, M::MatteBlackCavity);
    polygon(m, &end, M::MatteBlackCavity, PART);

    // Radiator: core towards the cabin and the top, tanks along the outer edge and the foot.
    let uv: Vec<Vec2> = wide.iter().map(|p| flat.uv(*p)).collect();
    let (lo, hi) = uv.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let size = hi - lo;
    // u grows from the cabin outwards.
    let (u0, u1) = (lo.x + 0.012, lo.x + size.x * 0.70);
    let (v0, v1) = (lo.y + size.y * 0.21, hi.y - 0.012);
    let face = deepest - TO_CORE;
    let inside = |u: f32, v: f32| {
        let q = Vec2::new(u, v);
        (0..uv.len()).all(|i| (uv[(i + 1) % uv.len()] - uv[i]).perp_dot(q - uv[i]) > 0.004 * (uv[(i + 1) % uv.len()] - uv[i]).length())
    };
    // Longest run of a line inside the opening.
    let run = |at: &dyn Fn(f32) -> (f32, f32), a: f32, b: f32| -> Option<(f32, f32)> {
        let hits: Vec<f32> = (0..=80).map(|i| a + (b - a) * i as f32 / 80.0).filter(|&t| { let (u, v) = at(t); inside(u, v) }).collect();
        (hits.len() > 2).then(|| (hits[0], hits[hits.len() - 1]))
    };
    let bar = |m: &mut MeshBuffer, a: (f32, f32), b: (f32, f32), half: f32, d: f32, depth: f32, mat: M| {
        let (a, b) = (flat.at(a.0, a.1, d), flat.at(b.0, b.1, d));
        let w = n.cross(b - a).normalize() * half;
        prism(m, &[a - w, b - w, b + w, a + w], depth, half * 0.35, mat, PART);
    };
    let mut u = u0;
    while u < u1 {
        if let Some((a, b)) = run(&|t| (u, t), v0, v1) {
            bar(m, (u, a), (u, b), 0.0014, face, 0.016, M::SteelDark);
        }
        u += FIN;
    }
    let mut v = v0;
    while v < v1 {
        if let Some((a, b)) = run(&|t| (t, v), u0, u1) {
            bar(m, (a, v), (b, v), 0.0014, face - 0.0040, 0.012, M::HardwareBlackOxide);
        }
        v += TUBE;
    }
    let tank = Facets { ru: 0.004, rv: 0.003, step: 0.06 };
    let s = Surf::new(M::SteelDark, PART);
    let mut tanks = |a: Vec2, b: Vec2, w: f32| {
        let d = (b - a).normalize();
        let e = d.perp() * w;
        let sec = |q: Vec2| [(-e, 0.004), (e, 0.004), (e, -0.026), (-e, -0.026)].map(|(o, h)| flat.at(q.x + o.x, q.y + o.y, face + h)).to_vec();
        solid_rounded(m, s, &[sec(a), sec(b)], tank, 0.003);
        let bolts = ((b - a).length() / 0.07) as usize;
        for i in 0..=bolts {
            let q = a.lerp(b, (i as f32 + 0.5) / (bolts as f32 + 1.0));
            hex_bolt(m, s.with(M::HardwareBlackOxide), axis(flat.at(q.x, q.y, face + 0.0038), n), 0.0070, true);
        }
    };
    if let Some((a, b)) = run(&|t| (u1 + 0.009, t), v0 - 0.012, v1) {
        tanks(Vec2::new(u1 + 0.009, a), Vec2::new(u1 + 0.009, b), 0.009);
    }
    if let Some((a, b)) = run(&|t| (t, v0 - 0.010), u0, u1 + 0.018) {
        tanks(Vec2::new(a, v0 - 0.010), Vec2::new(b, v0 - 0.010), 0.010);
    }
}

/// Honeycomb of the outlet, cell size from a photograph (`wheel_brake_p_is7qzLuFM_0016`: 0.13 of the rib's length). Its
/// walls stand on the dark backing, so that one looks down into every cell.
const GRID: Honeycomb = Honeycomb { pitch: 0.0170, bar: 0.0028, depth: 0.0050 };
/// Below the lowest line of the gloss panel, under which the cells run on.
const GRID_TOP: f32 = 0.0054;

/// Air outlet ahead of the rear wheel: a wedge of honeycomb beside the rocker, a gloss panel from
/// there to the arch, and a gloss rib that splits both at the corner.
fn outlet(m: &mut MeshBuffer, cage: &Anchors, side: &Field) {
    let flat = |name: &str| cage.at(name).with_x(0.0);
    let [top, tip, foot] = ["q4", "q5", "q6"].map(flat);
    let arch = ["ikR", "ar1", "ar2", "ar3"].map(flat);
    // Where the mesh gives way to the panel, on the top edge, the rib and the foot.
    let split = [top.lerp(arch[0], 0.42), tip.lerp(arch[2], 0.62), foot.lerp(arch[3], 0.45)];
    let mut raw = MeshBuffer::default();
    for zone in [[top, tip, split[1], split[0]], [tip, foot, split[2], split[1]]] {
        // Dark backing, cut fine enough to follow the car.
        let (down, over) = (10, 5);
        let held = inset(&zone, 0.0020);
        let at = |i: usize, j: usize| {
            let (u, v) = (j as f32 / over as f32, i as f32 / down as f32);
            held[0].lerp(held[1], v).lerp(held[3].lerp(held[2], v), u) + Vec3::X * 0.0006
        };
        for i in 0..down {
            for j in 0..over {
                quad(&mut raw, [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], M::MatteBlackCavity, PART);
            }
        }
        // The cells end before the panel's edge rolls over, and run on under the gloss panel.
        let part = |a: Vec3, b: Vec3, d: f32| a + (b - a).normalize() * d;
        let zone = inset(&zone, 0.0032);
        let held = [part(zone[0], zone[3], 0.0064), part(zone[1], zone[2], 0.0064), part(zone[2], zone[1], -0.0070), part(zone[3], zone[0], -0.0070)];
        let first = raw.vertices.len();
        GRID.build(&mut raw, Plane::new(Vec3::X * GRID_TOP, Vec3::NEG_Z, Vec3::X), &held, M::MeshGrille, PART);
        // Only the faces in front are lit; down the walls it is dark.
        for v in raw.vertices[first..].iter_mut().filter(|v| v.n().x < 0.9) {
            v.material_part = v.material_part & 0xffff_0000 | M::MatteBlackCavity as u32;
        }
    }
    // Gloss panel, slightly hollow, with a bead along the arch.
    let section = [(0.0, 0.0010), (0.004, 0.0084), (0.45, 0.0060), (0.78, 0.0066), (0.92, 0.0092), (1.0, 0.0066), (1.0, 0.0008)];
    // It ends before the skin rolls over into the arch.
    let row = |a: Vec3, b: Vec3| section.map(|(t, h)| a.lerp(b - (b - a).normalize() * 0.0085, 0.006 + 0.994 * t) + Vec3::X * h).to_vec();
    let edge = split[0].lerp(split[1], 0.5);
    let rows = [row(split[0].lerp(split[1], 0.03), arch[0].lerp(arch[1], 0.05)), row(edge, arch[1]), row(split[1], arch[2]), row(split[2].lerp(split[1], 0.04), arch[3].lerp(arch[2], 0.04))];
    let gloss = Surf::new(M::GlossBlack, PART);
    panel(&mut raw, gloss, &rows, Facets { ru: 0.0030, rv: 0.010, step: 0.030 }, 0.0006, Vec3::X);
    // Rib from the corner of the rocker to the bead.
    let across = |p: Vec3, w: f32, h: f32| [(-w, 0.0008), (w, 0.0008), (w * 0.55, h), (-w * 0.55, h)].map(|(y, x)| p + Vec3::new(x, y, 0.0)).to_vec();
    let rib = [across(tip.lerp(arch[2], 0.03), 0.0030, 0.0085), across(tip.lerp(arch[2], 0.40), 0.0046, 0.0125), across(tip.lerp(arch[2], 0.90), 0.0060, 0.0105)];
    solid_rounded(&mut raw, gloss, &rib, Facets { ru: 0.0014, rv: 0.004, step: 0.030 }, 0.0010);
    // Thin edges that hold the mesh.
    for (a, b) in [(top, tip), (tip, foot), (top, split[0]), (foot, split[2])] {
        let zone = if a == top || b == top { (split[0] + tip) * 0.5 } else { (split[2] + tip) * 0.5 };
        let d = (b - a).normalize();
        let w = Vec3::X.cross(d);
        let w = w * w.dot(zone - a).signum();
        let sec = |p: Vec3| [(0.0004, 0.0008), (0.0070, 0.0008), (0.0066, 0.0086), (0.0004, 0.0078)].map(|(o, h)| p + w * o + Vec3::X * h).to_vec();
        solid_rounded(&mut raw, Surf::new(M::SatinBlackPlastic, PART), &[sec(a + d * 0.002), sec(b - d * 0.002)], Facets { ru: 0.0010, rv: 0.001, step: 0.030 }, 0.0006);
    }
    lay(&mut raw, side);
    m.append(&raw, glam::Mat4::IDENTITY);
}

/// Moves parts drawn in the YZ plane, x being the height, onto the side of the car.
pub fn lay(raw: &mut MeshBuffer, side: &Field) {
    for v in &mut raw.vertices {
        let [h, y, z] = v.position;
        let c = side.on(Vec3::new(0.0, y, z));
        let turn = glam::Quat::from_rotation_arc(Vec3::X, c.n);
        v.position = (c.p + c.n * h).to_array();
        let (n, t) = (turn * v.n(), turn * v.t());
        v.normal = svj_core::vertex::oct_encode(n);
        v.tangent = svj_core::vertex::oct_encode(t);
    }
}

/// Channel under the flying buttress, open to the front behind the quarter glass.
fn channel(m: &mut MeshBuffer, cage: &Anchors) {
    let ring = facing(cage.all("bD sX B2 bLow bmf"), Vec3::new(0.4, 0.2, 1.0));
    let back = super::shoulder::CHANNEL;
    // Behind the buttress' tall edge the walls start inside the opening, elsewhere under the panels around it.
    let edge = [cage.at("bD"), cage.at("bmf")];
    let rim: Vec<Vec3> = (ring.iter().zip(inset(&ring, -0.003)).zip(inset(&ring, 0.005)))
        .map(|((p, wide), narrow)| if edge.contains(p) { narrow + back.normalize() * 0.002 } else { wide })
        .collect();
    let deep: Vec<Vec3> = inset(&ring, 0.012).iter().map(|p| *p + back).collect();
    let mid: Vec<Vec3> = rim.iter().zip(&deep).map(|(a, b)| a.lerp(*b, 0.45)).collect();
    // Dark from the mouth on: a wall that takes the light closes the channel like a block.
    for (a, b) in [(&rim, &mid), (&mid, &deep)] {
        for i in 0..a.len() {
            let j = (i + 1) % a.len();
            quad(m, [a[j], a[i], b[i], b[j]], M::MatteBlackCavity, PART);
        }
    }
    polygon(m, &deep, M::MatteBlackCavity, PART);
    // Mesh across the middle of the channel.
    let n = area_normal(&mid);
    let c = mid.iter().sum::<Vec3>() / mid.len() as f32;
    let plane = Plane::new(c + Vec3::X * 0.004, Vec3::X, n);
    let flat: Vec<Vec3> = mid.iter().map(|p| { let q = plane.uv(*p); plane.at(q.x, q.y, 0.0) }).collect();
    // Its ends run into the walls. In a sharp corner only slivers would be left, so it stops before.
    let k = flat.len();
    let flat: Vec<Vec3> = (0..k)
        .flat_map(|i| {
            let (p, a, b) = (flat[i], flat[(i + k - 1) % k] - flat[i], flat[(i + 1) % k] - flat[i]);
            if a.angle_between(b) < 1.2 { vec![p + a.normalize() * 0.022, p + b.normalize() * 0.022] } else { vec![p] }
        })
        .collect();
    Honeycomb { pitch: 0.0160, bar: 0.0024, depth: 0.006 }.build(m, plane, &inset(&flat, -0.0030), M::MeshGrille, PART);
}
