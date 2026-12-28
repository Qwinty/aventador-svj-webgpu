//! Water radiators ahead of the rear wheels with fan, shroud and pipes, and the three oil coolers in the
//! rear corners. Every pipe ends in a part at both ends.
//!
//! After photographs of stripped cars: `15_…66SZflIvUAU` and `7hgHHb-wrCE_0138` (left side of an LP700-4),
//! `13_…4hs3rzsEMug_0104` and `17_…0739` (tail of an SVJ). Which pipe carries what is read from its route.
use super::ancillaries::stub;
use super::coolant_pump::{HOSE_R, NECK_R};
use super::dressing::foil_pipe;
use super::{both_sides, mirror_x, ROUND_LARGE, ROUND_PIPE};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::TAU;
use glam::{Mat4, Vec3};
use svj_core::hardpoints::{corner_side, mirror, v, COOLANT_HOSES};
use svj_core::{MaterialId as M, PartId};

const PART: PartId = PartId::MonocoqueStatic;
const BLACK: Surf = Surf { mat: M::SatinBlackPlastic, part: PART };
const BRIGHT: Surf = Surf { mat: M::AluminumMachined, part: PART };
const RUBBER: Surf = Surf { mat: M::HoseRubber, part: PART };

/// Radiator plane: lower edge in the middle, leaning back by the angle between duct and wheel arch.
const FOOT: Vec3 = v(0.8320, 0.1800, -0.7830);
const LEAN: f32 = 0.3630;
const HEIGHT: f32 = 0.6500;
/// Half width of the core and width of the tank on either side of it.
const CORE: f32 = 0.0950;
const TANK: f32 = 0.0330;
/// Front of the frame round the core, along local Z.
pub const FRAME_FACE: f32 = 0.0364;
/// Rear wall of the tub beside the engine.
const TUB_Z: f32 = -0.6100;
/// Front of the tail coolers and the height of their lower edges.
const COOLER_Z: f32 = -1.8050;

/// Water pipe over the wheel arch, left: from the radiator's hose to the tee behind the wheel.
const TEE: Vec3 = v(0.6420, 0.7760, -1.7200);
/// Foil pipe across the car, left half from the middle outwards.
const ACROSS: [Vec3; 8] = [v(0.0, 0.6000, -1.7830), v(0.2620, 0.6000, -1.7690), v(0.3600, 0.5920, -1.7480), v(0.4500, 0.5820, -1.7470), v(0.5400, 0.5930, -1.7500), v(0.5950, 0.6250, -1.7500), v(0.6200, 0.6800, -1.7420), v(0.6340, 0.7440, -1.7280)];

pub fn build(m: &mut MeshBuffer) {
    let mut half = MeshBuffer::default();
    radiator(&mut half);
    water(&mut half);
    both_sides(m, &half);
    (0..2).for_each(|i| lower_hose(m, i));
    // Left the water goes on from the tee into the coolant pipe of the bay.
    let on = [TEE + v(0.0060, 0.0, 0.0), TEE - v(0.0240, 0.0160, -0.0200), v(0.6050, 0.7180, -1.5900), v(0.5920, 0.6720, -1.4300)];
    tube(m, BRIGHT, &bend(&on, 0.0300, 6), 0.0125, 24);
    // The pipe that joins the two water circuits, ahead of the silencer.
    let mut all: Vec<Vec3> = ACROSS.iter().skip(1).rev().map(|p| v(-p.x, p.y, p.z)).collect();
    all.extend(ACROSS);
    all.insert(0, v(-TEE.x, TEE.y - 0.0060, TEE.z));
    all.push(TEE - Vec3::Y * 0.0060);
    foil_pipe(m, BRIGHT, &all, 0.0160);
    left_cooler(m);
    let mut half = MeshBuffer::default();
    right_coolers(&mut half);
    m.append(&half, mirror_x());
}

/// Local X outboard, Y up the radiator, Z towards the air that comes in.
pub fn plane() -> Mat4 {
    Mat4::from_translation(FOOT) * Mat4::from_rotation_x(-LEAN)
}

