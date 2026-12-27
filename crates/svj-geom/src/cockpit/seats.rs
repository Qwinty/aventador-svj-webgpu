//! Bucket seats after the photographed cars: carbon shells, plain Alcantara with leather flanks, a wide
//! Y inlay in accent leather, piping and seams.
use super::kit::*;
use super::stitch::{seam, Kind};
use super::unseen;
use crate::hardware::*;
use crate::wheels::crest;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

/// Centre line of the driver's seat, between the tunnel trim and the sill trim.
pub const SEAT_X: f32 = 0.379;
/// Where the seats stand on their rails, against the place their shape was measured in. Real ones, against the mat: from
/// 0.030 further back to 0.065 further forward. This is the rear end, for a driver of 1.80 m.
const SLIDE: f32 = -0.0250;
/// Foot of the backrest and its lean, radians.
const HIP: Vec3 = v(0.0, 0.285, -0.108);
const LEAN: f32 = 0.335;

/// Stuffed centre of the backrest by height along it: half width and how far it stands forward.
const CENTRE: [[f32; 3]; 7] = [[-0.040, 0.1560, 0.0300], [0.060, 0.1550, 0.0300], [0.170, 0.1510, 0.0270], [0.290, 0.1450, 0.0220], [0.380, 0.1390, 0.0170], [0.440, 0.1330, 0.0135], [0.493, 0.1290, 0.0125]];
/// Its upper edge runs level behind the end of the Y and falls from there to both sides: half of the level part, fall
/// per metre, and from where on the rows below follow it.
const PEAK: [f32; 3] = [0.0200, 0.340, 0.250];
/// Bolster of the backrest by height, solved from six seats in three cars: root (across, forward), the line where its
/// inner side breaks (above the centre a seam runs there), the crest with the cross stitches, the outside, and how far
/// back it reaches.
const BOLSTER_BACK: [[f32; 9]; 14] = [
    [-0.048, 0.1520, -0.0300, 0.1760, -0.0200, 0.1980, -0.0160, 0.2080, -0.0420],
    [-0.006, 0.1520, 0.0120, 0.1840, 0.0460, 0.2170, 0.0625, 0.2280, -0.0400],
    [0.081, 0.1500, 0.0130, 0.1840, 0.0790, 0.2180, 0.1155, 0.2310, -0.0350],
    [0.188, 0.1460, 0.0100, 0.1830, 0.0790, 0.2210, 0.1140, 0.2370, -0.0350],
    [0.303, 0.1400, 0.0050, 0.1810, 0.0580, 0.2220, 0.0875, 0.2370, -0.0350],
    [0.365, 0.1360, 0.0020, 0.1720, 0.0390, 0.2120, 0.0620, 0.2260, -0.0340],
    [0.421, 0.1320, -0.0020, 0.1600, 0.0250, 0.2100, 0.0520, 0.2220, -0.0280],
    [0.473, 0.1280, -0.0100, 0.1580, 0.0210, 0.2190, 0.0565, 0.2300, -0.0020],
    [0.523, 0.1420, -0.0240, 0.1920, 0.0300, 0.2230, 0.0640, 0.2350, 0.0180],
    [0.575, 0.1430, -0.0250, 0.1890, 0.0410, 0.2090, 0.0660, 0.2220, 0.0240],
    [0.628, 0.1240, -0.0250, 0.1600, 0.0450, 0.1760, 0.0655, 0.1900, 0.0260],
    [0.681, 0.0980, -0.0250, 0.1260, 0.0450, 0.1420, 0.0655, 0.1570, 0.0260],
    [0.715, 0.0820, -0.0250, 0.1040, 0.0420, 0.1180, 0.0600, 0.1330, 0.0240],
    [0.735, 0.0740, -0.0250, 0.0920, 0.0360, 0.1040, 0.0520, 0.1190, 0.0200],
];
/// Roundness of the crest: across and how far it falls there. The strip of the cross stitch needs 5 mm on either side.
const ROUND: [f32; 2] = [0.0080, 0.0038];
/// The seam above the centre: from the upper corner of the centre it swings out into the shoulder and in again behind
/// the headrest.
const WING: [Vec2; 7] = [v2(0.1330, 0.4660), v2(0.1520, 0.4820), v2(0.1830, 0.5080), v2(0.1950, 0.5370), v2(0.1880, 0.5780), v2(0.1700, 0.6130), v2(0.1500, 0.6440)];
/// Double seam down the leather: height, and how far it lies from the crest to the back.
const SEAM: [[f32; 2]; 7] = [[-0.010, 0.17], [0.090, 0.13], [0.170, 0.15], [0.260, 0.16], [0.335, 0.20], [0.400, 0.36], [0.436, 0.60]];
/// Shell behind the backrest by height: half width, front edge, corner, back beside the middle, back in the middle.
const SHELL: [[f32; 6]; 10] = [
    [-0.060, 0.2340, 0.0100, -0.055, -0.092, -0.098],
    [0.060, 0.2370, 0.0420, -0.055, -0.092, -0.098],
    [0.180, 0.2430, 0.0420, -0.055, -0.092, -0.098],
    [0.290, 0.2430, 0.0230, -0.055, -0.092, -0.098],
    [0.380, 0.2310, -0.0160, -0.055, -0.090, -0.096],
    [0.440, 0.2310, -0.0240, -0.045, -0.084, -0.092],
    [0.490, 0.2370, 0.0000, -0.018, -0.072, -0.086],
    [0.550, 0.2330, 0.0180, 0.002, -0.058, -0.080],
    [0.620, 0.1980, 0.0220, 0.006, -0.052, -0.074],
    [0.712, 0.1370, 0.0200, 0.004, -0.050, -0.068],
];

pub fn build(m: &mut MeshBuffer) {
    for side in [1.0f32, -1.0] {
        let mut seat = MeshBuffer::default();
        backrest(&mut seat, side);
        cushion(&mut seat, side);
        shell(&mut seat, side);
        base(&mut seat, side);
        m.append(&seat, Mat4::from_translation(v(SEAT_X * side, 0.0, SLIDE)));
    }
}

/// Backrest coordinates: x across, `s` along the back, `d` forward of its plane.
fn back(x: f32, s: f32, d: f32) -> Vec3 {
    let (sn, cs) = LEAN.sin_cos();
    HIP + v(x, s * cs + d * sn, d * cs - s * sn)
}

fn forward() -> Vec3 {
    v(0.0, LEAN.sin(), LEAN.cos())
}

/// Depth of the double seam at a height.
fn flank_depth(s: f32) -> f32 {
    mix(lookup(&BOLSTER_BACK, s, 6), -0.045, lookup(&SEAM, s, 1))
}

/// How much lower the upper edge of the centre lies at `x` than in the middle.
fn fall(x: f32) -> f32 {
    PEAK[1] * (x.abs() - PEAK[0]).max(0.0)
}

