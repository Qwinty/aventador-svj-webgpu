//! Condenser of the air conditioning, ahead of the right water radiator (plate 260 01, part 470260401A), with its brackets
//! and the two lines that belong to the car: pressure in, liquid out to the cabin. The engine's side is in `climate.rs`.
//!
//! Place and unions after photographs: `16_…66SZflIvUAU_0234` (stripped car) and two of an SVJ through the right intake.
//! Shape after product photographs of the part. The ways of the lines across the car come from a path search.
use super::climate::BOOTS;
use super::radiators::{plane, FRAME_FACE};
use super::{even, mirror_x};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};

const PART: PartId = PartId::MonocoqueStatic;
const CAST: Surf = Surf { mat: M::AluminumCast, part: PART };
const BRIGHT: Surf = Surf { mat: M::AluminumMachined, part: PART };
const BLACK: Surf = Surf { mat: M::SatinBlackPlastic, part: PART };
const IRON: Surf = Surf { mat: M::HardwareBlackOxide, part: PART };
const ZINC: Surf = Surf { mat: M::HardwareZinc, part: PART };
const HOSE: Surf = Surf { mat: M::HoseRubber, part: PART };

/// Middle of the core. It leans more than the radiator behind it and looks 4 degrees inboard.
const CENTRE: Vec3 = v(-0.8520, 0.4140, -0.7600);
const LEAN: f32 = 0.5847;
const TURN: f32 = 0.0698;
/// Half width and half height of the core, which is 308 x 353 x 16 mm with its side plates.
const CORE: [f32; 2] = [0.1390, 0.1765];
const SIDE: f32 = 0.0150;
/// The two end tubes lie across, one above and one below the core.
const END_TUBE: f32 = 0.1855;
/// Unions at the outboard end: middle of the port in X, height, and the front of the block.
const UNION: Vec3 = v(-0.1080, 0.2055, 0.0150);
/// Pressure line and liquid line, metal; the hose at the condenser's end.
const PIPES: [f32; 2] = [0.0065, 0.0055];
const HOSE_R: f32 = 0.0075;
/// Both lines run in the recess of the tub's rear wall above its ledge: heights and Z.
const RECESS: [f32; 2] = [0.4900, 0.5140];
const RECESS_Z: f32 = -0.5970;
const WALL_Z: f32 = -0.5790;
/// Depth and radius of the drum that holds the pressure line's boot off the wall; the wall leans, hence its thick flange.
const DRUM: f32 = 0.0420;
const DRUM_R: f32 = 0.0375;

/// Local X inboard, Y up the core, Z towards the air that comes in.
fn place() -> Mat4 {
    Mat4::from_translation(CENTRE) * Mat4::from_rotation_y(TURN) * Mat4::from_rotation_x(-LEAN)
}

pub fn build(m: &mut MeshBuffer) {
    core(m);
    brackets(m);
    pressure(m);
    liquid(m);
    // Double clips on the wall of the recess.
    for x in [0.2100, 0.0200, -0.1600] {
        bevel_box(m, BLACK, Mat4::from_translation(v(x, 0.5015, RECESS_Z)), v(0.0120, 0.0440, 0.0200), 0.0020);
        bevel_box(m, BLACK, Mat4::from_translation(v(x, 0.5015, WALL_Z - 0.0030)), v(0.0100, 0.0140, 0.0120), 0.0010);
    }
}

