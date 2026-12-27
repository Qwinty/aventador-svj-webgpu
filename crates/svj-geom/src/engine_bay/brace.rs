//! Carbon X-brace over the engine and the cross beam ahead of the rear dampers. Both belong to the
//! chassis: the engine rolls beneath them.
use super::{both_sides, ROUND_LARGE};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};

/// Part of the truss behind the engine: it stays when the body leaves.
const PART: PartId = PartId::MonocoqueStatic;
pub const TUBE_R: f32 = 0.0205;
const BEAM_R: f32 = 0.0195;
/// Front end of the left X tube, cut square in the body's painted wall beside the rear window.
const FRONT: Vec3 = v(0.4060, 0.9130, -0.5860);
/// Socket on the cross beam beside the centre line. The beam runs back from here to the corners.
const SOCKET: Vec3 = v(0.0580, 0.8510, -1.4000);
/// Bolt of the corner lug, where the axes of X tube and beam meet. Solved, like all of the
/// brace, from four photographs whose cameras were fitted to the body.
pub const BRACE_EYE: Vec3 = v(0.4640, 0.8660, -1.4970);
/// Reach of the lug from the bolt, and where the carbon tubes end inside it.
const LUG: f32 = 0.1780;
const SEAT: f32 = 0.1050;

fn mirrored(p: Vec3) -> Vec3 {
    v(-p.x, p.y, p.z)
}

pub fn build(m: &mut MeshBuffer) {
    let carbon = Surf::new(M::CarbonTwillGloss, PART);
    let gloss = carbon.with(M::GlossBlack);
    let node = FRONT.lerp(mirrored(BRACE_EYE), FRONT.x / (FRONT.x + BRACE_EYE.x));
    let mut half = MeshBuffer::default();
    let seat = BRACE_EYE + (node - BRACE_EYE).normalize() * SEAT;
    for end in [FRONT, seat] {
        let d = (end - node).normalize();
        tube(&mut half, carbon, &[node + d * 0.004, node.lerp(end, 0.5), end], TUBE_R, ROUND_LARGE);
        // Moulded crossing: hardly thicker than the tubes.
        let socket = [(v2(0.0, 0.0), 0.0), (v2(TUBE_R + 0.0014, 0.0), 0.0), (v2(TUBE_R + 0.0014, 0.0540), 0.001), (v2(TUBE_R - 0.001, 0.0560), 0.0)];
        lathe(&mut half, gloss, axis(node, d), &fillet(&socket, 2, false), ROUND_LARGE);
    }
    lug(&mut half, node);
    both_sides(m, &half);
    // Webs in the acute corners of the crossing.
    let web = Mat4::from_cols(Vec3::X.extend(0.0), -Vec3::Z.extend(0.0), Vec3::Y.extend(0.0), (node - Vec3::Y * 0.010).extend(1.0));
    let plate = rounded(&[v2(-0.044, -0.034), v2(0.0, -0.024), v2(0.044, -0.034), v2(0.044, 0.034), v2(0.0, 0.024), v2(-0.044, 0.034)], 0.010, 4);
    extrude(m, gloss, web, &plate, &[], 0.0200, 0.0060);
    beam(m);
}

