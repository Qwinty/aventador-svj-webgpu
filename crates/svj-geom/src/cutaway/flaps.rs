//! Throttle plates on their spindles, shut: they turn in the bored bodies of `engine_bay::plenum`. Exhaust valves in the
//! side pipes of the silencer: body, flap, lever, rod and vacuum can.
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::PI;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::{EXHAUST_VALVE, EXHAUST_VALVE_HALF, THROTTLE_PITCH, THROTTLE_SPINDLE};
use svj_core::{MaterialId as M, PartId};
use svj_sim::flaps::{rod_ends, valve_axes, CAN_OUT, LEVER, LEVER_SHUT, ROD, ROD_PLANE, SHUT};

/// The bore has 36 mm.
const PLATE_R: f32 = 0.0355;
const SPINDLE_R: f32 = 0.0042;

pub fn throttles(m: &mut MeshBuffer) {
    for (part, first, side) in [(PartId::ThrottlePlateA, THROTTLE_SPINDLE[0], 1.0), (PartId::ThrottlePlateB, THROTTLE_SPINDLE[1], -1.0)] {
        for z in [0.0, -THROTTLE_PITCH] {
            // Local X along the spindle, Z along the bore.
            let f = frame(first + Vec3::Z * z, Vec3::X * side, Vec3::Y) * Mat4::from_rotation_x(-SHUT);
            throttle(m, Surf::new(M::SteelPolished, part), f);
        }
    }
}

pub fn build(m: &mut MeshBuffer) {
    for i in 0..2 {
        let mut left = MeshBuffer::default();
        exhaust_valve(&mut left, i);
        m.append(&left, Mat4::from_scale(Vec3::new(if i == 0 { 1.0 } else { -1.0 }, 1.0, 1.0)));
    }
}

/// Bore of the exhaust pipe, its outside, and the flap.
const PIPE: [f32; 2] = [0.0364, 0.0380];
const FLAP_R: f32 = 0.0356;

