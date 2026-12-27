//! Lining of the tub: floor, mats, tunnel, sills, pillars and rear wall.
//!
//! Places and profiles stand here at the top. They are read off photographs with the console, the disc drive (a
//! standard slot, 182 x 53 mm) and the floor as rulers: good to about 15 mm along the car, better across.
use super::console::{armrest, deck_height, gear_frame, gear_plate, REST};
use super::cut::{inlay, punch, Inlay};
use super::kit::*;
use super::stitch::{seam, Kind};
use crate::hardware::*;
use crate::{door_opening as opening, monocoque, MeshBuffer};
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

/// Suede side of the tunnel, and the bare floor.
const TUNNEL_X: f32 = 0.1690;
const FLOOR_Y: f32 = 0.1720;
/// Rounded upper edge of the carbon behind the nose of the armrest.
const SHOULDER_Y: f32 = 0.4450;
/// Carbon side of the tunnel: Z, and X at its top, at Y 0.300, at Y 0.205 and at the floor. Beside the seat it is drawn in
/// between the seat's shell and the gearbox, 3 mm from each; towards the front it flares out.
const CARBON: [[f32; 5]; 7] = [
    [-0.5600, 0.1652, 0.1652, 0.1652, 0.1802], [-0.4000, 0.1652, 0.1652, 0.1652, 0.1802], [-0.2900, 0.1285, 0.1375, 0.1425, 0.1802],
    [0.3700, 0.1285, 0.1375, 0.1425, 0.1802], [0.4400, 0.1630, 0.1660, 0.1760, 0.2050], [0.5200, 0.1652, 0.1764, 0.2140, 0.2500], [0.9200, 0.1652, 0.1764, 0.2140, 0.2500],
];
/// Lower edge of the suede ahead of the armrest: Z, height.
const SUEDE_FOOT: [[f32; 2]; 7] = [[0.0000, 0.4050], [0.3400, 0.3970], [0.4200, 0.3920], [0.6000, 0.3720], [0.7000, 0.3720], [0.7550, 0.3900], [0.9200, 0.4020]];
/// Pocket on the tunnel, from its rear end forwards: Z, height of the cord, of the ridge and of the upper
/// edge on the suede, how far it stands out.
const POCKET: [[f32; 5]; 11] = [
    [0.3650, 0.4030, 0.4060, 0.4100, 0.0040], [0.3740, 0.4000, 0.4090, 0.4150, 0.0140], [0.3930, 0.3905, 0.4090, 0.4220, 0.0230], [0.4270, 0.3730, 0.4080, 0.4250, 0.0280], [0.5000, 0.3390, 0.4070, 0.4255, 0.0300], [0.5880, 0.3205, 0.4070, 0.4255, 0.0300],
    [0.6890, 0.3120, 0.4065, 0.4250, 0.0290], [0.7110, 0.3280, 0.4060, 0.4240, 0.0270], [0.7350, 0.3560, 0.4040, 0.4210, 0.0210], [0.7480, 0.3720, 0.3960, 0.4110, 0.0120], [0.7550, 0.3780, 0.3810, 0.3870, 0.0040],
];
/// Disc drive on the driver's side: middle, width and height, how far its face lies out of the suede.
const DRIVE_Z: f32 = 0.5670;
const DRIVE_Y: f32 = 0.4760;
const DRIVE: [f32; 2] = [0.1830, 0.0540];
const DRIVE_FACE: f32 = -0.0012;
/// Sockets on the passenger's side: Z, height, length. Solved from `01_dashboard_p_is7qzLuFM_0308`.
const SOCKETS: [(f32, f32, f32); 2] = [(0.7108, 0.4540, 0.0390), (0.7680, 0.4625, 0.0570)];
/// Side of the armrest, from the bulkhead to the tip of its nose: Z, height at the cord, half width there,
/// height of the lower edge, how far out it bulges.
/// Beside the backrest there is no room for its belly.
const BOLSTER: [[f32; 5]; 13] = [
    [-0.5480, 0.4790, 0.0810, 0.4400, 0.1640], [-0.4000, 0.4770, 0.0810, 0.4400, 0.1650], [-0.2900, 0.4750, 0.0810, 0.4420, 0.1325], [-0.1200, 0.4710, 0.0810, 0.4420, 0.1325], [-0.0500, 0.4690, 0.0810, 0.4420, 0.1360], [0.0000, 0.4685, 0.0810, 0.4410, 0.1560], [0.0600, 0.4680, 0.0810, 0.4380, 0.1740],
    [0.1200, 0.4670, 0.0810, 0.4180, 0.1830], [0.1780, 0.4660, 0.0805, 0.4030, 0.1860], [0.2280, 0.4620, 0.0950, 0.3990, 0.1850], [0.2750, 0.4560, 0.1300, 0.4120, 0.1810], [0.3150, 0.4510, 0.1580, 0.4340, 0.1750], [0.3400, 0.4480, 0.1640, 0.4420, 0.1690],
];
/// Leather of the armrest: Z, half width at the cords. Solved from `04_center_console_p_is7qzLuFM_0302` and
/// `07_seats_t8H2iQAirOs_0216`: the cords stand 2.2 times as far apart as the letters R and M on the gear keys.
const ARMREST_HALF: [[f32; 2]; 3] = [[-0.5500, 0.0800], [0.1300, 0.0800], [REST, 0.0790]];
/// Tray in the armrest, from the same photographs: half of its edge (half width, Z, radius) and its floor (Z, depth). In
/// front it is open, there the gear keys stand in it, and the leather beside it ends in slanted tips: from the tray (`TIP_IN`)
/// out to the cord (`TIP_OUT`).
const TRAY: [(f32, f32, f32); 2] = [(0.0320, 0.0080, 0.018), (0.0375, 0.1820, 0.014)];
const TRAY_FLOOR: [[f32; 2]; 3] = [[0.0000, 0.0110], [0.0600, 0.0150], [0.1900, 0.0210]];
const TIP_IN: Vec2 = Vec2::new(0.0300, 0.1780);
const TIP_OUT: Vec2 = Vec2::new(0.0780, 0.2106);

/// Top of the sill behind the door opening by Z. From there on the lining follows `door_opening`.
const SILL_TOP: [[f32; 2]; 3] = [[-0.560, 0.420], [-0.460, 0.402], [-0.100, opening::TUB_TOP]];
/// Switches of the seat in the sill: middle, length and width. The pad is wider beside them.
const SWITCH: [f32; 2] = [0.7560 - opening::shift(0.2850), 0.2850];
const SWITCH_SIZE: [f32; 2] = [0.1500, 0.0270];
const SILL_BULGE: [[f32; 2]; 4] = [[0.1450, 0.0], [0.2050, 0.0210], [0.3750, 0.0210], [0.4350, 0.0]];

