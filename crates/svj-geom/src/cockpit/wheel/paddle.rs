//! Shift paddles. They hang on the column and do not turn with the wheel.
use super::super::cut::mirror;
use super::super::kit::*;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

/// Outline given for the driver's right, turned over for the left.
fn sided(p: &[Vec2], side: f32) -> Vec<Vec2> {
    if side > 0.0 { p.to_vec() } else { mirror(p) }
}

/// Edges of the blade's face from the tip down, with the radius of every bend. Solved from three photographs together, 1 to 3 mm.
const OUTER: [(Vec2, f32); 3] = [(Vec2::new(0.1486, 0.0944), 0.0), (Vec2::new(0.1796, 0.0262), 0.080), (Vec2::new(0.1752, -0.0375), 0.0)];
const INNER: [(Vec2, f32); 4] = [(Vec2::new(0.1340, 0.0972), 0.0), (Vec2::new(0.1498, 0.0535), 0.030), (Vec2::new(0.1585, 0.0095), 0.060), (Vec2::new(0.1680, -0.0400), 0.0)];

/// Point of an edge at part `t` of its height.
fn along(edge: &[Vec2], t: f32) -> Vec2 {
    let y = mix(edge[0].y, edge[edge.len() - 1].y, t);
    let i = edge.partition_point(|p| p.y > y).clamp(1, edge.len() - 1);
    let (a, b) = (edge[i - 1], edge[i]);
    a.lerp(b, ((a.y - y) / (a.y - b.y)).clamp(0.0, 1.0))
}

/// Blade with a flat face, a band along its outer edge that leans back, and both ends cut off.
fn blade(m: &mut MeshBuffer, s: Surf, at: impl Fn(f32, f32, f32) -> Vec3) {
    let (outer, inner) = (fillet(&OUTER, 16, false), fillet(&INNER, 10, false));
    const ROWS: usize = 36;
    let mut rings: Vec<Vec<Vec3>> = (0..=ROWS)
        .map(|j| {
            let t = j as f32 / ROWS as f32;
            let (o, i) = (along(&outer, t), along(&inner, t));
            let u = (o - i).normalize();
            // The face curves back a little from the tip to the foot.
            let z = -0.0630 - 0.0055 * (t * core::f32::consts::FRAC_PI_2).sin();
            let (back, rear) = (o + u * 0.0042, i + u * 0.0010);
            let section = [(i, z - 0.0004, 0.0010), (o, z, 0.0017), (back, z - 0.0080, 0.0013), (rear, z - 0.0048, 0.0010)];
            round_row(&section.map(|(p, z, r)| (v(p.x, p.y, z), r)), true, &[4, 5, 4, 2])
        })
        .collect();
    let cap = |r: &[Vec3], out: f32| -> [Vec<Vec3>; 4] {
        let c = r.iter().sum::<Vec3>() / r.len() as f32;
        // Small round along the cut; every point goes in by the same distance, not by a share.
        [(0.0003, 0.0004), (0.0009, 0.0007), (f32::MAX, 0.0007), (f32::MAX, 0.0007)].map(|(d, y)| r.iter().map(|p| { let q = c - *p; *p + q * (d / q.length()).min(1.0) + Vec3::Y * (y * out) }).collect())
    };
    let (head, foot) = (cap(&rings[0], 1.0), cap(&rings[ROWS], -1.0));
    rings.splice(0..0, head.into_iter().take(3).rev());
    rings.extend(foot.into_iter().take(3));
    let rings: Vec<Vec<Vec3>> = rings.iter().map(|r| r.iter().map(|p| at(p.x, p.y, p.z)).collect()).collect();
    let first = m.vertices.len();
    loops(m, s, &rings, Facing::Away(at(0.1660, 0.0260, -0.0710)));
    weld_normals(m, first, 38.0);
}

/// Blade that follows the rim, on a forked arm from the column with an open window.
pub fn build(m: &mut MeshBuffer, f: Mat4, side: f32) {
    let at = |x: f32, y: f32, z: f32| f.transform_point3(v(x * side, y, z));
    const FORK: f32 = -0.0728;
    let s = surf(M::SatinBlackPlastic);
    blade(m, s, at);
    // Flat fork whose arms end inside the blade, on an arm that bends back behind the trim of the hub and goes into
    // the side of the shroud.
    let fork = [(v2(0.1000, 0.0115), 0.0), (v2(0.1140, 0.0142), 0.006), (v2(0.1590, 0.0020), 0.0), (v2(0.1670, 0.0040), 0.002), (v2(0.1580, 0.0530), 0.002), (v2(0.1500, 0.0540), 0.0), (v2(0.1170, 0.0312), 0.004), (v2(0.1000, 0.0298), 0.0)];
    let window = [(v2(0.1292, 0.0200), 0.0015), (v2(0.1605, 0.0082), 0.0010), (v2(0.1500, 0.0462), 0.0010), (v2(0.1312, 0.0280), 0.0030)];
    const THICK: f32 = 0.0044;
    extrude(m, s, shift(f, 0.0, 0.0, FORK), &sided(&fillet(&fork, 5, true), side), &[sided(&fillet(&window, 4, true), side)], THICK, 0.0009);
    let bend = |x: f32| { let t = ((0.1010 - x) / 0.0180).clamp(0.0, 1.0); FORK - 0.0257 * t * t * (3.0 - 2.0 * t) };
    // The arm begins inside the fork, a hair thinner. Across the bend it keeps its thickness.
    let mut arm: Vec<Vec<Vec3>> = [0.1060f32, 0.1000, 0.0985, 0.0970, 0.0955, 0.0940, 0.0925, 0.0910, 0.0895, 0.0880, 0.0865, 0.0850, 0.0835, 0.0820, 0.0700, 0.0480]
        .iter()
        .map(|&x| {
            let slope = (bend(x + 0.0004) - bend(x - 0.0004)) / 0.0008;
            let back = v2(-slope, 1.0).normalize() * (THICK * 0.5 - 0.0002);
            let (low, high) = (lookup(&[[0.0480, 0.0062], [0.0820, 0.0092], [0.1000, 0.0117], [0.1060, 0.0129]], x, 1), lookup(&[[0.0480, 0.0198], [0.0820, 0.0222], [0.1000, 0.0296], [0.1060, 0.0300]], x, 1));
            let c = v2(x, bend(x) + THICK * 0.5);
            let section = [(low, -1.0f32), (high, -1.0), (high, 1.0), (low, 1.0)].map(|(y, k)| { let q = c + back * k; (at(q.x, y, q.y), 0.0009) });
            round_row(&section, true, &[4; 4])
        })
        .collect();
    let close = |r: &[Vec3]| vec![r.iter().sum::<Vec3>() / r.len() as f32; r.len()];
    let (root, tip) = (close(&arm[arm.len() - 1]), close(&arm[0]));
    arm.insert(0, tip);
    arm.push(root);
    let first = m.vertices.len();
    if side > 0.0 {
        arm.reverse();
    }
    loops(m, s, &arm, Facing::Rings);
    weld_normals(m, first, 38.0);
    let mark = shift(f, 0.1215 * side, 0.0222, FORK + THICK - 0.0002);
    let b = surf(M::BacklitLegend);
    bevel_box(m, b, mark, Vec3::new(0.0072, 0.0013, 0.0006), 0.0002);
    if side > 0.0 {
        for y in [-0.0021, 0.0021] {
            bevel_box(m, b, shift(mark, 0.0, y, 0.0), Vec3::new(0.0013, 0.0030, 0.0006), 0.0002);
        }
    }
}
