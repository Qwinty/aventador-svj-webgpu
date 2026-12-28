//! Carbon-ceramic rotors and Brembo monobloc calipers. Owner: worker-wheel-brake-susp.
//!
//! Brakes are handed: the right side is a true mirror image (caliper position, vane sweep).
//! Lettering is the exception and is placed through the unmirrored wheel frame.
use crate::buried::{drop_buried, without, NEAR};
use crate::hardware::*;
use crate::wheels::{tyre, wheel_frame, Spec};
use crate::MeshBuffer;
use core::f32::consts::{FRAC_PI_2, PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::{dims::*, hardpoints, MaterialId as M, PartId};

/// One axle's brake in the wheel frame (+Z outboard).
pub struct Brake {
    pub rotor_r: f32,
    /// Mid plane of the rotor.
    pub rotor_z: f32,
    /// Face of the hat that the wheel clamps.
    mount_z: f32,
    /// Caliper centre, angle from the local +X axis (rearwards on both sides).
    pub caliper_angle: f32,
    /// Half length of the caliper body.
    half: f32,
    /// Piston radii of one caliper half, from where the disc enters to where it leaves: the pads wear evenly only if they grow.
    pistons: &'static [f32],
}

/// Front calipers trail the axle, rear calipers lead it.
pub const FRONT: Brake = Brake {
    rotor_r: FRONT_ROTOR_DIAMETER * 0.5,
    rotor_z: hardpoints::ROTOR_PLANE[0],
    mount_z: 0.0415,
    caliper_angle: -0.08,
    half: 0.158,
    pistons: &[0.0200, 0.0225, 0.0245],
};
pub const REAR: Brake = Brake {
    rotor_r: REAR_ROTOR_DIAMETER * 0.5,
    rotor_z: hardpoints::ROTOR_PLANE[1],
    mount_z: 0.0572,
    caliper_angle: PI - 0.36,
    half: 0.120,
    pistons: &[0.0205, 0.0225],
};

const HALF_T: f32 = ROTOR_THICKNESS * 0.5;
const BOLTS: usize = 10;
const BOLT_R: f32 = 0.1115;
/// Length of the script on every caliper.
const SCRIPT_LENGTH: f32 = 0.106;

impl Brake {
    pub fn of(corner: usize) -> &'static Brake {
        if corner < 2 { &FRONT } else { &REAR }
    }
    /// Seat of the hose on the inboard half, in the handed wheel frame. The hose leaves it inboard.
    pub fn inlet(&self) -> Vec3 {
        (Vec2::from_angle(self.caliper_angle) * (self.rotor_r - 0.0100)).extend(self.rotor_z - HALF_T - 0.0150 - 0.0270 - 0.0060)
    }
    /// Middle of the upper lug that carries the caliper (`suspension::upright`), same frame.
    pub fn upper_lug(&self) -> Vec3 {
        let turn = if self.caliper_angle.cos() > 0.0 { 0.40 } else { -0.40 };
        (Vec2::from_angle(self.caliper_angle + turn) * (self.rotor_r - 0.0400)).extend(self.rotor_z - 0.0680)
    }
}

/// Wheel frame for handed parts: +X rearwards, +Y up, +Z outboard on both sides, so the right-hand
/// one is mirrored.
pub fn handed_frame(corner: usize) -> Mat4 {
    let left = wheel_frame(corner & !1);
    if hardpoints::corner_side(corner) > 0.0 { left } else { Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)) * left }
}

pub fn build(m: &mut MeshBuffer) {
    for axle in 0..2 {
        let b = Brake::of(axle * 2);
        let mut disc = MeshBuffer::default();
        rotor(&mut disc, b, PartId::WheelSpin);
        let mut fixed = MeshBuffer::default();
        caliper(&mut fixed, b, PartId::Upright);
        if axle == 1 {
            parking_caliper(&mut fixed, b, PartId::Upright);
            parking_carrier(&mut fixed, b, PartId::Upright);
        }
        drop_buried(&mut fixed);
        for corner in [axle * 2, axle * 2 + 1] {
            let at = handed_frame(corner);
            disc.set_part(PartId::WheelSpin.nth(corner));
            m.append(&disc, at);
            fixed.set_part(PartId::Upright.nth(corner));
            m.append(&fixed, at);
            caliper_text(m, b, corner);
            tyre::contact_bulge(m, Spec::of(corner), PartId::Upright.nth(corner), wheel_frame(corner));
        }
    }
}

