//! Everything bolted round the engine: serpentine drive, pumps, reservoir, caps, hoses, looms.
use super::{even, PATH_STEP, ROUND_LARGE, ROUND_PIPE};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};
use svj_sim::drives::PULLEYS;

const PART: PartId = PartId::EngineExternal;
/// Belt plane: front edge and width.
const BELT_Z: f32 = -1.3840;
const BELT_W: f32 = 0.0200;
/// Tail faces of water pump and crank, where the pulley shafts start. Alternator and compressor stand behind the belt.
const NOSES: [f32; 2] = [-1.3780, -1.3540];

/// Local +Z towards the tail, local X = car −X.
fn tailwards(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(v(x, y, z)) * Mat4::from_rotation_y(PI)
}

pub fn build(m: &mut MeshBuffer) {
    belt_drive(m);
    water_pump(m);
    reservoir(m);
    steering_lines(m);
    plumbing(m);
}

fn belt_drive(m: &mut MeshBuffer) {
    let part = PartId::AccessoryDrive;
    let run = |d: f32| hull(&PULLEYS.map(|(c, r)| (c, r + d)), 72);
    let at = Mat4::from_translation(Vec3::Z * (BELT_Z - BELT_W));
    extrude(m, Surf::new(M::RubberSeal, part.nth(PULLEYS.len())), at, &run(0.0044), &[run(0.0002)], BELT_W, 0.0008);
    for (i, (c, r)) in PULLEYS.into_iter().enumerate() {
        let s = Surf::new(M::HardwareBlackOxide, part.nth(i));
        let f = tailwards(c.x, c.y, BELT_Z + 0.0020);
        let w = BELT_W + 0.0040;
        // Grooved rim, dished web, hub.
        let mut p = vec![v2(0.0, 0.0), v2(r + 0.0010, 0.0), v2(r + 0.0010, 0.0012)];
        for k in 0..6 {
            let z = 0.0020 + k as f32 * (w - 0.0040) / 6.0;
            p.extend([v2(r - 0.0018, z + 0.0004), v2(r, z + 0.0014), v2(r, z + 0.0022)]);
        }
        p.extend([v2(r - 0.0012, w - 0.0034), v2(r - 0.0012, w - 0.0014), v2(r + 0.0010, w - 0.0010), v2(r + 0.0010, w), v2(r - 0.0050, w), v2(r - 0.0070, w - 0.0110), v2(0.0160, w - 0.0080), v2(0.0150, w - 0.0010), v2(0.0, w - 0.0010)]);
        lathe(m, s, f, &p, 64);
        // Shaft into the nose of the machine it drives.
        if i >= NOSES.len() {
            pin(m, s.with(M::SteelPolished), tailwards(c.x, c.y, BELT_Z - 0.0100), 0.0120, 0.0466, 0.0, 28);
            hex_bolt(m, s.with(M::HardwareZinc), axis(v(c.x, c.y, BELT_Z + 0.0020), Vec3::Z), 0.0150, true);
        } else {
            pin(m, s.with(M::SteelPolished), tailwards(c.x, c.y, NOSES[i] - 0.0001), 0.0120, NOSES[i] - BELT_Z, 0.0, 28);
            hex_bolt(m, s.with(M::HardwareZinc), shift(f, 0.0, 0.0, w - 0.0010), 0.0150, true);
            for k in 0..6 {
                let a = k as f32 / 6.0 * TAU;
                let q = r * 0.52;
                socket_bolt(m, s.with(M::HardwareZinc), shift(f, a.cos() * q, a.sin() * q, w - 0.0100), 0.0040);
            }
        }
    }
}

