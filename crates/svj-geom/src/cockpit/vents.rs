//! Air vents at the ends of the dash, and what all vents share: moulded surround, deep duct, slats with a tab, and the thumb wheel beside them.
//! Shapes after close-ups of three cars; five slats in each opening.
//!
//! The end vents sit in a pod under the end of the padded top. It goes round the corner, with a slim second vent in its
//! side, and stands in a pocket of the leather, lined with a moulded tray.
use super::cut::{inlay, punch, Inlay};
use super::kit::*;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

/// Half width of the opening at its middle, half height, and how far its sides lean.
pub const END: Open = [0.0420, 0.0310, 0.0004];
pub type Open = [f32; 3];
/// Depth of the duct behind the surround, and of its front part, which is moulded in one piece with the surround.
const DEEP: f32 = 0.0440;
const SLEEVE: f32 = 0.0200;

/// Opening as a leaning quadrilateral. The side leans outwards at the top towards local +x.
pub fn opening([l, h, k]: Open, d: f32) -> Vec<Vec2> {
    offset(&[v2(-l + k, -h), v2(l - k, -h), v2(l + k, h), v2(-l - k, h)], d)
}

/// Corner of a line round the pod on the driver's side, and its radius. Solved from close-ups of both sides: the four
/// photographs agree within 2 mm on everything that faces the driver.
type Mark = (Vec3, f32);
/// Foot of the pod: down the inboard side of the frame past the tip of the wedge, along under the opening, round the
/// corner and forward beside the pad.
const FOOT: [Mark; 9] = [
    (v(0.6090, 0.7450, 0.8940), 0.0), (v(0.6174, 0.7292, 0.8850), 0.0020), (v(0.6407, 0.6995, 0.8610), 0.0060), (v(0.7000, 0.7005, 0.8740), 0.0020), (v(0.7560, 0.7010, 0.8860), 0.0200),
    (v(0.7660, 0.7060, 0.9180), 0.0100), (v(0.7750, 0.7130, 0.9550), 0.0100), (v(0.7930, 0.7260, 1.0350), 0.0100), (v(0.8080, 0.7380, 1.1100), 0.0),
];
/// Upper edge of the pod under the padded top, corner for corner.
const HEAD: [Mark; 9] = [
    (v(0.6070, 0.7630, 0.9080), 0.0), (v(0.6150, 0.7630, 0.9095), 0.0020), (v(0.6330, 0.7630, 0.9130), 0.0020), (v(0.6950, 0.7630, 0.9230), 0.0020), (v(0.7460, 0.7630, 0.9330), 0.0140),
    (v(0.7490, 0.7630, 0.9500), 0.0050), (v(0.7480, 0.7630, 0.9800), 0.0050), (v(0.7470, 0.7630, 1.0500), 0.0050), (v(0.7460, 0.7630, 1.1100), 0.0),
];
/// Lip of the tray. The leather starts here: it is one sheet with this pocket cut into it.
const LIP: [Mark; 9] = [
    (v(0.6080, 0.7440, 0.8880), 0.0), (v(0.6165, 0.7295, 0.8820), 0.0020), (v(0.6331, 0.7066, 0.8098), 0.0130), (v(0.7000, 0.7103, 0.8165), 0.0040), (v(0.7455, 0.7162, 0.8232), 0.0170),
    (v(0.7585, 0.7280, 0.8660), 0.0200), (v(0.7740, 0.7376, 0.9230), 0.0200), (v(0.7980, 0.7445, 1.0250), 0.0200), (v(0.8140, 0.7500, 1.1100), 0.0),
];
/// Pieces a line is cut into between two corners.
pub const PER: [usize; 8] = [3, 8, 6, 5, 4, 4, 6, 4];
/// Section of the tray: share of the way from the pod to the lip, height over the straight line between them.
const TRAY: [[f32; 2]; 11] = [
    [0.0, 0.0], [0.05, -0.0016], [0.20, -0.0030], [0.42, -0.0034], [0.65, -0.0024], [0.84, -0.0008], [0.93, 0.0004], [0.965, 0.0012], [0.99, 0.0012], [1.015, 0.0002], [1.025, -0.0030],
];

/// End vent on the driver's side, in the frame of its opening. The other one is its mirror image.
pub struct End(pub Mat4);

