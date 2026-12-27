//! Seven-speed ISR gearbox ahead of the engine: twin-plate clutch, shafts, eight gear pairs, four
//! independent shift rods, ribbed housing. After OEM diagram 05.
use super::driveline::bevel;
use super::steel::{grind_teeth, BODY, GROUND};
use super::ROUND;
use crate::engine_bay::{loft::*, open};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::crank::CRANK_Y;
use svj_core::hardpoints::{v, CLUTCH_Z, GEARBOX_FRONT_Z, INPUT_SHAFT, OUTPUT_SHAFT, REAR_FINAL_DRIVE};
use svj_core::{MaterialId as M, PartId};
use svj_sim::drives::{CROWN_TEETH, REVERSE_IDLER, REVERSE_IDLER_TEETH};
use svj_sim::powertrain::{CLUTCH_LIFT, GEAR_TEETH};

const IN: Vec2 = Vec2::from_array(INPUT_SHAFT);
const OUT: Vec2 = Vec2::from_array(OUTPUT_SHAFT);
/// Gear groups from the tail forwards: centre Z, gear behind the sleeve, gear ahead of it, rod.
const GROUPS: [(f32, usize, usize, usize); 4] = [(-0.440, 0, 6, 3), (-0.312, 3, 1, 0), (-0.184, 4, 2, 1), (-0.056, 7, 5, 2)];
/// Gear faces, measured from the middle of the sleeve.
const GEAR_NEAR: f32 = 0.0235;
const GEAR_W: f32 = 0.0250;
/// Dogs of the gears, teeth of the blocker rings and the hub inside the sleeve have one outline.
const DOG_R: f32 = 0.0385;
const DOG_TEETH: usize = 36;
/// Sleeve: outer radius and half its width.
const SLEEVE_R: f32 = 0.0500;
const SLEEVE_HALF: f32 = 0.0115;
/// Rod centres. Each clears the gears of both shafts.
const RODS: [Vec2; 4] = [v2(0.0770, 0.2780), v2(-0.0770, 0.2780), v2(0.1010, 0.2340), v2(-0.1010, 0.2340)];
const ROD_R: f32 = 0.0075;
const SHAFT_IN_R: f32 = 0.0140;
const SHAFT_OUT_R: f32 = 0.0165;
/// Under the crank only a slim shaft fits.
const TAIL_SHAFT_R: f32 = 0.0115;
/// Clutch radius: the output shaft passes right below it.
const CLUTCH_R: f32 = 0.0740;
/// Front faces of the two clutch discs from the flywheel's back, and how thick they are.
const DISCS: [f32; 2] = [0.0141, 0.0239];
const DISC_W: f32 = 0.0046;
/// Pitch radius of the rear crown wheel, as large as the crank leaves room for.
pub const CROWN_R: f32 = 0.0320;
/// Helix advance of the driving gears over their width, radians.
const HELIX: f32 = 0.16;
/// Bearing walls of the housing.
const WALLS: [f32; 5] = [-0.5060, -0.3760, -0.2480, -0.1200, 0.0140];

fn at(c: Vec2, z: f32) -> Mat4 {
    Mat4::from_translation(c.extend(z))
}

/// Tooth module that puts a pair on the common centre distance. Reverse has an idler gear between
/// its two wheels, so they are cut smaller and do not reach each other.
fn module(gear: usize) -> f32 {
    let [a, b] = GEAR_TEETH[gear];
    let m = 2.0 * (IN.y - OUT.y) / (a + b) as f32;
    if gear == 0 { m * 0.87 } else { m }
}

/// Slimmer teeth than `hardware::gear`: straight flanks need the extra backlash.
fn wheel(teeth: u32, m: f32) -> Vec<Vec2> {
    let r = teeth as f32 * m * 0.5;
    toothed(teeth as usize, r - 1.22 * m, r + 0.92 * m, 0.285, 0.095)
}

/// Rest angle of a wheel with `n2` teeth that meshes with a wheel of `n1` teeth turned by `turn`.
/// `towards` is the direction from the first centre to the second.
pub fn mesh_turn(turn: f32, n1: u32, towards: Vec2, n2: u32) -> f32 {
    let line = towards.y.atan2(towards.x);
    let pitch = TAU / n1 as f32;
    // The tooth nearest to the line of centres, then a gap of the other wheel opposite to it.
    let off = (turn - line + 0.5 * pitch).rem_euclid(pitch) - 0.5 * pitch;
    line + PI - off * n1 as f32 / n2 as f32 + PI / n2 as f32
}

/// Case and the flange at its front.
pub fn build(m: &mut MeshBuffer) {
    flange(m);
    housing(m);
    bell(m);
    hydraulics(m);
    units(m);
}

