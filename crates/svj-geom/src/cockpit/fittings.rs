//! Pedals, belts and the rear-view mirror.
use super::kit::*;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::DRIVER_EYE;
use svj_core::{MaterialId as M, PartId};

// The driver's footwell is solved from two photographs of one car taken together: they agree within 3 pixels, 2 to 5 mm across
// the picture and about 10 mm along the car.
/// Floor hinge of the accelerator, the same as `svj_sim::THROTTLE_PEDAL`.
const THROTTLE: Vec3 = v(0.3415, 0.2150, 0.9080);
/// The accelerator leans away from the driver, as a pedal that stands on the floor does. In the photographs by 18 degrees;
/// two less leave it room to move in front of our wall. It reaches on up behind the dash.
const THROTTLE_LEAN: f32 = 16.0;
/// Middle of the brake's pad and the way it faces.
const BRAKE: Vec3 = v(0.4520, 0.3790, 0.9530);
const BRAKE_FACE: Vec3 = v(0.0, 0.780, -0.626);
/// Where the bright stalk of the accelerator's sensor bends down behind the pedal. Not the brake's arm, which hangs from above.
const STALK_BEND: Vec3 = v(0.3640, 0.2620, 0.9680);

/// Accelerator: edge of the brushed plate, x towards the tunnel and y up from its foot. It flares at the foot on the side of
/// the brake.
const PEDAL: [[f32; 2]; 8] = [[-0.0345, 0.0], [0.0295, 0.0], [0.0260, 0.2270], [-0.0258, 0.2270], [-0.0246, 0.1100], [-0.0252, 0.0712], [-0.0274, 0.0393], [-0.0314, 0.0155]];
/// Its slots: how many, height of the first, pitch, height of one.
const SLOTS: (usize, f32, f32, f32) = (16, 0.0158, 0.01346, 0.0071);
/// Footrest, x towards the brake, y from the lowest round hole up: a long plate that widens to the foot, with a step in its
/// outer edge.
const REST: [[f32; 2]; 9] = [[-0.0215, -0.0950], [0.0530, -0.0950], [0.0460, 0.0], [0.0355, 0.0465], [0.0275, 0.0930], [0.0215, 0.1590], [-0.0265, 0.1590], [-0.0280, 0.0810], [-0.0215, 0.0790]];
/// Middle of that hole, and the way up the plate.
const REST_AT: Vec3 = v(0.6383, 0.2848, 0.9030);
const REST_UP: Vec3 = v(-0.163, 0.861, 0.482);
/// Its round holes: pitch, radius.
const REST_HOLES: [f32; 2] = [0.0465, 0.0129];
/// Plate at the passenger's feet, x towards the door: notches for two fasteners on the inner side, a shoulder on the
/// outer. Last number: radius of the corner.
const KICK: [[f32; 3]; 12] = [
    [-0.1500, -0.1000, 0.010], [0.1417, -0.1000, 0.012], [0.1356, 0.0548, 0.012], [0.1494, 0.0758, 0.012], [0.1495, 0.1150, 0.012], [-0.1179, 0.1150, 0.004],
    [-0.1183, 0.0905, 0.010], [-0.1499, 0.0807, 0.006], [-0.1507, -0.0323, 0.005], [-0.1256, -0.0342, 0.006], [-0.1234, -0.0581, 0.005], [-0.1516, -0.0651, 0.006],
];
/// Dishes with a fastener in the plate, and fasteners beside it with the length of their studs.
const DISHES: [[f32; 2]; 2] = [[0.1145, 0.0771], [0.1063, -0.0529]];
const BESIDE: [[f32; 3]; 2] = [[-0.1390, -0.0470, 0.0520], [-0.1340, 0.1030, 0.0170]];

/// Mirror: right half of its edge seen from the driver (x, y, radius of the corner), and how wide its rim is.
const MIRROR: [[f32; 3]; 5] = [[0.0720, -0.0335, 0.070], [0.1075, -0.0255, 0.045], [0.1205, -0.0010, 0.030], [0.1090, 0.0260, 0.045], [0.0720, 0.0350, 0.070]];
const MIRROR_RIM: f32 = 0.0075;
/// Compass window in the glass: place and size.
const COMPASS: [f32; 4] = [0.0800, 0.0050, 0.0165, 0.0125];
/// Pod for lamp and key under the glass: from, to, how far it hangs down.
const POD: [f32; 3] = [-0.0270, 0.0400, 0.0165];

