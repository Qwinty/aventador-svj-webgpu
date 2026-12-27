//! Inside of the front lid: a pressed, painted panel with the land for the seal, a deep recess, two windows,
//! slots, buffers, the hook of the latch and the labels. Outlines were taken from a frontal photograph of the
//! open lid through its fitted camera.
use super::hinge::strap;
use super::sheet::{Rim, Sheet};
use super::surround::{HOOK_X, LATCH_Z};
use super::{flat, half, p, skin, v2, whole, LidEdge, BULB, EDGE_STEPS, LID, N, SEAL, SEAL_DEPTH};
use crate::hardware::{bevel_box, circle, extrude, extrude_warped, fillet, frame, grid, hull, lathe, offset, rounded, text_mapped, torx_bolt, Surf, TextStyle};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

const PAINT: Surf = LID.with(M::BodyPaint);
const DARK: Surf = LID.with(M::MatteBlackCavity);
const RUBBER: Surf = LID.with(M::RubberSeal);

/// Step down to the land of the seal: all lines as (x, z) of the shut lid, numbered like the seal.
const LAND: [Vec2; N] = [
    v2(0.000, 1.633), v2(0.110, 1.630), v2(0.160, 1.628), v2(0.214, 1.626), v2(0.290, 1.625), v2(0.363, 1.625), v2(0.420, 1.642), v2(0.452, 1.664),
    v2(0.483, 1.697), v2(0.512, 1.742), v2(0.527, 1.785), v2(0.537, 1.835), v2(0.5395, 1.885), v2(0.536, 1.935), v2(0.524, 1.988), v2(0.506, 2.044),
    v2(0.474, 2.092), v2(0.433, 2.119), v2(0.388, 2.131), v2(0.344, 2.137), v2(0.218, 2.139), v2(0.050, 2.137), v2(0.000, 2.136),
];
/// Upper and lower edge of the slope into the recess.
const RECESS: [Vec2; N] = [
    v2(0.000, 1.858), v2(0.110, 1.858), v2(0.160, 1.858), v2(0.214, 1.858), v2(0.290, 1.858), v2(0.363, 1.857), v2(0.420, 1.852), v2(0.455, 1.850),
    v2(0.475, 1.852), v2(0.488, 1.860), v2(0.495, 1.875), v2(0.499, 1.892), v2(0.500, 1.908), v2(0.497, 1.935), v2(0.487, 1.970), v2(0.470, 2.010),
    v2(0.448, 2.040), v2(0.420, 2.066), v2(0.391, 2.082), v2(0.320, 2.095), v2(0.218, 2.092), v2(0.050, 2.084), v2(0.000, 2.084),
];
const BOTTOM: [Vec2; N] = [
    v2(0.000, 1.880), v2(0.110, 1.880), v2(0.160, 1.880), v2(0.214, 1.880), v2(0.290, 1.880), v2(0.363, 1.878), v2(0.400, 1.876), v2(0.425, 1.877),
    v2(0.440, 1.880), v2(0.451, 1.888), v2(0.458, 1.900), v2(0.461, 1.912), v2(0.462, 1.922), v2(0.460, 1.938), v2(0.452, 1.965), v2(0.440, 1.992),
    v2(0.425, 2.015), v2(0.405, 2.035), v2(0.380, 2.048), v2(0.320, 2.060), v2(0.218, 2.060), v2(0.050, 2.054), v2(0.000, 2.054),
];
/// Middle of the recess, front to back.
const MIDDLE_Z: f32 = 1.9680;
/// Everything lies this far under the outside of the lid: rim, frame, land, bottom of the recess. The land
/// leaves the bulb a millimetre: on the steep nose the way straight across is shorter than the one straight up.
const RIM: f32 = 0.0125;
const FRAME: f32 = 0.0190;
const SEAT: f32 = SEAL_DEPTH - BULB - 0.0018;
const DEEP: f32 = 0.0140;
/// Floor of the slots: clear of the outer skin, which is 12 mm thick straight across.
const BACK: f32 = 0.0150;

/// The panel, with its openings cut and everything on it already added. The caller writes it.
pub fn build(m: &mut MeshBuffer, edge: &LidEdge, top: &dyn Fn(Vec2) -> f32) -> Sheet {
    let mut s = Sheet::new(panel(edge, top), -1.0);
    openings(m, &mut s, top);
    striker(m, &s);
    fittings(m, &mut s);
    labels(m, &s);
    s
}

