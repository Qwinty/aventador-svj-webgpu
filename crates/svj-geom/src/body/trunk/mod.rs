//! Luggage compartment under the front lid: carpeted tub, black surround, rubber seal, latch, the inside of
//! the lid, and the hinges and the gas strut that carry it. Measured in photographs of six cars; the cameras
//! of three were fitted to the body. The seal line is good to about 8 mm.
mod hinge;
mod lid;
mod sheet;
mod surround;

use super::trace::Trace;
use crate::hardware::{bevel_box, frame, grid, offset, pin, rounded, sphere, Surf};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::TAU;
use svj_core::{MaterialId as M, PartId as P};

const STATIC: Surf = Surf::new(M::SatinBlackPlastic, P::ShellStatic);
const LID: Surf = Surf::new(M::HardwareBlackOxide, P::FrontHood);

const fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}
const fn p(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Number of points on the left half of every line round the compartment, from the middle of the rear edge
/// to the middle of the front one. Points of the same number belong together.
const N: usize = 23;
/// Middle of the seal: (x, z).
const SEAL: [Vec2; N] = [
    v2(0.000, 1.695), v2(0.136, 1.690), v2(0.181, 1.680), v2(0.222, 1.666), v2(0.290, 1.663), v2(0.363, 1.665), v2(0.406, 1.681), v2(0.437, 1.710),
    v2(0.471, 1.757), v2(0.500, 1.799), v2(0.517, 1.839), v2(0.524, 1.883), v2(0.521, 1.930), v2(0.512, 1.976), v2(0.497, 2.021), v2(0.471, 2.057),
    v2(0.430, 2.093), v2(0.384, 2.116), v2(0.334, 2.124), v2(0.267, 2.125), v2(0.179, 2.125), v2(0.045, 2.123), v2(0.000, 2.121),
];
/// It lies this far under the outside of the lid.
const SEAL_DEPTH: f32 = 0.0350;
const BULB: f32 = 0.0072;
/// Upper edge of the carpeted box: (x, y, z).
const BOX: [Vec3; N] = [
    p(0.000, 0.655, 1.775), p(0.125, 0.656, 1.775), p(0.185, 0.659, 1.775), p(0.235, 0.663, 1.775), p(0.285, 0.668, 1.775), p(0.318, 0.671, 1.777),
    p(0.331, 0.671, 1.786), p(0.345, 0.664, 1.802), p(0.380, 0.637, 1.842), p(0.412, 0.612, 1.878), p(0.436, 0.588, 1.908), p(0.452, 0.566, 1.935),
    p(0.460, 0.549, 1.962), p(0.460, 0.534, 1.990), p(0.450, 0.520, 2.018), p(0.430, 0.508, 2.040), p(0.400, 0.497, 2.057), p(0.365, 0.492, 2.068),
    p(0.325, 0.492, 2.073), p(0.262, 0.495, 2.075), p(0.178, 0.500, 2.075), p(0.045, 0.505, 2.075), p(0.000, 0.505, 2.075),
];
/// Its deep middle: (x, z). Beside it the box stands on the rails of the chassis.
const DEEP: [Vec2; N] = [
    v2(0.000, 1.780), v2(0.120, 1.780), v2(0.175, 1.780), v2(0.220, 1.780), v2(0.265, 1.780), v2(0.288, 1.783), v2(0.299, 1.792), v2(0.302, 1.812),
    v2(0.302, 1.845), v2(0.302, 1.875), v2(0.302, 1.905), v2(0.302, 1.932), v2(0.302, 1.956), v2(0.302, 1.980), v2(0.302, 2.002), v2(0.300, 2.018),
    v2(0.292, 2.028), v2(0.278, 2.033), v2(0.258, 2.034), v2(0.217, 2.034), v2(0.155, 2.034), v2(0.045, 2.034), v2(0.000, 2.034),
];
/// Corners of the lid, with points between them: (x, z). The true edge is read from the finished lid.
const EDGE: [Vec2; N] = [
    v2(0.000, 1.590), v2(0.136, 1.580), v2(0.205, 1.574), v2(0.280, 1.568), v2(0.365, 1.540), v2(0.450, 1.511), v2(0.534, 1.483), v2(0.571, 1.534),
    v2(0.607, 1.584), v2(0.792, 1.456), v2(0.763, 1.600), v2(0.731, 1.700), v2(0.699, 1.800), v2(0.6575, 1.915), v2(0.616, 2.026), v2(0.586, 2.059),
    v2(0.558, 2.089), v2(0.546, 2.149), v2(0.474, 2.170), v2(0.402, 2.191), v2(0.250, 2.238), v2(0.081, 2.274), v2(0.000, 2.266),
];
const SHELF: f32 = 0.4300;
const FLOOR: f32 = 0.2620;

pub fn build(m: &mut MeshBuffer) {
    let body = Trace::new(m);
    let top = |q: Vec2| body.along(p(q.x, 1.3, q.y), -Vec3::Y).y;
    let line = SealLine::new(&top);
    let edge = LidEdge::new(m);
    surround::build(m, &line, &edge, &top);
    seal(m, &line);
    tub(m, &line);
    lamp(m);
    let panel = lid::build(m, &edge, &top);
    let mut left = MeshBuffer::default();
    hinge::build(&mut left, &|q| panel.at(q).y);
    m.append(&left, Mat4::IDENTITY);
    m.append(&left, mirror());
    hinge::strut(m, &|q| panel.at(q).y);
    panel.write(m);
}

fn mirror() -> Mat4 {
    Mat4::from_scale(p(-1.0, 1.0, 1.0))
}

/// Curve through the points of a half, level with its mirror image in the middle of the car.
fn half(q: &[Vec3], per: usize) -> Vec<Vec3> {
    let n = q.len();
    let flip = |v: Vec3| v.with_x(-v.x);
    let at = |i: isize| if i < 0 { flip(q[1]) } else if i as usize >= n { flip(q[n - 2]) } else { q[i as usize] };
    let slope = |i: isize| {
        let (a, b, c) = (at(i - 1), at(i), at(i + 1));
        let (l, r) = (b.distance(a), c.distance(b));
        ((b - a) * (r / l) + (c - b) * (l / r)) / (l + r)
    };
    let mut out = vec![];
    for i in 0..n as isize - 1 {
        let (a, b) = (at(i), at(i + 1));
        let d = b.distance(a);
        let (ma, mb) = (slope(i) * d, slope(i + 1) * d);
        out.extend((0..per).map(|k| {
            let t = k as f32 / per as f32;
            let (t2, t3) = (t * t, t * t * t);
            a * (2.0 * t3 - 3.0 * t2 + 1.0) + ma * (t3 - 2.0 * t2 + t) + b * (3.0 * t2 - 2.0 * t3) + mb * (t3 - t2)
        }));
    }
    out.push(q[n - 1]);
    out
}

/// The same with straight pieces between the points.
fn straight(q: &[Vec3], per: usize) -> Vec<Vec3> {
    let mut out: Vec<Vec3> = q.windows(2).flat_map(|w| (0..per).map(|k| w[0].lerp(w[1], k as f32 / per as f32))).collect();
    out.push(q[q.len() - 1]);
    out
}

/// Closed line from its left half.
fn whole(mut h: Vec<Vec3>) -> Vec<Vec3> {
    let right: Vec<Vec3> = h[1..h.len() - 1].iter().rev().map(|q| q.with_x(-q.x)).collect();
    h.extend(right);
    h
}

fn flat(q: &[Vec2]) -> Vec<Vec3> {
    q.iter().map(|q| p(q.x, 0.0, q.y)).collect()
}

/// Steps between two points of a line, for the seal and for everything else.
const FINE: usize = 12;
const COARSE: usize = 6;

/// Left half of the seal's middle line, with the direction into the compartment at every point.
struct SealLine {
    p: Vec<Vec3>,
    inward: Vec<Vec3>,
}

impl SealLine {
    fn new(top: &dyn Fn(Vec2) -> f32) -> SealLine {
        let line: Vec<Vec3> = half(&flat(&SEAL), FINE).iter().map(|q| q.with_y(top(v2(q.x.max(1e-4), q.z)) - SEAL_DEPTH)).collect();
        let n = line.len();
        let flip = |v: Vec3| v.with_x(-v.x);
        let inward = (0..n)
            .map(|i| {
                let a = if i == 0 { flip(line[1]) } else { line[i - 1] };
                let b = if i == n - 1 { flip(line[n - 2]) } else { line[i + 1] };
                (b - a).normalize().cross(Vec3::Y).normalize()
            })
            .collect();
        SealLine { p: line, inward }
    }
    /// Every so many points, so that `per` steps are left between two points of the table.
    fn thin(&self, per: usize) -> (Vec<Vec3>, Vec<Vec3>) {
        let pick = |v: &[Vec3]| v.iter().step_by(FINE / per).copied().collect();
        (pick(&self.p), pick(&self.inward))
    }
}

/// Steps between two points of the edge.
const EDGE_STEPS: usize = 6;

/// Left half of the lid's edge, seen from above, with the way straight out of the lid at every point. It is
/// longer at a corner, so that a line moved along it keeps its distance from both sides.
struct LidEdge {
    p: Vec<Vec3>,
    out: Vec<Vec3>,
}

impl LidEdge {
    fn new(m: &MeshBuffer) -> LidEdge {
        let part = |i: u32| m.vertices[i as usize].part();
        let own = m.indices.chunks_exact(3).filter(|t| part(t[0]) == P::FrontHood).flatten().copied().collect();
        let lid = Trace::new(&MeshBuffer { vertices: m.vertices.clone(), indices: own });
        let full: Vec<Vec2> = whole(flat(&EDGE)).iter().map(|q| v2(q.x, q.z)).collect();
        let far: Vec<Vec2> = offset(&full, 0.001);
        let way: Vec<Vec3> = (0..N).map(|i| p((far[i].x - full[i].x) * 1e3, 0.0, (far[i].y - full[i].y) * 1e3)).collect();
        let (rough, out) = (straight(&flat(&EDGE), EDGE_STEPS), straight(&way, EDGE_STEPS));
        let inside = |q: Vec3| lid.meets(p(q.x.max(1e-4), 1.3, q.z), -Vec3::Y);
        let p = rough.iter().zip(&out).map(|(q, out)| {
            let (mut a, mut b) = (-0.014, 0.022);
            assert!(inside(*q + *out * a) && !inside(*q + *out * b), "the lid's edge is not near {q}: correct EDGE");
            for _ in 0..9 {
                let c = (a + b) * 0.5;
                if inside(*q + *out * c) { a = c } else { b = c }
            }
            *q + *out * a
        });
        LidEdge { p: p.collect(), out }
    }
    /// The edge moved outwards.
    fn moved(&self, d: f32) -> Vec<Vec3> {
        let mut q: Vec<Vec3> = self.p.iter().zip(&self.out).map(|(q, out)| *q + *out * d).collect();
        // Both ends stay in the middle of the car.
        let n = q.len();
        (q[0].x, q[n - 1].x) = (0.0, 0.0);
        q
    }
}

/// Skin over closed rings of equal length, ordered so that the outside is on the right-hand side.
fn skin(m: &mut MeshBuffer, s: Surf, rings: &[Vec<Vec3>]) {
    let n = rings[0].len();
    let mut around = vec![0.0; n + 1];
    for i in 0..n {
        around[i + 1] = around[i] + rings[0][i].distance(rings[0][(i + 1) % n]);
    }
    let mut across = vec![0.0; rings.len()];
    for j in 1..rings.len() {
        across[j] = across[j - 1] + rings[j - 1][n / 4].distance(rings[j][n / 4]);
    }
    grid(m, s, n, rings.len(), true, |i, j| (rings[j][i % n], v2(around[i], across[j])));
}

/// Rubber bulb that the lid rests on.
fn seal(m: &mut MeshBuffer, line: &SealLine) {
    const ROUND: usize = 14;
    let rows: Vec<Vec<Vec3>> = (0..=ROUND)
        .map(|j| {
            let a = Vec2::from_angle(TAU * (j % ROUND) as f32 / ROUND as f32);
            whole((0..line.p.len()).map(|i| line.p[i] + line.inward[i] * (a.x * BULB) + Vec3::Y * (a.y * BULB)).collect())
        })
        .collect();
    skin(m, STATIC.with(M::RubberSeal), &rows);
}

/// Carpeted box: a soft edge under the seal, a ledge that falls to the box, shelves over the chassis rails,
/// and the deep middle.
fn tub(m: &mut MeshBuffer, line: &SealLine) {
    let (seal, inward) = line.thin(COARSE);
    let top = half(&BOX, COARSE);
    let deep = half(&flat(&DEEP), COARSE);
    let ring = |f: &dyn Fn(usize) -> Vec3| whole((0..seal.len()).map(f).collect());
    // From the top down.
    let lip = |i: usize, d: f32, y: f32| seal[i] + inward[i] * d + Vec3::Y * y;
    let ledge = |i: usize, t: f32| {
        let (a, b) = (lip(i, 0.0130, -0.0150), top[i]);
        // Hollow: steep at the seal, flat towards the box.
        a.lerp(b, t).with_y(a.y + (b.y - a.y) * (1.0 - (1.0 - t).powi(2)))
    };
    let centre = p(0.0, 0.0, 1.905);
    let shrink = |q: Vec3, d: f32| q + ((centre - q).with_y(0.0).normalize_or_zero()) * d;
    let mut rows = vec![ring(&|i| lip(i, -0.0020, -0.0100)), ring(&|i| lip(i, 0.0060, -0.0085)), ring(&|i| lip(i, 0.0110, -0.0105))];
    rows.extend([0.0, 0.12, 0.26, 0.42, 0.60, 0.78, 0.92].map(|t| ring(&|i| ledge(i, t))));
    let shelf_edge = |i: usize| shrink(top[i], 0.0040);
    rows.extend([
        ring(&|i| top[i] - Vec3::Y * 0.0030),
        ring(&|i| shrink(top[i], 0.0025) - Vec3::Y * 0.0100),
        ring(&|i| shelf_edge(i).with_y(SHELF + 0.0100)),
        ring(&|i| shrink(shelf_edge(i), 0.0030).with_y(SHELF + 0.0030)),
        ring(&|i| shelf_edge(i).with_y(SHELF).lerp(deep[i].with_y(SHELF), 0.15)),
        ring(&|i| shelf_edge(i).with_y(SHELF).lerp(deep[i].with_y(SHELF), 0.85)),
        ring(&|i| deep[i].with_y(SHELF - 0.0040)),
        ring(&|i| shrink(deep[i], 0.0020).with_y(SHELF - 0.0120)),
        ring(&|i| shrink(deep[i], 0.0030).with_y(FLOOR + 0.0120)),
        ring(&|i| shrink(deep[i], 0.0060).with_y(FLOOR + 0.0030)),
        ring(&|i| shrink(deep[i], 0.0150).with_y(FLOOR)),
    ]);
    let floor = rows[rows.len() - 1].clone();
    rows.reverse();
    let carpet = STATIC.with(M::CarpetBlack);
    skin(m, carpet, &rows);
    let floor: Vec<Vec3> = floor.into_iter().rev().collect();
    super::solid::polygon(m, &floor, carpet.mat, carpet.part);
}

/// Black plate on the right wall of the tub: 12 V socket above, lamp with its hood below.
fn lamp(m: &mut MeshBuffer) {
    let (a, b) = (BOX[8], BOX[9]);
    let wall = |t: f32, y: f32| {
        let q = a.lerp(b, t);
        p(-q.x + 0.0030, y, q.z)
    };
    let along = (wall(1.0, 0.0) - wall(0.0, 0.0)).normalize();
    let n = Vec3::Y.cross(along).normalize();
    let n = if n.x < 0.0 { -n } else { n };
    // Local x along the wall, y up, z into the tub.
    let at = frame(wall(0.35, 0.5650), n, Vec3::Y);
    let plate = [v2(-0.034, -0.042), v2(0.034, -0.042), v2(0.034, 0.026), v2(0.014, 0.046), v2(-0.014, 0.046), v2(-0.034, 0.026)];
    let put = |x: f32, y: f32, z: f32| at * Mat4::from_translation(p(x, y, z));
    crate::hardware::extrude(m, STATIC, put(0.0, 0.0, -0.0010), &rounded(&plate, 0.0060, 4), &[], 0.0050, 0.0015);
    // Socket with its flap.
    crate::hardware::ring(m, STATIC, put(0.0, 0.0240, 0.0038), 0.0105, 0.0135, 0.0030, 0.0008, 32);
    pin(m, STATIC.with(M::InteriorPlastic), put(0.0, 0.0240, 0.0038), 0.0104, 0.0042, 0.0010, 32);
    bevel_box(m, STATIC.with(M::InteriorPlastic), put(0.0, 0.0360, 0.0056), p(0.0090, 0.0050, 0.0042), 0.0008);
    // Lamp: reflector, clear cover, hood under it.
    let lens = rounded(&[v2(-0.026, -0.0150), v2(0.026, -0.0150), v2(0.026, 0.0010), v2(-0.026, 0.0010)], 0.0030, 4);
    crate::hardware::extrude(m, STATIC.with(M::SatinGreyPlastic), put(0.0, 0.0, 0.0030), &lens, &[], 0.0025, 0.0006);
    crate::hardware::extrude(m, Surf::new(M::LampLensClear, P::ShellStatic), put(0.0, 0.0, 0.0056), &offset(&lens, -0.0008), &[], 0.0036, 0.0012);
    let hood = [v2(-0.030, -0.034), v2(0.030, -0.034), v2(0.028, -0.0165), v2(-0.028, -0.0165)];
    crate::hardware::extrude(m, STATIC, put(0.0, 0.0, 0.0030), &rounded(&hood, 0.0030, 3), &[], 0.0110, 0.0025);
    // Two carpet studs on the side walls.
    for x in [-1.0, 1.0] {
        let q = p(BOX[11].x * x - 0.0036 * x, 0.500, BOX[11].z - 0.0010);
        sphere(m, STATIC, Mat4::from_translation(q) * Mat4::from_scale(p(0.4, 1.0, 1.0)), 0.0070, 16);
    }
}
