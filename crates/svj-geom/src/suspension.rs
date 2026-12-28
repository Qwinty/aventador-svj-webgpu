//! Pushrod suspension built on `svj_core::hardpoints`. Owner: worker-wheel-brake-susp.
//!
//! Everything is authored for the left side in the rest pose and mirrored for the right. Joints
//! are centred on the hardpoints, so any rigid motion about them keeps the parts connected.
use crate::buried::{drop_buried, without, Span, NEAR};
use crate::cutaway::CASE_JOINT;
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::{self, v, CornerHardpoints, ROLL_BAR};
use svj_core::{MaterialId as M, PartId};
use svj_sim::linkage::{self, SPRING_SEAT_BODY, SPRING_SEAT_ROD};

/// Both subframes are powder-coated satin black; only what is bolted to them is bare metal.
const FRAME: M = M::SatinBlackPlastic;

pub fn build(m: &mut MeshBuffer) {
    for axle in 0..2 {
        let front = axle == 0;
        let h = if front { hardpoints::FRONT } else { hardpoints::REAR };
        let mut c = MeshBuffer::default();
        upright(&mut c, &h, front);
        wishbone(&mut c, Surf::new(M::AluminumForged, PartId::LowerWishbone), h.lower_ball, h.lower_inboard, true, !front);
        wishbone(&mut c, Surf::new(M::AluminumForged, PartId::UpperWishbone), h.upper_ball, h.upper_inboard, false, false);
        rocker(&mut c, &h, front);
        tie_rod(&mut c, &h);
        anti_roll_bar(&mut c, &h, front);
        side_brackets(&mut c, &h, front);
        drop_buried(&mut c);
        // Nearly nothing is buried in the rest: the search would only take time.
        hub(&mut c, &h, front);
        pushrod(&mut c, &h, front);
        damper(&mut c, &h, SPRING_SEAT_BODY[axle]);
        halfshaft(&mut c, &h, linkage::outer_joint(axle * 2));
        sensor_lead(&mut c, &h, front);
        crate::brake_lines::hose(&mut c, &h, front);
        for side in 0..2 {
            place(m, &c, axle * 2 + side);
            damper_print(m, &h, axle * 2 + side);
        }
        let mut middle = MeshBuffer::default();
        centre(&mut middle, &h, front);
        m.append(&middle, Mat4::IDENTITY);
    }
    let mut shaft = MeshBuffer::default();
    crate::steering::build(&mut shaft);
    drop_buried(&mut shaft);
    m.append(&shaft, Mat4::IDENTITY);
    let mut lines = MeshBuffer::default();
    crate::brake_lines::build(&mut lines);
    m.append(&lines, Mat4::IDENTITY);
}

/// Append a left-hand corner mesh for `corner`: parts that exist per corner move to their index,
/// the right side is mirrored.
fn place(m: &mut MeshBuffer, c: &MeshBuffer, corner: usize) {
    let first = m.vertices.len();
    let mirror = Mat4::from_scale(Vec3::new(hardpoints::corner_side(corner), 1.0, 1.0));
    m.append(c, mirror);
    for v in &mut m.vertices[first..] {
        let part = v.part();
        if (PartId::WheelSpin.0..PartId::Crankshaft.0).contains(&part.0) || part == PartId::AntiRollBar || part == PartId::DropLink {
            v.material_part += (corner as u32) << 16;
        }
    }
}

/// Rounded rectangle for castings and box sections.
fn block(w: f32, h: f32) -> Vec<Vec2> {
    rect(w, h, w.min(h) * 0.22)
}

/// `through_bolt` without the undersides and bores of its two washers.
fn bolted(m: &mut MeshBuffer, s: Surf, at: Mat4, d: f32, grip: f32) {
    let t = d * 0.14;
    let sealed = |p: Span| {
        let (lo, hi) = if p.z[0] > -grip * 0.5 { (p.z[0], p.z[1]) } else { (-grip - p.z[1], -grip - p.z[0]) };
        lo > -NEAR && hi < t + NEAR && (p.r[1] < d * 0.5 + t * 0.25 + NEAR || hi < NEAR)
    };
    without(m, at, sealed, |m| through_bolt(m, s, at, d, grip));
}

/// Rubber-bonded bush centred on `p` along `dir`: outer shell, rubber, steel sleeve. `shut`: something stands before its ends,
/// so nobody looks into the bore.
fn bush(m: &mut MeshBuffer, s: Surf, p: Vec3, dir: Vec3, r: f32, len: f32, shut: bool) {
    let at = axis(p, dir);
    let n = density::round(32);
    ring(m, s, shift(at, 0.0, 0.0, -len * 0.5), r * 0.74, r, len, 0.0015, n);
    ring(m, s.with(M::HoseRubber), shift(at, 0.0, 0.0, -len * 0.47), r * 0.40, r * 0.76, len * 0.94, 0.002, n);
    let sleeve = |m: &mut MeshBuffer| ring(m, s.with(M::SteelPolished), shift(at, 0.0, 0.0, -len * 0.64), r * 0.22, r * 0.44, len * 1.28, 0.0008, n);
    without(m, at, |t| shut && t.r[1] < r * 0.22 + 0.0008 + NEAR, sleeve);
}

/// Ball joint about `p`: housing with circlip cap on `s`, ball, stud and boot on `stud`. The boot
/// is a dome about the ball, so it clears the housing at every angle.
fn ball_joint(m: &mut MeshBuffer, s: Surf, stud: Surf, p: Vec3, dir: Vec3, r: f32) {
    let at = axis(p, dir);
    let n = density::round(28);
    let body = [
        (v2(0.0, -r * 0.92), 0.0), (v2(r * 0.70, -r * 0.92), 0.001), (v2(r * 0.74, -r * 0.80), 0.0005), (v2(r * 0.96, -r * 0.80), 0.0015), (v2(r, r * 0.42), 0.0030),
        (v2(r * 0.80, r * 0.60), 0.0010), (v2(r * 0.68, r * 0.60), 0.0005), (v2(r * 0.60, 0.0), 0.0), (v2(r * 0.60, -r * 0.60), 0.0), (v2(0.0, -r * 0.60), 0.0),
    ];
    lathe(m, s, at, &fillet(&body, 2, false), n);
    ring(m, s.with(M::SteelDark), shift(at, 0.0, 0.0, -r * 0.90), r * 0.58, r * 0.72, r * 0.10, 0.0003, n);
    let dome = |deg: f32, k: f32| Vec2::from_angle((90.0 - deg).to_radians()) * r * k;
    let boot = [
        (dome(46.0, 0.97), 0.0), (dome(50.0, 1.04), 0.0), (dome(42.0, 1.06), 0.0), (dome(33.0, 1.06), 0.0), (dome(26.0, 1.06), 0.001), (v2(r * 0.50, r * 1.12), 0.0005), (v2(r * 0.52, r * 1.24), 0.001),
        (v2(r * 0.36, r * 1.40), 0.001), (v2(r * 0.30, r * 1.40), 0.0),
    ];
    lathe(m, stud.with(M::HoseRubber), at, &fillet(&boot, 2, false), n);
    let steel = stud.with(M::SteelPolished);
    sphere(m, steel, at, r * 0.56, 12);
    lathe(m, steel, at, &[v2(r * 0.30, r * 0.4), v2(r * 0.34, r * 1.2), v2(r * 0.26, r * 2.1), v2(0.0, r * 2.1)], 20);
}

/// Hub carrier: bearing ring, forked legs to the ball joints, steering arm and caliper lugs. The
/// hub and its flange turn with the wheel.
fn upright(m: &mut MeshBuffer, h: &CornerHardpoints, front: bool) {
    let s = Surf::new(M::AluminumCast, PartId::Upright);
    let hub = h.hub;
    let x = |d: f32| v(hub.x + d, hub.y, hub.z);
    let at = axis(x(0.0), Vec3::X);
    let n = density::round(56);
    // Bearing carrier.
    let carrier = [
        (v2(0.0565, -0.1080), 0.001), (v2(0.0700, -0.1080), 0.003), (v2(0.0740, -0.0980), 0.003), (v2(0.0790, -0.0800), 0.003), (v2(0.0840, -0.0560), 0.004),
        (v2(0.0660, -0.0480), 0.003), (v2(0.0540, -0.0480), 0.001), (v2(0.0535, -0.0640), 0.0), (v2(0.0565, -0.0680), 0.0), (v2(0.0565, -0.1000), 0.0), (v2(0.0565, -0.1080), 0.0),
    ];
    lathe(m, s, at, &fillet(&carrier, 3, false), n);
    for i in 0..5 {
        let a = i as f32 / 5.0 * TAU + 0.3;
        let p = Vec3::new(a.cos() * 0.0665, a.sin() * 0.0665, -0.1080);
        hex_bolt(m, s.with(M::HardwareZinc), at * Mat4::from_translation(p) * Mat4::from_rotation_x(PI), 0.0110, true);
    }

    // Two ribs converge from the carrier on each ball joint boss.
    let legs = |m: &mut MeshBuffer, end: Vec3, boss_r: f32, boss_h: f32, spread: f32, from_r: f32| {
        let d = (end - x(end.x - hub.x)).normalize();
        let side = Vec3::X.cross(d);
        for k in [-1.0f32, 1.0] {
            let a = (d + side * k * spread).normalize();
            // The root runs radially through the carrier's wall, clear of the bore.
            let (root, start) = (x(-0.0800) + a * 0.0610, x(-0.0800) + a * 0.0780);
            let mid = start.lerp(end, 0.52) + side * k * from_r * spread * 0.30 + Vec3::X * 0.004;
            sweep_scaled(m, s, &spline(&[root, start, mid, end], 7), &i_beam(0.030, 0.034, 0.012), Vec3::X, |t| Vec2::splat(1.12 - 0.34 * t));
        }
        // Web between the ribs.
        let web = [x(-0.0800) + d * 0.0660, end];
        sweep(m, s, &web, &block(boss_r * 1.5, 0.010), Vec3::X);
        let up = if end.y > hub.y { Vec3::Y } else { -Vec3::Y };
        let b = axis(end - up * boss_h * 0.5, up);
        pin(m, s, b, boss_r, boss_h, 0.0025, density::round(32));
        hex_nut(m, s.with(M::HardwareZinc), axis(end - up * boss_h * 0.5, -up), 0.0130);
    };
    let (up_boss, low_boss) = (v(h.upper_ball.x, h.upper_ball.y - 0.050, h.upper_ball.z), v(h.lower_ball.x, h.lower_ball.y + 0.052, h.lower_ball.z));
    legs(m, up_boss, 0.0200, 0.030, 0.62, 0.0745);
    legs(m, low_boss, 0.0210, 0.028, 0.75, 0.0745);

    // Steering arm (front) or toe-link arm (rear).
    let t = h.tie_outboard;
    let dz = (t.z - hub.z).signum();
    let arm = [x(-0.085) + v(0.0, (t.y - hub.y) * 0.40, dz * 0.064), v(hub.x - 0.106, t.y - 0.014, t.z - dz * 0.034), t + v(0.0, -0.036, 0.0)];
    sweep_scaled(m, s, &spline(&arm, 8), &i_beam(0.034, 0.028, 0.012), Vec3::X, |t| Vec2::splat(1.1 - 0.35 * t));
    pin(m, s, axis(t - Vec3::Y * 0.0480, Vec3::Y), 0.0155, 0.0240, 0.002, density::round(28));

    // Lugs that carry the caliper, bolted from inboard.
    let b = crate::brakes::Brake::of(if front { 0 } else { 2 });
    let cx = hub.x + b.rotor_z - 0.0640;
    for k in [-1.0f32, 1.0] {
        let a = b.caliper_angle + k * 0.40;
        // Local +X of the wheel frame is rearwards.
        let dir = v(0.0, a.sin(), -a.cos());
        let root = x(-0.0760) + dir * 0.069;
        let tip = v(cx - 0.004, hub.y, hub.z) + dir * (b.rotor_r - 0.040);
        sweep_scaled(m, s, &spline(&[root, root.lerp(tip, 0.5) - Vec3::X * 0.006, tip], 6), &i_beam(0.032, 0.026, 0.012), Vec3::X, |t| Vec2::splat(1.15 - 0.25 * t));
        let seat = axis(tip - Vec3::X * 0.014, Vec3::X);
        pin(m, s, seat, 0.0150, 0.032, 0.002, density::round(28));
        hex_bolt(m, s.with(M::HardwareZinc), axis(tip - Vec3::X * 0.014, -Vec3::X), 0.0150, true);
    }
}

