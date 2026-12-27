//! Outlines that match point for point, and openings cut into upholstery.
use super::kit::{round_row, Corner};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::vertex::oct_encode;

/// Closed outline with rounded corners and every straight run cut into `per` pieces. Corner lists of
/// the same length give the same number of points, so rings of them join corner to corner.
pub fn traced(corners: &[(Vec2, f32)], per: usize) -> Vec<Vec2> {
    let c: Vec<Corner> = corners.iter().map(|&(p, r)| (p.extend(0.0), r)).collect();
    round_row(&c, true, &vec![per; c.len()]).into_iter().map(|p| p.truncate()).collect()
}

/// Whole outline from its right half, given from the foot upwards.
pub fn whole(half: &[Vec2]) -> Vec<Vec2> {
    half.iter().copied().chain(half.iter().rev().map(|q| v2(-q.x, q.y))).collect()
}

/// Outline mirrored left to right, still counter-clockwise.
pub fn mirror(p: &[Vec2]) -> Vec<Vec2> {
    p.iter().rev().map(|q| v2(-q.x, q.y)).collect()
}

/// Triangle corner weights and the place in the plane of the cut.
type Piece = Vec<(Vec3, Vec2)>;

/// Split a convex piece along the line through `c` and `d`: what lies to its left, and the rest.
fn split(p: &Piece, c: Vec2, d: Vec2) -> (Piece, Piece) {
    let side = |q: Vec2| (d - c).normalize().perp_dot(q - c);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for k in 0..p.len() {
        let (u, w) = (p[k], p[(k + 1) % p.len()]);
        let (su, sw) = (side(u.1), side(w.1));
        if su >= 0.0 { left.push(u) } else { right.push(u) }
        if (su >= 0.0) != (sw >= 0.0) {
            let f = su / (su - sw);
            let x = (u.0.lerp(w.0, f), u.1.lerp(w.1, f));
            left.push(x);
            right.push(x);
        }
    }
    (left, right)
}

/// Cut a convex counter-clockwise outline out of the surfaces in `m`, along local z, wherever they lie
/// within `reach` of the frame's plane.
pub fn punch(m: &mut MeshBuffer, at: Mat4, hole: &[Vec2], reach: f32) {
    let inv = at.inverse();
    let local: Vec<Vec3> = m.vertices.iter().map(|q| inv.transform_point3(q.pos())).collect();
    let (lo, hi) = hole.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let size = |p: &Piece| area(&p.iter().map(|q| q.1).collect::<Vec<_>>()).abs();
    let mut kept = Vec::with_capacity(m.indices.len());
    for t in std::mem::take(&mut m.indices).chunks_exact(3) {
        let q = [0, 1, 2].map(|k| local[t[k] as usize]);
        let (a, b) = (q[0].min(q[1]).min(q[2]), q[0].max(q[1]).max(q[2]));
        let near = a.z < reach && b.z > -reach && a.truncate().cmple(hi).all() && b.truncate().cmpge(lo).all();
        let mut inside: Piece = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().zip(q).map(|(w, p)| (w, p.truncate())).collect();
        let mut outside: Vec<Piece> = Vec::new();
        for i in 0..if near { hole.len() } else { 0 } {
            let (keep, rest) = split(&inside, hole[i], hole[(i + 1) % hole.len()]);
            outside.push(rest);
            inside = keep;
            if inside.len() < 3 {
                break;
            }
        }
        if !near || inside.len() < 3 || size(&inside) < 1e-11 {
            kept.extend_from_slice(t);
            continue;
        }
        let corner = [0, 1, 2].map(|k| m.vertices[t[k] as usize]);
        for piece in outside.iter().filter(|p| p.len() > 2 && size(p) > 1e-11) {
            let first = m.vertices.len() as u32;
            for (w, _) in piece {
                let blend = |p: [Vec3; 3]| p[0] * w.x + p[1] * w.y + p[2] * w.z;
                let mut c = corner[0];
                c.position = blend(corner.map(|q| q.pos())).to_array();
                c.normal = oct_encode(blend(corner.map(|q| q.n())).normalize_or(corner[0].n()));
                c.tangent = oct_encode(blend(corner.map(|q| q.t())).normalize_or(corner[0].t()));
                c.uv = [0, 1].map(|i| corner[0].uv[i] * w.x + corner[1].uv[i] * w.y + corner[2].uv[i] * w.z);
                m.vertices.push(c);
            }
            for k in 1..piece.len() as u32 - 1 {
                kept.extend([first, first + k, first + k + 1]);
            }
        }
    }
    m.indices = kept;
}

/// Opening for a part let into upholstery or a moulding: `outline` counter-clockwise and convex.
pub struct Inlay<'a> {
    pub at: Mat4,
    pub outline: &'a [Vec2],
    /// Joint left open round the part; negative for an empty opening with a dark floor.
    pub gap: f32,
    /// What the edge of the opening is folded or moulded from.
    pub lip: Surf,
    /// Thickness of the walls; thin where openings lie side by side.
    pub wall: f32,
    pub depth: f32,
}

/// Cut the opening into `parent` and line it: folded edge, side walls, and the dark at the bottom of the
/// joint. The part itself, `gap` smaller than the outline, is the caller's.
#[track_caller]
pub fn inlay(parent: &mut MeshBuffer, i: &Inlay) {
    punch(parent, i.at, i.outline, 0.012);
    let ring = [offset(i.outline, i.wall), i.outline.to_vec()];
    extrude(parent, i.lip, shift(i.at, 0.0, 0.0, -i.depth), &ring[0], &ring[1..], i.depth - 0.0005, 0.0008f32.min(i.wall * 0.4));
    if i.gap < 0.0 {
        return extrude(parent, i.lip.with(svj_core::MaterialId::MatteBlackCavity), shift(i.at, 0.0, 0.0, 0.0004 - i.depth), &offset(i.outline, i.wall * 0.5), &[], 0.0012, 0.0);
    }
    // Further in than the corners are round, the ring would fold.
    let inner = offset(i.outline, -i.gap - 0.0030);
    extrude(parent, i.lip.with(svj_core::MaterialId::MatteBlackCavity), shift(i.at, 0.0, 0.0, 0.0004 - i.depth), &offset(i.outline, i.wall * 0.5), &[inner], 0.0012, 0.0);
}
