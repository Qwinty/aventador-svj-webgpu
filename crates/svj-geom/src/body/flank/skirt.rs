//! Carbon side skirt: a blade under the rocker with an upright fin behind the front wheel and a
//! kicked-up end ahead of the rear one.
use super::super::sheet::sheet;
use super::kit::{Anchors, Field};
use super::{BLADE, FINE};
use crate::engine_bay::loft::{solid_rounded, Facets};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::Vec3;
use svj_core::{MaterialId as M, PartId as P};

const PART: P = P::ShellStatic;
/// Lowest edge of the skirt; it hung 18 mm lower before eight photographs were measured (tools/shape/outline.py).
const LOW: f32 = 0.1310;
/// How far the lip stands outside the rocker.
const REACH: f32 = 0.046;

pub fn build(m: &mut MeshBuffer, cage: &Anchors, side: &Field) {
    let (front, rear) = (cage.at("rk0").z, cage.at("rk8").z);
    let foot = cage.at("rk3");
    let rocker = |y: f32, z: f32| side.near(Vec3::new(foot.x, y, z.clamp(rear + 0.004, front - 0.004)));
    // Position along the car, height of the lip, its share of the full reach.
    let stations = [
        (front - 0.002, 0.000, 0.80),
        (front - 0.060, 0.000, 0.94),
        (front - 0.160, 0.000, 1.00),
        (0.350, 0.003, 0.98),
        (-0.200, 0.003, 0.98),
        (-0.620, 0.001, 1.00),
        (rear + 0.100, 0.002, 1.00),
        (rear + 0.018, 0.034, 0.92),
        (rear - 0.022, 0.044, 0.78),
    ];
    // The rocker swells between the stations: the upper edge follows it, the lip runs straight.
    let fine: Vec<[f32; 4]> = stations
        .windows(2)
        .flat_map(|w| {
            let [a, b] = [w[0], w[1]].map(|(z, rise, reach)| glam::Vec4::new(z, rise, reach, rocker(foot.y + 0.034, z).x));
            let n = ((a.x - b.x) / 0.035).ceil() as usize;
            (0..n).map(move |i| a.lerp(b, i as f32 / n as f32).to_array())
        })
        .chain(stations.last().map(|&(z, rise, reach)| [z, rise, reach, rocker(foot.y + 0.034, z).x]))
        .collect();
    let rows: Vec<Vec<Vec3>> = fine
        .iter()
        .map(|&[z, rise, reach, wall]| {
            let y = LOW + rise;
            let edge = wall + REACH * reach;
            let high = foot.y + 0.036 + rise * 0.8;
            let skin = |y: f32| rocker(y, z).x;
            let upper = skin(high);
            let mid = upper.max(skin(high - 0.013)).max(skin(high - 0.026));
            [
                (upper + 0.0012, high),
                (mid + 0.0030, (foot.y + 0.010 + rise * 0.8).max(y + 0.0270)),
                ((wall + 0.0150).max(mid + 0.0060), y + 0.0225),
                (edge - 0.0030, y + 0.0110),
                (edge, y + 0.0045),
                (edge - 0.0045, y),
                (wall - 0.060, LOW + 0.0015 + rise * 0.7),
                (wall - 0.150, LOW + 0.0030 + rise * 0.4),
            ]
            .map(|(x, y)| Vec3::new(x, y, z))
            .to_vec()
        })
        .collect();
    let s = Surf::new(M::CarbonTwillGloss, PART);
    sheet(m, s, &rows, Facets { ru: 0.0045, rv: 0.018, step: BLADE }, 0.0030, Vec3::new(1.0, 0.4, 0.0));
    fin(m, s, rocker(0.18, front - 0.08).x + REACH, front);
    // Screws through the lower return and two into the wheel arch end.
    for i in 0..9 {
        let z = (front - 0.060) + (rear - front + 0.150) * i as f32 / 8.0;
        let at = Vec3::new(foot.x - 0.082, LOW + 0.0045, z);
        torx_bolt(m, s.with(M::HardwareBlackOxide), axis(at, -Vec3::Y), 0.0065);
    }
}

/// Upright facet standing off the rocker; its top edge is free.
fn fin(m: &mut MeshBuffer, s: Surf, x: f32, front: f32) {
    let t = 0.0055;
    // (distance behind the front edge, height above the lip, distance inboard of the lip)
    let outline = [(0.001, 0.004, 0.010), (0.030, 0.066, 0.017), (0.128, 0.077, 0.016), (0.262, 0.007, 0.0030)];
    let ring = |d: f32| outline.map(|(z, y, i)| Vec3::new(x - i - d, LOW + y, front - z)).to_vec();
    solid_rounded(m, s, &[ring(0.0), ring(t)], Facets { ru: 0.004, rv: 0.0012, step: FINE }, 0.0012);
    // Stay between the fin and the rocker.
    let stay = |d: f32| [(0.062, 0.012), (0.062, 0.058), (0.066, 0.058), (0.066, 0.012)].map(|(z, y)| Vec3::new(x - 0.018 - d, LOW + y, front - z)).to_vec();
    solid_rounded(m, s.with(M::SatinBlackPlastic), &[stay(0.0), stay(REACH - 0.018)], Facets { ru: 0.001, rv: 0.001, step: BLADE }, 0.0006);
    let n = Vec3::X;
    for (z, y, i) in [(0.052, 0.022, 0.0120), (0.052, 0.054, 0.0156)] {
        socket_bolt(m, s.with(M::HardwareBlackOxide), axis(Vec3::new(x - i, LOW + y, front - z), n), 0.0036);
    }
}