fn core(m: &mut MeshBuffer) {
    let f = place();
    let at = |x: f32, y: f32, z: f32| f * Mat4::from_translation(v(x, y, z));
    let [w, h] = CORE;
    bevel_box(m, BLACK.with(M::MatteBlackCavity), at(0.0, 0.0, 0.0), v((w + SIDE) * 2.0 - 0.0040, h * 2.0 - 0.0020, 0.0110), 0.0);
    // Flat tubes upright, from one end tube into the other. Grey and not bare metal: so thin and in the dark, a metal is only
    // the noise of its mirror rays in real time.
    let n = 31;
    for i in 0..n {
        let x = ((i as f32 + 0.5) / n as f32 * 2.0 - 1.0) * w;
        bevel_box(m, CAST.with(M::SatinGreyPlastic), at(x, 0.0, 0.0), v(0.0018, h * 2.0 + 0.0030, 0.0160), 0.0);
    }
    // Side plates with their oval holes, open to the back.
    let slots: Vec<_> = [-0.0800, -0.0520, -0.0220, 0.0180, 0.0460, 0.0740].iter().map(|&y| hull(&[(v2(0.0, y - 0.0022), 0.0026), (v2(0.0, y + 0.0022), 0.0026)], 8)).collect();
    for s in [-1.0, 1.0] {
        extrude(m, BRIGHT, at(s * (w + SIDE * 0.5), 0.0, 0.0066), &rect(SIDE, h * 2.0, 0.0), &slots, 0.0014, 0.0);
        bevel_box(m, BRIGHT, at(s * (w + SIDE - 0.0009), 0.0, 0.0), v(0.0014, h * 2.0, 0.0150), 0.0);
    }
    for s in [-1.0, 1.0] {
        let along = f * Mat4::from_translation(v(-0.1590, s * END_TUBE, 0.0)) * Mat4::from_rotation_y(core::f32::consts::FRAC_PI_2);
        pin(m, CAST, along, 0.0100, 0.3180, 0.0012, 24);
        // Block welded to the end tube; over it the head of the line, held by one bolt.
        let block = 0.0250;
        bevel_box(m, BRIGHT, at(-0.1170, s * 0.2060, UNION.z - block * 0.5), v(0.0480, 0.0370, block), 0.0012);
        let y = s * UNION.y;
        let head = hull(&[(v2(UNION.x, y), 0.0125), (v2(-0.1310, y), 0.0085)], 14);
        extrude(m, CAST, at(0.0, 0.0, UNION.z - 0.0010), &head, &[], 0.0150, 0.0014);
        hex_bolt(m, ZINC, at(-0.1310, y, UNION.z + 0.0140), 0.0100, true);
    }
    // Thin pipe from the lower block along the end tube to its far end.
    let y = -END_TUBE;
    let by = [v(-0.0960, y - 0.0190, -0.0040), v(-0.0720, y - 0.0190, -0.0040), v(-0.0550, y - 0.0230, -0.0040), v(0.1300, y - 0.0230, -0.0040), v(0.1300, y - 0.0070, -0.0040)];
    tube(m, CAST, &bend(&by, 0.0120, 5).iter().map(|&p| f.transform_point3(p)).collect::<Vec<_>>(), 0.0040, 8);
    // Sponge along the back of the lower end tube.
    bevel_box(m, HOSE.with(M::RubberSeal), at(0.0, y, -0.0160), v(0.3000, 0.0180, 0.0140), 0.0030);
}

/// A drilled strip along either side of the core, each with two arms to the frame of the radiator.
fn brackets(m: &mut MeshBuffer) {
    let f = place();
    let radiator = mirror_x() * plane();
    let back = radiator.inverse();
    let out = radiator.transform_vector3(Vec3::Z);
    let holes: Vec<_> = (0..12).map(|i| circle(v2(0.0, (i as f32 - 5.5) * 0.0270), 0.0036, 10)).collect();
    for s in [-1.0, 1.0] {
        let x = CORE[0] + SIDE;
        let strip = f * frame(v(s * (x - 0.0005), 0.0, 0.0), Vec3::X * s, Vec3::Y);
        extrude(m, IRON, strip, &rect(0.0170, 0.3400, 0.0), &holes, 0.0016, 0.0);
        for y in [-0.0550, 0.1600] {
            let [a, b] = [0.0070, -0.0070].map(|z| f.transform_point3(v(s * (x + 0.0025), y, z)));
            // Foot flat on the frame, pointing to its middle.
            let q = back.transform_point3(b);
            let on = |x: f32, z: f32| radiator.transform_point3(v(x, q.y, FRAME_FACE + z));
            let side = q.x.signum();
            sweep(m, IRON, &bend(&[a, b, on(q.x, 0.0012), on(side * 0.0980, 0.0012)], 0.0080, 4), &rect(0.0160, 0.0024, 0.0006), f.transform_vector3(Vec3::X * s));
            hex_bolt(m, ZINC, f * frame(v(s * (x + 0.0036), y, 0.0010), Vec3::X * s, Vec3::Y), 0.0080, false);
            hex_bolt(m, ZINC, axis(on(side * 0.1090, 0.0023), out), 0.0100, false);
        }
    }
    // Sponge between the upper end tube and the radiator's frame, across the whole width.
    let up = radiator.transform_vector3(Vec3::Y);
    let tube = back.transform_point3(f.transform_point3(v(0.0, END_TUBE, 0.0)));
    let deep = tube.z - 0.0082 - FRAME_FACE;
    let pad = frame(radiator.transform_point3(v(0.0, tube.y, FRAME_FACE + deep * 0.5 - 0.0008)), out, up);
    bevel_box(m, HOSE.with(M::RubberSeal), pad, v(0.2500, 0.0200, deep), 0.0030);
}

