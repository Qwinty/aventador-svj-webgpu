//! Inside of the scissor door: frame, trim card, hinge arm, latch, handles; and its gas strut.
//!
//! The sill decides the depth. Beside it the door may reach in to `SLAB_X` less `reach` only; above it
//! the frame and the card stand over the sill. Ahead of the slab the door is hollow: there the hinge
//! arm and the gas strut lie while it is shut.
use super::super::sheet::sheet;
use crate::door_opening as line;
use super::door_pillar::seal_foot;
use super::super::finish::Style;
use super::super::solid::{inset, loft as walls, prism};
use super::kit::{spread, Anchors, Field, Net};
use super::{door_edge, shut_pillar, speaker, BLADE};
use crate::engine_bay::loft::{cap, refined, solid, Facets};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::vertex::oct_encode;
use svj_core::hardpoints::{DOOR_L, DOOR_STRUT_L};
use svj_core::{MaterialId as M, PartId as P};

const PART: P = P::DoorL;
/// Inner face of the lower door at the front, clear of the sill.
const SLAB_X: f32 = 0.884;

/// How much further in that face lies: beside the sill it follows it, higher up it stays clear of the pillar and its latch.
fn reach(p: Vec3) -> f32 {
    let t = ((p.y - 0.385) / 0.190).clamp(0.0, 1.0);
    line::shift(p.z) * (1.0 - t * t * (3.0 - 2.0 * t))
}
/// Front face of the slab, which carries the hinge arm.
const SLAB_Z: f32 = 0.800;
/// Front end of its foot.
const FOOT_Z: f32 = 0.782;
/// The inner corner there is round, full at the foot and running out upwards.
const ROUND: f32 = 0.034;

/// How far a point of the slab lies behind its front end, which slants at the foot.
fn behind(p: Vec3) -> f32 {
    p.z - mix(FOOT_Z, SLAB_Z, ((p.y - 0.300) / 0.040).clamp(0.0, 1.0))
}

/// The point on the slab's inner face, drawn back where the corner is round.
fn inner(z: f32, y: f32) -> Vec3 {
    let d = (behind(Vec3::new(0.0, y, z)) + ROUND).clamp(0.0, ROUND);
    let back = (ROUND - (ROUND * ROUND - d * d).sqrt()) * (1.0 - (y - 0.420) / 0.120).clamp(0.0, 1.0);
    Vec3::new(SLAB_X + back - reach(Vec3::new(0.0, y, z)), y, z)
}

/// Part of an outline where `at` lies between two levels.
fn between(p: &[Vec3], at: impl Fn(Vec3) -> f32, low: f32, high: f32) -> Vec<Vec3> {
    let half = |p: &[Vec3], side: &dyn Fn(Vec3) -> f32| {
        let mut out = vec![];
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            let (s, t) = (side(a), side(b));
            if s >= 0.0 {
                out.push(a);
            }
            if s * t < 0.0 {
                out.push(a.lerp(b, s / (s - t)));
            }
        }
        out
    };
    half(&half(p, &|q| at(q) - low), &|q| high - at(q))
}

/// Inner face of the slab: flat, with the round corner in strips of its own, so that no long triangle bends it.
fn inner_face(m: &mut MeshBuffer, s: Surf, ring: &[Vec3]) {
    let mut cuts: Vec<f32> = (0..18).map(|i| 0.050 * (i as f32 - 19.0)).collect();
    cuts.extend([-1.0, -0.8, -0.62, -0.46, -0.32, -0.2, -0.1, 1.0].map(|c| c * ROUND));
    let mut floors = vec![0.0, 0.340];
    floors.extend((0..=16).map(|i| 0.380 + 0.0125 * i as f32));
    floors.push(2.0);
    for (i, c) in cuts.windows(2).enumerate() {
        let strip = between(ring, behind, if i == 0 { -9.0 } else { c[0] }, c[1]);
        for y in floors.windows(2) {
            let part = between(&strip, |p| p.y, y[0], y[1]);
            if part.len() < 3 {
                continue;
            }
            let first = m.vertices.len();
            cap(m, s, &part, -Vec3::X);
            for v in &mut m.vertices[first..] {
                let (p, e) = (v.pos(), 0.0002);
                let slope = |dz: f32, dy: f32| (inner(p.z + dz, p.y + dy).x - inner(p.z - dz, p.y - dy).x) / (2.0 * e);
                v.position = inner(p.z, p.y).to_array();
                v.normal = oct_encode(Vec3::new(-1.0, slope(0.0, e), slope(e, 0.0)).normalize());
            }
        }
    }
}

/// Glass line of the door at `z`: x and height of the window's foot.
pub fn belt(cage: &Anchors, z: f32) -> (f32, f32) {
    let p = cage.all("b3 b2 b1 dr1");
    let i = p.windows(2).position(|w| z <= w[1].z).unwrap_or(2);
    let t = (z - p[i].z) / (p[i + 1].z - p[i].z);
    let q = p[i].lerp(p[i + 1], t);
    (q.x, q.y)
}

/// Rear edge of the door at height `y`.
fn rear_edge(cage: &Anchors, y: f32) -> f32 {
    let p = cage.all("dr4 lcR dRb dRm dRa dr5");
    let i = p.windows(2).position(|w| y <= w[1].y).unwrap_or(4);
    p[i].z + (p[i + 1].z - p[i].z) * ((y - p[i].y) / (p[i + 1].y - p[i].y)).max(0.0)
}

pub fn build(m: &mut MeshBuffer, cage: &Anchors, skin: &Field) {
    frame_parts(m, cage, skin);
    door_edge::holes(m, |y| rear_edge(cage, y));
    shoulder(m, cage, skin);
    waist(m, cage, skin);
    let mut trim = MeshBuffer::default();
    let weave = card(&mut trim, cage);
    weave.lay(&mut trim);
    let face = Field::new(&trim, Vec3::X, |_, _| true);
    fittings(&mut trim, cage, &face);
    returns(&mut trim, cage, &weave);
    m.append(&trim, glam::Mat4::IDENTITY);
    hinge_arm(m);
    latch(m);
    handle(m, skin);
}

