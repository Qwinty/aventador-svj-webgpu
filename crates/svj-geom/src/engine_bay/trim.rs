//! What frames the bay and stays with the chassis: stepped side rails with the sloping sheet out to the
//! haunches, bulkhead foil, expansion tank, battery box, tail crossmember with braces and air funnel,
//! undertray.
use super::ancillaries::{conduit, filler_cap};
use super::loft::*;
use super::{both_sides, ROUND_LARGE};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::PI;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};

const PART: PartId = PartId::EngineBayTrim;
const BLACK: Surf = Surf { mat: M::SatinBlackPlastic, part: PART };

/// Inner wall of the side rail and the outer end of its ledge; the cover's catches stand in between.
const WALL_X: f32 = 0.5000;
const LEDGE_X: f32 = 0.5300;
/// Side rail by Z: height of the ledge, then the haunch's edge that the sloping sheet runs out to.
/// Ledge heights and WALL_X are solved from screws and pins in four photographs.
const RAIL: [(f32, f32, f32, f32); 12] = [
    (-0.6300, 1.058, 0.969, 0.646),
    (-0.7300, 1.044, 0.971, 0.650),
    (-0.9400, 1.008, 0.970, 0.661),
    (-1.0100, 0.997, 0.968, 0.667),
    (-1.0800, 0.987, 0.966, 0.664),
    (-1.2900, 0.956, 0.950, 0.664),
    (-1.3700, 0.935, 0.932, 0.664),
    (-1.4900, 0.922, 0.913, 0.664),
    (-1.5600, 0.902, 0.897, 0.672),
    (-1.6200, 0.884, 0.882, 0.680),
    (-1.7200, 0.852, 0.838, 0.735),
    (-1.8600, 0.826, 0.810, 0.735),
];

/// Height of the ledge at Z.
fn ledge(z: f32) -> f32 {
    let i = RAIL.windows(2).position(|w| z >= w[1].0).unwrap_or(RAIL.len() - 2);
    let (a, b) = (RAIL[i], RAIL[i + 1]);
    a.1 + (b.1 - a.1) * ((z - a.0) / (b.0 - a.0))
}

pub fn build(m: &mut MeshBuffer) {
    // The sheets that close the bay leave with the body.
    let (mut half, mut liner) = (MeshBuffer::default(), MeshBuffer::default());
    rail(&mut half);
    lower_wall(&mut half);
    both_sides(&mut liner, &half);
    bulkhead(&mut liner);
    undertray(&mut liner);
    liner.set_part(PartId::BayLiner);
    m.append(&liner, Mat4::IDENTITY);
    let mut half = MeshBuffer::default();
    tail_corner(&mut half);
    both_sides(m, &half);
    tank(m);
    battery(m);
    tail(m);
}

/// Flat washer and black screw.
fn screw(m: &mut MeshBuffer, p: Vec3, n: Vec3) {
    hex_bolt(m, BLACK.with(M::HardwareBlackOxide), axis(p - n * 0.0004, n), 0.0100, true);
}

/// The rail as (x, y) from the foot of its wall over the ledge out to the haunch's edge. The wall is a
/// short folded sheet: below it the bay opens to the dark liner of the wheel arch.
fn steps(top: f32, h: f32, edge: f32) -> [(f32, f32); 8] {
    let foot = (top - 0.1080).max(0.7600);
    [(WALL_X + 0.0120, foot), (WALL_X, foot), (WALL_X, top - 0.0070), (WALL_X + 0.0060, top), (LEDGE_X, top), (LEDGE_X + 0.0080, top - 0.0070), (edge - 0.0140, h - 0.0010), (edge, h)]
}