fn radiator(m: &mut MeshBuffer) {
    let f = plane();
    let at = |x: f32, y: f32, z: f32| f * Mat4::from_translation(v(x, y, z));
    // Core: flat tubes with the dark of the fins between them.
    bevel_box(m, BLACK.with(M::MatteBlackCavity), at(0.0, HEIGHT * 0.5, 0.0), v(CORE * 2.0 + 0.0020, HEIGHT - 0.0060, 0.0300), 0.0);
    let n = 48;
    for i in 0..n {
        let y = 0.0060 + (HEIGHT - 0.0120) * i as f32 / (n - 1) as f32;
        bevel_box(m, BRIGHT.with(M::AluminumCast), at(0.0, y, 0.0), v(CORE * 2.0 + 0.0040, 0.0034, 0.0400), 0.0);
    }
    // Tanks along both sides with cast ends; the outer one is what one sees from the side.
    let cast = BRIGHT.with(M::AluminumCast);
    for x in [-(CORE + TANK * 0.5), CORE + TANK * 0.5] {
        bevel_box(m, BRIGHT, at(x, HEIGHT * 0.5, 0.0), v(TANK, HEIGHT, 0.0580), 0.0060);
        for y in [-0.0100, HEIGHT + 0.0060] {
            bevel_box(m, cast, at(x, y, 0.0), v(TANK + 0.0060, 0.0320, 0.0640), 0.0070);
        }
    }
    for y in [0.2000, 0.4700] {
        let slot = hull(&[(v2(-0.0060, 0.0), 0.0060), (v2(0.0070, 0.0120), 0.0060)], 12);
        extrude(m, BLACK.with(M::MatteBlackCavity), f * Mat4::from_translation(v(CORE + TANK - 0.0002, y, 0.0040)) * Mat4::from_rotation_y(core::f32::consts::FRAC_PI_2), &slot, &[], 0.0008, 0.0);
    }
    // Black frame in front of the core, open to the duct.
    let (w, z) = (CORE + TANK - 0.0006, FRAME_FACE - 0.0080);
    let outer = rounded(&[v2(-w, -0.0240), v2(w, -0.0240), v2(w, HEIGHT + 0.0200), v2(-w, HEIGHT + 0.0200)], 0.0060, 3);
    let inner = rounded(&[v2(-CORE + 0.0040, 0.0060), v2(CORE - 0.0040, 0.0060), v2(CORE - 0.0040, HEIGHT - 0.0060), v2(-CORE + 0.0040, HEIGHT - 0.0060)], 0.0060, 3);
    extrude(m, BLACK, at(0.0, 0.0, z), &outer, &[inner], 0.0080, 0.0016);
    for (x, y) in [(-w + 0.0140, 0.1000), (w - 0.0140, 0.1000), (-w + 0.0140, 0.5500), (w - 0.0140, 0.5500)] {
        hex_bolt(m, BLACK.with(M::HardwareZinc), at(x, y, z + 0.0080), 0.0080, true);
    }
    // Arm at the foot to the tub.
    let foot = f.transform_point3(v(-CORE - 0.0180, 0.0100, 0.0330));
    sweep(m, BLACK.with(M::HardwareBlackOxide), &bend(&[foot, v(0.6900, 0.2050, -0.7000), v(0.6500, 0.2050, -0.6060)], 0.0300, 4), &rect(0.0300, 0.0060, 0.0012), Vec3::Y);
    // Strut from the inner tank to a pad on the tub's rear wall, half way up.
    let iron = BLACK.with(M::HardwareBlackOxide);
    let wall = v(0.6100, 0.5300, TUB_Z);
    let side = FOOT.x - CORE - TANK - 0.0029;
    let strut = [v(side, 0.4980, -0.9260), v(side, 0.4980, -0.8720), wall - Vec3::Z * 0.0200, wall - Vec3::Z * 0.0040];
    sweep(m, iron, &bend(&strut, 0.0120, 4), &rect(0.0060, 0.0300, 0.0012), Vec3::Y);
    bevel_box(m, iron, Mat4::from_translation(wall - Vec3::Z * 0.0025), v(0.0360, 0.0800, 0.0060), 0.0010);
    for y in [-0.0280, 0.0280] {
        hex_bolt(m, iron.with(M::HardwareZinc), axis(wall + v(0.0, y, -0.0055), -Vec3::Z), 0.0100, true);
    }
    for z in [-0.9150, -0.8920] {
        hex_bolt(m, iron.with(M::HardwareZinc), axis(v(side - 0.0030, 0.4980, z), -Vec3::X), 0.0080, true);
    }

    // Shroud behind the core with the fan; ribs run from the opening to the corners.
    let (fan, r) = (0.2100f32, 0.1000f32);
    let sheet = rounded(&[v2(-w + 0.0060, 0.0060), v2(w - 0.0060, 0.0060), v2(w - 0.0060, HEIGHT - 0.0060), v2(-w + 0.0060, HEIGHT - 0.0060)], 0.0140, 4);
    let hole = circle(v2(0.0, fan), r, 40);
    extrude(m, BLACK, at(0.0, 0.0, -0.0480), &sheet, &[hole], 0.0200, 0.0030);
    ring(m, BLACK, at(0.0, fan, -0.0560), r - 0.0010, r + 0.0060, 0.0100, 0.0020, ROUND_LARGE);
    for (y, d) in [(0.3700, 0.0100), (0.4300, 0.0120), (0.4900, 0.0100), (0.5500, 0.0080)] {
        bevel_box(m, BLACK, at(0.0, y, -0.0480), v(w * 1.7, 0.0070, d), 0.0015);
    }
    let motor = [(v2(0.0, -0.0170), 0.0), (v2(0.0300, -0.0170), 0.004), (v2(0.0300, 0.0060), 0.002), (v2(0.0340, 0.0060), 0.002), (v2(0.0340, 0.0200), 0.003), (v2(0.0, 0.0200), 0.0)];
    lathe(m, BLACK, at(0.0, fan, -0.0480), &fillet(&motor, 3, false), ROUND_PIPE);
    for i in 0..4 {
        let a = (i as f32 + 0.5) / 4.0 * TAU;
        let arm = [v(a.cos() * 0.0280, fan + a.sin() * 0.0280, -0.0510), v(a.cos() * (r + 0.0030), fan + a.sin() * (r + 0.0030), -0.0510)].map(|p| f.transform_point3(p));
        sweep(m, BLACK, &arm, &rect(0.0070, 0.0050, 0.0010), f.transform_vector3(Vec3::Z));
    }
    for i in 0..7 {
        let a = i as f32 / 7.0 * TAU;
        let blade = at(0.0, fan, -0.0370) * Mat4::from_rotation_z(a) * Mat4::from_translation(v(0.0620, 0.0, 0.0)) * Mat4::from_rotation_x(0.42);
        bevel_box(m, BLACK, blade, v(0.0660, 0.0340, 0.0020), 0.0006);
    }
}

