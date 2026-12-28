//! Brake hydraulics after plates 611 02, 611 03, 612 01, 615 01 and 615 02 of the SVJ's parts catalogue: servo, master
//! cylinder, reservoir, ABS unit, pipes, and the hoses from the pipes to the calipers. Owner: suspension.
//!
//! A hose cannot bend with the wheel, so it is cut where the parts that carry it turn about each other: on the steering axis,
//! inside a rubber cup on the upper ball joint, and on the pivot axis of the upper wishbone, inside the union on the chassis.
//! `suspension::sensor_lead` does the same on the other leg.
//!
//! Units and routes are placed where our car has room (searched in point clouds of all poses); the plates show no measures.
use crate::brakes::{handed_frame, Brake};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec3};
use svj_core::hardpoints::{v, CornerHardpoints, FRONT, REAR};
use svj_core::{MaterialId as M, PartId};

const FIXED: Surf = Surf { mat: M::SatinBlackPlastic, part: PartId::SuspensionStatic };
const HOSE_R: f32 = 0.0045;
const PIPE_R: f32 = 0.0026;
/// The cup on the ball joint's cap, inner and outer radius and height. Sensor lead and hose both end in it.
pub const CUP: [f32; 3] = [0.0185, 0.0208, 0.0085];
/// How far beside the steering axis the hose stands in the cup.
const IN_CUP: f32 = 0.0094;
/// Its foot above the joint's cap, so that it does not dip into the cap when the wishbone tilts.
const FOOT: f32 = 0.0022;
/// Middle of the union on the wishbone's pivot axis, from the pivot outwards.
const UNION: f32 = 0.0700;

/// Axis of servo and master cylinder (x, y), and where the servo's shell begins and ends.
const SERVO: [f32; 2] = [0.4400, 0.6000];
const SERVO_Z: [f32; 2] = [1.1400, 1.2360];
const SERVO_R: f32 = 0.0820;
/// Outside of the tub's front wall.
const WALL: f32 = 1.0340;
/// Middle of the ABS unit's valve block and its size.
const ABS: Vec3 = v(0.0650, 0.5300, 1.1360);
const ABS_SIZE: Vec3 = v(0.1000, 0.0840, 0.0480);
/// Middle and size of the reservoir.
const TANK: Vec3 = v(0.2320, 0.6220, 1.1100);
const TANK_SIZE: Vec3 = v(0.1160, 0.0680, 0.1060);

/// Leg of the upper wishbone that carries the hose: the foremost at the front, the rearmost at the rear. With the way
/// outwards along the pivot axis.
fn leg(h: &CornerHardpoints, front: bool) -> (Vec3, Vec3, Vec3) {
    let p = h.upper_inboard[!front as usize];
    let mid = (h.upper_inboard[0] + h.upper_inboard[1]) * 0.5;
    (p, mid, (p - mid).normalize())
}

/// Where hose and pipe meet on the chassis.
fn union_at(h: &CornerHardpoints, front: bool) -> Vec3 {
    let (p, _, out) = leg(h, front);
    p + out * UNION
}

