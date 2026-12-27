//! Pillar behind the door and the top of the sill, as one padded cover between the door seal and the
//! cabin's own trim, and the seal that lies on its outer edge. From views through the open door.
use super::kit::Anchors;
use super::opening::{glass_line, v};
use crate::cockpit::{kit::Skin, stitch::{seam, Kind}};
use super::super::sheet::Sheet;
use crate::engine_bay::loft::Facets;
use crate::hardware::*;
use crate::{door_opening as line, MeshBuffer};
use glam::Vec3;
use svj_core::{MaterialId as M, PartId as P};

const PART: P = P::ShellStatic;

/// One cut through cover and seal: the middle of the seal, then the cover from there to the cabin: the
/// crease beside the seal, the edge where the pad turns into the cabin, its side, its hidden end.
type Cut = [Vec3; 5];

/// Up the front edge the seal does not lean in with the door: beside the end of the dash its inner edge stands at X 0.813
/// (photograph 01_dashboard_t8H2iQAirOs_0200), and the carbon outside of it gets narrow.
pub fn outwards(y: f32) -> f32 {
    let t = ((y - 0.460) / 0.140).clamp(0.0, 1.0);
    0.0230 * t * t * (3.0 - 2.0 * t)
}

/// Cut along the sill and up the front edge of the opening. The lining of the cabin laps over the pad's inner part.
fn along(q: &line::Place) -> Cut {
    [(line::SEAL_X, 0.0, 1.0), (line::SEAL_X - 0.0170, 0.0055, 1.0), (line::SEAL_X - 0.0300, -0.0010, 0.6), (line::SEAM_X + 0.0050, 0.0, 0.0), (line::SEAM_X - 0.0060, 0.0060, 0.0)].map(|(x, d, k)| {
        let p = q.p(0.0, d);
        v(x - line::shift(p.z) - line::lean(p.y) + k * outwards(p.y), p.y, p.z)
    })
}

/// The pad behind the door, at the steps 1 to 8 of `door_opening::rear`: edge, side and hidden end. It bows forward into
/// the opening, foremost near Y 0.65. The door, its card and its glass close ahead of it; the last column runs in behind
/// the edge of the panel in `cockpit/trim.rs`.
const BOW: [[Vec3; 3]; 8] = [
    [v(0.7235, 0.3845, -0.0320), v(0.7060, 0.3760, -0.0600), v(0.6960, 0.3650, -0.0950)],
    [v(0.7185, 0.4270, -0.0600), v(0.7010, 0.4050, -0.1300), v(0.6760, 0.3480, -0.2000)],
    [v(0.7095, 0.4750, -0.0940), v(0.6930, 0.4480, -0.2000), v(0.6300, 0.3520, -0.3350)],
    [v(0.7015, 0.5285, -0.1200), v(0.6900, 0.5060, -0.2620), v(0.6120, 0.3620, -0.5400)],
    [v(0.6985, 0.5850, -0.1325), v(0.6900, 0.5750, -0.2950), v(0.6850, 0.5600, -0.5850)],
    [v(0.7020, 0.6430, -0.1370), v(0.6920, 0.6400, -0.3000), v(0.6680, 0.6400, -0.5650)],
    [v(0.7035, 0.7290, -0.1470), v(0.6880, 0.7270, -0.2820), v(0.6600, 0.7270, -0.4720)],
    [v(0.6935, 0.8030, -0.1600), v(0.6730, 0.8020, -0.2480), v(0.6420, 0.8020, -0.4380)],
];
/// From the belt up to the roof, along the front edge of the fixed window.
const WINDOW: [Cut; 3] = [
    [v(0.7142, 0.8980, -0.1713), v(0.6982, 0.8900, -0.1783), v(0.6492, 0.8830, -0.1705), v(0.6310, 0.8820, -0.2350), v(0.6150, 0.8820, -0.4000)],
    [v(0.6671, 0.9700, -0.1773), v(0.6511, 0.9620, -0.1843), v(0.6071, 0.9550, -0.1785), v(0.5900, 0.9540, -0.2380), v(0.5860, 0.9540, -0.3600)],
    [v(0.6270, 1.0280, -0.1821), v(0.6120, 1.0230, -0.1911), v(0.5800, 1.0200, -0.1891), v(0.5680, 1.0190, -0.2380), v(0.5720, 1.0190, -0.3150)],
];