pub fn internals(m: &mut MeshBuffer) {
    clutch(m);
    clutch_discs(m);
    shafts(m);
    reverse_idler(m);
    for (z, behind, ahead, rod) in GROUPS {
        gear_pair(m, behind, z - GEAR_NEAR - GEAR_W, true);
        gear_pair(m, ahead, z + GEAR_NEAR, false);
        shift_rod(m, rod, z);
        sleeve(m, rod, z);
        for side in 0..2 {
            blocker_ring(m, rod, side, z);
        }
    }
    bearings(m);
}

fn clutch(m: &mut MeshBuffer) {
    let s = Surf::new(GROUND, PartId::ClutchFlywheel);
    let f = at(v2(0.0, CRANK_Y), CLUTCH_Z - 0.0600);
    // Flywheel with starter ring, floating steel plate between the two discs, cover with lever fingers.
    extrude(m, s.with(M::SteelDark), f, &toothed(72, CLUTCH_R - 0.0014, CLUTCH_R + 0.0014, 0.32, 0.16), &[circle(Vec2::ZERO, CLUTCH_R - 0.0080, 56)], 0.0090, 0.0006);
    lathe(m, s, f, &fillet(&[(v2(0.0, 0.0030), 0.0), (v2(CLUTCH_R - 0.0076, 0.0030), 0.001), (v2(CLUTCH_R - 0.0076, 0.0140), 0.001), (v2(0.0300, 0.0140), 0.001), (v2(0.0, 0.0140), 0.0)], 2, false), ROUND);
    ring(m, s, shift(f, 0.0, 0.0, DISCS[1] - 0.0048), 0.0300, 0.0660, 0.0046, 0.0005, ROUND);
    // The pressure plate stands lifted off the discs; it slides on the same bolts.
    let plate = Surf::new(M::SteelDark, PartId::ClutchPlate);
    ring(m, plate, shift(f, 0.0, 0.0, DISCS[1] + DISC_W + 0.0001 + CLUTCH_LIFT), 0.0300, 0.0648, 0.0090, 0.0008, ROUND);
    ring(m, plate, shift(f, 0.0, 0.0, DISCS[1] + DISC_W + 0.0091 + CLUTCH_LIFT), 0.0400, 0.0440, 0.0028, 0.0008, ROUND);
    let cover = [(v2(0.0320, 0.0440), 0.0), (v2(0.0660, 0.0440), 0.001), (v2(0.0700, 0.0560), 0.003), (v2(0.0480, 0.0640), 0.002), (v2(0.0320, 0.0640), 0.001), (v2(0.0320, 0.0440), 0.0)];
    lathe(m, s.with(M::AluminumMachined), f, &fillet(&cover, 2, false), ROUND);
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU;
        let e = Vec2::from_angle(a);
        pin(m, s.with(M::AluminumMachined), shift(f, e.x * 0.0685, e.y * 0.0685, 0.0120), 0.0036, 0.0400, 0.0006, 16);
        hex_nut(m, s.with(M::HardwareZinc), shift(f, e.x * 0.0655, e.y * 0.0655, 0.0580), 0.0036);
        sweep(m, s, &[f.transform_point3((e * 0.0200).extend(0.0665)), f.transform_point3((e * 0.0440).extend(0.0640))], &rect(0.0076, 0.0014, 0.0004), Vec3::Z);
    }
}

/// The two carbon discs with their splined hub: they turn with the gearbox input.
fn clutch_discs(m: &mut MeshBuffer) {
    let s = Surf::new(BODY, PartId::ClutchDiscs);
    let f = at(IN, CLUTCH_Z - 0.0600);
    for z in DISCS {
        ring(m, s.with(M::CarbonForged), shift(f, 0.0, 0.0, z), 0.0290, 0.0640, DISC_W, 0.0005, ROUND);
        let windows: Vec<Vec<Vec2>> = (0..6)
            .map(|k| {
                let e = Vec2::from_angle(k as f32 / 6.0 * TAU);
                circle(e * 0.0236, 0.0034, 14)
            })
            .chain([circle(Vec2::ZERO, 0.0165, 40)])
            .collect();
        extrude(m, s, shift(f, 0.0, 0.0, z + 0.0014), &circle(Vec2::ZERO, 0.0296, 56), &windows, DISC_W - 0.0028, 0.0003);
        ring(m, s.with(M::SteelDark), shift(f, 0.0, 0.0, z), 0.0129, 0.0170, DISC_W, 0.0004, ROUND);
    }
}

