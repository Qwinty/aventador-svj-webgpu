//! Head of the shut pillar: the painted ledge a step below the haunch, which carries the front corner of the
//! fixed side window, the latch box with its slot, the latch in it, and the black rail between ledge and glass.
//!
//! Corners triangulated from six photographs of open doors, to 3 to 5 mm. On the car every face is flat: ledge,
//! overhanging front, slanted strip beside the carbon, the facet that juts out under them. The outer side is round.
use super::super::sheet::sheet;
use super::super::finish::Style;
use super::kit::{Anchors, Net};
use super::opening::v;
use super::shut_pillar::{groove, PAINT, SEAM};
use crate::engine_bay::loft::{solid_rounded, Facets};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::Vec3;
use svj_core::{dims::PANEL_GAP, MaterialId as M, PartId as P};

const PART: P = P::ShellStatic;

/// Front edge of the ledge: corner of the glass, corner between strip and front, both sides of the slot.
const GLASS: Vec3 = v(0.7700, 0.8235, -0.1850);
const C0: Vec3 = v(0.7982, 0.8211, -0.2156);
const S1: Vec3 = v(0.8634, 0.8029, -0.2487);
const S2: Vec3 = v(0.8952, 0.7940, -0.2649);
/// Back of the slot on the ledge, and its lower end on the front.
const B1: Vec3 = v(0.8535, 0.8106, -0.2825);
const B2: Vec3 = v(0.8755, 0.8043, -0.2932);
const LOW: [Vec3; 3] = [v(0.8439, 0.7542, -0.2506), v(0.8557, 0.7372, -0.2596), v(0.8706, 0.7452, -0.2646)];
/// Outer edge of the front, below the round.
const SIDE: Vec3 = v(0.9030, 0.7470, -0.2787);
/// The outer side bends down from the ledge in one round of this radius, the same from the front to the haunch, by this
/// angle. Three measured points of its front edge lie within about 1 mm of it.
const ROUND: f32 = 0.0140;
/// Flat run between the slot and the round.
const RUN: f32 = 0.0025;
const TURN: f32 = 78.0;
/// Upper edge of the facet that juts out, from the strip to the outer side, and its foot.
pub const K2: Vec3 = v(0.8096, 0.7064, -0.2301);
const K1: Vec3 = v(0.8296, 0.7214, -0.2513);
const F2: Vec3 = v(0.8844, 0.7112, -0.2781);
const FOOT: Vec3 = v(0.8802, SEAM + 0.0012, -0.2358);
/// The ledge looks this way: flat to 5 mm on the car, 14 to 17 mm below the edge of the haunch.
const LEDGE: Vec3 = v(0.322, 0.939, 0.118);
/// Where the flat ledge ends and its outer side bends down, as a share of the haunch's edge.
const BEND: f32 = 0.820;
/// Sections that hold the round, as shares of its length. Closer to the ends they fight the smoothing of the edges.
const SECTIONS: [f32; 5] = [0.0, 0.33, 0.50, 0.67, 1.0];
const LAST: usize = SECTIONS.len() - 1;
/// How deep the painted walls of the slot go: from behind the car nothing but paint is seen in it.
const DEEP: f32 = 0.0260;

