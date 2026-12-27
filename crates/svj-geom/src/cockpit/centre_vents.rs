//! Vents in the middle of the dash: one dark moulded panel, set back under the edge of the pad, with both openings and
//! the slots of the thumb wheels cut into it. Duct, slats and thumb wheel are those of `vents.rs`.
//!
//! The place of the face is solved from two photographs that agree within 1 mm.
use super::cut::{inlay, punch, Inlay};
use super::kit::*;
use super::vents::{duct, opening, slot, thumb_wheel, Open};
use super::unseen;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

/// Half width of an opening at its middle, half height, and how far its sides lean.
const MIDDLE: Open = [0.0406, 0.0285, -0.0004];
/// Middle of each opening across the car, its height.
const AT: [f32; 2] = [0.0558, 0.7145];
/// Middle of each thumb wheel.
const WHEEL: f32 = 0.1050;
/// The face leans back: how far forward it runs per height. It lies at Z `FACE[0]` in the middle and turns forward
/// towards both ends: the radius that rounds the middle, then the slope on the passenger's and on the driver's side.
const LEAN: f32 = 0.425;
const FACE: [f32; 4] = [0.7585, 0.040, 0.075, 0.185];
/// The passenger's side reaches further out, and rolls forward there: from where, up to where, and how much.
const ROLL: [f32; 3] = [0.1120, 0.1350, 0.0040];
/// Outline of each side, passenger's and driver's: height of the lower edge across the car, round the corner and up the
/// side. Tray and leather cover it below.
type Side = [[f32; 2]; 17];
const PASSENGER: Side = [
    [0.0, 0.6790], [0.0150, 0.6790], [0.0300, 0.6790], [0.0500, 0.6790], [0.0720, 0.6790], [0.0900, 0.6795], [0.1000, 0.6805], [0.1085, 0.6830], [0.1150, 0.6870],
    [0.1210, 0.6930], [0.1245, 0.6990], [0.1272, 0.7060], [0.1295, 0.7125], [0.1320, 0.7210], [0.1342, 0.7300], [0.1358, 0.7390], [0.1368, 0.7470],
];
const DRIVER: Side = [
    [0.0, 0.6790], [0.0150, 0.6790], [0.0300, 0.6790], [0.0500, 0.6790], [0.0720, 0.6790], [0.0900, 0.6795], [0.0980, 0.6805], [0.1050, 0.6830], [0.1110, 0.6875],
    [0.1155, 0.6935], [0.1175, 0.6990], [0.1190, 0.7060], [0.1202, 0.7125], [0.1220, 0.7210], [0.1240, 0.7300], [0.1258, 0.7390], [0.1270, 0.7470],
];
/// Tray under the vents: a ledge as deep as this, which climbs in each corner to a point beside the thumb wheel. Its
/// inner edge on the panel (x, height), its outer one on the leather (x, height, Z) on the driver's side, and how much
/// further out that lies on the passenger's.
const LEDGE: f32 = 0.0160;
const TRAY: [([f32; 2], [f32; 3], f32); 8] = [
    ([0.0800, 0.6858], [0.0800, 0.6846, 0.7390], 0.0), ([0.0930, 0.6860], [0.0940, 0.6850, 0.7400], 0.0020), ([0.1020, 0.6868], [0.1045, 0.6858, 0.7415], 0.0040), ([0.1085, 0.6895], [0.1118, 0.6872, 0.7440], 0.0060),
    ([0.1130, 0.6940], [0.1152, 0.6900, 0.7495], 0.0060), ([0.1155, 0.6985], [0.1175, 0.6955, 0.7595], 0.0060), ([0.1172, 0.7025], [0.1189, 0.7010, 0.7680], 0.0062), ([0.1183, 0.7060], [0.1184, 0.7062, 0.7735], 0.0066),
];
/// It ends inside the pad.
const TOP: f32 = 0.7505;
/// Its side edges turn forward into the hollow beside the leather: how far out and how far forward.
const TURN: [[f32; 2]; 7] = [[0.0, 0.0], [0.0009, 0.0003], [0.0017, 0.0010], [0.0024, 0.0022], [0.0029, 0.0040], [0.0032, 0.0070], [0.0033, 0.0130]];

/// Z of the face at a place across the car and a height.
pub fn face(x: f32, y: f32) -> f32 {
    let roll = ((-x - ROLL[0]) / (ROLL[1] - ROLL[0])).clamp(0.0, 1.5).powi(2) * ROLL[2];
    FACE[0] + slope(x) * (x.hypot(FACE[1]) - FACE[1]) + LEAN * (y - AT[1]) + roll
}

fn slope(x: f32) -> f32 {
    if x < 0.0 { FACE[2] } else { FACE[3] }
}

/// Way out of the face at a station.
fn out(x: f32) -> Vec3 {
    v(slope(x) * x / x.hypot(FACE[1]), LEAN, -1.0).normalize()
}

fn on(x: f32, y: f32) -> Vec3 {
    v(x, y, face(x, y))
}

