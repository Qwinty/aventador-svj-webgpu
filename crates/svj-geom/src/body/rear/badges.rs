//! Script, high brake light, camera and trim lines on the tail, service lids beside the deck.
use super::super::solid::{both, polygon};
use super::super::trace::Trace;
use super::kit::*;
use crate::hardware::{circle, grid, hull, lathe, offset, rect, text_mapped, text_width, Surf, TextStyle};
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::{MaterialId as M, PartId as P};

const SHELL: Surf = Surf::new(M::SatinBlackPlastic, P::ShellStatic);

/// The lids sit in the deck panel and lift with it.
const LID_PART: Surf = Surf::new(M::SatinBlackPlastic, P::EngineDeck);

/// Triangulated from the photographs: heights on the tail, half widths.
const SCRIPT: (f32, f32) = (0.781, 0.101);
const SCRIPT_HEIGHT: f32 = 0.030;
const BRAKE_LIGHT: (f32, f32) = (0.847, 0.277);
/// Height of its slot, distance between its two rows of diodes and between two diodes of a row.
const BRAKE_SLOT: f32 = 0.0134;
const DIODE_ROWS: f32 = 0.0066;
const DIODE_PITCH: f32 = 0.0166;
const CAMERA_Y: f32 = 0.746;
const LID: [(f32, f32); 2] = [(0.688, -1.768), (0.654, -1.806)];

pub fn build(m: &mut MeshBuffer, body: &Trace) {
    script(m, body);
    brake_light(m, body);
    camera(m, body);
    both(m, P::ShellStatic, |m| {
        line(m, body, &[(0.160, 0.7745), (0.335, 0.7745)]);
        line(m, body, &[(0.030, CAMERA_Y + 0.019), (0.040, CAMERA_Y + 0.0165), (0.120, CAMERA_Y + 0.0155)]);
    });
    both(m, P::EngineDeck, |m| lid(m, body));
}

/// Patch on the tail over a rectangle centred at height `y`.
fn tail(body: &Trace, w: f32, y: f32, h: f32) -> Patch {
    let across = ((w * 2.0 / 0.018) as usize).max(4) + 1;
    Patch::close(body, from_behind(), 2.8, v2(-w, y - h), v2(w, y + h), [across, 5])
}

fn script(m: &mut MeshBuffer, body: &Trace) {
    let probe = TextStyle::script(1.0, 0.0);
    let width = 2.0 * SCRIPT.1 / (SCRIPT_HEIGHT * text_width("Lamborghini", &probe));
    let style = TextStyle { max_seg: 0.004, width, weight: 0.115, ..TextStyle::script(SCRIPT_HEIGHT, 0.0026) };
    let glass = tail(body, SCRIPT.1, SCRIPT.0, 0.016);
    text_mapped(m, SHELL.with(M::Chrome), "Lamborghini", &style, |q| glass.map(p(q.x, q.y + SCRIPT.0, q.z)));
}

/// Third brake light in the edge of the lip: two rows of diodes in a dark trough under one clear
/// lens, parted in the middle. It stays dark until the car brakes, also with the tail lamps on.
fn brake_light(m: &mut MeshBuffer, body: &Trace) {
    let (y, half) = BRAKE_LIGHT;
    let lip = tail(body, half + 0.003, y, 0.008);
    let lamp = Surf::new(M::LampReflectorDark, P::LampStatic);
    let bar = |g: f32| rect(2.0 * (half + g), BRAKE_SLOT + 2.0 * g, 0.0014).iter().map(|q| *q + v2(0.0, y)).collect::<Vec<_>>();
    let all = 0..m.indices.len();
    cut(m, all, from_behind(), &bar(0.0), (2.0, 2.4));
    let rim: Vec<Vec3> = dense(&bar(0.0), 0.012).iter().map(|q| lip.map(q.extend(0.0004))).collect();
    let floor: Vec<Vec3> = rim.iter().map(|q| *q + Vec3::Z * 0.0130).collect();
    tunnel(m, SHELL.with(M::GlossBlack), &rim, &floor);
    let long = (-half - 0.0002, half + 0.0002);
    let tall = |c: f32, h: f32| (y + c - h * 0.5, y + c + h * 0.5);
    let mut block = |mat: M, x: (f32, f32), y: (f32, f32), w: (f32, f32)| bar_loft(m, lamp.with(mat), &lip, x, y, w);
    block(M::LampReflectorDark, long, tall(0.0, BRAKE_SLOT + 0.0004), (-0.0132, -0.0116));
    // Rib between the rows and the partition in the middle.
    block(M::GlossBlack, long, tall(0.0, 0.0014), (-0.0120, -0.0052));
    block(M::GlossBlack, (-0.0026, 0.0026), tall(0.0, BRAKE_SLOT + 0.0004), (-0.0120, -0.0044));
    let n = ((half - 0.0080) / DIODE_PITCH) as usize;
    for row in [-0.5, 0.5] {
        let line = row * DIODE_ROWS;
        // Strip that carries the diodes of the row.
        block(M::PlaqueInk, long, tall(line, 0.0038), (-0.0120, -0.0100));
        for i in 0..=n {
            for side in [-1.0, 1.0] {
                let x = side * (0.0100 + i as f32 * DIODE_PITCH);
                block(M::PlaqueSilver, (x - 0.0017, x + 0.0017), tall(line, 0.0017), (-0.0104, -0.0090));
            }
        }
    }
    block(M::LampLensClear, long, tall(0.0, BRAKE_SLOT + 0.0004), (-0.0038, -0.0012));
}

