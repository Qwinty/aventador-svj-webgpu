//! What nobody can ever see of the cabin, and the step that leaves it out.
//!
//! Pads are closed forms, seams run on under the next cushion, and the dash has a far side. Where that lies inside the
//! seats, under the dash or in the tunnel, the triangles only cost time. A box here says: what lies in it whole (and
//! looks that way, if a direction is given) meets no eye, neither from outside with everything open or the body gone, nor
//! from either seat. The parts are built and sewn whole first, so nothing that stays moves by a hair.
//!
//! The boxes were fitted to the shapes by casting rays. The test `nobody_sees_what_is_left_out` casts them again: when a part moves
//! and it fails, make the box it names smaller or take it out.
use super::kit::v;
use crate::MeshBuffer;
use glam::{Mat4, Vec3};

#[cfg(test)]
mod tests;

/// Room without witnesses: two corners, and the way a face has to look, or `ALL`.
pub struct Blind(pub [f32; 3], pub [f32; 3], pub Vec3);
pub const ALL: Vec3 = Vec3::ZERO;
/// A face looks along a direction when it leans away from it by less than 69 degrees.
const LOOKS: f32 = 0.36;

impl Blind {
    fn holds(&self, corners: &[Vec3; 3], n: Vec3) -> bool {
        let (lo, hi) = (Vec3::from(self.0), Vec3::from(self.1));
        corners.iter().all(|p| p.cmpgt(lo).all() && p.cmplt(hi).all()) && (self.2 == ALL || n.dot(self.2.normalize()) > LOOKS)
    }
}

/// Coordinates of a backrest: x from its middle to the door, along its height, forward of its plane.
pub fn back(hip: Vec3, lean: f32, side: f32) -> Mat4 {
    Mat4::from_translation(hip) * Mat4::from_rotation_x(-lean) * Mat4::from_scale(v(side, 1.0, 1.0))
}

/// Take out every triangle that lies in one of the `blind` rooms, given in the frame `at`, and the vertices only it used.
/// `halves`: both halves of the piece are alike, and the rooms are given for x from 0 on.
pub fn leave_out(m: &mut MeshBuffer, at: Mat4, halves: bool, blind: &[Blind]) {
    #[cfg(test)]
    if tests::WHOLE.get() {
        return;
    }
    let to = at.inverse();
    let local: Vec<Vec3> = m.vertices.iter().map(|q| to.transform_point3(q.pos())).collect();
    // A mirrored frame turns the winding round.
    let sign = to.determinant().signum();
    let mut place = vec![u32::MAX; local.len()];
    let mut vertices = Vec::with_capacity(m.vertices.len());
    let mut indices = Vec::with_capacity(m.indices.len());
    for t in m.indices.chunks_exact(3) {
        let mut c = [0, 1, 2].map(|k| local[t[k] as usize]);
        let mut n = (c[1] - c[0]).cross(c[2] - c[0]).normalize_or_zero() * sign;
        if halves {
            n.x *= (c[0].x + c[1].x + c[2].x).signum();
            c = c.map(|p| p.with_x(p.x.abs()));
        }
        if blind.iter().any(|b| b.holds(&c, n)) {
            continue;
        }
        for &i in t {
            let new = &mut place[i as usize];
            if *new == u32::MAX {
                *new = vertices.len() as u32;
                vertices.push(m.vertices[i as usize]);
            }
            indices.push(*new);
        }
    }
    (m.vertices, m.indices) = (vertices, indices);
}

/// Further than any part reaches.
const F: f32 = 9.0;

/// Backrest, in its own coordinates ([`back`]): stuffed centre, pad behind the shoulders, bolsters, carbon tub.
pub const BACK_CENTRE: [Blind; 3] = [
    Blind([-F, -F, -F], [0.1466, 0.4572, 0.0251], v(0.0, -1.0, -1.0)),
    Blind([-F, 0.171, -F], [0.0247, 0.4876, F], ALL),
    Blind([-F, -F, -F], [0.1113, F, 0.0083], ALL),
];
pub const BACK_UPPER: [Blind; 2] = [
    Blind([-F, -F, -F], [0.1245, F, F], v(0.0, -1.0, -1.0)),
    Blind([-F, -F, -F], [F, 0.4617, F], ALL),
];
pub const BACK_FLANK: [Blind; 9] = [
    Blind([-F, 0.682, 0.019], [0.1326, F, F], ALL),
    Blind([-F, -F, -F], [F, 0.4412, 0.0177], v(-1.0, 0.0, -1.0)),
    Blind([-F, -F, -F], [0.2054, 0.497, -0.0251], ALL),
    Blind([-F, 0.5089, -F], [0.173, 0.7189, -0.0287], v(0.0, 1.0, -1.0)),
    Blind([-F, 0.0626, -F], [F, 0.3247, -0.015], ALL),
    Blind([-F, -F, -F], [0.1873, 0.3926, 0.0062], ALL),
    Blind([-F, 0.6976, 0.0307], [F, F, F], ALL),
    Blind([-F, -0.0501, -F], [F, 0.0416, -0.0275], v(1.0, 0.0, -1.0)),
    Blind([-F, -F, -F], [F, 0.7189, -0.0307], v(-1.0, 0.0, -1.0)),
];
pub const SHELL: [Blind; 3] = [
    Blind([-F, -0.0602, -F], [0.2248, 0.3276, F], v(-1.0, 0.0, 1.0)),
    Blind([-F, -F, -0.0268], [F, 0.4881, F], v(0.0, -1.0, 1.0)),
    Blind([-F, -F, -F], [F, -0.013, -0.034], v(1.0, -1.0, 0.0)),
];

