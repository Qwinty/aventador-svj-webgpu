//! The two name plates: AVENTADOR SVJ low on the rocker, AVENTADOR on the door sill. Letter shapes
//! are measured from a straight view of the sill plate; every car photographed has the same ones.
use super::kit::Field;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::{MaterialId as M, PartId as P};

const PART: P = P::ShellStatic;

/// Cut-out letters of the model name, in units of the letter height, y up from the base line.
pub const NAME: [&[(f32, f32)]; 15] = [
    // A, V
    &[(0.00, 0.0), (0.86, 0.0), (1.644, 0.56), (2.29, 0.0), (3.14, 0.0), (2.077, 1.0), (1.30, 1.0)],
    &[(2.58, 1.0), (3.68, 0.0), (4.38, 0.0), (5.54, 1.0), (4.82, 1.0), (4.08, 0.42), (3.42, 1.0)],
    // E in three pieces
    &[(5.72, 1.0), (5.72, 0.60), (6.31, 0.60), (6.31, 0.67), (7.86, 0.67), (7.89, 1.0)],
    &[(6.37, 0.54), (6.37, 0.38), (6.92, 0.38), (7.08, 0.48), (6.96, 0.54)],
    &[(5.60, 0.0), (7.80, 0.0), (7.83, 0.30), (6.31, 0.30), (6.31, 0.38), (5.64, 0.38)],
    // N in three pieces
    &[(7.97, 0.0), (8.62, 0.0), (8.64, 0.47), (8.02, 0.90)],
    &[(8.05, 1.0), (9.42, 0.0), (10.32, 0.0), (8.98, 1.0)],
    &[(9.78, 1.0), (9.76, 0.52), (10.41, 0.05), (10.43, 1.0)],
    // T
    &[(10.56, 1.0), (10.56, 0.69), (13.10, 0.69), (13.12, 1.0)],
    &[(11.47, 0.0), (12.13, 0.0), (12.13, 0.57), (11.47, 0.57)],
    // A
    &[(12.56, 0.0), (13.40, 0.0), (14.10, 0.55), (14.79, 0.0), (15.60, 0.0), (14.45, 1.0), (13.73, 1.0)],
    // D without its stem
    &[(15.67, 1.0), (15.67, 0.68), (16.99, 0.68), (17.20, 0.50), (16.99, 0.32), (15.64, 0.32), (15.64, 0.0), (17.50, 0.0), (18.10, 0.50), (17.50, 1.0)],
    // O in two halves
    &[(18.19, 0.50), (18.78, 0.0), (19.55, 0.0), (19.05, 0.50), (19.55, 1.0), (18.78, 1.0)],
    &[(21.04, 0.50), (20.43, 1.0), (19.67, 1.0), (20.17, 0.50), (19.67, 0.0), (20.43, 0.0)],
    // R
    &[(21.12, 1.0), (21.12, 0.0), (21.80, 0.0), (21.80, 0.68), (22.52, 0.68), (22.32, 0.49), (22.95, 0.0), (23.82, 0.0), (23.22, 0.50), (23.78, 1.0)],
];
pub const NAME_WIDTH: f32 = 23.82;

/// The rocker's SVJ in millimetres from the plate's tip, y down from its upper edge.
const SV: [(f32, f32); 26] = [
    (149.2, 16.8), (151.3, 15.4), (163.9, 14.9), (156.3, 9.3), (156.1, 8.0), (157.6, 6.3), (171.2, 6.2), (172.5, 6.7), (180.5, 13.3), (181.4, 13.3), (186.8, 7.2), (188.2, 6.5), (198.6, 6.5),
    (197.1, 7.9), (189.3, 8.0), (182.6, 14.9), (181.3, 15.6), (178.8, 15.7), (177.6, 15.1), (168.3, 8.0), (162.3, 8.0), (161.2, 8.5), (161.4, 9.3), (169.2, 14.6), (169.4, 15.5), (167.3, 17.1),
];
const J: [(f32, f32); 10] = [(177.4, 20.0), (179.9, 17.8), (188.2, 17.7), (190.8, 16.5), (200.6, 6.8), (201.7, 6.3), (208.8, 6.3), (196.4, 18.0), (193.7, 19.6), (190.2, 20.0)];
const J_RED: [(f32, f32); 7] = [(190.0, 18.7), (192.2, 17.2), (201.9, 7.2), (202.5, 6.8), (207.2, 6.8), (195.7, 17.6), (193.2, 19.0)];

/// The model name, `h` high, with its lower left corner at `at`.
fn name(h: f32, at: Vec2) -> impl Iterator<Item = Vec<Vec2>> {
    NAME.iter().map(move |p| ccw(p.iter().map(|&(x, y)| at + v2(x, y) * h).collect()))
}

fn ccw(mut p: Vec<Vec2>) -> Vec<Vec2> {
    if area(&p) < 0.0 {
        p.reverse();
    }
    p
}