pub fn build(m: &mut MeshBuffer, cage: &Anchors) {
    let (inner, outer) = (cage.at("dr6"), cage.at("dr5"));
    let along = (outer - inner).normalize();
    let up = (cage.at("B1") - inner).cross(along).normalize();
    let up = up * up.y.signum();
    let back = up.cross(along);
    let back = back * -back.z.signum();
    // Just in front of the haunch's own flange.
    let edge = |t: f32| inner.lerp(outer, t) + back * (PANEL_GAP * 0.5 - 0.0014) - up * 0.0014;
    // The measured plane dips by 3 mm towards the haunch. Front edge, slot, rear edge and round all lie in this one.
    let end = Plane { o: S1, n: LEDGE.normalize() }.along(edge(BEND), up) - up * 0.0030;
    let ledge = Plane::through(S1, S2, end);

    let mut net = Net::default();
    let mut put = |name: &str, p: Vec3| net.point(name, p);
    for (i, t) in [0.03, 0.20, 0.47, 0.62, BEND].into_iter().enumerate() {
        put(&format!("t{i}"), edge(t));
        put(&format!("a{i}"), ledge.along(edge(t), up));
    }
    // The round: rows `h`, `h0`, `h1` along it, held by three sections between front and back. Left to itself the
    // surface is wide in the middle and pinched at both ends.
    let front = Plane::through(C0, S1, F2);
    let first = S2 + (S2 - S1).normalize() * RUN;
    let axis = (end - first).normalize();
    let out = ledge.n.cross(axis).normalize();
    let out = out * out.x.signum();
    let high = axis.cross(out);
    let high = high * high.y.signum();
    let rear = Plane { o: end, n: back };
    let bent = |from: Vec3, share: f32| {
        let a = (TURN * share).to_radians();
        from + out * (ROUND * a.sin()) - high * (ROUND * (1.0 - a.cos()))
    };
    let names = |range: std::ops::Range<usize>, name: &str| range.map(|i| format!("{name}{i}")).collect::<Vec<_>>().join(" ");
    let low_edge = [front.along(SIDE, Vec3::Z), groove(cage, 0.7600)];
    for (i, &t) in SECTIONS.iter().enumerate() {
        let from = first.lerp(end, t);
        for (k, share) in [1.0 / 3.0, 2.0 / 3.0, 1.0].into_iter().enumerate() {
            let p = bent(from, share);
            // Both ends lie in the planes they meet: the haunch's edge is not square to the fold, and beside it is the door.
            put(&format!("r{i}{k}"), if i == 0 { front.along(p, axis) } else if i == LAST { rear.along(p, axis) } else { p });
        }
        if i < LAST {
            put(&format!("l{i}"), from);
        }
        if (1..LAST).contains(&i) {
            put(&format!("e{i}"), low_edge[0].lerp(low_edge[1], t));
        }
    }
    // Beyond the bend the step grows, and the side goes down behind the wall of the intake.
    put("t5", edge(0.955));
    for (i, p) in [edge(0.945) - up * 0.030, groove(cage, 0.7600), groove(cage, 0.7200), groove(cage, 0.6850)].into_iter().enumerate() {
        put(&format!("g{i}"), p);
    }
    let [low_in, low, low_out] = LOW;
    // Points on smooth curves may drift by some millimetres. Here the ends of both rounds are corners and hold the sides.
    let round = |c: Vec3, a: Vec3, b: Vec3| [a, c + ((a - c) + (b - c)) * 0.29, b];
    let [b0, b1, b2] = round(B1, B1.lerp(S1, 0.13), B1.lerp(B2, 0.19));
    let [b3, b4, b5] = round(B2, B2.lerp(B1, 0.19), B2.lerp(S2, 0.13));
    let slot = [b0, b1, b2, b3, b4, b5].map(|p| ledge.along(p, up));
    let mouth = [low_in.lerp(S1, 0.38), low_in.lerp(S1, 0.11), low_in.lerp(low, 0.28), low.lerp(low_in, 0.10), low_out.lerp(S2, 0.10), low_out.lerp(S2, 0.38)].map(|p| front.along(p, Vec3::Z));
    for (n, p) in ["b0", "b1", "b2", "b3", "b4", "b5"].into_iter().zip(slot).chain(["i", "i0", "i1", "o1", "o0", "o"].into_iter().zip(mouth)) {
        put(n, p);
    }
    put("m2", low_edge[0]);
    let seam = SEAM + 0.0012;
    let paint = |y: f32| super::shut_pillar::at(&PAINT, y);
    for (n, p) in [
        ("gl", GLASS), ("c0", C0), ("s1", S1), ("s2", S2), ("k1", K1), ("k2", K2), ("f2", F2), ("v1", K1.lerp(F2, 0.36)), ("v2", K1.lerp(F2, 0.62)), ("ft", FOOT),
        ("c3", paint(0.7900)), ("c2", paint(0.7550)), ("c1", paint(0.6750)), ("si", paint(seam)), ("so", groove(cage, seam)),
    ] {
        put(n, p);
    }
    let low: Vec<String> = (1..LAST).rev().map(|i| format!("e{i}")).collect();
    let ops = "f box t0 t1 a1 a0\nf box t1 t2 a2 a1\nf box t2 t3 a3 a2\nf box t3 t4 a4 a3\nf box t4 t5 back2 back1 back0 a4\nf box t5 g0 g1 back2
f box a0 gl c0 a1\nf box a1 c0 s1 b0 b1 b2 a2\nf box a2 b2 b3 a3\nf box a3 b3 b4 b5 s2 FLAT a4
f box c0 s1 i i0 k1\nf box k1 i0 i1 v1\nf box v1 i1 o1 v2\nf box v2 o1 o0 m2 f2\nf box o0 o s2 l0 r00 r01 r02 m2
f box gl c0 k1 k2 c2 c3
f box k1 k2 ft f2 v2 v1
f box k2 c1 si ft
f box g1 LOW m2 g2\nf box g2 m2 f2 g3\nf box g3 f2 ft so
f slot s1 b0 b1 b2 b3 b4 b5 s2\nf slot s1 i i0 i1 o1 o0 o s2
h slot flush
c 2 a0 a1 a2 a3 a4 back0 back1 back2 g1\nc 5 gl c0\nc 3.5 c0 s1\nc 3 s1 s2\nc 0.6 s1 b0 b1 b2 b3 b4 b5 s2\nc 0.6 s1 i i0 i1 o1 o0 o s2\nc 3 s2 l0 r00 r01 r02 m2 f2
c 6 c0 k1\nc 3.5 k1 v1 v2 f2\nc 5 k1 k2\nc 3.5 k2 ft\nt 1.5 k2\nc 3 f2 ft
r b1 b4 i0 i1 o1 o0 l0 r00 r01 r02 back0 back1 back2
k t0 t5 a0 a4 b0 b2 b3 b5 g0 gl c0 s1 s2 k1 k2 f2 ft si so";
    let ops = ops.replace("back", &format!("r{LAST}")).replace("FLAT", &names(0..LAST, "l")).replace("LOW", &low.join(" "));
    net.ops(&ops);
    let row = |i: usize| {
        let flat = if i < LAST { format!("l{i}") } else { "a4".into() };
        let low = if i == 0 { "m2".into() } else if i < LAST { format!("e{i}") } else { "g1".into() };
        [flat, format!("r{i}0"), format!("r{i}1"), format!("r{i}2"), low]
    };
    for i in 0..LAST {
        let (a, b) = (row(i), row(i + 1));
        (0..4).for_each(|k| net.ops(&format!("f box {} {} {} {}", a[k], b[k], b[k + 1], a[k + 1])));
    }
    let made = m.vertices.len();
    net.build(m, false, 4, |_| Style { flange: 0.0045, open_bevel: 0.0011, roll: 0.0011, ..Style::panel(PART, M::BodyPaint) });
    Fold { o: first, out, high, front, rear }.press(&mut m.vertices[made..]);

    latch(m, &ledge, &front, &slot, &mouth);
    rail(m, cage);
}

