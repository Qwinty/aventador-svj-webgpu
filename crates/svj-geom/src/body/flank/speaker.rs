//! Speaker panel over the lower front of the door card, its grille and its badge. Shapes from a view
//! square to the open door. Places are (z, how far under the foot of the window).
use super::super::{sheet::Sheet, solid::{Honeycomb, Plane}};
use super::door::{belt, card_foot, mix};
use super::kit::{Anchors, Field};
use super::trim::{decal, dense};
use crate::engine_bay::loft::Facets;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Quat, Vec2, Vec3};
use svj_core::vertex::oct_encode;
use svj_core::{MaterialId as M, PartId as P};

/// Upper edge, from the foot of the card at the rear up under the armrest and on to the nose.
const EDGE: [(f32, f32); 6] = [(0.175, 0.3360), (0.445, 0.1840), (0.475, 0.1690), (0.505, 0.1580), (0.620, 0.1200), (0.728, 0.0850)];
const GRILLE: [(f32, f32); 8] = [(0.405, 0.2300), (0.505, 0.1760), (0.615, 0.1380), (0.694, 0.1130), (0.704, 0.1650), (0.652, 0.2580), (0.600, 0.2860), (0.440, 0.2900)];
/// The badge lies along the foot of the card.
const BADGE_Z: f32 = 0.322;
const BADGE_UP: f32 = 0.0360;

/// `face` is the card. The panel is built on it, everything else on the panel.
pub fn build(m: &mut MeshBuffer, cage: &Anchors, face: &Field) {
    let s = |mat| Surf::new(mat, P::DoorL);
    let spot = |z: f32, drop: f32| Vec3::new(0.0, belt(cage, z).1 - drop, z);
    let edge = |z: f32| {
        let i = EDGE.windows(2).position(|w| z <= w[1].0).unwrap_or(EDGE.len() - 2);
        let (a, b) = (EDGE[i], EDGE[i + 1]);
        mix(a.1, b.1, (z - a.0) / (b.0 - a.0))
    };
    let (from, to) = (EDGE[0].0, EDGE[EDGE.len() - 1].0);
    let rows: Vec<Vec<Vec3>> = (0..=30)
        .map(|i| {
            let z = mix(from, to, i as f32 / 30.0);
            let (a, b) = (edge(z), card_foot(z) - 0.0100);
            (0..=6).map(|j| { let c = face.on(spot(z, mix(a, b, j as f32 / 6.0))); c.p + c.n * 0.0042 }).collect()
        })
        .collect();
    let sheet = Sheet::new(s(M::SatinBlackPlastic), &rows, Facets { ru: 0.006, rv: 0.006, step: 0.014 }, 0.0050, -Vec3::X);
    let skin = Field::new(&sheet.mesh, Vec3::X, |_, _| true);
    sheet.add(m);

    // Drawn flat with x along the car and y up, seen from the cabin.
    let flat: Vec<(Vec2, f32)> = GRILLE.iter().map(|&(z, drop)| (v2(z, spot(z, drop).y), 0.012)).collect();
    let mut outline = fillet(&flat, 5, true);
    if area(&outline) < 0.0 {
        outline.reverse();
    }
    let on = |q: Vec2| skin.on(Vec3::new(0.0, q.y, q.x));
    let up = |q: Vec3, lift: f32| { let c = on(v2(q.x, q.y)); c.p + c.n * (q.z + lift) };
    decal(m, s(M::MatteBlackCavity), &outline, |q| { let c = on(q); (c.p + c.n * 0.0004, c.n) });
    extrude_warped(m, s(M::SatinBlackPlastic), &dense(&offset(&outline, 0.0030)), &[dense(&outline)], 0.0026, 0.0006, 1, |q| up(q, -0.0004));
    let plane = Plane { o: Vec3::ZERO, u: Vec3::Z, v: Vec3::Y, n: -Vec3::X };
    let mut mesh = MeshBuffer::default();
    let hem: Vec<Vec3> = outline.iter().map(|q| Vec3::new(0.0, q.y, q.x)).collect();
    Honeycomb { pitch: 0.0058, bar: 0.0018, depth: 0.0012 }.build(&mut mesh, plane, &hem, M::MeshGrille, P::DoorL);
    for v in &mut mesh.vertices {
        let [h, y, z] = v.position;
        let c = on(v2(z, y));
        let turn = Quat::from_rotation_arc(-Vec3::X, c.n);
        let (n, t) = (turn * v.n(), turn * v.t());
        v.position = (c.p + c.n * (0.0018 - h)).to_array();
        v.normal = oct_encode(n);
        v.tangent = oct_encode(t);
    }
    m.append(&mesh, Mat4::IDENTITY);
}

