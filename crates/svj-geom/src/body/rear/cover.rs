//! What holds the engine cover, after video frames of five cars: two sprung forks under the roof
//! edge, catches on the side rails, feet for the rubber stops of the lip (panel.rs). And the cover's underside:
//! ribs behind the louvres, side members, bracing round the glass, edge seal.
use super::super::solid::both;
use super::super::trace::Trace;
use super::deck::{along, louvres, rail, PANEL};
use super::kit::*;
use crate::hardware::{bend, bevel_box, extrude, fillet, frame, lathe, pin, rect, shift, sweep, torx_bolt, tube, Surf};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::{MaterialId as M, PartId as P};

const FIXED: Surf = Surf::new(M::SatinBlackPlastic, P::ShellStatic);
/// Lighter than the black parts around it, on both cars photographed.
const CASTING: Surf = FIXED.with(M::SatinGreyPlastic);
const INNER: Surf = PANEL.with(M::SatinBlackPlastic);

/// From the skin to the panel's inner skin.
const SKIN: f32 = 0.0090;
/// Middle of a fork: under the bend of the roof edge. The cover's bar lies in it at this height.
const FORK: Vec3 = p(0.2900, 1.0560, -0.6240);
/// Brackets of the bar, from the middle of the fork.
const BAR_ARMS: f32 = 0.0205;
/// Catches on the ledge of the side rails: their z, the rear one at the slot in the rail.
const CATCHES: [f32; 2] = [-1.1050, -1.5000];
const CATCH_X: f32 = 0.5150;
/// From the ledge up to the pin.
const CATCH_RISE: f32 = 0.0125;

pub fn build(m: &mut MeshBuffer, body: &Trace, cage: &Anchors) {
    both(m, P::ShellStatic, fork);
    both(m, P::EngineDeck, |m| fork_bar(m, body));
    both(m, P::ShellStatic, |m| CATCHES.iter().for_each(|&z| catch(m, rail(z) + CATCH_RISE, z)));
    both(m, P::EngineDeck, |m| ribs(m, body, cage));
    centre_beam(m, body);
    let under = underside(m);
    both(m, P::EngineDeck, |m| CATCHES.iter().for_each(|&z| catch_pin(m, &under, rail(z) + CATCH_RISE, z)));
    both(m, P::EngineDeck, |m| foot(m, &under, super::panel::corner_stop()));
}

/// The left half of the cover as built so far, for rays from below.
fn underside(m: &MeshBuffer) -> Trace {
    let own = |t: &&[u32]| m.vertices[t[0] as usize].part() == P::EngineDeck && t.iter().any(|&i| m.vertices[i as usize].pos().x > 0.25);
    Trace::new(&MeshBuffer { vertices: m.vertices.clone(), indices: m.indices.chunks_exact(3).filter(own).flatten().copied().collect() })
}

/// Frame for profiles drawn as (distance rearwards, height), centred on `x`.
fn side_view(x: f32, thickness: f32) -> Mat4 {
    frame(p(x - thickness * 0.5, 0.0, 0.0), Vec3::X, Vec3::Y)
}

