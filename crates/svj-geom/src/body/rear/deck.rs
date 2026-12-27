//! What belongs to the engine cover's painted panel (tail.rs `DECK`): the black frame behind it that comes off
//! with it. The underside is in cover.rs.
use super::kit::*;
use super::super::solid::both;
use crate::hardware::{bevel_box, grid, Surf};
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::{MaterialId as M, PartId as P};

pub const PANEL: Surf = Surf::new(M::BodyPaint, P::EngineDeck);

/// Ledge of the side rail (engine_bay/trim.rs): z and height.
const RAIL: [(f32, f32); 6] = [(-1.4900, 0.9220), (-1.3700, 0.9350), (-1.2900, 0.9560), (-1.0100, 0.9970), (-0.9400, 1.0080), (-0.7300, 1.0440)];
/// Rear rim of the black frame, from the middle outwards: at the inner end of the openings it stands 7 mm over the painted lip,
/// at the outer end level with it, so a black strip shows between paint and carbon (V5, T1, Y, H1).
const RIM: [Vec3; 3] = [p(0.0, 0.9050, -1.7400), p(0.1635, 0.8972, -1.7670), p(0.5230, 0.8670, -1.9310)];
/// From the lip's edge to that rim, near the middle and at the outer end.
const LIP_GAP: [f32; 2] = [0.0090, 0.0090];
/// Width of the rubber in that gap.
const BEAD: f32 = 0.0042;

/// Tray under an opening of the frame: overlap with the frame, start below its face, slit left open in front, depth of the
/// floor below the rear edge, width of a side wall, roundness of the folds as a share of it, and thickness.
const LAP: f32 = 0.0030;
const BELOW: f32 = 0.0040;
const SLIT: f32 = 0.0220;
const DEEP: f32 = 0.0060;
const WALL: f32 = 0.0240;
const FOLD: f32 = 0.10;
const SHEET: f32 = 0.0022;

pub fn build(m: &mut MeshBuffer, cage: &Anchors) {
    rear_frame(m, cage);
}

/// Height of the side rail's ledge.
pub fn rail(z: f32) -> f32 {
    let i = (1..RAIL.len() - 1).find(|&i| z <= RAIL[i].0).unwrap_or(RAIL.len() - 1);
    let (a, b) = (RAIL[i - 1], RAIL[i]);
    a.1 + (b.1 - a.1) * (z - a.0) / (b.0 - a.0)
}

/// Point at a fraction of a polyline's length.
pub fn along(path: &[Vec3], t: f32) -> Vec3 {
    let total: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = t.clamp(0.0, 1.0) * total;
    for w in path.windows(2) {
        let d = w[0].distance(w[1]);
        if left <= d {
            return w[0].lerp(w[1], if d > 0.0 { left / d } else { 0.0 });
        }
        left -= d;
    }
    *path.last().unwrap()
}

/// Edges of the panel over the two rear slits, left side: inner end, bend, outer end.
pub fn louvres(cage: &Anchors) -> [[Vec3; 3]; 2] {
    [cage.all(["y2i", "y2b", "y2o"]), cage.all(["y3i", "y3b", "y3o"])]
}

/// Floor of an opening. On the car nobody looks down through the frame: the carbon falls from its rear edge and from both sides
/// to a nearly level floor, and the air passes through a slit under the edge of the painted panel (five photographs). Without
/// it the painted flange of the lip (panel.rs) shows from above.
fn tray(m: &mut MeshBuffer, surface: &Patch, hole: &[Vec2]) {
    const N: usize = 80;
    const ROWS: usize = 32;
    let (x0, x1) = hole.iter().fold((9.0f32, -9.0f32), |b, q| (b.0.min(q.x), b.1.max(q.x)));
    // Where the hole starts and ends at an x: rear and front, as the frame's own y (backwards).
    let span = |x: f32| {
        let x = x.clamp(x0 + 0.0005, x1 - 0.0005);
        let sides = (0..hole.len()).map(|i| (hole[i], hole[(i + 1) % hole.len()]));
        let cuts = sides.filter(|(a, b)| (a.x - x) * (b.x - x) <= 0.0 && a.x != b.x).map(|(a, b)| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x));
        cuts.fold((-9.0f32, 9.0f32), |b, y| (b.0.max(y), b.1.min(y)))
    };
    // Flat faces with tight folds between them: a soft wall mirrors every lamp as a loop.
    let fold = |t: f32| if t < 1.0 - FOLD { t.max(0.0) } else if t < 1.0 + FOLD { t - (t - 1.0 + FOLD).powi(2) / (4.0 * FOLD) } else { 1.0 };
    let top = |i: usize, j: usize| {
        let x = x0 - LAP + (x1 - x0 + 2.0 * LAP) * i as f32 / N as f32;
        let (rear, front) = span(x);
        let t = j as f32 / ROWS as f32;
        let y = rear + LAP - (rear + LAP - front - SLIT).max(0.004) * t;
        let q = surface.map(p(x, y, -BELOW));
        // How far the floor lies under the frame's own surface, which climbs towards the front.
        let deep = (q.y - surface.map(p(x, rear, 0.0)).y).max(0.0) + DEEP * fold((rear - y) / 0.008);
        let side = fold((x - x0) / WALL) * fold((x1 - x) / WALL);
        q - Vec3::Y * (deep * side)
    };
    let point = |i: usize, k: usize| if k <= ROWS { top(i, k) } else { top(i, 2 * ROWS + 1 - k) - Vec3::Y * SHEET };
    grid(m, PANEL.with(M::CarbonTwillGloss), N + 1, 2 * ROWS + 2, false, |i, k| {
        let q = point(N - i, k);
        (q, v2(q.x, -q.z))
    });
}

