//! Dash below the padded top (`pad.rs`): fascia, knee panels, and what is let into them.
//!
//! The leather is a shelf that widens towards the doors, because the pad's edge runs forward there and the cord under
//! the leather does not. Leather and knee panel turn forward at both ends, round a shoulder towards the door.
use super::centre_vents;
use super::cut::punch;
use super::kit::*;
use super::pad::{self, edge as lip, foot};
use super::switches::{rack, Rack};
use super::vents::{End, PER};
use super::unseen;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec3};
use svj_core::MaterialId as M;

/// How far the upper edge of the leather lies under the overhang of the padded top, up to the middle vents and at the ends.
const TUCK: [f32; 2] = [0.0065, 0.0190];
/// How far the sheet swells over the straight line from the pad to the cord, a third and three quarters of the way down.
const SWELL: [f32; 2] = [0.0010, 0.0016];
/// Hollow of the middle vents: height of the leather's edge under them.
const CHIN: f32 = 0.6825;
/// Beside them the leather climbs to the pad: between which stations its edge does, the line behind it and the one after
/// that. The shoulder runs across the shelf. First the passenger's side, then the driver's.
const WALL: [[[f32; 2]; 3]; 2] = [[[0.1200, 0.1425], [0.1150, 0.1365], [0.1000, 0.1310]], [[0.1140, 0.1370], [0.1080, 0.1300], [0.0980, 0.1270]]];
/// Two lines of the leather that runs almost level from there to the screen (Z, height).
const LEVEL: [[f32; 2]; 2] = [[0.7140, 0.6835], [0.6800, 0.6745]];
/// Middle of the script on the passenger's side, and its length.
const SCRIPT: (Vec3, f32) = (v(-0.323, 0.679, 0.711), 0.152);
/// Lower edge of the leather in the middle of the car (Z), how much further back it lies at the ends, its height there, and
/// how much lower it hangs at the ends.
const BELLY: [f32; 4] = [0.651, -0.005, 0.651, 0.0070];
/// Outer limit by height: 7 mm clear of the door card and its speaker over the whole swing, where the shoulder ends
/// (Z 0.74 to 0.78). The real leather reaches 12 mm further out.
const DOOR: [[f32; 2]; 9] = [
    [0.470, 0.866], [0.560, 0.860], [0.600, 0.850], [0.625, 0.840], [0.650, 0.828], [0.700, 0.826], [0.715, 0.829], [0.730, 0.835], [0.770, 0.844],
];
/// Stations of the straight part.
const X: [f32; 43] = [
    0.0, 0.050, 0.082, 0.094, 0.102, 0.1065, 0.1095, 0.1112, 0.1126, 0.1139, 0.1150, 0.1161, 0.1174, 0.1188, 0.1205, 0.1222, 0.1240, 0.1258, 0.1275, 0.1292, 0.1310, 0.1330, 0.1360, 0.1395, 0.1425, 0.148, 0.158,
    0.173, 0.190, 0.208, 0.225, 0.243, 0.253, 0.320, 0.380, 0.420, 0.460, 0.507, 0.525, 0.543, 0.560, 0.579, 0.596,
];
/// The leather makes room for the cowl of the steering column between these two stations.
const COLUMN: [f32; 2] = [0.253, 0.507];
/// The shoulder from the third corner of the vent's lip on, corner for corner beside it. Both ends of the car agree within
/// 3 mm. First the way out at each corner, in the plane of the ground, and the radius of the corner.
const OUT: [([f32; 2], f32); 7] = [([0.0, -1.0], 0.020), ([0.25, -0.97], 0.030), ([0.62, -0.78], 0.040), ([0.66, -0.75], 0.030), ([0.85, -0.52], 0.022), ([1.0, 0.0], 0.030), ([1.0, 0.0], 0.0)];
/// Crest of the leather over the cord, then its corner at the door and its edge below the corner window.
const CREASE: [Vec3; 7] = [v(0.664, 0.6680, 0.7000), v(0.708, 0.6610, 0.6800), v(0.757, 0.6895, 0.7120), v(0.795, 0.7075, 0.7430), v(0.834, 0.7265, 0.7680), v(0.829, 0.7390, 0.9000), v(0.835, 0.7480, 1.1000)];
/// Lower edge of the leather. The cord ends in it.
const LOWER: [Vec3; 7] = [v(0.664, 0.6510, 0.6620), v(0.708, 0.6430, 0.6745), v(0.756, 0.6700, 0.7085), v(0.797, 0.6885, 0.7430), v(0.828, 0.7015, 0.7640), v(0.824, 0.7130, 0.8900), v(0.829, 0.7230, 1.1000)];
/// Belly of the suede below it: where it is fullest, where it turns under, and its underside.
const BELOW: [[Vec3; 3]; 7] = [
    [v(0.664, 0.5920, 0.6640), v(0.668, 0.5400, 0.6900), v(0.668, 0.5120, 0.7400)],
    [v(0.712, 0.5920, 0.6820), v(0.712, 0.5380, 0.7120), v(0.712, 0.5110, 0.7550)],
    [v(0.768, 0.5980, 0.7110), v(0.757, 0.5330, 0.7470), v(0.755, 0.5100, 0.7850)],
    [v(0.815, 0.6120, 0.7440), v(0.792, 0.5360, 0.7820), v(0.777, 0.5100, 0.8180)],
    [v(0.846, 0.6220, 0.7750), v(0.818, 0.5450, 0.8040), v(0.787, 0.5100, 0.8420)],
    [v(0.846, 0.6200, 0.8800), v(0.816, 0.5470, 0.8850), v(0.785, 0.5120, 0.8900)],
    [v(0.835, 0.6200, 0.9300), v(0.806, 0.5470, 0.9300), v(0.775, 0.5120, 0.9300)],
];
/// Joint of the round end panel, from the end of the cord down and round to the door.
const PANEL: [Vec3; 16] = [
    v(0.7185, 0.640, 0.690), v(0.7150, 0.628, 0.692), v(0.7165, 0.611, 0.689), v(0.7220, 0.598, 0.687), v(0.7285, 0.586, 0.690), v(0.7326, 0.572, 0.7056), v(0.7377, 0.557, 0.7187), v(0.7435, 0.545, 0.7305),
    v(0.7530, 0.5336, 0.7437), v(0.7612, 0.5250, 0.7646), v(0.7750, 0.519, 0.783), v(0.7910, 0.521, 0.795), v(0.8080, 0.535, 0.795), v(0.8240, 0.559, 0.794), v(0.8380, 0.592, 0.787), v(0.8440, 0.630, 0.782),
];