/// Bright band round a pipe where hose and metal meet.
fn band(m: &mut MeshBuffer, p: Vec3, d: Vec3, r: f32) {
    hose_clamp(m, BRIGHT.with(M::SteelPolished), axis(p, d.normalize()), r + 0.0004, 0.0080);
}

/// Water side of one radiator, left: over the wheel to the engine, forward to the tub.
fn water(m: &mut MeshBuffer) {
    let f = plane();
    let back = f.transform_vector3(-Vec3::Z);
    let inner = -(CORE + TANK * 0.5);
    let grey = BRIGHT.with(M::AluminumCast);
    // Top hose, then the long pipe above the arch to the tee behind the wheel.
    let top = f.transform_point3(v(inner, 0.6000, -0.0290));
    stub(m, grey, top + back * 0.0054, -back, 0.0160, 0.0100);
    let start = v(0.7240, 0.8060, -1.2100);
    hose(m, RUBBER, &spline(&[top + back * 0.0054, top + back * 0.0200, v(0.7215, 0.7290, -1.0740), v(0.7230, 0.7480, -1.1140), v(0.7240, 0.7900, -1.1520), v(0.7240, 0.8050, -1.1880), start - Vec3::Z * 0.0160], 8), 0.0160);
    let long = [start, v(0.7240, 0.8060, -1.4500), v(0.7080, 0.8000, -1.6700), TEE + v(0.0100, 0.0040, 0.0100), TEE - v(0.0060, 0.0040, 0.0)];
    tube(m, grey, &bend(&long, 0.0400, 8), 0.0135, 24);
    ring(m, grey, axis(TEE - Vec3::Y * 0.0200, Vec3::Y), 0.0150, 0.0195, 0.0120, 0.0020, ROUND_PIPE);

    // Thinner pipe from the top end forward, above the duct, and down to its union on the tub.
    let cap = f.transform_point3(v(inner, HEIGHT + 0.0200, 0.0));
    stub(m, grey, cap + Vec3::Y * 0.0060, -Vec3::Y, 0.0110, 0.0100);
    let run = [cap + Vec3::Y * 0.0060, v(cap.x, 0.8440, cap.z), v(0.7280, 0.8380, -0.9100), v(0.7100, 0.8260, -0.7200), v(0.6520, 0.8000, -0.6550), v(0.6520, 0.4600, -0.6500), v(0.6520, 0.4000, -0.6500), v(0.6520, 0.4000, -0.6060)];
    tube(m, RUBBER, &bend(&run, 0.0240, 6), 0.0105, 20);
    for (a, b, t) in [(1, 2, 0.35), (4, 5, 0.75)] {
        band(m, run[a].lerp(run[b], t), run[b] - run[a], 0.0105);
    }
    ring(m, grey, axis(v(0.6520, 0.4000, -0.6200), -Vec3::Z), 0.0100, 0.0160, 0.0120, 0.0020, 24);
}

