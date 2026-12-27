//! Sewn seams for the whole cabin: thread that dives into its holes, and the cloth it pulls down.
//!
//! [`seam`] takes a line lying on a [`Skin`] and a [`Kind`]. Sizes come from photographs of real SVJs: stitches
//! counted along the door pull in the sill, the dash vents and the seat's own flank.
//!
//! What the shaders get to see:
//! - Thread is `StitchAccent`: `uv.x` metres along the thread, `uv.y` metres round it, tangent along it.
//! - The strip of cloth along a seam keeps its material. `uv.x` counts stitches (whole numbers are the holes),
//!   `uv.y` is [`BED_UV`] plus the metres from the middle of the seam, left positive. No other leather or suede has
//!   such a `uv.y`.
//! - The holes and the gap of a joint are `MatteBlackCavity` with the same coordinates.
use super::kit::*;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::MaterialId as M;

/// `uv.y` in the middle of the strip of cloth along a seam.
pub const BED_UV: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One fine row, as along the edges of an inlay.
    Single,
    /// Two rows left and right of a joint, the edges of both pieces turned under between them.
    Double,
    /// Crosses over a joint.
    Cross,
    /// The same, larger and in thicker thread, along the edge of the dash.
    BroadCross,
    /// Cloth turned under along the line and sewn down beside it onto what lies to the right. Only the left cloth is
    /// used, so the line has to run with the turned piece on its left.
    Hem,
    /// Two pieces sewn together from behind: a joint without visible thread.
    Plain,
}

/// Measures of a kind of seam, metres.
struct Gauge {
    pitch: f32,
    /// From the middle of the seam to its holes.
    reach: f32,
    thread: f32,
    /// How far the end of a stitch lies beside its start.
    slant: f32,
    /// Section of the cloth outwards: distance, height in the row of a hole, height between two. Where it does not
    /// start in the middle, a gap is left there: the joint of two pieces.
    bed: &'static [[f32; 3]],
    /// Section of the thread: angles from its foot on one side over the top to the other foot, degrees.
    round: &'static [f32],
    /// Along a stitch: share of the way, lift of the thread's middle in radii, share of the height in its middle.
    way: &'static [[f32; 3]],
}

const ROUND: &[f32] = &[-28.0, 36.0, 90.0, 144.0, 208.0];
const ARCH: &[[f32; 3]] = &[[0.0, -1.2, 0.0], [0.09, 0.15, 0.25], [0.28, 0.55, 1.0], [0.72, 0.55, 1.0], [0.91, 0.15, 0.25], [1.0, -1.2, 0.0]];

const SINGLE: Gauge = Gauge {
    pitch: 0.0034,
    reach: 0.0,
    thread: 0.00030,
    slant: 0.00020,
    bed: &[[0.0, 0.00004, 0.00012], [0.0012, 0.00016, 0.00018], [0.0026, -0.00014, -0.00014]],
    round: &[-20.0, 55.0, 125.0, 200.0],
    way: &[[0.0, -1.2, 0.0], [0.20, 0.60, 1.0], [0.80, 0.60, 1.0], [1.0, -1.2, 0.0]],
};
const HEM: Gauge = Gauge {
    reach: 0.0021,
    bed: &[[-0.0004, 0.00015, 0.00015], [0.0, 0.00062, 0.00062], [0.0011, 0.00080, 0.00086], [0.0021, 0.00016, 0.00046], [0.0044, -0.00014, -0.00014]],
    ..SINGLE
};
const PLAIN: Gauge = Gauge {
    pitch: 0.0080,
    bed: &[[0.00020, -0.00010, -0.00010], [0.00050, 0.00040, 0.00040], [0.0013, 0.00062, 0.00066], [0.0028, 0.00034, 0.00038], [0.0048, -0.00014, -0.00014]],
    ..SINGLE
};
const DOUBLE: Gauge = Gauge {
    pitch: 0.0062,
    reach: 0.0031,
    thread: 0.00041,
    slant: 0.00042,
    bed: &[[0.00020, -0.00010, -0.00010], [0.00055, 0.00050, 0.00050], [0.0013, 0.00078, 0.00082], [0.0023, 0.00046, 0.00062], [0.0031, 0.00006, 0.00028], [0.0043, 0.00016, 0.00022], [0.0058, -0.00014, -0.00014]],
    round: ROUND,
    way: ARCH,
};
const CROSS: Gauge = Gauge {
    pitch: 0.0060,
    reach: 0.0025,
    thread: 0.00041,
    slant: 0.0,
    bed: &[[0.00020, -0.00010, -0.00010], [0.00055, 0.00048, 0.00048], [0.0012, 0.00070, 0.00074], [0.0025, 0.00005, 0.00032], [0.0037, 0.00016, 0.00022], [0.0052, -0.00014, -0.00014]],
    round: ROUND,
    way: ARCH,
};
/// Measured in a photograph with a solved camera: 6.3 mm from cross to cross, 5.8 mm wide, thread 1.1 mm.
const BROAD: Gauge = Gauge {
    pitch: 0.0063,
    reach: 0.0029,
    thread: 0.00054,
    bed: &[[0.00020, -0.00010, -0.00010], [0.00055, 0.00048, 0.00048], [0.0013, 0.00070, 0.00074], [0.0029, 0.00005, 0.00034], [0.0042, 0.00016, 0.00022], [0.0058, -0.00014, -0.00014]],
    ..CROSS
};