/// Moulded lug of the carbon brace: two sleeves that flow together into a flat eye, a collar across
/// both sleeves, and the bolt down to the shelf of the side rail.
fn lug(m: &mut MeshBuffer, node: Vec3) {
    let s = Surf::new(M::GlossBlack, PART);
    let dirs = [node, SOCKET].map(|p| (p - BRACE_EYE).normalize());
    // Distance from the bolt, half width, half height.
    let shape = spline(&[v(-0.0280, 0.0010, 0.0010), v(-0.0230, 0.0150, 0.0062), v(-0.0080, 0.0255, 0.0068), v(0.0180, 0.0280, 0.0078), v(0.0500, 0.0275, 0.0140), v(0.0800, 0.0255, 0.0215), v(0.1080, 0.0245, 0.0243), v(LUG - 0.0040, 0.0245, 0.0245), v(LUG, 0.0236, 0.0236), v(LUG + 0.0006, 0.0190, 0.0190)], 4);
    for d in dirs {
        let side = d.cross(Vec3::Y).normalize();
        let up = side.cross(d);
        grid(m, s, 32, shape.len(), true, |i, j| {
            let (sn, cs) = (i as f32 / 32.0 * core::f32::consts::TAU).sin_cos();
            let q = shape[j];
            (BRACE_EYE + d * q.x + side * cs * q.y + up * sn * q.z, v2(i as f32 * 0.0048, q.x))
        });
    }
    let across = (dirs[1] - dirs[0]).normalize();
    // Web in the fork.
    let flat = Mat4::from_cols(Vec3::X.extend(0.0), -Vec3::Z.extend(0.0), Vec3::Y.extend(0.0), v(0.0, BRACE_EYE.y - 0.0060, 0.0).extend(1.0));
    let fork = [BRACE_EYE, BRACE_EYE + dirs[0] * 0.1180, BRACE_EYE + (dirs[0] + dirs[1]) * 0.0400, BRACE_EYE + dirs[1] * 0.1180].map(|p| v2(p.x, -p.z));
    extrude(m, s, flat, &rounded(&fork, 0.0060, 4), &[], 0.0120, 0.0030);
    // Collar: a raised ring round each sleeve, joined by a low bridge that carries the screw.
    let c = dirs.map(|d| BRACE_EYE + d * 0.1520);
    let mid = c[0].lerp(c[1], 0.5);
    let r = 0.0262;
    let ring = [(v2(0.0236, -0.0105), 0.0), (v2(r, -0.0105), 0.0014), (v2(r, 0.0105), 0.0014), (v2(0.0236, 0.0105), 0.0)];
    for (c, d) in c.into_iter().zip(dirs) {
        lathe(m, s, axis(c, d), &fillet(&ring, 3, false), ROUND_LARGE);
    }
    let path = [c[0] + across * r * 0.55 + Vec3::Y * r * 0.62, mid - across * 0.0080 + Vec3::Y * 0.0100, mid + across * 0.0080 + Vec3::Y * 0.0100, c[1] - across * r * 0.55 + Vec3::Y * r * 0.62];
    sweep(m, s, &bend(&path, 0.0060, 4), &rect(0.0200, 0.0080, 0.0030), Vec3::Y);
    torx_bolt(m, s.with(M::HardwareBlackOxide), axis(mid + Vec3::Y * 0.0140, Vec3::Y), 0.0060);
    hex_bolt(m, s.with(M::HardwareZinc), axis(BRACE_EYE + Vec3::Y * 0.0066, Vec3::Y), 0.0170, true);
}

fn beam(m: &mut MeshBuffer) {
    let s = Surf::new(M::CarbonTwillGloss, PART);
    let black = s.with(M::HardwareBlackOxide);
    let end = BRACE_EYE + (SOCKET - BRACE_EYE).normalize() * SEAT;
    tube(m, s, &bend(&[mirrored(end), mirrored(SOCKET), SOCKET, end], 0.050, 8), BEAM_R, ROUND_LARGE);
    for side in [-1.0f32, 1.0] {
        let x = |p: Vec3| v(p.x * side, p.y, p.z);
        // Upright sockets, open at the top.
        let c = axis(x(SOCKET) - Vec3::Y * 0.0314, Vec3::Y);
        let cup = [(v2(0.0, 0.0), 0.0), (v2(0.0250, 0.0), 0.002), (v2(0.0250, 0.0614), 0.0012), (v2(0.0215, 0.0614), 0.0012), (v2(0.0215, 0.0174), 0.0010), (v2(0.0, 0.0174), 0.0)];
        lathe(m, black, c, &fillet(&cup, 3, false), ROUND_LARGE);
    }
    // Welded box between beam and damper bracket, with the maker's label on its slope.
    let row = |y: f32, w: f32, z0: f32, z1: f32| [(-w, z1), (w, z1), (w, z0), (-w, z0)].map(|(x, z)| v(x, y, z)).to_vec();
    let z = SOCKET.z;
    super::loft::solid(m, black, &[row(0.8192, 0.0900, z + 0.0080, z - 0.0330), row(0.8290, 0.0900, z + 0.0080, z - 0.0330), row(SOCKET.y - 0.0080, 0.0840, z + 0.0060, z - 0.0160)], super::loft::Facets::new(0.0030, 0.0030).step(0.05));
    let n = v(0.0, 0.0170, -0.0140).normalize();
    let label = frame(v(0.0, 0.8362, z - 0.0246), n, Vec3::Z);
    super::dressing::tag(m, s.with(M::PlaqueSilver), label, v2(0.0720, 0.0120));
}