/// Slab behind the outer skin and the raised frame that carries the card.
fn frame_parts(m: &mut MeshBuffer, cage: &Anchors, skin: &Field) {
    let paint = Surf::new(M::BodyPaint, PART);
    let black = Surf::new(M::SatinBlackPlastic, PART);
    let foot = cage.at("d2").y;
    // Outline of the slab, (z, y), from the foot at the rear round the back, the belt and the pocket.
    let rear = |y: f32| (rear_edge(cage, y) + 0.018, y);
    let top = |z: f32| (z, belt(cage, z).1 - 0.052);
    let slab = [
        (rear(foot + 0.018).0 + 0.012, foot + 0.018), (rear(0.365).0 + 0.020, 0.365), rear(0.455), rear(0.550), rear(0.655), (-0.243, 0.705), (-0.219, 0.730), top(-0.150), top(0.150), top(0.550), top(0.790),
        (0.806, 0.660), (SLAB_Z, 0.610), (SLAB_Z, 0.400), (SLAB_Z, 0.340), (FOOT_Z, cage.at("d1").y + 0.024),
    ];
    // Points close enough for the round corner at the foot.
    let foot_line = |z: f32| { let (a, b) = (slab[0], slab[slab.len() - 1]); (z, mix(b.1, a.1, (z - b.0) / (a.0 - b.0))) };
    let slab: Vec<(f32, f32)> = slab.iter().copied().chain([0.2, 0.4, 0.6, 0.8, 1.05].map(|t| foot_line(FOOT_Z - ROUND * t))).collect();
    // The skin is not straight between these corners.
    let dense = |p: &[(f32, f32)]| {
        let q = |i: usize| Vec2::from(p[i % p.len()]);
        (0..p.len()).flat_map(|i| { let n = (q(i).distance(q(i + 1)) / BLADE).ceil(); (0..n as usize).map(move |k| q(i).lerp(q(i + 1), k as f32 / n)) }).map(|q| (q.x, q.y)).collect::<Vec<_>>()
    };
    let shrink = |p: &[(f32, f32)], d: f32| {
        let q: Vec<Vec3> = p.iter().map(|&(z, y)| Vec3::new(0.0, y, z)).collect();
        let n = super::facing(q.clone(), Vec3::X);
        let sign = if n[0] == q[0] { 1.0 } else { -1.0 };
        inset(&q, d * sign).iter().map(|q| (q.z, q.y)).collect::<Vec<_>>()
    };
    let slab = dense(&slab);
    let sill = |z: f32| { let (a, b) = (Vec2::new(-0.050, foot + 0.018), Vec2::new(FOOT_Z, cage.at("d1").y + 0.024)); a.lerp(b, (z - a.x) / (b.x - a.x)).y };
    // The underside rises inwards, over the sloping step of the sill.
    let bevel = |r: Vec<Vec3>, d: f32| r.into_iter().map(|p| p + Vec3::Y * d * (1.0 - (p.y - sill(p.z) - 0.010) / 0.050).clamp(0.0, 1.0)).collect::<Vec<_>>();
    let outer = |(z, y): (f32, f32)| Vec3::new(skin.on(Vec3::new(0.0, y, z)).p.x - 0.0105, y, z);
    // Near the belt the skin leans in over the frame, so nothing may stand further out than this.
    let under = |r: Vec<Vec3>, d: f32| r.into_iter().map(|p| Vec3::new(p.x.min(outer((p.z, p.y)).x - d), p.y, p.z)).collect::<Vec<_>>();
    // The rear side runs along the painted face of the pillar.
    let clear = |r: Vec<Vec3>, d: f32| r.into_iter().map(|p| Vec3::new(p.x, p.y, p.z.max(shut_pillar::face(p.x, p.y) + d))).collect::<Vec<_>>();
    let rings: Vec<Vec<Vec3>> = vec![
        slab.iter().map(|&q| outer(q)).collect(),
        bevel(clear(under(shrink(&slab, 0.004).iter().map(|&(z, y)| inner(z, y) + Vec3::X * 0.004).collect(), 0.002), 0.012), 0.012),
        bevel(clear(under(shrink(&slab, 0.009).iter().map(|&(z, y)| inner(z, y)).collect(), 0.004), 0.017), 0.014),
    ];
    // Open towards the skin, which is hollow in places where a flat cap would show through it.
    let g = refined(&rings, true, Facets { ru: 0.014, rv: 0.003, step: 0.06 });
    // Turned round: `loft` takes the outside from the way the rings run.
    walls(m, &g.iter().map(|r| r.iter().rev().copied().collect()).collect::<Vec<_>>(), true, paint.mat, PART);
    inner_face(m, paint, &g[g.len() - 1]);

    // Black cover; the paint shows as a wide border round it.
    let cover: Vec<Vec<Vec3>> = [(0.030, 0.0004), (0.030, -0.0014), (0.0312, -0.0022)].iter().map(|&(d, x)| shrink(&slab, d).iter().map(|&(z, y)| {
        let y = y.max(sill(z) + d + 0.016);
        Vec3::new(SLAB_X + x, y, z.max(shut_pillar::face(inner(z, y).x, y) + 0.008 + d))
    }).collect()).collect();
    let mut sheet = MeshBuffer::default();
    solid(&mut sheet, black, &cover, Facets { ru: 0.010, rv: 0.0004, step: 0.06 });
    line::bend(&mut sheet, reach);
    m.append(&sheet, glam::Mat4::IDENTITY);

    // Raised frame over the sill, wrapped by the seal.
    let over = [
        (-0.072, 0.395), (-0.128, 0.466), (-0.161, 0.640), (-0.163, 0.722), (-0.156, belt(cage, -0.156).1 - 0.058), top(-0.110), top(0.150), top(0.550), (0.748, belt(cage, 0.748).1 - 0.044), (0.752, 0.664), (0.751, 0.500), (0.724, 0.423), (0.668, 0.391), (0.470, 0.390),
    ];
    let deep = |z: f32| belt(cage, z).0 - 0.028;
    let edge = dense(&over);
    // Inwards the rear side runs forward, along the slanted pad of the pillar.
    let slant = |r: Vec<(f32, f32)>| {
        const INNER: [[f32; 2]; 7] = [[0.395, -0.0120], [0.450, -0.0660], [0.530, -0.1070], [0.590, -0.1200], [0.660, -0.1250], [0.730, -0.1350], [0.790, -0.1470]];
        let at = |t: &[[f32; 2]], y: f32| { let i = t.windows(2).position(|w| y <= w[1][0]).unwrap_or(t.len() - 2); mix(t[i][1], t[i + 1][1], ((y - t[i][0]) / (t[i + 1][0] - t[i][0])).clamp(0.0, 1.0)) };
        let outer = [0, 1, 2, 3, 4].map(|i| [over[i].1, over[i].0]);
        r.into_iter().map(|(z, y)| { let (a, b) = (at(&outer, y), at(&INNER, y)); (z + (b - a).max(0.0) * (1.0 - (z - a) / 0.110).clamp(0.0, 1.0), y) }).collect::<Vec<_>>()
    };
    let rings: Vec<Vec<Vec3>> = vec![
        under(shrink(&edge, -0.004).iter().map(|&(z, y)| Vec3::new(SLAB_X + 0.014 - reach(Vec3::new(0.0, y, z)), y, z)).collect(), 0.0025),
        under(slant(edge.clone()).iter().map(|&(z, y)| Vec3::new(deep(z) + 0.012, y, z)).collect(), 0.006),
        slant(shrink(&edge, 0.006)).iter().map(|&(z, y)| Vec3::new(deep(z), y, z)).collect(),
    ];
    solid(m, black, &rings, Facets { ru: 0.012, rv: 0.004, step: 0.06 });

    // Door seal: a bulb on the slab round the raised frame, open at the belt.
    let line: Vec<Vec3> = shrink(&[over[3], over[2], over[1], over[0], over[13], over[12], over[11], over[10], over[9]], 0.0).iter().map(|&(z, y)| Vec3::new(SLAB_X - 0.0045 - reach(Vec3::new(0.0, y, z)), y, z)).collect();
    let centre = line.iter().sum::<Vec3>() / line.len() as f32;
    // Runs outside the frame where the slab is there to carry it.
    let mut out: Vec<Vec3> = line[..8].iter().map(|p| *p + ((*p - centre) * Vec3::new(0.0, 1.0, 1.0)).normalize() * 0.018).collect();
    out.insert(0, out[0] + (out[0] - out[1]).normalize() * 0.024);
    tube(m, Surf::new(M::RubberSeal, PART), &bend(&out, 0.040, 8), 0.0062, 14);

    // Drain plugs, service screws and the wiring grommet on the visible slab.
    let on_slab = |z: f32, y: f32| axis(Vec3::new(SLAB_X - 0.0022 - reach(Vec3::new(0.0, y, z)), y, z), -Vec3::X);
    for z in [-0.080, 0.120, 0.330, 0.540] {
        let y = foot + 0.084;
        lathe(m, Surf::new(M::RubberSeal, PART), on_slab(z, y), &fillet(&[(v2(0.0085, 0.0), 0.0), (v2(0.0085, 0.0014), 0.0006), (v2(0.0050, 0.0022), 0.001), (v2(0.0, 0.0008), 0.0)], 3, false), 24);
        torx_bolt(m, Surf::new(M::HardwareBlackOxide, PART), on_slab(z + 0.090, y + 0.004), 0.0046);
    }
}

