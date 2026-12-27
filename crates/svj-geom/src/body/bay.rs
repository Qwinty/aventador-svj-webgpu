//! Painted wall between the roof and the engine bay: the roof edge turns down into an upright panel
//! with the rear window. Solved from four photographs with the engine cover off; the real wall stands
//! 4 cm further forward, where our cabin has its own window frame.
use crate::hardware::{extrude, fillet, frame, grid, hex_bolt, offset, rounded, Surf};
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;
use svj_core::{MaterialId as M, PartId as P};

const PAINT: Surf = Surf::new(M::BodyPaint, P::ShellStatic);
const DARK: Surf = PAINT.with(M::SatinBlackPlastic);

const fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// Rear face of the wall and its thickness. The brace's tubes meet it right beside the window, as on the car.
const WALL_Z: f32 = -0.5850;
const SHEET: f32 = 0.0060;
/// Half of the wall from the middle of its upper edge down to its foot.
const WALL: [Vec2; 4] = [v2(0.0, 1.0350), v2(0.3000, 1.0350), v2(0.5200, 1.0350), v2(0.5200, 0.8580)];
const WINDOW: [Vec2; 4] = [v2(-0.3560, 0.8780), v2(0.3560, 0.8780), v2(0.3500, 1.0220), v2(-0.3500, 1.0220)];
/// Rear face of the cabin's window frame (cockpit/trim.rs).
const CABIN_Z: f32 = -0.5705;
/// Where a brace tube meets the wall: middle, direction from there into the bay, half axes of the slanting cut.
const TUBE: Vec2 = v2(0.4060, 0.9130);
const TUBE_DIR: Vec3 = Vec3::new(-0.6860, -0.0380, -0.7270);
const TUBE_R: f32 = 0.0205;
const TUBE_CUT: Vec2 = v2(0.0300, 0.0218);
/// Depth of the glass behind the wall's face.
const GLASS: f32 = 0.0085;

/// Lowest point of the roof's turned-down edge, from the panel's edge.
const FOLD: Vec2 = v2(-0.0012, 0.0036);
/// Half width of the ceiling; the haunches take over there.
const CEILING_X: f32 = 0.5400;

/// `shell`: indices of the finished master surface.
pub fn build(m: &mut MeshBuffer, shell: usize) {
    let edge = RoofEdge::new(m, shell);
    ceiling(m, &edge);
    wall(m);
    window(m);
}

/// Rear edge of the roof panel, read from the finished surface.
struct RoofEdge(Vec<[Vec3; 3]>);

impl RoofEdge {
    fn new(m: &MeshBuffer, shell: usize) -> RoofEdge {
        let near = |p: &Vec3| p.x.abs() < 0.56 && p.y > 1.05 && p.z < -0.50 && p.z > -0.73;
        let paint = |i: u32| m.vertices[i as usize].part() == P::ShellStatic && m.vertices[i as usize].material() == M::BodyPaint as u32;
        let tris = m.indices[..shell].chunks_exact(3).filter(|t| paint(t[0])).map(|t| [0, 1, 2].map(|k| m.vertices[t[k] as usize].pos()));
        RoofEdge(tris.filter(|t| t.iter().all(near) && (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero().y > 0.5).collect())
    }

    fn at(&self, x: f32) -> Vec3 {
        let sides = self.0.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]);
        let cuts = sides.filter(|(a, b)| (a.x - x) * (b.x - x) <= 0.0 && a.x != b.x).map(|(a, b)| a.lerp(b, (x - a.x) / (b.x - a.x)));
        cuts.min_by(|a, b| a.z.total_cmp(&b.z)).expect("the roof has no rear edge here")
    }
}

/// Upper edge of the wall, running on to the side.
fn wall_top(x: f32) -> f32 {
    let (a, b) = (WALL[1], WALL[2]);
    a.y + (b.y - a.y) * ((x.abs() - a.x) / (b.x - a.x)).max(0.0)
}

/// From the foot of the turned-down edge forward to the top of the wall, in one bend.
fn ceiling(m: &mut MeshBuffer, edge: &RoofEdge) {
    const HALF: usize = 48;
    const ROWS: usize = 9;
    grid(m, PAINT, HALF * 2 + 1, ROWS, false, |i, j| {
        // The very middle lies on the seam of the two halves.
        let x = CEILING_X * (i as f32 / HALF as f32 - 1.0);
        let e = edge.at(if x == 0.0 { 1.0e-4 } else { x });
        let a = Vec3::new(x, e.y - FOLD.y, e.z + FOLD.x);
        let b = Vec3::new(x, wall_top(x), WALL_Z + SHEET * 0.5);
        let bend = a.lerp(b, 0.25) - Vec3::Y * 0.0100;
        let t = j as f32 / (ROWS - 1) as f32;
        let p = a.lerp(bend, t).lerp(bend.lerp(b, t), t);
        (p, Vec2::new(x, a.distance(p)))
    });
}

fn rect_at(c: Vec2, half: Vec2) -> [Vec2; 4] {
    [v2(-1.0, -1.0), v2(1.0, -1.0), v2(1.0, 1.0), v2(-1.0, 1.0)].map(|k| c + k * half)
}

fn ellipse(c: Vec2, half: Vec2) -> Vec<Vec2> {
    (0..48).map(|k| c + Vec2::from_angle(TAU * k as f32 / 48.0) * half).collect()
}