fn panel(edge: &LidEdge, top: &dyn Fn(Vec2) -> f32) -> MeshBuffer {
    const PER: usize = EDGE_STEPS;
    // The panel ends on the lid's own skin.
    let edge = edge.moved(-0.0065);
    let curve = |q: &[Vec2; N]| half(&flat(q), PER);
    let (land, seal, recess, bottom) = (curve(&LAND), curve(&SEAL), curve(&RECESS), curve(&BOTTOM));
    let mut rows: Vec<(Vec<Vec3>, f32)> = vec![];
    let mut between = |a: &[Vec3], b: &[Vec3], steps: &[(f32, f32)]| {
        rows.extend(steps.iter().map(|&(t, d)| (a.iter().zip(b).map(|(a, b)| a.lerp(*b, t)).collect(), d)));
    };
    between(&edge, &land, &[(0.0, RIM), (0.06, RIM + 0.0016), (0.14, 0.0168), (0.28, 0.0180), (0.50, 0.0186), (0.75, FRAME), (0.94, FRAME), (1.0, FRAME + 0.0004)]);
    // A step of a few millimetres, whatever the distance to the seal.
    let inward: Vec<Vec3> = land.iter().zip(&seal).map(|(a, b)| *a + (*b - *a).clamp_length_max((a.distance(*b) * 0.55).min(0.0100))).collect();
    between(&land, &inward, &[(0.25, FRAME + 0.0018), (0.70, SEAT - 0.0014), (1.0, SEAT)]);
    between(&seal, &recess, &[(0.0, SEAT), (0.35, SEAT), (0.70, SEAT), (1.0, SEAT - 0.0004)]);
    between(&recess, &bottom, &[(0.15, SEAT - 0.0018), (0.40, 0.0220), (0.65, 0.0178), (0.88, 0.0148), (1.0, DEEP)]);
    let middle: Vec<Vec3> = bottom.iter().map(|q| p(q.x * 0.72, 0.0, MIDDLE_Z)).collect();
    between(&bottom, &middle, &[(0.35, DEEP), (0.70, DEEP), (1.0, DEEP)]);
    let rings: Vec<Vec<Vec3>> = rows.into_iter().map(|(q, d)| whole(q.into_iter().map(|q| q.with_y(top(v2(q.x.max(1e-4), q.z)) - d)).collect())).collect();
    let mut m = MeshBuffer::default();
    // Seen from below.
    let rings: Vec<Vec<Vec3>> = rings.into_iter().rev().collect();
    skin(&mut m, PAINT, &rings);
    m
}

fn openings(m: &mut MeshBuffer, s: &mut Sheet, top: &dyn Fn(Vec2) -> f32) {
    let floor = |d: f32| move |q: Vec2| top(v2(q.x.abs().max(1e-4), q.y)) - d;
    let soft = Rim { round: 0.0045, proud: 0.0004, draft: 0.0030 };
    let slot = Rim { round: 0.0010, proud: 0.0004, draft: 0.0003 };
    for x in [1.0, -1.0] {
        let side = |q: &[Vec2]| -> Vec<Vec2> { q.iter().map(|q| v2(q.x * x, q.y)).collect() };
        let window = [v2(0.0890, 1.7860), v2(0.1790, 1.7880), v2(0.2500, 1.7800), v2(0.3090, 1.7560), v2(0.3360, 1.7540), v2(0.3520, 1.7750), v2(0.2590, 1.8460), v2(0.0890, 1.8460)];
        s.well(m, &side(&rounded(&window, 0.0110, 5)), soft, PAINT, PAINT, &floor(DEEP + 0.0006));
        let slots: [(&[Vec2], f32); 6] = [
            (&[v2(0.4560, 1.8290), v2(0.4320, 1.7780)], 0.0045),
            (&[v2(0.3950, 1.7720), v2(0.3930, 1.7390), v2(0.3770, 1.7130), v2(0.3450, 1.7000)], 0.0050),
            (&[v2(0.2950, 1.7070), v2(0.2390, 1.7240), v2(0.1780, 1.7330)], 0.0055),
            (&[v2(0.5600, 1.9440), v2(0.5700, 1.8860)], 0.0068),
            (&[v2(0.6340, 1.8420), v2(0.6570, 1.7770)], 0.0045),
            (&[v2(0.6680, 1.7430), v2(0.6910, 1.6760)], 0.0045),
        ];
        for (line, r) in slots {
            s.well(m, &side(&strap(line, r)), slot, PAINT, DARK, &floor(BACK));
        }
        for q in [v2(0.1720, 2.2000), v2(0.5640, 1.7590), v2(0.0790, 1.7020), v2(0.6770, 1.6120)] {
            s.hole(m, v2(q.x * x, q.y), 0.0024, 0.0030, PAINT, DARK);
        }
    }
}

/// Frame on the panel: local z away from the lid, y towards the nose, so that an open lid reads upright.
fn on(s: &Sheet, x: f32, z: f32) -> Mat4 {
    let q = v2(x, z);
    frame(s.at(q), s.normal(q), Vec3::Z)
}