fn rail(m: &mut MeshBuffer) {
    let rows: Vec<Vec<Vec3>> = RAIL.iter().map(|&(z, top, h, edge)| ring_at(&steps(top, h, edge), z)).collect();
    panel(m, BLACK, &rows, Facets::new(0.0036, 0.0200).step(0.08), 0.0030, v(-0.6, 1.0, 0.0));
    // Liner behind the foot of the wall: outboard of the air box, then along the wheel arch. The air
    // box's horn stands in between.
    let deep = |z: f32| if z > -1.0600 { (0.6400, 0.6130, 0.6310) } else { (0.6500, 0.7640, 0.6420) };
    for zs in [&[-0.6160f32, -0.7600, -0.8850][..], &[-1.0650, -1.2500, -1.4500, -1.6500][..]] {
        grid(m, BLACK.with(M::MatteBlackCavity), zs.len(), 3, false, |i, j| {
            let z = zs[i];
            let (x, low, inner) = deep(z);
            (match j { 0 => v(inner, low, z), 1 => v(x, low + 0.0300, z), _ => v(x, 0.8600, z) }, v2(z, j as f32 * 0.1))
        });
    }
    let steel = BLACK.with(M::HardwareBlackOxide);
    // Bolts in pairs along the wall, two of them yellow zinc.
    for (i, z) in [-0.6400, -0.7600, -0.8700, -0.9100, -1.0500, -1.0850, -1.1500, -1.1900, -1.3300, -1.4100, -1.5400].into_iter().enumerate() {
        let f = axis(v(WALL_X + 0.0002, ledge(z) - 0.0500, z), -Vec3::X);
        torx_bolt(m, if i == 6 || i == 7 { BLACK.with(M::AnodizedGold) } else { steel }, f, 0.0062);
    }
    // Stamped pads on the ledge that carry screws and the latch pins of the side panel.
    for z in PADS {
        let row = |dz: f32, k: f32| {
            let y = ledge(z + dz);
            let (x0, x1) = (WALL_X - 0.0045 * k + 0.0010, WALL_X + 0.0370 - 0.0050 * (1.0 - k));
            [(x0, y - 0.0240), (x1, y - 0.0240), (x1, y - 0.0010 + 0.0110 * k), (x0 + 0.0060, y - 0.0010 + 0.0110 * k), (x0, y - 0.0060 + 0.0100 * k)].map(|(x, y)| v(x, y, z + dz)).to_vec()
        };
        solid(m, BLACK, &[row(0.0345, 0.0), row(0.0260, 1.0), row(-0.0260, 1.0), row(-0.0345, 0.0)], Facets::new(0.0030, 0.0060).step(0.06));
        let p = v(WALL_X + 0.0190, ledge(z) + 0.0098, z);
        let f = axis(p, Vec3::Y);
        // The pads further back lie under the cover's slats: no room for a pin.
        if z == PADS[1] {
            bevel_box(m, BLACK.with(M::MatteBlackCavity), shift(f, 0.0, 0.0, 0.0002), Vec3::new(0.0200, 0.0260, 0.0012), 0.0);
            let pin_profile = [(v2(0.0, -0.001), 0.0), (v2(0.0072, -0.001), 0.0), (v2(0.0050, 0.0060), 0.001), (v2(0.0050, 0.0180), 0.001), (v2(0.0110, 0.0210), 0.0015), (v2(0.0110, 0.0270), 0.002), (v2(0.0, 0.0280), 0.0)];
            lathe(m, BLACK.with(M::RubberSeal), f, &fillet(&pin_profile, 2, false), 20);
        } else {
            ring(m, BLACK, f, 0.0070, 0.0130, 0.0030, 0.0010, 24);
            torx_bolt(m, steel, shift(f, 0.0, 0.0, 0.0012), 0.0066);
        }
    }
    // Slot for the hook of the rear quarter.
    let slot = [v2(-0.0130, -0.0060), v2(0.0130, -0.0060), v2(0.0130, 0.0060), v2(-0.0130, 0.0060)];
    let f = frame(v(LEDGE_X - 0.0080, ledge(-1.4920) + 0.0003, -1.4920), v(0.0, 1.0, 0.1).normalize(), Vec3::Z);
    extrude(m, BLACK.with(M::MatteBlackCavity), f, &rounded(&slot, 0.0058, 4), &[], 0.0004, 0.0);
    // Forked sheet that hangs from the wall over the air duct.
    let plate = [
        (0.720, 1.020), (0.855, 1.000), (0.855, 0.976), (0.842, 0.950), (0.838, 0.916), (0.822, 0.912), (0.816, 0.944), (0.797, 0.962), (0.772, 0.962), (0.757, 0.944), (0.752, 0.912), (0.734, 0.912), (0.734, 0.946), (0.720, 0.976),
    ];
    let at = Mat4::from_cols(-Vec3::Z.extend(0.0), Vec3::Y.extend(0.0), Vec3::X.extend(0.0), v(WALL_X - 0.0040, 0.0, 0.0).extend(1.0));
    extrude(m, steel, at, &rounded(&plate.map(|(a, b)| v2(a, b)), 0.0040, 3), &[], 0.0032, 0.0008);
    // Shelf under the lug of the brace, folded down along its front.
    let flat = Mat4::from_cols(Vec3::X.extend(0.0), -Vec3::Z.extend(0.0), Vec3::Y.extend(0.0), v(0.0, super::brace::BRACE_EYE.y - 0.0112, 0.0).extend(1.0));
    let shelf = [v2(0.4996, 1.3800), v2(0.4996, 1.5600), v2(0.4860, 1.5740), v2(0.4240, 1.5740), v2(0.4140, 1.4970), v2(0.4780, 1.3800)];
    extrude(m, BLACK, flat, &rounded(&shelf, 0.0050, 3), &[], 0.0040, 0.0010);
}