/// A fold drawn from `a` to `b`: a soft valley `w` wide and `depth` deep between two low ridges, fading at both ends.
fn crease(q: Vec2, a: Vec2, b: Vec2, w: f32, depth: f32) -> f32 {
    let (along, far) = (b - a, q - a);
    let t = far.dot(along) / along.length_squared();
    if !(0.0..=1.0).contains(&t) {
        return 0.0;
    }
    let r = far.perp_dot(along).abs() / along.length() / w;
    depth * (t * std::f32::consts::PI).sin() * (0.55 * (-((r - 1.9) / 1.1).powi(2)).exp() - (-r * r).exp())
}

/// Fold as (from, to, width, depth).
type Fold = (Vec2, Vec2, f32, f32);
/// Folds of the backrest's centre in (|x|, height along the back): the cloth is drawn towards the hips, where back and
/// cushion pull at it.
const BACK_FOLDS: [Fold; 4] = [
    (v2(0.156, -0.006), v2(0.046, 0.026), 0.0110, 0.0020),
    (v2(0.156, 0.030), v2(0.030, 0.072), 0.0120, 0.0026),
    (v2(0.156, 0.078), v2(0.066, 0.118), 0.0105, 0.0015),
    (v2(0.145, 0.350), v2(0.068, 0.286), 0.0130, 0.0013),
];
/// Suede side of the bolsters in the same coordinates: at the hips, in the waist below the shoulders and in the shoulder.
/// The cloth under "SVJ" stays smooth.
const FLANK_FOLDS: [Fold; 5] = [
    (v2(0.150, 0.012), v2(0.206, 0.066), 0.0095, 0.0018),
    (v2(0.150, 0.052), v2(0.198, 0.096), 0.0085, 0.0011),
    (v2(0.142, 0.300), v2(0.200, 0.336), 0.0110, 0.0012),
    (v2(0.128, 0.448), v2(0.198, 0.414), 0.0110, 0.0019),
    (v2(0.140, 0.500), v2(0.200, 0.462), 0.0100, 0.0013),
];
/// Leather side of the bolsters in (forward of the back's plane, height along the back): fine creases low down.
const SIDE_FOLDS: [Fold; 3] = [
    (v2(0.022, 0.014), v2(0.092, 0.040), 0.0060, 0.0009),
    (v2(0.018, 0.044), v2(0.102, 0.066), 0.0065, 0.0012),
    (v2(0.022, 0.086), v2(0.096, 0.094), 0.0060, 0.0007),
];
/// Cushion's centre in (|x|, z).
const SEAT_FOLDS: [Fold; 4] = [
    (v2(0.124, -0.056), v2(0.046, -0.044), 0.0100, 0.0014),
    (v2(0.128, -0.002), v2(0.026, 0.052), 0.0120, 0.0024),
    (v2(0.156, 0.056), v2(0.090, 0.100), 0.0115, 0.0018),
    (v2(0.166, 0.192), v2(0.078, 0.136), 0.0130, 0.0020),
];
/// Suede side of its bolsters in (|x|, z).
const THIGH_FOLDS: [Fold; 3] = [
    (v2(0.124, 0.006), v2(0.184, 0.034), 0.0095, 0.0014),
    (v2(0.146, 0.078), v2(0.196, 0.116), 0.0110, 0.0016),
    (v2(0.166, 0.196), v2(0.206, 0.168), 0.0100, 0.0012),
];
/// Front roll in (|x|, z): short pulls that start in the seam behind it.
const ROLL_FOLDS: [Fold; 3] = [
    (v2(0.050, 0.262), v2(0.074, 0.340), 0.0120, 0.0013),
    (v2(0.112, 0.240), v2(0.120, 0.330), 0.0130, 0.0016),
    (v2(0.152, 0.236), v2(0.140, 0.300), 0.0100, 0.0010),
];

fn folds(list: &[Fold], x: f32, y: f32) -> f32 {
    // One half pulls a little harder than the other: cloth is never symmetric.
    let (q, share) = (v2(x.abs(), y + if x < 0.0 { 0.006 } else { 0.0 }), if x < 0.0 { 0.75 } else { 1.0 });
    list.iter().map(|&(a, b, w, d)| crease(q, a, b, w, d * share)).sum()
}

/// Relief of the backrest's centre.
fn back_relief(p: Vec3) -> Vec3 {
    let (s, d) = on_back(p);
    if d < lookup(&CENTRE, s, 2) - 0.020 {
        return p;
    }
    p + forward() * (folds(&BACK_FOLDS, p.x, s) + swell(p.x, s))
}

/// Height along the back and depth in front of its plane.
fn on_back(p: Vec3) -> (f32, f32) {
    let ((sn, cs), q) = (LEAN.sin_cos(), p - HIP);
    (q.y * cs - q.z * sn, q.y * sn + q.z * cs)
}

/// Foam under cloth is nowhere quite even: broad, shallow swellings of three directions that never line up.
fn swell(x: f32, y: f32) -> f32 {
    let wave = |a: f32, b: f32, c: f32| (x * a + y * b + c).sin();
    0.00034 * wave(61.0, 38.0, 0.7) + 0.00028 * wave(-43.0, 74.0, 2.1) + 0.00022 * wave(97.0, -29.0, 4.4)
}

/// Share of a relief that is left at `x` metres before the crest: the strip of the cross stitch lies smooth.
fn before_crest(x: f32) -> f32 {
    ((x - 0.007) / 0.012).clamp(0.0, 1.0)
}

/// Relief of the backrest's bolsters: suede inside the crest, leather outside.
fn flank_relief(p: Vec3) -> Vec3 {
    let (s, d) = on_back(p);
    let crest = lookup(&BOLSTER_BACK, s, 5) - p.x.abs();
    if crest > 0.0 {
        return p + forward() * ((folds(&FLANK_FOLDS, p.x, s) + swell(p.x, s)) * before_crest(crest));
    }
    let k = p.x.signum();
    p + Vec3::X * (k * folds(&SIDE_FOLDS, d * k, s) * before_crest(lookup(&BOLSTER_BACK, s, 6) - d))
}

/// Relief of the cushion's bolsters. `side` is the door's.
fn thigh_relief(p: Vec3, side: f32) -> Vec3 {
    let crest = if p.x * side > 0.0 { lookup(&DOOR_BOLSTER, p.z, 2) } else { lookup(&BOLSTER, p.z, 2) } - p.x.abs();
    p + Vec3::Y * ((folds(&THIGH_FOLDS, p.x, p.z) + swell(p.x, p.z)) * before_crest(crest))
}

/// Relief of the front roll, on its upper side.
fn roll_relief(p: Vec3) -> Vec3 {
    p + Vec3::Y * ((folds(&ROLL_FOLDS, p.x, p.z) + swell(p.x, p.z)) * ((p.y - 0.290) / 0.030).clamp(0.0, 1.0))
}

/// Relief of the cushion's centre.
fn seat_relief(p: Vec3) -> Vec3 {
    if p.y < lookup(&SEAT, p.z, 1) - 0.022 {
        return p;
    }
    p + Vec3::Y * (folds(&SEAT_FOLDS, p.x, p.z) + swell(p.x, p.z))
}