/// Cross-drilled ventilated disc with a bolted hat.
fn rotor(m: &mut MeshBuffer, b: &Brake, part: PartId) {
    let ccb = Surf::new(M::CarbonCeramicRotor, part);
    let (r0, r1) = (0.104, b.rotor_r);
    let z = b.rotor_z;
    let edge = 0.0012;
    // The friction faces are cut into cells; every other cell carries a hole through the disc.
    let (sectors, rings) = (48usize, 5usize);
    let (lo, hi) = (0.1235, r1 - 0.0065);
    let radii: Vec<f32> = (0..=rings).map(|j| lo + (hi - lo) * j as f32 / rings as f32).collect();
    let side = density::ROTOR_CELL_SIDE;
    let segs = side * 4;
    let step = TAU / sectors as f32;
    // Rows of holes sweep backwards.
    let polar = |i: f32, r: f32| Vec2::from_angle(i * step - (r - lo) * 2.6) * r;
    let vert = |m: &mut MeshBuffer, p: Vec2, dz: f32, n: Vec3| {
        let t = p.perp().normalize_or(Vec2::X).extend(0.0);
        m.vertex(p.extend(z + dz), n, t, p, ccb.mat, part)
    };
    let quad = |m: &mut MeshBuffer, q: [u32; 4], top: bool| if top { m.quad(q[0], q[1], q[2], q[3]) } else { m.quad(q[0], q[3], q[2], q[1]) };
    for i in 0..sectors {
        for j in 0..rings {
            let (a, ra, rb) = (i as f32, radii[j], radii[j + 1]);
            let part_of = |k: usize| k as f32 / side as f32;
            if (i + j) % 2 == 1 {
                for top in [true, false] {
                    let (dz, n) = if top { (HALF_T, Vec3::Z) } else { (-HALF_T, -Vec3::Z) };
                    let row = |m: &mut MeshBuffer, r: f32| (0..=side).map(|k| vert(m, polar(a + part_of(k), r), dz, n)).collect::<Vec<_>>();
                    let (q0, q1) = (row(m, ra), row(m, rb));
                    for k in 0..side {
                        quad(m, [q0[k], q1[k], q1[k + 1], q0[k + 1]], top);
                    }
                }
                continue;
            }
            let border: Vec<Vec2> = (0..segs)
                .map(|k| {
                    let t = part_of(k % side);
                    match k / side {
                        0 => polar(a, ra).lerp(polar(a, rb), t),
                        1 => polar(a + t, rb),
                        2 => polar(a + 1.0, rb).lerp(polar(a + 1.0, ra), t),
                        _ => polar(a + 1.0 - t, ra),
                    }
                })
                .collect();
            let nudge = 0.10 * ((i * 7 + j * 3) % 5) as f32 - 0.20;
            let c = polar(a + 0.5 + nudge * 0.5, (ra + rb) * 0.5);
            let hole = 0.0027;
            let start = (border[0] - c).to_angle();
            let spoke = |k: usize| Vec2::from_angle(start + k as f32 * TAU / segs as f32);
            for top in [true, false] {
                let (s, n) = if top { (1.0, Vec3::Z) } else { (-1.0, -Vec3::Z) };
                let base = m.vertices.len() as u32;
                for (k, q) in border.iter().enumerate() {
                    vert(m, *q, s * HALF_T, n);
                    vert(m, c + spoke(k) * (hole + 0.0006), s * HALF_T, n);
                }
                for k in 0..segs as u32 {
                    let l = (k + 1) % segs as u32;
                    quad(m, [base + k * 2, base + l * 2, base + l * 2 + 1, base + k * 2 + 1], top);
                }
            }
            // Countersink and bore, one tube from face to face.
            let w = [(hole + 0.0006, HALF_T), (hole, HALF_T - 0.0006), (hole, -HALF_T + 0.0006), (hole + 0.0006, -HALF_T)];
            grid(m, ccb, segs, 4, true, |k, j| {
                let p = c + spoke(k % segs) * w[j].0;
                (p.extend(z + w[j].1), v2(k as f32 * TAU * hole / segs as f32, w[j].1))
            });
        }
    }
    // Inner band, outer edge, and the vent slot between the two friction plates.
    let slot = 0.0075;
    for s in [1.0f32, -1.0] {
        let at = Mat4::from_translation(Vec3::Z * z) * if s > 0.0 { Mat4::IDENTITY } else { Mat4::from_rotation_x(PI) };
        let outer = [
            (v2(r1 - 0.026, slot), 0.0), (v2(r1 - 0.0004, slot), 0.0004), (v2(r1, slot + 0.0005), 0.0), (v2(r1, HALF_T - edge), 0.0), (v2(r1 - edge, HALF_T), 0.0), (v2(hi, HALF_T), 0.0),
        ];
        // Same division as the cells' outer row, so no gap opens between them.
        lathe(m, ccb, Mat4::from_rotation_z(-(hi - lo) * 2.6) * at, &fillet(&outer, 1, false), density::ROTOR_RIM);
        let inner = [(v2(lo, HALF_T), 0.0), (v2(lo - 0.0012, HALF_T - 0.0005), 0.0), (v2(r0, HALF_T - 0.0005), 0.0006), (v2(r0, 0.0), 0.0)];
        lathe(m, ccb, at, &fillet(&inner, 1, false), density::ROTOR_RIM);
    }
    lathe(m, ccb, Mat4::from_translation(Vec3::Z * z), &[v2(r1 - 0.026, -slot), v2(r1 - 0.026, slot)], 72);
    let vanes = 66;
    for i in 0..vanes {
        let a = i as f32 / vanes as f32 * TAU;
        let line: Vec<Vec3> = [0.0270, 0.0135, 0.0012]
            .map(|d| {
                let r = r1 - d;
                (Vec2::from_angle(a - (r - r1) * 7.0) * r).extend(z)
            })
            .to_vec();
        let h = slot + 0.0006;
        let v = [v2(-0.0016, -h), v2(0.0016, -h), v2(0.0016, h), v2(-0.0016, h)];
        sweep(m, ccb, &line, &v, Vec3::Z);
    }

    // Hat: bell from the wheel mount down to a scalloped flange on the outer friction plate.
    let hat = Surf::new(M::RotorHatAnodized, part);
    let zf = z + HALF_T - 0.0005;
    let flange = 0.0062;
    let bell = [
        (v2(0.0955, zf + flange - 0.001), 0.0), (v2(0.0925, zf + flange + 0.003), 0.004), (v2(0.0860, b.mount_z), 0.004), (v2(0.0380, b.mount_z), 0.001),
        (v2(0.0370, b.mount_z - 0.012), 0.0),
    ];
    // The hub stands in its bore.
    without(m, Mat4::IDENTITY, |t| t.r[1] < 0.0390 + NEAR, |m| lathe(m, hat, Mat4::IDENTITY, &fillet(&bell, 4, false), 80));
    let lobes: Vec<Vec2> = (0..BOLTS * 24)
        .map(|k| {
            let a = k as f32 / (BOLTS * 24) as f32 * TAU;
            let w = (a * BOLTS as f32).cos() * 0.5 + 0.5;
            Vec2::from_angle(a) * (0.1105 + 0.0130 * w * (2.0 - w))
        })
        .collect();
    extrude(m, hat, Mat4::from_translation(Vec3::Z * zf), &lobes, &[circle(Vec2::ZERO, 0.0900, 60)], flange, 0.0009);
    // Back of the hat closes the view through the bore from inboard.
    lathe(m, hat, Mat4::IDENTITY, &[v2(0.036, b.mount_z - 0.008), v2(0.082, b.mount_z - 0.008), v2(0.0885, zf + 0.0015), v2(0.0920, zf + 0.0025)], 60);
    for i in 0..BOLTS {
        let c = Vec2::from_angle(i as f32 / BOLTS as f32 * TAU) * BOLT_R;
        let seat = Mat4::from_translation(c.extend(zf + flange));
        // The bolt's head covers the bore, the flange the underside.
        without(m, seat, |t| t.r[1] < 0.0035 + NEAR || t.z[1] < NEAR, |m| ring(m, hat.with(M::TitaniumRaw), seat, 0.0030, 0.0104, 0.0016, 0.0005, 28));
        socket_bolt(m, hat.with(M::HardwareBlackOxide), shift(seat, 0.0, 0.0, 0.0014), 0.0046);
        let back = Mat4::from_translation(c.extend(z - HALF_T + 0.0005)) * Mat4::from_rotation_x(PI);
        hex_bolt(m, hat.with(M::HardwareBlackOxide), back, 0.0090, false);
    }
    for i in 0..5 {
        let c = Vec2::from_angle((i as f32 + 0.5) / 5.0 * TAU) * 0.062;
        // Its foot stands in the hat.
        let at = Mat4::from_translation(c.extend(b.mount_z - 0.001));
        without(m, at, |t| t.z[1] < 0.0010 + NEAR, |m| pin(m, hat.with(M::SteelDark), at, 0.0070, 0.0125, 0.001, 20));
    }
}

