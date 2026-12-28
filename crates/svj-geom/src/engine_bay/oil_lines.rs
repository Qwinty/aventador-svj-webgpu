//! Oil between engine and tank: filter under the belt end, and the three big lines of the dry sump.
//!
//! After plates 115 01, 199 01 and 117 02 of the SVJ parts catalogue: bent metal pipe with an oval two-bolt flange on either
//! machine and a piece of thick hose crimped in between. Which line is which, and where they leave the pump, no plate says.
//! The pipes on the pump roll with the engine, the necks on the tank stand still; each hose is a part of its own
//! (`PartId::OilHose`) that follows the engine with one end and stays within 2 mm of its neck with the other.
use super::{ROUND_HOSE, ROUND_LARGE, ROUND_PIPE};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::PI;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::{v, OIL_HOSES};
use svj_core::{MaterialId as M, PartId};

const ENGINE: Surf = Surf { mat: M::AluminumCast, part: PartId::EngineExternal };
const TANK: Surf = Surf { mat: M::AluminumCast, part: PartId::MonocoqueStatic };
const PIPE_R: f32 = 0.0110;
const HOSE_R: f32 = 0.0132;
/// Bore of the collars, and the slimmer ends of the pipes that stand in it: a hose leans by 0.03 while the engine rolls.
const BORE_R: f32 = 0.0114;
const NIPPLE_R: f32 = 0.0103;
/// The pipes grow slim this far ahead of the hose.
const STEP: f32 = 0.0018;
/// Outside of the crimped collars at both ends of a hose.
const COLLAR_R: f32 = 0.0142;
/// Front of the tank, and how far its necks reach into the hoses.
const TANK_Z: f32 = -1.6520;
const NECK: f32 = 0.0290;
/// The hose ends this far short of its point on the car: room for the bolts of the flange.
const SHORT: f32 = 0.0080;

struct Line {
    /// Middle of the port on the cheek of the pump, and the corners of the pipe between it and the hose.
    port: Vec3,
    way: [Vec3; 2],
    /// Lean of the bolts of the flange on the tank, from the vertical.
    lean: f32,
}

/// Suction, scavenge left, scavenge right, as `OIL_HOSES`. The left scavenge pipe passes under the damper's bracket.
const LINES: [Line; 3] = [
    Line { port: v(0.0420, 0.4120, -1.4680), way: [v(0.0720, 0.4120, -1.4680), v(0.1250, 0.3650, -1.4720)], lean: -0.58 },
    Line { port: v(0.0420, 0.4480, -1.4680), way: [v(0.0680, 0.4480, -1.4680), v(0.1680, 0.4020, -1.4740)], lean: 0.52 },
    Line { port: v(-0.0420, 0.4250, -1.4680), way: [v(-0.0720, 0.4250, -1.4680), v(-0.1300, 0.3850, -1.4740)], lean: 0.0 },
];

pub fn build(m: &mut MeshBuffer) {
    for (i, line) in LINES.iter().enumerate() {
        let [engine, car] = OIL_HOSES[i];
        let out = Vec3::X * line.port.x.signum();
        // Boss on the cheek, flange, pipe.
        pin(m, ENGINE, axis(line.port - out * 0.0120, out), 0.0165, 0.0160, 0.0010, ROUND_PIPE);
        flange(m, ENGINE, frame(line.port + out * 0.0032, out, Vec3::Y), PI * 0.25, 0.0185);
        let way = [line.port + out * 0.0060, line.way[0], line.way[1], engine + Vec3::Z * STEP];
        tube(m, ENGINE.with(M::AluminumForged), &bend(&way, 0.0150, 7), PIPE_R, 24);
        pin(m, ENGINE.with(M::AluminumForged), axis(engine + Vec3::Z * 0.0030, -Vec3::Z), NIPPLE_R, 0.0190, 0.0010, 24);
        hose(m, i, engine, car);
        // Neck on the tank.
        let at = frame(car.with_z(TANK_Z - 0.0010), Vec3::Z, Vec3::Y);
        flange(m, TANK, at, line.lean, 0.0165);
        let step = car.z + SHORT - TANK_Z - STEP;
        let neck = [(v2(0.0, 0.0030), 0.0), (v2(PIPE_R, 0.0030), 0.0), (v2(PIPE_R, step), 0.0005), (v2(NIPPLE_R, step + 0.0006), 0.0), (v2(NIPPLE_R, NECK), 0.0010), (v2(0.0, NECK), 0.0)];
        lathe(m, TANK.with(M::AluminumForged), at, &fillet(&neck, 2, false), 24);
    }
    bridge(m);
    filter(m);
    gearbox_cooler(m);
}

/// Oval flange with two bolts at `reach` from the middle, 6 mm thick on local z = 0; `lean` turns the bolts from local Y.
fn flange(m: &mut MeshBuffer, s: Surf, at: Mat4, lean: f32, reach: f32) {
    let f = at * Mat4::from_rotation_z(lean);
    extrude(m, s, f, &hull(&[(Vec2::ZERO, 0.0150), (v2(0.0, reach), 0.0060), (v2(0.0, -reach), 0.0060)], 28), &[], 0.0060, 0.0010);
    // Weld between pipe and flange.
    lathe(m, s, f, &[v2(PIPE_R + 0.0020, 0.0055), v2(PIPE_R + 0.0014, 0.0070), v2(PIPE_R - 0.0004, 0.0076)], 24);
    for y in [-reach, reach] {
        socket_bolt(m, s.with(M::HardwareZinc), shift(f, 0.0, y, 0.0058), 0.0036);
    }
}