fn backrest(m: &mut MeshBuffer, side: f32) {
    let mut centre = part(|m| {
        let rows: Vec<Vec<Vec3>> = CENTRE
            .iter()
            .map(|&[s, c, d]| {
                let high = ((s - PEAK[2]) / (CENTRE[6][0] - PEAK[2])).max(0.0);
                [(-c, d - 0.0070), (-c * 0.78, d), (-c * 0.46, d + 0.0010), (-PEAK[0], d), (PEAK[0], d), (c * 0.46, d + 0.0010), (c * 0.78, d), (c, d - 0.0070), (c, d - 0.045), (0.0, d - 0.052), (-c, d - 0.045)].map(|(x, d)| back(x, s - high * fall(x), d)).to_vec()
            })
            .collect();
        pad_with(m, &[(0, M::AlcantaraBlack)], &rows, 7, 12, 0.0060, back_relief);
    });
    // Pad behind the shoulder blades: it goes on where the centre ends and stands free above, with cut corners.
    const TOP: [[f32; 2]; 5] = [[0.0, 0.5660], [0.0640, 0.5650], [0.0720, 0.5610], [0.1080, 0.5330], [0.1190, 0.5160]];
    let mut upper = part(|m| {
        let rows: Vec<Vec<Vec3>> = [-0.1190f32, -0.1040, -0.0880, -0.0720, -0.0600, -0.0300, 0.0, 0.0300, 0.0600, 0.0720, 0.0880, 0.1040, 0.1190]
            .iter()
            .map(|&x| {
                let (top, side) = (lookup(&TOP, x.abs(), 1), ((x.abs() - 0.100) / 0.024).max(0.0).powi(2) * 0.0040);
                [(0.4250, 0.0050), (0.4600_f32.min(top - 0.0780), 0.0055), (0.4900_f32.min(top - 0.0500), 0.0100), (top - 0.0260, 0.0190), (top - 0.0090, 0.0205), (top - 0.0010, 0.0140), (top, 0.0040), (top - 0.0060, -0.0070), (top - 0.0350, -0.0130), (0.4250, -0.0300)].map(|(s, d)| back(x, s, d - side)).to_vec()
            })
            .collect();
        pad(m, &[(0, M::AlcantaraBlack)], &rows, 5, 4, 0.0070);
    });
    // Cloth behind the opening under the headrest.
    let ground = part(|m| {
        let rows: Vec<Vec<Vec3>> = [(0.480f32, 0.150f32), (0.540, 0.158), (0.600, 0.146), (0.660, 0.120), (0.715, 0.094)].iter().map(|&(s, w)| [(-w, -0.030), (0.0, -0.034), (w, -0.030), (w, -0.044), (0.0, -0.046), (-w, -0.044)].map(|(x, d)| back(x, s, d)).to_vec()).collect();
        pad(m, &[(0, M::AlcantaraBlack)], &rows, 3, 3, 0.004);
    });
    let mut flank = part(|m| {
        for k in [1.0f32, -1.0] {
            let rows: Vec<Vec<Vec3>> = BOLSTER_BACK
                .iter()
                .map(|&[s, root, low, fold, mid, crest, h, out, deep]| {
                    let (near, thin) = (mix(root, crest, 0.25), (h - deep).min(0.050));
                    [(root, low), (mix(root, fold, 0.52), mix(low, mid, 0.58)), (fold, mid), (crest - ROUND[0], h - ROUND[1]), (crest, h), (crest + ROUND[0], h - ROUND[1]), (out, h - thin * 0.46), (out - 0.0020, mix(h - thin * 0.46, deep, 0.60)), (out - 0.0080, deep), (mix(out - 0.0080, near, 0.16), mix(deep, deep.min(low - 0.0140), 0.16)), (near, deep.min(low - 0.0140))].map(|(x, d)| back(x * k, s, d)).to_vec()
                })
                .collect();
            pad_with(m, &[(0, M::AlcantaraBlack), (4, M::LeatherBlack), (10, M::AlcantaraBlack)], &rows, 7, 10, 0.0080, flank_relief);
        }
    });

    let skin = Skin::new(&centre, -forward());
    let wide = Skin::new(&flank, -forward());
    let shoulders = Skin::new(&upper, -forward());
    let pair = |k: f32| if k > 0.0 { [M::AlcantaraBlack, M::LeatherBlack] } else { [M::LeatherBlack, M::AlcantaraBlack] };
    for k in [1.0f32, -1.0] {
        // Crosses right on the joint of Alcantara and leather along the crest.
        let crest: Vec<Vec3> = BOLSTER_BACK.iter().map(|q| back(q[5] * k, q[0], 0.3)).collect();
        seam(m, &wide, &wide.trace(&curve(&crest), 0.006), Kind::Cross, Some(pair(k)));
        let wing = WING.map(|q| back(q.x * k, q.y, 0.3));
        seam(m, &wide, &wide.trace(&curve(&wing), 0.005), Kind::Single, Some([M::AlcantaraBlack; 2]));
        // The pad's front is sewn to its sides.
        let edge = [v2(0.0980, 0.5330), v2(0.1060, 0.5230), v2(0.1130, 0.5050), v2(0.1180, 0.4760)].map(|q| back(q.x * k, q.y, 0.3));
        seam(m, &shoulders, &shoulders.trace(&curve(&edge), 0.005), Kind::Single, Some([M::AlcantaraBlack; 2]));
        // Double seam down the leather: it leaves the shoulder at the back and nears the crest below.
        let from_side = Skin::new(&flank, v(-k, 0.0, 0.0));
        let outer: Vec<Vec3> = SEAM.iter().rev().map(|&[s, _]| back(0.6 * k, s, flank_depth(s))).collect();
        seam(m, &from_side, &from_side.trace(&curve(&outer), 0.006), Kind::Double, Some([M::LeatherBlack; 2]));
    }
    // The Y: a stem down the middle that forks at the hips and runs out under the bolsters.
    let y = Inlay {
        stem: [v2(0.0190, 0.4970), v2(0.0195, 0.4000), v2(0.0180, 0.2750)].to_vec(),
        outer: [v2(0.0180, 0.2750), v2(0.0225, 0.2360), v2(0.0540, 0.1840), v2(0.1500, 0.0720)].to_vec(),
        inner: [v2(0.0, 0.1770), v2(0.0060, 0.1755), v2(0.0110, 0.1710), v2(0.0240, 0.1530), v2(0.0640, 0.1100), v2(0.1500, 0.0140)].to_vec(),
    };
    inlay(m, &y, &skin, M::AlcantaraBlack, |q| skin.on(back(q.x, q.y, 0.3)).map(|c| (c, forward())));
    emblem(m, &wide, side);
    headrest(m);
    let at = unseen::back(HIP, LEAN, side);
    unseen::leave_out(&mut centre, at, true, &unseen::BACK_CENTRE);
    unseen::leave_out(&mut upper, at, true, &unseen::BACK_UPPER);
    unseen::leave_out(&mut flank, at, true, &unseen::BACK_FLANK);
    for piece in [&centre, &upper, &ground, &flank] {
        m.append(piece, Mat4::IDENTITY);
    }
}