/// Hose of a left corner from the caliper to its bracket on the chassis.
pub fn hose(m: &mut MeshBuffer, h: &CornerHardpoints, front: bool) {
    let on = |part: PartId, material: M| Surf::new(material, part);
    let (upright, arm) = (PartId::Upright, PartId::UpperWishbone);
    // The caliper stands on this side of the axle.
    let dz = if front { -1.0 } else { 1.0 };
    let corner = if front { 0 } else { 2 };
    let at = handed_frame(corner);
    let from = at.transform_point3(Brake::of(corner).inlet());
    let ball = h.upper_ball;
    let kingpin = (ball - h.lower_ball).normalize();
    let cap = ball + kingpin * 0.0230;

    // Banjo on the inboard half, a rubber grommet on a strap under the caliper's upper bolt, over the ball joint into the cup.
    let zinc = on(upright, M::HardwareZinc);
    hex_bolt(m, zinc, axis(from + Vec3::X * 0.0064, -Vec3::X), 0.0130, true);
    pin(m, zinc, axis(from - Vec3::X * 0.0050, -Vec3::X), HOSE_R + 0.0018, 0.0220, 0.0008, 14);
    let bolt = at.transform_point3(Brake::of(corner).upper_lug());
    let hold = bolt + v(-0.0400, 0.0140, -0.0180 * dz);
    let beside = Vec3::X * IN_CUP;
    let way = [
        from - Vec3::X * 0.0120, from - Vec3::X * 0.0340, hold.lerp(from - Vec3::X * 0.0400, 0.55), hold, ball + v(0.0240, 0.0000, 0.0880 * dz), ball + v(0.0200, 0.0440, 0.0620 * dz),
        cap + beside + v(0.0010, 0.0420, 0.0240 * dz), cap + beside + kingpin * 0.0200, cap + beside + kingpin * FOOT,
    ];
    let line = spline(&way, 7);
    tube(m, on(upright, M::HoseRubber), &line, HOSE_R, 12);
    let k = 7 * 3;
    pin(m, on(upright, M::RubberSeal), axis(line[k] - (line[k + 1] - line[k - 1]).normalize() * 0.0060, line[k + 1] - line[k - 1]), 0.0090, 0.0120, 0.0020, 18);
    let foot = bolt + v(-0.0155, 0.0, 0.0);
    sweep(m, on(upright, M::SteelDark), &[foot + (foot - hold).with_x(0.0) * 0.5, foot, foot.lerp(hold, 0.5) + v(-0.0050, 0.0, 0.0), hold], &rect(0.0140, 0.0026, 0.0008), Vec3::X);

    // Out of the cup, along the channel of the leg under two clips, round the clevis and into the union on the pivot axis.
    let (p, mid, out) = leg(h, front);
    let along = (p - ball).normalize();
    let path = crate::suspension::wishbone_leg(ball, p, mid);
    let n = path.len() - 1;
    let lie = |t: f32| path[(t * n as f32).round() as usize] + Vec3::Y * (0.0045 * (1.10 - 0.15 * (t * core::f32::consts::PI).sin()) + HOSE_R);
    let mut run = vec![cap + along * (CUP[1] - 0.0014) + Vec3::Y * 0.0046, cap + along * 0.0290 + Vec3::Y * 0.0040, cap + along * 0.0410 - Vec3::Y * 0.0030];
    run.extend([0.28, 0.38, 0.48, 0.58, 0.66].map(lie));
    let end = p + out * UNION;
    run.extend([p + out * 0.0440 + v(0.0660, 0.0170, 0.0), end + v(0.0420, 0.0080, 0.0), end + v(0.0240, 0.0, 0.0), end + v(0.0060, 0.0, 0.0)]);
    let line = spline(&run, 6);
    tube(m, on(arm, M::HoseRubber), &line, HOSE_R, 12);
    pin(m, on(arm, M::HardwareZinc), axis(end + v(0.0060, 0.0, 0.0), Vec3::X), HOSE_R + 0.0018, 0.0170, 0.0008, 14);
    for t in [0.38, 0.62] {
        let clip = path[(t * n as f32).round() as usize] + Vec3::Y * 0.0148;
        bevel_box(m, on(arm, M::SteelDark), frame(clip - Vec3::Y * 0.0008, Vec3::Y, along), Vec3::new(0.0300, 0.0140, 0.0020), 0.0006);
    }

    // Union in a bent plate on the end of the chassis rail.
    let s = FIXED.with(M::HardwareZinc);
    pin(m, s, axis(end - out * 0.0095, out), 0.0105, 0.0200, 0.0012, 20);
    let seat = end + out * 0.0114;
    let inner = p.x - 0.0660 + if front { 0.0195 } else { 0.0145 };
    let plate = FIXED.with(M::SteelDark);
    bevel_box(m, plate, Mat4::from_translation(v((inner + 0.0010 + seat.x + 0.0140) * 0.5, seat.y, seat.z)), Vec3::new(seat.x + 0.0130 - inner, 0.0300, 0.0034), 0.0008);
    let back = -out.z.signum();
    let flange = if front { -back } else { back };
    bevel_box(m, plate, Mat4::from_translation(v(inner + 0.0021, seat.y, seat.z + flange * 0.0150)), Vec3::new(0.0042, 0.0290, 0.0330), 0.0008);
    hex_bolt(m, s, axis(v(inner + 0.0036, seat.y, seat.z + flange * 0.0210), Vec3::X), 0.0090, true);
    // Spring clip that locks the union in its hole.
    bevel_box(m, s, axis(seat + out * 0.0024, out), Vec3::new(0.0240, 0.0160, 0.0012), 0.0004);
}

/// Hexagon nut of a pipe with its flare, from `p` along `d`.
fn nut(m: &mut MeshBuffer, p: Vec3, d: Vec3) {
    extrude(m, FIXED.with(M::HardwareZinc), axis(p, d), &polygon(6, 0.0100), &[], 0.0130, 0.0008);
}