/// Left-hand exhaust valve, shut. Local X outwards, Y up along the spindle, Z against the gas.
fn exhaust_valve(m: &mut MeshBuffer, i: usize) {
    let [out, up, way] = valve_axes();
    let f = Mat4::from_cols(out.extend(0.0), up.extend(0.0), (-way).extend(0.0), EXHAUST_VALVE.extend(1.0));
    let body = Surf::new(M::SteelDark, PartId::ExhaustValve);
    let still = Surf::new(M::HardwareZinc, PartId::ExhaustStatic);
    // Cast ring between the two ends of pipe, which it takes up in a step; a rib round each end.
    let (h, e) = (EXHAUST_VALVE_HALF, EXHAUST_VALVE_HALF + 0.0060);
    let mut ring_of = vec![(v2(PIPE[0], -h + 0.0002), 0.0002), (v2(PIPE[1] + 0.0002, -h + 0.0002), 0.0002), (v2(PIPE[1] + 0.0002, -e), 0.0004)];
    let outside = [(0.0420, -e, 0.0008), (0.0455, -e + 0.0020, 0.0010), (0.0455, -e + 0.0070, 0.0010), (0.0425, -e + 0.0090, 0.0020)];
    ring_of.extend(outside.iter().map(|&(r, z, b)| (v2(r, z), b)));
    ring_of.extend(outside.iter().rev().map(|&(r, z, b)| (v2(r, -z), b)));
    ring_of.extend([(v2(PIPE[1] + 0.0002, e), 0.0004), (v2(PIPE[1] + 0.0002, h - 0.0002), 0.0002), (v2(PIPE[0], h - 0.0002), 0.0002), (v2(PIPE[0], -h + 0.0002), 0.0)]);
    lathe(m, body, f, &fillet(&ring_of, 2, false), density::round(56));
    // Bearing of the spindle: closed above, open to the lever below.
    let down = f * Mat4::from_rotation_x(PI * 0.5);
    let upward = f * Mat4::from_rotation_x(-PI * 0.5);
    pin(m, body, shift(upward, 0.0, 0.0, 0.0400), 0.0095, 0.0120, 0.0020, 28);
    ring(m, body, shift(down, 0.0, 0.0, 0.0400), 0.0050, 0.0095, 0.0260, 0.0012, 28);

    // Flap, spindle and lever turn as one.
    let flap = Surf::new(M::SteelPolished, PartId::ExhaustFlap.nth(i));
    let leaf = f * Mat4::from_rotation_y(-SHUT);
    extrude(m, flap.with(M::TitaniumHeatBlued), shift(leaf, 0.0, 0.0, -0.0011), &circle(Vec2::ZERO, FLAP_R, density::round(64)), &[], 0.0022, 0.0005);
    for y in [-0.0140, 0.0140] {
        socket_bolt(m, flap.with(M::HardwareBlackOxide), shift(leaf, 0.0, y, 0.0042), 0.0030);
    }
    let foot = ROD_PLANE - 0.0022;
    pin(m, flap, shift(down, 0.0, 0.0, -0.0480), 0.0046, 0.0480 + foot, 0.0006, 24);
    let arm = down * Mat4::from_rotation_z(-LEVER_SHUT);
    let lever = foot - 0.0050;
    extrude(m, flap.with(M::HardwareZinc), shift(arm, 0.0, 0.0, lever), &hull(&[(Vec2::ZERO, 0.0078), (v2(LEVER, 0.0), 0.0052)], 28), &[], 0.0036, 0.0008);
    pin(m, flap, shift(arm, LEVER, 0.0, lever + 0.0030), 0.0028, 0.0092, 0.0005, 16);

    // Rod: an eye on the lever's pin, the far end on the can's axis.
    let rod = Surf::new(M::SteelPolished, PartId::ExhaustRod.nth(i));
    let [eye, end] = rod_ends(0.0);
    ring(m, rod, frame(eye + up * 0.0020, -up, way), 0.0030, 0.0060, 0.0040, 0.0006, 20);
    let along = (end - eye).normalize();
    tube(m, rod, &[eye + along * 0.0052, eye + along * (ROD - 0.0010)], 0.0026, 14);
    pin(m, rod.with(M::HardwareZinc), axis(eye + along * (ROD - 0.0014), along), 0.0120, 0.0020, 0.0006, 24);

    // Vacuum can ahead of the valve, open where the rod goes in, with its bracket and heat shield.
    let can = f * Mat4::from_translation(Vec3::new(CAN_OUT, -ROD_PLANE, CAN_AT));
    let shell = [
        (v2(0.0051, 0.0), 0.0), (v2(0.0170, 0.0), 0.0010), (v2(0.0290, 0.0100), 0.0050), (v2(0.0295, 0.0240), 0.0008), (v2(0.0312, 0.0246), 0.0006), (v2(0.0312, 0.0280), 0.0006), (v2(0.0295, 0.0286), 0.0008), (v2(0.0285, 0.0420), 0.0060), (v2(0.0150, 0.0500), 0.0020), (v2(0.0140, 0.0470), 0.0010), (v2(0.0, 0.0470), 0.0),
        (v2(0.0, 0.0458), 0.0), (v2(0.0120, 0.0458), 0.0), (v2(0.0274, 0.0408), 0.0), (v2(0.0278, 0.0110), 0.0), (v2(0.0165, 0.0012), 0.0), (v2(0.0051, 0.0012), 0.0), (v2(0.0051, 0.0), 0.0),
    ];
    lathe(m, still, can, &fillet(&shell, 3, false), density::round(44));
    pin(m, still, shift(can, 0.0190, 0.0, 0.0460), 0.0030, 0.0150, 0.0006, 14);
    // Plate on the can's face, bent up to the ring.
    let steel = still.with(M::SteelDark);
    let face = f * Mat4::from_translation(Vec3::new(0.0, 0.0, CAN_AT)) * Mat4::from_rotation_y(PI);
    let plate = hull(&[(v2(-CAN_OUT, -ROD_PLANE), 0.0205), (v2(0.0, -0.0520), 0.0130)], 36);
    extrude(m, steel, face, &plate, &[circle(v2(-CAN_OUT, -ROD_PLANE), 0.0065, 24)], 0.0022, 0.0006);
    let strap = [Vec3::new(0.0, -0.0436, CAN_AT - 0.0012), Vec3::new(0.0, -0.0436, EXHAUST_VALVE_HALF)].map(|p| f.transform_point3(p));
    sweep(m, steel, &strap, &rect(0.0240, 0.0030, 0.0008), up);
    for x in [-0.0110, 0.0110] {
        hex_nut(m, still, shift(face, x - CAN_OUT, -ROD_PLANE, 0.0022), 0.0044);
    }
    // Half a tube of sheet between the hot pipe and the can.
    let toward = ROD_PLANE.atan2(-CAN_OUT);
    let sheet = [v2(0.0336, 0.0004), v2(0.0344, 0.0004), v2(0.0344, 0.0480), v2(0.0336, 0.0480), v2(0.0336, 0.0004)];
    lathe_arc(m, steel, can, &sheet, 28, toward - 1.25, toward + 1.25);
    for a in [toward - 0.7, toward + 0.7] {
        let q = Vec2::from_angle(a) * 0.0270;
        bevel_box(m, steel, shift(can, q.x, q.y, 0.0002) * Mat4::from_rotation_z(a), Vec3::new(0.0144, 0.0090, 0.0020), 0.0004);
    }
}