/// Silver plate low on the rocker with dark letters let into it; it steps down for the SVJ.
/// Size and place from a level side view, scaled by the wheel. The plate is flat and stands on the
/// highest points of the sill under it: on a bent one the letters would sink in between its corners.
pub fn rocker(m: &mut MeshBuffer, side: &Field) {
    const FACE: f32 = 0.0014;
    // Height from seven photographs (tools/shape/outline.py): it sat 19 mm lower before.
    const AT: Vec3 = Vec3::new(1.0, 0.2420, -0.5650);
    // x from the tip towards the reader's right, y down from the upper edge at its left end.
    let plate = [
        (0.0070, 0.0, 0.0010), (0.0, -0.0068, 0.0012), (0.0110, -0.0160, 0.0010), (0.1450, -0.0160, 0.0006), (0.1390, -0.0222, 0.0012), (0.1960, -0.0222, 0.0030), (0.2190, 0.0, 0.0014),
    ];
    let shifted = |x: f32, y: f32| v2(x - 0.1095, y + 0.0110);
    let outline = ccw(fillet(&plate.map(|(x, y, r)| (shifted(x, y), r)), 4, true));
    let svj = |p: &[(f32, f32)]| ccw(p.iter().map(|&(x, y)| shifted(x * 0.001, y * -0.001)).collect());
    let ink = Surf::new(M::PlaqueInk, PART);
    for turn in [1.0f32, -1.0] {
        // The reader's right is towards the tail on the left side of the car, towards the nose on the right.
        let (sin, cos) = 0.025f32.sin_cos();
        let (right, up) = (Vec3::new(0.0, sin * turn, -cos * turn), Vec3::new(0.0, cos, sin));
        let under: Vec<Vec3> = outline.iter().map(|q| side.on(AT + right * q.x + up * q.y).p).collect();
        let on = |q: Vec2| side.on(AT + right * q.x + up * q.y).p;
        let (along, rise) = ((on(v2(0.100, -0.004)) - on(v2(-0.095, -0.004))).normalize(), on(v2(0.040, 0.009)) - on(v2(0.040, -0.009)));
        let rise = (rise - along * along.dot(rise)).normalize();
        let n = along.cross(rise);
        let n = n * n.x.signum();
        let o = on(Vec2::ZERO);
        let heights: Vec<f32> = (0..=20).flat_map(|i| [-0.009f32, 0.0, 0.009].map(|y| on(v2(-0.105 + 0.0105 * i as f32, y)))).chain(under).map(|p| (p - o).dot(n)).collect();
        let (low, high) = heights.iter().fold((f32::MAX, f32::MIN), |(a, b), h| (a.min(*h), b.max(*h)));
        let mirror = Vec3::new(turn, 1.0, 1.0);
        let at = |z: f32| Mat4::from_cols((along * mirror).extend(0.0), (rise * mirror).extend(0.0), (n * mirror).extend(0.0), ((o + n * z) * mirror).extend(1.0));
        extrude(m, Surf::new(M::PlaqueSilver, PART), at(low - 0.0005), &outline, &[], high - low + 0.0005 + FACE, 0.0006);
        let face = high + FACE;
        for p in name(0.0060, shifted(0.0110, -0.0120)).chain([svj(&SV), svj(&J)]) {
            extrude(m, ink, at(face - 0.0003), &p, &[], 0.0005, 0.0001);
        }
        extrude(m, ink.with(M::StartCoverRed), at(face - 0.0001), &svj(&J_RED), &[], 0.0005, 0.0001);
    }
}

/// Dark plaque with a bright border and the model name. `at` has x to the reader's right and z off the
/// ledge it lies on.
pub fn sill(m: &mut MeshBuffer, at: Mat4) {
    /// Height of a letter; everything else is measured in it.
    const H: f32 = 0.0152;
    /// How much finer the cloth of the ground is than that of the body. In the photograph twice as fine; from the driver's
    /// seat threads that thin would be smaller than a pixel.
    const FINER: f32 = 1.5;
    let hexagon = |d: f32| {
        let p = [(-13.0, 1.55), (-16.1, 0.0), (-15.4, -0.62), (15.4, -0.62), (16.1, 0.0), (13.0, 1.55)];
        let p: Vec<(Vec2, f32)> = p.iter().map(|&(x, y)| (v2(x, y) * H, 0.45 * H)).collect();
        offset(&ccw(fillet(&p, 5, true)), d)
    };
    let s = Surf::new(M::PlaqueSilver, PART);
    // The ground is carbon without lacquer, darker than the sill beside it and of a finer cloth (photograph
    // `door_XiMzQOgEOC8_0218`). The shader takes the lacquer off the tub's cloth here (`material_body`): under one the ground
    // shone as white as the letters at a slant.
    let ground = m.vertices.len();
    extrude(m, s.with(M::MonocoqueCarbonMatte), shift(at, 0.0, 0.0, -0.0010), &hexagon(0.0036), &[], 0.0034, 0.0010);
    for v in &mut m.vertices[ground..] {
        v.uv = v.uv.map(|x| x * FINER);
    }
    extrude(m, s, shift(at, 0.0, 0.0, 0.0022), &hexagon(0.0), &[hexagon(-0.0027)], 0.0006, 0.0001);
    for p in name(H, v2(-0.5 * NAME_WIDTH, 0.0) * H) {
        extrude(m, s, shift(at, 0.0, 0.0, 0.0022), &p, &[], 0.0006, 0.0001);
    }
}