fn pipe(m: &mut MeshBuffer, p: &[Vec3]) {
    let path = bend(p, 0.0140, 4);
    tube(m, FIXED, &path, PIPE_R, 8);
    let n = p.len();
    nut(m, p[0], p[1] - p[0]);
    nut(m, p[n - 1], p[n - 2] - p[n - 1]);
}

/// Clip round a pipe at `p` that runs along `along`, with a foot that ends at `foot`.
fn clip(m: &mut MeshBuffer, p: Vec3, along: Vec3, foot: Vec3) {
    let d = foot - p;
    bevel_box(m, FIXED, frame(p, along, d), Vec3::new(0.0110, 0.0110, 0.0100), 0.0014);
    bevel_box(m, FIXED, frame(p + d * 0.5, along, d), Vec3::new(0.0070, d.length(), 0.0080), 0.0008);
}

/// Everything that stands still.
pub fn build(m: &mut MeshBuffer) {
    servo(m);
    reservoir(m);
    abs_unit(m);
    let flip = |p: &[Vec3], side: f32| p.iter().map(|q| v(q.x * side, q.y, q.z)).collect::<Vec<_>>();
    let top = ABS.y + ABS_SIZE.y * 0.5 - 0.0010;
    let port = |x: f32| v(x, top, ABS.z);
    for (side, first) in [(1.0f32, vec![port(0.0550), v(0.0550, 0.6500, ABS.z)]), (-1.0, vec![port(0.0300), v(0.0300, 0.6480, ABS.z), v(-0.0550, 0.6500, ABS.z)])] {
        // Along the tube over the damper and down its front end.
        let u = union_at(&FRONT, true);
        let on = [v(0.1060, 0.6970, 1.2090), v(0.2520, 0.6970, 1.4310), v(0.3250, 0.6320, 1.5120), v(0.3720, 0.5200, 1.5780), v(u.x, u.y + 0.0170, u.z + 0.0600), v(u.x, u.y, u.z + 0.0560), v(u.x, u.y, u.z + 0.0120)];
        let mut p = first;
        p.extend(flip(&on, side));
        pipe(m, &p);
        let way = (on[1] - on[0]).normalize();
        for t in [0.18f32, 0.78] {
            let c = on[0].lerp(on[1], t);
            let foot = c + v(way.z, 0.0, -way.x) * 0.0160;
            clip(m, flip(&[c], side)[0], flip(&[way], side)[0], flip(&[foot], side)[0]);
        }
    }
    for (side, first) in [(1.0f32, vec![port(0.1000), v(0.1000, 0.6000, ABS.z), v(0.1000, 0.6000, 1.0500)]), (-1.0, vec![port(0.0780), v(0.0780, 0.6000, ABS.z), v(0.0780, 0.6000, 1.0500)])] {
        // Down the front wall into the tunnel, low along its side, under the rail behind the tub and up beside the casting.
        let u = union_at(&REAR, false);
        let on = [
            v(0.1400, 0.6000, 1.0500), v(0.1400, 0.3300, 1.0500), v(0.1400, 0.3000, 1.0200), v(0.1405, 0.1480, 0.9300), v(0.1405, 0.1470, 0.3000), v(0.1430, 0.1470, -0.2000), v(0.1460, 0.1470, -0.6000), v(0.1600, 0.1520, -0.6340),
            v(0.2500, 0.1580, -0.6400), v(0.2900, 0.1625, -0.6900), v(0.2830, 0.1615, -0.8600), v(0.2680, 0.1610, -0.9500), v(0.3000, 0.1800, -1.0200), v(0.3850, 0.3450, -1.1950), v(0.4100, 0.3900, -1.4000), v(u.x, 0.4050, u.z), v(u.x, u.y - 0.0085, u.z),
        ];
        let mut p = first;
        p.extend(flip(&on, side));
        pipe(m, &p);
        for (c, along, foot) in [
            (v(0.1400, 0.4900, 1.0500), Vec3::Y, v(0.1400, 0.4900, WALL - 0.0007)), (v(0.1405, 0.1473, 0.7800), Vec3::Z, v(0.1540, 0.1473, 0.7800)), (v(0.1405, 0.1470, 0.3600), Vec3::Z, v(0.1570, 0.1470, 0.3600)),
            (v(0.1423, 0.1470, -0.0400), Vec3::Z, v(0.1580, 0.1470, -0.0400)), (v(0.1450, 0.1470, -0.4600), Vec3::Z, v(0.1600, 0.1470, -0.4600)), (v(0.2888, 0.1622, -0.7200), Vec3::Z, v(0.2888, 0.1740, -0.7200)),
        ] {
            clip(m, flip(&[c], side)[0], along, flip(&[foot], side)[0]);
        }
    }
}