fn shafts(m: &mut MeshBuffer) {
    let input = Surf::new(GROUND, PartId::GearInputShaft);
    let front = 0.0360;
    // Splined tail inside the clutch hub, plain between the integral gears.
    let hub = CLUTCH_Z - 0.0420;
    spline_shaft(m, input, at(IN, hub), 20, 0.0125, 0.0560);
    let start = hub + 0.0540;
    lathe(m, input, at(IN, start), &fillet(&[(v2(0.0, 0.0), 0.0), (v2(0.0125, 0.0), 0.0005), (v2(0.0125, 0.0080), 0.001), (v2(SHAFT_IN_R, 0.0120), 0.001), (v2(SHAFT_IN_R, front - start), 0.001), (v2(0.0, front - start), 0.0)], 2, false), 40);

    let output = Surf::new(GROUND, PartId::GearOutputShaft);
    let [pinion_teeth, crown_teeth] = CROWN_TEETH;
    let (pinion_r, crown_r) = (CROWN_R * pinion_teeth as f32 / crown_teeth as f32, CROWN_R);
    let rear = REAR_FINAL_DRIVE.z + crown_r - 0.0080;
    let p = [
        (v2(0.0, rear), 0.0), (v2(0.0085, rear), 0.001), (v2(0.0085, rear + 0.012), 0.0005), (v2(TAIL_SHAFT_R, rear + 0.0140), 0.0005), (v2(TAIL_SHAFT_R, -0.5400), 0.002), (v2(SHAFT_OUT_R, -0.5300), 0.001), (v2(SHAFT_OUT_R, 0.0400), 0.001), (v2(0.0150, 0.0420), 0.001),
        (v2(0.0150, GEARBOX_FRONT_Z - 0.0164), 0.0), (v2(0.0, GEARBOX_FRONT_Z - 0.0164), 0.0),
    ];
    lathe(m, output, at(OUT, 0.0), &fillet(&p, 2, false), 40);
    // Bevel pinion of the rear axle at the far end, below the last main bearing.
    bevel(m, output.with(M::SteelDark), REAR_FINAL_DRIVE, Vec3::Z, -Vec3::X, pinion_teeth, pinion_r, crown_r, 0.0110, true);
    for (z, _, _, _) in GROUPS {
        extrude(m, output.with(BODY), at(OUT, z - 0.0112), &dogs(), &[circle(Vec2::ZERO, SHAFT_OUT_R - 0.0005, 24)], 0.0224, 0.0);
    }
}

/// What is seen of the output shaft outside the seal, with the flange of the propeller shaft.
fn flange(m: &mut MeshBuffer) {
    let z = |back: f32| GEARBOX_FRONT_Z - back;
    let end = [
        (v2(0.0, z(0.0160)), 0.0), (v2(0.0150, z(0.0160)), 0.0), (v2(0.0150, z(0.0110)), 0.002), (v2(0.0480, z(0.0090)), 0.002), (v2(0.0500, z(0.0070)), 0.001), (v2(0.0500, z(0.0010)), 0.001), (v2(0.0, z(0.0010)), 0.0),
    ];
    lathe(m, Surf::new(M::SteelPolished, PartId::DriveFlangeRear), at(OUT, 0.0), &fillet(&end, 2, false), 40);
    super::driveline::joint_flange(m, PartId::DriveFlangeRear, at(OUT, z(0.0006)), 0.0366);
}