impl Kind {
    const fn gauge(self) -> &'static Gauge {
        match self {
            Kind::Single => &SINGLE,
            Kind::Double => &DOUBLE,
            Kind::Cross => &CROSS,
            Kind::BroadCross => &BROAD,
            Kind::Hem => &HEM,
            Kind::Plain => &PLAIN,
        }
    }
}

/// Sew along `line`, which lies on `skin`. `cloth` is what lies left and right of the line, seen from outside along
/// its direction: it is drawn down by the thread and, except under a single row, rolled into the joint. Without it
/// only the thread is laid, for places where the surface already has its own joint.
pub fn seam(m: &mut MeshBuffer, skin: &Skin, line: &[Contact], kind: Kind, cloth: Option<[M; 2]>) {
    let g = kind.gauge();
    let Some(track) = Track::new(skin, line, g.pitch) else { return };
    let sides: &[f32] = match kind {
        Kind::Single => &[0.0],
        Kind::Hem => &[1.0],
        Kind::Plain => &[],
        Kind::Double | Kind::Cross | Kind::BroadCross => &[1.0, -1.0],
    };
    if let Some(cloth) = cloth {
        for (side, mat) in [1.0, -1.0].into_iter().zip(cloth).take(if kind == Kind::Hem { 1 } else { 2 }) {
            bed(m, &track, g, side, mat);
        }
        // Just under the line where the turned edges come up.
        match kind {
            Kind::Single => {}
            Kind::Hem => joint(m, &track, [-0.00016, -0.00065], 0.00040),
            _ => joint(m, &track, [g.bed[0][0] + 0.00016, -g.bed[0][0] - 0.00016], 0.00012),
        }
    }
    let rise = |row: usize| if cloth.is_some() { g.bed[row][1] } else { 0.0 };
    // Where the thread lies on the cloth, and the crown of the cloth between the holes of a cross.
    let at_hole = g.bed.iter().position(|b| b[0] >= g.reach).unwrap_or(0);
    let crown = if cloth.is_some() { g.bed.iter().fold(0.0f32, |h, b| h.max(b[2])) } else { 0.0 };
    let rows: Vec<Vec<Vec2>> = sides
        .iter()
        .enumerate()
        .map(|(i, side)| {
            let place = |k: usize| {
                // On a closed line the last hole is the first one.
                let own = if track.closed { k % track.count } else { k };
                v2(k as f32 + 0.05 * chance(own, 3 + i), side * g.reach + 0.00010 * chance(own, 5 + i))
            };
            (0..=track.count).map(place).collect()
        })
        .collect();
    let surface = rise(at_hole);
    for row in &rows {
        for q in &row[usize::from(!track.closed)..row.len() - 1] {
            hole(m, &track, *q, surface, g);
        }
    }
    // A stitch ends a little before the hole: the thread turns down there and the next one comes up.
    let turn = g.thread * if kind == Kind::BroadCross { 0.35 } else { 0.75 } / g.pitch;
    for k in 0..track.count {
        if matches!(kind, Kind::Cross | Kind::BroadCross) {
            let (left, right) = (&rows[0], &rows[1]);
            for (a, b, over) in [(left[k], right[k + 1], 0.0), (right[k], left[k + 1], 1.0)] {
                strand(m, &track, a + v2(turn, 0.0), b - v2(turn, 0.0), g, [surface, crown + over * g.thread * 1.2], k * 2 + over as usize);
            }
            continue;
        }
        for (i, row) in rows.iter().enumerate() {
            let lean = v2(turn, g.slant * 0.5 * (1.0 + 0.3 * chance(k, 9 + i)));
            let middle = if cloth.is_some() { g.bed[at_hole][2] } else { 0.0 };
            strand(m, &track, row[k] + lean, row[k + 1] - lean, g, [surface, middle], k * 2 + i);
        }
    }
}

