//! Line of the door opening along the sill and up its front edge, and the cross-section of the sill. Tub (`monocoque`),
//! carbon, pad and seal (`body::flank`) and the lining of the cabin (`cockpit::trim`) all lie along it, so that they fit.
//!
//! Measured in photographs through the open door: the opening goes down almost upright in front and turns into the level
//! sill with a small radius; the top of the sill is about 106 mm across. The sill runs outwards towards the front: every X
//! here is the one at the front corner, and [`shift`] says how much further in it lies along the car.
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::vertex::oct_encode;

/// How much further in than at the front corner everything on the sill lies behind the door, and where that has run out (Z).
/// Five photographs, by pairs, to about 10 mm: outer edge of the carbon at X 0.79 behind, 0.82 at Z 0.3 and 0.86 in front.
const DEEP: f32 = 0.0700;
const EVEN: f32 = 0.7000;

/// How much further in the sill lies at `z`.
pub const fn shift(z: f32) -> f32 {
    let t = (z / EVEN).clamp(0.0, 1.0);
    DEEP * (1.0 - t * t * (3.0 - 2.0 * t))
}

/// Growth of [`shift`] along the car.
fn slope(z: f32) -> f32 {
    let t = (z / EVEN).clamp(0.0, 1.0);
    -DEEP * 6.0 * t * (1.0 - t) / EVEN
}

/// Direction of the sill at `z`, forwards.
pub fn along(z: f32) -> Vec3 {
    Vec3::new(-slope(z), 0.0, 1.0).normalize()
}

/// Bends a part that was built along a straight sill: triangles are divided until none is long or would sag, then every
/// point moves in by `by`, which must not depend on X.
pub fn bend(m: &mut MeshBuffer, by: impl Fn(Vec3) -> f32) {
    const LONG: f32 = 0.050;
    const SAG: f32 = 0.0001;
    let mut open: Vec<[u32; 3]> = m.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    m.indices.clear();
    let mut halves = std::collections::HashMap::new();
    while let Some(t) = open.pop() {
        let p = t.map(|i| m.vertices[i as usize].pos().with_x(0.0));
        let far = |k: usize| {
            let (a, b) = (p[k], p[(k + 1) % 3]);
            let sag = (by((a + b) * 0.5) - (by(a) + by(b)) * 0.5).abs();
            if a.distance(b) > LONG || sag > SAG { a.distance(b) } else { 0.0 }
        };
        let k = (0..3).max_by(|&a, &b| far(a).total_cmp(&far(b))).unwrap();
        if far(k) == 0.0 {
            // A needle halved at its own middle leaves nothing.
            let at = t.map(|i| m.vertices[i as usize].pos());
            if (0..3).all(|k| at[k].distance(at[(k + 1) % 3]) > 1e-6) {
                m.indices.extend(t);
            }
            continue;
        }
        // The longest of these sides is halved, for the neighbour on it at the same point.
        let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        let h = *halves.entry((a.min(b), a.max(b))).or_insert_with(|| {
            let (p, q) = (m.vertices[a as usize], m.vertices[b as usize]);
            let mut v = p;
            v.position = ((p.pos() + q.pos()) * 0.5).to_array();
            v.normal = oct_encode((p.n() + q.n()).normalize_or(p.n()));
            v.uv = [(p.uv[0] + q.uv[0]) * 0.5, (p.uv[1] + q.uv[1]) * 0.5];
            m.vertices.push(v);
            m.vertices.len() as u32 - 1
        });
        open.extend([[a, h, c], [h, b, c]]);
    }
    for v in &mut m.vertices {
        const E: f32 = 0.0010;
        let (p, n) = (v.pos(), v.n());
        let steep = |d: Vec3| (by(p + d) - by(p - d)) / (2.0 * E);
        v.position[0] -= by(p);
        v.normal = oct_encode((n + n.x * Vec3::new(0.0, steep(Vec3::Y * E), steep(Vec3::Z * E))).normalize());
    }
}

/// Middle of the seal on the sill, and half its width.
pub const SEAL_X: f32 = 0.8250;
pub const SEAL_HALF: f32 = 0.0155;
/// Outer edge of the carbon beside the seal.
pub const EDGE_X: f32 = 0.8600;
/// Inner wall of the tub at the sill. The lining lies on it.
pub const INNER_X: f32 = 0.7600;
/// Crossed seam in the suede, and how far beyond it the lining laps over the pad of the door frame.
pub const SEAM_X: f32 = 0.7740;
pub const LAP: f32 = 0.0085;
/// The middle of the seal lies this far inside the top of the tub.
pub const TUB: f32 = 0.0130;

