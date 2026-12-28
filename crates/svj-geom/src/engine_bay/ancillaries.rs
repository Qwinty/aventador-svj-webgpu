//! Bolted round the engine: thermostat, steering reservoir, caps, hoses. The belt end is in `belt.rs` and `tail.rs`.
use super::belt::{PUMP_PRESSURE, PUMP_SUCTION};
use super::{even, PATH_STEP, ROUND_PIPE};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};

const PART: PartId = PartId::EngineExternal;

pub fn build(m: &mut MeshBuffer) {
    thermostat(m);
    reservoir(m);
    steering_lines(m);
    plumbing(m);
}

/// Thermostat housing over the steering pump, on a foot that stands in the vee, where the water leaves the block (plate 121 01).
fn thermostat(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PART);
    sweep(m, s, &bend(&[v(0.0, 0.5280, -1.2560), v(0.0, 0.5900, -1.2780), v(0.0, 0.6450, -1.3080)], 0.0300, 5), &rect(0.0440, 0.0300, 0.0100), Vec3::Z);
    bevel_box(m, s, Mat4::from_translation(v(0.0, 0.5300, -1.2580)), Vec3::new(0.0500, 0.0100, 0.0380), 0.0020);
    // One neck to either side.
    let t = v(0.0, 0.6650, -1.3180);
    bevel_box(m, s, Mat4::from_translation(t - Vec3::Y * 0.010), Vec3::new(0.0640, 0.0460, 0.0400), 0.0060);
    for (d, len) in [(v(-0.90, 0.35, -0.25), 0.046), (v(0.92, 0.30, -0.10), 0.040)] {
        let d = d.normalize();
        let g = axis(t + d * 0.020, d);
        let neck = [(v2(0.0190, 0.0), 0.0), (v2(0.0150, 0.0100), 0.003), (v2(0.0140, len - 0.006), 0.001), (v2(0.0156, len - 0.003), 0.001), (v2(0.0145, len), 0.0005), (v2(0.0110, len), 0.0)];
        lathe(m, s, g, &fillet(&neck, 2, false), ROUND_PIPE);
    }
    for k in [-1.0f32, 1.0] {
        hex_bolt(m, s.with(M::HardwareZinc), axis(t + v(0.022 * k, 0.0130, -0.010), Vec3::Y), 0.0085, true);
    }
}

/// Screw cap: knurled black skirt, silver top with a grip bar. Seat at the frame origin.
pub fn filler_cap(m: &mut MeshBuffer, at: Mat4, part: PartId) {
    let s = Surf::new(M::SatinBlackPlastic, part);
    let skirt = toothed(40, 0.0322, 0.0332, 0.30, 0.20);
    extrude(m, s, at, &skirt, &[], 0.0150, 0.0010);
    let silver = s.with(M::AluminumMachined);
    let top = [(v2(0.0328, 0.0140), 0.0), (v2(0.0334, 0.0160), 0.001), (v2(0.0318, 0.0200), 0.0016), (v2(0.0270, 0.0208), 0.001), (v2(0.0262, 0.0170), 0.001), (v2(0.0240, 0.0165), 0.0), (v2(0.0240, 0.0140), 0.0)];
    lathe(m, silver, at, &fillet(&top, 3, true), 56);
    pin(m, s, shift(at, 0.0, 0.0, 0.0140), 0.0262, 0.0034, 0.0004, 40);
    let bar = rounded(&[v2(-0.0290, -0.0075), v2(0.0290, -0.0075), v2(0.0290, 0.0075), v2(-0.0290, 0.0075)], 0.0035, 4);
    extrude(m, silver, shift(at, 0.0, 0.0, 0.0160), &bar, &[], 0.0110, 0.0018);
    extrude(m, s, shift(at, 0.0, 0.0, 0.0260), &rect(0.0262, 0.0092, 0.0014), &[], 0.0014, 0.0003);
    // Pictogram: a wheel with three spokes.
    let face = shift(at, 0.0, 0.0, 0.0272);
    ring(m, silver, face, 0.0028, 0.0038, 0.0006, 0.0001, 24);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + PI * 0.5;
        bevel_box(m, silver, face * Mat4::from_rotation_z(a) * Mat4::from_translation(v(0.0015, 0.0, 0.0003)), Vec3::new(0.0030, 0.0009, 0.0005), 0.0001);
    }
}

/// Foot of the reservoir's frame, and its nipples: return from the rack, suction of the pump (place from there, direction).
const RESERVOIR: Vec3 = v(0.1710, 0.7770, -1.3060);
const NIPPLES: [[Vec3; 2]; 2] = [[v(0.0400, -0.0160, -0.0060), v(0.95, -0.25, 0.0)], [v(0.0100, -0.0320, -0.0240), v(0.05, -0.45, -0.89)]];