/// Driving wheel on the input shaft and the idler it turns. `z` is the tail-side face; `behind`
/// says that the sleeve sits ahead of the gear.
fn gear_pair(m: &mut MeshBuffer, gear: usize, z: f32, behind: bool) {
    let [a, b] = GEAR_TEETH[gear];
    let md = module(gear);
    let helix = |f: Mat4, twist: f32| {
        move |p: Vec3| f.transform_point3(Vec2::from_angle(twist * p.z / GEAR_W).rotate(p.truncate()).extend(p.z))
    };
    // A tooth of the driver points straight down into a gap of the idler.
    let driver = at(IN, z) * Mat4::from_rotation_z(-PI * 0.5);
    let s = Surf::new(BODY, PartId::GearInputShaft);
    let bore = (SHAFT_IN_R - 0.0005).min(a as f32 * md * 0.5 - 1.6 * md);
    let from = m.vertices.len();
    extrude_warped(m, s, &wheel(a, md), &[circle(Vec2::ZERO, bore, 36)], GEAR_W, 0.0004, 6, helix(driver, HELIX));
    grind_teeth(m, from, driver);

    let s = Surf::new(BODY, PartId::GearIdler.nth(gear));
    // Reverse meets the driver by way of its idler, whose tooth count is that of the driver.
    let (turn, hand) = if gear == 0 {
        let idler = mesh_turn(-PI * 0.5, a, REVERSE_IDLER - IN, REVERSE_IDLER_TEETH as u32);
        (mesh_turn(idler, REVERSE_IDLER_TEETH as u32, OUT - REVERSE_IDLER, b), 1.0)
    } else {
        (PI * 0.5 + PI / b as f32, -1.0)
    };
    let driven = at(OUT, z) * Mat4::from_rotation_z(turn);
    let r = b as f32 * md * 0.5;
    let web = r - 3.2 * md;
    let from = m.vertices.len();
    extrude_warped(m, s, &wheel(b, md), &[circle(Vec2::ZERO, web, 56)], GEAR_W, 0.0004, 6, helix(driven, hand * HELIX * a as f32 / b as f32));
    grind_teeth(m, from, driven);
    // Dished web with holes, needle-bearing hub, dog ring towards the sleeve.
    let hub = SHAFT_OUT_R + 0.0004;
    let holes: Vec<(Vec2, f32)> = if web > 0.0530 { (0..8).map(|i| (Vec2::from_angle(i as f32 / 8.0 * TAU) * (web + DOG_R) * 0.5, (web - DOG_R) * 0.36)).collect() } else { vec![] };
    let mut cut = vec![circle(Vec2::ZERO, hub, 40)];
    cut.extend(holes.iter().map(|&(c, r)| circle(c, r, 20)));
    extrude(m, s, at(OUT, z + 0.0060), &circle(Vec2::ZERO, web + 0.0004, 56), &cut, GEAR_W - 0.0120, 0.0008);
    ring(m, s.with(M::AnodizedGold), at(OUT, z + 0.0004), hub, 0.0240, GEAR_W - 0.0008, 0.0006, 40);
    let dog = if behind { z + GEAR_W - 0.0002 } else { z - 0.0048 };
    extrude(m, s.with(M::SteelDark), at(OUT, dog), &dogs(), &[circle(Vec2::ZERO, hub, 40)], 0.0050, 0.0004);
    ring(m, s, at(OUT, if behind { z + GEAR_W - 0.0062 } else { z + 0.0002 }), 0.0230, DOG_R - 0.0010, 0.0060, 0.0006, 40);
    // Cone the blocker ring brakes on, standing out from the dogs towards the sleeve.
    let cone = [v2(CONE_R, 0.0), v2(CONE_R - CONE_FALL, CONE_LENGTH), v2(CONE_R - 0.0040, CONE_LENGTH), v2(CONE_R - 0.0040, 0.0)];
    let foot = if behind { at(OUT, dog + 0.0049) } else { at(OUT, dog + 0.0001) * Mat4::from_rotation_x(PI) };
    lathe(m, s.with(GROUND), foot, &cone, ROUND);
}

/// Outline shared by hub, blocker rings and dogs.
fn dogs() -> Vec<Vec2> {
    toothed(DOG_TEETH, DOG_R - 0.0026, DOG_R, 0.30, 0.18)
}

/// Cone of a gear: radius at the dogs, how much slimmer its end is, how far it stands out.
const CONE_R: f32 = 0.0318;
const CONE_FALL: f32 = 0.0014;
const CONE_LENGTH: f32 = 0.0058;

/// Sliding sleeve, turning with the hub it sits on: splines inside, groove for the fork outside. The splines end just above
/// the dogs instead of between them: where gear and shaft meet is left to chance, and the sleeve hides the place.
fn sleeve(m: &mut MeshBuffer, rod: usize, z: f32) {
    let s = Surf::new(GROUND, PartId::GearSleeve.nth(rod));
    let (h, inner) = (SLEEVE_HALF, DOG_R + 0.0034);
    let p = [
        (v2(inner, -h), 0.0), (v2(SLEEVE_R - 0.0008, -h), 0.0012), (v2(SLEEVE_R, -0.0052), 0.0006), (v2(0.0448, -0.0046), 0.0006), (v2(0.0448, 0.0046), 0.0006), (v2(SLEEVE_R, 0.0052), 0.0006), (v2(SLEEVE_R - 0.0008, h), 0.0012), (v2(inner, h), 0.0),
    ];
    lathe(m, s, at(OUT, z), &fillet(&p, 2, false), 48);
    let bore = toothed(DOG_TEETH, DOG_R + 0.0004, DOG_R + 0.0028, 0.20, 0.30);
    extrude(m, s.with(M::SteelDark), at(OUT, z - h + 0.0003), &circle(Vec2::ZERO, inner + 0.0004, 36), &[bore], 2.0 * h - 0.0006, 0.0);
}

/// Blocker ring between sleeve and gear: brass with the outline of the dogs, lined with carbon where it brakes the cone.
fn blocker_ring(m: &mut MeshBuffer, rod: usize, side: usize, z: f32) {
    let s = Surf::new(M::AnodizedGold, PartId::BlockerRing.nth(2 * rod + side));
    // From the middle of the sleeve towards the gear.
    let f = if side == 0 { at(OUT, z) } else { at(OUT, z) * Mat4::from_rotation_x(PI) };
    let (from, wide) = (0.0133, 0.0043);
    extrude(m, s, shift(f, 0.0, 0.0, from), &dogs(), &[circle(Vec2::ZERO, CONE_R + 0.0012, ROUND)], wide, 0.0005);
    // The lining follows the cone, a hair's breadth off it.
    let on_cone = |z: f32| CONE_R + 0.00022 - CONE_FALL * (GEAR_NEAR - 0.0048 - z) / CONE_LENGTH;
    let (a, b) = (from + 0.0002, from + wide - 0.0002);
    // Its back lies on the brass.
    let lining = [v2(CONE_R + 0.0014, b), v2(on_cone(b), b), v2(on_cone(a), a), v2(CONE_R + 0.0014, a)];
    lathe(m, s.with(M::CarbonForged), f, &lining, ROUND);
}