pub fn build(m: &mut MeshBuffer) {
    let end = part(|m| End::new().build(m));
    pad::build(m, |m| {
        super::cluster::cut(m);
        End::clear(m, 1.0);
        End::clear(m, -1.0);
    });
    let mut covers = shell();
    seams(m, &part(|m| {
        covers.iter().for_each(|c| m.append(c, Mat4::IDENTITY));
        behind_column(m);
    }));
    for (cover, blind) in covers.iter_mut().zip([&unseen::DASH_LEATHER[..], &unseen::DASH_KNEE]) {
        unseen::leave_out(cover, Mat4::IDENTITY, false, blind);
        m.append(cover, Mat4::IDENTITY);
    }
    behind_column(m);
    both(m, &part(|m| {
        shoulder(m);
        m.append(&end, Mat4::IDENTITY);
    }));
    grilles(m);
    centre_vents::build(m);
    lights(m);
}

fn belly(x: f32) -> f32 {
    BELLY[0] - BELLY[1] * (x / pad::END).powi(2)
}

/// Height of the leather's lower edge.
fn hang(x: f32) -> f32 {
    BELLY[2] - BELLY[3] * ((x.abs() - 0.250) / 0.400).clamp(0.0, 1.0)
}

/// Sections of the leather and of the knee panel at a station of the straight part.
fn section(x: f32) -> [Vec<Corner>; 2] {
    let p = |z: f32, y: f32, r: f32| (v(x, y, z), r);
    let smooth = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let tuck = mix(TUCK[0], TUCK[1], smooth((x.abs() - 0.360) / 0.200));
    let (l, b, low) = (lip(x) + tuck, belly(x), hang(x));
    // The leather comes down straight to the cord and turns under right above it.
    let (c, edge) = (b + 0.0070, low + 0.0080);
    // Into the hollow of the middle vents.
    let [wall, chin, low_chin] = WALL[usize::from(x > 0.0)].map(|[a, b]| 1.0 - smooth((x.abs() - a) / (b - a)));
    let shelf = |t: f32, k: usize| [mix(l, c, t), mix(foot(x), edge, t) + SWELL[k]];
    let [upper, crease] = [(0.35, 0), (0.75, 1)].map(|(t, k)| { let q = shelf(t, k); [0, 1].map(|i| mix(q[i], LEVEL[k][i], [chin, low_chin][k])) });
    let (start, top) = (mix(l, centre_vents::face(x, CHIN) - 0.0010, wall), mix(foot(x), CHIN, wall));
    [
        vec![p(start + mix(pad::STRIP - TUCK[0] + 0.0012, 0.0050, wall), top - 0.0050, 0.0), p(start, top, 0.0060), p(upper[0], upper[1], 0.060), p(crease[0], crease[1], 0.060), p(c, edge, 0.012), p(b + 0.013, low, 0.005), p(b + 0.026, low + 0.001, 0.0)],
        vec![p(b + 0.018, low + 0.005, 0.0), p(b + 0.011, low - 0.012, 0.006), p(b + 0.0095, 0.592, 0.034), p(b + 0.034, 0.541, 0.040), p(0.740, 0.512, 0.040), p(0.805, 0.503, 0.040), p(mix(1.006, 0.928, smooth((x.abs() - 0.500) / 0.020)), 0.495, 0.0)],
    ]
}

