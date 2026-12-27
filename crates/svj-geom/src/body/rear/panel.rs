//! What the painted lip has under the engine cover: ahead of its visible edge the sheet folds down
//! and runs on to a wavy front edge that carries the rubber stops, and beside the fin it ends in a
//! small clip tab. Solved from four photographs with the cover off.
use super::super::solid::both;
use super::super::trace::Trace;
use super::kit::*;
use crate::hardware::{bend, bevel_box, frame, grid, lathe, pin, Surf};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::ALA_REAR_L;
use svj_core::{MaterialId as M, PartId as P};

const PAINT: Surf = Surf::new(M::BodyPaint, P::ShellStatic);
const DARK: Surf = PAINT.with(M::SatinBlackPlastic);

/// Front edge of the flange, left side, from the tail lamp's corner inwards.
const EDGE: [Vec3; 18] = [
    p(0.5900, 0.8480, -1.9060), p(0.5760, 0.8470, -1.8860), p(0.5420, 0.8460, -1.8840), p(0.5240, 0.8440, -1.8900), p(0.4850, 0.8410, -1.8500), p(0.4430, 0.8420, -1.8220),
    p(0.3930, 0.8450, -1.8020), p(0.3720, 0.8500, -1.7940), p(0.3420, 0.8540, -1.7310), p(0.3230, 0.8540, -1.7380), p(0.3040, 0.8520, -1.7180), p(0.2600, 0.8515, -1.7060),
    p(0.2460, 0.8530, -1.6940), p(0.2070, 0.8660, -1.7240), p(0.1500, 0.8720, -1.7380), p(0.1330, 0.8700, -1.7540), p(0.1240, 0.8780, -1.7610), p(0.1160, 0.8890, -1.7660),
];
const CORNER: f32 = 0.0060;
const STEP: f32 = 0.0040;
/// The fold stays this far below the visible edge, clear of the cover's black frame.
const DROP: f32 = 0.0260;
/// Further in there is no frame above the flange, and it rises to the lip.
const RISE: (f32, f32) = (0.1180, 0.1340);
/// From the visible edge to the foot of the fold.
const FOLD: f32 = 0.0120;
const SHEET: f32 = 0.0026;
const ROUND: f32 = 0.0013;
/// Front edge beside the fin, from the end of the flange to the middle.
const NOTCH: [(f32, f32); 6] = [(0.1180, -1.7700), (0.1040, -1.7850), (0.0720, -1.8060), (0.0420, -1.8290), (0.0200, -1.8380), (0.0, -1.8380)];
/// Rubber stops: under the frame, and at the outer corner.
const STOPS: [(f32, f32); 2] = [(0.2870, -1.7330), (0.5230, -1.9010)];
const CUP: f32 = 0.0066;
/// Half width and z range of the clip tab, and its height over the paint.
const TAB: (f32, f32, f32, f32) = (0.0215, -1.8160, -1.8470, 0.0110);

pub fn build(m: &mut MeshBuffer, body: &Trace, shell: usize) {
    let lip = Lip::new(m, shell);
    flange(m, &lip);
    notch(m, body, shell);
    both(m, P::ShellStatic, |m| STOPS.iter().for_each(|&(x, z)| stop(m, x, z)));
    flap_box(m);
}

/// Visible front edge of the painted lip, read from the finished surface.
struct Lip(Vec<[Vec3; 3]>);

impl Lip {
    fn new(m: &MeshBuffer, shell: usize) -> Lip {
        let near = |q: &Vec3| q.x > 0.08 && q.x < 0.64 && q.y > 0.84 && q.y < 0.93 && q.z < -1.70 && q.z > -1.98;
        let paint = |i: u32| m.vertices[i as usize].part() == P::ShellStatic && m.vertices[i as usize].material() == M::BodyPaint as u32;
        let tris = m.indices[..shell].chunks_exact(3).filter(|t| paint(t[0])).map(|t| [0, 1, 2].map(|k| m.vertices[t[k] as usize].pos()));
        Lip(tris.filter(|t| t.iter().all(near) && (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero().y > 0.5).collect())
    }

    fn at(&self, x: f32) -> Vec3 {
        let sides = self.0.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]);
        let cuts = sides.filter(|(a, b)| (a.x - x) * (b.x - x) <= 0.0 && a.x != b.x).map(|(a, b)| a.lerp(b, (x - a.x) / (b.x - a.x)));
        cuts.max_by(|a, b| a.z.total_cmp(&b.z)).expect("the lip has no front edge here")
    }
}