/// Pads on the ledge along Z.
const PADS: [f32; 5] = [-0.7300, -0.9430, -1.0130, -1.2930, -1.3690];

/// Sheet from the undertray up to the foot of the rail, ahead of the rear wheel.
fn lower_wall(m: &mut MeshBuffer) {
    let col = |z: f32, x: f32, y: f32| [v(0.500, 0.1410, z), v(0.508, 0.300, z), v(0.524, 0.480, z), v(x, y, z)].to_vec();
    // Lower behind the air box, where the horn joins it.
    let [high, low] = [(0.6280, 0.6120), (0.5830, 0.5550)];
    panel(m, BLACK, &[col(-0.640, high.0, high.1), col(-0.850, high.0, high.1), col(-0.885, low.0, low.1), col(-0.990, low.0, low.1)], Facets::new(0.010, 0.002), 0.003, -Vec3::X);
}

/// Bright creased foil on the bulkhead, up to the foot of the body's painted wall.
fn bulkhead(m: &mut MeshBuffer) {
    let foil = BLACK.with(M::AluminumForged);
    let (nu, nv) = (40, 12);
    // The sheet itself only undulates.
    let sheet = |x: f32, y: f32| v(x, y, -0.5810 - 0.0007 * (x * 19.0 + 1.4 * (y * 21.0).sin()).sin() * (y * 27.0 - x * 5.0).cos());
    let f = |i: usize, j: usize| {
        let x = -0.490 + 0.980 * i as f32 / (nu - 1) as f32;
        let y = 0.440 + (0.862 - 0.440) * j as f32 / (nv - 1) as f32;
        (sheet(x, y), v2(x, y))
    };
    grid(m, foil, nu, nv, false, |i, j| f(nu - 1 - i, j));
    grid(m, foil, nu, nv, false, |i, j| (f(i, j).0 + Vec3::Z * 0.0008, f(i, j).1));
    // Short level creases with sharp crests: each is two narrow slopes, and they catch the light.
    let random = |i: usize, k: f32| ((i as f32 * k + 0.37).sin() * 4375.85).fract().abs();
    for i in 0..340 {
        let (x, y) = (-0.455 + 0.910 * random(i, 12.9898), 0.640 + 0.216 * random(i, 78.233));
        let (half, tilt) = (0.010 + 0.022 * random(i, 39.425), 0.16 * (random(i, 93.989) - 0.5));
        let wide = 0.0009 + 0.0008 * random(i, 51.71);
        for edge in [-1.0, 1.0] {
            grid(m, foil, 4, 2, false, |a, b| {
                let t = [-1.0, -0.4, 0.5, 1.0][a] * -edge;
                let body = if a == 0 || a == 3 { 0.0 } else { 1.0 };
                let p = v2(x + half * t, y + half * t * tilt + if b == 0 { edge * wide * body } else { 0.0 });
                (sheet(p.x, p.y) + Vec3::Z * if b == 0 { 0.0002 } else { 0.0002 - 0.0007 * body }, p)
            });
        }
    }
}

