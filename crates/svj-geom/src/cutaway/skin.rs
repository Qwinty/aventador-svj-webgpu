//! Thin castings round several shafts at once: outlines seen from a point inside, and the skin through a row of them.
use crate::hardware::{fillet, grid, hull, lathe, v2, Surf};
use crate::MeshBuffer;
use core::f32::consts::TAU;
use glam::{Mat4, Vec2};

/// `hardware::ring` with plain chamfers, a third lighter: for what is seen through other parts or in an open casing.
#[allow(clippy::too_many_arguments)]
pub fn ring(m: &mut MeshBuffer, s: Surf, at: Mat4, r0: f32, r1: f32, h: f32, bevel: f32, segs: usize) {
    let mut p = fillet(&[(v2(r0, 0.0), bevel), (v2(r1, 0.0), bevel), (v2(r1, h), bevel), (v2(r0, h), bevel)], 1, true);
    p.push(p[0]);
    lathe(m, s, at, &p, segs);
}

/// `hardware::pin` with plain chamfers.
pub fn pin(m: &mut MeshBuffer, s: Surf, at: Mat4, r: f32, h: f32, bevel: f32, segs: usize) {
    lathe(m, s, at, &fillet(&[(v2(0.0, 0.0), 0.0), (v2(r, 0.0), bevel), (v2(r, h), bevel), (v2(0.0, h), 0.0)], 1, false), segs);
}

/// Points of an outline; all outlines have as many, so any two can be joined.
const POINTS: usize = 112;

/// Where rays from `centre`, evenly spread, leave the convex shape wrapped round `circles`.
pub fn outline(centre: Vec2, circles: &[(Vec2, f32)]) -> Vec<Vec2> {
    let p = hull(circles, 72);
    (0..POINTS)
        .map(|i| {
            let d = Vec2::from_angle(i as f32 / POINTS as f32 * TAU);
            let far = (0..p.len())
                .filter_map(|k| {
                    let (a, e) = (p[k] - centre, p[(k + 1) % p.len()] - p[k]);
                    let det = d.perp_dot(e);
                    (det.abs() > 1e-12).then(|| (a.perp_dot(e) / det, a.perp_dot(d) / det)).filter(|&(t, u)| t > 0.0 && (-1e-4..=1.0001).contains(&u)).map(|(t, _)| t)
                })
                .fold(0.0, f32::max);
            centre + d * far
        })
        .collect()
}

/// Outer face of a casting along local Z through outlines at growing heights. Open at both ends.
pub fn skin(m: &mut MeshBuffer, s: Surf, at: Mat4, rows: &[(f32, Vec<Vec2>)]) {
    let mut way = 0.0;
    let ways: Vec<f32> = rows
        .iter()
        .enumerate()
        .map(|(j, (z, p))| {
            if j > 0 {
                way += (z - rows[j - 1].0).hypot(p[0].distance(rows[j - 1].1[0]));
            }
            way
        })
        .collect();
    grid(m, s, POINTS, rows.len(), true, |i, j| {
        let (z, p) = &rows[j];
        (at.transform_point3(p[i % POINTS].extend(*z)), v2(i as f32 / POINTS as f32 * 0.8, ways[j]))
    });
}