/// Wheel-speed sensor and its lead to the chassis. Each piece moves with one part, and the pieces
/// meet where those parts turn about each other: on the ball joint and on the wishbone's pivot axis.
fn sensor_lead(m: &mut MeshBuffer, h: &CornerHardpoints, front: bool) {
    const R: f32 = 0.0028;
    // The sensor sits on the side away from the tie rod.
    let (leg, dz) = if front { (1, -1.0) } else { (0, 1.0) };
    let on = |part: PartId, material: M| Surf::new(material, part);
    let cable = |m: &mut MeshBuffer, part: PartId, path: &[Vec3]| tube(m, on(part, M::HoseRubber), path, R, density::round(10));

    let q = h.hub + v(-0.0760, 0.060, 0.050 * dz);
    pin(m, on(PartId::Upright, M::SatinBlackPlastic), axis(q, v(-0.2, 0.7, 0.6 * dz)), 0.0075, 0.030, 0.0015, density::round(18));
    // Slack loop past the ball joint, then down the steering axis into a cup on its cap.
    let ball = h.upper_ball;
    let kingpin = (ball - h.lower_ball).normalize();
    let cap = ball + kingpin * 0.0230;
    let loop_ = [
        q + v(-0.004, 0.016, 0.014 * dz), q + v(-0.014, 0.032, 0.022 * dz), ball + v(0.028, -0.026, 0.0450 * dz), ball + v(0.013, 0.018, 0.0430 * dz), ball + v(0.008, 0.0480, 0.0320 * dz),
        cap + v(0.002, 0.0350, 0.0100 * dz), cap + kingpin * 0.0200, cap + kingpin * 0.0006,
    ];
    cable(m, PartId::Upright, &spline(&loop_, 7));
    let arm = PartId::UpperWishbone;
    // The brake's hose ends in the same cup.
    let cup = crate::brake_lines::CUP;
    ring(m, on(arm, M::HoseRubber), axis(cap - kingpin * 0.0004, kingpin), cup[0], cup[1], cup[2], 0.0008, density::round(32));

    // Along the channel of the leg, under a clip, and off it to the pivot axis.
    let p = h.upper_inboard[leg];
    let mid = (h.upper_inboard[0] + h.upper_inboard[1]) * 0.5;
    let (out, along) = ((p - mid).normalize(), (p - ball).normalize());
    let path = wishbone_leg(ball, p, mid);
    let n = path.len() - 1;
    let lie = |t: f32| path[(t * n as f32).round() as usize] + Vec3::Y * (0.0045 * (1.10 - 0.15 * (t * PI).sin()) + R);
    let mut run = vec![cap + along * (cup[1] - 0.0014) + Vec3::Y * 0.0036, cap + along * 0.0270 + Vec3::Y * 0.0036, cap + along * 0.0370 - Vec3::Y * 0.0040];
    run.extend([0.26, 0.36, 0.46, 0.56, 0.66, 0.74].map(lie));
    let end = p - out * 0.0490;
    run.extend([p.lerp(end, 0.55) + v(0.0500, 0.0165, 0.0), end + v(0.0270, 0.0060, 0.0), end + v(0.0140, 0.0, 0.0), end]);
    cable(m, arm, &spline(&run, 6));
    let clip = path[(0.46 * n as f32).round() as usize] + Vec3::Y * 0.0122;
    bevel_box(m, on(arm, M::SteelDark), frame(clip, Vec3::Y, along), Vec3::new(0.030, 0.018, 0.0020), 0.0006);
    torx_bolt(m, on(arm, M::HardwareBlackOxide), axis(clip + Vec3::Y * 0.001, Vec3::Y), 0.0055);

    // Plug on the clevis, on the pivot axis, and the last piece into the rail.
    let fixed = PartId::SuspensionStatic;
    pin(m, on(fixed, M::SatinBlackPlastic), axis(p - out * 0.0420, -out), 0.0078, 0.0150, 0.0010, density::round(20));
    let hole = p - out * 0.0580 + v(-0.0660, 0.0200, 0.0);
    cable(m, fixed, &spline(&[end + v(-0.0040, 0.0040, 0.0), end + v(-0.0130, 0.0170, 0.0), hole + v(0.0220, 0.0160, 0.0), hole + v(0.0040, 0.0140, 0.0), hole - Vec3::Y * 0.0040], 7));
    ring(m, on(fixed, M::HoseRubber), axis(hole - Vec3::Y * 0.0010, Vec3::Y), R - 0.0002, 0.0065, 0.0040, 0.0008, density::round(20));
}

/// Hub, flange and the bell of the outer driveshaft joint: everything that turns with the wheel.
fn hub(m: &mut MeshBuffer, h: &CornerHardpoints, front: bool) {
    let s = Surf::new(M::SteelPolished, PartId::WheelSpin);
    let at = axis(h.hub, Vec3::X);
    let n = density::round(48);
    let flange_z = b_mount(front) + 0.0002;
    let joint = -linkage::OUTER_JOINT[!front as usize];
    let floor = joint + 0.0450;
    let bell = [
        (v2(0.0, floor), 0.0), (v2(0.0300, floor), 0.0), (v2(0.0420, floor - 0.0090), 0.0), (v2(0.0458, floor - 0.0240), 0.0), (v2(0.0458, joint - 0.0140), 0.0005), (v2(0.0510, joint - 0.0140), 0.0012),
        (v2(0.0510, joint + 0.0060), 0.0008), (v2(0.0494, joint + 0.0080), 0.0008), (v2(0.0494, floor.max(-0.0700)), 0.0), (v2(0.0380, floor.max(-0.0700) + 0.004), 0.0),
    ];
    lathe(m, s.with(M::SteelDark), at, &fillet(&bell, 3, false), n);
    let hub = [
        (v2(0.0400, -0.0720), 0.0), (v2(0.0490, -0.0720), 0.001), (v2(0.0490, -0.0440), 0.002), (v2(0.0430, -0.0400), 0.004), (v2(0.0420, flange_z - 0.0100), 0.006), (v2(0.0780, flange_z - 0.0080), 0.002),
        (v2(0.0780, flange_z), 0.001), (v2(0.0300, flange_z), 0.001), (v2(0.0300, 0.0020), 0.001), (v2(0.0, 0.0020), 0.0),
    ];
    // The hollow of its face lies behind the centre lock.
    without(m, at, |t| t.r[1] < 0.0310 + NEAR, |m| lathe(m, s, at, &fillet(&hub, 3, false), n));
    // Lip that closes the bell on the ball of the boot.
    let lip = shift(at, 0.0, 0.0, joint - 0.0060);
    without(m, lip, |t| t.z[0] > 0.0070 - NEAR || t.r[0] > 0.0462 - NEAR, |m| ring(m, s.with(M::RubberSeal), lip, 0.0390, 0.0462, 0.0080, 0.0010, n));
    // Wheel-speed encoder ring.
    let encoder = shift(at, 0.0, 0.0, -0.0465);
    without(m, encoder, |t| t.r[1] < 0.0470 + NEAR, |m| {
        extrude(m, s.with(M::SteelDark), encoder, &toothed(36, 0.0505, 0.0530, 0.30, 0.22), &[circle(Vec2::ZERO, 0.0470, 36)], 0.0060, 0.0)
    });
}

/// Outboard face of the disc hat in the wheel frame.
fn b_mount(front: bool) -> f32 {
    if front { 0.0415 - 0.008 } else { 0.0572 - 0.008 }
}

/// Centre line of a wishbone's leg. The legs leave the ball joint close together and bow outwards
/// to the bushes.
pub fn wishbone_leg(ball: Vec3, p: Vec3, mid: Vec3) -> Vec<Vec3> {
    let out = (p - mid).normalize();
    let bow = ball.lerp(p, 0.55) + out * 0.020;
    let end = p + (bow - p).normalize() * 0.018;
    let start = ball + (bow - ball).normalize() * 0.0215;
    spline(&[start, ball.lerp(bow, 0.5) + out * 0.004, bow, end], 9)
}

/// Forged A-arm: I-section legs from the ball joint to two bushes, optional cross web.
fn wishbone(m: &mut MeshBuffer, s: Surf, ball: Vec3, inboard: [Vec3; 2], lower: bool, web: bool) {
    let pivot_axis = (inboard[0] - inboard[1]).normalize();
    let (w, hgt) = if lower { (0.036, 0.030) } else { (0.030, 0.025) };
    let mid = (inboard[0] + inboard[1]) * 0.5;
    for p in inboard {
        let out = (p - mid).normalize();
        sweep_scaled(m, s, &wishbone_leg(ball, p, mid), &i_beam(w, hgt, 0.009), Vec3::Y, |t| {
            Vec2::new(1.12 - 0.30 * (t * PI).sin(), 1.10 - 0.15 * (t * PI).sin())
        });
        bush(m, s, p, pivot_axis, 0.0245, 0.050, true);
        // Bolts of the inboard brackets, heads facing away from each other.
        let face = axis(p + out * 0.0422, out);
        hex_bolt(m, Surf::new(M::HardwareZinc, PartId::SuspensionStatic), face, 0.0170, true);
    }
    if web {
        let at = |t: f32, i: usize| ball.lerp(inboard[i], t) + (inboard[i] - mid).normalize() * 0.012;
        sweep(m, s, &[at(0.50, 0), at(0.50, 1)], &i_beam(0.026, 0.022, 0.008), Vec3::Y);
    }
    // Flared head round the ball joint; the studs point at the upright.
    let up = if lower { Vec3::Y } else { -Vec3::Y };
    ball_joint(m, s, Surf::new(M::SteelPolished, PartId::Upright), ball, up, if lower { 0.0285 } else { 0.0250 });
    let head = hull(&[(v2(0.0, 0.0), 0.030), (v2(-0.046, 0.022), 0.012), (v2(-0.046, -0.022), 0.012)], 24);
    let f = Mat4::from_cols(Vec3::X.extend(0.0), -Vec3::Z.extend(0.0), Vec3::Y.extend(0.0), (ball - Vec3::Y * 0.008).extend(1.0));
    extrude(m, s, f, &head, &[circle(Vec2::ZERO, 0.020, 28)], 0.016, 0.003);
}

/// Half width of the pushrod between its forks.
const ROD_HALF: f32 = 0.0115;

/// Forged end of the pushrod: a flat U whose prongs run together into the rod.
struct Fork {
    /// From the joint to the middle of a prong.
    gap: f32,
    /// From the joint to the bottom of the U, and to the plain rod.
    slot: f32,
    length: f32,
    /// Exponent of the U: 2 is an ellipse, more is squarer.
    square: f32,
}