/// Bottom hose of the radiator, left or right, through the wall of the bay to a neck on a clip. From there the flexible piece
/// of `coolant_pump.rs` leads on: the engine rolls, this stands still.
fn lower_hose(m: &mut MeshBuffer, i: usize) {
    let on = |p: Vec3| mirror(p, corner_side(i));
    let f = plane();
    let back = f.transform_vector3(-Vec3::Z);
    let grey = Surf::new(M::AluminumCast, PartId::EngineBayTrim);
    let low = f.transform_point3(v(-(CORE + TANK * 0.5), 0.0380, -0.0290));
    stub(m, BRIGHT.with(M::AluminumCast), on(low + back * 0.0054), on(-back), HOSE_R, 0.0100);
    let [engine, body] = COOLANT_HOSES[i];
    let d = (body - engine).normalize();
    let end = body + d * 0.0420;
    let mut path = [low + back * 0.0054, low + back * 0.0200, v(0.7000, 0.2080, -0.8740), v(0.6400, 0.2300, -0.8640), v(0.5600, 0.2520, -0.8420), v(0.5060, 0.2620, -0.8320), v(0.4300, 0.2700, -0.8250)].map(on).to_vec();
    path.extend([end + d * 0.0200, end]);
    hose(m, Surf::new(M::HoseRubber, PartId::EngineBayTrim), &spline(&path, 6), HOSE_R);
    ring(m, RUBBER.with(M::RubberSeal), axis(on(v(0.5010, 0.2628, -0.8314)), on(v(0.98, -0.16, -0.08).normalize())), 0.0180, 0.0260, 0.0100, 0.0020, ROUND_PIPE);
    // Neck between both: 15 mm deep in the cuff of the flexible piece, a bead before either hose.
    pin(m, grey, axis(end + d * 0.0140, -d), NECK_R, 0.0140 + 0.0420 + 0.0150, 0.0010, 24);
    for t in [0.0050, 0.0360] {
        ring(m, grey, axis(body + d * t, d), 0.0130, HOSE_R * 1.08, 0.0040, 0.0012, 24);
    }
}

/// Oil cooler with tubes across between two tanks: outer edges in X, height, Z of the front face.
struct Cooler {
    x: [f32; 2],
    y: [f32; 2],
    z: f32,
    depth: f32,
    /// Fins stand upright instead of lying.
    upright: bool,
}

