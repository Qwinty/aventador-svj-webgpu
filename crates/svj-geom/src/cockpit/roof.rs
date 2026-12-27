//! Roof: moulded lining with two sunk fields, and the console over the windscreen with visors and lamps.
use super::cut::{inlay, Inlay};
use super::glyph::glyph;
use super::kit::*;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

/// Z; height of the lining's fields over the car's centre, and at the edge; half width.
/// Over the headrests the fields rise to 1.085 (measured at X 0.38, Z -0.25: 16 mm of air over the headrest), and there they
/// run out to the side without the frame: the headrest reaches to X 0.527.
const ROOF: [[f32; 4]; 11] = [
    [-0.545, 1.0060, 0.9960, 0.4900], [-0.470, 1.0160, 1.0010, 0.4950], [-0.425, 1.0260, 1.0080, 0.4980], [-0.345, 1.0930, 1.0550, 0.5100], [-0.300, 1.1000, 1.0600, 0.5120], [-0.150, 1.0995, 1.0500, 0.5110], [0.000, 1.0940, 1.0420, 0.5100], [0.250, 1.0760, 1.0360, 0.5120], [0.420, 1.0480, 1.0140, 0.5260], [0.520, 1.0420, 1.0060, 0.5500], [0.560, 1.0420, 1.0060, 0.5550],
];
/// The frame round the fields hangs this much lower.
const FRAME: f32 = 0.0120;
/// Step from the field to the frame: share of its width, share of its height. A flat facet between two narrow edges, as
/// in `10_roof_bulkhead_p_is7qzLuFM_0156`.
const STEP: [[f32; 2]; 6] = [[0.0, 0.0], [0.08, 0.03], [0.16, 0.12], [0.84, 0.88], [0.92, 0.97], [1.0, 1.0]];
const STEP_W: f32 = 0.0160;

pub fn build(m: &mut MeshBuffer) {
    let mut suede = part(|m| {
        lining(m);
        console(m);
    });
    taut(&mut suede);
    m.append(&suede, Mat4::IDENTITY);
    footwell_lamps(m);
}

/// Height of the fields; `t` is the share of the half width.
fn field(z: f32, t: f32) -> f32 {
    mix(lookup(&ROOF, z, 1), lookup(&ROOF, z, 2), t.abs().powi(6))
}

fn lining(m: &mut MeshBuffer) {
    // Z and share of the frame's drop there: closed at the rear, open over the seats, closed at the console.
    let mut rows: Vec<[f32; 2]> = vec![[-0.545, 1.0], [-0.500, 1.0]];
    rows.extend(STEP.iter().map(|s| [-0.445 + s[0] * STEP_W, 1.0 - s[1]]));
    rows.extend([-0.395, -0.360, -0.330, -0.300, -0.220, -0.140, -0.060, 0.010, 0.080, 0.130].map(|z| [z, 0.0]));
    rows.extend(STEP.iter().map(|s| [0.160 + s[0] * STEP_W, s[1]]));
    rows.extend([0.215, 0.255, 0.300].map(|z| [z, 1.0]));
    let g: Vec<Vec<Vec3>> = rows
        .iter()
        .map(|&[z, across]| {
            let w = lookup(&ROOF, z, 3);
            // The middle bar flares into the console.
            let t = ((z - 0.020) / 0.150).clamp(0.0, 1.0);
            let (bar, side) = (0.0480 + 0.0520 * t * t * (3.0 - 2.0 * t), w - 0.0620);
            let mut half: Vec<[f32; 2]> = vec![[0.0, 1.0], [bar * 0.55, 1.0]];
            half.extend(STEP.iter().map(|s| [bar + s[0] * STEP_W, 1.0 - s[1]]));
            half.extend([0.25, 0.50, 0.75].map(|k| [mix(bar + STEP_W, side - STEP_W, k), 0.0]));
            half.extend(STEP.iter().map(|s| [side - STEP_W + s[0] * STEP_W, s[1]]));
            half.extend([[w - 0.0300, 1.0], [w - 0.0100, 0.7], [w, 0.0]]);
            let beside = (((z + 0.260).abs() - 0.100) / 0.060).clamp(0.0, 1.0);
            let at = |x: f32, along: f32| {
                let along = if x.abs() > side - STEP_W - 1e-5 { along * beside } else { along };
                v(x, field(z, x / w) - FRAME * if x.abs() > w - 0.0101 { along } else { along.max(across) }, z)
            };
            half.iter().rev().map(|q| at(-q[0], q[1])).chain(half[1..].iter().map(|q| at(q[0], q[1]))).collect()
        })
        .collect();
    sheet(m, surf(M::AlcantaraBlack), &g, 0.0040, -Vec3::Y);
}

/// Half width of the console's level middle, and how its planes fall outwards and forwards.
const LEVEL: f32 = 0.0850;
const FALL: Vec2 = Vec2::new(-0.0883, -0.1080);