/// Black coolant expansion tank between the rear elbow and the rail, with its silver-topped cap.
fn tank(m: &mut MeshBuffer) {
    let s = BLACK;
    // Z, inner and outer side, floor, top.
    let body = [
        (-1.0660, 0.430, 0.520, 0.744, 0.830), (-1.0820, 0.392, 0.531, 0.730, 0.853), (-1.1200, 0.338, 0.533, 0.720, 0.865), (-1.1750, 0.314, 0.533, 0.718, 0.868), (-1.2250, 0.314, 0.533, 0.718, 0.862), (-1.2620, 0.330, 0.531, 0.722, 0.842), (-1.2800, 0.360, 0.520, 0.734, 0.816),
    ];
    let rows = body.map(|(z, x0, x1, low, top)| ring_at(&[(x0 + 0.012, low), (x1, low), (x1, top - 0.020), (x1 - 0.030, top), (x0 + 0.070, top), (x0 + 0.014, top - 0.036), (x0, top - 0.060), (x0, low + 0.014)], z));
    solid(m, s, &rows, Facets::new(0.0110, 0.0130).step(0.025));
    // Weld seam round the middle.
    let mut seam: Vec<Vec3> = body.iter().map(|b| v(b.2 + 0.0006, 0.7800, b.0)).chain(body.iter().rev().map(|b| v(b.1 - 0.0006, 0.7800, b.0))).collect();
    seam.push(seam[0]);
    sweep(m, s, &seam, &rect(0.0040, 0.0036, 0.0008), Vec3::Y);
    let neck = v(0.3900, 0.8650, -1.1650);
    let profile = [(v2(0.0, 0.0), 0.0), (v2(0.0460, 0.0), 0.0), (v2(0.0420, 0.0080), 0.005), (v2(0.0320, 0.0110), 0.003), (v2(0.0320, 0.0240), 0.001), (v2(0.0, 0.0240), 0.0)];
    lathe(m, s, axis(neck, Vec3::Y), &fillet(&profile, 3, false), ROUND_LARGE);
    filler_cap(m, frame(neck + Vec3::Y * 0.0230, Vec3::Y, v(0.6, 0.0, -0.8)), PART);
    let rubber = BLACK.with(M::HoseRubber);
    let steel = BLACK.with(M::SteelPolished);
    // Vent hoses down the inner side and back in below, feed hose curling out of the tail face.
    for (z, y, r) in [(-1.1450, 0.8160, 0.0075), (-1.2100, 0.8060, 0.0095)] {
        let vent = [v(0.3340, y, z), v(0.3060, y + 0.0040, z), v(0.2920, y - 0.0080, z - 0.0040), v(0.2860, 0.7760, z - 0.0100), v(0.2910, 0.7560, z - 0.0130), v(0.3060, 0.7460, z - 0.0140), v(0.3260, 0.7450, z - 0.0140)];
        hose(m, rubber, &spline(&vent, 6), r);
        hose_clamp(m, steel, axis(v(0.3110, y + 0.0032, z), -Vec3::X), r + 0.0004, 0.0070);
    }
    let feed = [v(0.4300, 0.7880, -1.2720), v(0.4300, 0.7910, -1.3000), v(0.4380, 0.7800, -1.3200), v(0.4600, 0.7460, -1.3240), v(0.4850, 0.7000, -1.3100), super::dressing::TANK_FEED];
    hose(m, rubber, &spline(&feed, 6), 0.0125);
    hose_clamp(m, steel, axis(v(0.4300, 0.7896, -1.2880), -Vec3::Z), 0.0129, 0.0080);
    tab(m, -1.1200, 0.8640, 1.0);
    tab(m, -1.2350, 0.8560, 1.0);
}