/// Sections of leather and knee panel round the shoulder on the driver's side, and the way out at each.
fn turned() -> (Vec<Vec<Corner>>, Vec<Vec<Corner>>, Vec<Vec3>) {
    let round: [f32; 9] = std::array::from_fn(|i| if i < 2 { 0.006 * i as f32 } else { OUT[i - 2].1 });
    let line = |p: [Vec3; 9]| round_row(&std::array::from_fn::<_, 9, _>(|i| (p[i], round[i])), false, &PER);
    let first = [X[X.len() - 1] + 0.010, X[X.len() - 1] + 0.026];
    let along = |k: usize, c: usize, rest: &dyn Fn(usize) -> Vec3| line(std::array::from_fn(|i| if i < 2 { section(first[i])[k][c].0 } else { rest(i - 2) }));
    let out = |i: usize| v(OUT[i].0[0], 0.0, OUT[i].0[1]).normalize();
    let way = line(std::array::from_fn(|i| if i < 2 { -Vec3::Z } else { out(i - 2) }));
    let lip = End::lip();
    let crease = along(0, 3, &|i| CREASE[i]);
    let upper: Vec<Vec3> = lip.iter().zip(&crease).map(|(a, b)| a.lerp(*b, 0.45)).collect();
    // The joint under the leather is as high as the cord, and only a line where the cord has ended.
    let cord = |i: usize| [1.0, 0.9, 0.3, 0.1, 0.1, 0.1, 0.1][i];
    let under = |i: usize, inwards: f32, down: f32| LOWER[i] - out(i) * inwards - Vec3::Y * down;
    let lower = along(0, 4, &|i| LOWER[i]);
    let fold = along(0, 5, &|i| under(i, 0.006, 0.003 + 0.005 * cord(i)));
    let end = along(0, 6, &|i| under(i, 0.020, 0.003 + 0.005 * cord(i)));
    // Its edge is tucked in under the tray.
    let foot = End::foot();
    let hem = |i: usize| lip[i] + (foot[i] - lip[i]).normalize_or_zero() * 0.0050 - Vec3::Y * 0.0045;
    let limit = |(p, r): Corner| (v(p.x.min(lookup(&DOOR, p.y, 1)), p.y, p.z), r);
    // From the bends of the straight part over to the tighter ones of the shoulder. Not beside the vent: there it wrinkles.
    let bend = |i: usize, from: f32, to: f32| { let t = ((lower[i].x - first[0]) / 0.120).clamp(0.0, 1.0); mix(from, to, t * t * (3.0 - 2.0 * t)) };
    let leather = (0..lip.len()).map(|i| vec![(hem(i), 0.0), (lip[i], 0.0035), (upper[i], 0.024), (crease[i], bend(i, 0.060, 0.008)), (lower[i], bend(i, 0.012, 0.004)), (fold[i], bend(i, 0.005, 0.002)), (end[i], 0.0)].into_iter().map(limit).collect()).collect();
    let short = |p: Vec3| v(p.x, p.y, p.z.min(0.930));
    let knee: [Vec<Vec3>; 7] = [
        along(1, 0, &|i| short(under(i, 0.014, 0.003 * cord(i)))),
        along(1, 1, &|i| short(under(i, 0.0045, 0.007 + 0.013 * cord(i)))),
        along(1, 2, &|i| BELOW[i][0]),
        along(1, 3, &|i| BELOW[i][1]),
        along(1, 4, &|i| BELOW[i][2]),
        along(1, 5, &|i| BELOW[i][2] + v(-0.016, -0.007, (0.930 - BELOW[i][2].z) * 0.45)),
        along(1, 6, &|i| v(BELOW[i][2].x - 0.030, 0.495, 0.932)),
    ];
    let round = [0.0, 0.006, 0.034, 0.044, 0.040, 0.030, 0.0];
    let knee = (0..lip.len()).map(|i| (0..7).map(|c| limit((knee[c][i], round[c]))).collect()).collect();
    (leather, knee, way)
}