/// Third wheel between the two of reverse, on a stub shaft in the tail bearing wall.
fn reverse_idler(m: &mut MeshBuffer) {
    let s = Surf::new(BODY, PartId::ReverseIdler);
    let (md, teeth) = (module(0), REVERSE_IDLER_TEETH as u32);
    let z = GROUPS[0].0 - GEAR_NEAR - GEAR_W;
    let turn = mesh_turn(-PI * 0.5, GEAR_TEETH[0][0], REVERSE_IDLER - IN, teeth);
    let f = at(REVERSE_IDLER, z) * Mat4::from_rotation_z(turn);
    let twist = |p: Vec3| f.transform_point3(Vec2::from_angle(-HELIX * p.z / GEAR_W).rotate(p.truncate()).extend(p.z));
    let from = m.vertices.len();
    extrude_warped(m, s, &wheel(teeth, md), &[circle(Vec2::ZERO, 0.0098, 32)], GEAR_W, 0.0004, 6, twist);
    grind_teeth(m, from, f);
    ring(m, s.with(M::AnodizedGold), at(REVERSE_IDLER, z + 0.0004), 0.0074, 0.0100, GEAR_W - 0.0008, 0.0004, 32);
    let still = Surf::new(M::SteelDark, PartId::EngineInternalStatic);
    let from = WALLS[0] - 0.0090;
    pin(m, still, at(REVERSE_IDLER, from), 0.0070, z + GEAR_W + 0.0060 - from, 0.0008, 28);
    ring(m, still, at(REVERSE_IDLER, z + GEAR_W + 0.0008), 0.0066, 0.0100, 0.0022, 0.0004, 28);
}

/// Selector rod with its fork; the fork leads the sleeve by its groove.
fn shift_rod(m: &mut MeshBuffer, rod: usize, z: f32) {
    let s = Surf::new(GROUND, PartId::ShiftRod.nth(rod));
    let c = RODS[rod];
    let (tail, front) = (-0.4980, 0.0300);
    let n = front - tail;
    let p = [
        (v2(0.0, 0.0), 0.0), (v2(ROD_R, 0.0), 0.001), (v2(ROD_R, n - 0.0320), 0.0), (v2(ROD_R - 0.0018, n - 0.0310), 0.0005), (v2(ROD_R - 0.0018, n - 0.0260), 0.0005), (v2(ROD_R, n - 0.0250), 0.0), (v2(ROD_R, n - 0.0180), 0.0), (v2(ROD_R - 0.0018, n - 0.0170), 0.0005), (v2(ROD_R - 0.0018, n - 0.0120), 0.0005), (v2(ROD_R, n - 0.0110), 0.0), (v2(ROD_R, n), 0.001), (v2(0.0, n), 0.0),
    ];
    lathe(m, s, at(c, tail), &fillet(&p, 2, false), 28);
    // Fork: hub on the rod, arm, crescent in the groove with bronze pads.
    let bronze = s.with(M::AnodizedGold);
    let forged = s.with(M::HardwareBlackOxide);
    ring(m, forged, at(c, z - 0.0210), ROD_R - 0.0004, ROD_R + 0.0048, 0.0420, 0.0012, 32);
    pin(m, s.with(M::HardwareBlackOxide), axis(c.extend(z + 0.0130) + Vec3::Y * (ROD_R + 0.0030), Vec3::Y), 0.0026, 0.0036, 0.0006, 16);
    let dir = (c - OUT).normalize();
    let a0 = dir.y.atan2(dir.x);
    let half = 1.45;
    let mut o: Vec<Vec2> = (0..=28).map(|i| a0 - half + 2.0 * half * i as f32 / 28.0).map(|a| OUT + Vec2::from_angle(a) * 0.0605).collect();
    o.extend((0..=28).rev().map(|i| a0 - half + 2.0 * half * i as f32 / 28.0).map(|a| OUT + Vec2::from_angle(a) * 0.0510));
    extrude(m, forged, Mat4::from_translation(Vec3::Z * (z - 0.0036)), &o, &[], 0.0072, 0.0010);
    for k in [-1.0f32, 0.0, 1.0] {
        let e = Vec2::from_angle(a0 + k * (half - 0.12));
        let f = Mat4::from_translation((OUT + e * 0.0490).extend(z)) * Mat4::from_rotation_z(e.y.atan2(e.x));
        bevel_box(m, bronze, f, Vec3::new(0.0066, 0.0090, 0.0070), 0.0006);
    }
    let arm = [(OUT + dir * 0.0590).extend(z), (c - dir * 0.0110).extend(z)];
    sweep(m, forged, &arm, &i_beam(0.0190, 0.0080, 0.0036), Vec3::Z);
}