/// Folded tab from a box in the bay up to the wall of the rail.
fn tab(m: &mut MeshBuffer, z: f32, y: f32, side: f32) {
    let s = BLACK.with(M::HardwareBlackOxide);
    let h = (ledge(z) - 0.0950 - y).max(0.0440);
    let p = [v(WALL_X - 0.0400, y, z), v(WALL_X - 0.0030, y, z), v(WALL_X - 0.0030, y + h, z)].map(|p| v(p.x * side, p.y, p.z));
    sweep(m, s, &bend(&p, 0.006, 3), &rect(0.0240, 0.0030, 0.0008), Vec3::Z.cross(p[1] - p[0]).normalize());
    screw(m, v((WALL_X - 0.0044) * side, y + h - 0.0110, z), -Vec3::X * side);
}

/// Battery box on the right with its label and the cable across the lid.
fn battery(m: &mut MeshBuffer) {
    let at = Mat4::from_translation(v(-0.5300, 0.7400, -1.0600)) * Mat4::from_rotation_z(0.05);
    bevel_box(m, BLACK, at, Vec3::new(0.1180, 0.1200, 0.3300), 0.0060);
    bevel_box(m, BLACK, at * Mat4::from_translation(v(0.0, 0.0620, 0.0)), Vec3::new(0.1240, 0.0200, 0.3360), 0.0050);
    let lid = at * Mat4::from_translation(v(0.0, 0.0720, 0.0)) * Mat4::from_rotation_x(-PI * 0.5) * Mat4::from_rotation_z(PI);
    bevel_box(m, BLACK.with(M::PlaqueSilver), shift(lid, -0.0060, 0.0000, 0.0002), Vec3::new(0.0820, 0.1120, 0.0012), 0.0004);
    let ink = BLACK.with(M::PlaqueInk);
    let face = shift(lid, -0.0060, 0.0000, 0.0008);
    let line = |h: f32| TextStyle { weight: 0.18, tracking: 0.14, ..TextStyle::block(h, 0.0002) };
    text(m, ink, shift(face, 0.0, 0.0400, 0.0), "12V 70AH", &line(0.0066));
    text(m, ink, shift(face, 0.0, -0.0480, 0.0), "SERVIZIO", &line(0.0044));
    for i in 0..5 {
        bevel_box(m, ink, shift(face, -0.0060 * (i % 2) as f32, 0.0220 - 0.0125 * i as f32, 0.0), Vec3::new(0.0620 - 0.0120 * (i % 2) as f32, 0.0022, 0.0006), 0.0001);
    }
    for (x, z) in [(-0.0500, -0.1550), (0.0500, -0.1550), (-0.0500, 0.1550), (0.0500, 0.1550)] {
        socket_bolt(m, BLACK.with(M::HardwareBlackOxide), shift(lid, x, z, -0.0002), 0.0036);
    }
    // Taped main cable from the bulkhead along the rail, over the lid and into the tail end of the
    // box, with a barcode flag.
    let cable = [v(-0.4860, 0.9850, -0.5820), v(-0.4860, 0.9790, -0.6200), v(-0.4880, 0.9600, -0.7600), v(-0.4870, 0.9360, -0.9200), v(-0.4810, 0.9000, -1.0300), v(-0.4780, 0.8660, -1.1000), v(-0.4860, 0.8420, -1.1600), v(-0.4760, 0.8320, -1.2150), v(-0.4900, 0.8220, -1.2480), v(-0.5160, 0.7920, -1.2620), v(-0.5320, 0.7580, -1.2500), v(-0.5360, 0.7480, -1.2060)];
    super::harness::taped(m, BLACK.with(M::HoseRubber), &cable, 0.0085);
    let flag = frame(v(-0.4700, 0.8480, -1.2000), v(0.30, 0.80, -0.52).normalize(), v(-0.6, 0.5, 0.4));
    super::dressing::tag(m, BLACK.with(M::PlaqueSilver), flag, v2(0.0260, 0.0440));
    for (z, y) in [(-0.9600, 0.8145), (-1.1500, 0.8145)] {
        tab(m, z, y, -1.0);
    }
}