/// Sprung fork behind the roof edge, after two cars photographed with the cover off: a black casting, open at the
/// top. High uprights at the plate step down to pockets with a sprung roller each; the rear wall is a W whose peak
/// carries a yellow dot, with an arch below it.
fn fork(m: &mut MeshBuffer) {
    let c = FORK;
    // Seen from behind: metres outboard and up from the middle; `a` runs rearwards.
    let wall = |a: f32| frame(p(c.x, c.y, c.z - a), -Vec3::Z, Vec3::Y);
    let mirrored = |q: &[Vec2]| ccw(q.iter().map(|q| v2(-q.x, q.y)).collect());
    let plate = fillet(&[
        (v2(-0.0620, 0.0335), 0.006), (v2(0.0600, 0.0315), 0.006), (v2(0.0630, 0.0030), 0.008), (v2(0.0400, -0.0180), 0.006),
        (v2(-0.0400, -0.0180), 0.006), (v2(-0.0630, 0.0080), 0.008),
    ], 4, true);
    let back = -0.0255;
    // As deep as the gap to the painted wall.
    extrude(m, FIXED, wall(back - 0.0255), &mirrored(&plate), &[], 0.0255, 0.0010);
    for (dx, dy) in [(-0.0520, 0.0215), (0.0520, 0.0165), (0.0, 0.0020)] {
        let at = wall(back) * Mat4::from_translation(p(-dx, dy, -0.0003));
        pin(m, FIXED.with(M::SteelDark), at, 0.0078, 0.0017, 0.0004, 28);
        torx_bolt(m, FIXED.with(M::SteelDark), shift(at, 0.0, 0.0, 0.0017), 0.0052);
    }
    // Lip from the top of the plate over the pocket, with stiffening ribs.
    bevel_box(m, CASTING, wall(0.0) * Mat4::from_translation(p(0.0, 0.0270, -0.0188)), p(0.0480, 0.0032, 0.0166), 0.0008);
    for x in [-0.0140, 0.0, 0.0140] {
        bevel_box(m, CASTING, wall(0.0) * Mat4::from_translation(p(x, 0.0296, -0.0190)), p(0.0022, 0.0030, 0.0120), 0.0006);
    }
    // Sides: (rearwards, up). The outer cheek stands around the pocket and lets the cover's bar in from above.
    let at = |q: &[(f32, f32, f32)]| ccw(fillet(&q.iter().map(|&(a, b, r)| (v2(-c.z + a, c.y + b), r)).collect::<Vec<_>>(), 3, true));
    let root = back - 0.0015; // let into the plate
    let core = at(&[
        (root, -0.0170, 0.0), (0.0190, -0.0285, 0.003), (0.0190, -0.0135, 0.0), (-0.0040, -0.0135, 0.002), (-0.0075, -0.0020, 0.002), (-0.0110, 0.0010, 0.002),
        (-0.0125, 0.0190, 0.003), (-0.0165, 0.0330, 0.004), (root, 0.0330, 0.0),
    ]);
    let cheek = at(&[
        (root, -0.0170, 0.0), (0.0210, -0.0295, 0.003), (0.0210, -0.0030, 0.002), (0.0130, 0.0035, 0.003), (0.0080, -0.0052, 0.003), (-0.0055, -0.0052, 0.002),
        (-0.0082, 0.0030, 0.002), (-0.0118, 0.0185, 0.003), (-0.0160, 0.0305, 0.004), (root, 0.0305, 0.0),
    ]);
    let rib = at(&[(root, -0.0080, 0.0), (0.0190, -0.0140, 0.0), (0.0190, -0.0085, 0.001), (-0.0050, -0.0085, 0.002), (-0.0095, 0.0060, 0.002), (-0.0132, 0.0215, 0.003), (-0.0165, 0.0300, 0.004), (root, 0.0300, 0.0)]);
    for side in [-1.0, 1.0] {
        let x = |d: f32| c.x + side * d;
        extrude(m, CASTING, side_view(x(0.0325), 0.0070), &core, &[], 0.0070, 0.0014);
        extrude(m, CASTING, side_view(x(0.0372), 0.0036), &cheek, &[], 0.0036, 0.0010);
        extrude(m, CASTING, side_view(x(0.0275), 0.0036), &rib, &[], 0.0036, 0.0010);
        // Roller on its spring pin, whose ends show at the outside.
        let pivot = |d: f32| frame(p(x(d), c.y - 0.0052, c.z - 0.0128), Vec3::X * side, Vec3::Y);
        pin(m, FIXED.with(M::SatinGreyPlastic), pivot(0.0298), 0.0046, 0.0050, 0.0008, 24);
        pin(m, FIXED.with(M::HardwareZinc), pivot(0.0262), 0.0017, 0.0170, 0.0003, 14);
        lathe(m, FIXED.with(M::HardwareZinc), pivot(0.0389), &[v2(0.0, 0.0), v2(0.0030, 0.0), v2(0.0030, 0.0014), v2(0.0024, 0.0020), v2(0.0, 0.0020)], 16);
    }
    // Rear wall. The peak is a thick wedge, thicker than the wall beside it.
    let bridge = fillet(&[
        (v2(-0.0390, -0.0030), 0.0015), (v2(-0.0350, -0.0030), 0.0015), (v2(-0.0280, -0.0112), 0.003), (v2(-0.0168, -0.0112), 0.003), (v2(-0.0078, 0.0125), 0.003), (v2(0.0078, 0.0125), 0.003),
        (v2(0.0168, -0.0112), 0.003), (v2(0.0280, -0.0112), 0.003), (v2(0.0350, -0.0030), 0.0015), (v2(0.0390, -0.0030), 0.0015),
        (v2(0.0375, -0.0310), 0.003), (v2(0.0140, -0.0310), 0.002), (v2(0.0105, -0.0170), 0.006), (v2(-0.0105, -0.0170), 0.006), (v2(-0.0140, -0.0310), 0.002), (v2(-0.0375, -0.0310), 0.003),
    ], 4, true);
    let face = 0.0245;
    extrude(m, CASTING, wall(0.0180), &mirrored(&bridge), &[], face - 0.0180, 0.0014);
    let wedge = fillet(&[(v2(-0.0142, -0.0125), 0.0025), (v2(-0.0066, 0.0110), 0.003), (v2(0.0066, 0.0110), 0.003), (v2(0.0142, -0.0125), 0.0025)], 4, true);
    extrude(m, CASTING, wall(0.0082), &mirrored(&wedge), &[], 0.0110, 0.0014);
    // Boss on the peak and the inspection dot.
    pin(m, CASTING, frame(p(c.x, c.y + 0.0118, c.z - 0.0205), Vec3::Y, Vec3::Z), 0.0032, 0.0018, 0.0005, 20);
    lathe(m, FIXED.with(M::SpringOhlinsYellow), wall(face) * Mat4::from_translation(p(0.0, 0.0022, 0.0)), &[v2(0.0050, 0.0), v2(0.0050, 0.0003), v2(0.0, 0.0003)], 28);
}

