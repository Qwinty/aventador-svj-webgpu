//! Everything mounted in the nose: splitter, side fins, blade, intake, slots, side markers, badge.
use super::solid::*;
use super::trace::Trace;
use crate::hardware::{extrude_warped, grid, spline, Surf};
use crate::wheels::{crest_fine, shield_outline, SHIELD_H};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::PI;
use svj_core::{MaterialId as M, PartId as P};

const fn p(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Gloss tray under the whole nose. Its front edge lies inside the lip (`LIP`), which stands proud of it across the middle.
const SPLITTER: &str = "
v b0 0 0.143 2.527
v b1 0.4008 0.157 2.4606
v b2 0.4734 0.14 2.4324
v b3 0.5541 0.13 2.3901
v b4 0.6685 0.128 2.3191
v b5 0.7711 0.128 2.2303
v b6 0.839 0.129 2.1323
v b7 0.9031 0.133 1.9823
v b8 0.9560 0.136 1.7900
v b9 0.9660 0.137 1.7220
v d0 0 0.145 2.49
v d1 0.3981 0.158 2.4244
v d2 0.4589 0.139 2.398
v d3 0.5367 0.13 2.3591
v d4 0.6444 0.129 2.2906
v d5 0.7406 0.129 2.2075
v d6 0.8043 0.13 2.1142
v d7 0.8648 0.134 1.9712
v d8 0.9200 0.136 1.7860
v d9 0.9400 0.137 1.7220
v m0 0 0.163 2.387
v m1 0.37 0.164 2.345
v m2 0.43 0.142 2.32
v m3 0.49 0.128 2.29
v m4 0.58 0.126 2.21
v m5 0.66 0.126 2.12
v m6 0.71 0.126 2.03
v m7 0.78 0.128 1.93
v m8 0.86 0.13 1.768
v e0 0 0.172 2.172
v e1 0.36 0.171 2.145
v e2 0.44 0.138 2.12
v e3 0.46 0.127 2.08
v e4 0.52 0.124 2.045
v e5 0.58 0.123 2
v e6 0.64 0.123 1.94
v e7 0.68 0.123 1.87
v e8 0.74 0.123 1.754
f s b0 b1 d1 d0
f s b1 b2 d2 d1
f s b2 b3 d3 d2
f s b3 b4 d4 d3
f s b4 b5 d5 d4
f s b5 b6 d6 d5
f s b6 b7 d7 d6
f s b7 b8 d8 d7
f s b8 b9 d9 d8
f s d0 d1 m1 m0
f s d1 d2 m2 m1
f s d2 d3 m3 m2
f s d3 d4 m4 m3
f s d4 d5 m5 m4
f s d5 d6 m6 m5
f s d6 d7 m7 m6
f s d7 d8 m8 m7
f s d8 d9 m8
f s m0 m1 e1 e0
f s m1 m2 e2 e1
f s m2 m3 e3 e2
f s m3 m4 e4 e3
f s m4 m5 e5 e4
f s m5 m6 e6 e5
f s m6 m7 e7 e6
f s m7 m8 e8 e7
# the net is the underside, the top lies 12 mm over it: a crease along d or at b2 would make one of the two cut through itself
c 10 b1 d1
k b1 b2 d1 d2 b9 d9 m8 e8
";

/// Lower front edge of the splitter's lip, straight between corners, as solved from two frames. From the middle of the
/// side fin on it climbs into a small upright winglet (three photographs).
const LIP: [Vec3; 11] = [
    p(0.000, 0.141, 2.543),
    p(0.405, 0.155, 2.476),
    p(0.480, 0.134, 2.447),
    p(0.562, 0.124, 2.404),
    p(0.678, 0.122, 2.332),
    p(0.783, 0.122, 2.241),
    p(0.853, 0.123, 2.140),
    p(0.918, 0.127, 1.988),
    p(0.956, 0.130, 1.870),
    p(0.967, 0.136, 1.828),
    p(0.983, 0.183, 1.714),
];

/// Lip along the splitter's front edge: a face crowned like a quarter of an ellipse, then a tight roll down into the tray.
/// Two photographs taken square to it, from two heights, give 30 mm depth and 20 mm height at the centre. The bumper hangs
/// over it, so only the part of the face that leans back by about 20° mirrors a lamp: a flatter crown stays black.
fn lip(m: &mut MeshBuffer) {
    const FINE: usize = 14;
    let flip = Vec3::new(-1.0, 1.0, 1.0);
    let half = spline(&[LIP[1] * flip, LIP[0], LIP[1]], FINE)[FINE..].to_vec();
    let outer = spline(&LIP[2..], 6);
    // The corners at both ends of the short slope are rounded.
    let soft = |a: Vec3, b: Vec3, c: Vec3| {
        let (p0, p1) = (b + (a - b).normalize() * 0.018, b + (c - b).normalize() * 0.018);
        (0..=6).map(move |i| i as f32 / 6.0).map(move |t| p0.lerp(b, t).lerp(b.lerp(p1, t), t))
    };
    let mut line: Vec<Vec3> = half[..FINE].to_vec();
    line.extend(soft(half[FINE - 1], LIP[1], LIP[2]));
    line.extend(soft(LIP[1], LIP[2], outer[1]));
    line.extend(&outer[1..]);
    let turn = |i: i32, n: i32| (i as f32 / n as f32 * PI / 2.0).sin_cos();
    let mut section: Vec<(f32, f32)> = (0..=3).map(|i| turn(i, 3)).map(|(s, c)| (0.0015 + 0.005 * s, 0.002 - 0.002 * c)).collect();
    section.extend((1..=14).map(|i| turn(i, 14)).map(|(s, c)| (0.0300 * c - 0.0235, 0.002 + 0.020 * s)));
    // The top runs back flat to the paint above it: a shelf, not a tube.
    section.extend([(-0.0330, 0.0222), (-0.0450, 0.0222)]);
    section.extend((1..=5).map(|i| turn(i, 5)).map(|(s, c)| (-0.0570 - 0.003 * s, 0.019 + 0.003 * c)));
    section.extend([(-0.0600, 0.003), (-0.0575, 0.0)]);
    let ring = |i: usize| -> Vec<Vec3> {
        let t = line[(i + 1).min(line.len() - 1)] - if i > 0 { line[i - 1] } else { line[1] * flip };
        let out = p(-t.z, 0.0, t.x).normalize();
        let thin = 1.0 - 0.6 * ((1.828 - line[i].z) / 0.114).clamp(0.0, 1.0);
        section.iter().rev().map(|&(f, y)| line[i] + out * f + Vec3::Y * (y * thin)).collect()
    };
    let rings: Vec<Vec<Vec3>> = (0..line.len()).map(ring).collect();
    loft(m, &rings, true, M::GlossBlack, P::ShellStatic);
    polygon(m, &rings[rings.len() - 1], M::GlossBlack, P::ShellStatic);
}

/// Carbon blade across the intake with a W-shaped front edge. Beside the duct it is only 45 mm deep, and it runs out to a
/// point in the tip of the mouth.
const BLADE: &str = "
v a0 0 0.248 2.451
v a1 0.279 0.258 2.389
v a2 0.388 0.245 2.418
v a3 0.529 0.244 2.345
v a4 0.65 0.255 2.262
v a5 0.76 0.265 2.172
v a6 0.812 0.272 2.090
v b0 0 0.262 2.385
v b1 0.275 0.27 2.335
v b2 0.385 0.263 2.350
v b3 0.513 0.265 2.326
v b4 0.638 0.271 2.249
v b5 0.746 0.277 2.146
v b6 0.803 0.279 2.080
v c0 0 0.27 2.3
v c1 0.27 0.276 2.27
v c2 0.38 0.275 2.27
v c3 0.497 0.280 2.305
v c4 0.625 0.281 2.235
v c5 0.731 0.284 2.120
v c6 0.795 0.284 2.070
v tip 0.838 0.279 2.034
f s a0 a1 b1 b0
f s a1 a2 b2 b1
f s a2 a3 b3 b2
f s a3 a4 b4 b3
f s a4 a5 b5 b4
f s a5 a6 b6 b5
f s b0 b1 c1 c0
f s b1 b2 c2 c1
f s b2 b3 c3 c2
f s b3 b4 c4 c3
f s b4 b5 c5 c4
f s b5 b6 c6 c5
f s a6 tip b6
f s b6 tip c6
c 10 a1 b1 c1
c 10 a2 b2 c2
c 10 a5 b5 c5
k a1 a2 a5 c5 tip
";

/// Painted fin standing off the bumper corner; air passes behind it into the arch. Its rear edge has a notch 70 mm deep,
/// and a crease runs forward from there. Solved from four photographs that agree to 8 mm.
const FIN: &str = "
v t0 1.001 0.409 1.738
v t1 0.960 0.386 1.862
v e1 0.937 0.341 1.914
v e2 0.892 0.251 2.016
v e3 0.861 0.201 2.067
v n1 0.989 0.329 1.779
v n0 0.976 0.252 1.820
v m1 0.944 0.251 1.906
v lo 0.975 0.181 1.754
v u1 0.957 0.156 1.850
v u2 0.907 0.150 1.970
v ft 0.827 0.152 2.098
f s t0 t1 e1 n1
f s n1 e1 m1 n0
f s e1 e2 m1
f s n0 m1 u1 lo
f s m1 e2 u2 u1
f s e2 e3 u2
f s e3 ft u2
t 40 m1
c 14 n0 m1
k t0 t1 n0 lo ft
";

pub fn build(m: &mut MeshBuffer) {
    let body = Trace::new(m);
    let lens = super::lamp::lens(m);
    apart(m);
    lamps(m, &body, &lens);
    on_shell(m, &body);
}

/// The same in two steps, lamps first, for `body::sketch`.
pub fn lamps_alone(m: &mut MeshBuffer) {
    let body = Trace::new(m);
    let lens = super::lamp::lens(m);
    lamps(m, &body, &lens);
}
pub fn without_lamps(m: &mut MeshBuffer) {
    let body = Trace::new(m);
    apart(m);
    on_shell(m, &body);
}

fn lamps(m: &mut MeshBuffer, body: &Trace, lens: &[Vec3]) {
    both(m, P::LampStatic, |m| super::lamp::build(m, body, lens));
    both(m, P::LampStatic, |m| marker(m, body));
}

fn on_shell(m: &mut MeshBuffer, body: &Trace) {
    pair(m, (P::AlaFrontL, P::AlaFrontR), flap);
    badge(m, body);
}

/// What asks nothing of the shell: splitter, blade, fins, intakes and slots.
fn apart(m: &mut MeshBuffer) {
    let mut tray = MeshBuffer::default();
    plate(&mut tray, SPLITTER, true, 0.012, 0.0030, M::GlossBlack, P::ShellStatic);
    let on_tray = Trace::new(&tray);
    m.append(&tray, Mat4::IDENTITY);
    let mut edge = MeshBuffer::default();
    both(&mut edge, P::ShellStatic, lip);
    ala(m, &Trace::new(&edge));
    m.append(&edge, Mat4::IDENTITY);
    // The photographs show a broad round front edge.
    plate(m, BLADE, true, 0.007, 0.0045, M::CarbonTwillGloss, P::ShellStatic);
    plate(m, FIN, true, 0.010, 0.0065, M::BodyPaint, P::ShellStatic);
    pillar(m);
    both(m, P::ShellStatic, stays);
    both(m, P::ShellStatic, |m| super::mouth::build(m, &on_tray));
    both(m, P::ShellStatic, slot);
    both(m, P::ShellStatic, vent);
}

/// `ALA` under a band in the Italian colours, on the lip right below the upright: drawn from a photograph taken square
/// to it, place and length (against the foot of the upright) from four more. It reads from the front.
fn ala(m: &mut MeshBuffer, lip: &Trace) {
    const UNIT: f32 = 0.078 / 300.0;
    const BAND: [(f32, f32); 11] = [(-26.0, 0.0), (-20.0, 16.0), (-8.0, 32.0), (12.0, 45.0), (40.0, 54.0), (80.0, 59.0), (130.0, 60.0), (185.0, 59.0), (222.0, 61.0), (248.0, 67.0), (264.0, 78.0)];
    const LETTERS: [&[(f32, f32)]; 8] = [
        &[(0.0, 0.0), (11.0, 0.0), (47.0, 38.0), (47.0, 44.0), (40.0, 44.0)],
        &[(47.0, 44.0), (47.0, 38.0), (59.0, 0.0), (70.0, 0.0), (57.0, 44.0)],
        &[(20.0, 9.5), (56.0, 9.5), (53.6, 17.5), (27.6, 17.5)],
        &[(82.0, 0.0), (92.5, 8.0), (113.0, 44.0), (102.0, 44.0), (80.0, 6.0)],
        &[(82.0, 0.0), (140.0, 0.0), (144.5, 8.0), (92.5, 8.0)],
        &[(154.0, 0.0), (165.0, 0.0), (201.0, 38.0), (201.0, 44.0), (194.0, 44.0)],
        &[(201.0, 44.0), (201.0, 38.0), (213.0, 0.0), (224.0, 0.0), (211.0, 44.0)],
        &[(174.0, 9.5), (210.0, 9.5), (207.6, 17.5), (181.6, 17.5)],
    ];
    let (low, high) = (p(0.0, 0.1450, 2.5490), p(0.0, 0.1625, 2.5270));
    let up = (high - low).normalize();
    let n = Vec3::X.cross(up);
    let o = low.lerp(high, 0.56);
    let on = |q: Vec3| {
        let at = o + Vec3::X * ((q.x - 119.0) * UNIT) + up * ((q.y - 38.0) * UNIT);
        lip.along(at + n * 0.02, -n) + n * q.z
    };
    let mut inlay = |mat: M, outline: &[Vec2], base: f32, thick: f32| {
        let k = outline.len();
        let fine: Vec<Vec2> = (0..k).flat_map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % k]);
            let n = (a.distance(b) / 20.0).ceil().max(1.0) as usize;
            (0..n).map(move |j| a.lerp(b, j as f32 / n as f32))
        }).collect();
        // Outline in units of the drawing, thickness and bevel in metres.
        extrude_warped(m, Surf::new(mat, P::ShellStatic), &fine.iter().map(|q| *q * UNIT).collect::<Vec<_>>(), &[], thick, 0.0001, 1, |q| on(p(q.x / UNIT, q.y / UNIT, q.z + base)));
    };
    // A smooth curve through the points, `FINE` steps between two of them.
    const FINE: usize = 4;
    let knot = |i: isize| Vec2::from(BAND[i.clamp(0, BAND.len() as isize - 1) as usize]);
    let line: Vec<Vec2> = (0..=(BAND.len() - 1) * FINE).map(|i| {
        let (k, t) = ((i / FINE) as isize, (i % FINE) as f32 / FINE as f32);
        let [a, b, c, d] = [knot(k - 1), knot(k), knot(k + 1), knot(k + 2)];
        b + ((c - a) + ((a * 2.0 - b * 5.0 + c * 4.0 - d) + (b * 3.0 - a - c * 3.0 + d) * t) * t) * (t * 0.5)
    }).collect();
    let side = |i: usize, w: f32| {
        let d = (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).normalize();
        line[i] + d.perp() * w
    };
    let strip = |from: usize, to: usize, w: f32| (from * FINE..=to * FINE).map(|i| side(i, -w)).chain((from * FINE..=to * FINE).rev().map(|i| side(i, w))).collect::<Vec<Vec2>>();
    inlay(M::CaliperLogo, &strip(0, 10, 9.5), -0.0002, 0.0006);
    inlay(M::BadgeGreenEnamel, &strip(0, 5, 5.0), 0.0002, 0.0004);
    inlay(M::StartCoverRed, &strip(7, 10, 5.0), 0.0002, 0.0004);
    for q in LETTERS {
        inlay(M::CaliperLogo, &q.iter().map(|q| Vec2::from(*q)).collect::<Vec<_>>(), -0.0002, 0.0006);
    }
}