/// Ledge and outer side as they are on the car: flat, one round, flat. The net only comes close to it, and wide in the middle and
/// pinched at the ends a highlight shows that at once.
struct Fold {
    /// Front end of the line where the round begins; outwards and upwards square to that line.
    o: Vec3,
    out: Vec3,
    high: Vec3,
    front: Plane,
    /// Along the edge of the haunch.
    rear: Plane,
}

impl Fold {
    /// Lays the visible sheet on the fold. It keeps its own shape at the rolled edges and runs into it over some millimetres.
    fn press(&self, vertices: &mut [svj_core::SurfaceVertex]) {
        let ease = |x: f32| x.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
        let turn = TURN.to_radians();
        for v in vertices {
            let (p, n) = (v.pos(), v.n());
            let q = p - self.o;
            // Across the fold: outwards, and up from the middle of the round.
            let (x, y) = (q.dot(self.out), q.dot(self.high) + ROUND);
            let angle = x.atan2(y).clamp(0.0, turn);
            let (sin, cos) = angle.sin_cos();
            let off = ROUND - (x * sin + y * cos);
            let normal = self.out * sin + self.high * cos;
            let [from_front, from_rear] = [&self.front, &self.rear].map(|e| (e.o - p).dot(e.n).abs());
            // All of the ledge, up to the facet beside the corner of the glass.
            let inside = ease((x + 0.075) / 0.015);
            let below = ease(1.0 - (x * cos - y * sin) * (angle / turn).floor() / 0.030);
            // The rolled edges look elsewhere.
            let skin = ease((n.dot(normal) - 0.80) / 0.12);
            let share = ease((from_front - 0.0010) / 0.0025) * ease((from_rear - 0.0010) / 0.0025) * inside * below * skin;
            if share <= 0.0 || off.abs() > 0.0050 {
                continue;
            }
            v.position = (p + normal * (off * share)).to_array();
            v.normal = svj_core::vertex::oct_encode(n.lerp(normal, share).normalize());
        }
    }
}

