//! Painted pillar behind the door, from the seam under the latch box down to the sill: two faces that meet in a ridge,
//! between the wall of the intake and the carbon beside the seal.
//!
//! The ridge and both edges are curves fitted through six photographs, to about 3 mm.
use super::super::sheet::sheet;
use super::super::finish::Style;
use super::kit::{Anchors, Net};
use super::{latch_box, opening::v};
use crate::engine_bay::loft::Facets;
use crate::hardware::Surf;
use crate::MeshBuffer;
use glam::Vec3;
use svj_core::{MaterialId as M, PartId as P};

const PART: P = P::ShellStatic;

/// Height of the seam between latch box and pillar.
pub const SEAM: f32 = 0.6430;
/// Inner edge of the paint, upwards, from the tip on the sill to the corner of the glass. The carbon begins there.
pub const PAINT: [Vec3; 13] = [
    v(0.8030, 0.2860, -0.0895), v(0.8018, 0.3190, -0.1109), v(0.7996, 0.3680, -0.1424), v(0.7979, 0.4170, -0.1659), v(0.7979, 0.4660, -0.1809),
    v(0.8010, 0.5150, -0.1927), v(0.8059, 0.5650, -0.2025), v(0.8093, 0.6140, -0.2101), v(0.8100, 0.6440, -0.2150),
    latch_box::K2, v(0.8005, 0.7550, -0.2180), v(0.7870, 0.7900, -0.2030), v(0.7700, 0.8235, -0.1850),
];
/// How far back (Z) the painted face lies at `x`, `y`: from its inner edge to the ridge, below the latch box.
pub fn face(x: f32, y: f32) -> f32 {
    let on = |p: &[Vec3]| {
        let i = p.windows(2).position(|w| y <= w[1].y).unwrap_or(p.len() - 2);
        p[i].lerp(p[i + 1], ((y - p[i].y) / (p[i + 1].y - p[i].y)).clamp(0.0, 1.0))
    };
    let (a, b) = (on(&PAINT[..9]), on(&RIDGE));
    a.z + (b.z - a.z) * ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0)
}

/// The ridge between the two faces.
const RIDGE: [Vec3; 8] = [
    v(0.8815, 0.2885, -0.1236), v(0.8745, 0.3300, -0.1404), v(0.8715, 0.3650, -0.1561), v(0.8708, 0.4000, -0.1703), v(0.8705, 0.4350, -0.1822),
    v(0.8690, 0.5050, -0.2057), v(0.8736, 0.5750, -0.2241), v(0.8802, 0.6430, -0.2360),
];

/// A line of points that rise, at height `y`.
pub fn at(line: &[Vec3], y: f32) -> Vec3 {
    let i = line.windows(2).position(|w| y <= w[1].y).unwrap_or(line.len() - 2);
    line[i].lerp(line[i + 1], ((y - line[i].y) / (line[i + 1].y - line[i].y)).clamp(0.0, 1.0))
}

/// Outer end of the painted faces at height `y`, in the groove behind the wall of the intake.
pub fn groove(cage: &Anchors, y: f32) -> Vec3 {
    // The wall of the intake bends in most half way up; the sheet's edge came through it there.
    let clear = 0.0060 * (1.0 - ((y - 0.530) / 0.140).abs()).max(0.0);
    at(&cage.all("lcR dRb dRm dRa dr5"), y) + v(-0.0150 - clear, 0.0, -0.0170)
}

pub fn build(m: &mut MeshBuffer, cage: &Anchors) {
    let mut net = Net::default();
    let top = SEAM - 0.0012;
    let heights = [top, 0.6000, 0.5500, 0.5000, 0.4500, 0.4000, 0.3550];
    let (toe, knee) = (cage.at("dr4") + v(-0.0125, -0.0050, -0.0110), cage.at("dr4").lerp(cage.at("lcR"), 0.52) + v(-0.0225, 0.0, -0.0120));
    let mut rows: Vec<[Vec3; 3]> = heights.iter().map(|&y| [groove(cage, y), at(&RIDGE, y), at(&PAINT, y)]).collect();
    // Room for the corner of the door.
    rows[6][0].x -= 0.0075;
    rows[6][1].x -= 0.0036;
    rows.push([knee, at(&RIDGE, 0.3240), at(&PAINT, 0.3220)]);
    rows.push([toe, RIDGE[0], PAINT[0]]);
    let last = rows.len() - 1;
    for (r, row) in rows.iter().enumerate() {
        for (c, p) in row.iter().enumerate() {
            net.point(format!("p{r}{c}"), *p);
        }
    }
    for r in 0..last {
        net.ops(&format!("f out p{r}0 p{r}1 p{}1 p{}0\nf in p{r}1 p{r}2 p{}2 p{}1", r + 1, r + 1, r + 1, r + 1));
    }
    let ridge: String = (0..=last).map(|r| format!(" p{r}1")).collect();
    net.ops(&format!("c 4{ridge}\nk p00 p01 p02 p{last}0 p{last}1 p{last}2"));
    net.build(m, false, 3, |_| Style { flange: 0.0030, ..Style::panel(PART, M::BodyPaint) });

    // Dark behind the seam.
    let behind = |y: f32| [groove(cage, y), at(&RIDGE, y), at(&PAINT, y)].map(|p| p + v(-0.0020, 0.0, -0.0062)).to_vec();
    sheet(m, Surf::new(M::MatteBlackCavity, PART), &[behind(SEAM - 0.0100), behind(SEAM), behind(SEAM + 0.0040)], Facets { ru: 0.004, rv: 0.004, step: 0.030 }, 0.0010, Vec3::Z);
}