pub fn build(m: &mut MeshBuffer) {
    let mut t = MeshBuffer::default();
    throttle(&mut t);
    t.set_part(PartId::ThrottlePedal);
    m.append(&t, Mat4::IDENTITY);
    throttle_mount(m);
    let mut t = MeshBuffer::default();
    brake(&mut t);
    t.set_part(PartId::BrakePedal);
    m.append(&t, Mat4::IDENTITY);
    pedal_mounts(m);
    footrest(m);
    foot_plate(m);
    for side in [1.0f32, -1.0] {
        belt(m, side);
    }
    mirror(m);
}

/// Quarter-turn fastener: a bright head with a slot for a coin. Its foot lies at the origin of the frame.
fn turnlock(m: &mut MeshBuffer, at: Mat4, r: f32, turn: f32) {
    let s = surf(M::AluminumMachined);
    let at = at * Mat4::from_rotation_z(turn);
    pin(m, s, at, r, 0.0030, 0.0008, 32);
    // Two halves of the head leave the slot open between them.
    let (gap, big) = (r * 0.14, r * 0.86);
    let from = (gap / big).asin();
    for side in [0.0, core::f32::consts::PI] {
        let half: Vec<Vec2> = (0..=12).map(|i| Vec2::from_angle(side + mix(from, core::f32::consts::PI - from, i as f32 / 12.0)) * big).collect();
        extrude(m, s, shift(at, 0.0, 0.0, 0.0028), &half, &[], 0.0016, 0.0005);
    }
}

fn throttle(m: &mut MeshBuffer) {
    let (sin, cos) = THROTTLE_LEAN.to_radians().sin_cos();
    let (up, n) = (v(0.0, cos, sin), v(0.0, sin, -cos));
    let foot = frame(THROTTLE + v(0.0, 0.0165, -0.0010), n, up);
    let (count, first, pitch, high) = SLOTS;
    let edge = rounded(&PEDAL.map(|p| v2(p[0], p[1])), 0.0030, 4);
    let slots: Vec<Vec<Vec2>> = (0..count)
        .map(|i| {
            // Each keeps the same distance to both edges.
            let (y, r) = (first + pitch * i as f32, high * 0.5);
            let left = lookup(&[[0.0, PEDAL[0][0]], [PEDAL[7][1], PEDAL[7][0]], [PEDAL[6][1], PEDAL[6][0]], [PEDAL[5][1], PEDAL[5][0]], [PEDAL[4][1], PEDAL[4][0]], [PEDAL[3][1], PEDAL[3][0]]], y, 1) + 0.0062;
            let right = mix(PEDAL[1][0], PEDAL[2][0], y / PEDAL[2][1]) - 0.0062;
            rounded(&[v2(left, y - r), v2(right, y - r), v2(right, y + r), v2(left, y + r)], r * 0.98, 5)
        })
        .collect();
    extrude(m, surf(M::AluminumMachined), foot, &edge, &slots, 0.0036, 0.0009);
    // Rubber behind it, which fills the slots half way.
    extrude(m, surf(M::HoseRubber), shift(foot, 0.0, 0.0, -0.0036), &offset(&edge, -0.0024), &[], 0.0046, 0.0);
    // Spine behind it, from the collar of the boot up; the hinge is inside the boot.
    sweep(m, surf(M::SatinBlackPlastic), &[THROTTLE + up * 0.0190 - n * 0.0006, THROTTLE + up * 0.1850 - n * 0.0006], &rect(0.0240, 0.0070, 0.002), n);
}

/// Rubber boot on the floor, out of which the pedal comes: a tall block with soft edges and a lower collar on it. The pedal
/// stands over its near edge.
fn throttle_mount(m: &mut MeshBuffer) {
    let f = Mat4::from_cols(Vec3::Z.extend(0.0), Vec3::X.extend(0.0), Vec3::Y.extend(0.0), v(0.3355, 0.1692, 0.9330).extend(1.0));
    let block = |x: f32, z: [f32; 2], r: f32| rounded(&[v2(z[0], -x), v2(z[1], -x), v2(z[1], x), v2(z[0], x)], r, 5);
    let s = surf(M::HoseRubber);
    extrude(m, s, f, &block(0.0565, [-0.0430, 0.0200], 0.010), &[], 0.0490, 0.0070);
    // The collar leaves the pedal room to move. Its rim is wider than the two roundings on it.
    extrude(m, s, shift(f, 0.0, 0.0040, 0.0470), &block(0.0450, [-0.0385, 0.0118], 0.006), &[block(0.0375, [-0.0320, 0.0060], 0.003)], 0.0110, 0.0024);
}