impl Fork {
    /// Edges of the fork with its joint pin along `z` and the rod leaving along `dir`: the outer
    /// edge on the +z side and on the -z side, both from the joint to the rod, and the U from -z
    /// to +z.
    fn outline(&self, joint: Vec3, z: Vec3, dir: Vec3) -> [Vec<Vec3>; 3] {
        let e = (dir - z * dir.dot(z)).normalize();
        let smooth = |a: f32, b: f32, y: f32| {
            let t = ((y - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        // The prongs stand square to the pin; further down they lean into the direction of the rod.
        let slope = dir.dot(z) / dir.dot(e);
        let at = |x: f32, y: f32| joint + z * (x + slope * y * smooth(0.0, self.length, y)) + e * y;
        let outer = |y: f32| {
            let w = self.gap + 0.0058;
            w + (ROD_HALF - w) * smooth((self.slot - 0.0550).max(0.5 * self.slot), self.length, y)
        };
        let inner = |y: f32| (self.gap - 0.0055) * (1.0 - (y / self.slot).powf(self.square)).max(0.0).sqrt();
        let (n, foot) = (18, 0.0100);
        let side = |k: f32| (0..=n).map(|i| foot + (self.length - foot) * i as f32 / n as f32).map(|y| at(k * outer(y), y)).collect();
        let deep = |i: i32| foot + (self.slot - foot) * ((n - i.abs()) as f32 / n as f32 * PI * 0.5).sin();
        let slot = (-n..=n).map(|i| at(inner(deep(i)) * i.signum() as f32, deep(i))).collect();
        [side(1.0), side(-1.0), slot]
    }

    /// Eyes, bolt and pin.
    fn joint(&self, m: &mut MeshBuffer, s: Surf, joint: Vec3, z: Vec3) {
        for k in [-1.0f32, 1.0] {
            let eye = axis(joint + z * self.gap * k, z);
            // The washer closes the bore, the pin fills it.
            let bore = |t: Span| t.r[1] < 0.0090 + NEAR && (t.z[0] * k).min(t.z[1] * k) > -0.0045 - NEAR;
            without(m, eye, bore, |m| ring(m, s, shift(eye, 0.0, 0.0, -0.0065), 0.0070, 0.0170, 0.0130, 0.0020, density::round(36)));
        }
        bolted(m, s.with(M::HardwareZinc), axis(joint + z * (self.gap + 0.0065), z), 0.0110, self.gap * 2.0 + 0.0130);
        let shank = axis(joint - z * self.gap, z);
        without(m, shank, |t| t.r[0] < 0.0068 - NEAR, |m| pin(m, s.with(M::SteelPolished), shank, 0.0068, self.gap * 2.0, 0.0005, density::round(20)));
    }
}

/// Link forked at both ends. The long lower fork at the front straddles the halfshaft.
fn pushrod(m: &mut MeshBuffer, h: &CornerHardpoints, front: bool) {
    let s = Surf::new(M::AluminumForged, PartId::Pushrod);
    let (a, b) = (h.pushrod_outer, h.pushrod_inner);
    let d = (b - a).normalize();
    // Joint pins lie along the rocker axis; the lower one is squared to the rod.
    let z = (Vec3::Z - d * d.dot(Vec3::Z)).normalize();
    let gl = if front { 0.0265 } else { 0.0200 };
    // The front driveshaft passes through the lower fork.
    let low = if front { Fork { gap: gl, slot: 0.1650, length: 0.2050, square: 4.0 } } else { Fork { gap: gl, slot: 0.0460, length: 0.0900, square: 2.2 } };
    let high = Fork { gap: 0.0185, slot: 0.0600, length: 0.1050, square: 2.6 };
    let (lower, upper) = (low.outline(a, z, d), high.outline(b, Vec3::Z, -d));
    // Both joint pins and the rod lie in one plane, so the whole link is one flat forging.
    let e = z.cross(-d);
    let at = Mat4::from_cols(z.extend(0.0), (-d).extend(0.0), e.extend(0.0), b.extend(1.0));
    let flat = at.inverse();
    let [low_plus, low_minus, low_slot] = lower;
    let [plus, minus, slot] = upper;
    let outline: Vec<Vec2> = (plus.iter().chain(low_plus.iter().rev()).chain(low_slot.iter().rev()).chain(low_minus.iter()).chain(minus.iter().rev()).chain(slot.iter()))
        .map(|p| flat.transform_point3(*p).truncate())
        .collect();
    extrude(m, s, shift(at, 0.0, 0.0, -0.0110), &outline, &[], 0.0220, 0.0032);
    low.joint(m, s, a, z);
    high.joint(m, s, b, Vec3::Z);

    // Lug on the lower wishbone that receives the pushrod.
    let w = Surf::new(M::AluminumForged, PartId::LowerWishbone);
    bush(m, w, a, z, 0.0170, gl * 2.0 - 0.016, true);
    let foot = v(a.x + 0.026, h.lower_ball.y - 0.002, h.lower_ball.z.lerp(a.z, 0.6));
    sweep_scaled(m, w, &spline(&[foot, a.lerp(foot, 0.4), a - Vec3::Y * 0.006], 5), &block(0.030, 0.034), Vec3::X, |t| Vec2::splat(1.15 - 0.35 * t));
}

trait Lerp {
    fn lerp(self, o: f32, t: f32) -> f32;
}
impl Lerp for f32 {
    fn lerp(self, o: f32, t: f32) -> f32 {
        self + (o - self) * t
    }
}

/// Machined bellcrank: two cheek plates with lightening holes round three bearings.
fn rocker(m: &mut MeshBuffer, h: &CornerHardpoints, front: bool) {
    let s = Surf::new(M::AluminumForged, PartId::Rocker);
    let o = h.rocker_pivot;
    let f = Mat4::from_translation(o);
    let rel = |p: Vec3| (p - o).truncate();
    let (rod, damp) = (rel(h.pushrod_inner), rel(h.damper_outer));
    // The third corner carries the drop link of the anti-roll bar.
    let ball = ROLL_BAR[!front as usize].rocker;
    let lug = rel(ball);
    let outline = hull(&[(Vec2::ZERO, 0.0300), (rod, 0.0178), (damp, 0.0178), (lug, 0.0125)], 40);
    let c = (rod + damp) / 3.0;
    let to = |p: Vec2, k: f32| c + (p - c) * k;
    let pocket = rounded(&[to(Vec2::ZERO, 0.28), to(rod, 0.42), to(damp, 0.52)], 0.006, 4);
    let pocket = if area(&pocket) > 0.0 { pocket } else { pocket.into_iter().rev().collect() };
    let bores = |r: f32| [circle(Vec2::ZERO, r * 1.6, 32), circle(rod, r, 24), circle(damp, r, 24)];
    let mut holes: Vec<Vec<Vec2>> = bores(0.0095).to_vec();
    holes.push(pocket);
    // Sits between the prongs of the pushrod and damper forks.
    extrude(m, s, shift(f, 0.0, 0.0, -0.0065), &outline, &holes, 0.0130, 0.0030);
    let steel = s.with(M::SteelPolished);
    let n = density::round(36);
    let at = shift(f, 0.0, 0.0, -0.0230);
    ring(m, s, at, 0.0209, 0.0290, 0.0460, 0.0015, n);
    ring(m, steel, shift(at, 0.0, 0.0, 0.0008), 0.0139, 0.0215, 0.0444, 0.0006, n);
    ring(m, s.with(M::RubberSeal), shift(at, 0.0, 0.0, 0.0004), 0.0162, 0.0197, 0.0452, 0.0003, n);
    pin(m, steel, shift(at, 0.0, 0.0, 0.001), 0.0145, 0.0440, 0.0005, n);
    // Stud for the drop link, out past the cheek of the pedestal, with its nut on the far side.
    let side = (ball.z - o.z).signum();
    let (foot, reach) = (o + lug.extend(0.0), (ball.z - o.z).abs() - LINK_R * 1.9);
    let shank = [(v2(0.0, 0.0060), 0.0), (v2(0.0105, 0.0060), 0.0), (v2(0.0088, 0.0120), 0.003), (v2(0.0072, 0.0200), 0.003), (v2(0.0072, reach), 0.0008), (v2(0.0, reach), 0.0)];
    lathe(m, steel, axis(foot, Vec3::Z * side), &fillet(&shank, 3, false), density::round(24));
    hex_nut(m, s.with(M::HardwareZinc), axis(foot - Vec3::Z * side * 0.0065, Vec3::Z * -side), 0.0090);
    // Barrel-shaped eyes with the rubber of the bush standing out on both sides.
    let eye = fillet(&[(v2(0.0120, -0.0085), 0.0), (v2(0.0172, -0.0085), 0.002), (v2(0.0205, 0.0), 0.009), (v2(0.0172, 0.0085), 0.002), (v2(0.0120, 0.0085), 0.0)], 5, false);
    for p in [rod, damp] {
        let at = f * Mat4::from_translation(p.extend(0.0));
        lathe(m, s, at, &eye, n);
        ring(m, s.with(M::RubberSeal), shift(at, 0.0, 0.0, -0.0108), 0.0100, 0.0160, 0.0216, 0.0012, n);
        // The prongs of the fork stand half a millimetre before both ends of the bore.
        without(m, at, |t| t.r[1] < 0.0077 + NEAR, |m| ring(m, steel, shift(at, 0.0, 0.0, -0.0115), 0.0072, 0.0104, 0.0230, 0.0005, n));
    }
}

/// Housing radius of the drop link's balls.
const LINK_R: f32 = 0.0115;

/// Radius of the damper barrel.
const BARREL: f32 = 0.0285;

/// BWI magnetorheological damper lying across the car. Inboard eye, barrel and inner spring perch
/// on `DamperBody`, spring on `Spring`, rod, outer perch and fork on `DamperRod`. `seat` is where
/// the solver holds the inboard end of the spring.
fn damper(m: &mut MeshBuffer, h: &CornerHardpoints, seat: f32) {
    let (a, b) = (h.damper_inner, h.damper_outer);
    let len = a.distance(b);
    let d = (b - a) / len;
    let f = frame(a, d, Vec3::Y);
    let body = Surf::new(M::PlaqueSilver, PartId::DamperBody); // smooth turned grey, as on every car photographed
    let n = density::round(48);

    // Inboard eye with its cast head.
    let zf = axis(a - Vec3::Z * 0.0130, Vec3::Z);
    ring(m, body, zf, 0.0095, 0.0190, 0.0260, 0.0020, density::round(36));
    pin(m, body.with(M::SteelPolished), shift(zf, 0.0, 0.0, -0.0010), 0.0098, 0.0280, 0.0008, density::round(28));
    let neck: Vec<Vec3> = [0.010, 0.022, 0.034, 0.046].map(|t| a + d * t).to_vec();
    sweep_scaled(m, body.with(M::AluminumCast), &neck, &rect(0.030, 0.026, 0.006), Vec3::Y, |t| Vec2::new(1.0 + 0.36 * t, 1.0 + 0.50 * t));
    // Barrel, fine thread and the slimmer tube through the spring, in one closed skin with the bore
    // for the rod.
    let (r, end, thread) = (BARREL, seat + 0.0600, seat - 0.0560);
    let mut skin = fillet(&[(v2(0.0, 0.040), 0.0), (v2(r, 0.040), 0.0025), (v2(r, thread - 0.0010), 0.0006), (v2(r - 0.0009, thread - 0.0005), 0.0)], 3, false);
    skin.extend((0..10).flat_map(|i| [(0.10, r - 0.0009), (0.45, r - 0.0001), (0.70, r - 0.0001)].map(|(f, r)| v2(r, thread + (i as f32 + f) * 0.0020))));
    skin.extend(fillet(
        &[
            (v2(r - 0.0009, seat + 0.0125), 0.0), (v2(0.0232, seat + 0.0160), 0.001), (v2(0.0232, end - 0.005), 0.0020), (v2(0.0120, end), 0.001), (v2(0.0084, end), 0.0004), (v2(0.0084, seat + 0.0050), 0.0),
            (v2(0.0, seat + 0.0050), 0.0),
        ],
        3,
        false,
    ));
    lathe(m, body, f, &skin, n);
    // Thin hexagon lock nut against the cast perch.
    let nut = rounded(&polygon(6, 0.0760), 0.0070, 5);
    extrude(m, body.with(M::AluminumMachined), shift(f, 0.0, 0.0, seat - 0.0400), &nut, &[circle(Vec2::ZERO, r - 0.0012, 48)], 0.0112, 0.0014);
    let bowl = [
        (v2(r - 0.0012, seat - 0.0290), 0.0), (v2(0.0390, seat - 0.0290), 0.0030), (v2(0.0425, seat - 0.0200), 0.0050), (v2(0.0498, seat - 0.0150), 0.0045), (v2(0.0498, seat), 0.0016), (v2(0.0322, seat), 0.001),
        (v2(0.0312, seat + 0.0060), 0.001), (v2(r - 0.0012, seat + 0.0060), 0.0),
    ];
    lathe(m, body.with(M::AluminumCast), f, &fillet(&bowl, 4, false), n);
    let hole = f.transform_vector3(Vec3::new(-0.6, 0.8, 0.0)).normalize();
    pin(m, body.with(M::MatteBlackCavity), axis(a + d * (seat - 0.0060) + hole * 0.0480, hole), 0.0014, 0.0019, 0.0, density::round(12));

    let perch = len - SPRING_SEAT_ROD;
    coil_spring(m, Surf::new(M::GlossBlack, PartId::Spring), shift(f, 0.0, 0.0, seat), 0.0404, 0.0068, perch - seat, (perch - seat) / 0.0268);

    // Rod side.
    let rod = Surf::new(M::SteelPolished, PartId::DamperRod);
    lathe(m, rod, f, &[v2(0.0, seat + 0.0350), v2(0.0080, seat + 0.0350), v2(0.0080, perch + 0.004)], density::round(24));
    let alu = rod.with(M::AluminumCast);
    let cup = [
        (v2(0.0078, perch - 0.0060), 0.0), (v2(0.0200, perch - 0.0060), 0.002), (v2(0.0312, perch - 0.0050), 0.001), (v2(0.0322, perch), 0.0005), (v2(0.0490, perch), 0.0016), (v2(0.0490, perch + 0.0085), 0.0040), (v2(0.0270, perch + 0.0120), 0.005),
        (v2(0.0200, perch + 0.0180), 0.002), (v2(0.0, perch + 0.0180), 0.0),
    ];
    lathe(m, alu, f, &fillet(&cup, 4, false), n);
    // Dust sleeve that slides over the inner tube.
    let sleeve = perch - 0.0050 - (end - 0.0060);
    ring(m, rod.with(M::SatinBlackPlastic), shift(f, 0.0, 0.0, end - 0.0060), 0.0245, 0.0268, sleeve, 0.0008, n);
    ring(m, rod.with(M::TestWhite), shift(f, 0.0, 0.0, perch - 0.0130), 0.0262, 0.0290, 0.0080, 0.0012, n);
    // Fork over the rocker.
    for k in [-1.0f32, 1.0] {
        let z = Vec3::Z * 0.0175 * k;
        let path = [a + d * (perch + 0.012) + z * 0.86, a + d * (len - 0.028) + z, b + z - d * 0.008];
        sweep(m, alu, &path, &block(0.0090, 0.0240), Vec3::Y);
        ring(m, alu, axis(b + z - Vec3::Z * 0.0050, Vec3::Z), 0.0065, 0.0155, 0.0100, 0.0012, density::round(28));
    }
    bolted(m, rod.with(M::HardwareZinc), axis(b + Vec3::Z * 0.0225, Vec3::Z), 0.0110, 0.0450);
}

/// Black `BWI GROUP` print running round the barrel and two white part labels. The letters stand
/// with their heads outboard; the front pair faces forwards, the rear pair rearwards.
fn damper_print(m: &mut MeshBuffer, h: &CornerHardpoints, corner: usize) {
    let side = hardpoints::corner_side(corner);
    let part = PartId::DamperBody.nth(corner);
    let (a, b) = (hardpoints::mirror(h.damper_inner, side), hardpoints::mirror(h.damper_outer, side));
    let up = (b - a).normalize();
    let out = Vec3::Y * 0.80 + Vec3::Z * if corner < 2 { 0.60 } else { -0.60 };
    let out = (out - up * out.dot(up)).normalize();
    let along = up.cross(out);
    // x runs round the barrel from the middle of the print, y along the damper from its eye.
    let wrap = |p: Vec3| {
        let (sn, cs) = (p.x / BARREL).sin_cos();
        a + up * p.y + (along * sn + out * cs) * (BARREL + p.z)
    };
    let ink = Surf::new(M::BadgeBlackEnamel, part);
    let line = |x: f32, y: f32, z: f32| move |p: Vec3| p + Vec3::new(x, y, z);
    let row = 0.0850;
    let st = TextStyle { weight: 0.24, width: 1.10, slant: 0.20, tracking: 0.05, max_seg: 0.0020, ..TextStyle::block(0.0125, 0.0003) };
    let small = TextStyle { height: 0.0052, tracking: 0.10, ..st };
    let (w0, w1) = (text_width("BWI", &st), text_width("GROUP", &small));
    let start = -(w0 + 0.0030 + w1) * 0.5 + 0.0080;
    let at = line(start + w0 * 0.5, row, 0.0001);
    text_mapped(m, ink, "BWI", &st, |p| wrap(at(p)));
    let at = line(start + w0 + 0.0030 + w1 * 0.5, row - 0.0036, 0.0001);
    text_mapped(m, ink, "GROUP", &small, |p| wrap(at(p)));

    let patch = |m: &mut MeshBuffer, s: Surf, x: f32, y: f32, w: f32, l: f32, z: f32| {
        let nu = 2 + (w / 0.0025) as usize;
        grid(m, s, nu, 2, false, |i, j| {
            let p = v2(x + (i as f32 / (nu - 1) as f32 - 0.5) * w, y + (j as f32 - 0.5) * l);
            (wrap(p.extend(z)), p)
        });
    };
    for (x, y) in [(start - 0.0110, row + 0.0010), (start - 0.0020, row - 0.0260)] {
        patch(m, Surf::new(M::CaliperLogo, part), x, y, 0.0170, 0.0120, 0.0002);
        for i in 0..12 {
            patch(m, ink, x - 0.0062 + 0.00085 * i as f32, y + 0.0015, 0.0003 + 0.0002 * ((i * 7) % 3) as f32, 0.0060, 0.0004);
        }
        for k in 0..2 {
            patch(m, ink, x - 0.0015, y - 0.0030 - 0.0014 * k as f32, 0.0095 - 0.0030 * k as f32, 0.0006, 0.0004);
        }
    }
}

/// Flange and scalloped housing of a driveshaft's inner tripod joint, `end` long from its seat.
pub fn joint_housing(m: &mut MeshBuffer, s: Surf, f: Mat4, end: f32) {
    let tulip: Vec<Vec2> = (0..60)
        .map(|i| {
            let t = i as f32 / 60.0 * TAU;
            Vec2::from_angle(t) * (0.0410 + 0.0045 * (3.0 * t).cos())
        })
        .collect();
    pin(m, s, f, 0.0180, 0.0060, 0.0010, density::round(24));
    pin(m, s, shift(f, 0.0, 0.0, 0.0045), 0.0520, 0.0085, 0.0015, density::round(40));
    for i in 0..6 {
        let p = Vec2::from_angle((i as f32 + 0.5) / 6.0 * TAU) * 0.0465;
        socket_bolt(m, s.with(M::HardwareBlackOxide), f * Mat4::from_translation(p.extend(0.0130)), 0.0042);
    }
    extrude(m, s, shift(f, 0.0, 0.0, 0.0120), &tulip, &[], end - 0.0120, 0.0030);
}

/// Driveshaft from the inner tripod joint to `joint`, the centre of the outer one. Its outer boot
/// is a ball about that centre inside the bell on the hub, so it turns there without touching. The housings of the inner joints
/// belong to the final drives.
fn halfshaft(m: &mut MeshBuffer, h: &CornerHardpoints, joint: Vec3) {
    let s = Surf::new(M::SteelDark, PartId::Halfshaft);
    let a = h.halfshaft_inboard;
    let len = a.distance(joint);
    let f = frame(a, joint - a, Vec3::Y);
    let n = density::round(40);
    let rubber = s.with(M::HoseRubber);
    // The shaft leaves the housing and its boot at an angle.
    pin(m, s, shift(f, 0.0, 0.0, 0.0035), 0.0110, 0.1265, 0.0010, density::round(24));
    bellows(m, rubber, shift(f, 0.0, 0.0, 0.0535), 0.0300, 0.0170, 0.0755, 5, 0.0060);
    let shaft = [(v2(0.0165, 0.1230), 0.0), (v2(0.0165, 0.1350), 0.001), (v2(0.0140, 0.1450), 0.004), (v2(0.0140, len - 0.1000), 0.004), (v2(0.0165, len - 0.0900), 0.001), (v2(0.0165, len - 0.0700), 0.0)];
    lathe(m, s, f, &fillet(&shaft, 3, false), density::round(28));
    // Boot, from the clamp on the shaft over four folds to the ball.
    let ball = 0.0385;
    let folds = 4;
    let (z0, r0, z1, r1) = (len - 0.0820, 0.0175, len - ball * 0.80, ball * 0.60);
    let mut boot = vec![v2(0.0160, z0 - 0.0080), v2(r0, z0 - 0.0075)];
    boot.extend((0..=folds * 6).map(|i| {
        let t = i as f32 / (folds * 6) as f32;
        v2(r0 + (r1 - r0) * t + 0.0050 * (0.5 - 0.5 * (t * folds as f32 * TAU).cos()), z0 + (z1 - z0) * t)
    }));
    boot.extend((1..=14).map(|i| {
        let t = (143.13 - 143.13 * i as f32 / 14.0).to_radians();
        v2(ball * t.sin(), len + ball * t.cos())
    }));
    lathe(m, rubber, f, &boot, n);
    hose_clamp(m, s.with(M::HardwareZinc), shift(f, 0.0, 0.0, z0 - 0.0065), r0 + 0.0006, 0.0060);
}

/// Chassis side of one corner: wishbone clevises on two rails, the ribbed casting between them and
/// the rocker pedestal. The tub's frame bolts to the rail ends.
fn side_brackets(m: &mut MeshBuffer, h: &CornerHardpoints, front: bool) {
    let s = Surf::new(FRAME, PartId::SuspensionStatic);
    // Clevis plates that hold each wishbone bush from inboard.
    for p in h.lower_inboard.into_iter().chain(h.upper_inboard) {
        for k in [-1.0f32, 1.0] {
            let at = Mat4::from_translation(p + Vec3::Z * (0.0375 * k - 0.0050));
            let plate = hull(&[(Vec2::ZERO, 0.0200), (v2(-0.042, -0.018), 0.0120), (v2(-0.042, 0.018), 0.0120)], 24);
            extrude(m, s, at, &plate, &[], 0.0100, 0.0018);
        }
        bevel_box(m, s, Mat4::from_translation(p - Vec3::X * 0.0460), Vec3::new(0.014, 0.060, 0.088), 0.003);
        for dy in [0.020, -0.020] {
            hex_bolt(m, s.with(M::HardwareZinc), axis(p + v(-0.0391, dy, 0.0), Vec3::X), 0.0110, true);
        }
    }
    let rail = |m: &mut MeshBuffer, a: Vec3, b: Vec3, w: f32, t: f32| {
        let up = if (b - a).normalize().y.abs() > 0.8 { Vec3::X } else { Vec3::Y };
        sweep(m, s, &[a, b], &block(w, t), up);
    };
    let back = Vec3::X * -0.0660;
    let ext = |p: [Vec3; 2]| {
        let d = (p[0] - p[1]).normalize() * 0.050;
        [p[0] + back + d, p[1] + back - d]
    };
    let (lo, up) = (ext(h.lower_inboard), ext(h.upper_inboard));
    rail(m, lo[0], lo[1], 0.030, 0.0436);
    rail(m, up[0], up[1], 0.030, 0.040);
    side_casting(m, s, h, (lo[0] + lo[1]) * 0.5, (up[0] + up[1]) * 0.5, front);

    // Rocker pedestal: two cheeks from the upper rail, with the pivot bolt.
    let o = h.rocker_pivot;
    let foot = up[0].lerp(up[1], ((up[0].z - o.z) / (up[0].z - up[1].z)).clamp(0.0, 1.0));
    // At the rear it stands clear of the exhaust.
    let foot = v(foot.x + if front { 0.0 } else { 0.0140 }, foot.y.min(o.y - 0.045), o.z);
    for k in [-1.0f32, 1.0] {
        let at = Mat4::from_translation(v(o.x, o.y, o.z + 0.0300 * k - 0.0045));
        let rel = (foot - o).truncate();
        let cheek = hull(&[(Vec2::ZERO, 0.0230), (rel + v2(-0.004, -0.010), 0.0180), (rel + v2(0.022, -0.012), 0.0140)], 28);
        extrude(m, s, at, &cheek, &[circle(rel * 0.52, if front { 0.0095 } else { 0.0140 }, 20)], 0.0090, 0.0020);
    }
    let zinc = s.with(M::HardwareZinc);
    bolted(m, zinc, axis(o + Vec3::Z * 0.0345, Vec3::Z), 0.0140, 0.0690);
    bevel_box(m, s, Mat4::from_translation(foot + v(0.010, -0.014, 0.0)), Vec3::new(0.060, 0.022, 0.086), 0.003);
}

/// Cast web between the lower and the upper rail: openings for the driveshaft and the rack,
/// lightening pockets, collars and ribs.
fn side_casting(m: &mut MeshBuffer, s: Surf, h: &CornerHardpoints, lo: Vec3, up: Vec3, front: bool) {
    let rise = v(up.x - lo.x, up.y - lo.y, 0.0);
    let height = rise.length();
    let y = rise / height;
    let f = Mat4::from_cols(Vec3::Z.extend(0.0), y.extend(0.0), Vec3::Z.cross(y).extend(0.0), lo.extend(1.0));
    // Plate coordinates of a line that crosses the plate along X.
    let at = |py: f32, pz: f32| v2(pz - lo.z, (py - lo.y) / y.y);
    let way = h.halfshaft_inboard.lerp(h.hub, 0.20);
    let shaft = at(way.y, way.z);
    let t = 0.0110;
    let poly = |p: &[(f32, f32)], r: f32| rounded(&p.iter().map(|&(x, y)| v2(x, y)).collect::<Vec<_>>(), r, 4);
    let (outline, mut holes, collars, ribs) = if front {
        let rack = at(h.tie_inboard.y, h.tie_inboard.z);
        (
            poly(&[(-0.196, 0.0), (0.203, 0.0), (0.206, 0.100), (0.200, 0.146), (0.156, 0.180), (0.154, height), (-0.166, height), (-0.186, 0.190)], 0.018),
            vec![
                poly(&[(-0.166, 0.036), (-0.078, 0.036), (-0.078, 0.086), (-0.104, 0.206), (-0.156, 0.206)], 0.014),
                poly(&[(-0.070, 0.200), (0.084, 0.200), (0.074, 0.240), (-0.076, 0.240)], 0.010),
                poly(&[(0.090, 0.110), (0.150, 0.110), (0.136, 0.152), (0.104, 0.170)], 0.010),
            ],
            vec![(shaft, 0.0620, 0.0085, 0.036), (rack, 0.0380, 0.0070, 0.032)],
            vec![[(-0.180, 0.020), (-0.054, 0.090)], [(-0.150, 0.250), (-0.044, 0.158)], [(0.142, 0.246), (0.062, 0.166)], [(0.090, 0.022), (0.054, 0.062)]],
        )
    } else {
        (
            {
                // Low saddle under the driveshaft: above it the engine and the exhaust need the room.
                let top = shaft.y - 0.002;
                let r = 0.0630;
                let mut o = poly(&[(-0.160, 0.044), (-0.196, 0.030), (-0.196, 0.0), (0.226, 0.0), (0.226, 0.050), (0.206, top), (shaft.x + r + 0.010, top)], 0.012);
                o.extend((0..=24).map(|i| shaft + Vec2::from_angle(-PI * i as f32 / 24.0) * r));
                o.extend(poly(&[(shaft.x - r - 0.010, top), (-0.110, top)], 0.0));
                o
            },
            vec![poly(&[(-0.058, 0.030), (0.014, 0.030), (0.014, 0.090), (-0.034, 0.090)], 0.010)],
            vec![],
            vec![[(0.180, 0.018), (0.182, 0.085)], [(-0.120, 0.020), (-0.080, 0.085)], [(-0.076, 0.015), (0.160, 0.015)]],
        )
    };
    holes.extend(collars.iter().map(|&(c, r, ..)| circle(c, r + 0.0010, 48)));
    extrude(m, s, shift(f, 0.0, 0.0, -t * 0.5), &outline, &holes, t, 0.0020);
    // Rim flange round the web and a collar round every opening.
    let inner = offset(&outline, -0.0070);
    extrude(m, s, shift(f, 0.0, 0.0, -0.0150), &offset(&outline, -0.0004), &[inner], 0.0300, 0.0016);
    for (c, r, wall, depth) in collars {
        ring(m, s, shift(f, c.x, c.y, -depth * 0.5), r, r + wall, depth, 0.0020, 48);
    }
    if !front {
        // Posts bow outwards round the engine.
        for z in [lo.z + 0.175, lo.z - 0.176] {
            let post = [v(lo.x, lo.y + 0.010, z), v(lo.x + 0.066, lo.y + 0.075, z), v(up.x + 0.004, up.y - 0.090, z), v(up.x + 0.002, up.y - 0.008, z)];
            sweep_scaled(m, s, &spline(&post, 6), &i_beam(0.034, 0.026, 0.009), Vec3::X, |t| Vec2::splat(1.12 - 0.40 * t * (1.0 - t)));
        }
    }
    for [a, b] in ribs {
        let p = |(x, y): (f32, f32)| f.transform_point3(Vec3::new(x, y, 0.0));
        sweep(m, s, &[p(a), p(b)], &rect(0.0070, 0.0250, 0.0016), f.transform_vector3(Vec3::Z));
    }
}

/// Bar and drop link of one side. The bar turns as one with its arm; both halves meet on the centre line, where a round bar
/// hides that one is turned against the other.
fn anti_roll_bar(m: &mut MeshBuffer, h: &CornerHardpoints, front: bool) {
    let r = ROLL_BAR[!front as usize];
    let arb = Surf::new(M::GlossBlack, PartId::AntiRollBar);
    let steel = Surf::new(M::SteelDark, PartId::DropLink);
    // The arm ends in a flat eye beside the ball of the link.
    let flat = r.arm.x - LINK_R * 2.1;
    let dz = (r.axis.z - r.arm.z).signum();
    let neck = v(flat, r.arm.y, r.arm.z + 0.0160 * dz);
    tube(m, arb, &bend(&[r.axis, r.axis.with_x(flat), neck], 0.0400, 8), 0.0110, density::round(24));
    let eye = Mat4::from_cols(Vec3::Y.extend(0.0), Vec3::Z.extend(0.0), Vec3::X.extend(0.0), v(flat - 0.0045, r.arm.y, r.arm.z).extend(1.0));
    let outline = hull(&[(Vec2::ZERO, 0.0130), (v2((r.axis.y - r.arm.y) * 0.25, 0.0240 * dz), 0.0112)], 28);
    extrude(m, arb, eye, &outline, &[], 0.0090, 0.0015);
    hex_nut(m, arb.with(M::HardwareZinc), axis(v(flat - 0.0045, r.arm.y, r.arm.z), -Vec3::X), 0.0090);

    let d = (r.arm - r.rocker).normalize();
    tube(m, steel, &[r.rocker + d * LINK_R * 0.9, r.arm - d * LINK_R * 0.9], 0.0052, density::round(18));
    let lug = Vec3::Z * (h.rocker_pivot.z - r.rocker.z).signum();
    ball_joint(m, steel, Surf::new(M::SteelPolished, PartId::Rocker), r.rocker, lug, LINK_R);
    ball_joint(m, steel, Surf::new(M::SteelPolished, PartId::AntiRollBar), r.arm, -Vec3::X, LINK_R);
}

/// Rubber bushes of the anti-roll bar in their clamps on the chassis.
fn anti_roll_clamps(m: &mut MeshBuffer, h: &CornerHardpoints, front: bool) {
    let s = Surf::new(M::AluminumCast, PartId::SuspensionStatic);
    let Vec3 { y, z, .. } = ROLL_BAR[!front as usize].axis;
    for side in [1.0f32, -1.0] {
        let c = v((h.rocker_pivot.x - 0.119) * side, y, z);
        ring(m, s.with(M::HoseRubber), axis(c - Vec3::X * 0.017, Vec3::X), 0.0118, 0.0190, 0.0340, 0.002, density::round(28));
        // Saddle over the rubber, flanges bolted down.
        let arc = |r: f32, i: i32| Vec2::from_angle(PI * i as f32 / 16.0) * r;
        let mut saddle: Vec<Vec2> = (0..=16).map(|i| arc(0.0225, i)).collect();
        saddle.extend((0..=16).rev().map(|i| arc(0.0186, i)));
        let cf = Mat4::from_translation(c - Vec3::X * 0.013) * Mat4::from_cols(-Vec3::Z.extend(0.0), Vec3::Y.extend(0.0), Vec3::X.extend(0.0), glam::Vec4::W);
        extrude(m, s, cf, &saddle, &[], 0.0260, 0.0008);
        // Block with the lower half of the seat.
        let mut block = vec![v2(-0.0400, -0.0010), v2(-0.0400, -0.0270), v2(0.0400, -0.0270), v2(0.0400, -0.0010)];
        block.extend((0..=16).map(|i| v2(0.0, -0.0010) + arc(0.0186, -i)));
        extrude(m, s, shift(cf, 0.0, 0.0, -0.0020), &block, &[], 0.0300, 0.0008);
        for k in [-1.0f32, 1.0] {
            bevel_box(m, s, Mat4::from_translation(c + v(0.0, 0.0012, 0.0300 * k)), Vec3::new(0.026, 0.0050, 0.0200), 0.001);
            hex_bolt(m, s.with(M::HardwareZinc), axis(c + v(0.0, 0.0036, 0.0315 * k), Vec3::Y), 0.0100, true);
        }
        if front {
            // The clamp sits on a shelf of the side casting.
            bevel_box(m, s.with(FRAME), Mat4::from_translation(c + v(0.0190 * side, -0.0200, -0.0100)), Vec3::new(0.0420, 0.0110, 0.0500), 0.002);
        } else {
            // Behind the frame: carried on an arm from the end of the upper rail.
            let root = h.upper_inboard[1] + v(-0.0660, 0.0, -0.0300);
            let tip = c + v(0.0, -0.0220, 0.0200);
            let path = spline(&[v(root.x * side, root.y, root.z), v(root.x.lerp(tip.x.abs(), 0.5) * side, root.y - 0.010, (root.z + tip.z) * 0.5), tip], 5);
            sweep_scaled(m, s.with(FRAME), &path, &i_beam(0.034, 0.030, 0.011), Vec3::Y, |t| Vec2::splat(1.15 - 0.2 * t));
        }
    }
}

/// Parts on the centre line: damper bracket, cross members, rack or rear-steer actuators, the
/// front differential. Buried faces go, but not of the long tubes and the differential: `svj-lint` measures at those.
fn centre(m: &mut MeshBuffer, h: &CornerHardpoints, front: bool) {
    let s = Surf::new(FRAME, PartId::SuspensionStatic);
    let zinc = s.with(M::HardwareZinc);
    let d = h.damper_inner;
    let drop = if front { 0.120 } else { 0.085 };
    // Folded bracket: two plates with both damper bolts, as in the engine bay photos.
    let plate = rounded(&[v2(-0.030, -drop), v2(0.030, -drop), v2(0.078, -0.036), v2(0.078, 0.026), v2(-0.078, 0.026), v2(-0.078, -0.036)], 0.010, 4);
    for k in [-1.0f32, 1.0] {
        let at = Mat4::from_translation(v(0.0, d.y, d.z + 0.0190 * k - 0.0025));
        extrude(m, s, at, &plate, &[], 0.0050, 0.0010);
        for sx in [-1.0f32, 1.0] {
            let p = v(d.x * sx, d.y, d.z + 0.0215 * k);
            let seat = axis(p, Vec3::Z * k);
            without(m, seat, |t| t.r[1] < 0.0075 + NEAR || t.z[1] < NEAR, |m| washer(m, zinc, seat, 0.0070, 0.0150, 0.0020));
            hex_bolt(m, zinc, axis(p + Vec3::Z * 0.0020 * k, Vec3::Z * k), 0.0190, false);
        }
    }
    bevel_box(m, s, Mat4::from_translation(v(0.0, d.y + 0.0250, d.z)), Vec3::new(0.150, 0.0050, 0.0420), 0.0012);

    anti_roll_clamps(m, h, front);
    let back = 0.066;
    let (l0, u0) = (h.lower_inboard, h.upper_inboard);
    let cross = |m: &mut MeshBuffer, p: Vec3, w: f32, t: f32| {
        sweep(m, s, &[v(-p.x, p.y, p.z), p], &block(w, t), Vec3::Y);
    };
    if front {
        // Damper bridge between the rocker pedestals.
        let y = d.y - drop + 0.004;
        cross(m, v(u0[0].x - back, y - 0.034, d.z), 0.050, 0.026);
        bevel_box(m, s, Mat4::from_translation(v(0.0, y - 0.012, d.z)), Vec3::new(0.090, 0.030, 0.060), 0.003);
        cross(m, v(l0[0].x - back, l0[0].y - 0.004, l0[0].z + 0.0285), 0.040, 0.034);
        cross(m, v(l0[1].x - back, l0[1].y - 0.004, l0[1].z - 0.0285), 0.040, 0.034);
        steering_rack(m, h);
        drop_buried(m);
        steering_lines(m);
        front_differential(m);
    } else {
        // Behind the belt drive, under the springs and over the exhaust: a tube from pedestal to
        // pedestal that carries the damper bracket on a neck.
        let (y, z) = (0.6550, d.z - 0.0500);
        let o = h.rocker_pivot;
        let half = [v(0.0, y, z), v(o.x - 0.1000, y, z), v(o.x - 0.0270, o.y - 0.0100, o.z - 0.0380)];
        sweep(m, s, &[v(0.0, d.y - drop + 0.0100, d.z - 0.0140), v(0.0, y, z)], &block(0.070, 0.018), Vec3::X);
        cross(m, v(l0[1].x - back, l0[1].y - 0.004, l0[1].z - 0.0335), 0.042, 0.034);
        for sx in [-1.0f32, 1.0] {
            let a = v(h.tie_inboard.x * sx, h.tie_inboard.y, h.tie_inboard.z);
            rear_steer_actuator(m, s.with(M::AluminumCast), a, sx);
            // Struts from the lower cross member to the damper bridge, inboard of the actuators.
            let (p, q) = (v(0.084 * sx, l0[1].y, l0[1].z - 0.031), v(0.084 * sx, y - 0.0040, z));
            sweep(m, s, &[p, q], &block(0.032, 0.026), Vec3::X);
        }
        drop_buried(m);
        for sx in [-1.0f32, 1.0] {
            tube(m, s, &bend(&half.map(|p| v(p.x * sx, p.y, p.z)), 0.0400, 5), 0.0140, density::round(20));
        }
    }
}

/// Radius of the rubber dome on the tie rod's inner ball, and of the bore it slides in.
const TIE_DOME: f32 = 0.0222;
const TIE_BORE: f32 = 0.0232;

/// Track rod (front) or toe link of the rear-steer actuator. The gaiter starts as a dome about the
/// ball, so it neither lifts out of the housing nor cuts into it when the rod tilts.
fn tie_rod(m: &mut MeshBuffer, h: &CornerHardpoints) {
    let s = Surf::new(M::SteelDark, PartId::TieRod);
    let (a, b) = (h.tie_inboard, h.tie_outboard);
    let d = (b - a).normalize();
    let len = a.distance(b);
    let f = axis(a, d);
    let n = density::round(24);
    let rod = [(v2(0.0, 0.006), 0.0), (v2(0.0078, 0.006), 0.0), (v2(0.0078, len * 0.60), 0.0005), (v2(0.0066, len * 0.605), 0.0005), (v2(0.0066, len - 0.020), 0.0)];
    lathe(m, s, f, &fillet(&rod, 2, false), n);
    thread(m, s.with(M::HardwareZinc), shift(f, 0.0, 0.0, len * 0.62), 0.0074, len * 0.12, 0.0024);
    extrude(m, s.with(M::HardwareZinc), shift(f, 0.0, 0.0, len * 0.73), &polygon(6, 0.0190), &[], 0.0090, 0.0010);
    let alu = s.with(M::AluminumForged);
    // Ends in the wall of the socket: the ball sits in a hollow.
    let neck: Vec<Vec3> = [0.78, 0.88, 1.0 - 0.0140 / len].map(|t| a + d * len * t + Vec3::Y * 0.0020 * t).to_vec();
    sweep_scaled(m, alu, &neck, &circle(Vec2::ZERO, 0.0105, n), Vec3::Y, |t| Vec2::splat(1.05 + 0.05 * t));
    ball_joint(m, alu, Surf::new(M::SteelPolished, PartId::Upright), b, -Vec3::Y, 0.0175);

    let folds = 5;
    let mut boot: Vec<Vec2> = (0..=9).map(|i| Vec2::from_angle((-35.0 + 65.0 * i as f32 / 9.0).to_radians()) * TIE_DOME).collect();
    let (from, to) = (boot[9], v2(0.0088, 0.0860));
    boot.extend((1..=folds * 6).map(|i| {
        let t = i as f32 / (folds * 6) as f32;
        let p = from.lerp(to, t);
        // No fold is wider than the dome: with the rack to one side they enter the bore too.
        p + v2((TIE_DOME - p.x).min(0.0050) * (0.5 - 0.5 * (t * folds as f32 * TAU).cos()), 0.0)
    }));
    boot.extend([v2(0.0088, 0.0940), v2(0.0076, 0.0945)]);
    lathe(m, s.with(M::HoseRubber), f, &boot, density::round(32));
    hose_clamp(m, s.with(M::HardwareZinc), shift(f, 0.0, 0.0, 0.0870), 0.0094, 0.0060);
}

/// Electric rear-steer actuator inboard of the toe link, with a bore for the link's gaiter.
fn rear_steer_actuator(m: &mut MeshBuffer, s: Surf, a: Vec3, side: f32) {
    let out = Vec3::X * side;
    let f = frame(a - out * 0.200, out, Vec3::Y);
    let n = density::round(40);
    let body = [
        (v2(0.0, 0.0), 0.0), (v2(0.0300, 0.0), 0.003), (v2(0.0300, 0.020), 0.001), (v2(0.0360, 0.022), 0.001), (v2(0.0360, 0.034), 0.001), (v2(0.0320, 0.036), 0.001), (v2(0.0320, 0.110), 0.002),
        (v2(0.0270, 0.122), 0.004), (v2(0.0262, 0.196), 0.0), (v2(0.0272, 0.198), 0.0005), (v2(0.0272, 0.204), 0.001), (v2(TIE_BORE, 0.204), 0.0008), (v2(TIE_BORE, 0.150), 0.0), (v2(0.0, 0.150), 0.0),
    ];
    lathe(m, s, f, &fillet(&body, 3, false), n);
    // Motor on top, geared to the spindle.
    pin(m, s.with(M::SatinBlackPlastic), frame(a - out * 0.1640 + Vec3::Y * 0.0520, out, Vec3::Y), 0.0240, 0.090, 0.003, n);
    bevel_box(m, s, Mat4::from_translation(a - out * 0.150 + Vec3::Y * 0.026), Vec3::new(0.034, 0.044, 0.044), 0.004);
    bevel_box(m, s, Mat4::from_translation(a - out * 0.140 - Vec3::Y * 0.040), Vec3::new(0.050, 0.030, 0.034), 0.003);
    pin(m, s.with(M::SteelPolished), frame(a - out * 0.060, out, Vec3::Y), 0.0105, 0.030, 0.001, density::round(24));
    for i in 0..6 {
        let p = Vec2::from_angle(i as f32 / 6.0 * TAU) * 0.0330;
        socket_bolt(m, s.with(M::HardwareBlackOxide), f * Mat4::from_translation(p.extend(0.0340)), 0.0030);
    }
}

/// From the foot of the pinion tower on the rack to its mouth, and to the lower steering joint.
pub const PINION_TOWER: f32 = 0.0460;
pub const PINION_JOINT: f32 = 0.0992;

/// Rack bar and gaiter sleeves on `SteeringRack` (they slide); housing with the assist cylinder on the right, pinion tower
/// with the valve and the pipes between them on the chassis. After photographs of the hydraulic rack 471422061E.
fn steering_rack(m: &mut MeshBuffer, h: &CornerHardpoints) {
    let t = h.tie_inboard;
    let bar = Surf::new(M::SteelPolished, PartId::SteeringRack);
    let across = |x: f32| frame(v(x, t.y, t.z), Vec3::X, Vec3::Y);
    let core = t.x - 0.0220;
    pin(m, bar, across(-core), 0.0125, core * 2.0, 0.001, density::round(28));
    let n = density::round(36);
    // The rack travels 75 mm to each side: the sleeve is long enough to stay in the housing.
    let folds = 14;
    for side in [1.0f32, -1.0] {
        let f = frame(v(t.x * side, t.y, t.z), Vec3::X * side, Vec3::Y);
        let (z0, z1) = (-0.1040, 0.0020);
        let mut p = vec![v2(0.0120, z0 + 0.0040), v2(0.0120, z0), v2(0.0244, z0)];
        p.extend((0..=folds * 4).map(|i| {
            let t = i as f32 / (folds * 4) as f32;
            v2(0.0246 + 0.0015 * (0.5 - 0.5 * (t * folds as f32 * TAU).cos()), z0 + 0.0010 + (z1 - z0 - 0.0010) * t)
        }));
        p.extend([v2(TIE_BORE, z1), v2(TIE_BORE, z0 + 0.0040), v2(0.0120, z0 + 0.0040)]);
        lathe(m, bar.with(M::HoseRubber), f, &p, density::round(32));
    }
    let s = Surf::new(M::AluminumCast, PartId::SuspensionStatic);
    let (w, bore) = (t.x - 0.0150, 0.0272);
    let housing = [
        (v2(bore, -w), 0.0008), (v2(bore, -0.1540), 0.0), (v2(0.0130, -0.1540), 0.0), (v2(0.0130, 0.1540), 0.0), (v2(bore, 0.1540), 0.0), (v2(bore, w), 0.0008),
    ];
    // The bore is drawn from the outboard end inwards, the skin the other way round.
    let bored: Vec<Vec2> = fillet(&housing, 2, false).into_iter().rev().collect();
    let skin = [
        (v2(bore, -w), 0.0), (v2(0.0335, -w), 0.0012), (v2(0.0335, -w + 0.012), 0.001), (v2(CYLINDER, -w + 0.014), 0.001), (v2(CYLINDER, -0.0440), 0.004), (v2(0.0215, -0.0240), 0.006), (v2(0.0215, 0.0700), 0.004),
        (v2(CYLINDER, 0.0820), 0.004), (v2(CYLINDER, w - 0.014), 0.001), (v2(0.0335, w - 0.012), 0.001), (v2(0.0335, w), 0.0012), (v2(bore, w), 0.0),
    ];
    let mut closed = fillet(&skin, 3, false);
    closed.extend(bored.into_iter().skip(1));
    lathe(m, s, across(0.0), &closed, n);
    // Pinion tower towards the column on the driver's side, open for the pinion shaft (`steering`).
    let tower = [
        (v2(0.0, 0.0), 0.0), (v2(0.0260, 0.0), 0.002), (v2(0.0260, 0.0340), 0.002), (v2(0.0205, 0.0370), 0.001), (v2(0.0205, PINION_TOWER), 0.001), (v2(0.0105, PINION_TOWER), 0.001), (v2(0.0105, 0.0320), 0.0), (v2(0.0, 0.0320), 0.0),
    ];
    let up = hardpoints::PINION_AXIS.normalize();
    let foot = hardpoints::STEERING_JOINTS[1] - up * PINION_JOINT;
    lathe(m, s, axis(foot, up), &fillet(&tower, 3, false), n);

    // Valve beside the pinion: its chamber stands inboard of the tower, shut by a cap with two screws.
    let inboard = (-Vec3::X + up * up.x).normalize();
    let rear = inboard.cross(up);
    let at = |i: f32, r: f32, u: f32| foot + inboard * i + rear * r + up * u;
    let block = |o: Vec3| Mat4::from_cols(inboard.extend(0.0), rear.extend(0.0), inboard.cross(rear).extend(0.0), o.extend(1.0));
    let lean = (up + inboard * 0.22 + rear * 0.10).normalize();
    let chamber = [(v2(0.0, 0.0), 0.0), (v2(0.0150, 0.0), 0.003), (v2(0.0150, 0.0450), 0.0), (v2(0.0, 0.0450), 0.0)];
    let foot_of_chamber = at(0.0310, 0.0040, 0.0040);
    lathe(m, s, axis(foot_of_chamber, lean), &fillet(&chamber, 3, false), density::round(28));
    let lid = frame(foot_of_chamber + lean * 0.0444, lean, rear);
    let bright = s.with(M::AluminumMachined);
    pin(m, bright, lid, 0.0160, 0.0030, 0.0006, density::round(28));
    pin(m, bright, shift(lid, 0.0, 0.0, 0.0026), 0.0112, 0.0028, 0.0010, density::round(24));
    for k in [-1.0f32, 1.0] {
        let ear = shift(lid, 0.0168 * k, 0.0, -0.0080);
        pin(m, s, ear, 0.0052, 0.0118, 0.0, density::round(16));
        socket_bolt(m, s.with(M::HardwareZinc), shift(ear, 0.0, 0.0, 0.0118), 0.0036);
    }
    bevel_box(m, s, block(at(0.0220, 0.0030, 0.0190)), Vec3::new(0.0340, 0.0310, 0.0300), 0.0040);
    // Plug of the solenoid that makes the assistance depend on the speed.
    bevel_box(m, s.with(M::SatinBlackPlastic), block(at(0.0330, -0.0150, 0.0300)), Vec3::new(0.0150, 0.0160, 0.0130), 0.0015);

    // Cylinder: a connection at each end of its bore, and a pipe from either to the valve.
    bevel_box(m, bright, block(at(0.0240, 0.0190, 0.0120)), Vec3::new(0.0320, 0.0060, 0.0150), 0.0010);
    let out = v(0.0, 0.94, -0.34).normalize();
    for (i, (x, over)) in [(-0.0620f32, -0.1050f32), (-0.2600, -0.1720)].into_iter().enumerate() {
        let k = i as f32;
        let root = v(x, t.y, t.z) + out * (CYLINDER - 0.0030);
        pin(m, s, axis(root, out), 0.0092, 0.0130, 0.0015, density::round(20));
        pin(m, bright, axis(root + out * 0.0126, out), 0.0062, 0.0076, 0.0, 6);
        let top = root + out * 0.0300;
        let (y, z) = (t.y - 0.0110 - 0.0095 * k, t.z - CYLINDER - 0.0075);
        let end = at(0.0150 + 0.0160 * k, 0.0190, 0.0120);
        let path = [
            root + out * 0.0140, top, v(over, top.y, top.z - 0.0060), v(over, t.y + 0.0060, z - 0.0030), v(over, y, z), v(0.0480, y, z),
            v(end.x - 0.0120, end.y - 0.0160 + 0.0050 * k, z - 0.0020), end + rear * 0.0120, end,
        ];
        tube(m, bright, &bend(&path, 0.0085, 3), 0.0031, 7);
    }
    for x in [-0.0850f32, 0.0250] {
        bevel_box(m, s.with(M::SatinBlackPlastic), Mat4::from_translation(v(x, t.y - 0.0155, t.z - CYLINDER - 0.0060)), Vec3::new(0.0110, 0.0210, 0.0130), 0.0015);
    }
    // Cast ribs along the slender part.
    for a in [0.55f32, 1.57, 2.6, 5.4] {
        let r = Vec2::from_angle(a) * 0.0220;
        bevel_box(m, s, Mat4::from_translation(v(0.0230, t.y + r.y, t.z + r.x)) * Mat4::from_rotation_x(-a), Vec3::new(0.0980, 0.0040, 0.0060), 0.0010);
    }
    // Lugs on the front cross member, bolted from above behind the housing.
    for sx in [-1.0f32, 1.0] {
        let c = v(0.2050 * sx, t.y, t.z);
        bevel_box(m, s, Mat4::from_translation(c + v(0.0, -0.0355, -0.0180)), Vec3::new(0.0300, 0.0140, 0.0560), 0.0030);
        bevel_box(m, s.with(FRAME), Mat4::from_translation(c + v(0.0, -0.0535, -0.0080)), Vec3::new(0.0320, 0.0260, 0.0760), 0.0030);
        hex_bolt(m, s.with(M::HardwareZinc), axis(c + v(0.0, -0.0285, -0.0350), Vec3::Y), 0.0110, true);
    }
}

/// Outer radius of the rack's assist cylinder.
const CYLINDER: f32 = 0.0312;

/// Middle between the feed and the return line of the steering, from the valve through the tunnel. No photograph shows them:
/// this is the way with the most room, found by a search through the car.
const LINES: [Vec3; 10] = [
    v(0.0830, 0.2880, 1.4760), v(0.0880, 0.3150, 1.4450), v(0.1120, 0.3520, 1.4050), v(0.1300, 0.3750, 1.3450), v(0.1300, 0.3600, 1.2000),
    v(0.1250, 0.2550, 1.0800), v(0.0810, 0.1950, 0.9600), v(0.0810, 0.1900, 0.2500), v(0.1230, 0.1600, 0.0200), v(0.1230, 0.1600, -0.6200),
];
/// Straight piece behind the tunnel where the lines pass from the body to the engine, which rocks by up to 7 mm here: the
/// hoses of the body end inside a loose boot on those of the engine.
const JOINT: [Vec3; 2] = [v(0.1600, 0.2040, -0.6550), v(0.2900, 0.3350, -0.7350)];
/// Share of that piece at which the body's hoses end and the engine's begin, and the two ends of the boot.
const ENDS: [f32; 2] = [0.58, 0.68];
const BOOT: [f32; 2] = [0.42, 0.74];
/// Direction from one line to the other in the joint.
const JOINT_SIDE: Vec3 = v(0.0, 0.5, 0.85);
pub const LINE_R: f32 = 0.0055;

/// Two lines side by side along the middle line `path`, which starts in the joint.
fn twin(path: &[Vec3]) -> [Vec<Vec3>; 2] {
    let n = path.len();
    let mut side = JOINT_SIDE;
    let mut lines = [Vec::with_capacity(n), Vec::with_capacity(n)];
    for i in 0..n {
        let along = (path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)]).normalize();
        side = (side - along * side.dot(along)).normalize();
        lines[0].push(path[i] + side * 0.0076);
        lines[1].push(path[i] - side * 0.0076);
    }
    lines
}

/// Crimped end of a pressure hose, from `p` along `d`.
pub fn ferrule(m: &mut MeshBuffer, s: Surf, p: Vec3, d: Vec3) {
    pin(m, s.with(M::HardwareZinc), axis(p, d), LINE_R + 0.0016, 0.0200, 0.0, 10);
}

/// The body's half of the lines: hoses at both ends, pipes on clips in the tunnel.
fn steering_lines(m: &mut MeshBuffer) {
    let s = Surf::new(M::HoseRubber, PartId::SuspensionStatic);
    let mut way = vec![JOINT[0].lerp(JOINT[1], ENDS[0]), JOINT[0]];
    way.extend(LINES.iter().rev());
    let lines = twin(&bend(&way, 0.0700, 4));
    for line in &lines {
        let after = |z: f32| line.iter().position(|c| c.z > z).unwrap();
        let (i, j, end) = (after(-0.6000), after(0.9000), line.len() - 1);
        let along = |k: usize| (line[(k + 1).min(end)] - line[k - 1]).normalize();
        tube(m, s, &line[..=i], LINE_R, 8);
        // Coated steel: bare metal as thin as this shows the hall's lamps as a glowing line.
        tube(m, s.with(M::SatinBlackPlastic), &line[i..=j], LINE_R - 0.0008, 8);
        tube(m, s, &line[j..], LINE_R, 8);
        for k in [i, j] {
            ferrule(m, s, line[k] - along(k) * 0.0100, along(k));
        }
        ferrule(m, s, line[end] - along(end) * 0.0160, along(end));
        pin(m, s.with(M::AluminumMachined), axis(line[end], along(end)), LINE_R * 0.8, 0.0160, 0.0, 8);
    }
    // Clips: beside the gearbox on the wall of the tunnel, ahead of it on the floor.
    let clip = s.with(M::SatinBlackPlastic);
    for (z, foot) in [(0.7800f32, -Vec3::Y), (0.3600, -Vec3::Y), (-0.0700, Vec3::X), (-0.3000, Vec3::X), (-0.5300, Vec3::X)] {
        let [p, q] = [0, 1].map(|i: usize| {
            let l = &lines[i];
            let k = l.windows(2).position(|w| w[0].z <= z && w[1].z > z).unwrap();
            l[k].lerp(l[k + 1], (z - l[k].z) / (l[k + 1].z - l[k].z))
        });
        let (c, d) = ((p + q) * 0.5, (p - q).with_z(0.0).normalize());
        // A foot ends just above the floor, which stands at 0.1254.
        let reach = if foot.x > 0.0 { 0.0300 } else { c.y - 0.1280 };
        let across = Mat4::from_cols(d.extend(0.0), Vec3::Z.cross(d).extend(0.0), Vec3::Z.extend(0.0), c.extend(1.0));
        bevel_box(m, clip, across, Vec3::new(0.0310, 0.0150, 0.0140), 0.0020);
        bevel_box(m, clip, Mat4::from_translation(c + foot * reach * 0.5), foot.abs() * reach + (Vec3::ONE - foot.abs()) * 0.0090, 0.0010);
    }
}

/// The engine's half of the lines as far as they run side by side, through `on`: a boot over the ends of the body's hoses,
/// then the hoses. Returns both middle lines, for the way to the pump and the reservoir.
pub fn steering_lines_engine(m: &mut MeshBuffer, s: Surf, on: &[Vec3]) -> [Vec<Vec3>; 2] {
    let [from, to] = BOOT.map(|t| JOINT[0].lerp(JOINT[1], t));
    let (len, folds) = (from.distance(to), 5);
    let rows = folds * 2;
    let mut boot = vec![v2(0.0212, len - 0.0040), v2(0.0212, 0.0), v2(0.0236, 0.0)];
    boot.extend((0..=rows).map(|i| {
        let t = i as f32 / rows as f32;
        v2(0.0236 + 0.0016 * (1.0 - (t * folds as f32 * TAU).cos()), 0.0040 + (len - 0.0080) * t)
    }));
    boot.extend([v2(0.0220, len), v2(0.0, len), v2(0.0, len - 0.0040), v2(0.0212, len - 0.0040)]);
    lathe(m, s, axis(from, to - from), &boot, 16);
    let mut way = vec![JOINT[0].lerp(JOINT[1], ENDS[1]), JOINT[1]];
    way.extend(on);
    twin(&bend(&way, 0.0450, 4))
}

/// Front half of the front axle drive (parts diagram 521 01): cast case of the differential with its outputs. The coupling is
/// bolted on behind (`cutaway::driveline`).
fn front_differential(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PartId::DrivelineStatic);
    let c = hardpoints::FRONT_DIFF;
    let n = density::round(56);
    let x = |d: f32| frame(c + Vec3::X * d, Vec3::X, Vec3::Y);
    let case = [
        (v2(0.0, -0.0960), 0.0), (v2(0.0480, -0.0960), 0.003), (v2(0.0500, -0.0800), 0.003), (v2(0.0700, -0.0660), 0.008), (v2(0.0860, -0.0400), 0.010), (v2(0.0860, 0.0230), 0.002), (v2(0.0930, 0.0250), 0.001),
        (v2(0.0930, 0.0350), 0.001), (v2(0.0860, 0.0370), 0.001), (v2(0.0800, 0.0560), 0.010), (v2(0.0500, 0.0800), 0.006), (v2(0.0480, 0.0960), 0.003), (v2(0.0, 0.0960), 0.0),
    ];
    lathe(m, s, x(0.0), &fillet(&case, 4, false), n);
    for i in 0..12 {
        let p = Vec2::from_angle(i as f32 / 12.0 * TAU) * 0.0890;
        hex_bolt(m, s.with(M::HardwareZinc), x(0.0350) * Mat4::from_translation(p.extend(0.0)), 0.0068, false);
        // Radial stiffening ribs on the case.
        let a = (i as f32 + 0.5) / 12.0 * TAU;
        let e = Vec3::new(0.0, a.sin(), a.cos());
        let rib = [c + e * 0.052 - Vec3::X * 0.082, c + e * 0.0800 - Vec3::X * 0.0560, c + e * 0.0885 - Vec3::X * 0.0200];
        sweep(m, s, &rib, &rect(0.0050, 0.0100, 0.0012), e);
    }
    // Neck towards the tunnel, open for the clutch basket, and the flange the coupling is bolted to.
    let f = frame(c - Vec3::Z * 0.060, -Vec3::Z, Vec3::Y);
    let end = c.z - 0.060 - CASE_JOINT - 0.0002;
    let neck = [(v2(0.0700, 0.0), 0.0), (v2(0.0680, 0.0400), 0.010), (v2(0.0700, end - 0.0200), 0.004), (v2(0.0760, end - 0.0140), 0.002), (v2(0.0760, end), 0.0008), (v2(0.0590, end), 0.0)];
    lathe(m, s, f, &fillet(&neck, 4, false), n);
    // Square cover on top and the mounting eye low on the left.
    let lid = c + v(0.0, 0.0710, -0.1000);
    bevel_box(m, s, Mat4::from_translation(lid - Vec3::Y * 0.0030), Vec3::new(0.0760, 0.0140, 0.0560), 0.0030);
    bevel_box(m, s, Mat4::from_translation(lid + Vec3::Y * 0.0064), Vec3::new(0.0820, 0.0056, 0.0620), 0.0020);
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        hex_bolt(m, s.with(M::HardwareZinc), axis(lid + v(0.0345 * x, 0.0090, 0.0245 * z), Vec3::Y), 0.0060, true);
    }
    let eye = c + v(0.0480, -0.0720, -0.1220);
    bush(m, s, eye, Vec3::X, 0.0190, 0.0340, false);
    sweep(m, s, &[eye + v(0.0, 0.0120, 0.0040), c + v(0.0520, -0.0580, -0.0980)], &block(0.0260, 0.0300), Vec3::X);
    // Its outputs: neck, flange and housing of the driveshaft's inner joint turn with their wheel.
    for (i, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let out = Surf::new(M::SteelDark, PartId::FrontAxleFlange.nth(i));
        let joint = v(hardpoints::FRONT.halfshaft_inboard.x * side, c.y, c.z);
        let length = joint.x.abs() - 0.0964;
        let neck = [(v2(0.0, 0.0), 0.0), (v2(0.0260, 0.0), 0.001), (v2(0.0240, 0.0080), 0.002), (v2(0.0240, length - 0.0100), 0.006), (v2(0.0500, length - 0.0006), 0.001), (v2(0.0500, length + 0.0046), 0.0), (v2(0.0, length + 0.0046), 0.0)];
        lathe(m, out.with(M::SteelPolished), frame(joint - Vec3::X * side * length, Vec3::X * side, Vec3::Y), &fillet(&neck, 3, false), density::round(40));
        joint_housing(m, out, frame(joint, Vec3::X * side, Vec3::Y), 0.0470);
    }
    // Mounting ears with bonded bushes, drain and fill plugs, breather.
    for sx in [-1.0f32, 1.0] {
        let e = c + v(0.075 * sx, 0.088, 0.040);
        bush(m, s, e, Vec3::X, 0.0190, 0.034, false);
        sweep(m, s, &[e - v(0.0, 0.012, 0.004), c + v(0.050 * sx, 0.050, 0.020)], &block(0.030, 0.026), Vec3::X);
    }
    for (p, d) in [(v(-0.030, -0.082, 0.010), -Vec3::Y), (v(-0.020, 0.0, 0.083), Vec3::Z)] {
        hex_bolt(m, s.with(M::SteelPolished), axis(c + p, d), 0.0170, true);
    }
    // Its hose ends in a grommet under the damper bridge, a hair's breadth short of the frame.
    let bridge = v(-0.0620, hardpoints::FRONT.damper_inner.y - 0.1630, c.z);
    let hose = [c + v(0.0, 0.080, -0.010), c + v(0.0, 0.106, -0.011), c + v(-0.018, 0.130, -0.010), bridge + v(-0.003, -0.026, -0.001), bridge - Vec3::Y * 0.0100, bridge - Vec3::Y * 0.0004];
    tube(m, s.with(M::HoseRubber), &spline(&hose, 8), 0.0040, density::round(12));
    ring(m, Surf::new(M::HoseRubber, PartId::SuspensionStatic), axis(bridge - Vec3::Y * 0.0034, Vec3::Y), 0.0043, 0.0085, 0.0040, 0.0008, density::round(20));
    hose_clamp(m, s.with(M::HardwareZinc), axis(c + v(0.0, 0.0960, -0.0107), Vec3::Y), 0.0042, 0.0050);
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3Swizzles;
    use std::collections::HashMap;
    use svj_core::dims::WHEEL_HUBS;

    fn built() -> MeshBuffer {
        let mut m = MeshBuffer::default();
        build(&mut m);
        m
    }

    fn bounds(m: &MeshBuffer, part: PartId) -> (Vec3, Vec3) {
        m.vertices.iter().filter(|v| v.part() == part).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(v.pos()), hi.max(v.pos())))
    }

    #[test]
    fn every_moving_part_reaches_its_hardpoints() {
        let m = built();
        for i in 0..4 {
            let h = hardpoints::corner(i);
            let joints: [(PartId, Vec<Vec3>); 8] = [
                (PartId::LowerWishbone, vec![h.lower_ball, h.lower_inboard[0], h.lower_inboard[1], h.pushrod_outer]),
                (PartId::UpperWishbone, vec![h.upper_ball, h.upper_inboard[0], h.upper_inboard[1]]),
                (PartId::Pushrod, vec![h.pushrod_outer, h.pushrod_inner]),
                (PartId::Rocker, vec![h.rocker_pivot, h.pushrod_inner, h.damper_outer]),
                (PartId::DamperBody, vec![h.damper_inner]),
                (PartId::DamperRod, vec![h.damper_outer]),
                (PartId::TieRod, vec![h.tie_inboard, h.tie_outboard]),
                (PartId::Halfshaft, vec![h.halfshaft_inboard, linkage::outer_joint(i)]),
            ];
            for (part, points) in joints {
                let (lo, hi) = bounds(&m, part.nth(i));
                for p in points {
                    assert!(p.cmpge(lo - 0.004).all() && p.cmple(hi + 0.004).all(), "{part:?} corner {i} misses {p}");
                }
            }
            let (lo, hi) = bounds(&m, PartId::Upright.nth(i));
            let hub = Vec3::from_array(WHEEL_HUBS[i]);
            assert!(hub.y > lo.y && hub.y < hi.y && hub.z > lo.z && hub.z < hi.z);
        }
    }

    /// Edges of `a` that pass through triangles of `b`, as the first few crossing points.
    fn crossings(a: &[[Vec3; 3]], b: &[[Vec3; 3]]) -> Vec<Vec3> {
        const CELL: f32 = 0.010;
        let key = |p: Vec3| (p / CELL).floor().as_ivec3();
        let mut cells: HashMap<glam::IVec3, Vec<usize>> = HashMap::new();
        for (i, t) in b.iter().enumerate() {
            let (lo, hi) = (key(t[0].min(t[1]).min(t[2])), key(t[0].max(t[1]).max(t[2])));
            for x in lo.x..=hi.x {
                for y in lo.y..=hi.y {
                    for z in lo.z..=hi.z {
                        cells.entry(glam::IVec3::new(x, y, z)).or_default().push(i);
                    }
                }
            }
        }
        let mut found = Vec::new();
        for t in a {
            for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let steps = (p.distance(q) / (CELL * 0.5)).ceil().max(1.0) as usize;
                let mut last = None;
                for k in 0..=steps {
                    let c = key(p.lerp(q, k as f32 / steps as f32));
                    if last == Some(c) {
                        continue;
                    }
                    last = Some(c);
                    for &i in cells.get(&c).into_iter().flatten() {
                        let [u, v, w] = b[i];
                        let (e1, e2, d) = (v - u, w - u, q - p);
                        let h = d.cross(e2);
                        let det = e1.dot(h);
                        if det.abs() < 1e-14 {
                            continue;
                        }
                        let r = p - u;
                        let (g, bu) = (r.cross(e1), r.dot(h) / det);
                        let (bv, at) = (d.dot(g) / det, e2.dot(g) / det);
                        if bu >= 0.0 && bv >= 0.0 && bu + bv <= 1.0 && (0.0..=1.0).contains(&at) {
                            found.push(p + d * at);
                        }
                    }
                }
            }
        }
        found
    }

    #[test]
    fn parts_that_move_apart_do_not_touch() {
        let mut m = built();
        crate::brakes::build(&mut m);
        crate::wheels::build(&mut m);
        let tris = |part: PartId| -> Vec<[Vec3; 3]> {
            m.indices.chunks_exact(3).map(|t| [0, 1, 2].map(|k| &m.vertices[t[k] as usize])).filter(|t| t[0].part() == part).map(|t| t.map(|v| v.pos())).collect()
        };
        let mut bad = Vec::new();
        for i in [0, 2] {
            let hub = Vec3::from_array(WHEEL_HUBS[i]);
            let part = |p: PartId| tris(p.nth(i));
            let links = [PartId::LowerWishbone, PartId::UpperWishbone, PartId::Pushrod, PartId::TieRod, PartId::Halfshaft];
            let mut pairs = vec![(PartId::Rocker, PartId::UpperWishbone), (PartId::Upright, PartId::Pushrod), (PartId::Rocker, PartId::Spring)];
            for a in 0..links.len() {
                pairs.extend((0..a).map(|b| (links[a], links[b])));
            }
            for (a, b) in pairs {
                // The pushrod is bolted to the lower wishbone.
                if (a, b) == (PartId::Pushrod, PartId::LowerWishbone) {
                    continue;
                }
                let hits = crossings(&part(a), &part(b));
                if let Some(p) = hits.first() {
                    bad.push(format!("corner {i}: {a:?} x {b:?}: {} crossings, first at hub + {}", hits.len(), *p - hub));
                }
            }
            for a in [PartId::Upright, PartId::LowerWishbone, PartId::UpperWishbone, PartId::TieRod] {
                let still = part(a);
                for turn in 0..3 {
                    let q = glam::Quat::from_rotation_x(turn as f32 / 3.0 * TAU / 7.0);
                    // Tyre and floor contact are the business of `wheels::tyre`.
                    let spin: Vec<_> = part(PartId::WheelSpin).into_iter().map(|t| t.map(|p| hub + q * (p - hub))).filter(|t| (t[0] - hub).yz().length() < 0.245).collect();
                    let near: Vec<_> = still.iter().copied().filter(|t| (t[0] - hub).yz().length() < 0.245).collect();
                    let hits = crossings(&near, &spin);
                    if let Some(p) = hits.first() {
                        bad.push(format!("corner {i}: {a:?} x spinning, turn {turn}: {} crossings, first at hub + {}", hits.len(), *p - hub));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn sides_mirror_each_other() {
        let m = built();
        for part in [PartId::LowerWishbone, PartId::Rocker, PartId::Pushrod, PartId::Upright] {
            for axle in [0, 2] {
                let ((a, b), (c, d)) = (bounds(&m, part.nth(axle)), bounds(&m, part.nth(axle + 1)));
                assert!((a.x + d.x).abs() < 1e-4 && (b.x + c.x).abs() < 1e-4 && (a.y - c.y).abs() < 1e-4 && (a.z - c.z).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn nothing_hangs_below_the_floor_clearance() {
        assert!(built().aabb().0.y > 0.10);
    }
}