fn cuts() -> Vec<Cut> {
    let mut c: Vec<Cut> = line::places(&[line::REAR_Z, 0.100, 0.200, 0.300, 0.400, 0.500, 0.580], 8, 3).iter().rev().map(along).collect();
    // It ends under the leather at the end of the dash, which is lower there than the seal goes.
    let mut head = along(&line::front(0.7120));
    for (k, d) in [(2, 0.0100), (3, 0.0240), (4, 0.0240)] {
        head[k].y -= d;
        c[0][k].y -= d;
    }
    c[0][4].z += 0.0400;
    c.insert(0, head);
    c.extend(BOW.iter().enumerate().map(|(i, &[edge, side, end])| {
        let (q, x) = line::rear(i as f32 + 1.0);
        [q.p(x, 0.0), q.p(x - 0.0170, 0.0060), edge, side, end]
    }));
    c.extend(WINDOW);
    c
}

/// Where the carbon strip outside the seal ends under it, at height `y` of the pillar.
pub fn seal_foot(y: f32) -> Vec3 {
    let (q, x) = line::rear(line::rear_at(y));
    let (a, b) = (q.p(x, 0.0), WINDOW[0][0]);
    a.lerp(b, ((y - a.y) / (b.y - a.y)).clamp(0.0, 1.0)) - Vec3::Z * 0.0110
}

pub fn build(m: &mut MeshBuffer) {
    let cuts = cuts();
    let n = cuts.len();
    // Under the seal the cover is pressed flat.
    let rows: Vec<Vec<Vec3>> = (0..n)
        .map(|i| {
            let along = (cuts[(i + 1).min(n - 1)][0] - cuts[i.saturating_sub(1)][0]).normalize();
            let c = cuts[i];
            let into = along.cross(c[2] - c[0]).normalize();
            let into = into * (c[1] - c[0]).dot(into).signum();
            let mut row = vec![c[0] + into * 0.0075];
            row.extend(&c[1..]);
            row
        })
        .collect();
    let s = Surf::new(M::AlcantaraBlack, PART);
    let pad = Sheet::new(s, &rows, Facets { ru: 0.022, rv: 0.045, step: 0.022 }, 0.0028, v(0.0, 0.3, 1.0));
    // One row of stitches beside its inner edge.
    let face = Skin::new(&pad.mesh, v(-0.55, -0.15, -0.80));
    let edge: Vec<Vec3> = cuts[n - 1 - WINDOW.len() - (BOW.len() - 2)..].iter().map(|c| c[2].lerp(c[1], 0.20) + v(0.0110, 0.0030, 0.0160)).collect();
    seam(m, &face, &face.trace(&spline(&edge, 10), 0.006), Kind::Single, None);
    pad.add(m);
}

/// Rubber bulb round the whole opening.
pub fn seal(m: &mut MeshBuffer, cage: &Anchors) {
    let (corner, roof) = (cage.at("dr1"), cage.at("ap2o"));
    let g = glass_line(cage);
    let up = |p: Vec3| p + v(-0.036, -0.0245, 0.0);
    // Without the cover's own last cut: so close behind the one before it, the curve would fold back.
    let mut points: Vec<Vec3> = cuts()[1..].iter().rev().map(|c| c[0]).collect();
    // Past the end of the dash, up behind the edge of the corner window and back under the roof.
    points.extend([(0.35, 0.0255), (0.60, 0.0310), (0.82, 0.0340)].map(|(t, d)| corner.lerp(roof, t) - Vec3::X * d).map(|p| p.with_z(p.z.min(0.7720))));
    points.extend([up(g[0]) + v(0.0, -0.006, 0.010), up(g[1]), up(g[2]), up(g[2].lerp(g[3], 0.80)), up(g[3]) + v(0.012, -0.004, 0.018)]);
    points.push(points[0]);
    // Broad bulb with flanks; it looks at the closing door all round.
    let w = line::SEAL_HALF;
    let bulb = fillet(&[(v2(-0.0105, -w), 0.0050), (v2(0.0110, -w), 0.0125), (v2(0.0110, w), 0.0125), (v2(-0.0105, w), 0.0050)], 6, true);
    let path = spline(&points, 8);
    // Beside the windows it is narrower.
    let mut run = 0.0;
    let wide: Vec<[f32; 2]> = (0..path.len())
        .map(|i| {
            run += path[i].distance(path[i.saturating_sub(1)]);
            [run, 1.0 - 0.20 * ((path[i].y - 0.560) / 0.140).clamp(0.0, 1.0)]
        })
        .collect();
    sweep_scaled(m, Surf::new(M::RubberSeal, PART), &path, &bulb, Vec3::X, |t| {
        let i = wide.partition_point(|w| w[0] < t * run).min(wide.len() - 1);
        v2(1.0, wide[i][1])
    });
}