/// Cast pump between the timing covers with its outlet necks.
fn water_pump(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PART);
    let c = PULLEYS[0].0;
    let f = tailwards(c.x, c.y, -1.3090);
    let body = [
        (v2(0.0, 0.0), 0.0), (v2(0.0490, 0.0), 0.002), (v2(0.0490, 0.0120), 0.002), (v2(0.0440, 0.0160), 0.004), (v2(0.0420, 0.0360), 0.005), (v2(0.0260, 0.0460), 0.004), (v2(0.0220, 0.0670), 0.002), (v2(0.0, 0.0690), 0.0),
    ];
    lathe(m, s, f, &fillet(&body, 3, false), ROUND_LARGE);
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU + 0.3;
        let e = v2(a.cos(), a.sin());
        pin(m, s, shift(f, e.x * 0.0455, e.y * 0.0455, 0.0), 0.0080, 0.0180, 0.0020, 20);
        hex_bolt(m, s.with(M::HardwareZinc), shift(f, e.x * 0.0455, e.y * 0.0455, 0.0180), 0.0080, true);
        sweep(m, s, &[f.transform_point3((e * 0.0250).extend(0.0450)), f.transform_point3((e * 0.0410).extend(0.0330))], &rect(0.0045, 0.0080, 0.0010), f.transform_vector3(e.extend(0.4)));
    }
    // Thermostat housing on top with one neck to either side.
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

/// Power-steering reservoir on its bracket at the left tail corner of the engine.
fn reservoir(m: &mut MeshBuffer) {
    let s = Surf::new(M::SatinBlackPlastic, PART);
    let base = v(0.1710, 0.7770, -1.3060);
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
    for (p, d) in [(v(0.0400, -0.0160, -0.006), v(0.95, -0.25, 0.0)), (v(0.010, -0.0320, -0.0240), v(0.1, -0.6, -0.5))] {
        pin(m, s, axis(base + p, d), 0.0075, 0.0170, 0.0010, 24);
    }
}

/// Lines of the hydraulic steering rack on the engine: up outside the exhaust to the pump's cover at the left bank and to the
/// free nipple of the reservoir. The other half is `suspension::steering_lines`. No photograph shows their way.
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
        line.extend(bend(&way, round, 4));
        line
    };
    let (before, union) = (v(0.3340, 0.6225, -1.2920), v(0.3090, 0.6400, -1.2920));
    let d = (union - before).normalize();
    tube(m, s, &on(feed, &[v(0.3720, 0.6030, -1.1800), v(0.3550, 0.6100, -1.2500), before, union], 0.0200), LINE_R, 8);
    ferrule(m, s, union - d * 0.0240, d);
    pin(m, s.with(M::AluminumCast), axis(union - d * 0.0060, d), LINE_R + 0.0025, 0.0260, 0.0008, 12);
    let out = v(0.1, -0.6, -0.5).normalize();
    let tip = v(0.1810, 0.7450, -1.3300) + out * 0.0060;
    tube(m, s, &on(back, &[v(0.3450, 0.6370, -1.1500), v(0.2810, 0.7030, -1.2290), v(0.2250, 0.7000, -1.3100), v(0.1960, 0.6990, -1.3560), tip + out * 0.0340, tip], 0.0150), 0.0086, 9);
    hose_clamp(m, s.with(M::HardwareZinc), axis(tip + out * 0.0020, out), 0.0090, 0.0070);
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
    const LEFT: Vec3 = v(0.2900, 0.6440, -1.3010);
    // Coolant from the thermostat to the right bank and, below the reservoir, to the left.
    hose(m, rubber, &run(&[v(-0.0440, 0.6830, -1.3300), v(-0.0680, 0.7040, -1.3340), v(-0.1050, 0.7300, -1.3340), v(-0.2000, 0.7500, -1.3300), v(-0.2700, 0.7420, -1.3200), v(-0.3110, 0.7160, -1.3120), v(-0.3210, 0.6810, -1.3080), v(-0.3020, 0.6490, -1.3080), RIGHT]), 0.0165);
    stub(m, rubber.with(M::AluminumCast), RIGHT, v(0.80, -0.60, 0.0), 0.0165, 0.0260);
    hose(m, rubber, &run(&[v(0.0450, 0.6800, -1.3230), v(0.0720, 0.7040, -1.3180), v(0.1080, 0.7300, -1.3080), v(0.1350, 0.7480, -1.3040)]), 0.0150);
    // Reservoir return from the left bank.
    hose(m, rubber, &run(&[v(0.2160, 0.7600, -1.3120), v(0.2560, 0.7520, -1.3120), v(0.2960, 0.7300, -1.3060), v(0.3120, 0.6960, -1.3010), v(0.3060, 0.6620, -1.2980), LEFT]), 0.0095);
    stub(m, rubber.with(M::AluminumCast), LEFT, v(-0.80, -0.60, 0.0), 0.0095, 0.0280);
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