/// Top of the tub behind and along the level part.
pub const TUB_TOP: f32 = LEVEL - TUB;

/// Level part (height), the corner of the two straight lines (Z), the upper end of the front edge (Z, Y), radius of the round.
const LEVEL: f32 = 0.3620;
const CORNER: f32 = 0.7570;
pub const HEAD: [f32; 2] = [0.7690, 0.7000];
const RADIUS: f32 = 0.1120;

/// Rear edge: middle of the seal (Z, Y, X), from the level part round the wide corner up to the foot of the fixed window.
/// The first point only gives the direction.
const REAR: [[f32; 3]; 10] = [
    [0.0500, LEVEL, SEAL_X - DEEP], [REAR_Z, LEVEL, SEAL_X - DEEP], [-0.0450, 0.3805, 0.7545], [-0.0820, 0.4160, 0.7545], [-0.1160, 0.4640, 0.7545],
    [-0.1430, 0.5180, 0.7550], [-0.1600, 0.5800, 0.7565], [-0.1695, 0.6450, 0.7600], [-0.1785, 0.7300, 0.7655], [-0.1815, 0.8120, 0.7600],
];
/// Where the level sill passes into [`rear`] (Z).
pub const REAR_Z: f32 = 0.0;
/// Steps of [`rear`] from the sill to the window.
pub const REAR_STEPS: f32 = 8.0;

/// A place on the line, as (Z, Y), and the way out of the opening there: down on the sill, forwards at the front edge.
#[derive(Clone, Copy)]
pub struct Place {
    pub at: Vec2,
    pub out: Vec2,
}

impl Place {
    /// Point `d` outside the line.
    pub fn p(&self, x: f32, d: f32) -> Vec3 {
        let q = self.at + self.out * d;
        Vec3::new(x, q.y, q.x)
    }

    /// How far outside the line the first of two walls is: a level one at height `y` and an upright one at `z`.
    pub fn reach(&self, z: f32, y: f32) -> f32 {
        let far = |d: f32, o: f32| if o.abs() > 1e-4 && d / o > 0.0 { d / o } else { f32::MAX };
        far(z - self.at.x, self.out.x).min(far(y - self.at.y, self.out.y))
    }
}

/// The round: its middle, and the way out at the end on the front edge.
fn round() -> (Vec2, Vec2) {
    let up = Vec2::new(HEAD[0] - CORNER, HEAD[1] - LEVEL).normalize();
    let out = Vec2::new(up.y, -up.x);
    // Same distance from both straight lines.
    (Vec2::new(CORNER - RADIUS * (1.0 + out.y) / out.x, LEVEL + RADIUS), out)
}

/// Straight sill from `from` on, `n` steps round the corner, and the front edge up to `HEAD`.
pub fn places(from: &[f32], n: usize, upright: usize) -> Vec<Place> {
    let (middle, out) = round();
    let down = Vec2::new(0.0, -1.0);
    let mut p: Vec<Place> = from.iter().filter(|&&z| z < middle.x - 0.010).map(|&z| Place { at: Vec2::new(z, LEVEL), out: down }).collect();
    let end = out.y.atan2(out.x) + core::f32::consts::FRAC_PI_2;
    p.extend((0..=n).map(|i| {
        let out = Vec2::from_angle(end * i as f32 / n as f32 - core::f32::consts::FRAC_PI_2);
        Place { at: middle + out * RADIUS, out }
    }));
    let foot = middle + out * RADIUS;
    p.extend((1..=upright).map(|i| Place { at: foot.lerp(Vec2::from(HEAD), i as f32 / upright as f32), out }));
    p
}

/// The rear edge at step `t`, 0 on the sill and [`REAR_STEPS`] at the window, and X of the seal there.
pub fn rear(t: f32) -> (Place, f32) {
    let i = (t.max(0.0) as usize).min(REAR.len() - 3);
    let k = t - i as f32;
    let p = |j: usize| Vec3::from(REAR[j.min(REAR.len() - 1)]);
    let (a, b, c, d) = (p(i), p(i + 1), p(i + 2), if i + 3 < REAR.len() { p(i + 3) } else { p(i + 2) * 2.0 - p(i + 1) });
    let (m, n) = ((c - a) * 0.5, (d - b) * 0.5);
    let (two, three) = (b * -3.0 + c * 3.0 - m * 2.0 - n, b * 2.0 - c * 2.0 + m + n);
    let (q, way) = (b + (m + (two + three * k) * k) * k, m + (two * 2.0 + three * 3.0 * k) * k);
    let way = way.truncate().normalize();
    (Place { at: q.truncate(), out: Vec2::new(-way.y, way.x) }, q.z)
}