/// Hose `i` with the crimped collars that hold it on both pipes.
fn hose(m: &mut MeshBuffer, i: usize, engine: Vec3, car: Vec3) {
    let s = Surf::new(M::HoseRubber, PartId::OilHose.nth(i));
    let end = car + Vec3::Z * SHORT;
    // Straight inside the collars.
    let run = Vec3::Z * 0.0340;
    let path = if engine.truncate() == end.truncate() { vec![engine, end] } else { bend(&[engine, engine - run, end + run, end], 0.0400, 18) };
    tube(m, s, &path, HOSE_R, ROUND_HOSE);
    // Open ends: the collars line them.
    m.indices.truncate(m.indices.len() - 2 * 3 * (ROUND_HOSE - 2));
    for (p, d) in [(engine, -Vec3::Z), (end, Vec3::Z)] {
        // Three grooves of the crimping tool.
        let b = COLLAR_R;
        let mut rim = vec![(v2(BORE_R, 0.0200), 0.0), (v2(BORE_R, -0.0010), 0.0), (v2(b - 0.0008, -0.0010), 0.0), (v2(b, 0.0), 0.0004)];
        for k in 0..3 {
            let z = 0.0045 + 0.0048 * k as f32;
            rim.extend([(v2(b, z - 0.0011), 0.0), (v2(b - 0.0007, z), 0.0003), (v2(b, z + 0.0011), 0.0)]);
        }
        rim.extend([(v2(b, 0.0190), 0.0006), (v2(HOSE_R - 0.0006, 0.0200), 0.0)]);
        lathe(m, s.with(M::AluminumMachined), axis(p, d), &fillet(&rim, 1, false), 24);
    }
}

/// Sheet between the ends of the two left pipes, which keeps them apart (plate 115 01, holders 12 and 17).
fn bridge(m: &mut MeshBuffer) {
    let [a, b] = [OIL_HOSES[0][0], OIL_HOSES[1][0]].map(|p| p.truncate());
    let s = ENGINE.with(M::HardwareBlackOxide);
    let at = Mat4::from_translation(Vec3::Z * -1.4960);
    extrude(m, s, at, &hull(&[(a, 0.0150), (b, 0.0150)], 32), &[circle(a.lerp(b, 0.5), 0.0070, 20)], 0.0030, 0.0008);
    for p in [a, b] {
        ring(m, s, Mat4::from_translation(p.extend(-1.4967)), PIPE_R - 0.0004, PIPE_R + 0.0022, 0.0060, 0.0, 24);
    }
}

/// Middle of the filter's can: X and Z.
const FILTER: Vec2 = v2(0.0950, -1.4700);

