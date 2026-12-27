//! Upper half of the tub as the photographs of the bare chassis show it: closed roof, wide panel behind each door with the
//! hole of the side window, wall with the rear window, broad pillars along the windscreen. It lies a finger's breadth under
//! the paint, so all of it is `TubShell`, which shows once the body starts to leave.
use super::sheet::{curve, sheet, Grid};
use super::OUTER;
use crate::engine_bay::{both_sides, loft::*};
use crate::hardware::*;
use crate::{door_opening as opening, MeshBuffer};
use glam::{Mat4, Vec2, Vec3};
use std::sync::LazyLock;
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};

const S: Surf = Surf { mat: M::MonocoqueCarbonMatte, part: PartId::TubShell };
const SKIN: f32 = 0.0050;
/// From the paint down to the laminate.
const UNDER: f32 = 0.0090;

/// Height of the painted roof, measured on the body: rows by Z, columns by X.
const ROOF_X: [f32; 12] = [-0.1, 0.0, 0.1, 0.2, 0.3, 0.36, 0.42, 0.48, 0.52, 0.56, 0.59, 0.63];
const ROOF_Z: [f32; 9] = [-0.60, -0.56, -0.48, -0.30, -0.10, 0.10, 0.28, 0.38, 0.45];
const ROOF: [[f32; 11]; 9] = [
    [1.1083, 1.1092, 1.1111, 1.1122, 1.1115, 1.1080, 1.1019, 1.0952, 1.0854, 1.0753, 1.0590],
    [1.1122, 1.1130, 1.1148, 1.1160, 1.1149, 1.1117, 1.1049, 1.0977, 1.0875, 1.0775, 1.0600],
    [1.1186, 1.1193, 1.1211, 1.1226, 1.1213, 1.1177, 1.1103, 1.1024, 1.0915, 1.0810, 1.0610],
    [1.1274, 1.1280, 1.1298, 1.1325, 1.1322, 1.1281, 1.1206, 1.1122, 1.1000, 1.0878, 1.0680],
    [1.1296, 1.1302, 1.1319, 1.1350, 1.1363, 1.1321, 1.1248, 1.1163, 1.1036, 1.0908, 1.0690],
    [1.1247, 1.1251, 1.1266, 1.1297, 1.1326, 1.1279, 1.1209, 1.1129, 1.1009, 1.0886, 1.0680],
    [1.1132, 1.1134, 1.1141, 1.1160, 1.1178, 1.1139, 1.1069, 1.0998, 1.0894, 1.0789, 1.0600],
    [1.1047, 1.1047, 1.1049, 1.1053, 1.1059, 1.1028, 1.0959, 1.0893, 1.0801, 1.0707, 1.0500],
    [1.0985, 1.0983, 1.0980, 1.0973, 1.0968, 1.0943, 1.0880, 1.0820, 1.0747, 1.0662, 1.0430],
];
/// Outer edge of the laminate roof by Z.
const EDGE: [(f32, f32); 8] = [(-0.620, 0.646), (-0.560, 0.634), (-0.450, 0.620), (-0.300, 0.611), (-0.100, 0.607), (0.100, 0.612), (0.300, 0.621), (0.450, 0.632)];
/// Rear edge of the roof by X: two peaks over the bay, a nose between them.
const TAIL: [(f32, f32); 8] = [(0.0, -0.612), (0.100, -0.592), (0.200, -0.573), (0.300, -0.553), (0.360, -0.572), (0.420, -0.592), (0.480, -0.609), (0.646, -0.611)];