/// Black plate with the hook that the latch holds, and the lever that releases the safety catch.
fn striker(m: &mut MeshBuffer, s: &Sheet) {
    let at = on(s, -0.0360, 2.2040);
    let plate = fillet(&[(v2(-0.0810, -0.0220), 0.004), (v2(0.0810, -0.0220), 0.004), (v2(0.0810, 0.0210), 0.004), (v2(0.0120, 0.0210), 0.004), (v2(0.0060, 0.0170), 0.002), (v2(-0.0810, 0.0170), 0.004)], 4, true);
    extrude(m, LID, at * Mat4::from_translation(Vec3::Z * -0.0010), &plate, &[], 0.0045, 0.0008);
    let o = p(HOOK_X, s.at(v2(HOOK_X, LATCH_Z)).y, LATCH_Z);
    // Local x to the left, y up, z to the nose.
    let hook = [v2(0.0, 0.0020), v2(0.0, -0.0250), v2(0.0030, -0.0310), v2(0.0090, -0.0320), v2(0.0145, -0.0290)];
    extrude(m, LID.with(M::SteelPolished), Mat4::from_translation(o - Vec3::Z * 0.0020), &strap(&hook, 0.0038), &[], 0.0040, 0.0008);
    bevel_box(m, LID, Mat4::from_translation(p(0.0020, s.at(v2(0.0020, 2.2100)).y - 0.0110, 2.2100)), p(0.0050, 0.0240, 0.0070), 0.0012);
    for (x, y) in [(-0.0600, -0.0100), (0.0150, -0.0100), (0.0600, 0.0080)] {
        torx_bolt(m, LID, at * Mat4::from_translation(p(x, y, 0.0033)), 0.0055);
    }
}

fn fittings(m: &mut MeshBuffer, s: &mut Sheet) {
    let buffer = fillet(&[(v2(0.0, -0.0010), 0.0), (v2(0.0125, -0.0010), 0.0), (v2(0.0125, 0.0018), 0.0008), (v2(0.0098, 0.0026), 0.0006), (v2(0.0085, 0.0078), 0.0022), (v2(0.0, 0.0078), 0.0)], 4, false);
    for x in [1.0, -1.0] {
        for q in [v2(0.1780, 2.1600), v2(0.5470, 2.0000), v2(0.6320, 1.6700)] {
            lathe(m, RUBBER, on(s, q.x * x, q.y), &buffer, 24);
        }
        // Flat rubber wing over the openings at the rear edge.
        let at = on(s, 0.3600 * x, 1.5980);
        let wing = hull(&[(v2(-0.0300, 0.0020), 0.0050), (v2(0.0040, 0.0), 0.0105), (v2(0.0330, -0.0030), 0.0040)], 20);
        let wing: Vec<Vec2> = wing.iter().map(|q| v2(q.x * x, q.y)).collect();
        extrude(m, RUBBER, at * Mat4::from_translation(Vec3::Z * -0.0010), &wing, &[], 0.0045, 0.0016);
    }
    // The right side has a plug where the cable leaves the lid on the left.
    lathe(m, RUBBER, on(s, -0.4240, 1.6210), &buffer, 24);
}

/// A label: draws on the panel in its own (x, y), y towards the nose, so that an open lid reads upright.
struct Label<'a> {
    s: &'a Sheet,
    c: Vec2,
}

/// Thickness of one layer of a label.
const LAYER: f32 = 0.00015;

impl Label<'_> {
    fn map(&self, q: Vec3) -> Vec3 {
        let at = self.c + v2(q.x, q.y);
        self.s.at(at) + self.s.normal(at) * q.z
    }
    /// Rectangle in layer `n`, following the panel.
    fn tag(&self, m: &mut MeshBuffer, c: Vec2, size: Vec2, n: usize, mat: M) {
        let (nx, ny) = ((size.x / 0.012).ceil() as usize + 1, (size.y / 0.012).ceil() as usize + 1);
        grid(m, LID.with(mat), nx, ny, false, |i, j| {
            let q = c + size * (v2(i as f32 / (nx - 1) as f32, j as f32 / (ny - 1) as f32) - 0.5);
            (self.map(q.extend(LAYER * n as f32)), q)
        });
    }
    /// Lines of small print.
    fn print(&self, m: &mut MeshBuffer, c: Vec2, size: Vec2, n: usize, layer: usize, mat: M) {
        for i in 0..n {
            let w = size.x * [1.0, 0.86, 0.94, 0.70, 0.90][i % 5];
            let y = c.y + size.y * (0.5 - (i as f32 + 0.5) / n as f32);
            self.tag(m, v2(c.x - (size.x - w) * 0.5, y), v2(w, size.y / n as f32 * 0.42), layer, mat);
        }
    }
    fn shape(&self, m: &mut MeshBuffer, c: Vec2, turn: f32, outline: &[Vec2], hole: &[Vec<Vec2>], layer: usize, mat: M) {
        let r = Vec2::from_angle(turn);
        let z = LAYER * layer as f32;
        extrude_warped(m, LID.with(mat), outline, hole, LAYER, 0.0, 1, |q| self.map((c + r.rotate(v2(q.x, q.y))).extend(z - LAYER + q.z)));
    }
}