/// Leather and suede of the whole dash, in two pieces: they end beside the steering column and turn forward there.
fn shell() -> [MeshBuffer; 2] {
    let up = [v(0.0, 0.3, -1.0), v(0.0, -1.0, -0.4)];
    let mats = [M::LeatherBlack, M::AlcantaraBlack];
    let (leather, knee, _) = turned();
    let ends = [leather, knee];
    std::array::from_fn(|k| {
        let end = &ends[k];
        let row = |x: &f32| section(*x)[k].clone();
        let other = |r: &Vec<Corner>| -> Vec<Corner> { r.iter().map(|&(p, r)| (v(-p.x, p.y, p.z), r)).collect() };
        let driver: Vec<Vec<Corner>> = X.iter().filter(|x| **x >= COLUMN[1]).map(row).chain(end.iter().cloned()).collect();
        let passenger: Vec<Vec<Corner>> = X.iter().rev().filter(|x| **x <= COLUMN[0]).map(row).chain(X.iter().skip(1).map(|x| row(&-x))).chain(end.iter().map(other)).collect();
        part(|m| {
            for rows in [driver, passenger] {
                let mut skin = net(&rows, false, 0.024, 1);
                if k == 0 {
                    stretch(&mut skin, &rows);
                } else {
                    swell(&mut skin);
                }
                tuck_in(&mut skin, [v(0.0, -0.6, 0.8), v(0.0, 0.2, 0.98)][k]);
                sheet(m, surf(mats[k]), &skin, 0.0030, up[k]);
            }
            super::cluster::cut(m);
            // The light switches are let in.
            punch(m, switches(), &rect(LIGHT[1] * 5.0 + 0.0070, LIGHT[2] - 0.0020, 0.0), 0.030);
        })
    })
}

/// What one sees past the cowl of the column.
fn behind_column(m: &mut MeshBuffer) {
    let dark = [[0.6900, 0.7480], [0.5200, 0.7220], [0.4840, 0.7400], [0.4735, 0.8050], [0.4715, 1.0060]];
    let rows: Vec<Vec<Vec3>> = [COLUMN[0] - 0.001, COLUMN[1] + 0.001].map(|x| dark.map(|[y, z]| v(x, y, z)).to_vec()).into();
    sheet(m, surf(M::MatteBlackCavity), &rows, 0.0020, -Vec3::Z);
}