/// Mats (x, z, radius of the corner): the driver's lies round the block of the accelerator, the passenger's ends at the kick
/// plate. Their outer front corner follows the slanted wall.
const DRIVER_MAT: [[f32; 3]; 7] = [
    [0.2540, 0.4600, 0.024], [0.7000, 0.4600, 0.024], [0.7000, 0.8830, 0.024], [0.6100, 0.9420, 0.024], [0.3960, 0.9420, 0.010], [0.3960, 0.8860, 0.008], [0.2540, 0.8860, 0.010],
];
const PASSENGER_MAT: [[f32; 3]; 5] = [[0.2540, 0.4600, 0.024], [0.7000, 0.4600, 0.024], [0.7000, 0.8780, 0.024], [0.6320, 0.9230, 0.024], [0.2540, 0.9230, 0.024]];
const MAT_TOP: f32 = 0.0062;
/// Pattern of the mats (x, z), solved from photographs of three cars, which agree within 2 mm: arms of a star, step to
/// the next star of its row, step to the next row but one, and the place of the stars that are turned by half a turn. The
/// scale comes from the cameras of these photographs, which were solved from other parts of the cabin.
const STAR: [Vec2; 3] = [v2(0.0, 0.0505), v2(-0.0506, -0.0137), v2(0.0600, -0.0468)];
const STAR_STEP: [Vec2; 2] = [v2(-0.0819, -0.0354), v2(0.0, -0.2131)];
const STAR_TURNED: Vec2 = v2(-0.0188, -0.1212);
/// Half width of an arm at the middle of the star and at its end.
const STAR_ARM: [f32; 2] = [0.0046, 0.0024];
/// One star, and the two fasteners.
const STAR_AT: Vec2 = v2(0.3209, 0.7940);
const MAT_PINS: [Vec2; 2] = [v2(0.2790, 0.8600), v2(0.6330, 0.8490)];

/// Roof side member of the tub (`monocoque::roof_side`), from the hinge pillar over the door to the rear.
const MEMBER: [Vec3; 11] = [
    v(0.7120, 0.6400, 0.9050), v(0.7020, 0.7300, 0.9150), v(0.6700, 0.8350, 0.8250), v(0.6140, 0.9500, 0.6300), v(0.5620, 1.0350, 0.4400), v(0.5420, 1.0680, 0.2200), v(0.5360, 1.0740, -0.0400), v(0.5410, 1.0610, -0.3000), v(0.5160, 1.0180, -0.5000), v(0.5060, 0.9500, -0.5850), v(0.5270, 0.8360, -0.5895),
];
/// Trim of the windscreen pillar, solved from four photographs of several cars, which agree within 8 mm: its edge on the
/// windscreen at Z 0.76 (x, height), and how both change per metre forwards.
const SCREEN: [f32; 4] = [0.5800, 1.0140, 0.0750, -0.4300];
/// Our windscreen from below at x 0.6: height at Z 0.80 and change per metre forwards. The trim stays under it.
const GLASS: [f32; 2] = [0.9857, -0.3300];
/// Upper edge of the corner window at Z 0.80 (x, height) and its change per metre forwards: five photographs, 5 mm.
const WINDOW: [f32; 4] = [0.6950, 0.9130, 0.2000, -0.4350];
/// Top of the dash, under which the trim runs in.
const DASH_Y: f32 = 0.7560;
const PILLAR: [Vec3; 5] = [v(0.5340, 1.0480, -0.3400), v(0.5700, 0.9200, -0.4300), v(0.6280, 0.7200, -0.5250), v(0.6520, 0.5200, -0.5650), v(0.6600, 0.3900, -0.5700)];
const REAR_Z: f32 = -0.5480;
/// Ledge under the rear window: upper and lower edge, how far it comes forward.
const LEDGE: [f32; 3] = [0.8420, 0.7980, 0.0240];
/// Panel between the seats, from a photograph: x, height, radius of the corner; and how thick it is.
const PANEL: [[f32; 3]; 4] = [[-0.2100, 0.5000, 0.020], [0.2100, 0.5000, 0.020], [0.1800, 0.7720, 0.022], [-0.1800, 0.7720, 0.022]];
const PANEL_MID: Vec2 = v2(0.0, 0.6360);
const PANEL_OUT: f32 = 0.0110;

pub fn build(m: &mut MeshBuffer) {
    let mut half = MeshBuffer::default();
    floor(&mut half);
    sill(&mut half);
    pillars(&mut half);
    both(m, &half);
    mats(m);
    let mut over_gearbox = MeshBuffer::default();
    tunnel(&mut over_gearbox);
    over_gearbox.set_part(svj_core::PartId::TunnelTrim);
    m.append(&over_gearbox, Mat4::IDENTITY);
    rear_wall(m);
}

fn floor(m: &mut MeshBuffer) {
    // Bare carbon, as in the photographs, flat up to the pedals, then up the toe board and the front wall.
    // Towards the door the wall slants back with the tub's.
    let row = |x: f32, near: f32| [(-0.5450, 0.1720, 0.0), (0.3000, 0.1720, 0.10), (0.9530 - near, 0.1722, 0.020), (0.9960 - near, 0.2437, 0.030), (1.0040 - near, 0.3400, 0.05), (1.0040 - near, 0.4600, 0.05), (1.0040 - near, 0.6400, 0.0)].map(|(z, y, r)| (v(x, y, z), r)).to_vec();
    let steps = [0.1660, 0.3000, 0.4400, 0.5400, 0.5860, 0.5940, 0.6020, 0.6100, 0.6180, 0.6260, 0.6340, 0.6600, 0.7000, 0.7300, 0.7480, 0.7560];
    // The corner between the two walls is round.
    let near = |x: f32| 1.0100 - (-3i32..=3).map(|k| monocoque::front_wall(x + 0.0070 * k as f32)).sum::<f32>() / 7.0;
    let g = net(&steps.map(|x| row(x, near(x))), false, 0.060, 1);
    lining(m, surf(M::MonocoqueCarbonMatte), &g, 0.0050, v(0.0, 1.0, -0.4));
}

/// Mats of short pile with a thin edge and three-armed stars cut deep into it, and two fasteners in the front corners.
fn mats(m: &mut MeshBuffer) {
    let corners = |p: &[[f32; 3]]| p.iter().map(|q| (v2(q[0], -q[1]), q[2])).collect::<Vec<_>>();
    let driver = part(|m| mat(m, &corners(&DRIVER_MAT)));
    let passenger = part(|m| mat(m, &corners(&PASSENGER_MAT)));
    m.append(&driver, Mat4::IDENTITY);
    m.append(&passenger, Mat4::from_scale(v(-1.0, 1.0, 1.0)));
}

/// Is the point inside the outline?
fn within(o: &[Vec2], p: Vec2) -> bool {
    (0..o.len()).filter(|&i| { let (a, b) = (o[i], o[(i + 1) % o.len()]); (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) }).count() % 2 == 1
}