/// Lower face of the console.
fn face(x: f32, z: f32) -> f32 {
    1.0580 + FALL.y * (z - 0.260) + FALL.x * (x.abs() - LEVEL).max(0.0) + 0.022 * ((x.abs() - 0.485).max(0.0) / 0.041).powi(2).min(1.0)
}

/// Place on the face, looking down: local x to the car's left, y forwards.
fn below(x: f32, z: f32) -> Mat4 {
    let out = if x.abs() < LEVEL { 0.0 } else { FALL.x * x.signum() };
    frame(v(x, face(x, z), z), v(out, -1.0, FALL.y), Vec3::Z)
}

fn console(m: &mut MeshBuffer) {
    let suede = surf(M::AlcantaraBlack);
    let mut beam = part(|m| {
        let mut x: Vec<f32> = vec![0.0, 0.040, 0.078, LEVEL, 0.092, 0.180, 0.270, 0.360, 0.440, 0.485, 0.505, 0.526];
        x = x.iter().rev().map(|x| -x).chain(x[1..].iter().copied()).collect();
        let rows: Vec<Vec<Corner>> = x
            .iter()
            .map(|&x| {
                let f = |z: f32| face(x, z);
                let w = |z: f32| x * lookup(&ROOF, z, 3) / 0.526;
                let brow = field(0.520, x / 0.526);
                [(0.2470, f(0.247) + 0.0300, 0.0), (0.2500, f(0.250) + 0.0010, 0.0090), (0.5000, f(0.500), 0.0200), (0.5460, brow + 0.0100, 0.0100), (0.5560, brow + 0.0300, 0.0)].map(|(z, y, r)| (v(w(z), y, z), r)).to_vec()
            })
            .collect();
        sheet(m, suede, &net(&rows, false, 0.050, 1), 0.0040, -Vec3::Y);
    });

    // Sun visors lie flush in the console, each with a finger pull: one moulding of grey plastic, 2 to 5 times as bright as
    // the suede round it (`10_roof_bulkhead_p_is7qzLuFM_0251`, `_0156`).
    let grey = surf(M::SatinGreyPlastic);
    for s in [1.0f32, -1.0] {
        let at = below(0.2780 * s, 0.3880);
        let flap = [v2(-0.1450, -0.0880), v2(0.1620, -0.0880), v2(0.1620, 0.0880), v2(-0.1620, 0.0880), v2(-0.1620, -0.0560)].map(|p| v2(p.x * s, p.y));
        let flap = rounded(&if s > 0.0 { flap.to_vec() } else { flap.iter().rev().copied().collect() }, 0.0130, 5);
        let pull = shift(at, -0.0900 * s, 0.0080, 0.0);
        let shape = |w: f32, h: f32, r: f32| rounded(&[v2(-w, -h), v2(w, -h), v2(w * 0.86, h), v2(-w * 0.86, h)], r, 5);
        let hole = shape(0.0265, 0.0215, 0.0070);
        let in_flap: Vec<Vec2> = hole.iter().map(|p| *p + v2(-0.0900 * s, 0.0080)).collect();
        inlay(&mut beam, &Inlay { at, outline: &flap, gap: 0.0013, lip: suede, wall: 0.0030, depth: 0.0110 });
        extrude(m, suede, shift(at, 0.0, 0.0, -0.0097), &offset(&flap, -0.0013), &[in_flap], 0.0103, 0.0026);
        extrude(m, grey, shift(pull, 0.0, 0.0, -0.0105), &offset(&hole, 0.0016), &[offset(&hole, -0.0034)], 0.0123, 0.0012);
        // Its floor starts level with the frame behind and dips forwards, where the finger goes in.
        extrude(m, grey, shift(pull, 0.0, 0.0, -0.0070) * Mat4::from_rotation_x(-0.17), &offset(&hole, -0.0020), &[], 0.0020, 0.0);
    }

    // Module in the middle: two round lamps with three keys between them.
    let at = below(0.0, 0.4050);
    let plate = rounded(&hexagon(0.0730, 0.0245, 0.0110), 0.0080, 5);
    inlay(&mut beam, &Inlay { at, outline: &plate, gap: 0.0008, lip: suede, wall: 0.0030, depth: 0.0170 });
    let satin = surf(M::SatinBlackPlastic);
    let lamps = [LAMP_X, -LAMP_X].map(|x| circle(v2(x, 0.0), LAMP_R + 0.0024, 48));
    let window = rounded(&rect(0.0444, 0.0208, 0.0), 0.0014, 3);
    let keys = [-0.0150f32, 0.0, 0.0150].map(|x| rounded(&[v2(x - 0.0068, -0.0100), v2(x + 0.0068, -0.0100), v2(x + 0.0068, 0.0100), v2(x - 0.0068, 0.0100)], 0.0012, 3));
    let front = shift(at, 0.0, 0.0, 0.0016);
    let mut module = part(|m| extrude(m, satin, shift(at, 0.0, 0.0, -0.0050), &offset(&plate, -0.0008), &[], 0.0066, 0.0010));
    for (hole, gap) in [(&lamps[0], 0.0004), (&lamps[1], 0.0004), (&window, -0.0010)] {
        inlay(&mut module, &Inlay { at: front, outline: hole, gap, lip: satin, wall: 0.0007, depth: 0.0060 });
    }
    m.append(&module, Mat4::IDENTITY);
    for (k, key) in keys.iter().enumerate() {
        extrude(m, surf(M::SwitchGloss), shift(at, 0.0, 0.0, -0.0036), &offset(key, 0.0003), &[], 0.0059, 0.0007);
        let mark = shift(at, (k as f32 - 1.0) * 0.0150, 0.0, 0.0024);
        glyph(m, mark * Mat4::from_rotation_z(core::f32::consts::PI), if k == 1 { "glow" } else { "lamp" }, 0.0062, M::StartButtonLit);
    }
    for x in [LAMP_X, -LAMP_X] {
        lamp(m, shift(at, x, 0.0, 0.0), LAMP_R);
    }

    // Cover behind the module, over the microphone and the alarm's sensor.
    let at = below(0.0, 0.3230);
    let cover = rounded(&[v2(-0.0640, -0.0400), v2(0.0640, -0.0400), v2(0.0730, 0.0120), v2(0.0620, 0.0400), v2(-0.0620, 0.0400), v2(-0.0730, 0.0120)], 0.0120, 5);
    inlay(&mut beam, &Inlay { at, outline: &cover, gap: 0.0010, lip: suede, wall: 0.0030, depth: 0.0080 });
    let mut lid = part(|m| extrude(m, satin, shift(at, 0.0, 0.0, -0.0068), &offset(&cover, -0.0010), &[], 0.0078, 0.0016));
    for i in -3i32..=3 {
        let x = i as f32 * 0.0052;
        let slot = rounded(&[v2(x - 0.0011, -0.0150), v2(x + 0.0011, -0.0150), v2(x + 0.0011, -0.0030), v2(x - 0.0011, -0.0030)], 0.0010, 2);
        inlay(&mut lid, &Inlay { at: shift(at, 0.0, 0.0, 0.0010), outline: &slot, gap: -0.0030, lip: satin, wall: 0.0012, depth: 0.0030 });
    }
    m.append(&lid, Mat4::IDENTITY);
    m.append(&beam, Mat4::IDENTITY);
}