/// Central upright between the splitter and the blade. Its face leans back by about 20° (two photographs), least at the
/// top; evenly leaning it mirrors one lamp as a white rectangle. It swings out into the lip at its foot, and ends 40 mm under the blade; from there a ridge runs back under it.
fn pillar(m: &mut MeshBuffer) {
    /// Height, front, half width.
    const LINE: [[f32; 3]; 11] = [
        [0.1530, 2.5370, 0.0560], [0.1630, 2.5265, 0.0375], [0.1690, 2.5213, 0.0310], [0.1750, 2.5185, 0.0272], [0.1830, 2.5153, 0.0248], [0.1930, 2.5120, 0.0228],
        [0.2030, 2.5093, 0.0209], [0.2130, 2.5070, 0.0192], [0.2185, 2.4990, 0.0180], [0.2330, 2.4680, 0.0172], [0.2505, 2.4320, 0.0168],
    ];
    const ROUND: f32 = 0.0045;
    let ring = |q: &Vec3| -> Vec<Vec3> {
        let round = (0..=6).map(|i| (i as f32 / 6.0 * PI / 2.0).sin_cos());
        let mut half = vec![p(q.x + 0.004, q.y, q.z - 0.075)];
        half.extend(round.map(|(s, c)| p(q.x - ROUND * (1.0 - c), q.y, q.z - ROUND * (1.0 - s))));
        half.iter().map(|q| *q * p(-1.0, 1.0, 1.0)).chain(half.iter().rev().copied()).collect()
    };
    let rings: Vec<Vec<Vec3>> = spline(&LINE.map(|[y, z, w]| p(w, y, z)), 5).iter().map(ring).collect();
    loft(m, &rings, false, M::GlossBlack, P::ShellStatic);
}