/// Filter hanging under its cast head behind the crank's pulley. The head stands on an arm with both channels, which starts
/// on the tail face of the crankcase, passes under the belt and climbs behind it.
fn filter(m: &mut MeshBuffer) {
    // Foot with four bolts.
    let foot = v(0.0800, 0.2030, -1.3612);
    let tail = frame(foot, -Vec3::Z, Vec3::Y);
    extrude(m, ENGINE, shift(tail, 0.0, 0.0, -0.0006), &rect(0.0400, 0.0440, 0.0070), &[], 0.0086, 0.0014);
    for (x, y) in [(-0.0140, -0.0160), (0.0140, -0.0160), (0.0140, 0.0160), (-0.0140, 0.0160)] {
        hex_bolt(m, ENGINE.with(M::HardwareZinc), shift(tail, x, y, 0.0080), 0.0070, true);
    }
    let head = v(FILTER.x, 0.2960, FILTER.y);
    let climb = -1.4200;
    let way = |x: f32, to: f32| [v(x, foot.y, foot.z - 0.0040), v(x, foot.y, climb), v(x, head.y, climb), v(to, head.y, climb - 0.0240)];
    for (x, to, deep) in [(foot.x - 0.0100, head.x - 0.0170, 0.0006), (foot.x + 0.0100, head.x + 0.0120, 0.0012)] {
        let mut path = way(x, to);
        path[0].z += deep;
        tube(m, ENGINE, &bend(&path, 0.0150, 5), 0.0092, 20);
    }
    // Web between the channels.
    sweep(m, ENGINE, &bend(&way(foot.x, head.x - 0.0020), 0.0150, 4), &rect(0.0200, 0.0080, 0.0010), Vec3::Y);

    // Head: flange over the can, bowl, lid with its plug.
    let up = axis(v(FILTER.x, 0.2700, FILTER.y), Vec3::Y);
    let bowl = [
        (v2(0.0, 0.0), 0.0), (v2(0.0380, 0.0), 0.0008), (v2(0.0390, 0.0070), 0.0016), (v2(0.0350, 0.0100), 0.0030), (v2(0.0330, 0.0330), 0.0040), (v2(0.0260, 0.0400), 0.0040), (v2(0.0130, 0.0430), 0.0010), (v2(0.0130, 0.0460), 0.0010), (v2(0.0, 0.0460), 0.0),
    ];
    lathe(m, ENGINE, up, &fillet(&bowl, 3, false), ROUND_LARGE);
    hex_bolt(m, ENGINE.with(M::HardwareZinc), shift(up, 0.0, 0.0, 0.0458), 0.0140, false);
    for i in 0..5 {
        let a = Vec2::from_angle(2.0 * PI * (i as f32 + 0.25) / 5.0);
        let p = |r: f32, h: f32| up.transform_point3((a * r).extend(h));
        sweep(m, ENGINE, &[p(0.0360, 0.0080), p(0.0310, 0.0340)], &rect(0.0040, 0.0060, 0.0010), up.transform_vector3(a.extend(0.0)));
    }
    // Pressure switch.
    let port = up * Mat4::from_rotation_z(0.9) * Mat4::from_translation(v(0.0300, 0.0, 0.0210)) * Mat4::from_rotation_y(PI * 0.5);
    pin(m, ENGINE.with(M::SteelPolished), port, 0.0066, 0.0100, 0.0008, 6);
    pin(m, ENGINE.with(M::SatinBlackPlastic), shift(port, 0.0, 0.0, 0.0090), 0.0058, 0.0110, 0.0010, 18);

    // Can: rolled seam above, flats for the wrench at its foot.
    let can = axis(v(FILTER.x, 0.1700, FILTER.y), Vec3::Y);
    let shell = [
        (v2(0.0, 0.0), 0.0), (v2(0.0290, 0.0), 0.0040), (v2(0.0340, 0.0040), 0.0020), (v2(0.0350, 0.0200), 0.0020), (v2(0.0364, 0.0230), 0.0010), (v2(0.0364, 0.0920), 0.0010), (v2(0.0378, 0.0940), 0.0010), (v2(0.0378, 0.0985), 0.0010),
        (v2(0.0340, 0.1002), 0.0), (v2(0.0, 0.1002), 0.0),
    ];
    lathe(m, ENGINE.with(M::GlossBlack), can, &fillet(&shell, 3, false), ROUND_LARGE);
    extrude(m, ENGINE.with(M::GlossBlack), shift(can, 0.0, 0.0, 0.0050), &polygon(15, 0.0716), &[], 0.0150, 0.0008);
}

/// Second line of the plate cooler on the gearbox (plate 317 01 has two): from its free neck, `units` in `cutaway/gearbox.rs`,
/// across to a union on the roof of the box. Everything here belongs to the gearbox.
fn gearbox_cooler(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumMachined, PartId::GearboxCasing);
    let neck = v(0.0520, 0.4180, -0.4740);
    let roof = v(0.0040, 0.3640, -0.4740);
    let top = 0.4330;
    super::dressing::foil_pipe(m, s, &[neck, neck.with_y(top - 0.0050), v(0.0400, top, neck.z), v(0.0170, top, neck.z), v(0.0040, top - 0.0110, roof.z), roof + Vec3::Y * 0.0200], 0.0070);
    let union = axis(roof - Vec3::Y * 0.0020, Vec3::Y);
    pin(m, s.with(M::AluminumCast), union, 0.0120, 0.0100, 0.0012, 24);
    extrude(m, s.with(M::HardwareZinc), shift(union, 0.0, 0.0, 0.0096), &polygon(6, 0.0190), &[], 0.0090, 0.0010);
    pin(m, s, shift(union, 0.0, 0.0, 0.0180), 0.0082, 0.0060, 0.0008, 20);
}

#[cfg(test)]
mod tests {
    use super::*;
    use svj_core::AudioStateSnapshot;
    use svj_sim::{compute_pose, rest_pose};

    /// Pipe and neck stay inside the ends of their hose while the engine rolls.
    #[test]
    fn hoses_keep_hold_of_both_pipes() {
        for roll in [-0.03f32, 0.0, 0.03] {
            let mut pose = rest_pose();
            compute_pose(&Default::default(), &AudioStateSnapshot { engine_roll: [roll], ..Default::default() }, &mut pose);
            for (i, [engine, car]) in OIL_HOSES.into_iter().enumerate() {
                let hose = pose[PartId::OilHose.nth(i).0 as usize].inverse();
                let pipe = hose * pose[PartId::EngineExternal.0 as usize];
                let tip = car.with_z(TANK_Z + NECK);
                for (p, middle) in [(pipe.transform_point3(engine - Vec3::Z * 0.0160), engine), (hose.transform_point3(tip), car), (hose.transform_point3(car + Vec3::Z * SHORT), car)] {
                    let off = (p - middle).truncate().length();
                    assert!(off + NIPPLE_R < BORE_R, "hose {i}, roll {roll}: the pipe stands {off} off the middle");
                }
                assert!(TANK_Z + NECK - (car.z + SHORT) > 0.0100, "the neck of hose {i} is too short");
            }
        }
    }
}