/// Plate at the passenger's feet: moulded, with two fasteners in dishes and two beside it.
fn foot_plate(m: &mut MeshBuffer) {
    // It leans by 21 degrees, solved from a photograph, and stands at the edge of the mat.
    let n = v(0.0, 0.36, -0.93).normalize();
    let f = frame(v(-0.4180, 0.2770, 0.9610), n, Vec3::Y);
    let plastic = surf(M::InteriorPlastic);
    let o = fillet(&KICK.map(|p| (v2(p[0], p[1]), p[2])), 4, true);
    let holes: Vec<Vec<Vec2>> = DISHES.iter().map(|d| circle(v2(d[0], d[1]), 0.0148, 40)).collect();
    extrude(m, plastic, shift(f, 0.0, 0.0, -0.0050), &o, &holes, 0.0110, 0.0026);
    for (i, d) in DISHES.iter().enumerate() {
        // A stepped dish: a ledge, and the flat bottom that holds the fastener.
        ring(m, plastic, shift(f, d[0], d[1], -0.0046), 0.0096, 0.0146, 0.0048, 0.0012, 40);
        pin(m, plastic, shift(f, d[0], d[1], -0.0052), 0.0144, 0.0020, 0.0002, 40);
        turnlock(m, shift(f, d[0], d[1], -0.0034), 0.0068, 0.35 + 1.1 * i as f32);
    }
    for (i, d) in BESIDE.iter().enumerate() {
        pin(m, plastic, shift(f, d[0], d[1], -0.0030 - d[2]), 0.0098, d[2], 0.0014, 32);
        turnlock(m, shift(f, d[0], d[1], -0.0032), 0.0068, 1.5 - 1.2 * i as f32);
    }
}

/// Smooth cast pad with a rubber inlay in its upper half and a shallow scoop below. It faces the ball of the foot, up and back.
fn brake(m: &mut MeshBuffer) {
    const N: usize = 96;
    let (c, n) = (BRAKE, BRAKE_FACE.normalize());
    let f = frame(c - n * 0.0100, n, Vec3::Y);
    let smooth = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    // The face is a cushion. The scoop begins below the rubber, whose lower edge rises towards the accelerator.
    let face = |p: Vec2| {
        let brim = -0.0100 + 0.24 * (p.x + 0.0300).max(0.0);
        let scoop = smooth(brim, brim - 0.0050, p.y) * smooth(0.0290, 0.0220, (p.x + 0.0020).abs());
        0.0125 - 1.4 * p.x * p.x - 1.7 * p.y * p.y - 0.0022 * scoop
    };
    let outline = rounded(&[v2(-0.0400, -0.0365), v2(0.0320, -0.0345), v2(0.0530, 0.0340), v2(-0.0435, 0.0385)], 0.0085, 6);
    let mid = v2(0.0010, 0.0);
    let ring_at = |d: f32, k: f32, z: Option<f32>, sink: f32| -> Vec<Vec3> {
        polar_about(&offset(&outline, d), mid, N).iter().map(|p| { let q = mid + (*p - mid) * k; f.transform_point3(q.extend(z.unwrap_or_else(|| face(q) - sink))) }).collect()
    };
    let mut rings = vec![ring_at(-0.0020, 0.0, Some(0.0), 0.0), ring_at(-0.0020, 1.0, Some(0.0), 0.0), ring_at(0.0, 1.0, Some(0.0016), 0.0), ring_at(0.0, 1.0, None, 0.0026), ring_at(-0.0008, 1.0, None, 0.0008)];
    rings.extend((0..=16).map(|i| ring_at(-0.0026, 1.0 - i as f32 / 16.0, None, 0.0)));
    loops(m, surf(M::AluminumForged), &rings, Facing::Away(f.transform_point3(v(0.0, 0.0, 0.005))));
    let pad = rounded(&[v2(-0.0315, -0.0045), v2(0.0100, 0.0000), v2(0.0320, 0.0120), v2(0.0385, 0.0290), v2(-0.0335, 0.0320)], 0.0035, 5);
    let heart = v2(0.0010, 0.0155);
    let rubber = |d: f32, k: f32, up: f32| -> Vec<Vec3> { polar_about(&offset(&pad, d), heart, N).iter().map(|p| { let q = heart + (*p - heart) * k; f.transform_point3(q.extend(face(q) + up)) }).collect() };
    let mut rings = vec![rubber(0.0, 1.0, -0.0010), rubber(0.0, 1.0, 0.0004), rubber(-0.0006, 1.0, 0.0009)];
    rings.extend((0..=8).map(|i| rubber(-0.0012, 1.0 - i as f32 / 8.0, 0.0010)));
    loops(m, surf(M::HoseRubber), &rings, Facing::Away(f.transform_point3(heart.extend(0.0))));
    // The arm hangs from the bracket above (plate 723 02): from under the pad round its edge on the accelerator's side and up.
    let dark = surf(M::SatinBlackPlastic);
    let arm = [f.transform_point3(v(0.0060, -0.0040, 0.0010)), v(0.4300, 0.3680, 0.9640), v(0.4060, 0.3690, 0.9680), v(0.3935, 0.3860, 0.9700), v(0.3930, 0.4200, 0.9690), v(0.3990, BRACKET[0] + 0.0240, 0.9680)];
    sweep(m, dark, &spline(&arm, 6), &rect(0.0100, 0.0140, 0.0030), v(0.0, 0.25, -0.97));
}