/// Headrest by height above the ground, its face upright: half width of the suede front, half width over all, how far
/// forward the middle of the face lies. Its widest place is a little above the middle. `pad` rounds it off 12 mm above the
/// last row: the measured top is Y 1.069.
const HEAD: [[f32; 4]; 9] = [
    [0.8880, 0.0815, 0.1030, -0.2490],
    [0.9040, 0.0830, 0.1080, -0.2440],
    [0.9250, 0.0880, 0.1190, -0.2390],
    [0.9550, 0.1030, 0.1370, -0.2355],
    [0.9850, 0.1130, 0.1480, -0.2345],
    [1.0130, 0.1070, 0.1430, -0.2355],
    [1.0350, 0.0860, 0.1230, -0.2385],
    [1.0480, 0.0680, 0.1010, -0.2425],
    [1.0570, 0.0480, 0.0740, -0.2470],
];
/// Where the leather of its sides ends and the carbon back begins, and the back itself.
const HEAD_BACK: [f32; 2] = [-0.3120, -0.3330];

fn headrest(m: &mut MeshBuffer) {
    let mut head = part(|m| {
        let rows: Vec<Vec<Vec3>> = HEAD
            .iter()
            .map(|&[y, face, w, z]| {
                let turn = mix(face, w, 0.62);
                [(-face, z - 0.0050), (-face * 0.52, z - 0.0005), (0.0, z), (face * 0.52, z - 0.0005), (face, z - 0.0050), (turn, z - 0.0190), (w, mix(z, HEAD_BACK[0], 0.62)), (w * 0.985, HEAD_BACK[0]), (0.0, HEAD_BACK[0] - 0.004), (-w * 0.985, HEAD_BACK[0]), (-w, mix(z, HEAD_BACK[0], 0.62)), (-turn, z - 0.0190)].map(|(x, z)| v(x, y, z)).to_vec()
            })
            .collect();
        pad(m, &[(0, M::AlcantaraBlack), (4, M::LeatherBlack)], &rows, 6, 7, 0.0120);
    });
    // Leather post between backrest and headrest.
    let mut post = part(|m| {
        let rows: Vec<Vec<Vec3>> = [(0.780f32, -0.276f32), (0.840, -0.285), (0.900, -0.290)].iter().map(|&(y, z)| [(-0.0440, z - 0.002), (0.0, z), (0.0440, z - 0.002), (0.0500, z - 0.012), (0.0500, z - 0.036), (-0.0500, z - 0.036), (-0.0500, z - 0.012)].map(|(x, z)| v(x, y, z)).to_vec()).collect();
        pad(m, &[(0, M::LeatherBlack)], &rows, 4, 6, 0.004);
    });
    let front = Skin::new(&post, -Vec3::Z);
    for x in [-0.0400f32, 0.0400] {
        seam(m, &front, &front.trace(&[v(x, 0.900, 0.0), v(x, 0.800, 0.0)], 0.006), Kind::Single, Some([M::LeatherBlack; 2]));
    }
    // Carbon back.
    let outline: Vec<Vec2> = HEAD[1..].iter().map(|q| v2(q[2] - 0.003, q[0])).chain(HEAD[1..].iter().rev().map(|q| v2(0.003 - q[2], q[0]))).collect();
    const N: usize = 96;
    let c = v2(0.0, 0.980);
    let ring = |d: f32, k: f32, z: f32| -> Vec<Vec3> { polar_about(&offset(&rounded(&outline, 0.012, 3), d), c, N).iter().map(|p| (c + (*p - c) * k).extend(z)).collect() };
    let first = m.vertices.len();
    let [z, end] = HEAD_BACK;
    loops(m, surf(M::CarbonTwillGloss), &[ring(-0.010, 0.60, z - 0.0030), ring(-0.0060, 1.0, z - 0.0020), ring(0.0015, 1.0, z - 0.0010), ring(0.0025, 1.0, z - 0.0100), ring(-0.0040, 1.0, end + 0.0040), ring(-0.0100, 0.94, end), ring(-0.0100, 0.60, end - 0.0040), ring(-0.0100, 0.25, end - 0.0060), ring(-0.0100, 0.0, end - 0.0060)], Facing::Away(v(0.0, c.y, mix(z, end, 0.5))));
    flat_grain(m, first, frame(v(0.0, c.y, end), Vec3::Z, Vec3::Y));

    let face = Skin::new(&head, -Vec3::Z);
    // The front of the cover is sewn to its sides beside the face; both seams run on over the crown to the back, so they
    // are laid on the head as seen from above its front.
    let over = Skin::new(&head, v(0.0, -1.0, -1.0).normalize());
    let [top, x, _, z] = HEAD[HEAD.len() - 1];
    for k in [1.0f32, -1.0] {
        let line: Vec<Vec3> = HEAD.iter().map(|q| v(q[1] * k, q[0].max(HEAD[0][0] + 0.0030), 0.0)).collect();
        let mut run = face.trace(&curve(&line), 0.005);
        // It turns from the face to the crown in a bend, not in a corner.
        run.retain(|c| c.p.y < top - 0.0050);
        let from = run[run.len() - 1].p;
        run.pop();
        run.extend(over.trace(&curve(&[from, v(x * 1.04 * k, top + 0.0025, z - 0.0055), v(x * 0.92 * k, top + 0.0095, z - 0.0095), v(x * 0.85 * k, top + 0.0120, z - 0.0190), v(x * 0.84 * k, top + 0.0120, HEAD_BACK[0] + 0.0060)]), 0.003));
        seam(m, &over, &run, Kind::Double, Some(if k > 0.0 { [M::AlcantaraBlack, M::LeatherBlack] } else { [M::LeatherBlack, M::AlcantaraBlack] }));
    }
    // The shield is embroidery, so it takes thread and cloth instead of enamel.
    let mut shield = part(|m| {
        if let Some(c) = face.on(v(0.0, 0.9760, 0.0)) {
            let f = frame(c.p, c.n, Vec3::Y);
            crest(m, surf(M::BadgeGold), f, 0.0780);
            // Sewn down: every point keeps its height over the cloth below it.
            let inv = f.inverse();
            for q in &mut m.vertices {
                if let Some(c) = face.on(q.pos()) {
                    let h = inv.transform_point3(q.pos()).z;
                    q.position = (c.p + c.n * (h * 0.45 - 0.0002)).to_array();
                }
            }
        }
    });
    for q in &mut shield.vertices {
        let mat = if q.material() == M::BadgeGold as u32 { M::StitchAccent } else { M::AlcantaraBlack };
        q.material_part = (q.material_part & 0xffff_0000) | mat as u32;
    }
    let at = Mat4::IDENTITY;
    unseen::leave_out(&mut head, at, true, &unseen::HEAD);
    unseen::leave_out(&mut post, at, true, &unseen::POST);
    for piece in [&head, &post, &shield] {
        m.append(piece, Mat4::IDENTITY);
    }
}