fn mat(m: &mut MeshBuffer, corners: &[(Vec2, f32)]) {
    // Local x runs across the car, y towards the tail.
    let f = Mat4::from_cols(Vec3::X.extend(0.0), (-Vec3::Z).extend(0.0), Vec3::Y.extend(0.0), v(0.0, FLOOR_Y + 0.0014, 0.0).extend(1.0));
    let turned = |p: Vec<Vec2>| -> Vec<Vec2> { if area(&p) < 0.0 { p.into_iter().rev().collect() } else { p } };
    let o = turned(fillet(corners, 6, true));
    // Dark grooves and a black edge, as in the grey 2021 coupe (`..._p_is7qzLuFM_0314`); other cars have both in colour.
    let (pile, yarn, groove) = (surf(M::CarpetBlack), surf(M::SeatbeltWebbing), surf(M::PlaqueInk));
    let back = f.inverse();
    let mut top = part(|m| extrude(m, pile, f, &offset(&o, -0.0022), &[], MAT_TOP, 0.0));
    extrude(m, yarn, f, &o, &[offset(&o, -0.0032)], MAT_TOP + 0.0010, 0.0010);
    let field = offset(&o, -0.0100);
    let local = |p: Vec2| v2(p.x, -p.y);
    let place = |p: Vec2| v2(p.x, -p.y);
    let pins = MAT_PINS.map(place);
    for (i, j, half) in (-6i32..=6).flat_map(|i| (-4i32..=4).flat_map(move |j| [(i, j, 1.0f32), (i, j, -1.0)])) {
        let c = place(STAR_AT + STAR_STEP[0] * i as f32 + STAR_STEP[1] * j as f32 + if half < 0.0 { STAR_TURNED } else { Vec2::ZERO });
        if !within(&field, c) {
            continue;
        }
        // Arms that would run off the mat or under a fastener are cut short.
        let clear = |e: Vec2| pins.iter().all(|p| p.distance(c + (e - c) * ((*p - c).dot(e - c) / (e - c).length_squared()).clamp(0.0, 1.0)) > 0.0180);
        let fits = |e: Vec2| within(&field, e) && clear(e);
        let arms = STAR.map(|a| { let a = local(a) * half; [1.0f32, 0.85, 0.7, 0.55, 0.4, 0.25].into_iter().map(|k| a * k).find(|a| fits(c + *a)).map(|e| (e, a.length())) });
        let [Some(p), Some(q), Some(r)] = arms else { continue };
        let arms = [p, q, r];
        // Where two neighbouring arms meet, and the end of an arm.
        let joint = |k: usize| { let (a, b) = (arms[k].0.normalize(), arms[(k + 1) % 3].0.normalize()); let mid = (a + b).normalize(); c + mid * STAR_ARM[0] / mid.perp_dot(a).abs() };
        let tip = |k: usize| { let (e, whole) = arms[k]; let w = e.normalize().perp() * mix(STAR_ARM[0], STAR_ARM[1], e.length() / whole); [c + e - w, c + e + w] };
        let order = if arms[0].0.perp_dot(arms[1].0) > 0.0 { [0, 1, 2] } else { [0, 2, 1] };
        let between = |a: usize, b: usize| if (a + 1) % 3 == b { joint(a) } else { joint(b) };
        for k in 0..3 {
            let (a, b, d) = (order[(k + 2) % 3], order[k], order[(k + 1) % 3]);
            let [e, g] = tip(b);
            punch(&mut top, shift(f, 0.0, 0.0, MAT_TOP), &turned(vec![c, between(a, b), e, g, between(b, d)]), 0.0010);
        }
        let star = turned((0..3).flat_map(|k| { let [e, g] = tip(order[k]); [e, g, between(order[k], order[(k + 1) % 3])] }).collect());
        // A sliver can survive where the three cuts meet.
        let kept = top.indices.chunks_exact(3).filter(|t| {
            let q = back.transform_point3(t.iter().map(|&i| top.vertices[i as usize].pos()).sum::<Vec3>() / 3.0);
            q.z < MAT_TOP * 0.5 || !within(&star, q.truncate())
        });
        top.indices = kept.flatten().copied().collect();
        // Walls and bottom of the groove.
        extrude(m, pile, shift(f, 0.0, 0.0, 0.0002), &offset(&star, 0.0008), &[star.clone()], MAT_TOP - 0.0004, 0.0);
        extrude(m, groove, shift(f, 0.0, 0.0, 0.0007), &offset(&star, 0.0004), &[], MAT_TOP - 0.0046, 0.0);
    }
    for p in pins {
        let g = shift(f, p.x, p.y, MAT_TOP - 0.0004);
        ring(m, surf(M::SatinBlackPlastic), g, 0.0100, 0.0128, 0.0014, 0.0005, 40);
        pin(m, surf(M::AluminumMachined), g, 0.0098, 0.0022, 0.0007, 40);
        bevel_box(m, surf(M::MatteBlackCavity), shift(g, 0.0, 0.0, 0.0021), v(0.0150, 0.0018, 0.0004), 0.0);
    }
    m.append(&top, Mat4::IDENTITY);
}

/// Lining over the inner sill: suede over foam up to a crossed seam, wider beside the seat's switches.
fn sill(m: &mut MeshBuffer) {
    let wall = |z: f32| opening::inner(z, 2.0);
    // Behind the door the lining ends on the pillar's panel, further in.
    let lap = |z: f32| mix(0.0580, opening::SEAM_X + opening::LAP - opening::INNER_X, ((z + 0.330) / 0.180).clamp(0.0, 1.0));
    let behind = |z: f32| opening::Place { at: v2(z, lookup(&SILL_TOP, z, 1) + opening::TUB), out: v2(0.0, -1.0) };
    let mut places: Vec<opening::Place> = steps(-0.560, -0.130, 0.030).into_iter().map(behind).collect();
    places.extend(opening::places(&steps(-0.100, 0.620, 0.024), 12, 5));
    // It ends in the corner of floor and front wall.
    let (front, foot) = (monocoque::front_wall(opening::INNER_X - 0.0125) - 0.0050, FLOOR_Y + 0.0050);
    places.push(opening::towards(front, foot));
    places.sort_by(|a, b| (a.at.x + a.at.y).total_cmp(&(b.at.x + b.at.y)));
    let mut lining = part(|m| {
        let rows: Vec<Vec<Corner>> = places
            .iter()
            .map(|q| {
                let (end, b) = (q.reach(front, foot), soft(&SILL_BULGE, q.at.x, 1, 0.014) * f32::from(q.at.x < 0.55));
                let wide = lap(q.at.x);
                let down = |k: f32| mix(opening::TUB, end, k);
                [
                    (-0.0400, end, 0.0), (-0.0230, down(0.84), 0.030), (-0.0125 - b * 0.5, down(0.52), 0.050), (-0.0050 - b, down(0.13), 0.026), (-0.0010 - b, 0.0032, 0.009),
                    (0.0130, -0.0002, 0.010), (wide - 0.0040, -0.0010, 0.003), (wide, 0.0032, 0.0),
                ]
                .map(|(x, d, r)| {
                    let p = q.p(0.0, d);
                    (v(wall(p.z) + x - opening::lean(p.y), p.y, p.z), r)
                })
                .to_vec()
            })
            .collect();
        lining(m, surf(M::AlcantaraBlack), &net(&rows, false, 0.022, 1), 0.0036, v(-0.6, 0.8, -0.2));
    });
    // The seam follows the edge, along the sill, up the front and round behind the seat.
    let stitched: Vec<Vec3> = places.iter().filter(|q| q.at.x > -0.400 && q.at.y < 0.640).map(|q| { let p = q.p(0.0, -0.0004); v(wall(p.z) + lap(p.z) - opening::LAP - opening::lean(p.y), p.y, p.z) }).collect();
    let skin = Skin::new(&lining, v(0.0, -0.75, 0.66));
    seam(m, &skin, &skin.trace(&curve(&stitched), 0.006), Kind::Cross, Some([M::AlcantaraBlack, M::AlcantaraBlack]));
    let top = Skin::new(&lining, -Vec3::Y);
    if let Some(c) = top.on(v(SWITCH[0], 1.2, SWITCH[1])) {
        // Local x runs along the sill to the rear.
        let y = c.n.cross(-opening::along(SWITCH[1])).normalize();
        seat_switches(m, &mut lining, frame(c.p, c.n, y));
    }
    m.append(&lining, Mat4::IDENTITY);
}

