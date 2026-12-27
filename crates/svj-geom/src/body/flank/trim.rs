//! Small exterior parts: badges, fuel flap, wipers and scuttle, dividers of the side windows.
use super::super::sheet::sheet;
use super::kit::{spread, Anchors, Field};
use super::{BLADE, FINE};
use crate::engine_bay::loft::{solid_rounded, Facets};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::{MaterialId as M, PartId as P};

const PART: P = P::ShellStatic;

/// Outline in the badge plane, with extra points along long edges so that it bends with the panel.
pub fn dense(p: &[Vec2]) -> Vec<Vec2> {
    let mut out = vec![];
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let n = (a.distance(b) / 0.02).ceil().max(1.0) as usize;
        out.extend((0..n).map(|k| a.lerp(b, k as f32 / n as f32)));
    }
    out
}

pub fn badges(m: &mut MeshBuffer, cage: &Anchors, side: &Field) {
    let s = |mat| Surf::new(mat, PART);
    // Tricolour under a clear dome, let into the gloss blade (macro photograph `green_paint_carbon_TD4-hkDuAoI_0025`). It reads green, white, red from left to right on both sides
    // and drops towards the nose. Size and place from a level photograph, scaled by the wheel.
    let o = Vec3::new(0.0, (cage.at("V2").y + cage.at("ikR").y) * 0.5 + 0.0015, -0.876);
    const DROP: f32 = 0.075;
    // Middle of the insert over the middle of the colours.
    const MID: f32 = 0.0010;
    // A flat insert: it stands clear of the highest point of the blade under it, whatever its shape.
    let ends = [-0.080f32, -0.040, 0.0, 0.040, 0.080].map(|z| [-0.012f32, -0.006, 0.0, 0.006, 0.012].map(|y| side.on(o + Vec3::new(0.0, y + z * DROP, -z))));
    let n = ends.iter().flatten().map(|c| c.n).sum::<Vec3>().normalize();
    let base = side.on(o).p;
    let lift = ends.iter().flatten().map(|c| (c.p - base).dot(n)).fold(0.0, f32::max);
    let low = ends.iter().flatten().map(|c| (c.p - base).dot(n)).fold(0.0, f32::min);
    let ahead = (Vec3::Z - n * n.z).normalize();
    let above = n.cross(ahead);
    let above = above * above.y.signum();
    let (sin, cos) = DROP.sin_cos();
    for turn in [Vec3::ONE, Vec3::new(-1.0, 1.0, 1.0)] {
        // The reader's right is towards the tail on the left side and towards the nose on the right.
        let right = if turn.x > 0.0 { -ahead * cos + above * sin } else { ahead * cos - above * sin };
        let rise = above * cos + ahead * sin;
        let up = |q: Vec3, d: f32| (base + right * q.x + rise * q.y + n * (q.z + d + lift)) * turn;
        let hexagon = |l: f32, h: f32, tip: f32| [v2(-l, MID), v2(-l + tip, MID - h), v2(l - tip, MID - h), v2(l, MID), v2(l - tip, MID + h), v2(-l + tip, MID + h)];
        let (l, h, tip) = (0.0750, 0.0088, 0.0105);
        // From outside: a rounded lip, a dark groove, and a domed black insert that shows as a border,
        // wider above than below, round the three colours.
        let (long, tall, point) = (l + 0.0028, h + 0.0026, tip + 0.0008);
        let ring = |d: f32| dense(&hexagon(long + d * 1.15, tall + d, point + d * 0.3));
        extrude_warped(m, s(M::GlossBlack), &ring(0.0042), &[ring(0.0012)], 0.0032 + lift - low, 0.0013, 2, |q| up(q, low - lift - 0.001));
        extrude_warped(m, s(M::MatteBlackCavity), &ring(0.0020), &[], 0.0010, 0.0002, 1, |q| up(q, -0.0006));
        let dome = |q: Vec2| {
            let v = ((q.y - MID) / tall).abs();
            let (a, b) = (1.0 - v, (long - point * v - q.x.abs()) / 0.0100);
            let k = (0.5 + 0.5 * (b - a) / 0.35).clamp(0.0, 1.0);
            let s = (b + (a - b) * k - 0.35 * k * (1.0 - k)).clamp(0.0, 1.0);
            0.0009 + 0.0016 * (1.0 - (1.0 - s) * (1.0 - s))
        };
        // A piece of the insert between two ends that depend on the height, -1 to 1, as a fine net.
        let mut piece = |mat: M, half: f32, mid: f32, from: &dyn Fn(f32) -> f32, to: &dyn Fn(f32) -> f32, over: f32| {
            const ACROSS: usize = 17;
            let along = ((to(0.0) - from(0.0)) / 0.0025).ceil() as usize + 1;
            let at = |i: usize, j: usize| {
                let v = j as f32 / (ACROSS - 1) as f32 * 2.0 - 1.0;
                let t = i as f32 / (along - 1) as f32;
                let q = v2(from(v) + (to(v) - from(v)) * t, mid + v * half);
                (up(q.extend(0.0), dome(q) + over), q)
            };
            let turned = (at(1, 0).0 - at(0, 0).0).cross(at(0, 1).0 - at(0, 0).0).dot(n * turn) < 0.0;
            grid(m, s(mat), along, ACROSS, false, |i, j| at(if turned { along - 1 - i } else { i }, j));
        };
        // Tip of a hexagon, its corners a little round.
        let end = |l: f32, tip: f32| move |v: f32| l - tip * ((v * v + 0.01).sqrt() - 0.005) - 0.0012 * ((v.abs() - 0.8) / 0.2).max(0.0).powi(2);
        let (black, colour) = (|v: f32| long - point * v.abs(), end(l, tip));
        piece(M::GlossBlack, tall, MID, &|v| -black(v), &black, 0.0);
        let (cut, lean) = (l * 0.36, -h * 0.45);
        piece(M::BadgeGreenEnamel, h, 0.0, &|v| -colour(v), &|v| -cut + lean * v, 0.0003);
        piece(M::CaliperLogo, h, 0.0, &|v| -cut + lean * v, &|v| cut + lean * v, 0.0003);
        piece(M::StartCoverRed, h, 0.0, &|v| cut + lean * v, &colour, 0.0003);
    }
}