/// Right half of a Y let into a cushion. The stem runs from its end to the fork; there the outer edge of
/// the leg takes over from it, and the inner edge starts on the centre line. Without legs it is a plain band.
struct Inlay {
    stem: Vec<Vec2>,
    outer: Vec<Vec2>,
    inner: Vec<Vec2>,
}

/// The band lies almost level with the cloth, which is turned under and stands over its edges.
const INLAY: f32 = 0.0003;

/// Accent leather in the shape of a Y, the cloth sewn down along all its edges. `on` finds the spot below a point
/// of the drawing and the direction it was looked up from.
fn inlay(m: &mut MeshBuffer, y: &Inlay, skin: &Skin, cloth: M, on: impl Fn(Vec2) -> Option<(Contact, Vec3)>) {
    // Finer than the cloth below, or its folds come out through the band.
    const ACROSS: usize = 14;
    // Lifted along the view, not along the normals, so that it does not fold over itself in a seam.
    // The band is padded: full in the middle, drawn down to its seams at both edges. `full`: how much of that, 0 to 1.
    let lifted = |full: f32, j: usize, q: Vec2| {
        let u = (j as f32 / ACROSS as f32 * 2.0 - 1.0).abs();
        on(q).map(|(c, up)| c.p + up * (INLAY * (1.0 + 2.8 * full * (1.0 - u.powi(4))) / c.n.dot(up).max(0.4)))
    };
    let Some((_, out)) = on(y.stem[y.stem.len() / 2]) else { return };
    let along = |p: &[Vec2]| -> Vec<Vec2> { spline(&p.iter().map(|q| q.extend(0.0)).collect::<Vec<_>>(), 20).iter().map(|q| q.truncate()).collect() };
    // Both edges of a leg get the same number of points, evenly spread.
    let evenly = |p: Vec<Vec2>| -> Vec<Vec2> {
        const N: usize = 90;
        let far: Vec<f32> = p.windows(2).scan(0.0, |sum, w| { *sum += w[0].distance(w[1]); Some(*sum) }).collect();
        (0..=N)
            .map(|k| {
                let d = far[far.len() - 1] * k as f32 / N as f32;
                let i = far.partition_point(|f| *f < d).min(far.len() - 1);
                let from = if i == 0 { 0.0 } else { far[i - 1] };
                p[i].lerp(p[i + 1], ((d - from) / (far[i] - from).max(1e-9)).clamp(0.0, 1.0))
            })
            .collect()
    };
    // Towards the fork the pieces run out flat, or they would gape where they meet. `toward`: it lies at the last rung of
    // the stem, whose other end is open.
    let fork = !y.outer.is_empty();
    let mut lay = |rungs: Vec<Vec<Vec2>>, toward: bool| {
        let n = (rungs.len() - 1) as f32;
        let full = |i: usize| if fork { let t = (if toward { n - i as f32 } else { i as f32 } / n / 0.35).min(1.0); t * t * (3.0 - 2.0 * t) } else { 1.0 };
        let rows: Vec<Vec<Vec3>> = rungs.into_iter().enumerate().filter_map(|(i, r)| r.into_iter().enumerate().map(|(j, q)| lifted(full(i), j, q)).collect()).collect();
        if rows.len() > 2 {
            veneer(m, surf(M::LeatherAccent), &needed(rows, 0.00003), INLAY + 0.0010, out, true);
        }
    };
    let stem = along(&y.stem);
    let legs = if y.outer.is_empty() { None } else { Some((evenly(along(&y.outer)), evenly(along(&y.inner)))) };
    // Rungs of the stem sag towards the fork until the last one runs through it.
    let last = stem.len() - 1;
    let sag = legs.as_ref().map_or(0.0, |(_, inner)| inner[0].y - stem[last].y);
    lay(stem
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let sag = ((i as f32 / last as f32 - 0.55) / 0.45).max(0.0).powi(2) * sag;
            (0..=ACROSS).map(|j| { let u = j as f32 / ACROSS as f32 * 2.0 - 1.0; v2(q.x * u, q.y + sag * (1.0 - u.abs())) }).collect()
        })
        .collect(), true);
    let turned = |p: &[Vec2], k: f32| -> Vec<Vec2> { p.iter().map(|q| v2(q.x * k, q.y)).collect() };
    // Edges, each with a direction that leads into the band.
    let mut edges: Vec<(Vec<Vec2>, Vec2)> = Vec::new();
    if let Some((outer, inner)) = &legs {
        for k in [1.0f32, -1.0] {
            // The legs start a hair further on, so that the pieces do not share an edge.
            lay(outer
                .iter()
                .zip(inner)
                .enumerate()
                .map(|(i, (a, b))| {
                    let (a, b) = if i == 0 { (a.lerp(outer[1], 0.004), b.lerp(inner[1], 0.004)) } else { (*a, *b) };
                    (0..=ACROSS).map(|j| a.lerp(b, j as f32 / ACROSS as f32) * v2(k, 1.0)).collect()
                })
                .collect(), false);
        }
        // Round the crotch in one go.
        let mut crotch: Vec<Vec2> = turned(&inner[1..], -1.0).into_iter().rev().collect();
        crotch.extend(inner);
        edges.push((crotch, v2(0.0, stem[last].y - inner[0].y)));
    }
    for k in [1.0f32, -1.0] {
        let mut side = stem.clone();
        side.extend(legs.iter().flat_map(|(outer, _)| outer[1..].iter()));
        edges.push((turned(&side, k), v2(-k, 0.0)));
    }
    for (edge, inwards) in edges {
        let mut line: Vec<Contact> = edge.iter().filter_map(|q| on(*q).map(|c| c.0)).collect();
        // The crotch is judged at its bottom, the sides at the stem.
        let i = if inwards.x == 0.0 { edge.len() / 2 } else { stem.len() / 2 };
        let [Some(a), Some(ahead), Some(inside)] = [edge[i], edge[i + 1], edge[i] + inwards.normalize_or_zero() * 0.002].map(|q| on(q).map(|c| c.0)) else { continue };
        // The turned cloth lies to the left of the line, the band to its right.
        if a.n.cross(ahead.p - a.p).dot(inside.p - a.p) > 0.0 {
            line.reverse();
        }
        seam(m, skin, &line, Kind::Hem, Some([cloth; 2]));
    }
}