/// Mouth and top of the brake's bracket. Its bolt sits above the cowl, where `svj_sim::BRAKE_PEDAL` turns.
const BRACKET: [f32; 2] = [0.4420, 0.4705];

/// What of the pedals stands still: the skirt of the brake's bracket, out of which its arm comes, and the housing of the
/// accelerator's sensor with the bright stalk that carries it down into the boot.
fn pedal_mounts(m: &mut MeshBuffer) {
    let dark = surf(M::SatinBlackPlastic);
    let level = |y: f32| Mat4::from_cols(Vec3::X.extend(0.0), (-Vec3::Z).extend(0.0), Vec3::Y.extend(0.0), (Vec3::Y * y).extend(1.0));
    let skirt = |d: f32| rounded(&[v2(0.3830 + d, -0.9985 + d), v2(0.4180 - d, -0.9985 + d), v2(0.4160 - d, -0.9540 - d), v2(0.3850 + d, -0.9540 - d)], 0.0040, 4);
    extrude(m, dark, level(BRACKET[0]), &skirt(0.0), &[skirt(0.0022)], BRACKET[1] - BRACKET[0], 0.0006);
    // Flange on the board with its two bolts.
    let board = frame(v(0.4005, 0.4565, 1.0034), -Vec3::Z, Vec3::Y);
    extrude(m, dark, shift(board, 0.0, 0.0, -0.0012), &rounded(&[v2(-0.0330, -0.0130), v2(0.0330, -0.0130), v2(0.0330, 0.0130), v2(-0.0330, 0.0130)], 0.0050, 4), &[], 0.0062, 0.0008);
    for x in [-0.0255f32, 0.0255] {
        hex_bolt(m, surf(M::HardwareBlackOxide), shift(board, x, 0.0, 0.0048), 0.0080, true);
    }
    // Sensor of the accelerator: a flat housing with its clips against the board.
    let house = frame(v(0.3930, 0.3200, 1.0034), -Vec3::Z, Vec3::Y);
    extrude(m, dark, shift(house, 0.0, 0.0, -0.0012), &rounded(&[v2(-0.0190, -0.0240), v2(0.0160, -0.0240), v2(0.0190, 0.0200), v2(-0.0170, 0.0200)], 0.0040, 4), &[], 0.0162, 0.0020);
    for y in [-0.0120f32, 0.0, 0.0120] {
        bevel_box(m, dark, shift(house, 0.0, y, 0.0156), Vec3::new(0.0260, 0.0035, 0.0030), 0.0008);
    }
    // Its stalk: bright down to a bend, then a dark neck behind the boot.
    let upper = [v(0.3930, 0.3160, 0.9900), v(0.3880, 0.3060, 0.9720), STALK_BEND + v(0.0060, 0.0200, 0.0), STALK_BEND];
    let lower = [STALK_BEND, STALK_BEND + v(0.0040, -0.0250, -0.0040), v(0.3760, 0.2050, 0.9560), v(0.3820, 0.1740, 0.9480)];
    sweep(m, surf(M::AluminumForged), &spline(&upper, 6), &rect(0.0190, 0.0090, 0.0030), BRAKE_FACE);
    sweep_scaled(m, dark, &spline(&lower, 6), &rect(0.0270, 0.0120, 0.0040), v(0.0, 0.3, -0.95), |t| Vec2::splat(1.0 + 0.35 * t));
}