fn bearings(m: &mut MeshBuffer) {
    let s = Surf::new(GROUND, PartId::EngineInternalStatic);
    for z in WALLS {
        for (c, r) in [(IN, SHAFT_IN_R), (OUT, SHAFT_OUT_R)] {
            let w = 0.0110;
            let f = at(c, z - w * 0.5);
            let outer = r + 0.0200;
            ring(m, s, f, r + 0.0145, outer, w, 0.0008, ROUND);
            ring(m, s, f, r + 0.0004, r + 0.0055, w, 0.0008, ROUND);
            ring(m, s.with(M::AnodizedGold), shift(f, 0.0, 0.0, 0.0030), r + 0.0085, r + 0.0115, w - 0.0060, 0.0004, ROUND);
            for i in 0..11 {
                let e = Vec2::from_angle(i as f32 / 11.0 * TAU) * (r + 0.0100);
                sphere(m, s, shift(f, e.x, e.y, w * 0.5), 0.0046, 16);
            }
        }
    }
}

/// Housing section round both shafts and the rods; `g` grows it for ribs and flanges.
fn section(g: f32) -> Vec<(f32, f32)> {
    let low = 0.1185 - g.min(0.0008);
    let half = [(0.0440, low), (0.0800 + g * 0.7, 0.1480 - g * 0.7), (0.0980 + g, 0.1980), (0.1175 + g, 0.2160), (0.1175 + g, 0.2880), (0.0900 + g, 0.3240 + g * 0.5), (0.0610 + g * 0.7, 0.3640 + g)];
    let mut p = half.to_vec();
    p.extend(half.iter().rev().map(|&(x, y)| (-x, y)));
    p
}

fn housing(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PartId::GearboxCasing);
    let zinc = s.with(M::HardwareZinc);
    let (tail, front) = (-0.5200, 0.0560);
    let mut rows = vec![ring_at(&section(0.0), tail)];
    for (i, z) in WALLS.into_iter().enumerate().skip(1) {
        // Split flanges stand further out than the plain bearing ribs.
        let (g, w) = if i % 2 == 0 { (0.0110, 0.0080) } else { (0.0045, 0.0050) };
        rows.extend([ring_at(&section(0.0), z - w - 0.0025), ring_at(&section(g), z - w), ring_at(&section(g), z + w), ring_at(&section(0.0), z + w + 0.0025)]);
    }
    rows.push(ring_at(&section(0.0), front));
    let from = m.indices.len();
    solid(m, s, &rows, Facets::new(0.0060, 0.0014));
    open(m, from, |p, n| n.z.abs() > 0.9 && (p.z < tail + 0.001 || p.z > front - 0.0005));
    // Front wall with the mouth for the output shaft.
    let wall: Vec<Vec2> = refined(&rows, true, Facets::new(0.0060, 0.0014)).last().unwrap().iter().map(|p| p.truncate()).collect();
    extrude(m, s, Mat4::from_translation(Vec3::Z * (front - 0.0060)), &wall, &[circle(OUT, 0.0166, 40)], 0.0060, 0.0);
    // Flange bolts.
    for z in [WALLS[2], WALLS[4]] {
        for (x, y) in [(0.1240, 0.2250), (0.1240, 0.2790), (0.0980, 0.3220), (0.0400, 0.3700), (0.0930, 0.1600)] {
            for side in [-1.0f32, 1.0] {
                hex_bolt(m, zinc, at(v2(x * side, y), z + 0.0080), 0.0078, true);
            }
        }
    }
    // Lengthwise and diagonal ribs on both flanks.
    for side in [-1.0f32, 1.0] {
        for w in WALLS.windows(2) {
            let (a, b) = (w[0] + 0.0080, w[1] - 0.0080);
            for (x, y, n) in [(0.1170, 0.2520, Vec3::X * side), (0.0750, 0.3440, v(0.75 * side, 0.66, 0.0)), (0.0890, 0.1730, v(0.90 * side, -0.35, 0.0))] {
                let c = v(x * side, y, 0.0);
                sweep(m, s, &[c + Vec3::Z * a, c + Vec3::Z * b], &rect(0.0040, 0.0090, 0.0010), n);
            }
            // Short uprights between the rails.
            for k in 1..4 {
                let z = a + (b - a) * k as f32 / 4.0;
                sweep(m, s, &[v(0.1172 * side, 0.2220, z), v(0.1172 * side, 0.2820, z)], &rect(0.0036, 0.0070, 0.0008), Vec3::X * side);
            }
        }
        hex_bolt(m, zinc, axis(v(0.1172 * side, 0.2650, -0.3300), Vec3::X * side), 0.0190, true);
    }
    // Nose with the output seal, detent plugs over the rods.
    let nose = [(v2(0.0620, 0.0), 0.0), (v2(0.0560, 0.0060), 0.003), (v2(0.0300, 0.0100), 0.003), (v2(0.0290, 0.0125), 0.001), (v2(0.0165, 0.0125), 0.0)];
    lathe(m, s, at(OUT, front - 0.0010), &fillet(&nose, 3, false), ROUND);
    let cap = [(v2(0.0400, 0.0), 0.0), (v2(0.0380, 0.0060), 0.002), (v2(0.0, 0.0070), 0.0)];
    lathe(m, s, at(IN, front - 0.0010), &fillet(&cap, 3, false), ROUND);
    for c in RODS {
        pin(m, s, at(c, front - 0.0010), 0.0120, 0.0120, 0.0020, 28);
        hex_bolt(m, zinc, at(c, front + 0.0110), 0.0120, false);
    }
}