#[derive(Clone, Copy)]
struct Plane {
    o: Vec3,
    n: Vec3,
}

impl Plane {
    fn through(a: Vec3, b: Vec3, c: Vec3) -> Plane {
        let n = (b - a).cross(c - a).normalize();
        Plane { o: a, n: n * (n.y + n.z).signum() }
    }
    /// `p` moved along `d` into the plane.
    fn along(&self, p: Vec3, d: Vec3) -> Vec3 {
        p + d * ((self.o - p).dot(self.n) / d.dot(self.n))
    }
}

/// The curve a subdivided net draws through a chain of points with fixed ends.
fn curve(through: &[Vec3]) -> Vec<Vec3> {
    let mut net = through.to_vec();
    for _ in 0..12 {
        for i in 1..net.len() - 1 {
            net[i] = (through[i] * 6.0 - net[i - 1] - net[i + 1]) * 0.25;
        }
    }
    (0..3).fold(net, |p, _| {
        let n = p.len();
        (0..2 * n - 1)
            .map(|i| match (i / 2, i % 2) {
                (j, 1) => (p[j] + p[j + 1]) * 0.5,
                (j, _) if j == 0 || j == n - 1 => p[j],
                (j, _) => p[j - 1] * 0.125 + p[j] * 0.75 + p[j + 1] * 0.125,
            })
            .collect()
    })
}