/// Footrest: a perforated plate that leans on the toe board, open at its foot, with felt behind the upper holes.
fn footrest(m: &mut MeshBuffer) {
    let up = REST_UP.normalize();
    let n = (Vec3::NEG_X - up * Vec3::NEG_X.dot(up)).cross(up).normalize();
    let f = frame(REST_AT, n, up);
    let o = rounded(&REST.map(|p| v2(p[0], p[1])), 0.0030, 4);
    let mut holes: Vec<Vec<Vec2>> = (0..4).map(|i| circle(v2(0.0, REST_HOLES[0] * i as f32), REST_HOLES[1], 40)).collect();
    // A drop beside the lowest hole.
    holes.push(fillet(&[(v2(0.0230, -0.0530), 0.0110), (v2(0.0480, -0.0530), 0.0110), (v2(0.0380, 0.0030), 0.0060), (v2(0.0240, 0.0030), 0.0060)], 6, true));
    extrude(m, surf(M::SatinBlackPlastic), shift(f, 0.0, 0.0, -0.0040), &o, &holes, 0.0040, 0.0009);
    let felt = [v2(-0.0195, 0.0260), v2(0.0330, 0.0260), v2(0.0200, 0.1560), v2(-0.0205, 0.1560)];
    extrude(m, surf(M::CarpetBlack), shift(f, 0.0, 0.0, -0.0090), &felt, &[], 0.0085, 0.0);
    // Fasteners of the carbon board beside the pedals.
    for (i, (p, n)) in [(v(0.5072, 0.3742, 1.0035), v(0.0, 0.05, -1.0)), (v(0.3783, 0.2193, 0.9835), v(0.0, 0.52, -0.86))].into_iter().enumerate() {
        turnlock(m, axis(p, n), 0.0062, 0.8 + i as f32);
    }
}

/// Webbing along a spline: points and the way its face looks. Both selvedges are woven thicker than what lies
/// between them.
fn webbing(m: &mut MeshBuffer, line: &[Vec3], looks: &[Vec3]) {
    // Half of the section, from the middle of one face to the middle of the other: across and thickness.
    const HALF: [[f32; 2]; 8] = [[0.0100, 0.00062], [0.0198, 0.00060], [0.0207, 0.00100], [0.0227, 0.00104], [0.0235, 0.00050], [0.0235, -0.00050], [0.0227, -0.00104], [0.0207, -0.00100]];
    let n = line.len();
    let ring = |i: usize| -> Vec<Vec3> {
        let t = (line[(i + 1).min(n - 1)] - line[i.saturating_sub(1)]).normalize();
        let x = looks[i].cross(t).normalize();
        let out = t.cross(x).normalize();
        let half = HALF.iter().chain(&[[0.0198, -0.00060], [0.0100, -0.00062]]);
        half.clone().map(|q| line[i] - x * q[0] + out * q[1]).chain(half.map(|q| line[i] + x * q[0] - out * q[1])).collect()
    };
    let mut closed = vec![vec![line[0]; 20]];
    closed.extend((0..n).map(ring));
    closed.push(vec![line[n - 1]; 20]);
    let first = m.vertices.len();
    loops(m, surf(M::SeatbeltWebbing), &closed, Facing::Rings);
    weld_normals(m, first, 40.0);
}