/// Clutch housing between engine and gearbox, with an inspection cover and gusset ribs.
fn bell(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PartId::GearboxCasing);
    let end = section(0.0);
    let engine: Vec<(f32, f32)> = {
        let half = [(0.0660, 0.1660), (0.0980, 0.1860), (0.1160, 0.2300), (0.1300, 0.2740), (0.1300, 0.3500), (0.1060, 0.3960), (0.0640, 0.4190)];
        let mut p = half.to_vec();
        p.extend(half.iter().rev().map(|&(x, y)| (-x, y)));
        p
    };
    let grown = |g: f32| -> Vec<(f32, f32)> { engine.iter().map(|&(x, y)| (x * (1.0 + g / 0.12), 0.29 + (y - 0.29) * (1.0 + g / 0.12))).collect() };
    // Short: the clutch fills it, and its front wall steps down onto the gearbox at once.
    let rows = [ring_at(&grown(0.0080), -0.6150), ring_at(&grown(0.0080), -0.6050), ring_at(&engine, -0.6020), ring_at(&engine, -0.5380), ring_at(&end, -0.5250), ring_at(&end, -0.5195)];
    let from = m.indices.len();
    solid(m, s, &rows, Facets::new(0.0080, 0.0050).step(0.05));
    open(m, from, |p, n| n.z.abs() > 0.99 && (p.z < -0.6145 || p.z > -0.5200));
    for (x, y) in [(0.1310, 0.2850), (0.1310, 0.3400), (0.1080, 0.4020), (0.0400, 0.4290), (0.1090, 0.2020)] {
        for side in [-1.0f32, 1.0] {
            hex_bolt(m, s.with(M::HardwareZinc), at(v2(x * side, y), -0.6052), 0.0090, true);
        }
    }
    for i in 0..5 {
        let x = (i as f32 - 2.0) * 0.024;
        sweep(m, s, &[v(x, 0.4260, -0.6030), v(x, 0.4260, -0.5760), v(x, 0.4130, -0.5640)], &rect(0.0044, 0.0110, 0.0012), Vec3::Y);
    }
    // Split flange to the gearbox.
    let flange = m.indices.len();
    solid(m, s, &[ring_at(&section(0.0), -0.5320), ring_at(&section(0.0100), -0.5300), ring_at(&section(0.0100), -0.5140), ring_at(&section(0.0), -0.5120)], Facets::new(0.0060, 0.0010));
    open(m, flange, |p, n| n.z.abs() > 0.99 && (p.z < -0.5315 || p.z > -0.5125));
}