/// Even random number from -1 to 1 for stitch `k`.
fn chance(k: usize, salt: usize) -> f32 {
    let mut h = (k as u32).wrapping_mul(0x9e37_79b1) ^ (salt as u32).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32 * 2.0 - 1.0
}

/// A line cut into whole stitches. Places on it are given as (stitches from the start, metres to the left).
struct Track<'a> {
    skin: &'a Skin,
    /// Points of the line at even steps of half a stitch, with the direction to the left.
    at: Vec<(Contact, Vec3)>,
    count: usize,
    closed: bool,
}

impl<'a> Track<'a> {
    fn new(skin: &'a Skin, line: &[Contact], pitch: f32) -> Option<Self> {
        if line.len() < 3 {
            return None;
        }
        let points: Vec<Vec3> = line.iter().map(|c| c.p).collect();
        let normals: Vec<Vec3> = line.iter().map(|c| c.n).collect();
        const PER: usize = 4;
        let (points, normals) = (spline(&points, PER), spline(&normals, PER));
        let far: Vec<f32> = std::iter::once(0.0).chain(points.windows(2).scan(0.0, |sum, w| { *sum += w[0].distance(w[1]); Some(*sum) })).collect();
        let total = far[far.len() - 1];
        let count = (total / pitch).round() as usize;
        if count == 0 {
            return None;
        }
        let closed = points[0].distance(points[points.len() - 1]) < 1e-4;
        let steps = count * 2;
        let plain: Vec<Contact> = (0..=steps)
            .map(|k| {
                let d = total * k as f32 / steps as f32;
                let i = far.partition_point(|x| *x <= d).clamp(1, far.len() - 1);
                let t = ((d - far[i - 1]) / (far[i] - far[i - 1]).max(1e-9)).clamp(0.0, 1.0);
                Contact { p: points[i - 1].lerp(points[i], t), n: normals[i - 1].lerp(normals[i], t).normalize_or(normals[i]) }
            })
            .collect();
        let at = (0..=steps)
            .map(|k| {
                let (a, b) = match k {
                    _ if closed => ((k + steps - 1) % steps, (k + 1) % steps),
                    _ => (k.saturating_sub(1), (k + 1).min(steps)),
                };
                let c = plain[k];
                (c, c.n.cross(plain[b].p - plain[a].p).normalize_or(c.n.any_orthonormal_vector()))
            })
            .collect();
        Some(Self { skin, at, count, closed })
    }

    /// The surface at a place of the line.
    fn on(&self, q: Vec2) -> Contact {
        let f = (q.x * 2.0).clamp(0.0, (self.at.len() - 1) as f32);
        let i = (f as usize).min(self.at.len() - 2);
        let t = f - i as f32;
        let ((a, left_a), (b, left_b)) = (self.at[i], self.at[i + 1]);
        let flat = Contact { p: a.p.lerp(b.p, t) + left_a.lerp(left_b, t) * q.y, n: a.n.lerp(b.n, t).normalize_or(a.n) };
        self.skin.near(flat.p, flat.n).unwrap_or(flat)
    }
}