fn labels(m: &mut MeshBuffer, s: &Sheet) {
    let at = |x: f32, z: f32| Label { s, c: v2(x, z) };
    let bar = |w: f32, h: f32| crate::hardware::rect(w, h, 0.0);
    // Aim of the low beam: lamp sign, 1.2 %.
    let l = at(-0.0625, 1.6590);
    l.tag(m, Vec2::ZERO, v2(0.0620, 0.0230), 1, M::PlaqueInk);
    l.tag(m, Vec2::ZERO, v2(0.0596, 0.0206), 2, M::PlaqueSilver);
    let lamp = [v2(-0.0045, -0.0062), v2(0.0010, -0.0055), v2(0.0045, -0.0020), v2(0.0045, 0.0020), v2(0.0010, 0.0055), v2(-0.0045, 0.0062)];
    l.shape(m, v2(-0.0110, 0.0), 0.0, &lamp, &[offset(&lamp, -0.0014)], 4, M::PlaqueInk);
    for i in 0..4 {
        l.shape(m, v2(-0.0205, -0.0050 + i as f32 * 0.0033), 0.25, &bar(0.0070, 0.0013), &[], 4, M::PlaqueInk);
    }
    let digits = TextStyle { weight: 0.15, ..TextStyle::block(0.0130, 0.0003) };
    text_mapped(m, LID.with(M::PlaqueInk), "1.2", &digits, |q| l.map(p(q.x + 0.0055, q.y, q.z + LAYER * 2.0)));
    for y in [-1.0, 1.0] {
        l.shape(m, v2(0.0215 - 0.0024 * y, 0.0038 * y), 0.0, &circle(Vec2::ZERO, 0.0021, 14), &[circle(Vec2::ZERO, 0.0011, 14)], 4, M::PlaqueInk);
    }
    l.shape(m, v2(0.0215, 0.0), -0.50, &bar(0.0013, 0.0130), &[], 4, M::PlaqueInk);
    // Tyre pressures: black with a pale strip.
    let l = at(0.0190, 1.6600);
    l.tag(m, Vec2::ZERO, v2(0.0820, 0.0440), 1, M::GlossBlack);
    l.tag(m, v2(0.0, -0.0140), v2(0.0780, 0.0130), 2, M::PlaqueSilver);
    l.print(m, v2(-0.0020, -0.0140), v2(0.0680, 0.0100), 3, 3, M::PlaqueInk);
    l.print(m, v2(-0.0100, 0.0080), v2(0.0500, 0.0160), 4, 2, M::PlaqueSilver);
    l.shape(m, v2(0.0320, 0.0125), 0.0, &circle(Vec2::ZERO, 0.0040, 20), &[], 3, M::BadgeGold);
    // Notice for all-wheel drive.
    let l = at(0.1300, 1.6580);
    l.tag(m, Vec2::ZERO, v2(0.0740, 0.0270), 1, M::PlaqueSilver);
    l.print(m, v2(-0.0060, 0.0), v2(0.0560, 0.0220), 5, 2, M::PlaqueInk);
    // Brake fluid notice on the bar between the windows.
    let l = at(0.0050, 1.7880);
    l.tag(m, Vec2::ZERO, v2(0.0520, 0.0660), 1, M::PlaqueSilver);
    let sign = v2(0.0, 0.0130);
    l.shape(m, sign, 0.0, &circle(Vec2::ZERO, 0.0125, 32), &[], 3, M::SpringOhlinsYellow);
    l.shape(m, sign, 0.0, &circle(Vec2::ZERO, 0.0074, 28), &[circle(Vec2::ZERO, 0.0055, 28)], 5, M::PlaqueInk);
    l.print(m, v2(0.0, -0.0150), v2(0.0440, 0.0280), 7, 2, M::PlaqueInk);
    // Small paint label far out on the right.
    let l = at(-0.6290, 1.7190);
    l.tag(m, Vec2::ZERO, v2(0.0420, 0.0160), 1, M::PlaqueSilver);
    l.print(m, Vec2::ZERO, v2(0.0340, 0.0110), 2, 2, M::PlaqueInk);
}