/// Centres of the roof lamps left and right of the middle, and radius of the lens.
const LAMP_X: f32 = 0.0425;
const LAMP_R: f32 = 0.0165;

/// Round lamp let into a plate: bright ring, domed lens with a prism ring, reflector and diode behind it.
fn lamp(m: &mut MeshBuffer, at: Mat4, r: f32) {
    lathe(m, surf(M::LampReflectorDark), at, &fillet(&[(v2(r + 0.0010, -0.0010), 0.0), (v2(r, -0.0010), 0.0), (v2(r * 0.72, -0.0075), 0.003), (v2(r * 0.26, -0.0115), 0.002), (v2(0.0, -0.0115), 0.0)], 5, false), 48);
    pin(m, surf(M::LampCell), shift(at, 0.0, 0.0, -0.0116), r * 0.17, 0.0014, 0.0004, 20);
    let lens = [(v2(0.0, -0.0006), 0.0), (v2(r, -0.0010), 0.0), (v2(r, 0.0004), 0.0), (v2(r * 0.93, 0.0013), 0.0006), (v2(r * 0.80, 0.0014), 0.0004), (v2(r * 0.78, 0.0010), 0.0003), (v2(r * 0.74, 0.0016), 0.0004), (v2(r * 0.40, 0.0024), 0.004), (v2(0.0, 0.0026), 0.0)];
    lathe(m, surf(M::LampLensClear), at, &fillet(&lens, 3, false), 48);
    ring(m, surf(M::Chrome), shift(at, 0.0, 0.0, -0.0020), r + 0.0001, r + 0.0021, 0.0044, 0.0009, 56);
}

/// Lamp under the dash over each footwell.
fn footwell_lamps(m: &mut MeshBuffer) {
    for (s, y) in [(1.0f32, 0.4745), (-1.0, 0.5030)] {
        let at = frame(v(0.3700 * s, y, 0.7550), v(0.0, -1.0, -0.12), Vec3::Z);
        let body = rounded(&rect(0.0420, 0.0200, 0.0), 0.0035, 4);
        let hole = offset(&body, -0.0030);
        extrude(m, surf(M::SatinBlackPlastic), shift(at, 0.0, 0.0, -0.0080), &body, &[hole.clone()], 0.0110, 0.0012);
        extrude(m, surf(M::LampReflectorDark), shift(at, 0.0, 0.0, -0.0070), &offset(&hole, 0.0010), &[], 0.0012, 0.0);
        extrude(m, surf(M::LampLensClear), shift(at, 0.0, 0.0, 0.0002), &offset(&hole, -0.0002), &[], 0.0020, 0.0006);
    }
}