/// Bright badge on the panel of each door. Its name must not be mirrored; the trace beside it always
/// points to the nose.
pub fn badges(m: &mut MeshBuffer, cage: &Anchors) {
    let face = Field::new(m, Vec3::X, |p, mat| p == P::DoorL && mat == M::SatinBlackPlastic);
    let at = |z: f32| face.on(Vec3::new(0.0, belt(cage, z).1 - card_foot(z) + BADGE_UP, z));
    let c = at(BADGE_Z);
    let ahead = (at(BADGE_Z + 0.050).p - at(BADGE_Z - 0.050).p).normalize();
    let n = (c.n - ahead * ahead.dot(c.n)).normalize();
    let above = ahead.cross(n) * -1.0;
    let above = above * above.y.signum();
    // Flat, so it stands on the highest point under it.
    let lift = (0..=12).flat_map(|i| [-0.009f32, 0.009].map(|y| (i as f32 / 6.0 - 1.0, y))).map(|(x, y)| (face.on(c.p + ahead * x * 0.062 + above * y).p - c.p).dot(n)).fold(0.0, f32::max);
    let trace = |w: f32| -> Vec<Vec2> {
        let p = [(0.0280, 0.0), (0.0335, 0.0), (0.0375, -0.0062), (0.0430, 0.0064), (0.0470, -0.0036), (0.0500, 0.0), (0.0560, 0.0)];
        p.iter().map(|&(x, y)| v2(x, y - w)).chain(p.iter().rev().map(|&(x, y)| v2(x, y + w))).collect()
    };
    for (side, part) in [(1.0f32, P::DoorL), (-1.0, P::DoorR)] {
        let turn = Vec3::new(side, 1.0, 1.0);
        // The reader's right: towards the nose on the left door, towards the tail on the right one.
        let frame = |z: f32| Mat4::from_cols((ahead * turn * side).extend(0.0), (above * turn).extend(0.0), (n * turn).extend(0.0), ((c.p + n * (lift + z)) * turn).extend(1.0));
        let flip = |p: Vec<Vec2>| -> Vec<Vec2> { if side > 0.0 { p } else { p.into_iter().rev().map(|q| v2(-q.x, q.y)).collect() } };
        let s = |mat| Surf::new(mat, part);
        let shape = |d: f32| flip(offset(&[v2(-0.0640, -0.0020), v2(-0.0550, -0.0100), v2(0.0570, -0.0100), v2(0.0640, 0.0020), v2(0.0550, 0.0100), v2(-0.0570, 0.0100)], d));
        extrude(m, s(M::Chrome), frame(-0.0020), &shape(0.0), &[], 0.0044, 0.0008);
        extrude(m, s(M::AluminumMachined), frame(0.0022), &shape(-0.0022), &[], 0.0004, 0.0001);
        extrude(m, s(M::PlaqueInk), frame(0.0023), &flip(trace(0.0013)), &[], 0.0007, 0.0001);
        text(m, s(M::PlaqueInk), frame(0.0023) * Mat4::from_translation(Vec3::new(-0.0140 * side, 0.0, 0.0)), "SENSONUM", &TextStyle { tracking: 0.30, ..TextStyle::block(0.0072, 0.0007) });
    }
}