/// Plate with the switches of the seat: a lit line, a square key and a long polished paddle over an open well.
fn seat_switches(m: &mut MeshBuffer, lining: &mut MeshBuffer, at: Mat4) {
    let black = surf(M::InteriorPlastic);
    let (l, w) = (SWITCH_SIZE[0] * 0.5, SWITCH_SIZE[1] * 0.5);
    // Cut off at an angle at the front.
    let o = rounded(&[v2(-l + 0.0050, -w), v2(l - 0.0040, -w), v2(l, -w + 0.0060), v2(l, w), v2(-l + 0.0100, w), v2(-l, w - 0.0110)], 0.0040, 4);
    inlay(lining, &Inlay { at, outline: &o, gap: 0.0007, lip: surf(M::AlcantaraBlack), wall: 0.0026, depth: 0.0068 });
    let mut plate = part(|m| extrude(m, black, shift(at, 0.0, 0.0, -0.0065), &offset(&o, -0.0007), &[], 0.0075, 0.0008));
    let face = shift(at, 0.0, 0.0, 0.0010);
    let bed = rounded(&[v2(-0.0480, -0.0098), v2(l - 0.0062, -0.0098), v2(l - 0.0062, 0.0098), v2(-0.0480, 0.0098)], 0.0024, 4);
    inlay(&mut plate, &Inlay { at: face, outline: &bed, gap: -0.0010, lip: black, wall: 0.0008, depth: 0.0059 });
    m.append(&plate, Mat4::IDENTITY);
    // Raised rim round the well.
    extrude(m, black, shift(face, 0.0, 0.0, -0.0004), &offset(&bed, 0.0016), &[offset(&bed, 0.0001)], 0.0010, 0.0004);
    bevel_box(m, surf(M::BacklitLegend), shift(face, -0.0590, 0.0, -0.0001), v(0.0036, 0.0190, 0.0004), 0.0001);
    let key = rounded(&rect(0.0190, 0.0176, 0.0), 0.0012, 3);
    extrude(m, surf(M::SatinBlackPlastic), shift(face, -0.0372, 0.0, -0.0060) * Mat4::from_rotation_y(-0.05), &key, &[], 0.0058, 0.0008);
    bevel_box(m, surf(M::BacklitLegend), shift(face, -0.0366, 0.0, 0.0000), v(0.0032, 0.0104, 0.0005), 0.0002);
    // The paddle rises towards the rear, where a finger goes under it.
    let paddle = rounded(&[v2(-0.0390, -0.0084), v2(0.0400, -0.0084), v2(0.0400, 0.0084), v2(-0.0390, 0.0084)], 0.0014, 3);
    extrude(m, surf(M::AluminumMachined), shift(face, 0.0140, 0.0, -0.0046) * Mat4::from_rotation_y(-0.045), &paddle, &[], 0.0042, 0.0010);
}

/// Covers on the roof frame of the tub: a trim section drawn along the same line.
fn pillars(m: &mut MeshBuffer) {
    // Local x runs in and up towards the roof, y out through the skin: only the cabin face stands proud,
    // the others stay inside the frame.
    let cover = |t: f32, w: f32| rounded(&[v2(-w * 0.5 + 0.0030, -t * 0.5 - 0.0130), v2(w * 0.5 - 0.0040, -t * 0.5 - 0.0130), v2(w * 0.5 - 0.0040, t * 0.5 - 0.0140), v2(-w * 0.5 + 0.0030, t * 0.5 - 0.0140)], 0.0110, 5);
    let line = spline(&MEMBER[4..], 8);
    // `sweep` puts profile x along up × tangent; the frame's own profile is symmetrical, this one is not.
    let t0 = (line[1] - line[0]).normalize();
    let up = v(0.75, 0.62, 0.0);
    let b = (up - t0 * up.dot(t0)).normalize();
    let inward = b.cross(t0).dot(-Vec3::X) > 0.0;
    let profile = |p: Vec<Vec2>| -> Vec<Vec2> { if inward { p.iter().rev().map(|q| v2(-q.x, q.y)).collect() } else { p } };
    let mut beside_the_roof = part(|m| {
        sweep(m, surf(M::AlcantaraBlack), &line, &profile(cover(0.0400, 0.0620)), up);
        screen_pillar(m);
        divider(m);
    });
    taut(&mut beside_the_roof);
    m.append(&beside_the_roof, Mat4::IDENTITY);

    // Panel over the pillar behind the door, from the roof down to the sill. It stands free of the wall behind it: its
    // inner edge is hemmed, and the belt runs in behind it (three cars: `07_seats_t8H2iQAirOs_0208`, `_tDWvWZlNAbo_0527`,
    // `10_roof_bulkhead_54nuDI8mXVw_0239`).
    let rows = |edge: bool| -> Vec<Vec<Corner>> {
        PILLAR
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let k = i as f32 / 4.0;
                let y = p.y - if i == 0 { 0.010 } else { 0.0 };
                let wall = REAR_Z - 0.004 + 0.110 * (1.0 - k).powi(3);
                // At its head it stays behind the headrest.
                let (aside, behind) = if i == 0 { (0.020, 0.040) } else { (0.0, 0.0) };
                let (x, z) = (p.x - 0.022 + aside, p.z + 0.058 - behind * 0.5);
                if edge {
                    [(v(x + 0.0030, y, z - 0.0150), 0.0), (v(x, y, z), 0.0050), (v(p.x + 0.052, y, p.z + 0.060), 0.0)].to_vec()
                } else {
                    [(v(p.x - 0.075 - 0.045 * k, y, wall), 0.0), (v(p.x + 0.004, y, wall), 0.0)].to_vec()
                }
            })
            .collect()
    };
    lining(m, surf(M::AlcantaraBlack), &net(&rows(false), false, 0.025, 7), 0.0036, v(-0.4, 0.0, 1.0));
    let panel = part(|m| lining(m, surf(M::AlcantaraBlack), &net(&rows(true), false, 0.025, 7), 0.0030, v(-0.4, 0.0, 1.0)));
    let front = Skin::new(&panel, -Vec3::Z);
    let down: Vec<Vec3> = PILLAR.iter().enumerate().map(|(i, p)| v(p.x - 0.0150 + if i == 0 { 0.020 } else { 0.0 }, p.y - 0.012, 0.5)).collect();
    seam(m, &front, &front.trace(&curve(&down), 0.006), Kind::Single, Some([M::AlcantaraBlack, M::AlcantaraBlack]));
    m.append(&panel, Mat4::IDENTITY);
}