/// Caliper plane frame: x tangential (clockwise), y radially outwards, z outboard, origin at the
/// wheel centre.
fn caliper_frame(angle: f32) -> Mat4 {
    Mat4::from_rotation_z(angle - FRAC_PI_2)
}

/// Mirror-symmetric outline from its right half, listed from the top centre clockwise to the
/// bottom centre as (point, corner radius).
fn symmetric(half: &[(Vec2, f32)], segs: usize) -> Vec<Vec2> {
    let mut c: Vec<(Vec2, f32)> = half.iter().rev().copied().collect();
    c.extend(half.iter().filter(|p| p.0.x > 1e-6).map(|&(p, r)| (v2(-p.x, p.y), r)));
    fillet(&c, segs, true)
}

fn caliper(m: &mut MeshBuffer, b: &Brake, part: PartId) {
    let paint = Surf::new(M::CaliperPaint, part);
    let at = caliper_frame(b.caliper_angle);
    let (l, r) = (b.half, b.rotor_r);
    let z = b.rotor_z;
    let chord = |x: f32| (r * r - x * x).sqrt();
    let clear = 0.0045;
    let (pad0, pad1) = (HALF_T + hardpoints::PAD_AIR, HALF_T + 0.0150);
    let body = 0.0270;

    // Side cheeks: arched outside, scalloped round the pistons inside.
    let mut edge: Vec<(Vec2, f32)> = (0..=8)
        .map(|i| {
            // Outer edge: concentric with the disc, dropping towards the ends.
            let t = i as f32 / 8.0;
            let x = l * 0.90 * t;
            let q = v2(x, chord(x));
            (q + q.normalize() * (0.0235 - 0.0060 * t.powi(3)), 0.0)
        })
        .collect();
    // Past the body each end runs out in a wing.
    edge.extend([
        (v2(l, chord(l) + 0.003), 0.005), (v2(l, chord(l) - 0.012), 0.005), (v2(l * 0.90, chord(l * 0.90) - 0.018), 0.012), (v2(l * 0.80, chord(l * 0.80) - 0.043), 0.012),
        (v2(l * 0.55, r - 0.0690), 0.02), (v2(0.0, r - 0.0670), 0.0),
    ]);
    let cheek = symmetric(&edge, 5);
    for side in [1.0f32, -1.0] {
        let half = Mat4::from_translation(Vec3::Z * z) * at * if side > 0.0 { Mat4::IDENTITY } else { Mat4::from_rotation_y(PI) };
        extrude(m, paint, shift(half, 0.0, 0.0, pad1), &cheek, &[], body, 0.0035);
        // Piston housings stand out behind the logo plate.
        let n = b.pistons.len() as f32;
        for (i, &pr) in b.pistons.iter().enumerate() {
            // The disc comes in at +x on both axles while the car rolls forwards: the smallest piston stands there.
            let x = (1.0 - (i as f32 + 0.5) / n * 2.0) * l * 0.84 * side;
            let y = chord(x) - 0.0330;
            pin(m, paint, shift(half, x, y, pad1 + 0.004), pr + 0.0065, body + 0.0050, 0.0045, 32);
        }
        // Raised spine that carries the script.
        if side > 0.0 {
            // Flat band along the arc of the disc.
            let arc = |x: f32, d: f32| v2(l * x, chord(l * x) + d);
            let plate = symmetric(
                &[
                    (v2(0.0, r + 0.0060), 0.0), (arc(0.20, 0.0060), 0.0), (arc(0.40, 0.0056), 0.0), (arc(0.58, 0.0048), 0.0), (arc(0.76, 0.0030), 0.010), (arc(0.74, -0.0380), 0.012), (arc(0.50, -0.0410), 0.06),
                    (v2(0.0, r - 0.0435), 0.060),
                ],
                4,
            );
            extrude(m, paint, shift(half, 0.0, 0.0, pad1 + body - 0.004), &plate, &[], 0.0140, 0.0022);
        } else {
            // Inboard half: ribs instead of a plate, and the two radial mounting bosses.
            for x in [-0.30, 0.0, 0.30] {
                bevel_box(m, paint, shift(half, l * x, r - 0.022, pad1 + body + 0.002), Vec3::new(0.007, 0.070, 0.012), 0.002);
            }
        }
        // Pads with their steel backing plates.
        let pad_l = l * 0.74;
        let pad = symmetric(
            &[(v2(0.0, r - 0.0045), 0.0), (v2(pad_l * 0.6, chord(pad_l * 0.6) - 0.0045), 0.0), (v2(pad_l, chord(pad_l) - 0.0050), 0.004), (v2(pad_l * 0.94, chord(pad_l) - 0.045), 0.006), (v2(0.0, r - 0.0590), 0.0)],
            2,
        );
        let pads = PartId::BrakePads.nth((part.0 - PartId::Upright.0) as usize);
        extrude(m, Surf::new(M::BrakePad, pads), shift(half, 0.0, 0.0, pad0), &pad, &[], 0.0100, 0.0008);
        let plate: Vec<Vec2> = offset(&pad, 0.0016);
        extrude(m, Surf::new(M::SteelDark, pads), shift(half, 0.0, 0.0, pad0 + 0.0100), &plate, &[], 0.0046, 0.0004);
        // Anti-squeal springs and bolt heads at both ends of each cheek.
        for sx in [-1.0f32, 1.0] {
            let seat = shift(half, l * 0.83 * sx, chord(l * 0.83) + 0.004, pad1 + body - 0.0005);
            without(m, seat, |t| t.r[1] < 0.0050 + NEAR, |m| ring(m, paint, seat, 0.0040, 0.0095, 0.0030, 0.0010, 24));
            socket_bolt(m, paint.with(M::HardwareBlackOxide), shift(seat, 0.0, 0.0, 0.0010), 0.0058);
        }
    }

    // Bridges over the disc: both ends and a centre rib, with the pad window between them.
    let hz = pad1 + 0.006;
    for (x0, x1, top) in [(-l * 0.985, -l * 0.60, 0.0150), (-0.0085, 0.0085, 0.0170), (l * 0.60, l * 0.985, 0.0150)] {
        let k = 6;
        let arc = |x: f32, up: f32| {
            let q = v2(x, chord(x));
            q + q.normalize() * up
        };
        let mut o: Vec<Vec2> = (0..=k).map(|i| arc(x0 + (x1 - x0) * i as f32 / k as f32, clear)).collect();
        o.extend((0..=k).rev().map(|i| arc(x0 + (x1 - x0) * i as f32 / k as f32, top)));
        extrude(m, paint, shift(Mat4::from_translation(Vec3::Z * z) * at, 0.0, 0.0, -hz), &o, &[], hz * 2.0, 0.0016);
    }
    // Pad retaining pins across the window and the spring clip they hold.
    let f = Mat4::from_translation(Vec3::Z * z) * at;
    let steel = paint.with(M::HardwareZinc);
    for x in [-l * 0.38, l * 0.38] {
        let y = chord(x) + 0.0085;
        pin(m, steel, shift(f, x, y, -hz - 0.010), 0.0033, hz * 2.0 + 0.020, 0.0006, 16);
    }
    let clip: Vec<Vec3> = (0..=8)
        .map(|i| {
            let x = l * 0.46 * (i as f32 / 4.0 - 1.0);
            f.transform_point3(Vec3::new(x, chord(x) + 0.0135 + 0.0015 * (i as f32 * PI * 0.5).cos(), 0.0))
        })
        .collect();
    sweep(m, steel, &clip, &rect(0.022, 0.0009, 0.0), f.transform_vector3(Vec3::Y));

    // Bleed nipples on top of both halves, crossover pipe round the lower end.
    let up = if b.caliper_angle.cos() > 0.0 { -1.0 } else { 1.0 };
    for zz in [pad1 + body * 0.5, -pad1 - body * 0.5] {
        let x = l * 0.80 * -up * -1.0;
        let seat = axis(f.transform_point3(Vec3::new(x, chord(x) + 0.0165, zz)), f.transform_vector3(Vec3::new(0.5 * x.signum(), 1.0, 0.0)));
        hex_bolt(m, steel, seat, 0.0088, false);
        // The nipple as far as its cap.
        lathe(m, steel, seat, &[v2(0.0030, 0.005), v2(0.0030, 0.011)], 14);
        lathe(m, paint.with(M::RubberSeal), seat, &fillet(&[(v2(0.0028, 0.010), 0.0), (v2(0.0046, 0.010), 0.0006), (v2(0.0046, 0.018), 0.0015), (v2(0.0, 0.0195), 0.0)], 2, false), 14);
    }
    let low = -l * 0.90 * up * -1.0;
    let q = |x: f32, y: f32, zz: f32| f.transform_point3(Vec3::new(x, y, zz));
    let zc = pad1 + body * 0.6;
    let (yl, over) = (chord(l * 0.9), l * 1.045 * low.signum());
    let pipe = bend(&[q(low, yl - 0.012, zc), q(over, yl - 0.010, zc), q(over, yl + 0.006, 0.0), q(over, yl - 0.010, -zc), q(low, yl - 0.012, -zc)], 0.012, 5);
    tube(m, steel, &pipe, 0.0024, 10);
    for s in [1.0f32, -1.0] {
        let seat = axis(q(l * 0.985 * low.signum(), yl - 0.0105, zc * s), f.transform_vector3(Vec3::X * low.signum()));
        hex_bolt(m, steel, seat, 0.0095, false);
    }
}