/// "SVJ" embroidered on the outer bolster, traced from a photograph: S and V are one zigzag, the J is red.
/// On the car's left it reads downwards, on the right it is turned round.
fn emblem(m: &mut MeshBuffer, skin: &Skin, side: f32) {
    // Edge to edge across the stroke, in the photograph's pixels, y down.
    const SV: [[f32; 4]; 12] = [
        [142.0, 119.0, 134.0, 118.0], [211.0, 266.0, 200.0, 288.0], [211.0, 266.5, 216.0, 308.0], [212.0, 264.0, 232.0, 307.0], [237.0, 188.0, 262.0, 232.0], [254.0, 190.0, 262.5, 234.0],
        [309.0, 325.0, 298.0, 312.0], [306.0, 334.0, 294.0, 318.0], [281.0, 403.0, 261.0, 378.0], [281.0, 411.0, 270.0, 424.0], [367.0, 477.0, 358.0, 482.0], [394.0, 557.0, 387.0, 556.0],
    ];
    const J: [[f32; 4]; 4] = [[220.0, 387.0, 211.0, 384.0], [258.0, 476.0, 249.0, 490.0], [269.0, 483.0, 270.0, 526.0], [402.0, 564.0, 414.0, 627.0]];
    // In the photograph the bolster's edge leans; this turns it upright, x outboard and y up the back.
    let (up, scale) = (v2(-0.36, 0.933), 0.1300 / 509.0);
    let upright = |x: f32, y: f32| {
        let q = v2(x - 275.0, 372.0 - y) * scale;
        v2(q.dot(v2(up.y, -up.x)), q.dot(up))
    };
    // The bolster climbs steeply: seen square to the backrest, its width shows at this share.
    const STEEP: f32 = 0.62;
    let place = |q: Vec2| back((0.1960 + q.x * STEEP) * side, 0.1880 + q.y * side, 0.3);
    for (rungs, mat) in [(&SV[..], M::CaliperLogo), (&J[..], M::StartCoverRed)] {
        let mut rows: Vec<Vec<Vec3>> = Vec::new();
        for (i, w) in rungs.windows(2).enumerate() {
            let ends = [w[0], w[1]].map(|r| [upright(r[0], r[1]), upright(r[2], r[3])]);
            let n = (ends[0][0].distance(ends[1][0]).max(ends[0][1].distance(ends[1][1])) / 0.0040).ceil().max(1.0) as usize;
            for k in 0..n + usize::from(i + 2 == rungs.len()) {
                let t = k as f32 / n as f32;
                let (a, b) = (ends[0][0].lerp(ends[1][0], t), ends[0][1].lerp(ends[1][1], t));
                rows.extend((0..=3).map(|j| skin.on(place(a.lerp(b, j as f32 / 3.0))).map(|c| c.p + c.n * 0.0004)).collect::<Option<Vec<Vec3>>>());
            }
        }
        if rows.len() > 2 {
            lining(m, surf(mat), &rows, 0.0010, skin_out(skin));
        }
    }
}

fn skin_out(skin: &Skin) -> Vec3 {
    -skin.looks()
}

/// Cushion by Z: height of its middle and half width; its end is rounded 10 mm further on. The rows lean forward towards the seam before the roll.
const SEAT: [[f32; 3]; 8] = [[-0.100, 0.2700, 0.1180], [-0.060, 0.2520, 0.1180], [-0.020, 0.2410, 0.1230], [0.050, 0.2385, 0.1400], [0.120, 0.2415, 0.1570], [0.180, 0.2520, 0.1680], [0.225, 0.2680, 0.1720], [0.2488, 0.2785, 0.1720]];
/// How much further back the seam before the roll lies at the sides, and the half width that is measured at.
const ARC: [f32; 2] = [0.0440, 0.1680];
/// Bolster of the cushion by Z: the crest, its X, and the lower edge. Low beside the hips, highest beside the thighs,
/// and falling along the side of the front roll.
const BOLSTER: [[f32; 4]; 12] = [
    [-0.090, 0.2600, 0.1760, 0.215],
    [-0.066, 0.2630, 0.1790, 0.215],
    [-0.005, 0.2800, 0.1870, 0.215],
    [0.061, 0.3220, 0.1950, 0.215],
    [0.124, 0.3400, 0.2020, 0.215],
    [0.187, 0.3550, 0.2080, 0.216],
    [0.225, 0.3530, 0.2110, 0.217],
    [0.251, 0.3450, 0.2130, 0.218],
    [0.285, 0.3240, 0.2150, 0.219],
    [0.314, 0.2960, 0.2160, 0.220],
    [0.345, 0.2660, 0.2160, 0.221],
    [0.366, 0.2460, 0.2140, 0.222],
];
/// The same on the side of the door, solved from three cars together: the crest lies as high, but up to 40 mm further out,
/// and a level strip of leather follows it. Z, crest, its X, lower edge, width of the strip up to the double seam.
const DOOR_BOLSTER: [[f32; 5]; 13] = [
    [-0.090, 0.2600, 0.1860, 0.236, 0.0140],
    [-0.062, 0.2640, 0.2260, 0.242, 0.0240],
    [-0.030, 0.2760, 0.2340, 0.248, 0.0300],
    [0.012, 0.2980, 0.2390, 0.255, 0.0330],
    [0.061, 0.3230, 0.2430, 0.261, 0.0330],
    [0.124, 0.3410, 0.2430, 0.265, 0.0330],
    [0.187, 0.3550, 0.2390, 0.267, 0.0330],
    [0.225, 0.3530, 0.2350, 0.266, 0.0330],
    [0.251, 0.3450, 0.2310, 0.263, 0.0320],
    [0.285, 0.3260, 0.2250, 0.256, 0.0300],
    [0.314, 0.3030, 0.2180, 0.247, 0.0270],
    [0.345, 0.2760, 0.2110, 0.238, 0.0220],
    [0.366, 0.2580, 0.2060, 0.232, 0.0170],
];
/// Section of the front roll in (z, y), from the seam up over the edge under the knees and down the front.
const ROLL: [Vec2; 13] = [
    v2(0.2680, 0.2350),
    v2(0.2590, 0.2760),
    v2(0.2680, 0.2930),
    v2(0.2880, 0.3080),
    v2(0.3230, 0.3260),
    v2(0.3680, 0.3440),
    v2(0.4070, 0.3500),
    v2(0.4340, 0.3420),
    v2(0.4480, 0.3190),
    v2(0.4470, 0.2850),
    v2(0.4300, 0.2480),
    v2(0.3850, 0.2260),
    v2(0.3050, 0.2230),
];

/// How much further back the front seam of the cushion lies at `x`.
fn arc(x: f32) -> f32 {
    ARC[0] * (x / ARC[1]).powi(2)
}