/// Three-point belt at rest, as photographed: from behind the hemmed edge of the pillar's panel, through a loop beside the
/// shoulder, then down between the bolster and the sill to its anchor under the hip. Behind it the other run comes
/// up from the reel, a little further back and at an angle, so that both show.
fn belt(m: &mut MeshBuffer, side: f32) {
    let p = |x: f32, y: f32, z: f32| v(x * side, y, z);
    // Point and the way the webbing faces: out of the door behind the panel, ahead and out beside the seat, flat against
    // the bolster below. The loop is solved from two photographs. It lies 2 to 6 mm outside the carbon shell; both runs go down into the gap between seat and sill.
    const PATH: [([f32; 3], [f32; 2]); 9] = [
        ([0.5660, 0.8640, -0.4560], [0.95, 0.30]), ([0.5650, 0.8350, -0.4300], [0.95, 0.30]), ([0.5890, 0.7950, -0.3850], [0.93, 0.37]), ([0.6300, 0.7400, -0.3160], [0.86, 0.51]), ([0.6380, 0.6750, -0.2450], [0.80, 0.60]), ([0.6380, 0.5600, -0.1960], [0.88, 0.47]),
        ([0.6370, 0.4600, -0.1540], [0.96, 0.28]), ([0.6320, 0.3850, -0.1330], [1.0, 0.0]), ([0.6320, 0.1800, -0.1360], [1.0, 0.0]),
    ];
    const BEHIND: [([f32; 3], [f32; 2]); 5] = [([0.6425, 0.6800, -0.2510], [0.80, 0.60]), ([0.6430, 0.5700, -0.2200], [0.84, 0.54]), ([0.6420, 0.4600, -0.1920], [0.95, 0.31]), ([0.6360, 0.3850, -0.1760], [1.0, 0.0]), ([0.6360, 0.1800, -0.1760], [1.0, 0.0])];
    let hung = |path: &[([f32; 3], [f32; 2])]| -> (Vec<Vec3>, Vec<Vec3>) {
        let [at, faces] = [0, 1].map(|k| spline(&path.iter().map(|(q, n)| if k == 0 { p(q[0], q[1], q[2]) } else { v(n[0] * side, 0.0, n[1]) }).collect::<Vec<_>>(), 8));
        (at, faces)
    };
    let (line, looks) = hung(&PATH);
    webbing(m, &line, &looks);
    let (at, faces) = hung(&BEHIND);
    webbing(m, &at, &faces);

    // Loop on a stub from the pillar; it stands square to the webbing, and the stub holds it at its outer end.
    let i = 4 * 8;
    let run = (line[i + 1] - line[i - 1]).normalize();
    let across = looks[i].cross(run).normalize() * side;
    let h = frame(line[i], -run, across);
    let outer = rounded(&rect(0.0220, 0.0720, 0.0), 0.0090, 6);
    let inner = rounded(&rect(0.0080, 0.0530, 0.0), 0.0032, 5);
    extrude(m, surf(M::SatinBlackPlastic), shift(h, 0.0, 0.0, -0.0070), &outer, &[inner], 0.0140, 0.0034);
    let (from, to) = (line[i] + across * 0.0320, p(0.7200, 0.6980, -0.3100));
    sweep(m, surf(M::SatinBlackPlastic), &[from, from.lerp(to, 0.5) + Vec3::Y * 0.004, to], &rounded(&rect(0.0130, 0.0240, 0.0), 0.0045, 4), Vec3::Y);

    // Tongue resting on its stop button below the loop: a moulded head round the webbing, and the steel blade that
    // stands off from it and catches the light.
    let i = 5 * 8 - 4;
    let run = (line[i + 1] - line[i - 1]).normalize();
    let k = frame(line[i], looks[i], -run);
    let head = rounded(&[v2(-0.0300, -0.0085), v2(-0.0200, -0.0125), v2(0.0200, -0.0125), v2(0.0300, -0.0085), v2(0.0300, 0.0090), v2(-0.0300, 0.0090)], 0.005, 4);
    extrude(m, surf(M::SatinBlackPlastic), shift(k, 0.0, 0.0, -0.0056), &head, &[], 0.0112, 0.0034);
    let blade = k * Mat4::from_translation(v(0.0, -0.0085, 0.0016)) * Mat4::from_rotation_x(-0.42);
    let slot = rounded(&[v2(-0.0062, -0.0215), v2(0.0062, -0.0215), v2(0.0062, -0.0125), v2(-0.0062, -0.0125)], 0.0015, 3);
    extrude(m, surf(M::SteelPolished), blade, &rounded(&[v2(-0.0105, -0.0310), v2(0.0105, -0.0310), v2(0.0125, 0.0040), v2(-0.0125, 0.0040)], 0.0030, 4), &[slot], 0.0024, 0.0006);
    let button = axis(line[i + 5] + looks[i + 5].normalize() * 0.0008, looks[i + 5]);
    extrude(m, surf(M::SatinBlackPlastic), button, &circle(Vec2::ZERO, 0.0050, 20), &[], 0.0022, 0.0010);
}