/// Script and ceramic legend on the logo plate, readable on both sides of the car.
fn caliper_text(m: &mut MeshBuffer, b: &Brake, corner: usize) {
    let ink = Surf::new(M::CaliperLogo, PartId::Upright.nth(corner));
    let angle = if hardpoints::corner_side(corner) > 0.0 { b.caliper_angle } else { PI - b.caliper_angle };
    let at = wheel_frame(corner) * caliper_frame(angle);
    let z = b.rotor_z + HALF_T + 0.0150 + 0.0270 + 0.0100;
    let r = b.rotor_r;
    let mut script = TextStyle::script(0.030, 0.0006);
    script.weight = 0.110;
    script.width = 1.12;
    script.height *= SCRIPT_LENGTH / text_width("Lamborghini", &script);
    text(m, ink, shift(at, 0.0, r - 0.0128, z), "Lamborghini", &script);
    // Wide tracking: the small line ends where the script does.
    let mut legend = TextStyle { weight: 0.20, width: 1.25, ..TextStyle::block(0.0040, 0.0005) };
    let word = "CARBOCERAMICI";
    legend.tracking = (SCRIPT_LENGTH * 0.92 - text_width(word, &legend)) / (word.len() as f32 - 1.0) / legend.height;
    // Clear of the tail of the "g", which reaches 20 mm below the script's middle.
    text(m, ink, shift(at, 0.0, r - 0.0370, z), word, &legend);
}