/// Vacuum servo on its snout with the bellows, held off the wall by three struts so that the steering's joint has its room, and
/// the tandem master cylinder.
fn servo(m: &mut MeshBuffer) {
    let [x, y] = SERVO;
    let at = Mat4::from_translation(v(x, y, SERVO_Z[0]));
    let shell = FIXED.with(M::GlossBlack);
    let (r, len) = (SERVO_R, SERVO_Z[1] - SERVO_Z[0]);
    let can = [
        (v2(0.0, 0.0), 0.0), (v2(0.0500, 0.0), 0.003), (v2(0.0560, 0.0070), 0.004), (v2(r - 0.0060, 0.0170), 0.010), (v2(r - 0.0020, 0.0420), 0.002), (v2(r, 0.0440), 0.001), (v2(r, 0.0520), 0.001), (v2(r - 0.0030, 0.0540), 0.001),
        (v2(r - 0.0040, 0.0700), 0.008), (v2(0.0560, len - 0.0110), 0.010), (v2(0.0360, len - 0.0030), 0.004), (v2(0.0300, len), 0.002), (v2(0.0, len), 0.0),
    ];
    lathe(m, shell, at, &fillet(&can, 4, false), 56);
    // Crimped tabs round the seam.
    for i in 0..12 {
        let a = Mat4::from_rotation_z(i as f32 / 12.0 * core::f32::consts::TAU + 0.12);
        bevel_box(m, shell, shift(at * a, r - 0.0002, 0.0, 0.0480), Vec3::new(0.0020, 0.0140, 0.0050), 0.0006);
    }
    // Snout with the pedal's rod in it, from its cuff on the wall.
    let cuff = Mat4::from_translation(v(x, y, WALL - 0.0004));
    ring(m, FIXED.with(M::HoseRubber), cuff, 0.0100, 0.0210, 0.0070, 0.0014, 28);
    bellows(m, FIXED.with(M::HoseRubber), shift(cuff, 0.0, 0.0, 0.0060), 0.0180, 0.0260, SERVO_Z[0] - WALL - 0.0040, 8, 0.0040);
    // Struts from bolted feet on the wall to the studs of the servo.
    for (foot, stud) in [(v(0.5080, 0.6250, WALL), v(0.4840, 0.6170, 0.0)), (v(0.5060, 0.5350, WALL), v(0.4660, 0.5600, 0.0)), (v(0.4330, 0.6430, WALL), v(0.4320, 0.6440, 0.0))] {
        let end = stud.with_z(SERVO_Z[0] + 0.0030);
        sweep(m, FIXED, &[foot + Vec3::Z * 0.0030, end], &rect(0.0160, 0.0100, 0.0020), Vec3::X);
        bevel_box(m, FIXED, Mat4::from_translation(foot + Vec3::Z * 0.0022), Vec3::new(0.0340, 0.0240, 0.0050), 0.0012);
        for d in [-0.0125f32, 0.0125] {
            hex_bolt(m, FIXED.with(M::HardwareZinc), Mat4::from_translation(foot + v(d, 0.0, 0.0044)), 0.0065, true);
        }
    }

    // Master cylinder: flange with two nuts, body, closing plug, two outlets on the side, two inlets on top.
    let alu = FIXED.with(M::AluminumCast);
    let f = Mat4::from_translation(v(x, y, SERVO_Z[1]));
    let flange = hull(&[(v2(0.0, 0.0), 0.0220), (v2(0.0270, 0.0110), 0.0085), (v2(-0.0270, -0.0110), 0.0085)], 24);
    extrude(m, alu, shift(f, 0.0, 0.0, -0.0010), &flange, &[], 0.0080, 0.0012);
    for k in [-1.0f32, 1.0] {
        hex_bolt(m, alu.with(M::HardwareZinc), shift(f, 0.0270 * k, 0.0110 * k, 0.0068), 0.0100, true);
    }
    let body = [(v2(0.0, 0.0), 0.0), (v2(0.0180, 0.0), 0.0), (v2(0.0180, 0.0570), 0.0015), (v2(0.0130, 0.0590), 0.0010), (v2(0.0130, 0.0650), 0.0010), (v2(0.0, 0.0650), 0.0)];
    lathe(m, alu, f, &fillet(&body, 3, false), 32);
    for (i, z) in [0.0200f32, 0.0450].into_iter().enumerate() {
        pin(m, alu, axis(v(x - 0.0140, y, SERVO_Z[1] + z), -Vec3::X), 0.0085, 0.0100, 0.0010, 18);
        pin(m, alu, axis(v(x, y + 0.0140, SERVO_Z[1] + z), Vec3::Y), 0.0100, 0.0080, 0.0010, 20);
        pin(m, FIXED.with(M::RubberSeal), axis(v(x, y + 0.0210, SERVO_Z[1] + z), Vec3::Y), 0.0088, 0.0080, 0.0014, 18);
        // Pipe to the front of the ABS unit, hose from the reservoir.
        let k = i as f32;
        let from = v(x - 0.0235, y, SERVO_Z[1] + z);
        let port = v(0.0900 - 0.0500 * k, 0.5560, ABS.z + ABS_SIZE.z * 0.5 - 0.0010);
        pipe(m, &[from, v(0.3500, y, from.z), v(0.1300 - 0.0300 * k, 0.5900 + 0.0100 * k, from.z - 0.0060), v(port.x, port.y, port.z + 0.0500), port]);
        let out = v(TANK.x + 0.0280 + 0.0200 * k, TANK.y - 0.0180, TANK.z + TANK_SIZE.z * 0.5 - 0.0020);
        let line = [out, out + v(0.0, 0.0, 0.0300), v(0.3300, 0.6480, from.z - 0.0020), v(x - 0.0300, y + 0.0560, from.z), v(x - 0.0060, y + 0.0560, from.z), v(x, y + 0.0440, from.z), v(x, y + 0.0260, from.z)];
        tube(m, FIXED.with(M::HoseRubber), &spline(&line, 6), 0.0055, 12);
        pin(m, FIXED, axis(out - Vec3::Z * 0.0040, Vec3::Z), 0.0075, 0.0120, 0.0010, 16);
    }
}