/// Trim of the windscreen pillar: a stuffed bar between the windscreen and the upper edge of the corner window, which
/// stays open below it. It runs forward down into the dash.
fn screen_pillar(m: &mut MeshBuffer) {
    // Sections across the car, (x, y): edge at the windscreen, cabin face (3), lowest point, edge at the door or
    // the window, and up behind the glass (2). Along the window they follow from its edge; from there every point runs in
    // one smooth line up to the roof frame's cover, straight and firm as in `10_roof_bulkhead_t8H2iQAirOs_0251`.
    // At its upper end the trim wraps the end of the roof frame's cover and closes on it with a seam (a photograph:
    // `10_roof_bulkhead_p_is7qzLuFM_0251`); the first section lies inside that cover, and the second stands 1 to 2 mm
    // proud of it: at 7 mm it was a swollen collar.
    const OVER_DOOR: [(f32, [[f32; 2]; 8]); 3] = [
        (0.392, [[0.5542, 1.0589], [0.5413, 1.0546], [0.5275, 1.0400], [0.5473, 1.0116], [0.5516, 1.0108], [0.5662, 1.0211], [0.5722, 1.0314], [0.5688, 1.0452]]),
        (0.402, [[0.5594, 1.0634], [0.5317, 1.0574], [0.5179, 1.0401], [0.5438, 1.0046], [0.5516, 1.0029], [0.5724, 1.0184], [0.5819, 1.0297], [0.5784, 1.0478]]),
        (0.440, [[0.5655, 1.0604], [0.5342, 1.0528], [0.5185, 1.0338], [0.5479, 0.9944], [0.5565, 0.9929], [0.5788, 1.0096], [0.5902, 1.0224], [0.5864, 1.0423]]),
    ];
    let along_window = |z: f32| -> [[f32; 2]; 8] {
        // The lower one of the two lines; they pass into each other without a corner.
        let (a, b) = (SCREEN[1] + SCREEN[3] * (z - 0.760), GLASS[0] + GLASS[1] * (z - 0.800) - 0.0100);
        let glass = (a + b - (a - b).hypot(0.0080)) * 0.5;
        // At the foot of the windscreen it runs out softly onto the dash.
        let end = ((z - 1.230) / 0.080).clamp(0.0, 1.0).powi(2);
        let edge = v2(SCREEN[0] + SCREEN[2] * (z - 0.760) - 0.0250 * end, mix(glass, DASH_Y + 0.012, end));
        // Behind, a rounded corner leads over to the upright.
        let corner = (1.0 - (z - 0.800) / 0.060).clamp(0.0, 1.0).powi(2);
        let window = v2(WINDOW[0] + WINDOW[2] * (z - 0.800), WINDOW[1] + WINDOW[3] * (z - 0.800) - 0.0140 * corner);
        let face = edge - v2(0.0050, 0.0240);
        // The face between them is stuffed a little.
        let stuffed = |k: f32| face.lerp(window, k) - v2(0.0020, 0.0045);
        [edge, face, stuffed(0.36), stuffed(0.74), window - v2(0.0110, 0.0005), window, window + v2(0.0220, 0.0160), window + v2(-0.0080, 0.0300)].map(|p| [p.x, p.y.max(DASH_Y)])
    };
    let mut rings: Vec<(f32, [[f32; 2]; 8])> = OVER_DOOR.to_vec();
    let (from, to) = (OVER_DOOR[2], (0.800, along_window(0.800)));
    let long = to.0 - from.0;
    rings.extend([0.485f32, 0.530, 0.575, 0.620, 0.665, 0.710, 0.755].map(|z| {
        let t = (z - from.0) / long;
        // Both ends keep half of the direction in which the cover and the window go on (per metre).
        let along = |a: Vec2, b: Vec2| {
            let (d0, d1) = ((b - a).lerp(v2(0.200, -0.200) * long, 0.5), (b - a).lerp(v2(0.120, -0.360) * long, 0.5));
            let (u, w) = (t * t * (3.0 - 2.0 * t), t * (1.0 - t));
            a.lerp(b, u) + (d0 * (1.0 - t) - d1 * t) * w
        };
        (z, core::array::from_fn(|i| along(from.1[i].into(), to.1[i].into()).to_array()))
    }));
    rings.extend([0.800f32, 0.850, 0.910, 0.970, 1.030, 1.090, 1.150, 1.200, 1.235, 1.265, 1.290, 1.310].map(|z| (z, along_window(z))));
    let rows: Vec<Vec<Vec3>> = rings.iter().map(|(z, r)| r.iter().map(|p| v(p[0], p[1], *z)).collect()).collect();
    pad(m, &[(0, M::AlcantaraBlack)], &rows, 4, 4, 0.006);
}

/// Padded bar between the corner glass and the door's window. It lies over the rubber seal of the
/// opening and stands on the ledge of the dash.
fn divider(m: &mut MeshBuffer) {
    // Height; place of the seal (x, z); how far the bar reaches inwards and forwards from there. It wraps the upright of
    // the tub, and its foot the tie to the dash as well.
    const SEAL: [[f32; 5]; 8] = [
        [0.728, 0.8330, 0.7740, 0.005, 0.099], [0.742, 0.8291, 0.7729, 0.004, 0.097], [0.7600, 0.8240, 0.7715, 0.003, 0.095], [0.780, 0.8140, 0.7715, 0.005, 0.088], [0.820, 0.7920, 0.7720, 0.007, 0.084], [0.860, 0.7620, 0.7720, 0.010, 0.080], [0.900, 0.7240, 0.7660, 0.013, 0.084], [0.930, 0.6860, 0.7570, 0.020, 0.070],
    ];
    let bar = part(|m| {
        let rows: Vec<Vec<Vec3>> = SEAL
            .iter()
            .map(|&[y, x, z, inner, front]| {
                let glass = 0.851 - 0.74 * (y - 0.770);
                // At the foot the black lip of the door swings past (`body/flank/door.rs`), innermost at X 0.858.
                let outer = (glass - 0.012).min(0.8505 + 0.41 * (y - 0.728));
                [v2(x + 0.006, z - 0.002), v2(x - 0.003, z - 0.001), v2(x - inner * 0.8, z + front * 0.45), v2(x - inner, z + front - 0.010), v2(x + 0.002, z + front), v2(outer, z + front - 0.007), v2(outer, z + 0.012)]
                    .map(|p| v(p.x.min(outer + 0.005), y, p.y))
                    .to_vec()
            })
            .collect();
        pad(m, &[(0, M::AlcantaraBlack)], &rows, 4, 4, 0.004);
    });
    let side = Skin::new(&bar, v(1.0, 0.0, 0.0));
    let hem = [v(0.3, 0.7800, 0.838), v(0.3, 0.7790, 0.860), v(0.3, 0.7790, 0.885)];
    seam(m, &side, &side.trace(&curve(&hem), 0.004), Kind::Single, Some([M::AlcantaraBlack, M::AlcantaraBlack]));
    m.append(&bar, Mat4::IDENTITY);
}

/// Average of a table over `reach` to both sides, so that its bends come out round.
fn soft<const N: usize>(table: &[[f32; N]], z: f32, column: usize, reach: f32) -> f32 {
    (-3i32..=3).map(|k| lookup(table, z + reach * k as f32 / 3.0, column)).sum::<f32>() / 7.0
}

/// Even steps from `a` to `b`, about `step` long.
fn steps(a: f32, b: f32, step: f32) -> Vec<f32> {
    let n = ((b - a).abs() / step).ceil().max(1.0) as usize;
    (0..=n).map(|i| mix(a, b, i as f32 / n as f32)).collect()
}

/// Tunnel between the seats: bare carbon from the floor up, suede above it with a stuffed pocket, and the
/// armrest, whose sides hang over the carbon and run out in a nose beside the console.
fn tunnel(m: &mut MeshBuffer) {
    for side in [1.0f32, -1.0] {
        let mut half = MeshBuffer::default();
        carbon_wall(&mut half);
        suede_wall(&mut half, side > 0.0);
        pocket(&mut half);
        bolster(&mut half);
        m.append(&half, Mat4::from_scale(v(side, 1.0, 1.0)));
    }
    // What can be read must not be mirrored.
    let at = drive_frame();
    for (x, name) in [(-0.0369f32, "SD1"), (0.0338, "SD2")] {
        let st = TextStyle::block(0.0030, 0.0002);
        text(m, surf(M::BacklitLegend), shift(at, x, -0.0136, DRIVE_FACE - 0.0001), name, &st);
    }
    deck(m);
    armrest_top(m);
}