fn ease(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Height of the seat of a stop: the edge's own height there.
fn seat(x: f32) -> f32 {
    let i = (1..EDGE.len() - 1).find(|&i| EDGE[i].x <= x).unwrap_or(EDGE.len() - 1);
    let (a, b) = (EDGE[i - 1], EDGE[i]);
    a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x)
}

fn flange(m: &mut MeshBuffer, lip: &Lip) {
    let mut edge = vec![EDGE[0]];
    for w in bend(&EDGE, CORNER, 5).windows(2) {
        let k = (w[0].distance(w[1]) / STEP).ceil().max(1.0) as usize;
        edge.extend((1..=k).map(|i| w[0].lerp(w[1], i as f32 / k as f32)));
    }
    let crest: Vec<Vec3> = edge.iter().map(|q| lip.at(q.x)).collect();
    const TURN: usize = 8;
    const FLAT: usize = 12;
    // Points of the outer face from the lip's edge over the fold to the front edge.
    let face = |i: usize, j: usize| -> Vec3 {
        let (c, e) = (crest[i], edge[i]);
        let reach = FOLD.min(0.6 * (e.z - c.z)).max(0.0008);
        let foot = p(c.x, c.y - DROP * ease(RISE.0, RISE.1, c.x) - 0.0006, c.z + reach);
        let start = p(c.x, c.y - 0.0030 * ease(RISE.0 - 0.004, RISE.0 + 0.008, c.x), c.z + 0.0008);
        if j <= TURN {
            let t = j as f32 / TURN as f32;
            let knee = p(c.x, foot.y + (start.y - foot.y) * 0.12, start.z + reach * 0.20);
            return start.lerp(knee, t).lerp(knee.lerp(foot, t), t);
        }
        let q = foot.lerp(e, (j - TURN) as f32 / FLAT as f32);
        // Level seats round the stops, and a soft bead between fold and edge.
        let level = STOPS.iter().map(|s| (1.0 - ease(0.0190, 0.0330, (q.x - s.0).hypot(q.z - s.1)), seat(s.0))).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        q.with_y(q.y + (level.1 - 0.0015 - q.y) * level.0)
    };
    let n = edge.len();
    let rows = TURN + FLAT + 1;
    let faces: Vec<Vec<Vec3>> = (0..rows).map(|j| (0..n).map(|i| face(i, j)).collect()).collect();
    // Outwards along the sheet at the front edge.
    let out: Vec<Vec3> = (0..n)
        .map(|i| {
            let along = (edge[(i + 1).min(n - 1)] - edge[i.saturating_sub(1)]).with_y(0.0).normalize();
            let side = p(along.z, 0.0, -along.x);
            if side.z < 0.0 { -side } else { side }
        })
        .collect();
    let normal = |i: usize, j: usize| {
        let a = faces[j][(i + 1).min(n - 1)] - faces[j][i.saturating_sub(1)];
        let b = faces[(j + 1).min(rows - 1)][i] - faces[j.saturating_sub(1)][i];
        let v = a.cross(b).normalize_or(Vec3::Y);
        if v.y < 0.0 { -v } else { v }
    };
    // Closed section: outer face, rolled front edge, inner face back to the lip.
    let mut section: Vec<Vec<Vec3>> = faces.clone();
    for k in 1..=4 {
        let a = std::f32::consts::PI * k as f32 / 4.0;
        section.push((0..n).map(|i| faces[rows - 1][i] + out[i] * (ROUND * a.sin()) - Vec3::Y * (ROUND * (1.0 - a.cos()))).collect());
    }
    section.extend((0..rows - 1).rev().map(|j| (0..n).map(|i| faces[j][i] - normal(i, j) * SHEET).collect()));
    let k = section.len();
    let mut far = vec![0.0; k];
    for j in 1..k {
        far[j] = far[j - 1] + section[j][n / 2].distance(section[j - 1][n / 2]);
    }
    both(m, P::ShellStatic, |m| grid(m, PAINT, k, n, false, |j, i| (section[j][i], v2(section[j][i].x, far[j]))));
}