/// The suede is drawn over foam: round the shoulder its bends run into each other.
fn swell(skin: &mut [Vec<Vec3>]) {
    let smooth = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let edge: Vec<Vec3> = skin.iter().map(|g| g[0]).collect();
    for _ in 0..60 {
        let old = skin.to_vec();
        for j in 1..old.len() - 1 {
            for i in 1..old[j].len() - 1 {
                let p = old[j][i];
                let free = smooth((p.x.abs() - 0.600) / 0.070) * smooth((edge[j].y - p.y - 0.022) / 0.030) * smooth((p.y - 0.498) / 0.020);
                let mean = (old[j][i + 1] + old[j][i - 1] + old[j + 1][i] + old[j - 1][i]) * 0.25;
                skin[j][i] = p.lerp(mean, 0.8 * free);
            }
        }
    }
}

/// Round the first row of a skin into the gap beside the column and carry it on `inwards`.
fn tuck_in(skin: &mut Vec<Vec<Vec3>>, inwards: Vec3) {
    const R: f32 = 0.0100;
    const DEEP: f32 = 0.0140;
    let into = (skin[0][0].x - skin[1][0].x).signum() * Vec3::X;
    let row = |a: f32, deep: f32| -> Vec<Vec3> { skin[0].iter().map(|p| *p + into * (R * a.sin()) + inwards * (R * (1.0 - a.cos()) + deep)).collect() };
    let mut more: Vec<Vec<Vec3>> = vec![row(core::f32::consts::FRAC_PI_2, DEEP)];
    more.extend((1..=5).rev().map(|i| row(i as f32 / 5.0 * core::f32::consts::FRAC_PI_2, 0.0)));
    skin.splice(0..0, more);
}

/// Leather is stretched, not folded: towards the end vents it settles like a membrane between the lip it starts from and
/// the crest over the cord, which both keep their place. Then it is rolled down to the tray at its inboard side.
fn stretch(skin: &mut [Vec<Vec3>], rows: &[Vec<Corner>]) {
    /// Where across the car this sets in and where it is complete; how far from lip and crest.
    const FROM: [f32; 2] = [0.400, 0.480];
    const CLEAR: f32 = 0.030;
    let smooth = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    // Lip and crest are the same columns in every row.
    let nearest = |p: Vec3| (0..skin[0].len()).min_by(|&a, &b| skin[0][a].distance(p).total_cmp(&skin[0][b].distance(p))).unwrap();
    let (from, to) = (nearest(rows[0][1].0), nearest(rows[0][3].0));
    let free: Vec<Vec<f32>> = skin
        .iter()
        .zip(rows)
        .map(|(g, row)| {
            let (lip, roll) = (row[1].0, row[3].0);
            let round = smooth((lip.x.abs() - FROM[1]) / (X[X.len() - 1] - FROM[1]));
            g.iter().map(|p| smooth((lip.x.abs() - FROM[0]) / (FROM[1] - FROM[0])) * mix(smooth(p.distance(lip) / CLEAR), 1.0, round) * smooth(p.distance(roll) / mix(CLEAR, 0.010, round))).collect()
        })
        .collect();
    // Even net and even tension at once: Laplace on the plane the shelf leans in.
    let flat = |p: Vec3| v2(p.x, -(p.y + p.z) * std::f32::consts::FRAC_1_SQRT_2);
    for _ in 0..300 {
        let old = skin.to_vec();
        for j in 1..old.len() - 1 {
            for i in from + 1..to {
                let (e, w, n, s) = (old[j][i + 1], old[j][i - 1], old[j + 1][i], old[j - 1][i]);
                let (across, along) = (flat(e - w), flat(n - s));
                let (p, q) = (along.length_squared() + 1e-9, across.length_squared() + 1e-9);
                let twist = (old[j + 1][i + 1] - old[j + 1][i - 1] - old[j - 1][i + 1] + old[j - 1][i - 1]) * 0.25;
                let even = ((e + w) * p + (n + s) * q - twist * (2.0 * across.dot(along))) / (2.0 * (p + q));
                skin[j][i] = old[j][i].lerp(even, free[j][i] * 0.8);
            }
        }
    }
    // Close rows beside the lip, for the roll.
    const NEAR: [f32; 7] = [0.0014, 0.0030, 0.0050, 0.0076, 0.0110, 0.0155, 0.0220];
    const REST: usize = 16;
    for g in skin.iter_mut() {
        let long: Vec<f32> = (from..=to).scan(0.0, |l, i| { if i > from { *l += g[i].distance(g[i - 1]); } Some(*l) }).collect();
        let all = long[long.len() - 1];
        let near = NEAR.map(|d| d * (all * 0.4 / NEAR[6]).min(1.0));
        let rest = (1..REST).map(|k| mix(near[6], all, k as f32 / REST as f32));
        let fine: Vec<Vec3> = near.into_iter().chain(rest).map(|d| {
            let k = long.partition_point(|l| *l <= d).clamp(1, long.len() - 1);
            g[from + k - 1].lerp(g[from + k], (d - long[k - 1]) / (long[k] - long[k - 1]).max(1e-6))
        }).collect();
        g.splice(from + 1..to, fine);
    }
    roll(skin, from);
}