/// Carbon side of the tunnel with a rounded shoulder behind and a fillet onto the floor.
fn carbon_wall(m: &mut MeshBuffer) {
    let rows: Vec<Vec<Corner>> = steps(-0.548, 1.008, 0.046)
        .into_iter()
        .map(|z| {
            // Behind the nose of the armrest the shoulder shows; ahead of it the wall ends under the suede.
            let top = mix(SHOULDER_Y, lookup(&SUEDE_FOOT, z, 1) + 0.0140, ((z - 0.100) / 0.070).clamp(0.0, 1.0));
            let [x, mid, low, foot] = [1, 2, 3, 4].map(|c| soft(&CARBON, z, c, 0.040));
            // Under the suede, which stands further out, the upper edge turns outwards and closes the gap.
            let edge = mix(x - 0.0095, TUNNEL_X - 0.0100, ((z - 0.140) / 0.050).clamp(0.0, 1.0));
            [(edge, top + 0.0022, 0.0), (x, top, 0.009), (mid, 0.3000, 0.060), (low, 0.2050, 0.020), (foot, FLOOR_Y + 0.0012, 0.0)].map(|(x, y, r)| (v(x, y, z), r)).to_vec()
        })
        .collect();
    lining(m, surf(M::CarbonTwillSatin), &net(&rows, false, 0.040, 4), 0.0024, Vec3::X);
}

/// Upper edge of the suede on the tunnel: under the console it rises to meet it, behind it ends at the armrest.
fn wall_top(z: f32) -> f32 {
    let behind = armrest(z.min(REST)) - 0.020;
    let free = mix(behind, deck_height(z.max(REST + 0.070)) - 0.060, ((z - REST) / 0.10).clamp(0.0, 1.0)).min(0.600);
    free.max(soft(&SUEDE_FOOT, z, 1, 0.020) + 0.046)
}

/// Suede panel under the console, with the drive (driver) or the sockets (passenger) let into it.
fn suede_wall(m: &mut MeshBuffer, driver: bool) {
    let mut wall = part(|m| {
        // It begins under the nose of the armrest.
        let rows: Vec<Vec<Corner>> = steps(0.1840, 1.008, 0.023)
            .into_iter()
            .map(|z| {
                let (t, foot) = (wall_top(z), soft(&SUEDE_FOOT, z, 1, 0.020));
                let lean = 0.010 * ((z - REST) / 0.050).clamp(0.0, 1.0);
                // The edge is turned under over a thin foam and stands proud of the carbon.
                let bend = t - 0.012 - (0.018f32).min((t - foot - 0.046).max(0.0));
                [(TUNNEL_X - 0.0030, foot, 0.0), (TUNNEL_X + 0.0008, foot + 0.0006, 0.002), (TUNNEL_X + 0.0018, foot + 0.0100, 0.006), (TUNNEL_X, foot + 0.0280, 0.010), (TUNNEL_X, bend, 0.018), (TUNNEL_X - 0.0150 - lean, t, 0.014), (TUNNEL_X - 0.0450 - lean, t + 0.010, 0.0)].map(|(x, y, r)| (v(x, y, z), r)).to_vec()
            })
            .collect();
        lining(m, surf(M::AlcantaraBlack), &net(&rows, false, 0.030, 1), 0.0036, Vec3::X);
    });
    let suede = surf(M::AlcantaraBlack);
    let black = surf(M::InteriorPlastic);
    if driver {
        let at = drive_frame();
        let hole = rounded(&rect(DRIVE[0], DRIVE[1], 0.0), 0.0030, 4);
        inlay(&mut wall, &Inlay { at, outline: &hole, gap: 0.0012, lip: suede, wall: 0.0032, depth: 0.0115 });
        drive(m, at, &offset(&hole, -0.0012));
    } else {
        // Two blocks that stand out of the suede, one behind the other, each with its symbol tone in tone.
        for (z, y, long) in SOCKETS {
            let at = frame(v(TUNNEL_X, y, z), Vec3::X, Vec3::Y) * Mat4::from_rotation_z(0.074);
            let hole = rounded(&rect(long, 0.0222, 0.0), 0.0014, 3);
            inlay(&mut wall, &Inlay { at, outline: &hole, gap: 0.0005, lip: suede, wall: 0.0032, depth: 0.0115 });
            extrude(m, black, shift(at, 0.0, 0.0, -0.0112), &offset(&hole, -0.0005), &[], 0.0157, 0.0008);
            let mark = long * 0.40;
            for (x, y, size) in [(0.0, -0.0010, v(mark, 0.0011, 0.0004)), (-mark * 0.5 + 0.0006, 0.0016, v(0.0012, 0.0052, 0.0004))] {
                bevel_box(m, surf(M::SatinGreyPlastic), shift(at, x, y, 0.0046), size, 0.0001);
            }
        }
    }
    m.append(&wall, Mat4::IDENTITY);
}

/// Frame on the driver's side of the tunnel: x towards the tail, y up.
fn drive_frame() -> Mat4 {
    frame(v(TUNNEL_X, DRIVE_Y, DRIVE_Z), Vec3::X, Vec3::Y)
}

/// Disc drive: a slot with lit ends, the eject key, and two card slots in a lower panel.
fn drive(m: &mut MeshBuffer, at: Mat4, outline: &[Vec2]) {
    let black = surf(M::InteriorPlastic);
    let face = |x: f32, y: f32| shift(at, x, y, DRIVE_FACE);
    let slab = |w: f32, h: f32, r: f32| rounded(&rect(w, h, 0.0), r, 3);
    let mut box_ = part(|m| extrude(m, black, shift(at, 0.0, 0.0, -0.0112), outline, &[], 0.0112 + DRIVE_FACE, 0.0010));
    let hollow = |m: &mut MeshBuffer, x: f32, y: f32, o: &[Vec2], depth: f32| inlay(m, &Inlay { at: face(x, y), outline: o, gap: -0.0010, lip: black, wall: 0.0006, depth });
    hollow(&mut box_, -0.0018, 0.0148, &slab(0.1200, 0.0028, 0.0010), 0.0060);
    for x in [-0.0369f32, 0.0338] {
        hollow(&mut box_, x, -0.0062, &slab(0.0250, 0.0032, 0.0008), 0.0060);
        for d in [-0.0110f32, 0.0110] {
            bevel_box(m, surf(M::StartButtonLit), shift(face(x, -0.0062), d, 0.0, -0.0010), v(0.0018, 0.0026, 0.0014), 0.0002);
        }
    }
    for x in [-0.0590f32, 0.0554] {
        bevel_box(m, surf(M::StartButtonLit), shift(face(x, 0.0148), 0.0, 0.0, -0.0010), v(0.0030, 0.0024, 0.0014), 0.0002);
    }
    let key = slab(0.0156, 0.0108, 0.0008);
    inlay(&mut box_, &Inlay { at: face(-0.0745, 0.0126), outline: &key, gap: 0.0005, lip: black, wall: 0.0006, depth: 0.0060 });
    extrude(m, surf(M::SatinBlackPlastic), shift(face(-0.0745, 0.0126), 0.0, 0.0, -0.0058), &offset(&key, -0.0005), &[], 0.0064, 0.0005);
    extrude(m, surf(M::StartButtonLit), shift(face(-0.0745, 0.0130), 0.0, 0.0, 0.0005), &[v2(-0.0014, -0.0006), v2(0.0014, -0.0006), v2(0.0, 0.0016)], &[], 0.0002, 0.0);
    // Ledge over the card slots and the bar under the disc slot.
    extrude(m, black, face(0.0, 0.0040), &slab(0.1660, 0.0030, 0.0012), &[], 0.0012, 0.0008);
    extrude(m, black, face(-0.0016, -0.0175), &slab(0.1220, 0.0024, 0.0010), &[], 0.0010, 0.0007);
    m.append(&box_, Mat4::IDENTITY);
}