/// Outer face of the panel behind the door, `UNDER` inside the walls of the intake: rows by height, columns by Z. The step
/// between 0.78 and 0.84 is the ledge under the side window; below 0.27, under the floor of the intake, the panel runs out over the tail of the sill.
const SIDE_Z: [f32; 7] = [-0.604, -0.580, -0.500, -0.400, -0.300, -0.240, -0.160];
const SIDE: [(f32, [f32; 7]); 14] = [
    (0.130, [0.796, 0.801, 0.820, 0.840, 0.848, 0.850, 0.850]),
    (0.235, [0.768, 0.772, 0.798, 0.830, 0.845, 0.849, 0.850]),
    (0.274, [0.704, 0.710, 0.732, 0.776, 0.812, 0.826, 0.838]),
    (0.340, [0.686, 0.692, 0.718, 0.760, 0.808, 0.832, 0.844]),
    (0.420, [0.692, 0.699, 0.724, 0.761, 0.808, 0.834, 0.840]),
    (0.500, [0.702, 0.709, 0.735, 0.774, 0.824, 0.842, 0.842]),
    (0.600, [0.724, 0.733, 0.763, 0.806, 0.848, 0.858, 0.852]),
    (0.700, [0.757, 0.768, 0.803, 0.848, 0.874, 0.874, 0.864]),
    (0.780, [0.796, 0.808, 0.846, 0.882, 0.894, 0.888, 0.876]),
    (0.806, [0.790, 0.800, 0.832, 0.860, 0.856, 0.804, 0.790]),
    (0.846, [0.696, 0.698, 0.706, 0.728, 0.742, 0.745, 0.742]),
    (0.900, [0.690, 0.689, 0.690, 0.706, 0.717, 0.718, 0.717]),
    (1.000, [0.646, 0.646, 0.644, 0.647, 0.651, 0.650, 0.650]),
    (1.050, [0.636, 0.632, 0.622, 0.618, 0.614, 0.613, 0.612]),
];
/// Front edge of that panel: the rear seal of the door (Z, Y), from the sill up. The first two
/// lie on the sill itself.
const BOW: [(f32, f32); 14] = [(-0.110, 0.160), (-0.112, 0.310), (-0.160, 0.352), (-0.183, 0.400), (-0.195, 0.435), (-0.218, 0.505), (-0.238, 0.575), (-0.249, 0.643), (-0.249, 0.700), (-0.246, 0.760), (-0.236, 0.810), (-0.212, 0.850), (-0.206, 0.920), (-0.205, 1.040)];
/// The box round the lock reaches in from behind the door: a pocket in the panel.
const POCKET: ([f32; 2], [f32; 2], f32) = ([-0.318, 0.0], [0.640, 0.828], 0.0950);

/// Paint of the pillar beside the windscreen: Z, its edge at the glass and its edge at the door (X, Y).
const PILLAR: [(f32, Vec2, Vec2); 10] = [
    (0.380, v2(0.5600, 1.0801), v2(0.6320, 1.0520)),
    (0.450, v2(0.5720, 1.0715), v2(0.6430, 1.0410)),
    (0.458, v2(0.5739, 1.0709), v2(0.6448, 1.0392)),
    (0.500, v2(0.5880, 1.0670), v2(0.6550, 1.0290)),
    (0.600, v2(0.6200, 1.0420), v2(0.6810, 1.0020)),
    (0.700, v2(0.6500, 1.0140), v2(0.7015, 0.9770)),
    (0.800, v2(0.6750, 0.9830), v2(0.7310, 0.9430)),
    (0.950, v2(0.7100, 0.9310), v2(0.7690, 0.8880)),
    (1.100, v2(0.7520, 0.8760), v2(0.8160, 0.8260)),
    (1.180, v2(0.7760, 0.8460), v2(0.8420, 0.7920)),
];

fn along(t: &[(f32, f32)], x: f32) -> f32 {
    let i = t.windows(2).position(|w| x <= w[1].0).unwrap_or(t.len() - 2);
    let (a, b) = (t[i], t[i + 1]);
    a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
}

/// Upper face of the laminate roof.
fn roof(x: f32, z: f32) -> f32 {
    static GRID: LazyLock<Grid<12, 9>> = LazyLock::new(|| Grid::new(ROOF_X, ROOF_Z, |j, i| ROOF[j][if i == 0 { 1 } else { i - 1 }]));
    GRID.at(x.abs(), z) - UNDER
}