/// Beside the inboard side of the tray the leather stands higher than its lip and comes down to it in a soft roll,
/// which runs out round the foot of the tray.
fn roll(skin: &mut [Vec<Vec3>], from: usize) {
    /// Height; width of the roll; how far away the leather is back at its own height.
    const HIGH: f32 = 0.0070;
    const WIDE: f32 = 0.0120;
    const FAR: f32 = 0.0800;
    let smooth = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let lip = End::lip();
    let foot = PER[0] + PER[1] + 8;
    let mut way = 0.0;
    let long: Vec<f32> = (0..lip.len()).map(|i| { if i > 0 { way += lip[i].distance(lip[i - 1]); } way }).collect();
    let high = |l: f32| HIGH * (1.0 - smooth((l - long[foot]) / 0.050));
    // Way to the lip, and the place on it.
    let to = |p: Vec3| {
        let q = v(p.x.abs(), p.y, p.z);
        (1..lip.len()).fold((f32::MAX, 0.0), |best, i| {
            let (a, e) = (lip[i - 1], lip[i] - lip[i - 1]);
            let t = ((q - a).dot(e) / e.length_squared()).clamp(0.0, 1.0);
            let d = q.distance(a + e * t);
            if d < best.0 { (d, mix(long[i - 1], long[i], t)) } else { best }
        })
    };
    let up = v(0.0, 0.8, -0.6);
    // Under the strip, which ends where the lip begins, the leather keeps its line.
    let strip: Vec<Vec3> = skin.iter().map(|g| g[from]).filter(|p| to(*p).0 > 0.0010).chain([lip[0], v(-lip[0].x, lip[0].y, lip[0].z)]).collect();
    for g in skin.iter_mut() {
        for p in &mut g[from + 1..] {
            let (d, l) = to(*p);
            let t = (d / WIDE).min(1.0);
            let clear = smooth(strip.iter().map(|q| q.distance(*p)).fold(f32::MAX, f32::min) / 0.034);
            *p += up * (high(l) * clear * (t * (2.0 - t)).sqrt() * (1.0 - smooth((d - WIDE) / (FAR - WIDE))));
        }
    }
}