/// Stuffed pocket on the suede: a shelf on top, a face that falls back a little, and a cord along its lower edge.
fn pocket(m: &mut MeshBuffer) {
    let (from, to) = (POCKET[0][0], POCKET[POCKET.len() - 1][0]);
    let at = |z: f32| [1, 2, 3, 4].map(|c| soft(&POCKET, z, c, 0.013));
    let zs = steps(from, to, 0.0060);
    let rows: Vec<Vec<Corner>> = zs
        .iter()
        .map(|&z| {
            let [low, ridge, top, out] = at(z);
            let x = TUNNEL_X - 0.0010;
            [(x, top, 0.0), (x + out * 0.55, mix(ridge, top, 0.62), 0.012), (x + out, ridge, 0.012), (x + out * 0.86, mix(low, ridge, 0.45), 0.014), (x + out * 0.70, low + 0.0010, 0.003), (x + out * 0.52, low - 0.0012, 0.003), (x - 0.0035, low + 0.0040, 0.0)].map(|(x, y, r)| (v(x, y, z), r)).to_vec()
        })
        .collect();
    lining(m, surf(M::AlcantaraBlack), &net(&rows, false, 0.012, 1), 0.0030, v(1.0, 0.2, 0.0));
    let cord: Vec<Contact> = zs
        .iter()
        .map(|&z| {
            let [low, _, _, out] = at(z);
            Contact { p: v(TUNNEL_X - 0.0010 + out * 0.66, low - 0.0002, z), n: v(0.45, -0.89, 0.0) }
        })
        .collect();
    piping(m, M::LeatherAccent, &cord, 0.0021);
}

/// Side of the armrest: stuffed suede from the cord down over the carbon, with a belly and a nose in front.
fn bolster(m: &mut MeshBuffer) {
    let zs = steps(BOLSTER[0][0], BOLSTER[BOLSTER.len() - 1][0], 0.020);
    let rows: Vec<Vec<Vec3>> = zs
        .iter()
        .map(|&z| {
            let [top, inner, low, out] = [1, 2, 3, 4].map(|c| soft(&BOLSTER, z, c, 0.018));
            let h = top - low;
            // Behind it lies the carbon, in front the suede of the tunnel.
            let back = mix(soft(&CARBON, z, 1, 0.040), 0.1652, ((z - 0.130) / 0.060).clamp(0.0, 1.0));
            let under = (out - 0.0110).max(back - 0.0010);
            [(inner, top), (mix(inner, out, 0.42), top - 0.05 * h), (mix(inner, out, 0.80), top - 0.22 * h), (out, mix(low, top, 0.40)), (out - 0.0030, mix(low, top, 0.14)), (under, low), (back - 0.0035, low + 0.06 * h), (back - 0.0045, mix(low, top, 0.34)), (mix(inner, back - 0.010, 0.5), top - 0.0120 - 0.2 * h)]
                .map(|(x, y)| v(x.max(inner.min(back - 0.0045)), y, z))
                .to_vec()
        })
        .collect();
    pad(m, &[(0, M::AlcantaraBlack)], &rows, 4, 1, 0.005);
}

/// Suede round the gear keys, between the armrest and the tip of the console, where it runs down onto the wall.
fn deck(m: &mut MeshBuffer) {
    const DECK: [[f32; 2]; 4] = [[0.1630, 0.4655], [0.1930, 0.4640], [0.2280, 0.4590], [0.2830, 0.4540]];
    const END: f32 = 0.3230;
    let rows: Vec<Vec<Corner>> = steps(DECK[0][0], END, 0.012)
        .into_iter()
        .map(|z| {
            let wall = wall_top(z);
            let y = mix(soft(&DECK, z, 1, 0.012), wall - 0.0060, ((z - 0.248) / (END - 0.248)).clamp(0.0, 1.0));
            let side = (wall - 0.0040).min(y - 0.0060);
            // Beside the lid it stays under the stuffed side, further on it widens to the console.
            let (inner, outer) = (mix(0.0760, 0.1180, ((z - 0.2050) / 0.070).clamp(0.0, 1.0)), mix(0.1060, 0.1480, ((z - 0.2050) / 0.070).clamp(0.0, 1.0)));
            [(-outer, side, 0.0), (-inner, y, 0.012), (inner, y, 0.012), (outer, side, 0.0)].map(|(x, y, r)| (v(x, y, z), r)).to_vec()
        })
        .collect();
    let mut suede = part(|m| lining(m, surf(M::AlcantaraBlack), &net(&rows, false, 0.030, 1), 0.0024, Vec3::Y));
    let flat = frame(v(0.0, DECK[2][1], 0.0), Vec3::Y, Vec3::Z);
    punch(&mut suede, flat, &[v2(-0.0385, 0.1500), v2(0.0385, 0.1500), v2(0.0385, 0.1835), v2(-0.0385, 0.1835)], 0.030);
    punch(&mut suede, gear_frame(), &offset(&gear_plate(), 0.0010), 0.030);
    m.append(&suede, Mat4::IDENTITY);
}