/// What holds the side fin off the corner, the upright under the raised end of the lip, and the hinge of the duct flap.
fn stays(m: &mut MeshBuffer) {
    // Two brackets, and the small wing that runs back from the notch.
    for q in [
        [p(0.905, 0.362, 1.845), p(0.915, 0.362, 1.820), p(0.970, 0.362, 1.800), p(0.956, 0.362, 1.832)],
        [p(0.855, 0.205, 1.955), p(0.865, 0.205, 1.920), p(0.930, 0.205, 1.910), p(0.910, 0.205, 1.945)],
        [p(0.900, 0.249, 1.870), p(0.925, 0.247, 1.758), p(0.940, 0.247, 1.758), p(0.970, 0.251, 1.824)],
    ] {
        prism(m, &q, 0.006, 0.0015, M::GlossBlack, P::ShellStatic);
    }
    prism(m, &[p(0.979, 0.182, 1.716), p(0.975, 0.132, 1.716), p(0.955, 0.131, 1.862)], 0.006, 0.0015, M::GlossBlack, P::ShellStatic);
    let axle = svj_core::hardpoints::ALA_FRONT_L.pivot;
    tube(m, &[axle.with_x(0.470), axle.with_x(0.690)], 0.0022, 12, M::SatinBlackPlastic, P::ShellStatic);
}