/// Step of [`rear`] at height `y`.
pub fn rear_at(y: f32) -> f32 {
    let (mut a, mut b) = (0.0, REAR_STEPS);
    for _ in 0..20 {
        let t = (a + b) * 0.5;
        if rear(t).0.at.y < y { a = t } else { b = t }
    }
    a
}

/// Way out of the opening from the middle of the round towards a point (Z, Y).
pub fn towards(z: f32, y: f32) -> Place {
    let (middle, _) = round();
    let out = (Vec2::new(z, y) - middle).normalize();
    Place { at: middle + out * RADIUS, out }
}

/// Place at height `y` on the front edge or its continuation upwards.
pub fn front(y: f32) -> Place {
    let (middle, out) = round();
    let foot = middle + out * RADIUS;
    Place { at: foot + out.perp() * ((y - foot.y) / out.x), out }
}

/// The place on the line nearest to a point (Z, Y) outside of it.
pub fn beside(p: Vec2) -> Place {
    let (middle, out) = round();
    let up = (p - middle).dot(out.perp());
    if p.x <= middle.x {
        Place { at: Vec2::new(p.x, LEVEL), out: Vec2::new(0.0, -1.0) }
    } else if up >= 0.0 {
        Place { at: middle + out * RADIUS + out.perp() * up, out }
    } else {
        towards(p.x, p.y)
    }
}

/// The front edge leans in with the door above this height.
pub fn lean(y: f32) -> f32 {
    0.075 * (y - 0.440).max(0.0)
}

/// Inner wall of the tub along the car. Behind the seat it turns inwards; in front (`wall`) it meets the slanted front wall.
pub fn inner(z: f32, wall: f32) -> f32 {
    let t: [[f32; 2]; 8] = [
        [-0.606, 0.600], [-0.460, 0.604], [-0.360, 0.625], [-0.250, 0.668], [-0.160, 0.687], [-0.100, INNER_X - DEEP], [wall - 0.004, INNER_X], [wall + 0.012, 0.7450],
    ];
    if z > t[5][0] && z < t[6][0] {
        return INNER_X - shift(z);
    }
    let i = t.windows(2).position(|w| z <= w[1][0]).unwrap_or(t.len() - 2);
    let k = ((z - t[i][0]) / (t[i + 1][0] - t[i][0])).clamp(0.0, 1.0);
    t[i][1] + (t[i + 1][1] - t[i][1]) * k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_the_measured_one() {
        // Inner edge of the seal in the photograph from the side: height over its level part, Z. The level itself is only
        // known to 30 mm there, so ours stays.
        let p = places(&[0.0], 24, 24);
        let edge = |p: &Place| p.p(0.0, -0.0120);
        for (up, z) in [(0.028, 0.722), (0.064, 0.741), (0.105, 0.750), (0.167, 0.750), (0.220, 0.752)] {
            let y = LEVEL + 0.0120 + up;
            let front = edge(p.iter().min_by(|a, b| (edge(a).y - y).abs().total_cmp(&(edge(b).y - y).abs())).unwrap()).z;
            assert!((front - z).abs() < 0.015, "{up} over the level: {front:.3}, measured {z}");
        }
        for w in p.windows(2) {
            assert!(w[0].at.distance(w[1].at) < 0.70 && w[0].out.dot(w[1].out) > 0.99);
        }
        // Middle of the seal at the rear: four photographs through the open door agree within 5 mm.
        for (y, z) in [(0.420, -0.080), (0.440, -0.098), (0.475, -0.121), (0.520, -0.144), (0.580, -0.160), (0.640, -0.166), (0.730, -0.171)] {
            let p = rear(rear_at(y)).0.at;
            assert!((p.x - z).abs() < 0.008, "rear edge at {y}: {:.3}, measured {z}", p.x);
        }
        // Outer edge of the carbon along the sill: mean of all pairs of photographs that see it.
        for (z, x) in [(0.0, 0.790), (0.1, 0.789), (0.2, 0.795), (0.3, 0.816), (0.45, 0.843), (0.6, 0.861)] {
            assert!((EDGE_X - shift(z) - x).abs() < 0.012, "edge at {z}: {:.3}, measured {x}", EDGE_X - shift(z));
        }
        // From the seam to the outer edge of the carbon.
        assert!((EDGE_X - SEAM_X - 0.093).abs() < 0.008);
    }
}