/// Leather top between the bolsters: cords along both joins and a sunk tray.
fn armrest_top(m: &mut MeshBuffer) {
    let width = |z: f32| lookup(&ARMREST_HALF, z, 1);
    let mut top = part(|m| {
        let rows: Vec<Vec<Corner>> = steps(-0.550, REST, 0.030)
            .into_iter()
            .map(|z| {
                let (y, w) = (armrest(z), width(z));
                // Padded: it swells from a groove beside each cord, and runs out flat towards the keys.
                let swell = 0.0042 * ((REST - z) / 0.060).clamp(0.0, 1.0);
                [(-w - 0.0022, y - 0.0056, 0.0), (-w + 0.0008, y - 0.0018, 0.0030), (-w + 0.0130, y + 0.0004 + swell * 0.55, 0.018), (-w * 0.45, y + 0.0010 + swell, 0.060), (w * 0.45, y + 0.0010 + swell, 0.060), (w - 0.0130, y + 0.0004 + swell * 0.55, 0.018), (w - 0.0008, y - 0.0018, 0.0030), (w + 0.0022, y - 0.0056, 0.0)].map(|(x, y, r)| (v(x, y, z), r)).to_vec()
            })
            .collect();
        lining(m, surf(M::LeatherBlack), &net(&rows, false, 0.020, 1), 0.0036, Vec3::Y);
    });
    let skin = Skin::new(&top, -Vec3::Y);
    for side in [1.0f32, -1.0] {
        // The cord bends in at the front and ends on the tip of the leather.
        let end = TIP_OUT.y;
        let mut line: Vec<Vec3> = steps(-0.546, end - 0.014, 0.030).into_iter().map(|z| v((width(z) + 0.0006) * side, armrest(z) - 0.0016, z)).collect();
        line.push(v((width(end) - 0.0012) * side, armrest(end) - 0.0012, end - 0.0040));
        line.push(v((width(end) - 0.0060) * side, armrest(end) - 0.0006, end - 0.0025));
        let cord: Vec<Contact> = curve(&line).into_iter().map(|p| Contact { p, n: v(0.6 * side, 0.8, 0.0) }).collect();
        piping(m, M::LeatherAccent, &cord, 0.0019);
    }
    // Local x to the driver's right, y forwards.
    let flat = frame(v(0.0, armrest(0.1000), 0.0), Vec3::Y, Vec3::Z);
    let half = TRAY.map(|(x, z, r)| (v2(x, z), r));
    let tray = fillet(&[half[0], half[1], (half[1].0 * v2(-1.0, 1.0), half[1].1), (half[0].0 * v2(-1.0, 1.0), half[0].1)], 7, true);
    let slope = (TIP_OUT.y - TIP_IN.y) / (TIP_OUT.x - TIP_IN.x);
    let front = |x: f32| TIP_IN.y + slope * (x.abs() - TIP_IN.x).max(0.0);
    // Edge of the leather, with the opening on its left: one tip, round the tray, the other tip.
    let first = (0..tray.len()).find(|&i| tray[i].y <= front(tray[i].x) && tray[(i + tray.len() - 1) % tray.len()].y > front(tray[(i + tray.len() - 1) % tray.len()].x)).unwrap();
    let mut corners = vec![TIP_OUT * v2(-1.0, 1.0)];
    corners.extend(tray[first..].iter().chain(&tray[..first]).filter(|p| p.y <= front(p.x)));
    corners.push(TIP_OUT);
    let mut edge: Vec<Vec2> = corners.windows(2).flat_map(|w| { let n = (w[0].distance(w[1]) / 0.0050).ceil(); (0..n as usize).map(move |i| w[0].lerp(w[1], i as f32 / n)) }).collect();
    edge.push(TIP_OUT);
    let last = edge.len() - 1;
    let rows: Vec<Vec<Corner>> = (0..=last)
        .map(|i| {
            let along = (edge[(i + 1).min(last)] - edge[i.max(1) - 1]).normalize();
            let open = v(along.y, 0.0, along.x);
            let at = v(-edge[i].x, armrest(edge[i].y), edge[i].y);
            let p = skin.on(at + Vec3::Y).map_or(at, |c| c.p);
            let deep = if edge[i].x.abs() > TRAY[1].0 + 0.0005 { 0.0115 } else { lookup(&TRAY_FLOOR, edge[i].y, 1) + 0.0010 };
            vec![(p - open * 0.0030 + Vec3::Y * 0.0002, 0.0), (p + open * 0.0006 + Vec3::Y * 0.0004, 0.0014), (p + open * 0.0010 - Vec3::Y * deep, 0.0)]
        })
        .collect();
    punch(&mut top, flat, &tray, 0.030);
    let wide = 0.0900;
    punch(&mut top, flat, &[TIP_IN * v2(-1.0, 1.0), TIP_IN, v2(wide, front(wide)), v2(wide, 0.2500), v2(-wide, 0.2500), v2(-wide, front(wide))], 0.030);
    lining(m, surf(M::LeatherBlack), &net(&rows, false, 0.0040, 1), 0.0012, Vec3::Y);
    // Suede floor, which sinks towards the keys.
    let floor: Vec<Vec<Corner>> = steps(0.0040, 0.2050, 0.020).into_iter().map(|z| [-0.0390f32, 0.0390].map(|x| (v(x, armrest(z) + 0.0052 - lookup(&TRAY_FLOOR, z, 1), z), 0.0)).to_vec()).collect();
    lining(m, surf(M::AlcantaraBlack), &net(&floor, false, 0.013, 1), 0.0016, Vec3::Y);
    m.append(&top, Mat4::IDENTITY);
}

/// Lining of the bulkhead behind the seats, smooth as in the photographs, and the frame round the rear window.
fn rear_wall(m: &mut MeshBuffer) {
    let f = Mat4::from_translation(Vec3::Z * REAR_Z);
    // Inside the tunnel it is open: gearbox and clutch pass through.
    let low = [
        (v2(-0.6000, 0.1760), 0.010), (v2(-0.1400, 0.1760), 0.0), (v2(-0.1400, 0.4300), 0.020), (v2(0.1400, 0.4300), 0.020), (v2(0.1400, 0.1760), 0.0), (v2(0.6000, 0.1760), 0.010),
        (v2(0.6100, 0.5000), 0.060), (v2(0.5450, 0.8400), 0.030), (v2(-0.5450, 0.8400), 0.030), (v2(-0.6100, 0.5000), 0.060),
    ];
    let outline = fillet(&low, 6, true);
    let wall = part(|m| extrude(m, surf(M::AlcantaraBlack), shift(f, 0.0, 0.0, -0.0075), &outline, &[], 0.0110, 0.0035));
    m.append(&wall, Mat4::IDENTITY);
    // Ledge under the window: it comes forward with a round nose, whose edge catches the light, and runs back into the wall.
    let ledge = |x: f32| -> Vec<Corner> {
        let out = LEDGE[2] * (1.0 - ((x.abs() - 0.470) / 0.060).clamp(0.0, 1.0).powi(2));
        [(LEDGE[0], -0.004, 0.0), (LEDGE[0] - 0.0030, out * 0.8, 0.012), (LEDGE[0] - 0.0160, out, 0.008), (LEDGE[1] + 0.0120, out * 0.55, 0.016), (LEDGE[1], -0.004, 0.0)].map(|(y, z, r)| (v(x, y, REAR_Z + 0.0035 + z), r)).to_vec()
    };
    let rows: Vec<Vec<Corner>> = steps(-0.530, 0.530, 0.030).into_iter().map(ledge).collect();
    // Its long edges run into the wall.
    veneer(m, surf(M::AlcantaraBlack), &net(&rows, false, 0.020, 5), 0.0020, Vec3::Z, true);
    // Padded panel between the seats: narrower towards its top, round at the sides.
    let o = fillet(&PANEL.map(|q| (v2(q[0], q[1]), q[2])), 8, true);
    const N: usize = 120;
    let ring = |d: f32, k: f32, z: f32| -> Vec<Vec3> { polar_about(&offset(&o, -d), PANEL_MID, N).iter().map(|q| { let q = PANEL_MID + (*q - PANEL_MID) * k; v(q.x, q.y, REAR_Z + 0.0025 + z) }).collect() };
    let mut rings: Vec<Vec<Vec3>> = (0..=6).map(|i| { let a = i as f32 / 6.0 * core::f32::consts::FRAC_PI_2; ring(PANEL_OUT * (1.0 - a.cos()), 1.0, PANEL_OUT * a.sin()) }).collect();
    rings.extend((1..=5).map(|i| { let t = i as f32 / 5.0; ring(PANEL_OUT, 1.0 - t, PANEL_OUT + 0.0030 * (1.0 - (1.0 - t).powi(2))) }));
    loops(m, surf(M::AlcantaraBlack), &rings, Facing::Away(v(PANEL_MID.x, PANEL_MID.y, REAR_Z - 0.2)));
    // Window to the engine bay: padded frame, rubber and pane.
    let outer = fillet(&[(v2(-0.5300, 0.8360), 0.016), (v2(0.5300, 0.8360), 0.016), (v2(0.4920, 1.0220), 0.030), (v2(-0.4920, 1.0220), 0.030)], 6, true);
    let hole = fillet(&[(v2(-0.4300, 0.8720), 0.020), (v2(0.4300, 0.8720), 0.020), (v2(0.4000, 0.9760), 0.030), (v2(-0.4000, 0.9760), 0.030)], 6, true);
    let g = shift(f, 0.0, 0.0, -0.0220);
    extrude(m, surf(M::AlcantaraBlack), g, &outer, &[hole.clone()], 0.0260, 0.0050);
    extrude(m, surf(M::RubberSeal), shift(g, 0.0, 0.0, 0.0040), &offset(&hole, 0.0010), &[offset(&hole, -0.0060)], 0.0120, 0.0020);
    extrude(m, surf(M::EngineGlass), shift(g, 0.0, 0.0, 0.0080), &offset(&hole, -0.0040), &[], 0.0040, 0.0);
}