/// Behind the upper nose slot: a short duct with a grey panel across its back.
fn slot(m: &mut MeshBuffer) {
    // The slot's corners in the shell, taken to the back of its edge flange.
    let corners = [p(0.161, 0.497, 2.350), p(0.1507, 0.4917, 2.3874), p(0.165, 0.480, 2.409), p(0.419, 0.493, 2.327), p(0.4410, 0.5102, 2.2923), p(0.412, 0.5065, 2.267)];
    let n = area_normal(&corners).normalize();
    let ring: Vec<Vec3> = inset(&corners, -0.0005).iter().map(|q| *q - n * 0.0045).collect();
    cup(m, &ring, p(0.0, -0.020, -0.038), 0.001, M::SatinBlackPlastic, M::SatinGreyPlastic, P::ShellStatic);
}

/// Carbon ramp in the vent ahead of the windscreen, from its rear edge down under the hood.
fn vent(m: &mut MeshBuffer) {
    let (rear, front) = ([p(0.589, 0.787, 1.492), p(0.822, 0.793, 1.362)], [p(0.611, 0.752, 1.590), p(0.797, 0.764, 1.465)]);
    prism(m, &[rear[0], front[0], front[1], rear[1]], 0.003, 0.0004, M::CarbonTwillGloss, P::ShellStatic);
    for (r, f, top, out) in [(rear[0], front[0], p(0.609, 0.774, 1.566), 1.0), (rear[1], front[1], p(0.799, 0.785, 1.443), -1.0)] {
        let wall = if out > 0.0 { [r, top, f] } else { [r, f, top] };
        polygon(m, &wall, M::CarbonTwillGloss, P::ShellStatic);
    }
}