/// Crossmember that closes the bay under the tail panel.
const TAIL_Z: f32 = -1.8450;
/// Foot of the oil filler's neck.
pub const OIL_NECK: Vec3 = v(-0.2160, 0.7570, -1.6720);

/// Silver brace from the end of the cross beam inwards to the tail crossmember, and the loom beside it.
fn tail_corner(m: &mut MeshBuffer) {
    let silver = BLACK.with(M::AluminumMachined);
    // Bolted to the shelf behind the lug.
    let (a, b) = (super::brace::BRACE_EYE + v(0.0040, -0.0052, -0.0380), v(0.1560, 0.7760, -1.6640));
    let d = (b - a).normalize();
    let up = Vec3::Y;
    // Round bar with flattened ends.
    let n = 16;
    let bar: Vec<Vec3> = (0..=n).map(|i| a - d * 0.0140 + (b - a + d * 0.0280) * (i as f32 / n as f32)).collect();
    sweep_scaled(m, silver, &bar, &circle(Vec2::ZERO, 0.0095, 24), up, |t| {
        let k = ((t.min(1.0 - t) - 0.10) / 0.08).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        v2(1.0 + 0.55 * (1.0 - k), 1.0 - 0.68 * (1.0 - k))
    });
    for p in [a, b] {
        hex_bolt(m, BLACK.with(M::HardwareZinc), axis(p + Vec3::Y * 0.0026, Vec3::Y), 0.0170, true);
    }
    // Clip nut under the tail end, and the arm that ties it to the crossmember.
    pin(m, BLACK.with(M::HardwareBlackOxide), axis(b - Vec3::Y * 0.0140, Vec3::Y), 0.0130, 0.0130, 0.0015, 24);
    let arm = [b + v(0.0, -0.0160, 0.0180), b + v(0.0, -0.0160, -0.0500), v(b.x, 0.7568, TAIL_Z - 0.0110)];
    sweep(m, BLACK.with(M::HardwareBlackOxide), &bend(&arm, 0.0300, 4), &rect(0.0300, 0.0060, 0.0015), Vec3::Y);
    hex_bolt(m, BLACK.with(M::HardwareZinc), axis(v(b.x, 0.7596, TAIL_Z - 0.0010), Vec3::Y), 0.0100, true);
    let loom = [v(0.4900, 0.8000, -1.5400), v(0.5200, 0.7700, -1.5900), v(0.5100, 0.7580, -1.6500), v(0.4780, 0.7450, -1.7200), v(0.4560, 0.7270, -1.7900), v(0.4500, 0.7200, TAIL_Z)];
    conduit(m, BLACK.with(M::HoseRubber), &loom, 0.0110);
}