/// Housing of the sensors ahead of the mirror: a smooth shell that hangs from a flat three-cornered foot on the windscreen.
/// Length, depth and foot are solved from `07_seats_tDWvWZlNAbo_0527` on the lamps in the roof; the width (0.31 of the
/// mirror's) from the edges in `10_roof_bulkhead_p_is7qzLuFM_0156` and `_0251`, which see it from both sides, to 10 mm.
fn sensor_box(m: &mut MeshBuffer) {
    const N: usize = 96;
    const LOW: f32 = 0.9850;
    const ROUND: f32 = 0.0150;
    let black = surf(M::InteriorPlastic);
    // Under the inner face of the glass (measured on the mesh: height 1.0469 here, it falls 0.279), and under the dark strip
    // glued to it at the roof.
    let under = |z: f32| 1.0457 - 0.2650 * (z - 0.6750);
    let plate = frame(v(0.0, under(0.6750), 0.6750), v(0.0, -1.0, -0.2650), Vec3::Z);
    let foot = fillet(&[(v2(-0.0580, -0.1220), 0.004), (v2(0.0580, -0.1220), 0.004), (v2(0.0440, 0.0040), 0.040), (v2(0.0, 0.0500), 0.007), (v2(-0.0440, 0.0040), 0.040)], 6, true);
    extrude(m, black, plate, &foot, &[], 0.0032, 0.0012);
    // Sections from the glass down: the rear runs back to the roof in a hollow curve, the lower edge is a large round.
    let section = |u: f32, inset: f32, y: f32| -> Vec<Vec3> {
        let (rear, front, k) = (0.6370 - 0.0600 * (1.0 - u) * (1.0 - u), 0.7010 - 0.0030 * u, 1.0 - 0.10 * u);
        let half = [(0.0320, rear, 0.018), (0.0370, rear + 0.0300, 0.030), (0.0220, front, 0.026)];
        let mut o: Vec<(Vec2, f32)> = half.iter().map(|&(x, z, r)| (v2(x * k, z), r)).collect();
        o.extend(half.iter().rev().map(|&(x, z, r)| (v2(-x * k, z), r)));
        polar_about(&offset(&fillet(&o, 8, true), -inset), v2(0.0, 0.6700), N).into_iter().map(|q| v(q.x, mix(under(q.y) - 0.0020, y, u), q.y)).collect()
    };
    let mut rings: Vec<Vec<Vec3>> = [0.0f32, 0.05, 0.11, 0.18, 0.26, 0.36, 0.48, 0.64, 0.80].map(|u| section(u, 0.0, LOW + ROUND)).to_vec();
    rings.extend((0..=8).map(|i| {
        let a = i as f32 / 8.0 * core::f32::consts::FRAC_PI_2;
        section(1.0, ROUND * (1.0 - a.cos()), LOW + ROUND * (1.0 - a.sin()))
    }));
    rings.push(vec![v(0.0, LOW, 0.6700); N]);
    loops(m, black, &rings, Facing::Away(v(0.0, 1.0150, 0.6700)));
}