/// What stands on the casing of the real box: ribbed actuator along the left shoulder, plate cooler
/// behind it, power pack with pump motor and accumulator on the nose, wrapped line between them.
fn units(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumMachined, PartId::GearboxCasing);
    let tilt = Mat4::from_rotation_z(-0.945);
    let on = |z: f32, h: f32| Mat4::from_translation(v(0.0755, 0.3440, z)) * tilt * Mat4::from_translation(v(0.0, h, 0.0));
    bevel_box(m, s, on(-0.2100, 0.0120), Vec3::new(0.0320, 0.0220, 0.3300), 0.0030);
    for i in 0..18 {
        bevel_box(m, s, on(-0.3640 + 0.0181 * i as f32, 0.0250), Vec3::new(0.0290, 0.0070, 0.0040), 0.0008);
    }
    // Plate heat exchanger with its two unions.
    let c = v(0.0620, 0.3890, -0.4500);
    for i in 0..9 {
        let k = if i % 2 == 0 { 0.0 } else { 0.0030 };
        bevel_box(m, s, Mat4::from_translation(c + v(0.0, -0.0180 + 0.0045 * i as f32, 0.0)), Vec3::new(0.0560 - k, 0.0046, 0.0760 - k), 0.0008);
    }
    for z in [-0.0240, 0.0240] {
        pin(m, s.with(M::AluminumCast), axis(c + v(-0.0100, 0.0190, z), Vec3::Y), 0.0080, 0.0140, 0.0012, 20);
    }
    // Power pack ahead of the front wall.
    let p = v(0.0, 0.3140, 0.0930);
    bevel_box(m, s, Mat4::from_translation(p), Vec3::new(0.1360, 0.0760, 0.0580), 0.0040);
    for (x, y, r, len, mat) in [(-0.0360, 0.3240, 0.0240, 0.0900, M::GlossBlack), (0.0200, 0.3300, 0.0190, 0.0640, M::GlossBlack), (0.0520, 0.3000, 0.0100, 0.0300, M::SteelPolished)] {
        let can = [(v2(0.0, 0.0), 0.0), (v2(r, 0.0), 0.001), (v2(r, len - 0.004), 0.003), (v2(r * 0.6, len), 0.001), (v2(0.0, len), 0.0)];
        lathe(m, s.with(mat), at(v2(x, y), 0.1218), &fillet(&can, 3, false), 36);
        ring(m, s, at(v2(x, y), 0.1216), r - 0.001, r + 0.0030, 0.0080, 0.0010, 36);
    }
    for (x, y) in [(-0.0610, 0.2830), (0.0610, 0.3450), (-0.0610, 0.3450), (0.0610, 0.2830)] {
        socket_bolt(m, s.with(M::HardwareBlackOxide), at(v2(x, y), 0.1220), 0.0040);
    }
    crate::engine_bay::dressing::foil_pipe(m, s, &[v(0.0520, 0.4180, -0.4260), v(0.0300, 0.4220, -0.4100), v(0.0060, 0.4000, -0.3800), v(0.0, 0.3780, -0.3300), v(0.0, 0.3780, -0.2200), v(0.0, 0.3860, -0.1640)], 0.0070);
}

/// Electro-hydraulic actuator block of the shift rods on the roof of the box.
fn hydraulics(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumMachined, PartId::GearboxCasing);
    let c = v(0.0, 0.3860, -0.1000);
    bevel_box(m, s, Mat4::from_translation(c), Vec3::new(0.1000, 0.0320, 0.1300), 0.0040);
    for i in 0..4 {
        let x = (i as f32 - 1.5) * 0.0230;
        let f = frame(v(x, 0.3860, -0.0360), Vec3::Z, Vec3::Y);
        let can = [(v2(0.0, 0.0), 0.0), (v2(0.0098, 0.0), 0.001), (v2(0.0098, 0.0400), 0.002), (v2(0.0060, 0.0440), 0.001), (v2(0.0, 0.0440), 0.0)];
        lathe(m, s.with(M::GlossBlack), f, &fillet(&can, 3, false), 32);
        pin(m, s.with(M::AnodizedGold), shift(f, 0.0, 0.0, 0.0150), 0.0104, 0.0060, 0.0008, 32);
        bevel_box(m, s.with(M::InteriorPlastic), Mat4::from_translation(v(x, 0.3990, -0.0080)), Vec3::new(0.0120, 0.0110, 0.0160), 0.0015);
        for z in [-0.1520, -0.0480] {
            socket_bolt(m, s.with(M::HardwareBlackOxide), axis(v(x, 0.4020, z), Vec3::Y), 0.0038);
        }
    }
    // Accumulator beside the block and its line.
    let f = frame(v(-0.0700, 0.3960, -0.3200), Vec3::Z, Vec3::Y);
    let sphere_can = [(v2(0.0, 0.0), 0.0), (v2(0.0120, 0.0020), 0.006), (v2(0.0260, 0.0180), 0.014), (v2(0.0260, 0.0820), 0.014), (v2(0.0120, 0.0980), 0.006), (v2(0.0080, 0.1000), 0.001), (v2(0.0080, 0.1120), 0.001), (v2(0.0, 0.1120), 0.0)];
    lathe(m, s.with(M::GlossBlack), f, &fillet(&sphere_can, 5, false), ROUND);
    braided_line(m, s, &spline(&[v(-0.0700, 0.3960, -0.1960), v(-0.0680, 0.3980, -0.1780), v(-0.0580, 0.3960, -0.1560), v(-0.0500, 0.3900, -0.1500)], 8), 0.0042);
    for z in [-0.2980, -0.2500] {
        ring(m, s.with(M::HardwareZinc), frame(v(-0.0700, 0.3960, z), Vec3::Z, Vec3::Y), 0.0256, 0.0276, 0.0080, 0.0006, ROUND);
        bevel_box(m, s.with(M::HardwareZinc), Mat4::from_translation(v(-0.0620, 0.3680, z + 0.004)), Vec3::new(0.0180, 0.0060, 0.0080), 0.001);
    }
}