/// Square bar lofted along the curved slot: range across the car, of height, and above the tail.
fn bar_loft(m: &mut MeshBuffer, s: Surf, lip: &Patch, x: (f32, f32), y: (f32, f32), w: (f32, f32)) {
    let k = ((x.1 - x.0) / 0.014).ceil() as usize;
    let q = |i: usize, y: f32, w: f32| lip.map(p(x.0 + (x.1 - x.0) * i as f32 / k as f32, y, w));
    let c = [(y.0, w.1), (y.1, w.1), (y.1, w.0), (y.0, w.0)];
    for e in 0..4 {
        let (a, b) = (c[e], c[(e + 1) % 4]);
        grid(m, s, k + 1, 2, false, |i, j| {
            let (h, w) = if j == 0 { a } else { b };
            (q(i, h, w), v2(x.0 + (x.1 - x.0) * i as f32 / k as f32, h + w))
        });
    }
    for i in [0, k] {
        let ring: Vec<Vec3> = c.iter().map(|&(h, w)| q(i, h, w)).collect();
        let out = (q(i, y.0, w.0) - q(k - i, y.0, w.0)).normalize();
        let turned = (ring[1] - ring[0]).cross(ring[2] - ring[1]).dot(out) < 0.0;
        polygon(m, &if turned { ring.into_iter().rev().collect::<Vec<_>>() } else { ring }, s.mat, s.part);
    }
}

fn camera(m: &mut MeshBuffer, body: &Trace) {
    let panel = tail(body, 0.020, CAMERA_Y, 0.012);
    let at = panel.frame(v2(0.0, CAMERA_Y), 0.0);
    let housing: Vec<Vec2> = crate::hardware::rounded(&[v2(-0.0145, -0.0125), v2(0.0145, -0.0125), v2(0.0130, 0.0125), v2(-0.0130, 0.0125)], 0.003, 4).iter().map(|q| *q + v2(0.0, CAMERA_Y)).collect();
    let hole: Vec<Vec2> = circle(v2(0.0, CAMERA_Y), 0.0078, 32);
    relief(m, SHELL, &panel, &housing, &[hole], (-0.002, 0.0056), 0.0012);
    lathe(m, SHELL.with(M::GlossBlack), at, &[v2(0.0078, 0.0040), v2(0.0056, 0.0022), v2(0.0052, 0.0030)], 32);
    lathe(m, SHELL.with(M::ProjectorLens), at, &[v2(0.0052, 0.0026), v2(0.0040, 0.0040), v2(0.0020, 0.0049), v2(0.0, 0.0052)], 24);
}

/// Fine raised line on the black panel.
fn line(m: &mut MeshBuffer, body: &Trace, pts: &[(f32, f32)]) {
    let q: Vec<Vec2> = pts.iter().map(|&(x, y)| v2(-x, y)).collect();
    let (lo, hi) = q.iter().fold((Vec2::MAX, Vec2::MIN), |(l, u), c| (l.min(*c), u.max(*c)));
    // Sampled wider than the line: over two millimetres the facets of the shell are noise.
    let room = v2(0.002, 0.006);
    let panel = Patch::close(body, from_behind(), 2.8, lo - room, hi + room, [9, 3]);
    strip(m, SHELL.with(M::GlossBlack), &panel, &q, 0.0022, (-0.0010, 0.0010));
}

/// Drop-shaped lid with its lock.
fn lid(m: &mut MeshBuffer, body: &Trace) {
    let [a, b] = LID.map(|(x, z)| v2(x, -z));
    let outline = hull(&[(a, 0.0150), (b, 0.0240)], 48);
    let (lo, hi) = outline.iter().fold((Vec2::MAX, Vec2::MIN), |(l, u), c| (l.min(*c), u.max(*c)));
    let pts: Vec<Vec2> = (0..49).map(|k| lo + (hi - lo) * v2((k % 7) as f32 / 6.0, (k / 7) as f32 / 6.0)).collect();
    let deck = Patch::on(body, from_above(), 1.3, &pts);
    // The panel is folded here: lift the lid until no point of it is under the paint.
    let high = pts.iter().map(|q| body.along(p(q.x, 1.3, -q.y), -Vec3::Y).y - deck.map(q.extend(0.0)).y).fold(0.0, f32::max);
    relief(m, LID_PART.with(M::MatteBlackCavity), &deck, &offset(&outline, 0.0010), &[], (-0.0045, high + 0.0002), 0.0);
    relief(m, LID_PART, &deck, &outline, &[], (-0.0045, high + 0.0016), 0.0009);
    let lock = deck.frame(a, high);
    lathe(m, LID_PART.with(M::AluminumMachined), lock, &[v2(0.0070, 0.0012), v2(0.0070, 0.0021), v2(0.0062, 0.0026), v2(0.0, 0.0026)], 32);
    crate::hardware::extrude(m, LID_PART.with(M::MatteBlackCavity), crate::hardware::shift(lock, 0.0, 0.0, 0.0025), &rect(0.0014, 0.0080, 0.0004), &[], 0.0003, 0.0);
    debug_assert!(lock.transform_vector3(Vec3::Z).y > 0.5);
}