/// Side marker in the bumper just ahead of the arch. Outline from five photographs (V1, V3, OQ, S2, D1), 1 to 2 mm off in
/// each; along the car they differ by up to 25 mm, so its rear end lies on the edge of the paint as in all of them.
fn marker(m: &mut MeshBuffer, body: &Trace) {
    super::lamp::bent_marker(m, [(1.8275, 0.4727), (1.8135, 0.4566), (1.6845, 0.4703), (1.6743, 0.4959)], 0..=11, |q| body.along(q.with_x(1.3), -Vec3::X));
}

/// Flap in the floor of the outboard duct that opens the air path to the splitter's underside.
fn flap(m: &mut MeshBuffer) {
    let q = [p(0.508, 0.194, 2.172), p(0.585, 0.194, 2.199), p(0.665, 0.194, 2.140), p(0.610, 0.194, 2.085)];
    prism(m, &q, 0.005, 0.0012, M::CarbonForged, P::AlaFrontL);
    for (a, b) in [(q[0].lerp(q[1], 0.5), q[3].lerp(q[2], 0.35)), (q[1].lerp(q[2], 0.45), q[3].lerp(q[2], 0.75))] {
        let s = (b - a).cross(Vec3::Y).normalize() * 0.002;
        prism(m, &[a - s + Vec3::Y * -0.001, b - s + Vec3::Y * -0.001, b + s + Vec3::Y * -0.001, a + s + Vec3::Y * -0.001], 0.009, 0.0006, M::CarbonForged, P::AlaFrontL);
    }
}