/// Large model name painted on the haunch: outlines of "SV", of the J and of its red inlay, which leaves a
/// border of about 5 mm. Traced on one photograph of each side and laid on our surface through its solved
/// camera, as (z, height) in a plane square to the haunch (`ONTO`), where straight strokes stay straight.
/// The sides differ: the word reads towards the tail on the left and towards the nose on the right, where
/// it sits about 75 mm further back and lower on the falling shoulder.
type Word = [&'static [(f32, f32)]; 3];
const WORD_LEFT: Word = [
    &[
        (-1.205, -0.3285), (-1.222, -0.3109), (-1.362, -0.2795), (-1.368, -0.2673), (-1.296, -0.2081), (-1.294, -0.2007), (-1.304, -0.1698), (-1.446, -0.1389),
        (-1.460, -0.1418), (-1.555, -0.2051), (-1.621, -0.1247), (-1.640, -0.1144), (-1.749, -0.1091), (-1.743, -0.1182), (-1.649, -0.1286), (-1.635, -0.1416),
        (-1.588, -0.1923), (-1.562, -0.2337), (-1.529, -0.2396), (-1.414, -0.1633), (-1.350, -0.1760), (-1.343, -0.1895), (-1.415, -0.2522), (-1.417, -0.2605),
        (-1.402, -0.2879),
    ],
    &[
        (-1.510, -0.3136), (-1.524, -0.2880), (-1.616, -0.2675), (-1.632, -0.2539), (-1.663, -0.2028), (-1.755, -0.1093), (-1.831, -0.1039), (-1.731, -0.2073),
        (-1.691, -0.2745), (-1.673, -0.2848),
    ],
    &[
        (-1.520, -0.3072), (-1.528, -0.2921), (-1.619, -0.2721), (-1.636, -0.2578), (-1.668, -0.2075), (-1.760, -0.1161), (-1.814, -0.1127), (-1.726, -0.2024),
        (-1.686, -0.2703), (-1.669, -0.2800),
    ],
];
const WORD_RIGHT: Word = [
    &[
        (-1.869, -0.2275), (-1.854, -0.2124), (-1.702, -0.2218), (-1.691, -0.2091), (-1.734, -0.1396), (-1.733, -0.1308), (-1.712, -0.1115), (-1.580, -0.1228),
        (-1.571, -0.1267), (-1.513, -0.2123), (-1.419, -0.1472), (-1.406, -0.1462), (-1.325, -0.1632), (-1.333, -0.1698), (-1.404, -0.1582), (-1.415, -0.1608),
        (-1.455, -0.1920), (-1.518, -0.2368), (-1.548, -0.2326), (-1.612, -0.1340), (-1.680, -0.1289), (-1.688, -0.1373), (-1.643, -0.2107), (-1.643, -0.2200),
        (-1.665, -0.2409),
    ],
    &[
        (-1.586, -0.2957), (-1.567, -0.2777), (-1.484, -0.2862), (-1.463, -0.2781), (-1.388, -0.2185), (-1.311, -0.1649), (-1.248, -0.1796), (-1.308, -0.2206),
        (-1.381, -0.2777), (-1.417, -0.3055), (-1.431, -0.3111), (-1.450, -0.3124),
    ],
    &[
        (-1.577, -0.2931), (-1.566, -0.2815), (-1.483, -0.2900), (-1.461, -0.2816), (-1.386, -0.2229), (-1.309, -0.1714), (-1.261, -0.1828), (-1.310, -0.2164),
        (-1.384, -0.2745), (-1.418, -0.3026), (-1.432, -0.3079), (-1.450, -0.3092),
    ],
];
const ONTO: Vec3 = Vec3::new(-0.6, -0.8, 0.0);

pub fn lettering(m: &mut MeshBuffer) {
    let haunch = Field::new(m, ONTO, |p, mat| p == PART && mat == M::BodyPaint);
    for (word, turn) in [(WORD_LEFT, Vec3::ONE), (WORD_RIGHT, Vec3::new(-1.0, 1.0, 1.0))] {
        for (outline, mat, lift) in [(word[0], M::GlossBlack, 0.0003), (word[1], M::GlossBlack, 0.0003), (word[2], M::StartCoverRed, 0.0006)] {
            let mut p = outline.iter().map(|&(z, w)| v2(-z, w)).collect::<Vec<_>>();
            if area(&p) < 0.0 {
                p.reverse();
            }
            decal(m, Surf::new(mat, PART), &p, |q| {
                let c = haunch.on(Vec3::new(ONTO.y * q.y, -ONTO.x * q.y, -q.x));
                ((c.p + c.n * lift) * turn, c.n * turn)
            });
        }
    }
}

/// Side marker between tail lamp and rear arch. Both long edges are solved in space from three photographs (O1, O2, H1; to
/// about 3 mm): the front end lies on the edge of the paint, and the lamp is bowed with the panel, by 2 to 3 mm.
pub fn rear_marker(m: &mut MeshBuffer, side: &Field) {
    // The whole length: the paint rises by 0.4 mm at the corner beside the arch and would cover it.
    super::super::lamp::bent_marker(m, [(-1.6245, 0.6555), (-1.6420, 0.6335), (-1.7690, 0.6712), (-1.7730, 0.6942)], 0..=12, |q| side.on(q).p);
}

/// Paint on a curved surface: the outline is cut into small cells and each corner put on the surface.
pub fn decal(m: &mut MeshBuffer, s: Surf, outline: &[Vec2], on: impl Fn(Vec2) -> (Vec3, Vec3)) {
    decal_around(m, s, outline, &[], on);
}

/// The same with openings.
pub fn decal_around(m: &mut MeshBuffer, s: Surf, outline: &[Vec2], openings: &[Vec<Vec2>], on: impl Fn(Vec2) -> (Vec3, Vec3)) {
    const CELL: f32 = 0.010;
    let (points, tris) = triangulate(outline, openings);
    for t in tris {
        let t = t.map(|i| points[i as usize]);
        let (lo, hi) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
        let (lo, hi) = ((lo / CELL).floor().as_ivec2(), (hi / CELL).floor().as_ivec2());
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let c = Vec2::new(x as f32, y as f32) * CELL;
                let mut p = t.to_vec();
                for (n, d) in [(Vec2::X, c.x), (-Vec2::X, -c.x - CELL), (Vec2::Y, c.y), (-Vec2::Y, -c.y - CELL)] {
                    p = keep(&p, n, d);
                }
                let twice: f32 = p.windows(2).map(|w| (w[0] - p[0]).perp_dot(w[1] - p[0])).sum();
                // Nothing left, or a sliver under 2 µm wide, which has no side to face to.
                if p.len() < 3 || twice.abs() < 2e-6 * p.iter().map(|q| q.distance(p[0])).fold(0.0, f32::max) {
                    continue;
                }
                let first = m.vertices.len() as u32;
                let q: Vec<(Vec3, Vec3)> = p.iter().map(|&q| on(q)).collect();
                // All of the piece: its first corners may lie on one line.
                let turned = q.windows(2).map(|w| (w[0].0 - q[0].0).cross(w[1].0 - q[0].0)).sum::<Vec3>().dot(q[0].1) < 0.0;
                for ((pos, n), uv) in q.iter().zip(&p) {
                    m.vertex(*pos, *n, (Vec3::Z - *n * n.z).normalize(), *uv, s.mat, s.part);
                }
                for i in 1..p.len() as u32 - 1 {
                    let (a, b) = if turned { (i + 1, i) } else { (i, i + 1) };
                    m.tri(first, first + a, first + b);
                }
            }
        }
    }
}