/// Power-steering reservoir on its bracket at the left tail corner of the engine.
fn reservoir(m: &mut MeshBuffer) {
    let s = Surf::new(M::SatinBlackPlastic, PART);
    let base = RESERVOIR;
    let f = axis(base, Vec3::Y);
    let r = 0.0395;
    // It widens downwards to the seam of its two halves.
    let pot = [
        (v2(0.0, -0.0420), 0.0), (v2(0.0260, -0.0420), 0.004), (v2(0.0420, -0.0260), 0.010), (v2(0.0450, -0.0050), 0.002), (v2(0.0490, -0.0040), 0.0008), (v2(0.0490, 0.0010), 0.0008), (v2(0.0450, 0.0020), 0.001), (v2(0.0430, 0.0140), 0.006), (v2(r - 0.0010, 0.0260), 0.004), (v2(r - 0.001, 0.0560), 0.004),
        (v2(0.0300, 0.0720), 0.006), (v2(0.0285, 0.0800), 0.002), (v2(0.0285, 0.0900), 0.001), (v2(0.0, 0.0900), 0.0),
    ];
    lathe(m, s, f, &fillet(&pot, 4, false), 64);
    filler_cap(m, frame(base + Vec3::Y * 0.0860, Vec3::Y, v(0.5, 0.0, -0.9)), PART);
    // Steel strap and the arm down to the timing cover.
    let steel = s.with(M::HardwareBlackOxide);
    ring(m, steel, shift(f, 0.0, 0.0, 0.0300), r - 0.0014, r + 0.0008, 0.0120, 0.0004, 64);
    bevel_box(m, steel, Mat4::from_translation(base + v(-0.0430, 0.0320, 0.004)), Vec3::new(0.0120, 0.0120, 0.0180), 0.0015);
    sweep(m, steel, &bend(&[base + v(-0.0460, 0.0320, 0.004), base + v(-0.0540, 0.0, 0.004), base + v(-0.0540, -0.0860, 0.008)], 0.010, 5), &rect(0.0200, 0.0030, 0.0008), Vec3::X);
    // Return and feed nipples.
    for [p, d] in NIPPLES {
        pin(m, s, axis(base + p, d), 0.0075, 0.0170, 0.0010, 24);
    }
}

/// Lines of the hydraulic steering rack on the engine (plate 422 02): up outside the exhaust, then the pressure line across the
/// left timing cover to the pump behind the belt and the return to the reservoir, which feeds the pump by a hose of its own. The other half is `suspension::steering_lines`. No photograph shows their way.
fn steering_lines(m: &mut MeshBuffer) {
    use crate::suspension::{ferrule, steering_lines_engine, LINE_R};
    let s = Surf::new(M::HoseRubber, PART);
    let shared = [v(0.3850, 0.3600, -0.8350), v(0.4210, 0.4100, -0.8900), v(0.4210, 0.5250, -1.0300), v(0.4100, 0.5720, -1.0850)];
    let [feed, back] = steering_lines_engine(m, s, &shared);
    // The bend at the parting belongs to what follows.
    let on = |mut line: Vec<Vec3>, rest: &[Vec3], round: f32| {
        let parting = line.pop().unwrap();
        let mut way = vec![line.pop().unwrap(), parting];
        way.extend(rest);
        line.extend(bend(&way, round, 6));
        line
    };
    let [port, out] = PUMP_PRESSURE;
    let union = port + out * 0.0180;
    let across = [v(0.2560, 0.6330, -1.2470), v(0.2500, 0.6540, -1.2800), v(0.2380, 0.6560, -1.3370), v(0.2060, 0.6560, -1.3660), v(0.1580, 0.6440, -1.3760), v(0.0980, 0.6430, -1.3755), v(0.0800, 0.6340, -1.3745), v(0.0760, 0.6060, -1.3690), union, port - out * 0.0040];
    tube(m, s, &on(feed, &across, 0.0150), LINE_R, 8);
    ferrule(m, s, port + out * 0.0010, out);
    // Its clip on the rim of the cover.
    let zinc = s.with(M::HardwareZinc);
    ring(m, zinc, axis(v(0.2445, 0.6551, -1.3080), v(-0.2, 0.0, -1.0)), LINE_R - 0.0002, LINE_R + 0.0014, 0.0090, 0.0003, 16);
    bevel_box(m, zinc, Mat4::from_translation(v(0.2440, 0.6460, -1.3120)), Vec3::new(0.0030, 0.0110, 0.0090), 0.0004);
    let nipple = |p: Vec3, d: Vec3| (RESERVOIR + p + d.normalize() * 0.0170, d.normalize());
    let (tip, d) = nipple(NIPPLES[0][0], NIPPLES[0][1]);
    tube(m, s, &on(back, &[v(0.3100, 0.6900, -1.2340), v(0.2860, 0.7140, -1.2580), tip + d * 0.0200, tip - d * 0.0110], 0.0200), 0.0080, 10);
    hose_clamp(m, zinc, axis(tip - d * 0.0080, d), 0.0084, 0.0070);
    // Suction of the pump.
    let ([from, up], (tip, d)) = (PUMP_SUCTION, nipple(NIPPLES[1][0], NIPPLES[1][1]));
    let up = up.normalize();
    hose(m, s, &spline(&[from - up * 0.0060, from + up * 0.0100, v(0.0980, 0.6890, -1.3780), v(0.1540, 0.7120, -1.3780), tip + d * 0.0160, tip - d * 0.0110], PATH_STEP), 0.0098);
}