/// Bar under the front of the cover that drops into the fork.
fn fork_bar(m: &mut MeshBuffer, body: &Trace) {
    let c = FORK;
    let steel = PANEL.with(M::HardwareBlackOxide);
    pin(m, steel, frame(p(c.x - 0.0390, c.y, c.z), Vec3::X, Vec3::Y), 0.0033, 0.0780, 0.0005, 20);
    let zy = |a: f32, b: f32| v2(-c.z + a, c.y + b);
    for side in [-1.0, 1.0] {
        let x = c.x + side * BAR_ARMS;
        let skin = |a: f32| body.along(p(x, 1.4, c.z - a), -Vec3::Y).y - SKIN + 0.0004 - c.y;
        let arm = [zy(-0.0050, -0.0050), zy(0.0070, -0.0050), zy(0.0560, skin(0.056) - 0.0050), zy(0.0560, skin(0.056)), zy(0.0160, skin(0.016)), zy(0.0060, 0.0050), zy(-0.0050, 0.0050)];
        extrude(m, steel, side_view(x, 0.0040), &ccw(arm.to_vec()), &[], 0.0040, 0.0006);
    }
}

/// Two cheeks on the ledge of the side rail with an open throat. Low: the slat's sheet lies 3 mm above.
fn catch(m: &mut MeshBuffer, y: f32, z: f32) {
    let zy = |a: f32, b: f32| v2(-z + a, y + b);
    let cheek = [
        zy(-0.0190, -CATCH_RISE - 0.0006), zy(0.0190, -CATCH_RISE - 0.0006), zy(0.0190, 0.0030), zy(0.0130, 0.0045), zy(0.0085, 0.0035), zy(0.0085, -0.0040), zy(0.0040, -0.0080), zy(-0.0040, -0.0080), zy(-0.0085, -0.0040),
        zy(-0.0085, 0.0035), zy(-0.0130, 0.0045), zy(-0.0190, 0.0030),
    ];
    let dark = FIXED.with(M::HardwareBlackOxide);
    for x in [CATCH_X - 0.0065, CATCH_X + 0.0065] {
        extrude(m, dark, side_view(x, 0.0026), &ccw(cheek.to_vec()), &[], 0.0026, 0.0005);
    }
    bevel_box(m, dark, Mat4::from_translation(p(CATCH_X, y - CATCH_RISE + 0.0008, z)), p(0.0200, 0.0028, 0.0460), 0.0006);
    pin(m, dark.with(M::HardwareZinc), frame(p(CATCH_X - 0.0100, y - 0.0065, z + 0.0130), Vec3::X, Vec3::Y), 0.0022, 0.0200, 0.0004, 16);
}