/// The lip ends further back beside the fin; there it turns down, with the clip tab in the middle.
fn notch(m: &mut MeshBuffer, body: &Trace, shell: usize) {
    let half: Vec<Vec3> = bend(&NOTCH.map(|(x, z)| p(x, 0.0, z)), 0.0080, 4);
    let mut line = vec![half[0]];
    for w in half.windows(2) {
        let k = (w[0].distance(w[1]) / 0.006).ceil().max(1.0) as usize;
        line.extend((1..=k).map(|i| w[0].lerp(w[1], i as f32 / k as f32)));
    }
    let on_paint: Vec<Vec3> = line.iter().map(|q| body.along(q.with_y(1.3), -Vec3::Y)).collect();
    // Convex pieces, each cut out of the shell's own lip at the start of the index buffer.
    let piece = |side: f32, w: &[Vec3]| over(&[(w[0].x * side, -1.7200), (w[1].x * side, -1.7200), (w[1].x * side, w[1].z), (w[0].x * side, w[0].z)]);
    let pieces: Vec<Vec<Vec2>> = [1.0f32, -1.0].iter().flat_map(|&side| line.windows(2).map(move |w| piece(side, w))).collect();
    cuts(m, 0..shell, from_above(), &pieces, (0.83, 0.96));
    let n = line.len();
    let ahead: Vec<Vec3> = (0..n)
        .map(|i| {
            let along = (line[(i + 1).min(n - 1)] - line[i.saturating_sub(1)]).normalize();
            let side = p(along.z, 0.0, -along.x);
            if side.z < 0.0 { -side } else { side }
        })
        .collect();
    let rows = [(-0.0004, 0.0), (0.0007, -0.0003), (0.0013, -0.0013), (0.0015, -0.0030), (0.0015, -0.0110)];
    both(m, P::ShellStatic, |m| {
        grid(m, PAINT, rows.len(), n, false, |j, i| {
            let (d, h) = rows[j];
            (on_paint[i] + ahead[i] * d + Vec3::Y * h, v2(on_paint[i].x, h))
        })
    });
    let (w, front, rear, high) = TAB;
    let top = body.along(p(0.0, 1.3, rear), -Vec3::Y).y.max(body.along(p(0.0, 1.3, -1.8395), -Vec3::Y).y) + high;
    let c = p(0.0, top - 0.0110, (front + rear) * 0.5);
    bevel_box(m, PAINT, Mat4::from_translation(c), p(w * 2.0, 0.0220, front - rear), 0.0040);
    pin(m, DARK.with(M::RubberSeal), frame(p(0.0, top - 0.0004, c.z + 0.0020), Vec3::Y, Vec3::Z), 0.0062, 0.0024, 0.0008, 24);
}

/// Rubber cup on the flange.
fn stop(m: &mut MeshBuffer, x: f32, z: f32) {
    let cup = [v2(0.0158, 0.0), v2(0.0158, 0.0050), v2(0.0146, CUP), v2(0.0128, CUP), v2(0.0114, 0.0052), v2(0.0104, 0.0026), v2(0.0, 0.0022)];
    lathe(m, DARK.with(M::RubberSeal), frame(p(x, seat(x) - 0.0017, z), Vec3::Y, Vec3::Z), &cup, 40);
}

/// The outer stop, where a foot of the cover stands: x, z and the height of the cup's rim. Above the
/// inner one is an opening of the cover's frame.
pub fn corner_stop() -> (f32, f32, f32) {
    let (x, z) = STOPS[1];
    (x, z, seat(x) - 0.0017 + CUP)
}

/// Channel of the ALA flaps under the foot of the fin, open to the front.
fn flap_box(m: &mut MeshBuffer) {
    let h = ALA_REAR_L.pivot;
    let (w, front, rear) = (0.0965, h.z + 0.0060, h.z - 0.0640);
    let (top, low, mid) = (h.y + 0.0080, h.y - 0.0470, (front + rear) * 0.5);
    let plate = |m: &mut MeshBuffer, c: Vec3, size: Vec3| bevel_box(m, DARK, Mat4::from_translation(c), size, 0.0006);
    plate(m, p(0.0, low - 0.0010, mid), p(w * 2.0 + 0.0040, 0.0020, front - rear));
    for x in [-w - 0.0010, w + 0.0010] {
        plate(m, p(x, (top + low) * 0.5, mid), p(0.0020, top - low, front - rear));
    }
    plate(m, p(0.0, (top + low) * 0.5, rear - 0.0010), p(w * 2.0 + 0.0040, top - low, 0.0020));
    plate(m, p(0.0, (top + low) * 0.5, mid), p(0.0050, top - low, front - rear - 0.0020));
}