/// The left foil. Its opening for the tube reaches past the edge beside the window, so it is a bay in the outline, not a
/// hole; the collar covers the tips.
fn foil() -> Vec<Vec2> {
    const X: [f32; 2] = [0.3740, 0.5000];
    const Y: [f32; 2] = [0.8605, 0.9440];
    const ARC: usize = 40;
    let half = TUBE_CUT + 0.0060;
    let open = ((X[0] - TUBE.x) / half.x).acos();
    let corners = [v2(X[0], Y[0]), v2(X[1], Y[0]), v2(X[1], Y[1]), v2(X[0], Y[1])].map(|q| (q, 0.0100));
    let bay = (0..=ARC).map(|i| (TUBE + Vec2::from_angle(open * (1.0 - 2.0 * i as f32 / ARC as f32)) * half, 0.0));
    fillet(&corners.into_iter().chain(bay).collect::<Vec<_>>(), 4, true)
}

fn wall(m: &mut MeshBuffer) {
    let half = &WALL[1..];
    let outline: Vec<Vec2> = half.iter().rev().copied().chain(half.iter().map(|q| v2(-q.x, q.y))).collect();
    // Seen from the back, so that heights along the normal point rearwards.
    let back = |z: f32| frame(Vec3::Z * z, -Vec3::Z, Vec3::Y);
    let tubes = [1.0f32, -1.0].map(|side| v2(TUBE.x * side, TUBE.y));
    let window = rounded(&WINDOW, 0.0300, 8);
    extrude(m, PAINT, back(WALL_Z + SHEET), &outline, &[window.clone()], SHEET, 0.0025);
    // Broad rounded bead round the window. Its bevels must stay under half its width, or the window is painted over.
    extrude(m, PAINT, back(WALL_Z + 0.0020), &offset(&window, 0.0150), &[offset(&window, 0.0004)], 0.0125, 0.0058);
    // Plates with two zinc screws that tie the side rails to the wall's upper corners.
    for side in [1.0f32, -1.0] {
        let c = v2(0.4720 * side, 0.9880);
        extrude(m, DARK, back(WALL_Z + 0.0004), &rounded(&rect_at(c, v2(0.0180, 0.0290)), 0.0050, 3), &[], 0.0040, 0.0009);
        for dy in [-0.0145, 0.0145] {
            let at = frame(Vec3::new(c.x, c.y + dy, WALL_Z - 0.0034), -Vec3::Z, Vec3::Y);
            hex_bolt(m, PAINT.with(M::HardwareZinc), at, 0.0100, true);
        }
    }
    for (c, side) in tubes.into_iter().zip([1.0f32, -1.0]) {
        // Welded collar, and the foil that covers the wall's lower corner round it.
        extrude(m, PAINT, back(WALL_Z + 0.0005), &ellipse(c, TUBE_CUT + 0.0075), &[ellipse(c, TUBE_CUT)], 0.0055, 0.0022);
        extrude(m, PAINT.with(M::AluminumForged), back(WALL_Z + 0.0003), &foil().iter().map(|q| v2(q.x * side, q.y)).collect::<Vec<_>>(), &[], 0.0013, 0.0005);
        // The tube ends square; a black boot closes the wedge between its end and the wall.
        let dir = Vec3::new(TUBE_DIR.x * side, TUBE_DIR.y, TUBE_DIR.z).normalize();
        let (u, v) = dir.any_orthonormal_pair();
        let foot = c.extend(WALL_Z + 0.0010);
        grid(m, DARK, 40, 4, true, |i, j| {
            let a = Vec2::from_angle(TAU * i as f32 / 40.0);
            let round = |r: f32| foot + (u * a.x + v * a.y) * r;
            let q = match j {
                // On the wall's plane, along the tube.
                0 => round(TUBE_R + 0.0030) - dir * ((round(TUBE_R + 0.0030).z - foot.z) / dir.z),
                1 => round(TUBE_R + 0.0030) + dir * 0.0330,
                2 => round(TUBE_R + 0.0020) + dir * 0.0345,
                _ => round(TUBE_R - 0.0004) + dir * 0.0345,
            };
            (q, v2(i as f32 * 0.0035, j as f32 * 0.02))
        });
    }
}

/// Pane with its black border, and the dark shaft between the wall and the window of the cabin.
fn window(m: &mut MeshBuffer) {
    let back = |z: f32| frame(Vec3::Z * z, -Vec3::Z, Vec3::Y);
    let near = rounded(&WINDOW, 0.0300, 8);
    let n = near.len();
    grid(m, DARK, n, 2, true, |i, j| {
        let (q, z) = if j == 0 { (offset(&near, 0.0002)[i % n], WALL_Z + SHEET - 0.0005) } else { (offset(&near, 0.0002)[i % n], CABIN_Z) };
        (q.extend(z), v2(i as f32 * 0.02, z))
    });
    let pane = offset(&near, 0.0080);
    extrude(m, Surf::new(M::EngineGlass, P::GlazingStatic), back(WALL_Z + GLASS + 0.0040), &pane, &[], 0.0040, 0.0);
    extrude(m, Surf::new(M::GlossBlack, P::GlazingStatic), back(WALL_Z + GLASS - 0.0002), &pane, &[offset(&near, -0.0100)], 0.0010, 0.0);
}