/// The part of a convex outline on the positive side of a line.
fn keep(p: &[Vec2], n: Vec2, d: f32) -> Vec<Vec2> {
    let mut out = vec![];
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (da, db) = (a.dot(n) - d, b.dot(n) - d);
        if da >= 0.0 {
            out.push(a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            out.push(a.lerp(b, da / (da - db)));
        }
    }
    out
}

/// Hexagonal fuel flap on the right haunch.
pub fn fuel_flap(m: &mut MeshBuffer, cage: &Anchors, top: &Field) {
    let mirror = |p: Vec3| p * Vec3::new(-1.0, 1.0, 1.0);
    let quad = [("bLow", "e2"), ("bR2", "e4")].map(|(a, b)| (cage.at(a), cage.at(b)));
    let o = (quad[0].0 + quad[0].1 + quad[1].0 + quad[1].1) * 0.25;
    let ahead = ((quad[0].0 + quad[0].1) - (quad[1].0 + quad[1].1)).normalize();
    let ahead = Vec3::new(ahead.x, 0.0, ahead.z).normalize();
    let out = ahead.cross(-Vec3::Y);
    let hexagon = [v2(-0.088, 0.0), v2(-0.052, -0.046), v2(0.052, -0.046), v2(0.088, 0.0), v2(0.052, 0.046), v2(-0.052, 0.046)];
    let map = |lift: f32| {
        move |q: Vec3| {
            let c = top.on(o + ahead * q.x + out * q.y);
            mirror(c.p + c.n * (q.z + lift))
        }
    };
    let outline = fillet(&hexagon.map(|p| (p, 0.010)), 5, true);
    let grown = |d: f32| dense(&offset(&outline, d));
    // `mirror` turns the solid over; swapping the sides of the outline puts it right.
    let flip = |p: Vec<Vec2>| p.into_iter().map(|q| v2(q.x, -q.y)).collect::<Vec<_>>();
    let turned = |lift: f32| {
        let f = map(lift);
        move |q: Vec3| f(Vec3::new(q.x, -q.y, q.z))
    };
    extrude_warped(m, Surf::new(M::MatteBlackCavity, PART), &flip(grown(0.0032)), &[], 0.0014, 0.0002, 1, turned(-0.0022));
    // The lid is built from bands, so that its face bends with the haunch.
    let s = Surf::new(M::BodyPaint, PART);
    let n = outline.len();
    let first = m.vertices.len();
    let f = map(0.0);
    let rings = [(-0.0002, 0.0002), (0.0, 0.0009), (0.0010, 0.0017), (0.0025, 0.0020), (0.012, 0.0020), (0.024, 0.0020), (0.036, 0.0020), (0.0455, 0.0020)];
    let loops: Vec<Vec<Vec2>> = rings.iter().map(|r| outline.iter().map(|p| *p * (1.0 - r.0 / 0.046)).collect()).collect();
    grid(m, s, n, rings.len(), true, |i, j| {
        let q = loops[j][(n - i) % n];
        (f(q.extend(rings[j].1)), q)
    });
    weld_normals(m, first, 40.0);
}