fn tail(m: &mut MeshBuffer) {
    // Folded sheet beam between the ends of the rails.
    let row = |x: f32| [(0.0140, 0.6900), (0.0140, 0.7360), (0.0060, 0.7540), (-0.0220, 0.7540), (-0.0300, 0.7360), (-0.0300, 0.6900)].map(|(z, y)| v(x, y, TAIL_Z + z)).to_vec();
    solid(m, BLACK, &[row(-0.514), row(-0.300), row(0.300), row(0.514)], Facets::new(0.0060, 0.0100).step(0.08));
    // Black funnel that leads the air of the dorsal duct into the bay: a trough whose walls spread and
    // rise towards the engine. Z, half width and height of the rim, half width of the floor.
    let funnel = [(-1.6020, 0.1360, 0.8840, 0.0880), (-1.6240, 0.1340, 0.8860, 0.0820), (-1.6700, 0.0860, 0.8480, 0.0620), (-1.7300, 0.0760, 0.8360, 0.0580), (-1.7720, 0.0750, 0.8320, 0.0580)];
    let rows: Vec<Vec<Vec3>> = funnel.iter().map(|&(z, w, y, f)| ring_at(&[(-w - 0.0060, y - 0.0040), (-w, y), (-f, 0.7980), (f, 0.7980), (w, y), (w + 0.0060, y - 0.0040)], z)).collect();
    panel(m, BLACK, &rows, Facets::new(0.0100, 0.0140).step(0.03), 0.0040, Vec3::Y);
    for x in [-0.0400, 0.0400] {
        screw(m, v(x, 0.7983, -1.7450), Vec3::Y);
        // Strip under the floor, back to the crossmember below the channel of the wing's flap.
        sweep(m, BLACK, &[v(x, 0.7925, -1.7300), v(x, 0.7925, TAIL_Z - 0.0060)], &rect(0.0200, 0.0034, 0.0010), Vec3::Y);
        pin(m, BLACK, axis(v(x, 0.7520, TAIL_Z + 0.0050), Vec3::Y), 0.0080, 0.0395, 0.0010, 16);
    }
    // Oil filler on a strap from the crossmember.
    let neck = OIL_NECK;
    let pipe_profile = [(v2(0.0, 0.0), 0.0), (v2(0.0240, 0.0), 0.002), (v2(0.0240, 0.0520), 0.002), (v2(0.0300, 0.0580), 0.002), (v2(0.0300, 0.0680), 0.001), (v2(0.0, 0.0680), 0.0)];
    lathe(m, BLACK, axis(neck, Vec3::Y), &fillet(&pipe_profile, 3, false), ROUND_LARGE);
    filler_cap(m, frame(neck + Vec3::Y * 0.0670, Vec3::Y, v(0.4, 0.0, -0.9)), PART);
    let strap = [neck + v(0.0, 0.0140, -0.0220), v(neck.x, 0.7660, -1.7600), v(neck.x, 0.7558, TAIL_Z - 0.0180)];
    sweep(m, BLACK.with(M::HardwareBlackOxide), &bend(&strap, 0.0200, 3), &rect(0.0260, 0.0040, 0.0010), Vec3::Y);
    hex_bolt(m, BLACK.with(M::HardwareZinc), axis(v(neck.x, 0.7576, TAIL_Z - 0.0060), Vec3::Y), 0.0080, true);
}

/// Beaded aluminium tray under engine and exhaust, so that nothing shows the floor through the bay.
fn undertray(m: &mut MeshBuffer) {
    let s = Surf::new(M::AluminumCast, PART);
    let mut rows = Vec::new();
    let line = |y: f32, z: f32| -> Vec<Vec3> { [-0.640, -0.622, -0.300, 0.0, 0.300, 0.622, 0.640].iter().enumerate().map(|(i, &x)| v(x, if i == 0 || i == 6 { y + 0.010 } else { y }, z)).collect() };
    rows.push(line(0.1400, -0.6194));
    for i in 0..8 {
        let z = -0.700 - i as f32 * 0.115;
        rows.extend([line(0.1400, z), line(0.1360, z - 0.008), line(0.1360, z - 0.030), line(0.1400, z - 0.038)]);
    }
    rows.push(line(0.1400, -1.640));
    // Rises to meet the diffuser.
    rows.push(line(0.1700, -1.790));
    panel(m, s, &rows, Facets::new(0.006, 0.004), 0.0020, Vec3::Y);
}