/// Hose with a ribbed sleeve from the head of a union, `way` in the condenser's frame, and on through `rest` to where the metal
/// pipe begins, under a crimp.
fn hose_end(m: &mut MeshBuffer, way: &[Vec3], rest: &[Vec3]) {
    let f = place();
    let all: Vec<Vec3> = way.iter().map(|&p| f.transform_point3(p)).chain(rest.iter().copied()).collect();
    let path = bend(&all, 0.0260, 5);
    let start = path.iter().position(|p| p.distance(path[0]) > 0.0360).unwrap();
    tube(m, CAST, &path[..=start], 0.0065, 12);
    tube(m, HOSE, &path[start..], HOSE_R, 10);
    for (i, k) in [(start, start + 1), (path.len() - 1, path.len() - 2)] {
        let d = (path[k] - path[i]).normalize();
        pin(m, ZINC, axis(path[i] - d * 0.0040, d), HOSE_R + 0.0012, 0.0220, 0.0, 16);
    }
    let sleeve: Vec<Vec3> = way[2..].iter().map(|&p| f.transform_point3(p)).collect();
    // Ribs 7 mm apart, three rows each.
    let sleeve = bend(&sleeve, 0.0260, 5);
    let long: f32 = sleeve.windows(2).map(|w| w[0].distance(w[1])).sum();
    let n = (long / 0.0070) as usize * 3;
    sweep_scaled(m, BLACK, &even(&sleeve, n), &circle(glam::Vec2::ZERO, HOSE_R + 0.0017, 10), Vec3::Z, |t| glam::Vec2::splat(if (t * n as f32 + 0.5) as usize % 3 == 1 { 0.86 } else { 1.0 }));
}

/// Pressure line: from the drum behind the engine's boot along the recess to the upper union.
fn pressure(m: &mut MeshBuffer) {
    let boot = BOOTS[1];
    let drum = [v2(0.0, 0.0), v2(0.0460, 0.0), v2(0.0460, 0.0100), v2(DRUM_R, 0.0110), v2(DRUM_R, DRUM - 0.0040), v2(0.0397, DRUM - 0.0030), v2(0.0397, DRUM), v2(0.0, DRUM)];
    lathe(m, BLACK, axis(boot + Vec3::Z * DRUM, -Vec3::Z), &drum, 24);
    for a in [0.9_f32, 3.0, 5.1] {
        hex_bolt(m, ZINC, axis(boot + v(a.cos() * 0.0418, a.sin() * 0.0418, DRUM - 0.0100), -Vec3::Z), 0.0050, false);
    }
    let r = PIPES[0];
    let z = boot.z + DRUM * 0.5;
    ring(m, CAST, axis(v(boot.x, boot.y + DRUM_R - 0.0020, z), Vec3::Y), r - 0.0005, 0.0115, 0.0100, 0.0012, 16);
    let end = v(-0.3700, RECESS[0], RECESS_Z);
    tube(m, CAST, &bend(&[v(boot.x, boot.y + DRUM_R - 0.0100, z), v(boot.x, RECESS[0], z), v(boot.x - 0.0450, RECESS[0], RECESS_Z), end - Vec3::X * 0.0050], 0.0220, 5), r, 12);
    let way = [v(UNION.x, UNION.y, 0.0220), v(-0.0600, 0.2060, 0.0220), v(0.0, 0.2145, 0.0140), v(0.0600, 0.2145, 0.0100), v(0.1200, 0.2265, 0.0100), v(0.1700, 0.2265, 0.0100)];
    hose_end(m, &way, &[v(-0.5600, 0.4960, -0.7840), v(-0.5140, 0.4660, -0.7450), v(-0.4960, 0.4520, -0.6950), v(-0.4700, 0.4520, -0.6200), v(-0.3900, RECESS[0], RECESS_Z), end]);
    // Where it passes the wall of the bay.
    let d = v(-0.7560, 0.4930, -0.6410).normalize();
    ring(m, HOSE.with(M::RubberSeal), axis(v(-0.5263, 0.4740, -0.7556) - d * 0.0090, d), HOSE_R - 0.0010, 0.0130, 0.0180, 0.0020, 16);
    // Union in the metal pipe, and the pressure switch below it with its cable into the wall.
    let on = v(0.2780, RECESS[0], RECESS_Z);
    extrude(m, BRIGHT, frame(on, -Vec3::X, Vec3::Y), &polygon(6, 0.0190), &[], 0.0150, 0.0012);
    pin(m, BRIGHT, axis(on - Vec3::X * 0.0020, Vec3::X), 0.0084, 0.0120, 0.0010, 20);
    let tee = v(-0.2250, RECESS[0], RECESS_Z);
    pin(m, BRIGHT, axis(tee - Vec3::X * 0.0090, Vec3::X), r + 0.0022, 0.0180, 0.0010, 18);
    extrude(m, BRIGHT, frame(tee - Vec3::Y * 0.0060, -Vec3::Y, Vec3::Z), &polygon(6, 0.0160), &[], 0.0110, 0.0010);
    pin(m, BLACK, axis(tee - Vec3::Y * 0.0160, -Vec3::Y), 0.0070, 0.0220, 0.0012, 18);
    let low = tee - Vec3::Y * 0.0340;
    tube(m, HOSE, &bend(&[low, low - Vec3::Y * 0.0130, v(low.x, low.y - 0.0130, WALL_Z + 0.0040)], 0.0090, 4), 0.0026, 8);
    ring(m, HOSE.with(M::RubberSeal), axis(v(low.x, low.y - 0.0130, WALL_Z + 0.0034), -Vec3::Z), 0.0022, 0.0062, 0.0090, 0.0014, 14);
}