/// Outer face of the panel behind the door.
fn side(z: f32, y: f32) -> f32 {
    static GRID: LazyLock<Grid<7, 14>> = LazyLock::new(|| Grid::new(SIDE_Z, SIDE.map(|r| r.0), |j, i| SIDE[j].1[i]));
    let x = GRID.at(z, y);
    let ramp = |d: f32, w: f32| { let t = (d / w).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let ([z0, _], [y0, y1], deep) = POCKET;
    // At its lower front corner the panel comes out of the sill.
    let flush = OUTER - opening::shift(z) + 0.0004;
    let x = x + (flush - x) * ramp(z + 0.260, 0.140) * ramp(0.280 - y, 0.045);
    x - deep * ramp(z - z0, 0.018) * ramp(y - y0, 0.026) * ramp(y1 - y, 0.018)
}

pub fn build(m: &mut MeshBuffer) {
    skin(m);
    rear_window(m);
    let mut half = MeshBuffer::default();
    side_panel(&mut half);
    rear_corner(&mut half);
    cantrail(&mut half);
    pillar(&mut half);
    foot(&mut half);
    both_sides(m, &half);
}

/// The roof in one piece from side to side.
fn skin(m: &mut MeshBuffer) {
    let mut half: Vec<Vec2> = TAIL[1..].iter().map(|&(x, z)| v2(x, -z)).collect();
    half.extend(EDGE.iter().skip(1).map(|&(z, x)| v2(x, -z)));
    half.extend([v2(0.600, -0.4520), v2(0.400, -0.4600), v2(0.200, -0.4650)]);
    let mut o = vec![v2(TAIL[0].0, -TAIL[0].1)];
    o.extend(&half);
    o.extend(half.iter().rev().map(|p| v2(-p.x, p.y)));
    sheet(m, S, &o, &[], SKIN, 0.30, &|p| v(p.x, roof(p.x, -p.y), -p.y));
}

/// Wall behind the seats above the bulkhead, with the rear window, and the strip from there up to the edge of the roof.
fn rear_window(m: &mut MeshBuffer) {
    // Just behind the pane.
    let z = -0.5798;
    // Its foot stands on the flange of the bay's liner.
    let o = [v2(-0.5560, 0.8635), v2(0.5560, 0.8635), v2(0.5560, 1.0400), v2(-0.5560, 1.0400)];
    let hole = rounded(&[v2(-0.3740, 0.8800), v2(0.3740, 0.8800), v2(0.3600, 1.0240), v2(-0.3600, 1.0240)], 0.026, 5);
    extrude(m, S, Mat4::from_translation(Vec3::Z * z), &o, &[hole], 0.0036, 0.0012);
    // Local x from right to left, local y from the edge of the roof (0) down to the wall (-1).
    let strip = [v2(-0.5560, -1.0), v2(0.5560, -1.0), v2(0.5560, 0.0), v2(-0.5560, 0.0)];
    sheet(m, S, &strip, &[], 0.0040, 0.30, &|p| {
        let edge = curve(&TAIL.map(|t| t.0), &|i| TAIL[i].1, p.x.abs()) + 0.0030;
        v(-p.x, roof(p.x, edge) - 0.0030, edge).lerp(v(-p.x, 1.0360, z + 0.0010), -p.y)
    });
}

/// Panel between the door and the engine bay: ledge under the window, pocket of the lock.
fn side_panel(m: &mut MeshBuffer) {
    let top = |z: f32| { let x = along(&EDGE, z); roof(x, z) - 0.0040 };
    let mut o: Vec<Vec2> = BOW.iter().map(|&(z, y)| v2(-z, y)).collect();
    o.extend([-0.206, -0.300, -0.400, -0.500, -0.6035].map(|z| v2(-z, top(z))));
    o.push(v2(0.6035, 0.1600));
    let window = [(-0.262, 0.862), (-0.500, 0.862), (-0.500, 0.915), (-0.462, 0.985), (-0.300, 1.008)].map(|(z, y)| v2(-z, y));
    let at = |p: Vec2| v(side(-p.x, p.y), p.y, -p.x);
    sheet(m, S, &o, &[rounded(&window, 0.020, 5)], SKIN, 0.25, &at);
    // The panel is a box: its return along the door.
    let bow = &BOW[2..];
    let line = |t: f32| { let i = (t as usize).min(bow.len() - 2); let (a, b) = (bow[i], bow[i + 1]); let k = t - i as f32; (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k) };
    // Local x runs outwards, one unit of local y from one point of the bow to the next.
    let strip = [v2(-0.0480, 0.0), v2(0.0, 0.0), v2(0.0, bow.len() as f32 - 1.0), v2(-0.0480, bow.len() as f32 - 1.0)];
    sheet(m, S, &strip, &[], 0.0040, 0.25, &|p| { let (z, y) = line(p.y); v(side(z, y) - 0.0030 + p.x, y, z - 0.0010) });
}

/// Rear end of the box behind the door, and its inner wall beside the rear window.
fn rear_corner(m: &mut MeshBuffer) {
    let z = -0.6072;
    let mut o: Vec<Vec2> = [0.165, 0.235, 0.255, 0.274, 0.340, 0.420, 0.500, 0.600, 0.700, 0.780, 0.806, 0.826, 0.846, 0.900, 0.950, 1.000, 1.030].iter().map(|&y| v2(side(-0.6035, y) - 0.0030, y)).collect();
    for x in [0.640, 0.600, 0.560, 0.5200] {
        o.push(v2(x, roof(x, z) - 0.0060));
    }
    // Round the hose that lies against the bulkhead.
    o.extend([v2(0.5200, 0.6900), v2(0.5760, 0.6640), v2(0.5760, 0.6040), v2(0.6000, 0.6000), v2(0.6300, 0.5000), v2(0.6700, 0.3600), v2(0.6700, 0.1650)]);
    extrude(m, S, Mat4::from_translation(Vec3::Z * z), &o, &[], SKIN, 0.0016);
    bevel_box(m, S, Mat4::from_translation(v(0.5235, 0.8750, -0.5900)), Vec3::new(0.0050, 0.3700, 0.0320), 0.0012);
}

/// Box under the edge of the roof over the door.
fn cantrail(m: &mut MeshBuffer) {
    let rows: Vec<Vec<Vec3>> = [0.4400, 0.3000, 0.1000, -0.1000, -0.2100, -0.3200, -0.4400, -0.5750]
        .map(|z| {
            let e = along(&EDGE, z);
            let up = |x: f32| roof(x, z) - 0.0035;
            [v2(e - 0.0060, up(e - 0.0060)), v2(0.5600, up(0.5600)), v2(0.4900, up(0.4900)), v2(0.4960, 1.0420), v2(0.5180, 1.0160), v2(0.5450, 1.0120), v2(0.5560, 1.0360), v2(0.5620, 1.0500)]
                .map(|p| p.extend(z))
                .to_vec()
        })
        .to_vec();
    solid(m, S, &rows, Facets::new(0.0060, 0.05).step(0.12));
}

/// Broad pillar beside the windscreen, from the corner of the roof to the arch of the front wheel.
fn pillar(m: &mut MeshBuffer) {
    let rows: Vec<Vec<Vec3>> = PILLAR
        .iter()
        .enumerate()
        .map(|(i, &(z, a, b))| {
            // The first two lie under the end of the roof.
            let deep = if i < 2 { UNDER + SKIN + 0.0004 } else { UNDER };
            let d = (b - a).normalize();
            let n = v2(-d.y, d.x);
            // The pillar climbs steeply, so less than the full distance is needed across the section.
            let (a, b) = (a + d * 0.0060 - n * deep, b - d * 0.0100 - n * deep);
            [a, b, b - n * 0.0180 - d * 0.0060, b - n * 0.0360 - d * 0.0300, a - n * 0.0400 + d * 0.0060].map(|p| p.extend(z)).to_vec()
        })
        .collect();
    solid(m, S, &rows, Facets::new(0.0070, 0.05).step(0.12));
}

/// Foot of that pillar: a cheek down to the hinge pillar and a tray over the arch of the wheel. A guess, no photograph
/// shows it bare.
fn foot(m: &mut MeshBuffer) {
    let cheek = [(0.840, 0.640), (0.840, 0.735), (1.000, 0.775), (1.170, 0.800), (1.176, 0.760), (1.060, 0.690), (0.960, 0.640)].map(|(z, y)| v2(-z, y));
    sheet(m, S, &rounded(&cheek, 0.012, 3), &[], SKIN, 0.30, &|p| v(0.8060 + 0.050 * (-p.x - 1.000).max(0.0), p.y, -p.x));
    let tray = [(0.5700, 0.9200), (0.8040, 0.8900), (0.8080, 1.1600), (0.7300, 1.1600)].map(|(x, z)| v2(x, -z));
    sheet(m, S, &rounded(&tray, 0.012, 3), &[], SKIN, 0.30, &|p| v(p.x, 0.7000 + 0.240 * (-p.y - 0.920).max(0.0), -p.y));
}