pub fn build(m: &mut MeshBuffer) {
    let black = surf(M::MatteBlackCavity);
    // An upright frame looks at the driver, so its local x runs to the passenger.
    let at = |x: f32, y: f32| frame(on(x, y), out(x), Vec3::Y);
    let sides = [-1.0f32, 1.0];
    let holes = sides.map(|k| at(AT[0] * k, AT[1]));
    let wheels = sides.map(|k| at(WHEEL * k, AT[1] + 0.0010));
    let panel = part(|m| {
        let half = |k: f32, side: &Side| side.iter().map(|&[x, y]| (0..=8).map(|i| on(x * k, mix(y, TOP, i as f32 / 8.0))).collect()).collect::<Vec<Vec<Vec3>>>();
        let rows: Vec<Vec<Vec3>> = half(-1.0, &PASSENGER).into_iter().skip(1).rev().chain(half(1.0, &DRIVER)).collect();
        sheet(m, black, &rows, 0.0025, out(0.0));
        for h in holes {
            punch(m, h, &opening(MIDDLE, 0.0007), 0.012);
        }
        for w in wheels {
            inlay(m, &Inlay { at: w, outline: &rounded(&slot(0.0), 0.0010, 2), gap: -1.0, lip: black, wall: 0.0012, depth: 0.0125 });
        }
    });
    m.append(&panel, Mat4::IDENTITY);
    for h in holes {
        // Rounded edge of the opening.
        extrude(m, black, shift(h, 0.0, 0.0, -0.0030), &opening(MIDDLE, 0.0014), &[opening(MIDDLE, -0.0002)], 0.0036, 0.0006);
        duct(m, h, MIDDLE);
    }
    for w in wheels {
        thumb_wheel(m, w);
    }
    tray(m);
    for (k, side) in [(1.0, DRIVER), (-1.0, PASSENGER)] {
        let edge = &side[7..];
        let rows: Vec<Vec<Vec3>> = (0..edge.len())
            .map(|i| {
                let ([x, y], along) = (edge[i], Vec2::from(edge[(i + 1).min(edge.len() - 1)]) - Vec2::from(edge[i.saturating_sub(1)]));
                let side = v2(along.y, -along.x).normalize();
                TURN.map(|[o, z]| on((x + side.x * o) * k, y + side.y * o) + Vec3::Z * z).to_vec()
            })
            .collect();
        sheet(m, black, &rows, 0.0010, v(k, 0.0, -1.0));
        // Darkness in the joint between panel and leather.
        let rows: Vec<Vec<Vec3>> = side[5..].iter().map(|&[x, y]| [y, TOP].map(|y| on((x + 0.0150) * k, y) + Vec3::Z * 0.0155).to_vec()).collect();
        sheet(m, surf(M::MatteBlackCavity), &rows, 0.0010, out(0.0));
    }
}

/// Moulded ledge between panel and leather, with a fine proud edge on both sides.
fn tray(m: &mut MeshBuffer) {
    /// Share of the way outwards, height over the straight line. Outside it goes down into the leather.
    const SECTION: [[f32; 2]; 9] = [[-0.05, -0.0030], [0.0, 0.0003], [0.05, 0.0005], [0.12, 0.0001], [0.50, 0.0], [0.89, 0.0001], [0.95, 0.0005], [0.985, 0.0003], [1.0, -0.0006]];
    let corner = |k: f32| TRAY.map(|([x, y], [ox, oy, oz], far)| if k > 0.0 { (on(x, y), v(ox, oy, oz)) } else { (on(-x - far, y), v(-ox - far, oy, oz + face(-ox - far, oy) - face(ox, oy))) });
    let across = [-0.0600f32, -0.0300, -0.0120, 0.0, 0.0120, 0.0300, 0.0600].map(|x| { let ([_, y], [_, oy, _], _) = TRAY[0]; (on(x, y), on(x, oy) - Vec3::Z * LEDGE) });
    let up = v(0.0, 0.86, -0.51);
    let (inner, outer): (Vec<Vec3>, Vec<Vec3>) = corner(-1.0).into_iter().rev().chain(across).chain(corner(1.0)).unzip();
    // At its two points it runs out into the panel.
    let rows: Vec<Vec<Vec3>> = curve(&inner)
        .into_iter()
        .zip(curve(&outer))
        .map(|(a, b)| {
            let wide = (a.distance(b) / 0.0080).min(1.0);
            SECTION.map(|[t, d]| a.lerp(b, t) + up * d * wide).into_iter().chain([b + (b - a) * 0.02 - up * 0.0080 * wide]).collect()
        })
        .collect();
    let rows = needed(rows, 0.00003);
    let mut ledge = part(|m| sheet(m, surf(M::MatteBlackCavity), &rows, 0.0016, up));
    unseen::leave_out(&mut ledge, Mat4::IDENTITY, false, &unseen::LEDGE);
    m.append(&ledge, Mat4::IDENTITY);
}