/// Where the parking caliper stands, angle from the local +X axis.
const PARKING_ANGLE: f32 = 0.70;
/// Its slide pins, to either side of its middle and inwards from the rim of the disc.
const SLIDE: Vec2 = v2(0.0377, 0.0200);

/// Carrier of the parking caliper: two arms from the bearing ring of the upright, one on each side of the motor, with the
/// bosses both slide pins are bolted into (plate 615 02, bolts 20).
fn parking_carrier(m: &mut MeshBuffer, b: &Brake, part: PartId) {
    let s = Surf::new(M::AluminumCast, part);
    let f = Mat4::from_translation(Vec3::Z * b.rotor_z) * caliper_frame(PARKING_ANGLE);
    for k in [-1.0f32, 1.0] {
        let tip = f.transform_point3(Vec3::new(SLIDE.x * k, b.rotor_r - SLIDE.y, -HALF_T - 0.0540));
        let root = (Vec2::from_angle(PARKING_ANGLE - 0.46 * k) * 0.0690).extend(-0.0760);
        let bow = f.transform_vector3(Vec3::X) * 0.0050 * k;
        sweep_scaled(m, s, &spline(&[root, root.lerp(tip, 0.5) + bow, tip], 6), &i_beam(0.0190, 0.0240, 0.0090), Vec3::Z, |t| Vec2::splat(1.20 - 0.25 * t));
        let boss = Mat4::from_translation(tip);
        pin(m, s, shift(boss, 0.0, 0.0, -0.0130), 0.0128, 0.0260, 0.0020, density::round(28));
        hex_bolt(m, s.with(M::HardwareZinc), shift(boss, 0.0, 0.0, -0.0128) * Mat4::from_rotation_x(PI), 0.0110, true);
    }
}