/// Suede between the leather and the corner glass, over the hinge and forward to the windscreen.
fn shoulder(m: &mut MeshBuffer) {
    // Beside the leather: inner edge tucked under it, outer edge along the glass. Then across its tip and under the pad.
    const BESIDE: [[Vec3; 2]; 5] = [
        [v(0.8180, 0.7255, 0.8620), v(0.8330, 0.7480, 0.8620)], [v(0.8180, 0.7300, 0.8800), v(0.8440, 0.7640, 0.8850)], [v(0.8200, 0.7360, 0.9400), v(0.8470, 0.7760, 0.9450)], [v(0.8240, 0.7400, 1.0200), v(0.8460, 0.7900, 1.0200)], [v(0.8280, 0.7430, 1.1000), v(0.8420, 0.7990, 1.1000)],
    ];
    const AHEAD: [[Vec3; 2]; 6] = [
        [v(0.7360, 0.7300, 1.0700), v(0.8380, 0.7400, 1.0700)],
        [v(0.7360, 0.7560, 1.0800), v(0.8430, 0.7960, 1.0800)], [v(0.7340, 0.7600, 1.1100), v(0.8410, 0.8000, 1.1100)], [v(0.7240, 0.7680, 1.1900), v(0.8300, 0.7950, 1.1900)], [v(0.7140, 0.7690, 1.2500), v(0.8200, 0.7800, 1.2500)], [v(0.7000, 0.7705, 1.3000), v(0.8060, 0.7700, 1.3000)],
    ];
    for (rows, [across, high]) in [(&BESIDE[..], [0.45, 0.60]), (&AHEAD[..], [0.72, 0.30])] {
        let rows: Vec<Vec<Corner>> = rows.iter().map(|&[a, b]| vec![(a, 0.0), (v(mix(a.x, b.x, across), mix(a.y, b.y, high), mix(a.z, b.z, across)), 0.030), (b, 0.0)]).collect();
        sheet(m, surf(M::AlcantaraBlack), &net(&rows, false, 0.040, 3), 0.0030, Vec3::Y);
    }
}

/// Fine dark joint in the suede, whose sides are drawn in a little.
fn joint(m: &mut MeshBuffer, skin: &Skin, line: &[Contact]) {
    const SIDE: [[f32; 2]; 5] = [[0.0050, -0.00010], [0.0028, 0.00022], [0.0014, 0.00034], [0.0008, 0.00026], [0.0005, 0.0]];
    let mut long = vec![0.0f32];
    long.extend(line.windows(2).scan(0.0, |s, w| { *s += w[0].p.distance(w[1].p); Some(*s) }));
    let mut band = |mat: M, section: &[[f32; 2]]| {
        let sides: Vec<Vec<Contact>> = section.iter().map(|q| beside(line, q[0])).collect();
        grid(m, surf(mat), line.len(), section.len(), false, |i, j| {
            let c = sides[j][i];
            let c = skin.near(c.p, c.n).unwrap_or(c);
            (c.p + c.n * section[j][1], v2(long[i], section[j][0]))
        });
    };
    let right: Vec<[f32; 2]> = SIDE.iter().map(|q| [-q[0], q[1]]).collect();
    band(M::AlcantaraBlack, &right);
    band(M::MatteBlackCavity, &[[-0.0006, 0.00020], [0.0, 0.00012], [0.0006, 0.00020]]);
    band(M::AlcantaraBlack, &SIDE.iter().rev().copied().collect::<Vec<_>>());
}