/// Black frame between the deck and the lip, with two openings a side.
fn rear_frame(m: &mut MeshBuffer, cage: &Anchors) {
    let [kr3, kr1, y3e, ye] = cage.all(["kr3", "kr1", "y3e", "ye"]);
    let [lc0, p1, p2] = RIM;
    let g = 0.0030;
    let lip = |x: f32| if x < p1.x { lc0.lerp(p1, x / p1.x) } else { p1.lerp(p2, (x - p1.x) / (p2.x - p1.x)) };
    let edge = |x: f32| if x < y3e.x { kr1.lerp(y3e, (x - kr1.x) / (y3e.x - kr1.x)) } else { y3e.lerp(ye, (x - y3e.x) / (ye.x - y3e.x)) };
    let half = [
        (0.0, lc0.z + LIP_GAP[0]),
        (p1.x, p1.z + LIP_GAP[0]),
        (p2.x - g, p2.z + LIP_GAP[1]),
        (ye.x - g, ye.z - g),
        (y3e.x, y3e.z - g),
        (kr1.x, kr1.z - g),
        (0.0, kr3.z - g),
    ];
    let outline = over(&mirrored(&half));
    let hole = |x0: f32, x1: f32, lean: f32, rear: (f32, f32)| {
        let f = |x: f32| (x, edge(x).z - 0.013);
        let r = |x: f32, d: f32| (x, lip(x).z + d);
        crate::hardware::rounded(&over(&[f(x0), f((x0 + x1) * 0.5), f(x1), r(x1 - lean, rear.1), r(x0 + 0.006, rear.0)]), 0.006, 4)
    };
    let left = [hole(0.200, 0.346, 0.004, (0.031, 0.027)), hole(0.364, 0.490, 0.004, (0.027, 0.019))];
    let holes: Vec<Vec<Vec2>> = left.iter().flat_map(|h| [h.clone(), ccw(h.iter().map(|q| v2(-q.x, q.y)).collect())]).collect();
    let above = from_above();
    let mut fit: Vec<Vec3> = vec![];
    for x in [0.0, 0.10, 0.20, 0.32, 0.43, 0.535] {
        for q in [if x < kr1.x { kr3.lerp(kr1, x / kr1.x) } else { edge(x) }, lip(x)] {
            for s in [-1.0, 1.0] {
                fit.push(p(q.x * s, -q.z, q.y - 0.0045));
            }
        }
    }
    let surface = Patch::through(above, &fit);
    relief(m, PANEL.with(M::CarbonTwillGloss), &surface, &outline, &holes, (-0.0120, 0.0), 0.0016);
    both(m, P::EngineDeck, |m| left.iter().for_each(|h| tray(m, &surface, h)));
    // Rubber on the rim's rear face: the strip is black and shows neither weave nor the lip's painted flange.
    let bead = |x: f32| (x, lip(x).z + LIP_GAP[0] - BEAD * 0.5);
    both(m, P::EngineDeck, |m| strip(m, PANEL.with(M::RubberSeal), &surface, &over(&[bead(0.150), bead(0.340), bead(0.512)]), BEAD, (-0.0090, -0.0020)));
    // Pads below that tie it to the last slat and to the glass frame.
    for x in [-0.470, -0.280, -0.095, 0.095, 0.280, 0.470f32] {
        let k = x.abs();
        let front = if k < kr1.x { kr3.lerp(kr1, k / kr1.x) } else { edge(k) };
        let away = (lip(k) - front).normalize();
        let c = (front + away * 0.0030) * p(x.signum(), 1.0, 1.0);
        let along = away.with_x(0.0).normalize();
        let n = along.cross(-Vec3::X).normalize();
        let n = if n.y < 0.0 { -n } else { n };
        bevel_box(m, PANEL.with(M::SatinBlackPlastic), crate::hardware::frame(c - n * 0.0170, n, along), p(0.0260, 0.0340, 0.0060), 0.0008);
    }
}