fn cushion(m: &mut MeshBuffer, side: f32) {
    let mut centre = part(|m| {
        let rows: Vec<Vec<Vec3>> = SEAT
            .iter()
            .map(|&[z, y, c]| {
                let ahead = ((z - 0.060) / 0.170).clamp(0.0, 1.0);
                [(-c, y - 0.0060), (-c * 0.72, y), (-c * 0.36, y + 0.0005), (0.0, y), (c * 0.36, y + 0.0005), (c * 0.72, y), (c, y - 0.0060), (c, y - 0.045), (0.0, y - 0.050), (-c, y - 0.045)].map(|(x, y)| v(x, y, z - ahead * arc(x))).to_vec()
            })
            .collect();
        pad_with(m, &[(0, M::AlcantaraBlack)], &rows, 8, 12, 0.0100, seat_relief);
    });
    let mut roll = part(|m| {
        const HALF: f32 = 0.1780;
        let rows: Vec<Vec<Vec3>> = [-1.0f32, -0.78, -0.40, 0.0, 0.40, 0.78, 1.0]
            .iter()
            .map(|&u| {
                // Its rear edge follows the seam; the stuffing thins out towards the sides.
                let x = u * HALF;
                ROLL.iter()
                    .map(|q| {
                        let (rear, high) = (((0.400 - q.x) / 0.140).clamp(0.0, 1.0), ((q.y - 0.235) / 0.080).clamp(0.0, 1.0));
                        v(x, q.y - 0.0100 * u.powi(4) * high, q.x - rear * arc(x) - (1.0 - rear) * 0.0120 * u.powi(4))
                    })
                    .collect()
            })
            .collect();
        pad_with(m, &[(0, M::AlcantaraBlack)], &rows, 6, 10, 0.0260, roll_relief);
    });
    // Where a bolster leaves the centre: across, and its foot under the cloth.
    let root = |z: f32, h: f32| (lookup(&SEAT, z, 2) - 0.0040, (lookup(&SEAT, z, 1) - 0.0140).min(h - 0.012));
    let mut flank = part(|m| {
        let rows: Vec<Vec<Vec3>> = BOLSTER
            .iter()
            .map(|&[z, h, crest, low]| {
                let (inner, foot) = root(z, h);
                let (out, full) = (crest + 0.0120, ((h - foot) / 0.08).min(1.0));
                [(inner, foot), (mix(inner, crest, 0.44), mix(foot, h, 0.50)), (mix(inner, crest, 0.80), h - 0.0090 * full), (crest, h), (mix(crest, out, 0.66), h - 0.0060 * full), (out, mix(h, low, 0.36)), (out - 0.0030, low), (inner + 0.010, low)].map(|(x, y)| v(-x * side, y, z)).to_vec()
            })
            .collect();
        pad_with(m, &[(0, M::AlcantaraBlack), (3, M::LeatherBlack), (7, M::AlcantaraBlack)], &rows, 6, 8, 0.0100, |p| thigh_relief(p, side));
        // On the side of the door it hangs over the rim of the pan.
        let rows: Vec<Vec<Vec3>> = DOOR_BOLSTER
            .iter()
            .map(|&[z, h, crest, low, strip]| {
                let (inner, foot) = root(z, h);
                let (seam, out, full) = (crest + strip, crest + strip + 0.0120, ((h - foot) / 0.08).min(1.0));
                [
                    (inner, foot), (mix(inner, crest, 0.44), mix(foot, h, 0.50)), (mix(inner, crest, 0.80), h - 0.0110 * full), (crest, h), (mix(crest, seam, 0.50), h + 0.0015), (seam, h - 0.0015),
                    (seam + 0.0090, h - 0.0090 * full), (out, mix(h, low, 0.45)), (out - 0.0040, low), (out - 0.0420, low - 0.0340), (inner + 0.010, 0.2150),
                ]
                .map(|(x, y)| v(x * side, y, z))
                .to_vec()
            })
            .collect();
        pad_with(m, &[(0, M::AlcantaraBlack), (3, M::LeatherBlack), (9, M::AlcantaraBlack)], &rows, 6, 8, 0.0100, |p| thigh_relief(p, side));
    });
    let wide = Skin::new(&flank, -Vec3::Y);
    let crests: [Vec<Vec3>; 2] = [BOLSTER.iter().map(|q| v(-q[2] * side, 1.0, q[0])).collect(), DOOR_BOLSTER.iter().map(|q| v(q[2] * side, 1.0, q[0])).collect()];
    for crest in crests {
        seam(m, &wide, &wide.trace(&curve(&crest), 0.006), Kind::Cross, Some(if crest[0].x < 0.0 { [M::AlcantaraBlack, M::LeatherBlack] } else { [M::LeatherBlack, M::AlcantaraBlack] }));
    }
    let tunnel = Skin::new(&flank, v(side, 0.0, 0.0));
    let line: Vec<Vec3> = BOLSTER[1..].iter().map(|q| v(-0.6 * side, q[1] - 0.0190_f32.min((q[1] - q[3]) * 0.40), q[0])).collect();
    let mut sewn = part(|m| seam(m, &tunnel, &tunnel.trace(&curve(&line), 0.006), Kind::Double, Some([M::LeatherBlack; 2])));
    unseen::leave_out(&mut sewn, Mat4::from_scale(v(side, 1.0, 1.0)), false, &unseen::TUNNEL_SEAM);
    m.append(&sewn, Mat4::IDENTITY);
    let strip: Vec<Vec3> = DOOR_BOLSTER.iter().map(|q| v((q[2] + q[4]) * side, 1.0, q[0])).collect();
    seam(m, &wide, &wide.trace(&curve(&strip), 0.006), Kind::Double, Some([M::LeatherBlack; 2]));
    // The Y in two pieces that meet in the seam before the roll. The one on the seat is drawn from above, `y` is Z.
    let above = Skin::new(&centre, -Vec3::Y);
    let y = Inlay {
        stem: [v2(0.0175, 0.2560), v2(0.0180, 0.2440), v2(0.0195, 0.2280), v2(0.0220, 0.2080)].to_vec(),
        outer: [v2(0.0220, 0.2080), v2(0.0290, 0.1880), v2(0.0480, 0.1570), v2(0.1010, 0.0880), v2(0.1500, 0.0200)].to_vec(),
        inner: [v2(0.0, 0.1530), v2(0.0060, 0.1510), v2(0.0110, 0.1450), v2(0.0290, 0.1070), v2(0.0720, 0.0470), v2(0.1500, -0.0300)].to_vec(),
    };
    inlay(m, &y, &above, M::AlcantaraBlack, |q| above.on(v(q.x, 1.0, q.y)).map(|c| (c, Vec3::Y)));
    // A seam across just behind the legs of the Y, where the cushion turns up towards the backrest.
    let across = [v(-0.1130, 1.0, -0.0360), v(-0.0560, 1.0, -0.0240), v(0.0, 1.0, -0.0200), v(0.0560, 1.0, -0.0240), v(0.1130, 1.0, -0.0360)];
    seam(m, &above, &above.trace(&curve(&across), 0.006), Kind::Plain, Some([M::AlcantaraBlack; 2]));
    // The other one on the roll is drawn from above and a little ahead: `y` runs over the edge and down.
    let (view, down) = (v(0.0, -0.900, -0.436), v(0.0, -0.436, 0.900));
    let front = Skin::new(&roll, view);
    let over = |q: Vec2| front.on(Vec3::X * q.x + down * q.y - view).map(|c| (c, -view));
    let at = |i: usize| down.dot(v(0.0, ROLL[i].y, ROLL[i].x));
    // Its rear end stands almost along the view: the steps grow slowly there, or the curve runs back over itself.
    let rear = |d: f32| at(1) + d;
    let band = Inlay { stem: [v2(0.0160, rear(0.0003)), v2(0.0160, rear(0.0005)), v2(0.0161, rear(0.0010)), v2(0.0162, rear(0.0024)), v2(0.0164, rear(0.0062)), v2(0.0168, rear(0.0172)), v2(0.0175, at(4)), v2(0.0185, at(6)), v2(0.0190, at(8)), v2(0.0190, at(9) + 0.004)].to_vec(), outer: Vec::new(), inner: Vec::new() };
    inlay(m, &band, &front, M::AlcantaraBlack, over);
    // The roll's side pieces are sewn to its top.
    for k in [1.0f32, -1.0] {
        let line = [v2(0.1660, at(3) - 0.030), v2(0.1640, at(4) - 0.020), v2(0.1580, at(5)), v2(0.1520, at(6)), v2(0.1470, at(8)), v2(0.1450, at(9))].map(|q| v(q.x * k, q.y, 0.0));
        let sewn: Vec<Contact> = curve(&line).iter().filter_map(|q| over(q.truncate()).map(|c| c.0)).collect();
        seam(m, &front, &sewn, Kind::Single, Some([M::AlcantaraBlack; 2]));
    }
    let at = Mat4::from_scale(v(side, 1.0, 1.0));
    unseen::leave_out(&mut centre, at, true, &unseen::SEAT_CENTRE);
    unseen::leave_out(&mut roll, at, true, &unseen::SEAT_ROLL);
    unseen::leave_out(&mut flank, at, false, &unseen::SEAT_FLANK);
    for piece in [&centre, &roll, &flank] {
        m.append(piece, Mat4::IDENTITY);
    }
}