/// Liquid line: from the lower union up behind the pressure line, along the recess and into the tub, towards the cabin.
fn liquid(m: &mut MeshBuffer) {
    let r = PIPES[1];
    let way = [v(UNION.x, -UNION.y, 0.0220), v(-0.0600, -0.2060, 0.0220), v(-0.0300, -0.2165, 0.0220), v(0.0700, -0.2165, 0.0220), v(0.1600, -0.2165, 0.0220)];
    let joint = v(-0.4300, 0.3180, -0.6420);
    let wall = v(-0.5060, 0.2940, -0.6415);
    hose_end(m, &way, &[v(-0.6000, 0.2700, -0.6480), wall, joint]);
    ring(m, HOSE.with(M::RubberSeal), axis(wall - v(0.0050, 0.0010, 0.0), v(0.98, 0.20, 0.0)), HOSE_R - 0.0010, 0.0135, 0.0100, 0.0020, 16);
    let x = 0.3350;
    let rest = [joint - (joint - wall).normalize() * 0.0100, joint, v(-0.3700, 0.4400, -0.6300), v(-0.3300, 0.5050, -0.6220), v(-0.2600, RECESS[1], RECESS_Z), v(x - 0.0500, RECESS[1], RECESS_Z), v(x, RECESS[1], -0.6200), v(x, RECESS[1], WALL_Z + 0.0050)];
    tube(m, CAST, &bend(&rest, 0.0150, 5), r, 10);
    ring(m, HOSE.with(M::RubberSeal), axis(v(x, RECESS[1], WALL_Z + 0.0034), -Vec3::Z), r - 0.0006, 0.0120, 0.0114, 0.0020, 16);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part and its lines are bought with 20,000 triangles at most.
    #[test]
    fn stays_within_its_budget() {
        let mut m = MeshBuffer::default();
        build(&mut m);
        let n = m.indices.len() / 3;
        assert!(n < 17_500, "{n} triangles");
    }

    /// All of it stands on the car's right except the two lines behind the seats, and nothing reaches the floor or the glass.
    #[test]
    fn the_core_stands_behind_the_right_intake() {
        let f = place();
        for (x, y) in [(-0.159, -0.19), (0.159, -0.19), (-0.159, 0.19), (0.159, 0.19)] {
            let p = f.transform_point3(v(x, y, 0.0));
            assert!(p.x < -0.68 && p.x > -1.02 && p.y > 0.24 && p.y < 0.60, "{p}");
            // Ahead of the radiator's frame, all over.
            let q = (mirror_x() * plane()).inverse().transform_point3(p);
            assert!(q.z > FRAME_FACE + 0.015, "{} mm before the frame", (q.z - FRAME_FACE) * 1e3);
        }
    }
}