/// Reservoir on its bracket beside the column, under the cowl.
fn reservoir(m: &mut MeshBuffer) {
    let grey = FIXED.with(M::SatinGreyPlastic);
    let half = TANK_SIZE * 0.5;
    let low = Mat4::from_translation(TANK - Vec3::Y * half.y * 0.5);
    let high = Mat4::from_translation(TANK + Vec3::Y * half.y * 0.5);
    bevel_box(m, grey, low, Vec3::new(TANK_SIZE.x, half.y + 0.0010, TANK_SIZE.z), 0.0100);
    bevel_box(m, grey, high, Vec3::new(TANK_SIZE.x - 0.0040, half.y + 0.0010, TANK_SIZE.z - 0.0040), 0.0100);
    // Weld seam between the halves, and the cap with its ribs.
    bevel_box(m, grey, Mat4::from_translation(TANK), Vec3::new(TANK_SIZE.x + 0.0050, 0.0034, TANK_SIZE.z + 0.0050), 0.0010);
    let cap = axis(TANK + v(-0.0180, half.y - 0.0020, 0.0100), Vec3::Y);
    pin(m, grey, cap, 0.0200, 0.0080, 0.0010, 32);
    extrude(m, FIXED, shift(cap, 0.0, 0.0, 0.0050), &toothed(20, 0.0212, 0.0228, 0.32, 0.22), &[], 0.0140, 0.0010);
    // Bracket: a shelf and the leaf it is bolted to the wall with.
    let shelf = TANK.y - half.y - 0.0015;
    bevel_box(m, FIXED, Mat4::from_translation(v(TANK.x, shelf, (WALL + TANK.z + 0.0290) * 0.5)), Vec3::new(0.0700, 0.0030, TANK.z + 0.0310 - WALL), 0.0008);
    bevel_box(m, FIXED, Mat4::from_translation(v(TANK.x, shelf - 0.0190, WALL + 0.0030)), Vec3::new(0.0680, 0.0390, 0.0074), 0.0008);
    for x in [-0.0230f32, 0.0230] {
        hex_bolt(m, FIXED.with(M::HardwareZinc), Mat4::from_translation(v(TANK.x + x, shelf - 0.0240, WALL + 0.0064)), 0.0085, true);
    }
}