impl End {
    /// The face leans back by 35 degrees and rises a little towards the door.
    pub fn new() -> Self {
        Self(frame(v(0.6788, 0.7280, 0.8949), v(0.1627, 0.5702, -0.8052), Vec3::Y) * Mat4::from_rotation_z(-0.045))
    }

    fn line(marks: &[Mark]) -> Vec<Vec3> {
        round_row(marks, false, &PER)
    }

    /// Lip of the tray, from the strip down, along under the vent and forward beside the pod.
    pub fn lip() -> Vec<Vec3> {
        Self::line(&LIP)
    }

    /// Foot of the pod, piece for piece beside the lip.
    pub fn foot() -> Vec<Vec3> {
        Self::line(&FOOT)
    }

    /// Where the strip under the pad makes room for the pod.
    pub fn clear(m: &mut MeshBuffer, side: f32) {
        let hole = [v2(-0.1458, -0.0400), v2(0.1457, -0.0400), v2(0.1457, 0.0070), v2(-0.1458, 0.0070)];
        punch(m, frame(v(0.7542 * side, 0.7500, 0.9000), -Vec3::Z, Vec3::Y), &hole, 0.4000);
    }

    pub fn build(&self, m: &mut MeshBuffer) {
        let (foot, lip) = (Self::foot(), Self::lip());
        let up = v(0.0, 0.94, -0.34);
        // The hollow is shallower where the tray is narrow.
        let across = |a: &Vec3, b: &Vec3| {
            let mut line = TRAY.map(|[t, d]| a.lerp(*b, t) + up * (d * (a.distance(*b) / 0.030).min(1.0))).to_vec();
            // Its rim reaches down into the leather everywhere.
            line.push(*line.last().unwrap() + (*b - *a).normalize() * 0.0004 - up * 0.0040);
            line
        };
        let rows: Vec<Vec<Vec3>> = foot.iter().zip(&lip).map(|(a, b)| across(a, b)).collect();
        sheet(m, surf(M::SatinGreyPlastic), &rows, 0.0020, up);
        let pod = part(|m| {
            // The face is flat round the opening. Above, the frame turns back to the underside of the pad.
            let flat = self.0.inverse();
            let face = |p: Vec3| { let q = flat.transform_point3(p); p - self.0.z_axis.truncate() * (q.z * ((0.0720 + q.x) / 0.0100).clamp(0.0, 1.0)) };
            let rows: Vec<Vec<Vec3>> = foot
                .iter()
                .zip(&Self::line(&HEAD))
                .map(|(a, b)| {
                    // On into the pad, whose underside is not level.
                    let b = &(*b + (*b - *a) * (0.0060 / (b.y - a.y)));
                    let inwards = v(b.x - a.x, 0.0, 0.0).clamp_length_max(0.0200);
                    let turn = [face(*b) + v(0.0, 0.0015, -0.0050) + inwards * 0.1, *b + v(0.0, 0.0015, -0.0210) + inwards];
                    [*a].into_iter().chain([0.07, 0.25, 0.45, 0.65, 0.85, 1.0].map(|t| face(a.lerp(*b, t)))).chain(turn).collect()
                })
                .collect();
            sheet(m, surf(M::SatinGreyPlastic), &rows, 0.0025, self.0.z_axis.truncate());
            punch(m, self.0, &rounded(&opening(END, 0.0), 0.0025, 3), 0.010);
            inlay(m, &Inlay { at: self.wheel(), outline: &rounded(&slot(0.0), 0.0010, 2), gap: -1.0, lip: surf(M::SatinBlackPlastic), wall: 0.0012, depth: 0.0125 });
            self.second(m);
            // Fine dark edge of the opening, and what closes the pod beside the strip.
            let line = rounded(&opening(END, 0.0003), 0.0028, 3);
            extrude(m, surf(M::SatinBlackPlastic), shift(self.0, 0.0, 0.0, -0.0032), &line, &[rounded(&opening(END, 0.0), 0.0025, 3)], 0.0033, 0.0);
            let cheek = [v2(0.7340, 0.8850), v2(0.7395, 0.8752), v2(0.7680, 0.8752), v2(0.7680, 0.9500), v2(0.7340, 0.9500)];
            extrude(m, surf(M::SatinBlackPlastic), Mat4::from_cols(Vec3::Y.extend(0.0), Vec3::Z.extend(0.0), Vec3::X.extend(0.0), v(0.6005, 0.0, 0.0).extend(1.0)), &cheek, &[], 0.0088, 0.0006);
        });
        m.append(&pod, Mat4::IDENTITY);
        louvres(m, self.0, END, 0.62, 0.0150, -0.0058, DEEP);
        vanes(m, self.0, END, 7, -0.0220);
        thumb_wheel(m, self.wheel());
    }