impl Cooler {
    fn build(&self, m: &mut MeshBuffer) {
        let ([x0, x1], [y0, y1]) = (self.x, self.y);
        let (cx, cy, cz) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5, self.z - self.depth * 0.5);
        let at = |x: f32, y: f32| Mat4::from_translation(v(x, y, cz));
        let t = 0.0220;
        for x in [x0 + t * 0.5, x1 - t * 0.5] {
            bevel_box(m, BLACK, at(x, cy), v(t, y1 - y0, self.depth), 0.0040);
        }
        let (w, h) = (x1 - x0 - 2.0 * t, y1 - y0);
        bevel_box(m, BLACK.with(M::MatteBlackCavity), at(cx, cy), v(w + 0.0010, h - 0.0070, self.depth * 0.6), 0.0);
        let along = if self.upright { w } else { h };
        let n = (along / 0.0115) as usize;
        for i in 0..n {
            let s = along * ((i as f32 + 0.5) / n as f32 - 0.5);
            let (place, size) = if self.upright { (at(cx + s, cy), v(0.0026, h, self.depth * 0.84)) } else { (at(cx, cy + s), v(w + 0.0030, 0.0032, self.depth * 0.84)) };
            bevel_box(m, BLACK, place, size, 0.0);
        }
        for y in [y0 + 0.0020, y1 - 0.0020] {
            bevel_box(m, BLACK, at(cx, y), v(w + 0.0040, 0.0060, self.depth * 0.92), 0.0010);
        }
    }

    /// Ears on the upright of the tail frame.
    fn ears(&self, m: &mut MeshBuffer) {
        for y in [self.y[0] + 0.0500, self.y[1] - 0.1000] {
            let x = [0.4640, self.x[0] + 0.0030];
            bevel_box(m, BLACK.with(M::HardwareBlackOxide), Mat4::from_translation(v((x[0] + x[1]) * 0.5, y, -1.8540)), v(x[1] - x[0], 0.0300, 0.0060), 0.0010);
            hex_bolt(m, BLACK.with(M::HardwareZinc), axis(v(0.4840, y, -1.8570), -Vec3::Z), 0.0090, true);
        }
    }
}

/// Where the left cooler's foil pipes start on the oil tank: height and Z.
const TANK_LEFT: [(f32, f32); 2] = [(0.2900, -1.6700), (0.3220, -1.6980)];

/// The big cooler in the left corner with its bright return bend on top, on the pipes of the oil tank.
fn left_cooler(m: &mut MeshBuffer) {
    let c = Cooler { x: [0.5060, 0.7980], y: [0.5200, 0.7680], z: COOLER_Z, depth: 0.0500, upright: false };
    c.build(m);
    c.ears(m);
    // Bright tray below, black shield on the outer end.
    bevel_box(m, BRIGHT, Mat4::from_translation(v(0.6400, 0.5176, COOLER_Z - 0.0250)), v(0.3300, 0.0040, 0.0560), 0.0010);
    bevel_box(m, BLACK, Mat4::from_translation(v(0.7990, 0.6400, COOLER_Z - 0.0200)), v(0.0040, 0.2700, 0.0664), 0.0010);
    for (y, z) in TANK_LEFT {
        ring(m, BRIGHT.with(M::AluminumCast), axis(v(0.1470, y, z), Vec3::X), 0.0120, 0.0175, 0.0050, 0.0014, 20);
    }
    // Feed to the foot of the inner tank.
    let port = v(0.5170, 0.5600, COOLER_Z);
    stub(m, BRIGHT, port + Vec3::Z * 0.0100, -Vec3::Z, 0.0130, 0.0140);
    let (y, z) = TANK_LEFT[0];
    foil_pipe(m, BRIGHT, &[v(0.1400, y, z), v(0.2300, y, z), v(0.3000, y + 0.0040, z - 0.0020), v(0.3900, y + 0.0200, z - 0.0100), v(0.4700, 0.3900, -1.7100), v(0.5080, 0.4900, -1.7480), v(0.5170, 0.5500, -1.7760), port + Vec3::Z * 0.0100], 0.0135);
    // Return below the core and up in front of the outer tank; the bend on top is bare metal.
    let (y, z) = TANK_LEFT[1];
    let joint = v(0.7500, 0.4900, -1.7820);
    foil_pipe(m, BRIGHT, &[v(0.1400, y, z), v(0.2300, y, z), v(0.3000, y + 0.0040, z - 0.0020), v(0.3900, y + 0.0060, z - 0.0100), v(0.4900, 0.3700, -1.7420), v(0.6000, 0.4300, -1.7700), v(0.7000, 0.4660, -1.7820), joint], 0.0135);
    let top = v(0.7870, 0.7680, COOLER_Z - 0.0300);
    let up = [joint - v(0.0100, 0.0040, 0.0), joint + v(0.0370, 0.0200, 0.0), v(0.7870, 0.7960, -1.7820), v(0.7870, 0.7960, top.z), top - Vec3::Y * 0.0080];
    tube(m, BRIGHT, &bend(&up, 0.0170, 8), 0.0100, 24);
    ring(m, BRIGHT.with(M::AluminumCast), axis(top - Vec3::Y * 0.0010, Vec3::Y), 0.0095, 0.0150, 0.0080, 0.0016, 24);
}