/// Face of the vacuum can along the pipe, from the valve's middle.
const CAN_AT: f32 = 0.0440;

/// Brass plate in the slot of its spindle, held by two screws.
fn throttle(m: &mut MeshBuffer, s: Surf, f: Mat4) {
    extrude(m, s.with(M::AnodizedGold), shift(f, 0.0, 0.0, -0.0008), &circle(Vec2::ZERO, PLATE_R, density::round(64)), &[], 0.0016, 0.0004);
    let half = PLATE_R - 0.0002;
    let along = f * Mat4::from_rotation_y(PI * 0.5);
    pin(m, s, shift(along, 0.0, 0.0, -half), SPINDLE_R, half * 2.0, 0.0004, 20);
    for x in [-0.0150, 0.0150] {
        socket_bolt(m, s.with(M::HardwareBlackOxide), shift(f, x, 0.0, SPINDLE_R - 0.0004), 0.0026);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use svj_core::{AudioStateSnapshot, ControlState};
    use svj_sim::{compute_pose, rest_pose};

    /// Shut, the plate fills the bore; it never reaches the wall, and leaves as much of it free as the sound says.
    #[test]
    fn throttle_plates_open_their_bore() {
        let mut m = MeshBuffer::default();
        throttles(&mut m);
        for open in [0.0f32, 0.1, 0.35, 0.7, 1.0] {
            let mut pose = rest_pose();
            compute_pose(&ControlState::default(), &AudioStateSnapshot { throttle_effective: [open], ..Default::default() }, &mut pose);
            for (part, axis) in [(PartId::ThrottlePlateA, THROTTLE_SPINDLE[0]), (PartId::ThrottlePlateB, THROTTLE_SPINDLE[1])] {
                let at = pose[part.0 as usize];
                let (mut wall, mut tall) = (0.0f32, 0.0f32);
                for v in m.vertices.iter().filter(|v| v.part() == part) {
                    let p = at.transform_point3(v.pos()) - axis;
                    let z = if p.z < -0.5 * THROTTLE_PITCH { p.z + THROTTLE_PITCH } else { p.z };
                    wall = wall.max(p.y.hypot(z));
                    if v.material() == M::AnodizedGold as u32 {
                        tall = tall.max(p.y.abs());
                    }
                }
                assert!(wall < 0.0360 && wall > 0.0350, "{part:?} open {open}: radius {wall}");
                assert!((1.0 - tall / PLATE_R - open).abs() < 0.03, "{part:?} open {open}: {}", 1.0 - tall / PLATE_R);
            }
        }
    }

    /// The flap leaves as much of the pipe free as the sound says and never touches it; the rod keeps its length, and its
    /// end stays on the axis of the can.
    #[test]
    fn exhaust_flaps_open_their_pipe() {
        let mut m = MeshBuffer::default();
        build(&mut m);
        let [out, up, way] = valve_axes();
        for open in [0.0f32, 0.2, 0.5, 0.8, 1.0] {
            let mut pose = rest_pose();
            compute_pose(&ControlState::default(), &AudioStateSnapshot { exhaust_valve: [open], ..Default::default() }, &mut pose);
            for (i, side) in [1.0f32, -1.0].into_iter().enumerate() {
                let place = |part: PartId, p: Vec3| (pose[part.0 as usize].transform_point3(p) * Vec3::new(side, 1.0, 1.0)) - EXHAUST_VALVE;
                let (mut wall, mut wide) = (0.0f32, 0.0f32);
                for v in m.vertices.iter().filter(|v| v.part() == PartId::ExhaustFlap.nth(i) && v.material() == M::TitaniumHeatBlued as u32) {
                    let p = place(v.part(), v.pos());
                    wall = wall.max(p.dot(out).hypot(p.dot(up)));
                    wide = wide.max(p.dot(out).abs());
                }
                assert!(wall < PIPE[0] - 0.0005, "open {open}: radius {wall}");
                assert!((1.0 - wide / FLAP_R - open).abs() < 0.04, "side {i} open {open}: {}", 1.0 - wide / FLAP_R);
                let [eye, end] = rod_ends(0.0).map(|p| place(PartId::ExhaustRod.nth(i), p * Vec3::new(side, 1.0, 1.0)));
                let pin = place(PartId::ExhaustFlap.nth(i), rod_ends(0.0)[0] * Vec3::new(side, 1.0, 1.0));
                assert!(eye.distance(pin) < 2e-5, "open {open}: the eye is {} off its pin", eye.distance(pin));
                assert!((end.dot(out) - CAN_OUT).abs() < 2e-5 && (end.dot(up) + ROD_PLANE).abs() < 2e-5, "open {open}: {end}");
                let deep = -end.dot(way) - CAN_AT;
                assert!((0.0020..0.0440).contains(&deep), "open {open}: the rod ends {deep} inside the can");
            }
        }
    }

    /// Behind each throttle the plenum is open: the plates reach 6.5 mm into its wall.
    #[test]
    fn throttles_open_into_the_plenum() {
        let walls: Vec<[Vec3; 3]> = crate::cutaway::clearance::built(crate::BuildGroup::EngineBay).iter().filter(|t| t.part == PartId::EngineExternal.0).map(|t| t.p).collect();
        for (first, side) in THROTTLE_SPINDLE.into_iter().zip([1.0f32, -1.0]) {
            for z in [0.0, -THROTTLE_PITCH] {
                for i in 0..8 {
                    let (sn, cs) = (PI * i as f32 / 4.0).sin_cos();
                    let (p, d) = (first + Vec3::new(0.0, 0.030 * sn, z + 0.030 * cs), -Vec3::X * side);
                    let free = walls.iter().filter_map(|&[a, b, c]| {
                        let (e1, e2) = (b - a, c - a);
                        let h = d.cross(e2);
                        let det = e1.dot(h);
                        let (u, q) = ((p - a).dot(h) / det, (p - a).cross(e1));
                        let (v, t) = (d.dot(q) / det, e2.dot(q) / det);
                        (det.abs() > 1e-12 && u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0).then_some(t)
                    }).fold(f32::MAX, f32::min);
                    assert!(free > 0.0700, "wall {free} behind the spindle, throttle at {first} {z}, ray {i}");
                }
            }
        }
    }

    #[test]
    fn plates_stand_in_the_bodies_of_the_plenum() {
        use crate::engine_bay::plenum::{BORE_R, LOBE_X, MID_X, THROTTLE_Y, THROTTLE_Z};
        assert!(PLATE_R < BORE_R);
        for (p, side) in THROTTLE_SPINDLE.into_iter().zip([1.0, -1.0]) {
            assert!((p.x - (side * (LOBE_X + 0.0290) + MID_X)).abs() < 1e-5 && p.y == THROTTLE_Y && p.z == THROTTLE_Z[0]);
        }
        assert!((THROTTLE_Z[0] - THROTTLE_Z[1] - THROTTLE_PITCH).abs() < 1e-5);
    }
}