/// Wipers parked along the foot of the windscreen, and the scuttle they rise from.
pub fn wipers(m: &mut MeshBuffer, cage: &Anchors, glass: &Field) {
    let s = Surf::new(M::SatinBlackPlastic, PART);
    let foot = |x: f32| {
        // Foot line of the glass at this x.
        let line = cage.all("gb0 gb2 gb3 gA");
        let i = line.windows(2).position(|w| x.abs() <= w[1].x).unwrap_or(2);
        let t = (x.abs() - line[i].x) / (line[i + 1].x - line[i].x);
        line[i].lerp(line[i + 1], t).with_x(x)
    };
    // `ahead` is measured forwards from the foot of the glass, negative on the glass.
    let at = |x: f32, ahead: f32, lift: f32| {
        let c = glass.on(foot(x) + Vec3::Z * ahead);
        c.p + c.n * lift
    };
    // (pivot x, elbow x, shoe x, blade from, blade to), and how far up the glass the blade lies
    for (pivot, elbow, shoe, from, to, up) in [(0.500, 0.385, 0.105, 0.300, -0.330, -0.034), (0.020, -0.110, -0.400, -0.160, -0.640, -0.028)] {
        // Spindle with its cap nut.
        let p = at(pivot, 0.030, 0.0);
        let n = glass.on(p).n;
        lathe(m, s, axis(p - n * 0.004, n), &fillet(&[(v2(0.0190, 0.0), 0.0), (v2(0.0165, 0.0120), 0.002), (v2(0.0135, 0.0130), 0.001), (v2(0.0120, 0.0250), 0.003), (v2(0.0, 0.0260), 0.0)], 3, false), 32);
        // Arm: a link that rises from the spindle, a hinge, then a broad flat box down to the slotted
        // shoe over the blade. The glass looks up more steeply than the cowl before it, so the arm turns
        // evenly from one to the other; following the surface under it would wring it at the edge.
        let shoe_n = glass.on(at(shoe, up, 0.0)).n;
        let ease = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        let looks = |x: f32| n.lerp(shoe_n, ease((x - pivot) / (elbow + (shoe - elbow) * 0.45 - pivot))).normalize();
        let over = |x: f32, ahead: f32, lift: f32| at(x, ahead, 0.0) + looks(x) * lift;
        let path = [over(pivot, 0.030, 0.016), over(pivot + (elbow - pivot) * 0.5, 0.020, 0.024), over(elbow, 0.004, 0.026), over(elbow + (shoe - elbow) * 0.45, -0.012, 0.027), over(shoe, up, 0.026)];
        let line = spline(&path, 7);
        let k = line.len() - 1;
        let hinge = 9;
        let across = |i: usize| {
            let d = (line[(i + 1).min(k)] - line[i.saturating_sub(1)]).normalize();
            let n = looks(line[i].x);
            let w = n.cross(d).normalize();
            (d, w, d.cross(w))
        };
        let half = |i: usize| -> f32 { if i < hinge { mix(0.0112, 0.0100, i as f32 / hinge as f32) } else { mix(0.0140, 0.0108, ((i - hinge) as f32 / (k - hinge) as f32).powf(1.5)) } };
        for (from, to, deep) in [(0, hinge, 0.0), (hinge, k, 0.0014)] {
            let rows: Vec<Vec<Vec3>> = (from..=to)
                .map(|i| {
                    let (d, w, n) = across(i);
                    // Half a millimetre of air in the hinge.
                    let p = line[i] + d * if i != hinge { 0.0 } else if from == 0 { -0.0006 } else { 0.0006 };
                    let h = if from == 0 && i == hinge { 0.0100 } else { half(i) };
                    [(-h, -0.0040 - deep), (h, -0.0040 - deep), (h * 0.88, 0.0035 + deep), (h * 0.30, 0.0060 + deep), (-h * 0.88, 0.0045 + deep)].map(|(a, b)| p + w * a + n * b).to_vec()
                })
                .collect();
            solid_rounded(m, s, &rows, Facets { ru: 0.0022, rv: 0.004, step: FINE }, 0.0012);
        }
        let (d, w, n_hinge) = across(hinge);
        pin(m, s.with(M::HardwareBlackOxide), axis(line[hinge] + d * 0.0060 - n_hinge * 0.0012 - w * 0.0152, w), 0.0026, 0.0304, 0.0006, 16);
        // Openings in the shoe, as dark insets on its top.
        for j in 0..4 {
            let i = k - 2 - 3 * j;
            let d = (line[i] - line[i - 1]).normalize();
            let n = across(i).2;
            let f = frame(line[i] - d * 0.006 + n * 0.0052, n, n.cross(d));
            extrude(m, s.with(M::MatteBlackCavity), f, &rounded(&[v2(-0.0130, -0.0042), v2(0.0110, -0.0042), v2(0.0130, 0.0042), v2(-0.0110, 0.0042)], 0.0012, 3), &[], 0.0022, 0.0002);
        }
        // Blade: spoiler, spine and rubber lip that touches the glass.
        let n_blade = 24;
        let blade = |h0: f32, h1: f32, w0: f32, w1: f32| -> Vec<Vec<Vec3>> {
            (0..=n_blade)
                .map(|i| {
                    let t = i as f32 / n_blade as f32;
                    let x = from + (to - from) * t;
                    let end = 1.0 - (2.0 * t - 1.0).abs().powi(8) * 0.45;
                    [(-w0, h0), (w0, h0), (w1, h1 * end), (-w1, h1 * end)].map(|(a, h)| at(x, up + a, h)).to_vec()
                })
                .collect()
        };
        let f = Facets { ru: 0.0010, rv: 0.001, step: BLADE };
        solid_rounded(m, s.with(M::RubberSeal), &blade(0.0003, 0.0080, 0.0012, 0.0022), f, 0.0008);
        solid_rounded(m, s, &blade(0.0076, 0.0190, 0.0085, 0.0042), f, 0.0015);
    }
    // Scuttle ribs across the cowl, and washer jets.
    for x in [-0.250, 0.250] {
        let p = at(x, 0.024, 0.0);
        let n = glass.on(p).n;
        bevel_box(m, s, frame(p + n * 0.003, n, Vec3::Z), Vec3::new(0.022, 0.012, 0.009), 0.002);
        sphere(m, s.with(M::HardwareBlackOxide), axis(p + n * 0.006 - Vec3::Z * 0.0055, n), 0.0022, 12);
    }
    let rib = |ahead: f32| -> Vec<Vec3> { spread(&cage.all("gb0 gb2 gb3"), 14).iter().map(|q| { let c = glass.on(*q + Vec3::Z * ahead); c.p + c.n * 0.0012 }).collect() };
    for side in [1.0f32, -1.0] {
        let r: Vec<Vec3> = rib(0.050).iter().take_while(|p| p.x < 0.52).map(|p| *p * Vec3::new(side, 1.0, 1.0)).collect();
        tube(m, s, &r, 0.0018, 10);
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The dividers of the side windows.
pub fn dividers(m: &mut MeshBuffer, cage: &Anchors, door_side: &Field, static_side: &Field) {
    // Upright bar where the door glass meets the fixed corner glass, and the rear edge of the door glass.
    for sx in [1.0f32, -1.0] {
        let door = if sx > 0.0 { P::DoorL } else { P::DoorR };
        for (names, w, ahead, on, part) in [("dr1 ap2o", 0.0075, 0.0110, static_side, P::GlazingStatic), ("b3 cr2o", 0.0130, 0.0200, door_side, door), ("b3 cr2o", 0.0080, -0.0112, static_side, P::GlazingStatic)] {
            let e = cage.all(names);
            let shift = Vec3::Z * ahead;
            let across = |t: f32| [-1.0f32, -0.4, 0.4, 1.0].map(|q| (q, e[0].lerp(e[1], t) + shift + Vec3::Z * w * q));
            let row = |t: f32| across(t).map(|(q, p)| { let c = on.on(p); (c.p + c.n * (0.0026 - 0.0016 * q * q)) * Vec3::new(sx, 1.0, 1.0) }).to_vec();
            // Up to the roof band. The corner glass runs on under it, the door glass ends there.
            let end = if part == P::GlazingStatic { 0.925 } else { (0..60).map(|i| 1.06 - 0.004 * i as f32).find(|&t| across(t).iter().all(|(_, p)| on.try_on(*p).is_some())).expect("the bar lies on the glass") - 0.008 };
            // Down to the border of the fixed window.
            let from = if ahead < 0.0 { 0.022 } else { 0.03 };
            let mut rows: Vec<Vec<Vec3>> = (0..=16).map(|i| row(from + (end - from) * i as f32 / 16.0)).collect();
            if part != P::GlazingStatic {
                // Straight on over the bevel of the glass.
                let on = rows[16].iter().zip(&rows[15]).map(|(a, b)| *a + (*a - *b).normalize() * 0.0024).collect();
                rows.push(on);
            }
            sheet(m, Surf::new(M::SatinBlackPlastic, part), &rows, Facets { ru: 0.002, rv: 0.001, step: BLADE }, 0.0014, Vec3::X * sx);
        }
    }
}