/// Blade under the cover with the pin that the catch grips.
fn catch_pin(m: &mut MeshBuffer, under: &Trace, y: f32, z: f32) {
    let steel = PANEL.with(M::HardwareBlackOxide);
    let top = |dz: f32| under.along(p(CATCH_X, y + 0.0060, z + dz), Vec3::Y).y + 0.0006;
    let zy = |a: f32, h: f32| v2(-z + a, h);
    let blade = [zy(-0.0060, y - 0.0050), zy(0.0060, y - 0.0050), zy(0.0060, top(-0.006)), zy(-0.0060, top(0.006))];
    extrude(m, steel, side_view(CATCH_X, 0.0040), &ccw(blade.to_vec()), &[], 0.0040, 0.0006);
    pin(m, steel.with(M::HardwareZinc), frame(p(CATCH_X - 0.0095, y, z), Vec3::X, Vec3::Y), 0.0030, 0.0190, 0.0005, 18);
}

/// Foot of the cover on a rubber stop.
fn foot(m: &mut MeshBuffer, under: &Trace, (x, z, rim): (f32, f32, f32)) {
    let y = rim + 0.0008;
    let top = under.along(p(x, y, z), Vec3::Y).y + 0.0006;
    lathe(m, INNER, frame(p(x, y, z), Vec3::Y, Vec3::Z), &[v2(0.0, 0.0), v2(0.0088, 0.0), v2(0.0096, 0.0008), v2(0.0096, 0.0024), v2(0.0056, 0.0036), v2(0.0056, top - y)], 24);
}

/// Path under the skin through the given (x, z), at `drop` below it.
fn under(body: &Trace, pts: &[(f32, f32)], drop: f32, radius: f32) -> Vec<Vec3> {
    let flat: Vec<Vec3> = bend(&pts.iter().map(|&(x, z)| p(x, 0.0, z)).collect::<Vec<_>>(), radius, 6);
    // Even steps, or the smoothing below would shift the points unevenly.
    let length: f32 = flat.windows(2).map(|w| w[0].distance(w[1])).sum();
    let n = (length / 0.010).round() as usize;
    let out: Vec<Vec3> = (0..=n).map(|k| along(&flat, k as f32 / n as f32)).collect();
    let mut y: Vec<f32> = out.iter().map(|q| body.along(q.with_y(1.4), -Vec3::Y).y).collect();
    // The path crosses the joint between two panels: no step there.
    for _ in 0..40 {
        y = (0..y.len()).map(|i| if i == 0 || i == y.len() - 1 { y[i] } else { (y[i - 1] + 2.0 * y[i] + y[i + 1]) * 0.25 }).collect();
    }
    out.iter().zip(&y).map(|(q, y)| q.with_y(y - drop)).collect()
}

/// Ribs behind the louvres, side members and the seal round the edge, left half.
fn ribs(m: &mut MeshBuffer, body: &Trace, cage: &Anchors) {
    for [i, b, o] in louvres(cage) {
        let run = |q: Vec3, k: f32| q + p(k, -0.0160, 0.0165);
        let path = bend(&[run(i, -0.012), run(b, 0.0), run(o, 0.012)], 0.020, 5);
        sweep(m, INNER, &path, &rect(0.0090, 0.0130, 0.0020), Vec3::Y);
    }
    let member = rect(0.0240, 0.0110, 0.0030);
    let deep = SKIN + 0.0050;
    sweep(m, INNER, &under(body, &[(0.095, -0.992), (0.135, -1.230), (0.168, -1.430), (0.186, -1.520)], deep, 0.05), &rect(0.0160, 0.0110, 0.0030), Vec3::Y);
    sweep(m, INNER, &under(body, &[(0.572, -1.340), (0.583, -1.450), (0.592, -1.600), (0.648, -1.740)], deep, 0.04), &member, Vec3::Y);
    let seal = under(body, &[(0.5620, -1.050), (0.5990, -1.588), (0.7060, -1.716), (0.6880, -1.868), (0.5650, -1.900)], SKIN + 0.0028, 0.012);
    tube(m, PANEL.with(M::RubberSeal), &seal, 0.0042, 14);
}

/// Brace behind the glass, from side to side.
fn centre_beam(m: &mut MeshBuffer, body: &Trace) {
    let path = under(body, &[(0.148, -1.561), (0.0, -1.632), (-0.148, -1.561)], SKIN + 0.0050, 0.02);
    sweep(m, INNER, &path, &rect(0.0200, 0.0110, 0.0030), Vec3::Y);
}