/// Headrest and its post, in the seat's coordinates.
pub const HEAD: [Blind; 2] = [
    Blind([-F, 0.8805, -F], [0.1051, 1.0606, F], v(0.0, -1.0, -1.0)),
    Blind([-F, -F, -F], [0.1399, 1.012, F], v(0.0, 1.0, -1.0)),
];
pub const POST: [Blind; 2] = [
    Blind([-F, -F, -F], [0.0556, 0.819, F], ALL),
    Blind([-F, 0.871, -F], [0.0562, F, F], ALL),
];

/// Cushion, in the seat's coordinates with x to the door: centre, roll, bolsters (first the one at the tunnel), carbon pan, and the seam between the bolster and the tunnel.
pub const SEAT_CENTRE: [Blind; 5] = [
    Blind([-F, -F, -F], [F, 0.2701, F], v(1.0, -1.0, 0.0)),
    Blind([-F, -F, -F], [F, F, -0.071], ALL),
    Blind([0.1731, -F, -F], [F, 0.2629, F], v(1.0, 0.0, 0.0)),
    Blind([-F, -F, 0.1475], [0.0219, F, 0.2564], ALL),
    Blind([-F, -F, -F], [F, 0.2306, F], ALL),
];
pub const SEAT_ROLL: [Blind; 3] = [
    Blind([-F, -F, -F], [F, 0.2522, 0.405], v(-1.0, -1.0, 0.0)),
    Blind([-F, -F, -F], [F, 0.2871, 0.3444], v(1.0, 0.0, 0.0)),
    Blind([-F, 0.2668, 0.346], [0.0165, F, F], ALL),
];
pub const SEAT_FLANK: [Blind; 10] = [
    Blind([-0.2054, -F, 0.2298], [0.0, 0.2961, F], ALL),
    Blind([-F, -F, -F], [0.0, 0.2516, F], v(0.0, -1.0, -1.0)),
    Blind([-F, -F, 0.1995], [0.0, 0.3185, 0.2879], v(-1.0, -1.0, 0.0)),
    Blind([-F, -F, -F], [0.0, 0.239, 0.2117], v(1.0, -1.0, 0.0)),
    Blind([-0.1742, -F, -F], [0.0, 0.2563, -0.0718], ALL),
    Blind([0.0, -F, -0.0961], [F, 0.2458, 0.313], v(0.0, -1.0, -1.0)),
    Blind([0.0, -F, 0.222], [0.2056, 0.2947, 0.3551], ALL),
    Blind([0.0, -F, -F], [F, F, 0.2159], v(0.0, -1.0, 0.0)),
    Blind([0.0, -F, -F], [F, 0.2341, 0.2159], ALL),
    Blind([0.0, -F, 0.222], [0.1974, 0.2623, 0.3742], ALL),
];
pub const PAN: [Blind; 4] = [
    Blind([-F, -F, -F], [0.2358, F, F], v(1.0, -1.0, 0.0)),
    Blind([-F, -F, -F], [0.1887, F, 0.2108], ALL),
    Blind([0.1132, 0.205, 0.2128], [0.2454, F, F], ALL),
    Blind([0.2281, -F, -0.087], [F, F, 0.2359], ALL),
];
pub const TUNNEL_SEAM: [Blind; 5] = [
    Blind([-F, -F, -F], [F, F, F], v(1.0, -1.0, 0.0)),
    Blind([-F, -F, 0.1759], [F, F, F], v(0.0, -1.0, 0.0)),
    Blind([-F, -F, -F], [F, 0.3186, 0.1034], v(0.0, -1.0, 0.0)),
    Blind([-F, -F, 0.0206], [F, 0.2872, 0.3091], ALL),
    Blind([-F, -F, 0.2011], [F, 0.3358, 0.2336], ALL),
];

/// Dash, in the car's coordinates: both pieces of its cover, and the ledge round the middle vents. The instrument hood keeps its
/// inside: one looks into it while the body dissolves.
pub const DASH_LEATHER: [Blind; 4] = [
    Blind([-0.1415, -F, -F], [0.147, 0.6833, 0.6994], ALL),
    Blind([-0.0811, -F, 0.6678], [0.1568, 0.7097, F], v(0.0, -1.0, 1.0)),
    Blind([-0.1889, -F, -F], [0.2635, F, 0.7241], v(0.0, 0.0, 1.0)),
    Blind([-0.1319, -F, -F], [0.1195, F, 0.7428], v(-1.0, -1.0, 0.0)),
];
pub const DASH_KNEE: [Blind; 9] = [
    Blind([-0.7688, -F, -F], [0.2612, 0.6208, 0.9832], v(0.0, 1.0, 1.0)),
    Blind([0.498, -F, -F], [0.7688, 0.6191, F], v(0.0, 1.0, 1.0)),
    Blind([-0.147, 0.5357, -F], [0.147, F, F], ALL),
    Blind([0.7471, -F, 0.7689], [F, 0.6148, 0.9126], ALL),
    Blind([-F, -F, 0.7944], [-0.7471, 0.6249, 0.9126], ALL),
    Blind([-0.5242, -F, -F], [0.2612, F, F], v(0.0, 1.0, 1.0)),
    Blind([-F, -F, 0.8782], [-0.7303, 0.5102, F], ALL),
    Blind([0.7344, -F, 0.8471], [F, 0.5102, F], ALL),
    Blind([-F, -F, 0.7363], [0.2612, F, 0.8862], v(1.0, 0.0, 1.0)),
];
pub const LEDGE: [Blind; 2] = [
    Blind([-0.1032, -F, -F], [0.1032, F, F], v(0.0, -1.0, 1.0)),
    Blind([-0.1032, 0.6802, -F], [0.1032, F, F], v(1.0, -1.0, 0.0)),
];