fn seams(m: &mut MeshBuffer, body: &MeshBuffer) {
    // Cord in the joint under the leather, from the column to where the shoulder begins.
    let (leather, _, way) = turned();
    let at = |x: f32| Contact { p: v(x, hang(x), belly(x) + 0.0160), n: v(0.0, -0.5, -0.86) };
    let round = || (0..leather.len()).take_while(|i| leather[*i][5].0.x < 0.7200).map(|i| Contact { p: leather[i][5].0 - way[i] * 0.0040, n: (way[i] * 0.86 - Vec3::Y * 0.5).normalize() });
    let turn = |x: f32| { let c = at(x); Contact { p: c.p + Vec3::Z * 0.0050, n: c.n } };
    let outer: Vec<Contact> = [turn(COLUMN[1] - 0.0095), at(COLUMN[1] - 0.0050)].into_iter().chain(X.iter().filter(|x| **x >= COLUMN[1]).map(|x| at(*x))).chain(round()).collect();
    let inner: Vec<Contact> = X.iter().filter(|x| **x > 0.15 && **x <= COLUMN[0]).map(|x| at(*x)).chain([at(COLUMN[0] + 0.0050), turn(COLUMN[0] + 0.0095)]).collect();
    let far: Vec<Contact> = X.iter().filter(|x| **x > 0.15).map(|x| at(*x)).chain(round()).map(|c| Contact { p: v(-c.p.x, c.p.y, c.p.z), n: v(-c.n.x, c.n.y, c.n.z) }).collect();
    for cord in [outer, inner, far] {
        piping(m, M::LeatherAccent, &cord, 0.0019);
    }
    // The round end panel is a piece of its own.
    let skin = Skin::new(body, v(-0.60, -0.10, 0.78));
    let half = part(|m| joint(m, &skin, &skin.trace(&curve(&PANEL), 0.004)));
    both(m, &half);
    let face = Skin::new(body, v(0.0, -0.45, 1.0));
    // Up the leather, so that the letters keep their height on it.
    let up = v(0.0, 0.42, 0.90).normalize();
    // The letters are laid on along the way the reader looks, level through the middle of the script.
    let long = text_width("Lamborghini", &TextStyle::script(1.0, 0.0));
    let st = TextStyle { max_seg: 0.004, weight: 0.125, round: true, ..TextStyle::script(SCRIPT.1 / long, 0.0040) };
    let from = SCRIPT.0 - face.looks() * 0.05;
    letters(m, M::BlackChrome, &face, "Lamborghini", &st, from, -Vec3::X, up);
}

/// Defroster slots along the windscreen. Blades in them would lie under the suede of the pad.
fn grilles(m: &mut MeshBuffer) {
    let slot = |m: &mut MeshBuffer, a: Vec3, b: Vec3| {
        let x = (b - a).normalize();
        let f = Mat4::from_cols((-x).extend(0.0), x.cross(Vec3::Y).normalize().extend(0.0), Vec3::Y.extend(0.0), ((a + b) * 0.5).extend(1.0));
        let f = if f.determinant() < 0.0 { f * Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0)) } else { f };
        let l = a.distance(b) * 0.5;
        let outer = rounded(&hexagon(l, 0.0130, 0.018), 0.004, 4);
        let inner = rounded(&hexagon(l - 0.007, 0.0085, 0.014), 0.003, 4);
        extrude(m, surf(M::SatinBlackPlastic), shift(f, 0.0, 0.0, -0.003), &outer, &[inner.clone()], 0.0060, 0.0012);
        extrude(m, surf(M::MatteBlackCavity), shift(f, 0.0, 0.0, -0.0010), &offset(&inner, 0.001), &[], 0.0014, 0.0);
    };
    let y = 0.7765;
    slot(m, v(-0.210, y, 1.400), v(0.210, y, 1.400));
    for side in [1.0f32, -1.0] {
        slot(m, v(0.260 * side, y, 1.385), v(0.530 * side, y, 1.310));
    }
}

/// Light switches from the door inwards.
const LIGHTS: [(&str, M); 5] = [("auto", M::StartButtonLit), ("lamp", M::StartButtonLit), ("beam", M::LegendGreen), ("fog", M::StartButtonLit), ("dim", M::StartButtonLit)];

/// Middle of the row across the car, distance from switch to switch, height.
const LIGHT: [f32; 3] = [0.5950, 0.0262, 0.0530];

fn switches() -> Mat4 {
    let x = LIGHT[0];
    frame(v(x, 0.6440, belly(x) + 0.0170), v(0.04, 0.42, -1.0), Vec3::Y)
}

/// Rack of light switches, let into the cord line between the door and the column.
fn lights(m: &mut MeshBuffer) {
    rack(m, &Rack { at: switches(), pitch: LIGHT[1], height: LIGHT[2], bow: 0.0190, flare: 0.0, keys: &LIGHTS });
}