/// Rear-view mirror: a rounded housing with a joint round it and the glass set back in it, a compass that shines through the
/// glass, and a pod with a lamp and a key below. Its back runs in to a ball joint with a short stalk, which comes out of the
/// box of the sensors under the head of the windscreen (`07_seats_tDWvWZlNAbo_0527`, `10_roof_bulkhead_p_is7qzLuFM_0251`).
fn mirror(m: &mut MeshBuffer) {
    let c = v(0.0, 0.9760, 0.5500);
    // The glass halves the angle between the driver's eye and the rear window.
    let n = ((DRIVER_EYE - c).normalize() + (v(0.0, 0.9300, -0.5700) - c).normalize()).normalize();
    let f = frame(c, n, Vec3::Y);
    let black = surf(M::InteriorPlastic);
    let edge = {
        let mut p: Vec<(Vec2, f32)> = MIRROR.iter().map(|q| (v2(q[0], q[1]), q[2])).collect();
        p.extend(MIRROR.iter().rev().map(|q| (v2(-q[0], q[1]), q[2])));
        fillet(&p, 14, true)
    };
    const N: usize = 176;
    let ring_at = |k: f32, d: f32, z: f32| -> Vec<Vec3> { polar(&offset(&edge, d), N).iter().map(|p| f.transform_point3((*p * k).extend(z))).collect() };
    // The back turns from the outline into a circle on its way to the joint.
    let neck = |t: f32, z: f32| -> Vec<Vec3> { polar(&edge, N).iter().enumerate().map(|(i, p)| f.transform_point3(p.lerp(Vec2::from_angle(i as f32 / N as f32 * core::f32::consts::TAU) * 0.0150, t).extend(z))).collect() };
    let rim = -MIRROR_RIM;
    // From the glass over the soft rim to the back; a fine joint runs round behind the rim.
    loops(
        m,
        black,
        &[
            ring_at(1.0, rim, -0.0030), ring_at(1.0, rim + 0.0003, 0.0006), ring_at(1.0, rim + 0.0016, 0.0022), ring_at(1.0, rim + 0.0038, 0.0022), ring_at(1.0, -0.0014, 0.0002), ring_at(1.0, -0.0002, -0.0032), ring_at(1.0, 0.0, -0.0090),
            ring_at(1.0, -0.0003, -0.0118), ring_at(1.0, -0.0010, -0.0123), ring_at(1.0, -0.0020, -0.0124), ring_at(1.0, -0.0020, -0.0133), ring_at(1.0, -0.0010, -0.0134), ring_at(1.0, -0.0003, -0.0139),
            ring_at(1.0, -0.0010, -0.0200), neck(0.05, -0.0245), neck(0.16, -0.0300), neck(0.38, -0.0380), neck(0.64, -0.0460), neck(0.86, -0.0520), neck(0.97, -0.0550), neck(1.0, -0.0570), ring_at(0.0, 0.0, -0.0570),
        ],
        Facing::Away(f.transform_point3(v(0.0, 0.0, -0.016))),
    );
    let first = m.vertices.len();
    extrude(m, surf(M::MirrorGlass), shift(f, 0.0, 0.0, -0.0040), &offset(&edge, rim - 0.0002), &[], 0.0044, 0.0009);
    // The compass is light behind the glass: the shader draws it round (20, 20).
    let inv = f.inverse();
    for q in &mut m.vertices[first..] {
        let p = inv.transform_point3(q.pos());
        q.uv = [p.x - COMPASS[0] + 20.0, p.y - COMPASS[1] + 20.0];
    }
    // Pod: it grows out of the rim and narrows downwards.
    let low = |x: f32| MIRROR[0][1] - 0.0002 * x.abs();
    let [a, b, down] = POD;
    let pod = fillet(&[(v2(a, low(a) - down), 0.0050), (v2(b - 0.0110, low(b) - down), 0.0050), (v2(b + 0.0060, low(b) + 0.0060), 0.0), (v2(a - 0.0190, low(a) + 0.0060), 0.0)], 5, true);
    extrude(m, black, shift(f, 0.0, 0.0, -0.0260), &pod, &[], 0.0268, 0.0030);
    let face = shift(f, 0.5 * (a + b) - 0.0040, low(0.0) - 0.0085, 0.0008);
    extrude(m, surf(M::SwitchGloss), shift(face, 0.0, 0.0, -0.0006), &rounded(&rect(0.0190, 0.0090, 0.0), 0.0025, 4), &[], 0.0016, 0.0006);
    ring(m, surf(M::StartButtonLit), shift(face, 0.0030, -0.0003, 0.0009), 0.0013, 0.0018, 0.0002, 0.0, 24);
    bevel_box(m, surf(M::StartButtonLit), shift(face, 0.0030, 0.0014, 0.0010), v(0.0005, 0.0020, 0.0002), 0.0);
    extrude(m, surf(M::BadgeGreenEnamel), shift(face, -0.0150, 0.0, -0.0004), &rounded(&rect(0.0030, 0.0052, 0.0), 0.0006, 3), &[], 0.0008, 0.0002);
    extrude(m, surf(M::MatteBlackCavity), shift(face, 0.0150, 0.0, -0.0004), &rounded(&rect(0.0032, 0.0074, 0.0), 0.0008, 3), &[], 0.0006, 0.0);
    // Ball joint: a collar with two ribs, then the stalk.
    let back = |z: f32| f.transform_point3(v(0.0, 0.0, z));
    let collar = [(0.0145, 0.0), (0.0165, 0.0006), (0.0165, 0.0036), (0.0146, 0.0042), (0.0146, 0.0056), (0.0160, 0.0062), (0.0160, 0.0092), (0.0130, 0.0108), (0.0056, 0.0112)];
    lathe(m, black, axis(back(-0.0560), -n), &collar.map(|(r, z)| v2(r, z)), 40);
    let into = v(0.0, 1.0030, 0.6560);
    sweep(m, black, &spline(&[back(-0.0640), back(-0.0720), into], 6), &circle(Vec2::ZERO, 0.0058, 20), Vec3::Y);
    sensor_box(m);
}