/// The two coolers in the right corner, one behind the other, written on the left. Oil passes the inner one
/// first and comes back over its top.
fn right_coolers(m: &mut MeshBuffer) {
    let near = Cooler { x: [0.5120, 0.6640], y: [0.4700, 0.7580], z: COOLER_Z - 0.0200, depth: 0.0400, upright: false };
    let far = Cooler { x: [0.6500, 0.8300], y: [0.5000, 0.7600], z: COOLER_Z + 0.0240, depth: 0.0380, upright: true };
    near.build(m);
    near.ears(m);
    far.build(m);
    // Lug between the two.
    for y in [0.5400, 0.7000] {
        bevel_box(m, BLACK.with(M::HardwareBlackOxide), Mat4::from_translation(v(0.6560, y, COOLER_Z - 0.0170)), v(0.0100, 0.0240, 0.0120), 0.0010);
    }
    // Jumper from the inner to the outer cooler, under their lower edges.
    let (a, b) = (v(0.6530, 0.4700, near.z - 0.0200), v(0.6610, 0.5000, far.z - 0.0190));
    let jump = [a + Vec3::Y * 0.0060, v(a.x, 0.4400, a.z), v(b.x, 0.4400, b.z), b + Vec3::Y * 0.0060];
    tube(m, BRIGHT, &bend(&jump, 0.0140, 6), 0.0090, 20);
    // Feed and return between the tank and the pair: metal under the box, rubber at the end.
    for (k, (y, z)) in [(0.2660, -1.6860), (0.3020, -1.7180)].into_iter().enumerate() {
        let joint = v(0.3560 + 0.0100 * k as f32, y + 0.0120, z - 0.0060);
        tube(m, BRIGHT, &bend(&[v(0.1440, y, z), v(0.2500, y, z), v(0.2900, y + 0.0120, z - 0.0060), joint], 0.0300, 5), 0.0105, 20);
        ring(m, BRIGHT.with(M::AluminumCast), axis(v(0.1470, y, z), Vec3::X), 0.0100, 0.0135, 0.0040, 0.0014, 20);
        // Two-bolt flange in the middle.
        let f = frame(v(0.2230, y, z), Vec3::X, Vec3::Y);
        extrude(m, BRIGHT.with(M::AluminumCast), f, &hull(&[(v2(0.0, 0.0), 0.0150), (v2(0.0, 0.0200), 0.0060)], 20), &[], 0.0100, 0.0012);
        hex_bolt(m, BRIGHT.with(M::HardwareZinc), shift(f, 0.0, 0.0200, 0.0100), 0.0070, false);
        let from = [joint - Vec3::X * 0.0220, joint + Vec3::X * 0.0100];
        let path = if k == 0 {
            let port = v(0.5230, 0.5080, near.z);
            stub(m, BRIGHT, port + Vec3::Z * 0.0100, -Vec3::Z, 0.0128, 0.0140);
            vec![from[0], from[1], v(0.4400, 0.3000, -1.7080), v(0.5000, 0.3900, -1.7420), v(0.5230, 0.4800, -1.7760), v(0.5230, 0.5060, -1.7960), port + Vec3::Z * 0.0100]
        } else {
            let port = v(0.8190, 0.7600, far.z - 0.0190);
            stub(m, BRIGHT, port + Vec3::Y * 0.0100, -Vec3::Y, 0.0110, 0.0140);
            vec![from[0], from[1], v(0.4400, 0.3300, -1.7400), v(0.5500, 0.3900, -1.7680), v(0.7200, 0.4500, -1.7880), v(0.8300, 0.5100, -1.7840), v(0.8520, 0.6200, -1.7740), v(0.8520, 0.7300, -1.7740), v(0.8480, 0.7860, -1.7780), v(0.8360, 0.8080, -1.7870), v(0.8220, 0.7990, -1.7970), port + Vec3::Y * 0.0100]
        };
        hose(m, RUBBER, &spline(&path, 7), if k == 0 { 0.0128 } else { 0.0110 });
    }
}