/// ABS unit (plate 611 02): control unit, valve block with four outlets on top and two inlets ahead, pump motor.
fn abs_unit(m: &mut MeshBuffer) {
    let block = FIXED.with(M::AluminumMachined);
    let half = ABS_SIZE * 0.5;
    bevel_box(m, block, Mat4::from_translation(ABS), ABS_SIZE, 0.0016);
    let ecu = v(ABS.x, ABS.y - 0.0020, ABS.z - half.z - 0.0190);
    bevel_box(m, FIXED, Mat4::from_translation(ecu), Vec3::new(ABS_SIZE.x + 0.0120, ABS_SIZE.y + 0.0040, 0.0390), 0.0040);
    // Its plug on the side away from the pedals.
    bevel_box(m, FIXED, Mat4::from_translation(ecu - Vec3::X * (half.x + 0.0140)), Vec3::new(0.0200, 0.0560, 0.0260), 0.0025);
    let motor = v(ABS.x, ABS.y - 0.0160, ABS.z + half.z - 0.0010);
    let can = [(v2(0.0, 0.0), 0.0), (v2(0.0290, 0.0), 0.0005), (v2(0.0290, 0.0040), 0.0005), (v2(0.0260, 0.0050), 0.0005), (v2(0.0260, 0.0480), 0.0040), (v2(0.0100, 0.0500), 0.0010), (v2(0.0100, 0.0540), 0.0010), (v2(0.0, 0.0540), 0.0)];
    lathe(m, FIXED, Mat4::from_translation(motor), &fillet(&can, 3, false), 40);
    for (x, y) in [(-0.0420, -0.0320), (0.0420, -0.0320)] {
        socket_bolt(m, block.with(M::HardwareZinc), Mat4::from_translation(ABS + v(x, y, half.z)), 0.0040);
    }
    // Tray on the wall with two rubber mounts under the block.
    let tray = ABS.y - half.y - 0.0100;
    let depth = ABS.z + 0.0240 - WALL;
    bevel_box(m, FIXED, Mat4::from_translation(v(ABS.x, tray, WALL + depth * 0.5 - 0.0005)), Vec3::new(0.0960, 0.0030, depth + 0.0010), 0.0008);
    bevel_box(m, FIXED, Mat4::from_translation(v(ABS.x, tray - 0.0190, WALL + 0.0015)), Vec3::new(0.0940, 0.0390, 0.0042), 0.0008);
    for x in [-0.0320f32, 0.0320] {
        pin(m, FIXED.with(M::RubberSeal), axis(v(ABS.x + x, tray + 0.0010, ABS.z), Vec3::Y), 0.0100, 0.0100, 0.0020, 20);
        hex_bolt(m, FIXED.with(M::HardwareZinc), Mat4::from_translation(v(ABS.x + x, tray - 0.0240, WALL + 0.0032)), 0.0085, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use svj_core::hardpoints;
    use svj_core::{AudioStateSnapshot, ControlState};
    use svj_sim::{compute_pose, rest_pose};

    /// The pieces of a hose are cut on the axes their parts turn about, so they stay together in every pose.
    #[test]
    fn the_hoses_stay_whole_at_full_lock_and_travel() {
        for (steer, up) in [(0.55f32, 0.035f32), (0.55, -0.035), (-0.55, 0.035), (-0.55, -0.035)] {
            let mut pose = rest_pose();
            let state = ControlState { steer: [steer], ..Default::default() };
            compute_pose(&state, &AudioStateSnapshot { suspension_travel: [up; 4], ..Default::default() }, &mut pose);
            for corner in [0, 2] {
                let h = hardpoints::corner(corner);
                let front = corner == 0;
                let end = union_at(&h, front);
                let [arm, body, hub] = [PartId::UpperWishbone.nth(corner), PartId::SuspensionStatic, PartId::Upright.nth(corner)].map(|p| pose[p.0 as usize]);
                assert!(arm.transform_point3(end).distance(body.transform_point3(end)) < 2e-4, "union, corner {corner}");
                let kingpin = (h.upper_ball - h.lower_ball).normalize();
                let cap = h.upper_ball + kingpin * 0.0230;
                // In the frame of the wishbone the hose's end wanders inside the cup.
                let foot = arm.inverse().transform_point3(hub.transform_point3(cap + Vec3::X * IN_CUP + kingpin * FOOT)) - cap;
                let off = (foot - kingpin * foot.dot(kingpin)).length();
                let height = foot.dot(kingpin);
                assert!(off + HOSE_R < CUP[0] - 0.0005, "hose touches the cup's wall, corner {corner}: {foot}");
                assert!(height > 0.0 && height < CUP[2] - 0.0020, "hose leaves the cup, corner {corner}: {height}");
            }
        }
    }
}