/// One side of the cloth along a seam: from the joint over the turned edge and past the holes to where it lies flat.
fn bed(m: &mut MeshBuffer, track: &Track, g: &Gauge, side: f32, mat: M) {
    let s = surf(mat);
    let (nu, nv) = (g.bed.len(), track.count * 2 + 1);
    let ground: Vec<Vec<Contact>> = (0..nv).map(|j| g.bed.iter().map(|b| track.on(v2(j as f32 * 0.5, side * b[0]))).collect()).collect();
    let points: Vec<Vec<Vec3>> = (0..nv)
        .map(|j| {
            let end = !track.closed && (j == 0 || j == nv - 1);
            let pull = 1.0 + 0.25 * chance(j / 2, 21);
            (0..nu)
                .map(|i| {
                    let [_, hole, between] = g.bed[i];
                    let h = if end { hole.min(-0.00014) } else if j % 2 == 0 { mix(between, hole, pull) } else { between };
                    ground[j][i].p + ground[j][i].n * h
                })
                .collect()
        })
        .collect();
    let mut normals = vec![vec![Vec3::ZERO; nu]; nv];
    for j in 0..nv - 1 {
        for i in 0..nu - 1 {
            let n = (points[j + 1][i + 1] - points[j][i]).cross(points[j + 1][i] - points[j][i + 1]) * -side;
            for (a, b) in [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)] {
                normals[b][a] += n;
            }
        }
    }
    if track.closed {
        for i in 0..nu {
            let sum = normals[0][i] + normals[nv - 1][i];
            normals[0][i] = sum;
            normals[nv - 1][i] = sum;
        }
    }
    let first = m.vertices.len() as u32;
    for j in 0..nv {
        for i in 0..nu {
            let n = normals[j][i].normalize_or(ground[j][i].n);
            // The rim takes the light like the cloth it comes out of, so that no edge shows.
            let rim = i == nu - 1 || !track.closed && (j == 0 || j == nv - 1);
            let n = if rim { ground[j][i].n } else if n.dot(ground[j][i].n) < 0.0 { -n } else { n };
            let along = points[(j + 1).min(nv - 1)][i] - points[j.saturating_sub(1)][i];
            m.vertex(points[j][i], n, along.reject_from(n).normalize_or(n.any_orthonormal_vector()), v2(j as f32 * 0.5, BED_UV + side * g.bed[i][0]), s.mat, s.part);
        }
    }
    let at = |i: usize, j: usize| first + (j * nu + i) as u32;
    for j in 0..nv - 1 {
        for i in 0..nu - 1 {
            // Left of the line the section runs left, right of it right: the same order would face down.
            let q = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
            if side > 0.0 { m.quad(q[0], q[1], q[2], q[3]) } else { m.quad(q[0], q[3], q[2], q[1]) }
        }
    }
}

/// The dark bottom of the gap between two pieces of cloth, from `edges[0]` on the left to `edges[1]`.
fn joint(m: &mut MeshBuffer, track: &Track, edges: [f32; 2], rise: f32) {
    let s = surf(M::MatteBlackCavity);
    let ends = if track.closed { 0..=track.count } else { 1..=track.count - 1 };
    let first = m.vertices.len() as u32;
    let count = ends.clone().count() as u32;
    for k in ends {
        for x in edges {
            let c = track.on(v2(k as f32, x));
            let along = track.at[k * 2].1.cross(c.n).normalize_or(c.n.any_orthonormal_vector());
            m.vertex(c.p + c.n * rise, c.n, along, v2(k as f32, BED_UV + x), s.mat, s.part);
        }
    }
    for k in 0..count.saturating_sub(1) {
        let a = first + k * 2;
        m.quad(a, a + 1, a + 3, a + 2);
    }
}

/// A hole that thread goes down into: a dark lozenge, half of it under the thread.
fn hole(m: &mut MeshBuffer, track: &Track, q: Vec2, rise: f32, g: &Gauge) {
    let s = surf(M::MatteBlackCavity);
    let c = track.on(q);
    let out = if q.y.abs() < g.reach * 0.5 { 0.0 } else { q.y.signum() };
    let left = (track.on(q + v2(0.0, 0.0005)).p - c.p).normalize_or(c.n.any_orthonormal_vector());
    let along = left.cross(c.n);
    let r = g.thread;
    let middle = c.p + c.n * (rise + 0.00010) + left * (out * r * 0.45);
    let first = m.vertices.len() as u32;
    for d in [along * r * 0.85, left * r * 1.35, along * r * -0.85, left * r * -1.35] {
        m.vertex(middle + d, c.n, along, v2(q.x, BED_UV + q.y), s.mat, s.part);
    }
    m.quad(first, first + 1, first + 2, first + 3);
}