/// Carbon tub under the cushions: back, sides and pan.
fn shell(m: &mut MeshBuffer, side: f32) {
    let s = surf(M::CarbonTwillGloss);
    // The rim runs below the double seam and stands clear of the leather all the way.
    let rows: Vec<Vec<Corner>> = SHELL
        .iter()
        .map(|&[t, out, lip, side, near, mid]| [(-out, lip, 0.0), (-out + 0.001, side, 0.022), (-out * 0.74, near, 0.030), (0.0, mid, 0.080), (out * 0.74, near, 0.030), (out - 0.001, side, 0.022), (out, lip, 0.0)].map(|(x, d, r)| (back(x, t, d), r)).to_vec())
        .collect();
    let back = net(&rows, false, 0.030, 5);
    let mut tub = part(|m| sheet(m, s, &back, 0.0042, -forward()));
    unseen::leave_out(&mut tub, unseen::back(HIP, LEAN, side), true, &unseen::SHELL);
    m.append(&tub, Mat4::IDENTITY);
    // Rubber strip over the cut edge along both flanks.
    for (i, k) in [(0, -1.0f32), (back[0].len() - 1, 1.0)] {
        let rim: Vec<Vec3> = back.iter().map(|r| r[i] - Vec3::X * 0.0021 * k).collect();
        tube(m, surf(M::RubberSeal), &rim, 0.0032, 10);
    }
    // Its side under the door bolster reaches further out: Z, rim on the tunnel's side, rim on the door's (height, across).
    let pan: Vec<Vec<Corner>> = [[-0.132f32, 0.2600, 0.2350, 0.2300], [-0.020, 0.2560, 0.2440, 0.2620], [0.130, 0.2640, 0.2600, 0.2720], [0.260, 0.2640, 0.2560, 0.2640], [0.350, 0.2380, 0.2280, 0.2280]]
        .iter()
        .map(|&[z, y, high, out]| {
            let mut row = [(-0.2280, y, 0.0), (-0.2240, 0.2220, 0.020), (-0.1820, 0.2030, 0.020), (0.1820, 0.2030, 0.020), (out - 0.0100, mix(0.2030, high, 0.48), 0.020), (out, high, 0.0)].map(|(x, y, r)| (v(x * side, y, z), r)).to_vec();
            if side < 0.0 {
                row.reverse();
            }
            row
        })
        .collect();
    let mut pan = part(|m| sheet(m, s, &net(&pan, false, 0.030, 5), 0.0042, -Vec3::Y));
    unseen::leave_out(&mut pan, Mat4::from_scale(v(side, 1.0, 1.0)), true, &unseen::PAN);
    m.append(&pan, Mat4::IDENTITY);
    // Filled front of the pan under the cushion's nose.
    let nose = rounded(&[v2(-0.1820, 0.2050), v2(0.1820, 0.2050), v2(0.2200, 0.2240), v2(0.2200, 0.2400), v2(-0.2200, 0.2400), v2(-0.2200, 0.2240)], 0.010, 4);
    extrude(m, s, Mat4::from_translation(Vec3::Z * 0.3420), &nose, &[], 0.0120, 0.0040);
}

fn base(m: &mut MeshBuffer, side: f32) {
    // Rails on the tub's cross members: the lower ones stay there, the upper ones slide with the seat.
    for x in [-0.150f32, 0.145] {
        bevel_box(m, surf(M::SteelDark), Mat4::from_translation(v(x, 0.1995, 0.080 - SLIDE)), v(0.0300, 0.0080, 0.420), 0.0015);
        bevel_box(m, surf(M::AluminumMachined), Mat4::from_translation(v(x, 0.2050, 0.085)), v(0.0180, 0.0060, 0.360), 0.0012);
    }
    // Slide lever ahead of the pan.
    let p = [v(-0.0700, 0.2070, 0.290), v(-0.0700, 0.1960, 0.375), v(0.0700, 0.1960, 0.375), v(0.0700, 0.2070, 0.290)];
    tube(m, surf(M::SatinBlackPlastic), &bend(&p, 0.020, 6), 0.0050, 14);
    // Lever and switch block on the sill side.
    let f = frame(v(0.2660 * side, 0.2400, 0.070), Vec3::X * side, Vec3::Y);
    extrude(m, surf(M::SatinBlackPlastic), shift(f, 0.0, 0.0, -0.0090), &rounded(&hexagon(0.0560, 0.0150, 0.0140), 0.004, 4), &[], 0.0150, 0.0018);
    for x in [-0.0230, 0.0070] {
        extrude(m, surf(M::AluminumMachined), shift(f, x, 0.0, 0.0050), &rounded(&hexagon(0.0125, 0.0055, 0.0040), 0.0014, 3), &[], 0.0045, 0.0010);
    }
    // Buckle beside the tunnel, its stalk bolted to the side of the rail.
    let q = v(-0.2040 * side, 0.2700, 0.020);
    let up = v(-0.05 * side, 0.96, 0.26).normalize();
    let low = q - up * 0.0370;
    tube(m, surf(M::SatinBlackPlastic), &bend(&[v(-0.1500 * side, low.y, low.z), low, q + up * 0.050], 0.0120, 6), 0.0050, 12);
    let b = frame(q + up * 0.0780, up, Vec3::Z);
    extrude(m, surf(M::SatinBlackPlastic), shift(b, 0.0, 0.0, -0.0360), &rounded(&[v2(-0.0100, -0.0165), v2(0.0100, -0.0165), v2(0.0100, 0.0165), v2(-0.0100, 0.0165)], 0.0045, 4), &[], 0.0520, 0.0024);
    extrude(m, surf(M::StartCoverRed), shift(b, 0.0, -0.0040, 0.0140), &rounded(&[v2(-0.0062, -0.0095), v2(0.0062, -0.0095), v2(0.0062, 0.0095), v2(-0.0062, 0.0095)], 0.0014, 3), &[], 0.0040, 0.0010);
}