/// Shield on the nose in its painted surround. The nose has a crease down the middle, so the
/// surround grows out of the paint on both sides and the shield lies level across it.
fn badge(m: &mut MeshBuffer, body: &Trace) {
    let c = body.along(p(0.0, 0.7135, 2.539), p(0.0, -0.78, -0.42));
    let n = body.normal(c);
    let pl = Plane::new(c, Vec3::X, p(0.0, n.y, n.z)).shifted(0.0002);
    // Place from three photographs that agree to 3 mm; 66 mm wide.
    let height = 0.0657;
    emblem(m, pl, height / 2.0, P::ShellStatic);

    let u = height / SHIELD_H;
    // Rows from the foot of the shield up over the lip and down into the paint: distance outside
    // the shield, and height as a share of the lip or, past it, of the way down.
    const LIP: [(f32, f32); 6] = [(0.78, -0.30), (0.78, 0.55), (0.90, 0.84), (1.20, 0.97), (1.60, 1.0), (2.05, 0.95)];
    const SLOPE: [f32; 6] = [0.14, 0.30, 0.48, 0.66, 0.84, 1.0];
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    // The lip is highest and widest along the top edge.
    let top = |q: Vec2| smooth(((q.y - 6.0) / 14.0).clamp(0.0, 1.0));
    let edge = shield_outline(0.0);
    let mut rows: Vec<Vec<Vec3>> = LIP.iter().map(|&(d, h)| shield_outline(-d).iter().zip(&edge).map(|(q, e)| pl.at(q.x * u, q.y * u, h * (1.75 + 0.75 * top(*e)) * u)).collect()).collect();
    let (inner, outer) = (shield_outline(-2.05), shield_outline(-4.4));
    for t in SLOPE {
        let row = (0..edge.len()).map(|i| {
            let e = edge[i];
            let (near, far) = (inner[i], outer[i]);
            // Further out along the top.
            let q = near.lerp(far, t) + Vec2::new(0.0, 3.0 * top(e) * t);
            let lip = 0.95 * (1.75 + 0.75 * top(e)) * u;
            let eye = pl.at(q.x * u, q.y * u, 0.030);
            let paint = 0.030 - eye.distance(body.along(eye, -pl.n)) - 0.0004;
            pl.at(q.x * u, q.y * u, lip + (paint - lip) * smooth(t))
        });
        rows.push(row.collect());
    }
    let n = edge.len();
    // Rows run outwards, the outline counter-clockwise: hand them over clockwise to face outwards.
    grid(m, Surf::new(M::BodyPaint, P::ShellStatic), n, rows.len(), true, |i, j| {
        let q = rows[j][(n - i % n) % n];
        (q, pl.uv(q))
    });
}

/// Crest of half height `h` on a plane.
pub fn emblem(m: &mut MeshBuffer, pl: Plane, h: f32, part: P) {
    let at = Mat4::from_cols(pl.u.extend(0.0), pl.v.extend(0.0), pl.n.extend(0.0), pl.o.extend(1.0));
    crest_fine(m, Surf::new(M::BadgeGold, part), at, h * 2.0);
}