/// How far the rows of the first column lie further forward: the rear edge stands just ahead of the bowed pad behind the
/// door, with room for the way back that its lower part takes while the door rises. The lower corner is round.
const TAIL: [f32; 9] = [0.000, 0.000, 0.002, 0.010, 0.023, 0.025, 0.034, 0.064, 0.106];
/// The same for the lower rows of the second column, so that they keep their distance.
const TAIL_NEXT: [f32; 9] = [0.0, 0.0, 0.0, 0.006, 0.018, 0.028, 0.040, 0.056, 0.082];
/// Columns of the trim card along the car, and heights along each from the belt down: roll (3), its
/// seam, armrest back, armrest edge (2), crease of the lower panel, foot.
const Z: [f32; 7] = [-0.150, -0.060, 0.140, 0.340, 0.500, 0.640, 0.738];
/// How far the lower rows of the last column but one lie further forward: with the front edge they make the round corner
/// that fills the one of the opening.
const CORNER: [f32; 9] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.006, 0.016, 0.028];
const DROP: [[f32; 9]; 7] = [
    [0.012, 0.004, 0.026, 0.085, 0.160, 0.220, 0.280, 0.352, 0.422],
    [0.004, -0.006, 0.024, 0.086, 0.244, 0.256, 0.290, 0.363, 0.446],
    [0.004, -0.006, 0.025, 0.083, 0.222, 0.232, 0.266, 0.341, 0.421],
    [0.004, -0.006, 0.026, 0.077, 0.172, 0.184, 0.224, 0.309, 0.399],
    [0.004, -0.006, 0.026, 0.069, 0.116, 0.126, 0.166, 0.261, 0.382],
    [0.004, -0.006, 0.025, 0.061, 0.088, 0.096, 0.137, 0.239, 0.366],
    [0.004, -0.006, 0.022, 0.048, 0.066, 0.076, 0.100, 0.167, 0.246],
];
/// Distance inboard of the glass.
const DEPTH: [[f32; 9]; 7] = [
    // The armrest melts into an even edge at the rear.
    [0.016, 0.030, 0.050, 0.053, 0.053, 0.054, 0.052, 0.045, 0.034],
    [0.016, 0.030, 0.060, 0.054, 0.036, 0.094, 0.092, 0.058, 0.036],
    [0.016, 0.030, 0.060, 0.054, 0.036, 0.098, 0.096, 0.060, 0.036],
    [0.016, 0.030, 0.060, 0.054, 0.040, 0.092, 0.090, 0.066, 0.036],
    [0.016, 0.030, 0.058, 0.052, 0.050, 0.076, 0.076, 0.062, 0.036],
    [0.016, 0.030, 0.056, 0.050, 0.052, 0.060, 0.060, 0.052, 0.036],
    [0.016, 0.028, 0.050, 0.046, 0.046, 0.047, 0.046, 0.042, 0.036],
];