/// One stitch from hole to hole: an arch of thread, open below where it lies on the cloth. `height` of the cloth
/// under its ends and under its middle.
fn strand(m: &mut MeshBuffer, track: &Track, from: Vec2, to: Vec2, g: &Gauge, height: [f32; 2], seed: usize) {
    let s = surf(M::StitchAccent);
    let r = g.thread * (1.0 + 0.05 * chance(seed, 11));
    let full = 1.0 + 0.18 * chance(seed, 13);
    let path: Vec<(Vec3, Vec3)> = g
        .way
        .iter()
        .map(|&[t, lift, middle]| {
            let c = track.on(from.lerp(to, t));
            let lift = if lift > 0.0 { lift * full } else { lift };
            (c.p + c.n * (mix(height[0], height[1], middle) + lift * r), c.n)
        })
        .collect();
    let first = m.vertices.len() as u32;
    // Where the twist starts differs from stitch to stitch.
    let mut along = 0.004 * (1.0 + chance(seed, 17));
    for (i, &(p, n)) in path.iter().enumerate() {
        if i > 0 {
            along += p.distance(path[i - 1].0);
        }
        let t = (path[(i + 1).min(path.len() - 1)].0 - path[i.saturating_sub(1)].0).normalize_or(n.any_orthonormal_vector());
        let x = n.cross(t).normalize_or(t.any_orthonormal_vector());
        let y = t.cross(x);
        // Pulled tight at its ends, a little flat and wide where it lies free.
        let (wide, high) = if i == 0 || i == path.len() - 1 { (0.80, 0.90) } else { (1.08, 0.94) };
        for a in g.round {
            let (sn, cs) = a.to_radians().sin_cos();
            let o = x * cs * wide + y * sn * high;
            m.vertex(p + o * r, (x * cs * high + y * sn * wide).normalize(), t, v2(along, a.to_radians() * r), s.mat, s.part);
        }
    }
    let w = g.round.len() as u32;
    for i in 0..path.len() as u32 - 1 {
        for j in 0..w - 1 {
            let (a, b) = (first + i * w + j, first + (i + 1) * w + j);
            m.quad(a, a + 1, b + 1, b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cushion of 80 mm radius with a seam over it.
    fn sewn(kind: Kind) -> (MeshBuffer, f32) {
        let cushion = part(|m| sphere(m, surf(M::AlcantaraBlack), glam::Mat4::IDENTITY, 0.080, 96));
        let skin = Skin::new(&cushion, -Vec3::Y);
        let line = skin.trace(&[v(-0.040, 1.0, 0.0), v(0.040, 1.0, 0.0)], 0.006);
        let far = line.windows(2).map(|w| w[0].p.distance(w[1].p)).sum();
        (part(|m| seam(m, &skin, &line, kind, Some([M::AlcantaraBlack, M::LeatherBlack]))), far)
    }

    #[test]
    fn faces_look_out_of_the_cloth() {
        for kind in [Kind::Single, Kind::Double, Kind::Cross, Kind::Hem, Kind::Plain] {
            let (m, _) = sewn(kind);
            let mut wrong = 0;
            for t in m.indices.chunks_exact(3) {
                let q = [0, 1, 2].map(|k| m.vertices[t[k] as usize]);
                let n = (q[1].pos() - q[0].pos()).cross(q[2].pos() - q[0].pos());
                wrong += usize::from(n.dot(q[0].n() + q[1].n() + q[2].n()) < 0.0);
            }
            assert_eq!(wrong, 0, "{kind:?}: faces against their normals");
        }
    }

    #[test]
    fn thread_lies_on_the_cloth_and_ends_below_it() {
        for kind in [Kind::Single, Kind::Double, Kind::Cross, Kind::Hem] {
            let (m, far) = sewn(kind);
            let heights: Vec<f32> = m.vertices.iter().filter(|q| q.material() == M::StitchAccent as u32).map(|q| q.pos().length() - 0.080).collect();
            let (low, high) = heights.iter().fold((1.0f32, -1.0f32), |(a, b), h| (a.min(*h), b.max(*h)));
            assert!(low < 0.0 && low > -0.0014, "{kind:?}: lowest {low}");
            assert!(high > 0.0004 && high < 0.0022, "{kind:?}: highest {high}");
            let per_strand = kind.gauge().round.len() * kind.gauge().way.len();
            let rows = if matches!(kind, Kind::Single | Kind::Hem) { 1.0 } else { 2.0 };
            let expected = (far / kind.gauge().pitch).round() * rows;
            assert_eq!(heights.len() / per_strand, expected as usize, "{kind:?}: stitches");
        }
    }
}