/// Painted walls of the slot, the black insert at their foot that follows the bend of the slot, and what sits on it: a
/// rivet at the lower end, the edge of the steel claw, a grey block with a bolt at the back.
fn latch(m: &mut MeshBuffer, ledge: &Plane, front: &Plane, slot: &[Vec3; 6], mouth: &[Vec3; 6]) {
    // Inwards, square to the width of the slot, so that both sides stay behind their edges.
    let wide = (S2 - S1).normalize();
    let inwards = |n: Vec3| (wide * n.dot(wide) - n).normalize();
    let (into, below, behind) = (inwards(ledge.n + front.n), inwards(ledge.n), inwards(front.n));
    // Inner and outer side of the opening, each from the back of the ledge over the bend to the lower end.
    let half = |p: &[Vec3; 6]| {
        let c = curve(&[&[S1], &p[..], &[S2]].concat());
        let middle = c.len() / 2;
        (c[..=middle].to_vec(), c[middle..].iter().rev().copied().collect::<Vec<_>>())
    };
    let [b0, b1, b2, b3, b4, b5] = *slot;
    let top = |lip: Vec3, p: &[Vec3]| [vec![lip], curve(p), vec![(b2 + b3) * 0.5]].concat();
    let (top_in, top_out) = (top(S1, &[b0, b1, b2]), top(S2, &[b5, b4, b3]));
    let (low_in, low_out) = half(mouth);
    let side = |top: Vec<Vec3>, low: Vec<Vec3>| top.into_iter().rev().chain(low.into_iter().skip(1)).collect::<Vec<_>>();
    let (inner, outer) = (side(top_in, low_in), side(top_out, low_out));
    let centre = (S1 + S2 + inner[0] + inner[inner.len() - 1]) * 0.25;
    let mut rim = inner.clone();
    rim.extend(outer.iter().rev().skip(1));
    let round = |deep: f32, wide: f32| rim.iter().map(|p| centre + (*p - centre) * wide + into * deep).collect::<Vec<_>>();
    // The rolled edge of the paint lies in front of the wall's.
    let f = Facets { ru: 0.0015, rv: 0.0015, step: 0.010 };
    sheet(m, Surf::new(M::BodyPaint, PART), &[round(0.0015, 0.995), round(DEEP + 0.0015, 0.975)], f, 0.0008, ledge.n);
    let across: Vec<Vec<Vec3>> = inner.iter().zip(&outer).map(|(a, b)| [a, b].map(|p| centre + (*p - centre) * 1.02 + into * (DEEP + 0.0005)).to_vec()).collect();
    sheet(m, Surf::new(M::MatteBlackCavity, PART), &across, Facets { ru: 0.0008, rv: 0.001, step: 0.010 }, 0.0008, ledge.n + front.n);

    // Insert: a strip with round edges along the middle of the slot.
    let middle = |t: f32| (inner[(t * (inner.len() - 1) as f32) as usize] + outer[(t * (outer.len() - 1) as f32) as usize]) * 0.5;
    let path = bend(&[middle(0.16) + below * (DEEP - 0.0030), (S1 + S2) * 0.5 + into * DEEP, middle(0.90) + behind * (DEEP - 0.0030)], 0.0200, 10);
    let black = Surf::new(M::SatinBlackPlastic, PART);
    sweep(m, black, &path, &rect(0.0200, 0.0052, 0.0018), -into);
    let down = (path[path.len() - 1] - path[path.len() - 2]).normalize();
    let face = |p: Vec3| frame(p, front.n, down);
    let rivet = path[path.len() - 1] - down * 0.0085 + front.n * 0.0024;
    ring_and_pin(m, face(rivet));
    // Claw: the rounded edge of a steel plate that stands out of the insert a little above the rivet.
    let claw = path[path.len() / 2] + down * 0.0075 + into * 0.0022 + wide * 0.0028;
    ring(m, Surf::new(M::SteelDark, PART), shift(axis(claw, wide), 0.0, 0.0, -0.0019), 0.0040, 0.0090, 0.0038, 0.0006, 28);

    let base = path[0] + (path[1] - path[0]).normalize() * 0.0040 - into * 0.0024;
    let (w, b) = (wide * 0.0068, (path[1] - path[0]).normalize() * 0.0062);
    let section = |up: f32| [-w - b, w - b, w + b, -w + b].map(|d| base + d + ledge.n * up).to_vec();
    solid_rounded(m, Surf::new(M::SatinGreyPlastic, PART), &[section(0.0), section(0.0042)], Facets { ru: 0.0014, rv: 0.0008, step: 0.010 }, 0.0010);
    torx_bolt(m, Surf::new(M::HardwareZinc, PART), axis(base + ledge.n * 0.0045, ledge.n), 0.0030);
}

fn ring_and_pin(m: &mut MeshBuffer, at: glam::Mat4) {
    ring(m, Surf::new(M::HardwareZinc, PART), at, 0.0036, 0.0054, 0.0011, 0.0004, 24);
    pin(m, Surf::new(M::SteelDark, PART), at, 0.0030, 0.0018, 0.0005, 20);
}

/// Rail under the foot of the fixed glass and round its front corner to the seal.
fn rail(m: &mut MeshBuffer, cage: &Anchors) {
    let (rear, front) = (cage.at("dr6"), cage.at("b3"));
    let on = |t: f32, top: Vec3, foot: Vec3| vec![rear.lerp(front, t) + top, rear.lerp(front, t) + foot];
    let (top, foot) = (v(-0.0075, -0.0055, 0.0), v(-0.0050, -0.0330, 0.0));
    let rows = [
        on(-0.05, top, foot),
        on(0.50, top, foot),
        on(0.98, top, v(-0.0060, -0.0300, 0.0)),
        on(1.0, v(-0.0140, -0.0060, 0.0030), v(-0.0130, -0.0290, -0.0010)),
        on(1.0, v(-0.0230, -0.0060, 0.0010), v(-0.0230, -0.0290, -0.0010)),
    ];
    sheet(m, Surf::new(M::SatinBlackPlastic, PART), &rows, Facets { ru: 0.003, rv: 0.005, step: 0.020 }, 0.0018, Vec3::X);
}