/// Foot of the card at `z`, as a distance under the foot of the window.
pub fn card_foot(z: f32) -> f32 {
    let mut at = Z;
    at[5] += CORNER[8];
    let i = at.windows(2).position(|w| z <= w[1]).unwrap_or(Z.len() - 2);
    mix(DROP[i][8], DROP[i + 1][8], (z - at[i]) / (at[i + 1] - at[i]))
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Trim card as a cage: one carbon shell with a roll at the belt, a sunk middle and a ledge under it.
fn card(m: &mut MeshBuffer, cage: &Anchors) -> Columns {
    let mut net = Net::default();
    let mut columns = Columns(vec![vec![]; 7]);
    for c in 0..7 {
        for r in 0..9 {
            // The front edge of the insert leans forwards, like the pull handle over it.
            let lean = if c == 5 { CORNER[r] } else if c == 3 { [0.0, 0.0, 0.02, 0.075, -0.030, -0.045, -0.020, 0.0, 0.0][r] } else { 0.0 };
            let z = Z[c] + lean + [TAIL[r], TAIL_NEXT[r], 0.0][c.min(2)];
            let (x, y) = belt(cage, z);
            let p = Vec3::new(x - DEPTH[c][r], y - DROP[c][r], z);
            net.point(format!("p{r}{c}"), p);
            columns.0[c].push(p);
        }
    }
    for c in 0..6 {
        for r in 0..8 {
            net.ops(&format!("f card p{r}{c} p{r}{} p{}{} p{}{c}", c + 1, r + 1, c + 1, r + 1));
        }
    }
    let line = |r: usize, a: usize, b: usize| (a..=b).map(|c| format!("p{r}{c}")).collect::<Vec<_>>().join(" ");
    // Folds that reached the rear edge would put a corner into it.
    net.ops(&format!("c 4 {}", line(3, 1, 6)));
    net.ops(&format!("c 6 {}\nc 4 {}\nc 5 {}\nc 4 {}", line(4, 1, 3), line(5, 3, 6), line(6, 1, 6), line(7, 1, 6)));
    net.ops("c 3 p54 p64 p74\nk p33 p53 p00 p06 p86 p36");
    net.build(m, true, 4, |_| Style { flange: 0.012, open_bevel: 0.003, deep: M::CarbonTwillGloss, ..Style::panel(PART, M::CarbonTwillGloss) });
    columns
}

/// The card's cage, column by column from the belt to the foot.
struct Columns(Vec<Vec<Vec3>>);

impl Columns {
    /// Lays the weave along the car and down over the armrest, so the ledge does not stretch it.
    fn lay(&self, m: &mut MeshBuffer) {
        // Rear edge and round corner, with the way out of the card at each point.
        let edge = rim(&self.0[0].iter().copied().chain(self.0[1..3].iter().map(|k| k[8])).collect::<Vec<_>>());
        let edge: Vec<(Vec3, Vec2)> = (0..edge.len())
            .map(|i| {
                let d = edge[(i + 1).min(edge.len() - 1)] - edge[i.saturating_sub(1)];
                (edge[i], Vec2::new(d.y, -d.z).normalize())
            })
            .collect();
        let flat = |p: Vec3| Vec2::new(p.z, p.y);
        for v in &mut m.vertices {
            let (p, n) = (v.pos(), v.n());
            let c = self.0.windows(2).position(|w| p.z <= w[1][0].z).unwrap_or(self.0.len() - 2);
            let t = ((p.z - self.0[c][0].z) / (self.0[c + 1][0].z - self.0[c][0].z)).clamp(0.0, 1.0);
            let line: Vec<Vec2> = self.0[c].iter().zip(&self.0[c + 1]).map(|(a, b)| a.lerp(*b, t).truncate()).collect();
            let (q, mut run, mut best) = (p.truncate(), 0.0, (f32::MAX, 0.0));
            let mut fold = 0.0;
            for (i, w) in line.windows(2).enumerate() {
                let d = w[1] - w[0];
                let k = ((q - w[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
                let far = q.distance(w[0] + d * k);
                if far < best.0 {
                    best = (far, run + d.length() * k);
                    // Past the edges the weave goes on round the fold.
                    let (head, tail) = (d.length() * k, d.length() * (1.0 - k));
                    fold = if i == 0 && head < 0.005 { -far } else if i + 2 == line.len() && tail < 0.005 { far } else { 0.0 };
                }
                run += d.length();
            }
            let (rear, nose) = (self.0[0][0].z + 0.002, self.0[self.0.len() - 1][0].z - 0.002);
            let along = if fold != 0.0 { 0.0 } else if p.z < rear { -best.0 } else if p.z > nose { best.0 } else { 0.0 };
            v.uv = [p.z + along, best.1 + fold];
            let mut warp = Vec3::Z;
            let near = edge.iter().min_by(|a, b| flat(a.0).distance_squared(flat(p)).total_cmp(&flat(b.0).distance_squared(flat(p)))).unwrap();
            let deep = p.x - near.0.x;
            if p.z < self.0[0][8].z + 0.004 && deep > 0.0008 && flat(near.0).distance(flat(p)) < 0.006 {
                // Round the edge the weave runs on at a right angle to it.
                v.uv = [p.z + near.1.x * deep, best.1 - near.1.y * deep];
                warp += Vec3::X * near.1.x;
            }
            v.tangent = svj_core::vertex::oct_encode((warp - n * n.dot(warp)).normalize_or(Vec3::Y));
        }
    }
}

/// The curve on which subdivision lets an open edge end, through its first and last cage point.
fn rim(p: &[Vec3]) -> Vec<Vec3> {
    let k = p.len() - 1;
    let at = |i: i32| if i < 0 { p[0] * 2.0 - p[1] } else if i as usize > k { p[k] * 2.0 - p[k - 1] } else { p[i as usize] };
    let mut out = vec![];
    for i in 0..k as i32 {
        let [a, b, c, d] = [-1, 0, 1, 2].map(|o| at(i + o));
        out.extend((0..12).map(|j| {
            let t = j as f32 / 12.0;
            let (u, t2, t3) = (1.0 - t, t * t, t * t * t);
            (a * u * u * u + b * (3.0 * t3 - 6.0 * t2 + 4.0) + c * (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) + d * t3) / 6.0
        }));
    }
    out.push(p[k]);
    out
}

/// Closes the gap between the card's ends and foot and the frame behind it.
fn returns(m: &mut MeshBuffer, cage: &Anchors, card: &Columns) {
    let c = &card.0;
    let last = c.len() - 1;
    // Round the lower rear corner in one go; the front end is hidden by the speaker panel.
    let line: Vec<Vec3> = c[0].iter().copied().chain(c[1..].iter().map(|k| k[8])).collect();
    let mut line = rim(&line)[6..].to_vec();
    line.extend(c[last][1..8].iter().rev());
    let line = spread(&line, 160);
    let rows: Vec<Vec<Vec3>> = (0..line.len())
        .map(|i| {
            let p = line[i];
            let along = line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)];
            let inward = Vec3::X.cross(along).normalize();
            let inward = inward * inward.dot(Vec3::new(0.0, 0.62, 0.30) - p).signum();
            let q = p + inward * 0.0040;
            let deep = (q.x + 0.004).max(belt(cage, p.z).0 - 0.022);
            [0.0, 0.5, 1.0].map(|t| Vec3::new(mix(q.x + 0.0015, deep, t), q.y, q.z) + inward * 0.0010 * t).to_vec()
        })
        .collect();
    let s = Surf::new(M::SatinBlackPlastic, PART);
    let out = (line[4] - Vec3::new(0.0, 0.62, 0.30)) * Vec3::new(0.0, 1.0, 1.0);
    let turned = (rows[4][2] - rows[4][0]).cross(rows[5][0] - rows[4][0]).dot(out) < 0.0;
    let n = rows.len();
    // Outer and inner side.
    for (flip, depth) in [(turned, 0.0), (!turned, 0.0012)] {
        let at = |i: usize, j: usize| {
            let along = rows[(j + 1).min(n - 1)][0] - rows[j.saturating_sub(1)][0];
            let inward = Vec3::X.cross(along).normalize();
            rows[j][i] + inward * inward.dot(Vec3::new(0.0, 0.62, 0.30) - rows[j][i]).signum() * depth
        };
        grid(m, s, 3, n, false, |i, j| { let j = if flip { n - 1 - j } else { j }; (at(i, j), v2(i as f32 * 0.015, j as f32 * 0.010)) });
    }
}

/// Painted shut face under the shoulder, behind the handle, and what hides it from the cabin.
fn shoulder(m: &mut MeshBuffer, cage: &Anchors, skin: &Field) {
    let black = Surf::new(M::SatinBlackPlastic, PART);
    // From behind the rear end of the card, lower down from inside the raised frame, to just outside
    // the seal of the body.
    let flap: Vec<Vec<Vec3>> = [0.8360f32, 0.8000, 0.7650, 0.7350, 0.7000, 0.6400, 0.5800, 0.5400, 0.5000, 0.4700]
        .map(|y| {
            // Further up it has to pass just outside the fixed glass when the door rises.
            let end = seal_foot(y) + if y > 0.72 { Vec3::new(0.0185, 0.0, 0.0150) } else { Vec3::new(0.0170, 0.0, 0.0145) };
            let x = 0.7440 + (0.800 - y).max(0.0) * 0.12;
            // Ahead of the seal, which lies further forward below the window.
            let ahead = mix(0.0040, 0.0110, ((0.800 - y) / 0.065).clamp(0.0, 1.0));
            let front = if y > 0.72 { [(x + 0.0010, ahead - 0.1400), (x + 0.0118, ahead - 0.1470), (x + 0.0170, ahead - 0.1590)] } else { [(end.x - 0.006, end.z + 0.0450), (end.x - 0.004, end.z + 0.0300), (end.x - 0.002, end.z + 0.0150)] };
            front.map(|(x, z)| Vec3::new(x, y, z)).into_iter().chain([end]).collect()
        })
        .to_vec();
    sheet(m, black, &flap, Facets { ru: 0.003, rv: 0.010, step: BLADE }, 0.0015, -Vec3::X);
    // The same in front: from the raised frame to the carbon of the hinge pillar.
    let lip: Vec<Vec<Vec3>> = [
        (0.7440f32, 0.7480, 0.7670, -0.0066), (0.7385, 0.7480, 0.7670, -0.0060), (0.7330, 0.7480, 0.7670, -0.0055), (0.7240, 0.7490, 0.7670, -0.0042), (0.7000, 0.7500, 0.7670, -0.0035), (0.6750, 0.7500, 0.7690, -0.0034), (0.6500, 0.7510, 0.8000, 0.0040), (0.6000, 0.7510, 0.8000, 0.0040), (0.5450, 0.7500, 0.8000, 0.0040),
        (0.4840, 0.7300, 0.7980, 0.0040), (0.4500, 0.7110, 0.7920, 0.0040), (0.4240, 0.6800, 0.7680, 0.0040),
    ]
    .map(|(y, from, to, d)| {
        // At the top it ends beside the door seal, before the bar at the window (from Z 0.772 on), which it would hit when the door rises.
        let x = 0.8690 - line::lean(y) + d;
        [(0.0140, from - 0.0100), (0.0070, mix(from, to, 0.55)), (if y > 0.69 { -0.0042 } else { 0.0 }, to)].map(|(d, z)| Vec3::new(x + d, y, z)).to_vec()
    })
    .to_vec();
    sheet(m, black, &lip, Facets { ru: 0.003, rv: 0.010, step: BLADE }, 0.0015, -Vec3::X);
    // Rubber between card and glass.
    let bead: Vec<Vec3> = (0..=40).map(|i| { let z = mix(-0.156, 0.762, i as f32 / 40.0); let (x, y) = belt(cage, z); Vec3::new(x - 0.0128, y - 0.0040, z) }).collect();
    sweep(m, black.with(M::RubberSeal), &bead, &circle(Vec2::ZERO, 0.0054, 12), Vec3::Y);
    let (tip, top) = (cage.at("dr5"), cage.at("dr6"));
    // Along the skin's edge, forwards close under the skin, then down to the slab: the hollow for the
    // latch box and its ledge.
    let edge = |t: f32| tip.lerp(top, t) + Vec3::new(-0.002, -0.0125, 0.0140);
    let hem = |y: f32, x: f32, z: f32| Vec3::new(x, y, rear_edge(cage, y) + z);
    let mut rows = [
        vec![hem(0.664, 0.9090, 0.0215), Vec3::new(0.920, 0.735, -0.297), tip + Vec3::new(-0.012, -0.0115, 0.0130), edge(0.50), edge(0.96)],
        vec![hem(0.664, 0.9040, 0.0215), Vec3::new(0.914, 0.732, -0.262), Vec3::new(0.924, 0.7850, -0.254), Vec3::new(0.862, 0.8090, -0.234), Vec3::new(0.7790, 0.8275, -0.168)],
        vec![hem(0.664, 0.8960, 0.0215), Vec3::new(0.890, 0.722, -0.244), Vec3::new(0.888, 0.7340, -0.234), Vec3::new(0.862, 0.7480, -0.230), Vec3::new(0.7760, 0.7850, -0.160)],
        // Into the slab and under the raised frame, so that no edge of this sheet is seen.
        vec![hem(0.655, 0.8900, 0.0260), Vec3::new(0.889, 0.704, -0.232), Vec3::new(0.888, 0.7200, -0.216), Vec3::new(0.862, 0.7300, -0.188), Vec3::new(0.7760, 0.7660, -0.140)],
    ];
    // Beside the skin it stays behind that.
    for p in rows.iter_mut().flat_map(|r| &mut r[..3]) {
        p.x = p.x.min(skin.on(*p).p.x - 0.0040);
    }
    sheet(m, Surf::new(M::BodyPaint, PART), &rows, Facets { ru: 0.010, rv: 0.008, step: BLADE }, 0.0015, Vec3::new(-0.2, -0.6, -1.0));
}

/// Black moulding along the lower edge of the window, with the rubber lip that lies on the glass.
fn waist(m: &mut MeshBuffer, cage: &Anchors, skin: &Field) {
    // Steps along the surface from the paint (0) to the glass (1), and heights over it.
    // The lip runs out flat over the glass: a steep upper edge is thinner than a pixel and sparkles.
    const PROFILE: [(f32, f32); 7] = [(0.02, 0.0002), (0.06, 0.0020), (0.34, 0.0030), (0.58, 0.0022), (0.68, 0.0040), (0.80, 0.0035), (1.50, 0.0003)];
    let (from, to) = (cage.at("b3").z + 0.012, cage.at("dr1").z - 0.030);
    let n = ((to - from) / 0.020).ceil() as usize;
    let rows: Vec<Vec<Vec3>> = (0..=n)
        .map(|i| {
            let z = mix(from, to, i as f32 / n as f32);
            let y = belt(cage, z).1;
            let (paint, glass) = (skin.on(Vec3::new(0.0, y - 0.0016, z)), skin.on(Vec3::new(0.0, y + 0.0090, z)));
            // Runs out flat at its rear end.
            let low = ((z - from) / 0.012).clamp(0.15, 1.0);
            PROFILE.iter().map(|&(t, h)| (t, h * low)).map(|(t, h)| paint.p.lerp(glass.p, t) + paint.n.lerp(glass.n, t.min(1.0)).normalize() * h).collect()
        })
        .collect();
    sheet(m, Surf::new(M::RubberSeal, PART), &rows, Facets { ru: 0.0006, rv: 0.010, step: BLADE }, 0.0010, Vec3::new(0.7, 0.7, 0.0));
}

/// Everything screwed to or let into the card.
fn fittings(m: &mut MeshBuffer, cage: &Anchors, face: &Field) {
    let s = |mat| Surf::new(mat, PART);
    let at = |z: f32, drop: f32| Vec3::new(0.0, belt(cage, z).1 - drop, z);
    // Pull strap: a leather loop. Both ends lie flat on the card under a plate; from there the strap
    // turns on edge. It points where gravity takes it with the door up.
    let hold = face.on(at(0.195, 0.070));
    let n = hold.n;
    let down = Vec3::new(0.0, -0.50, 0.866);
    let down = (down - n * n.dot(down)).normalize();
    let side = n.cross(down);
    let half = [(0.002, 0.0013), (0.022, 0.0013), (0.045, 0.0040), (0.075, 0.0110), (0.110, 0.0185), (0.140, 0.0205), (0.160, 0.0135)];
    let mut line: Vec<Vec3> = half.iter().map(|&(l, w)| Vec3::new(l, w, 0.0)).collect();
    line.push(Vec3::new(0.168, 0.0, 0.0));
    line.extend(half.iter().rev().map(|&(l, w)| Vec3::new(l, -w, 0.0)));
    let line = spline(&line, 5);
    let twist = |l: f32| { let t = ((l - 0.022) / 0.060).clamp(0.0, 1.0); (t * t * (3.0 - 2.0 * t) * std::f32::consts::FRAC_PI_2).sin_cos() };
    let centre: Vec<Vec3> = line.iter().map(|q| { let (sin, cos) = twist(q.x); hold.p + down * q.x + (n * cos + side * sin) * q.y + n * (0.0026 + 0.0105 * sin) }).collect();
    let mut run = vec![0.0; centre.len()];
    for i in 1..centre.len() {
        run[i] = run[i - 1] + centre[i].distance(centre[i - 1]);
    }
    let ring = rect(0.0210, 0.0022, 0.0007);
    let round = ring.len();
    grid(m, s(M::LeatherAccent), round, centre.len(), true, |k, i| {
        let (sin, cos) = twist(line[i].x);
        let way = (centre[(i + 1).min(centre.len() - 1)] - centre[i.saturating_sub(1)]).normalize();
        let wide = side * cos - n * sin;
        let wide = (wide - way * way.dot(wide)).normalize();
        let q = ring[k % round];
        (centre[i] + wide * q.x + way.cross(wide) * q.y, v2(k as f32 / round as f32 * 0.044, run[i]))
    });
    let g = frame(hold.p + down * 0.010, n, down);
    extrude(m, s(M::SatinBlackPlastic), shift(g, 0.0, 0.0, -0.0010), &rect(0.0270, 0.0230, 0.005), &[], 0.0082, 0.0014);
    torx_bolt(m, s(M::HardwareBlackOxide), shift(g, 0.0, 0.0, 0.0072), 0.0042);

    // Switch pod: the card itself swells here into a flat face that rises towards the nose.
    let top = |z: f32, drop: f32| {
        let (x, y) = belt(cage, z);
        Vec3::new(x - 0.066 - (z - 0.432) / 0.094 * 0.034, y - drop, z)
    };
    let ease = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let swell: Vec<Vec<Vec3>> = (0..=26).map(|j| {
        let drop = 0.048 + 0.134 * j as f32 / 26.0;
        let (back, nose) = (0.390, 0.586 - (drop - 0.048) * 0.28);
        (0..=36).map(|i| {
            let z = back + (nose - back) * i as f32 / 36.0;
            let c = face.on(at(z, drop)).p;
            let w = ease((z - back) / 0.050) * ease((nose - z) / 0.046) * ease((drop - 0.048) / 0.026) * ease((0.182 - drop) / 0.034);
            // Off the pod the sheet stays under the card, also where the armrest's ledge steps in.
            let low = [-0.007, 0.0, 0.007].map(|o| face.on(at(z, drop + o)).p.x).into_iter().fold(f32::MIN, f32::max) + 0.0012;
            Vec3::new(low + (top(z, drop).x.min(low) - low) * w, c.y, z)
        }).collect()
    }).collect();
    grid(m, s(M::CarbonTwillGloss), swell[0].len(), swell.len(), false, |i, j| (swell[j][i], v2(swell[j][i].z, j as f32 / 26.0 * 0.134)));
    let slope = (top(0.51, 0.11) - top(0.45, 0.11)).normalize();
    let n = slope.cross(Vec3::Y).normalize();
    let n = if n.x > 0.0 { -n } else { n };
    let knob = frame(top(0.490, 0.086), n, slope);
    lathe(m, s(M::SatinBlackPlastic), shift(knob, 0.0, 0.0, -0.0010), &fillet(&[(v2(0.0135, 0.0), 0.0), (v2(0.0135, 0.0022), 0.0008), (v2(0.0102, 0.0026), 0.0004), (v2(0.0108, 0.0135), 0.0016), (v2(0.0080, 0.0135), 0.0006), (v2(0.0072, 0.0118), 0.0004), (v2(0.0, 0.0118), 0.0)], 3, false), 32);
    lathe(m, s(M::AluminumMachined), shift(knob, 0.0, 0.0, 0.0106), &fillet(&[(v2(0.0040, 0.0), 0.0), (v2(0.0040, 0.0012), 0.0004), (v2(0.0, 0.0012), 0.0)], 2, false), 20);
    let keys = frame(top(0.492, 0.118), n, slope);
    extrude(m, s(M::GlossBlack), shift(keys, 0.0, 0.0, -0.0020), &rect(0.0270, 0.0440, 0.004), &[], 0.0032, 0.0008);
    for k in [-0.0100, 0.0100] {
        extrude(m, s(M::SatinBlackPlastic), shift(keys, 0.0, k, 0.0006), &rect(0.0222, 0.0188, 0.002), &[], 0.0020, 0.0007);
    }

    speaker::build(m, cage, face);

    // Ajar lamp at the rear edge, where the card is not twisted.
    let [c, top, foot] = [0.255, 0.237, 0.273].map(|drop| face.on(at(-0.104, drop)));
    let lamp = frame(c.p, c.n, top.p - foot.p);
    extrude(m, s(M::SatinBlackPlastic), shift(lamp, 0.0, 0.0, -0.0018), &rect(0.0170, 0.0460, 0.003), &[], 0.0045, 0.0010);
    extrude(m, s(M::TailEmitterRed), shift(lamp, 0.0, 0.0, 0.0020), &rect(0.0110, 0.0400, 0.002), &[], 0.0016, 0.0005);
}

/// Centre line of the hinge arm in the shut door, from the pivot to the slab. A gooseneck: with the
/// door up it must pass under the fender's lip, with the door shut between the tub and the wheel arch.
const ARM: [Vec3; 7] = [
    DOOR_L.pivot,
    Vec3::new(0.8568, 0.6887, 0.9952),
    Vec3::new(0.8509, 0.5972, 0.9905),
    Vec3::new(0.8608, 0.5363, 0.9525),
    Vec3::new(0.9018, 0.5476, 0.8891),
    Vec3::new(0.9000, 0.5500, 0.8560),
    Vec3::new(0.9040, 0.5532, 0.8080),
];

/// Forged arm from the pivot to the front of the slab, and the ball stud that the strut pushes.
fn hinge_arm(m: &mut MeshBuffer) {
    let s = Surf::new(M::SatinBlackPlastic, PART);
    let (o, a) = (DOOR_L.pivot, DOOR_L.axis.normalize());
    let eye = axis(o - a * 0.0115, a);
    ring(m, s, eye, 0.0120, 0.0225, 0.023, 0.002, 40);
    ring(m, s.with(M::SteelPolished), eye, 0.0095, 0.0121, 0.0230, 0.0006, 32);
    let mut path = spread(&spline(&ARM, 24), 40);
    path.drain(..3);
    let across = a.cross(path[1] - path[0]);
    sweep_scaled(m, s, &path, &rect(0.0145, 0.0165, 0.0048), across, |t| Vec2::splat(1.0 + 0.45 * ((t - 0.62) / 0.38).clamp(0.0, 1.0)));
    let f = frame(ARM[6].with_z(SLAB_Z - 0.0010), Vec3::Z, Vec3::Y);
    extrude(m, s, f, &rounded(&[v2(-0.017, -0.036), v2(0.017, -0.036), v2(0.019, 0.036), v2(-0.019, 0.036)], 0.006, 4), &[], 0.0080, 0.0014);
    for y in [-0.026, 0.026] {
        hex_bolt(m, s.with(M::HardwareZinc), shift(f, 0.0, y, 0.0080), 0.0090, true);
    }
    // The stud is parallel to the hinge, so the strut's socket only turns on it.
    let steel = s.with(M::SteelPolished);
    let ball = DOOR_STRUT_L[1];
    pin(m, steel, axis(ball - a * 0.0215, a), 0.0034, 0.0190, 0.0004, 18);
    lathe(m, steel, axis(ball, a), &half_round(0.0053), 18);
}

/// Where the loop of the door enters the latch of the pillar.
const LATCH: Vec3 = Vec3::new(0.8640, 0.7680, -0.2285);
/// Direction in which the rear shut face looks, square to the shutline.
const SHUT: Vec3 = Vec3::new(0.0, -0.32, -1.0);

/// Steel loop high on the rear shut face. It ends in front of the claw in the slot.
fn latch(m: &mut MeshBuffer) {
    let s = Surf::new(M::SteelDark, PART);
    let f = frame(LATCH, SHUT, Vec3::Y);
    extrude(m, s.with(M::SteelDark), shift(f, 0.0, 0.0, -0.0045), &rounded(&[v2(-0.012, -0.024), v2(0.012, -0.024), v2(0.012, 0.024), v2(-0.012, 0.024)], 0.005, 4), &[], 0.0075, 0.0008);
    let loop_ = [v2(-0.0095, 0.0), v2(-0.0095, 0.0255), v2(0.0095, 0.0255), v2(0.0095, 0.0)].map(|p| f.transform_point3(Vec3::new(0.0, p.x, p.y)));
    tube(m, s, &bend(&loop_, 0.005, 6), 0.0034, 14);
    for y in [-0.0175, 0.0175] {
        torx_bolt(m, s.with(M::HardwareZinc), shift(f, 0.0, y, 0.0030), 0.0050);
    }
}

/// Handle pressed into the flank: a flat hexagonal frame just below the paint, and in it a closed hollow
/// with the flap to pull, all in body colour (film frames `side_skirt_t8H2iQAirOs_0106`, `side_skirt_aIxZ0H3NF-M_0112`).
fn handle(m: &mut MeshBuffer, skin: &Field) {
    // Corners (z, y) of the opening on the car. The net gives way by up to 7 mm at the lower edge, so its
    // points `h0` to `h5` are not these; the frame reaches under the paint all round and hides the rest.
    let corners = [(-0.023, 0.7245), (-0.046, 0.7455), (-0.241, 0.7645), (-0.262, 0.7465), (-0.244, 0.7195), (-0.061, 0.7015)];
    let edge = super::facing(corners.map(|(z, y)| Vec3::new(0.945, y, z)).to_vec(), Vec3::X);
    let ring = inset(&inset(&edge, -0.012).iter().map(|p| skin.on(*p).p).collect::<Vec<_>>(), 0.012);
    let n = super::area_normal(&ring).normalize();
    let s = Surf::new(M::BodyPaint, PART);
    let at = |d: f32, h: f32| inset(&ring, d).iter().map(|p| *p - n * h).collect::<Vec<_>>();
    // Inwards from the edge of the opening, and depth: the frame, a round edge, the walls of the hollow.
    let profile = fillet(&[(v2(-0.0090, 0.0070), 0.0), (v2(-0.0045, 0.0035), 0.001), (v2(0.0092, 0.0036), 0.0022), (v2(0.0116, 0.0185), 0.0)], 5, false);
    let rings: Vec<Vec<Vec3>> = profile.iter().map(|q| at(q.x, q.y)).collect();
    // Every side is its own strip, so that the corners stay crisp.
    for i in 0..ring.len() {
        let first = m.vertices.len();
        let k = (i + 1) % ring.len();
        grid(m, s, 2, rings.len(), false, |u, j| {
            let p = rings[j][if u == 0 { i } else { k }];
            (p, Vec2::new(p.z, p.y - 0.4 * profile[j].y))
        });
        weld_normals(m, first, 50.0);
    }
    prism(m, &at(0.0100, 0.0155), 0.0020, 0.0002, M::MatteBlackCavity, PART);
    prism(m, &at(0.0130, 0.0120), 0.0045, 0.0014, M::BodyPaint, PART);
}

/// Gas strut, drawn at rest between its two joints: rod below, barrel above, as on the car. `svj-sim`
/// moves the halves as a telescope; the lower one is `DoorStrutBody` there.
pub fn strut(lower: &mut MeshBuffer, upper: &mut MeshBuffer) {
    const BARREL: f32 = 0.196;
    const ROD: f32 = 0.262;
    let [a, b] = DOOR_STRUT_L;
    let d = (b - a).normalize();
    let (low, high) = (P::DoorStrutBody, P::DoorStrutRod);
    let black = Surf::new(M::GlossBlack, high);
    let t = axis(b - d * 0.024, -d);
    lathe(upper, black, t, &fillet(&[(v2(0.0, 0.0), 0.0), (v2(0.0085, 0.0), 0.0022), (v2(0.0085, BARREL), 0.0020), (v2(0.0052, BARREL + 0.0020), 0.0006), (v2(0.0044, BARREL + 0.0020), 0.0)], 4, false), 36);
    pin(lower, Surf::new(M::SteelPolished, low), axis(a + d * 0.022, d), 0.0041, ROD, 0.0006, 24);
    for (m, p, way, part, stud) in [(lower, a, d, low, Vec3::X), (upper, b, -d, high, DOOR_L.axis.normalize())] {
        let s = Surf::new(M::SatinBlackPlastic, part);
        // Socket over the ball, with its neck and the spring clip.
        let cup = [(v2(0.0, 0.0), 0.0), (v2(0.0088, 0.0), 0.002), (v2(0.0088, 0.0130), 0.0015), (v2(0.0056, 0.0130), 0.0004), (v2(0.0056, 0.0012), 0.0004), (v2(0.0, 0.0012), 0.0)];
        lathe(m, s, axis(p + stud * 0.0067, -stud), &fillet(&cup, 3, false), 32);
        lathe(m, s, axis(p + way * 0.0072, way), &fillet(&[(v2(0.0066, 0.0), 0.0), (v2(0.0066, 0.0148), 0.001), (v2(0.0050, 0.0208), 0.001), (v2(0.0, 0.0208), 0.0)], 3, false), 28);
        ring_clip(m, s.with(M::SteelPolished), p, stud);
    }
}

/// Profile of a ball round the origin of its lathe.
pub fn half_round(r: f32) -> Vec<Vec2> {
    (0..=8).map(|i| (i as f32 / 8.0 - 0.5) * std::f32::consts::PI).map(|a| v2(a.cos().max(0.0) * r, a.sin() * r)).collect()
}

fn ring_clip(m: &mut MeshBuffer, s: Surf, p: Vec3, stud: Vec3) {
    let f = axis(p - stud * 0.0012, stud);
    let path: Vec<Vec3> = (0..=20).map(|i| i as f32 / 20.0 * 5.2).map(|a| f.transform_point3(Vec3::new(a.cos(), a.sin(), 0.0) * 0.0092)).collect();
    tube(m, s, &path, 0.0007, 8);
}

/// Longest flat pieces of the big frame parts stay at `BLADE`; kept here for the opening module.
pub const STEP: f32 = BLADE;