/// Convoluted conduit along a path.
pub fn conduit(m: &mut MeshBuffer, s: Surf, points: &[Vec3], r: f32) {
    let coarse = spline(points, 24);
    let total: f32 = coarse.windows(2).map(|w| w[0].distance(w[1])).sum();
    // Four rows per rib.
    let n = (total / (r * 0.62) * 4.0) as usize;
    let path = even(&coarse, n);
    let up = (path[1] - path[0]).any_orthogonal_vector();
    sweep_scaled(m, s, &path, &circle(Vec2::ZERO, r, 11), up, |t| Vec2::splat(if ((t * n as f32 + 0.5) as usize) % 4 < 2 { 1.0 } else { 0.86 }));
}

/// Metal stub a hose of radius `r` is pushed onto: from inside the hose end at `p` along `d`, `len` deep
/// into the part it belongs to, with the collar the hose stops at.
pub fn stub(m: &mut MeshBuffer, s: Surf, p: Vec3, d: Vec3, r: f32, len: f32) {
    let d = d.normalize();
    pin(m, s, axis(p - d * 0.0120, d), r * 0.82, 0.0120 + len, 0.0008, ROUND_PIPE);
    ring(m, s, axis(p + d * 0.0010, d), r * 0.70, r * 1.16, 0.0050, 0.0010, ROUND_PIPE);
}

fn plumbing(m: &mut MeshBuffer) {
    let rubber = Surf::new(M::HoseRubber, PART);
    let run = |p: &[Vec3]| spline(p, PATH_STEP);
    // Where the hoses meet the cover of the cam sprockets on either bank.
    const RIGHT: Vec3 = v(-0.2880, 0.6385, -1.3080);
    const LEFT: Vec3 = v(0.2880, 0.6385, -1.2960);
    // Coolant between the thermostat and the right bank.
    hose(m, rubber, &run(&[v(-0.0440, 0.6830, -1.3300), v(-0.0680, 0.7040, -1.3340), v(-0.1050, 0.7300, -1.3340), v(-0.2000, 0.7500, -1.3300), v(-0.2700, 0.7420, -1.3200), v(-0.3110, 0.7160, -1.3120), v(-0.3210, 0.6810, -1.3080), v(-0.3020, 0.6490, -1.3080), RIGHT]), 0.0165);
    stub(m, rubber.with(M::AluminumCast), RIGHT, v(0.80, -0.60, 0.0), 0.0165, 0.0260);
    // Below the reservoir to the left bank, the other way round.
    hose(m, rubber, &run(&[v(0.0450, 0.6800, -1.3230), v(0.0680, 0.7010, -1.3270), v(0.1000, 0.7140, -1.3340), v(0.1500, 0.7150, -1.3350), v(0.2150, 0.7030, -1.3270), v(0.2680, 0.6950, -1.3130), v(0.3040, 0.6780, -1.3010), v(0.3060, 0.6550, -1.2960), LEFT]), 0.0150);
    stub(m, rubber.with(M::AluminumCast), LEFT, v(-0.80, -0.60, 0.0), 0.0150, 0.0260);
    // Fuel pressure dampers at the ends of the rails.
    for side in [-1.0f32, 1.0] {
        let f = axis(v(0.0300 * side, 0.6980, -1.2930), v(0.22 * side, 0.95, -0.20));
        let p = [(v2(0.0, -0.0310), 0.0), (v2(0.0080, -0.0310), 0.001), (v2(0.0080, 0.0), 0.001), (v2(0.0130, 0.0020), 0.001), (v2(0.0130, 0.0060), 0.001), (v2(0.0110, 0.0080), 0.001), (v2(0.0110, 0.0190), 0.002), (v2(0.0055, 0.0210), 0.001), (v2(0.0055, 0.0330), 0.001), (v2(0.0, 0.0330), 0.0)];
        lathe(m, rubber.with(M::SteelPolished), f, &fillet(&p, 3, false), ROUND_PIPE);
        // Its pipe up from the end of the rail.
        let foot = f.transform_point3(Vec3::Z * -0.0290);
        tube(m, rubber.with(M::SteelPolished), &spline(&[v(0.0100 * side, 0.6420, -1.2640), v(0.0140 * side, 0.6500, -1.2790), foot], 5), 0.0055, 14);
    }
}