/// Compact electric parking brake caliper, black, high on the side away from the main caliper.
fn parking_caliper(m: &mut MeshBuffer, b: &Brake, part: PartId) {
    let paint = Surf::new(M::GlossBlack, part);
    let black = paint.with(M::SatinBlackPlastic);
    let f = Mat4::from_translation(Vec3::Z * b.rotor_z) * caliper_frame(PARKING_ANGLE);
    let r = b.rotor_r;
    let outline = symmetric(
        &[(v2(0.0, r + 0.0170), 0.0), (v2(0.030, r + 0.0145), 0.012), (v2(0.047, r - 0.0080), 0.008), (v2(0.040, r - 0.0360), 0.008), (v2(0.018, r - 0.0440), 0.010), (v2(0.0, r - 0.0440), 0.0)],
        3,
    );
    extrude(m, paint, shift(f, 0.0, 0.0, HALF_T + 0.0110), &outline, &[], 0.0170, 0.0035);
    extrude(m, paint, shift(f, 0.0, 0.0, -HALF_T - 0.0330), &outline, &[], 0.0220, 0.0035);
    for x in [-0.026f32, 0.026] {
        let y = (r * r - x * x).sqrt() + 0.0100;
        bevel_box(m, paint, shift(f, x, y, -0.003), Vec3::new(0.018, 0.0110, HALF_T * 2.0 + 0.036), 0.002);
        socket_bolt(m, paint.with(M::HardwareZinc), shift(f, x * 1.15, r - 0.012, HALF_T + 0.0278), 0.0052);
        pin(m, black, shift(f, SLIDE.x * x.signum(), r - SLIDE.y, -HALF_T - 0.0500), 0.0070, 0.0470, 0.002, 18);
    }
    for (z0, h) in [(HALF_T + 0.0006, 0.0108), (-HALF_T - 0.0114, 0.0108)] {
        bevel_box(m, paint.with(M::BrakePad), shift(f, 0.0, r - 0.0200, z0 + h * 0.5), Vec3::new(0.062, 0.032, h), 0.001);
    }
    // Actuator: motor beside the reduction gear, inboard.
    pin(m, black, shift(f, 0.0, r - 0.0220, -HALF_T - 0.0620), 0.0235, 0.0320, 0.003, 32);
    pin(m, black, shift(f, 0.0, r - 0.0660, -HALF_T - 0.0580), 0.0190, 0.0440, 0.003, 32);
    extrude(m, black, shift(f, 0.0, 0.0, -HALF_T - 0.0700), &hull(&[(v2(0.0, r - 0.0220), 0.0255), (v2(0.0, r - 0.0660), 0.0210)], 28), &[], 0.0120, 0.0025);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotors_match_the_factory_sizes_and_turn_with_the_wheel() {
        let mut m = MeshBuffer::default();
        build(&mut m);
        for corner in 0..4 {
            let inv = wheel_frame(corner).inverse();
            let d = if corner < 2 { FRONT_ROTOR_DIAMETER } else { REAR_ROTOR_DIAMETER };
            let (mut r, mut lo, mut hi) = (0.0f32, f32::MAX, f32::MIN);
            for v in m.vertices.iter().filter(|v| v.material() == M::CarbonCeramicRotor as u32 && v.part() == PartId::WheelSpin.nth(corner)) {
                let p = inv.transform_point3(v.pos());
                r = r.max(p.truncate().length());
                (lo, hi) = (lo.min(p.z), hi.max(p.z));
            }
            assert!((r * 2.0 - d).abs() < 5e-4, "diameter {}", r * 2.0);
            assert!((hi - lo - ROTOR_THICKNESS).abs() < 2e-4, "thickness {}", hi - lo);
        }
        // Calipers never spin.
        assert!(m.vertices.iter().filter(|v| v.material() == M::CaliperPaint as u32).all(|v| (44..48).contains(&v.part().0)));
    }

    #[test]
    fn calipers_sit_inside_the_rim_and_behind_the_spokes() {
        let mut m = MeshBuffer::default();
        build(&mut m);
        for v in m.vertices.iter().filter(|v| v.part().0 >= 44 && v.material() != M::TireSidewall as u32) {
            let corner = v.part().0 as usize - 44;
            let p = wheel_frame(corner).inverse().transform_point3(v.pos());
            let s = Spec::of(corner);
            let r = p.truncate().length();
            assert!(r < s.rim_r - 0.013, "caliper touches the barrel: r {r}");
            assert!(p.z < if corner < 2 { 0.074 } else { 0.095 }, "caliper touches the spokes: z {} at r {r}", p.z);
        }
    }

    #[test]
    fn the_smallest_piston_stands_where_the_disc_enters() {
        for corner in 0..4 {
            let at = handed_frame(corner) * caliper_frame(Brake::of(corner).caliper_angle);
            let p = at.transform_point3(Vec3::new(0.1, 0.17, 0.0)) - at.transform_point3(Vec3::ZERO);
            // Rolling forwards turns the wheel about +X; at the caliper's +x end the disc moves towards its middle.
            let way = Vec3::X.cross(p);
            assert!(way.dot(at.transform_vector3(Vec3::X)) < 0.0, "corner {corner}");
            assert!(Brake::of(corner).pistons.windows(2).all(|w| w[0] < w[1]));
        }
    }

    #[test]
    fn front_calipers_trail_and_rear_calipers_lead() {
        let mut m = MeshBuffer::default();
        build(&mut m);
        for corner in 0..4 {
            let hub = hardpoints::corner(corner).hub;
            let script: Vec<Vec3> =
                m.vertices.iter().filter(|v| v.part() == PartId::Upright.nth(corner) && v.material() == M::CaliperLogo as u32).map(|v| v.pos()).collect();
            let z = script.iter().map(|p| p.z).sum::<f32>() / script.len() as f32;
            assert!(if corner < 2 { z < hub.z - 0.1 } else { z > hub.z + 0.1 }, "corner {corner}: {z}");
        }
    }

    /// Both slide pins of the parking caliper end in cast metal of the upright's carrier.
    #[test]
    fn the_parking_caliper_hangs_on_the_upright() {
        for corner in 2..4 {
            let b = Brake::of(corner);
            let mut m = MeshBuffer::default();
            parking_carrier(&mut m, b, PartId::Upright);
            let f = Mat4::from_translation(Vec3::Z * b.rotor_z) * caliper_frame(PARKING_ANGLE);
            for k in [-1.0f32, 1.0] {
                let end = f.transform_point3(Vec3::new(SLIDE.x * k, b.rotor_r - SLIDE.y, -HALF_T - 0.0500));
                let near: Vec<Vec3> = m.vertices.iter().map(|v| Vec3::from(v.position)).filter(|p| p.truncate().distance(end.truncate()) < 0.0135).collect();
                let z = near.iter().fold([f32::MAX, f32::MIN], |r, p| [r[0].min(p.z), r[1].max(p.z)]);
                assert!(z[0] < end.z - 0.004 && z[1] > end.z + 0.004, "pin ends at {}, boss {z:?}", end.z);
            }
            let root = m.vertices.iter().map(|v| Vec3::from(v.position).truncate().length()).fold(f32::MAX, f32::min);
            assert!(root < 0.0720, "the arms start on the bearing ring: {root}");
        }
    }
}