    /// The thumb wheel lies outboard of the opening.
    fn wheel(&self) -> Mat4 {
        shift(self.0, -0.0508, 0.0012, 0.0)
    }

    /// Slim vent in the side of the pod: upright, with three slats that lean back.
    fn second(&self, m: &mut MeshBuffer) {
        let (near, far) = (v(0.7599, 0.7345, 0.9360), v(0.7650, 0.7345, 0.9660));
        let side = (far - near).cross(v(-0.52, 1.0, 0.05)).normalize();
        let f = frame((near + far) * 0.5, side * side.x.signum(), Vec3::Y);
        let hole = rounded(&[v2(-0.0125, -0.0170), v2(0.0125, -0.0170), v2(0.0125, 0.0190), v2(-0.0125, 0.0190)], 0.0020, 3);
        inlay(m, &Inlay { at: f, outline: &hole, gap: -1.0, lip: surf(M::SatinBlackPlastic), wall: 0.0014, depth: 0.0150 });
        extrude(m, surf(M::SatinBlackPlastic), shift(f, 0.0, 0.0, -0.0120), &offset(&hole, 0.0016), &[hole.clone()], 0.0126, 0.0004);
        for x in [-0.0062f32, 0.0, 0.0062] {
            bevel_box(m, surf(M::SatinBlackPlastic), shift(f, x, 0.0010, -0.0070) * Mat4::from_rotation_y(0.5), Vec3::new(0.0014, 0.0362, 0.0110), 0.0004);
        }
    }
}

pub fn slot(d: f32) -> Vec<Vec2> {
    offset(&rect(0.0084, 0.0314, 0.0), d)
}

/// Depth of the ducts in the middle of the dash: up to 7 mm before the frame of the tub.
const MIDDLE_DEEP: f32 = 0.0680;

/// Duct of a vent with its slats at the usual rise.
pub fn duct(m: &mut MeshBuffer, f: Mat4, open: Open) {
    louvres(m, f, open, 0.46, 0.0200, 0.0, MIDDLE_DEEP);
    vanes(m, f, open, 6, -0.0240);
}

/// Duct with its back wall, five thin slats and the tab. `rise`: how much the slats climb on
/// their way into the duct; they lie level in the car, whatever the face of the vent does. `long`: their depth. `deep`: that of the duct.
fn louvres(m: &mut MeshBuffer, f: Mat4, open: Open, rise: f32, long: f32, tab_x: f32, deep: f32) {
    let hole = rounded(&opening(open, 0.0001), 0.0016, 3);
    let around = rounded(&opening(open, 0.0022), 0.0026, 3);
    extrude(m, surf(M::SatinBlackPlastic), shift(f, 0.0, 0.0, -SLEEVE), &around, &[hole.clone()], SLEEVE - 0.0016, 0.0);
    // Its front edge stays matt: a bright line round the opening is not there in any photograph.
    extrude(m, surf(M::MatteBlackCavity), shift(f, 0.0, 0.0, -0.0016), &around, &[hole.clone()], 0.0012, 0.0004);
    extrude(m, surf(M::MatteBlackCavity), shift(f, 0.0, 0.0, -deep), &around, &[hole], deep - SLEEVE, 0.0);
    extrude(m, surf(M::MatteBlackCavity), shift(f, 0.0, 0.0, -deep - 0.0010), &opening(open, 0.0016), &[], 0.0016, 0.0);
    let [l, h, k] = open;
    let across = |x: f32| shift(f, x, 0.0, 0.0) * Mat4::from_cols(Vec3::Y.extend(0.0), Vec3::Z.extend(0.0), Vec3::X.extend(0.0), glam::Vec4::W);
    let pitch = 2.0 * h / 5.8;
    let low = |i: usize| (i as f32 - 2.0) * pitch - 0.0013;
    for i in 0..5 {
        let y = low(i);
        let reach = l + k * y / h;
        // Thick rounded nose, thin tail.
        let blade = [v2(0.0, 0.0010), v2(0.0010, 0.0), v2(0.0010 + 0.0030 * rise, -0.0030), v2(long * rise + 0.0005, -long), v2(long * rise - 0.0003, -long - 0.0003), v2(0.0034 * rise - 0.0012, -0.0034), v2(-0.0010, 0.0)].map(|p| p + v2(y, -0.0022));
        extrude(m, surf(M::SatinBlackPlastic), across(-reach), &rounded(&blade, 0.0006, 2), &[], reach * 2.0, 0.0);
    }
    // Tab on the middle slat: a ribbed grip as broad as a finger, level like the slat, with a bright band along its edge.
    let (wide, y) = (0.38 * l, low(2));
    let grip = shift(f, tab_x, y, 0.0) * Mat4::from_rotation_x(rise.atan());
    let along = |x: f32| shift(grip, x, 0.0, 0.0) * Mat4::from_cols(Vec3::Y.extend(0.0), Vec3::Z.extend(0.0), Vec3::X.extend(0.0), glam::Vec4::W);
    let tab = [v2(-0.0040, -0.0040), v2(-0.0044, 0.0060), v2(-0.0026, 0.0090), v2(0.0012, 0.0092), v2(0.0030, 0.0074), v2(0.0030, -0.0040)];
    extrude(m, surf(M::SatinBlackPlastic), along(-wide), &rounded(&tab, 0.0014, 4), &[], 2.0 * wide, 0.0016);
    // Fine ribs that run to the driver, over and under it.
    for i in 0..17 {
        for y in [0.0031, -0.0043] {
            bevel_box(m, surf(M::InteriorPlastic), shift(grip, (i as f32 / 16.0 - 0.5) * (2.0 * wide - 0.0050), y, 0.0018), Vec3::new(0.0008, 0.0005, 0.0084), 0.0002);
        }
    }
    let band = rounded(&rect(2.0 * wide - 0.0030, 0.0027, 0.0), 0.0013, 4);
    extrude(m, surf(M::Chrome), shift(grip, 0.0, 0.0010, 0.0083) * Mat4::from_rotation_x(-0.45), &band, &[], 0.0012, 0.0005);
}

/// Row of upright blades behind the slats, from `z` on; their front edges catch the light. In the middle vents they stand
/// 13 mm apart (`06_screen_vents_t8H2iQAirOs_0202`).
fn vanes(m: &mut MeshBuffer, f: Mat4, [l, h, _]: Open, n: usize, z: f32) {
    for i in 0..n {
        let x = (i as f32 + 0.5 - n as f32 * 0.5) * 2.0 * l / (n as f32 + 0.3);
        bevel_box(m, surf(M::SatinBlackPlastic), shift(f, x, 0.0, z - 0.0070) * Mat4::from_rotation_y(0.16), Vec3::new(0.0012, 2.0 * h - 0.0002, 0.0140), 0.0004);
    }
}

/// Edge of a knurled wheel in its slot, with the red marks that show its setting: a wedge below, bars that get shorter above.
pub fn thumb_wheel(m: &mut MeshBuffer, f: Mat4) {
    /// Radius, and how far the wheel stands out of its slot.
    const R: f32 = 0.0200;
    const PROUD: f32 = 0.0040;
    let x = Mat4::from_cols(Vec3::Y.extend(0.0), Vec3::Z.extend(0.0), Vec3::X.extend(0.0), glam::Vec4::W);
    extrude(m, surf(M::InteriorPlastic), shift(f, -0.0031, 0.0, PROUD - R) * x, &toothed(72, R - 0.0005, R, 0.35, 0.25), &[], 0.0062, 0.0003);
    extrude(m, surf(M::MatteBlackCavity), shift(f, 0.0, 0.0, -0.0140), &slot(0.0010), &[], 0.0020, 0.0);
    let at = |a: f32| shift(f, 0.0, 0.0, PROUD - R) * Mat4::from_rotation_x(-a) * Mat4::from_translation(Vec3::Z * R);
    for i in 0..5 {
        let a = -0.28 + 0.165 * i as f32;
        bevel_box(m, surf(M::StartButtonLit), at(a), Vec3::new(0.0030 - 0.0003 * i as f32, 0.0016 - 0.0002 * i as f32, 0.0005), 0.0001);
    }
    extrude(m, surf(M::StartButtonLit), at(-0.47), &[v2(0.0, -0.0014), v2(0.0017, 0.0012), v2(-0.0017, 0.0012)], &[], 0.0003, 0.0);
}
