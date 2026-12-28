//! Tail lamps behind the shell's lens: housing, a black mask, three ridged Y light guides sunk into
//! it, deep trays with amber ribs and red reflectors, reversing lamp.
use super::super::solid::both;
use super::super::trace::Trace;
use super::kit::*;
use crate::hardware::{area, offset, Surf};
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::{MaterialId as M, PartId as P};

/// The cells of the reversing lamp look like `LampCell` and need a number of their own, because the page lights them while
/// reverse is in. No other part of the car has this one; `define_material` in bsdf_materials.wgsl gives it its look.
const REVERSING: M = M::TestChrome;
const LAMP: Surf = Surf::new(M::LampReflectorDark, P::LampStatic);

/// Depths behind the lens, metres.
const RIM: f32 = -0.0055;
const FLOOR: f32 = -0.0520;
const SEAL: f32 = 0.0030;
const SEAL_REACH: f32 = 0.0060;
/// Black mask in front of everything, and the floor of the trays that open in it.
const MASK: (f32, f32) = (-0.0190, -0.0095);
const TRAY: f32 = -0.0360;
const TRAY_NARROW: f32 = 0.0034;
/// Light guide: body, height of its edges and of the ridge along its middle.
const GUIDE: (f32, f32) = (-0.0300, -0.0180);
const EDGE: f32 = -0.0165;
const RIDGE: f32 = -0.0125;
/// Half width of a light guide, and the air round it in the mask.
const GUIDE_HALF: f32 = 0.0068;
const GUIDE_AIR: f32 = 0.0014;
/// Prisms across a light guide: pitch and lit width; half width of the bright line along the ridge.
const PRISM: (f32, f32) = (0.0026, 0.0013);
const CORE: f32 = 0.0009;
/// Upright amber ribs: pitch, width, height over the tray's floor.
const RIB: (f32, f32, f32) = (0.0046, 0.0009, 0.0050);
/// Row of diodes under the upper edge of an amber tray: pitch, size, height over the floor.
const DIODE: (f32, f32, f32) = (0.0036, 0.0018, 0.0130);
const FLUTE: f32 = 0.0034;
const FLUTE_GAP: f32 = 0.00012;
const FLUTE_HIGH: f32 = 0.0040;
const PILLOW: f32 = 0.0048;
const SHORT: f32 = 0.0012;

/// Junction, outer tip, upper tip, lower tip of each Y as (x, y) in the photographs.
const YS: [[(f32, f32); 4]; 3] = [
    [(0.787, 0.7375), (0.850, 0.7325), (0.766, 0.7630), (0.768, 0.7080)],
    [(0.663, 0.7380), (0.752, 0.7325), (0.645, 0.7705), (0.645, 0.7060)],
    [(0.552, 0.7430), (0.635, 0.7375), (0.533, 0.7750), (0.530, 0.7060)],
];
const AMBER: [[(f32, f32); 4]; 3] = [
    [(0.846, 0.7450), (0.836, 0.7635), (0.784, 0.7620), (0.795, 0.7470)],
    [(0.746, 0.7450), (0.738, 0.7675), (0.664, 0.7705), (0.678, 0.7490)],
    [(0.628, 0.7500), (0.620, 0.7730), (0.552, 0.7765), (0.566, 0.7540)],
];
const RED: [[(f32, f32); 4]; 3] = [
    [(0.848, 0.7220), (0.850, 0.7045), (0.783, 0.7045), (0.795, 0.7260)],
    [(0.746, 0.7215), (0.746, 0.7030), (0.660, 0.7030), (0.676, 0.7265)],
    [(0.628, 0.7265), (0.626, 0.7030), (0.545, 0.7030), (0.563, 0.7310)],
];
/// The lamp's slanted edge cuts the outermost arm. How far inside that edge the opening in the mask, the guide and its
/// bright line end; the other lights stay `INSET` away from it. With the bevels, 0.0036 for the opening is the mask's own edge.
const INSET: f32 = 0.0060;
const CUT: [f32; 3] = [0.0040, 0.0052, 0.0050];
/// The fender's flange runs diagonally into the lamp behind that edge. The cut arm climbs over it: from here to there
/// before its end its body and the feet of its ribs rise to these heights.
const CLIMB: (f32, f32) = (0.0170, 0.0095);
const CLIMB_TOP: (f32, f32) = (-0.0127, -0.0120);
const REVERSE: [(f32, f32); 6] = [(0.514, 0.7760), (0.472, 0.7800), (0.479, 0.7605), (0.463, 0.7400), (0.508, 0.7270), (0.524, 0.7580)];
const INNER: [(f32, f32); 4] = [(0.462, 0.7810), (0.392, 0.7860), (0.420, 0.7640), (0.468, 0.7620)];

/// Places a point of the photographed lamp inside the cage's lens opening.
struct Lens {
    top: Vec<(f32, f32)>,
    bottom: Vec<(f32, f32)>,
    inner: f32,
    outer: f32,
}

impl Lens {
    fn new(c: &Anchors) -> Lens {
        let q = |names: &[&str]| names.iter().map(|n| c.at(n)).map(|v| (v.x, v.y)).collect::<Vec<_>>();
        Lens { top: q(&["lt", "lm", "lm2", "tlA"]), bottom: q(&["li", "li2", "lx", "tl2"]), inner: c.at("lt").x, outer: 0.5 * (c.at("tlA").x + c.at("tl2").x) }
    }
    fn at(&self, (x, y): (f32, f32)) -> Vec2 {
        let line = |q: &[(f32, f32)], x: f32| {
            let i = (1..q.len() - 1).find(|&i| x < q[i].0).unwrap_or(q.len() - 1);
            q[i - 1].1 + (q[i].1 - q[i - 1].1) * (x - q[i - 1].0) / (q[i].0 - q[i - 1].0)
        };
        let s = (x - 0.361) / (0.850 - 0.361);
        let top = 0.787 + (0.774 - 0.787) * s;
        let low = if x < 0.528 { 0.760 + (0.6955 - 0.760) * (x - 0.361) / (0.528 - 0.361) } else { 0.6955 };
        let v = (y - low) / (top - low);
        let cx = self.inner + (self.outer - self.inner) * s;
        let (a, b) = (line(&self.bottom, cx), line(&self.top, cx));
        v2(-cx, a + (b - a) * v)
    }
    fn all(&self, q: &[(f32, f32)]) -> Vec<Vec2> {
        ccw(q.iter().map(|c| self.at(*c)).collect())
    }
}

pub fn build(m: &mut MeshBuffer, body: &Trace, cage: &Anchors) {
    both(m, P::LampStatic, |m| lamp(m, body, cage));
}

fn lamp(m: &mut MeshBuffer, body: &Trace, cage: &Anchors) {
    let rim = ccw(cage.all(["tlA", "lm2", "lm", "lt", "li", "li2", "lx", "tl2"]).iter().map(|q| v2(-q.x, q.y)).collect());
    let centre = rim.iter().copied().sum::<Vec2>() / rim.len() as f32;
    let samples: Vec<Vec2> = dense(&rim, 0.05).iter().flat_map(|q| [0.14, 0.5].map(|t| q.lerp(centre, t))).collect();
    let glass = Patch::on(body, from_behind(), 3.2, &samples);
    pan(m, LAMP, LAMP, &glass, &offset(&rim, -0.0008), (RIM, FLOOR), 0.0040);
    // Seal between the lens and the housing: starts inside the lens's own flange.
    let behind = from_behind();
    let edge = dense(&rim, 0.012);
    let back = behind.transform_vector3(Vec3::Z);
    let outer: Vec<Vec3> = edge
        .iter()
        .map(|q| {
            let inner = *q + (centre - *q).normalize() * 0.0060;
            // A ray through the gap beside the lens lands far ahead: the lens's own surface counts there.
            let (hit, lens) = (body.along(behind.transform_point3(inner.extend(3.2)), -back).z, glass.map(inner.extend(0.0)).z);
            let z = if (hit - lens).abs() < SEAL_REACH { hit } else { lens };
            behind.transform_point3(q.extend(0.0)).with_z(z) - back * SEAL
        })
        .collect();
    let end: Vec<Vec3> = edge.iter().map(|q| glass.map((*q + (centre - *q).normalize() * 0.0012).extend(RIM - 0.0080))).collect();
    tunnel(m, LAMP.with(M::RubberSeal), &outer, &end);

    let lens = Lens::new(cage);
    // Everything stays inside the housing.
    let inside = |q: Vec<Vec2>| within(q, &offset(&rim, -INSET));
    // `cut` counts for the outermost arm alone: it reaches beyond the edge and is cut there.
    let star = |y: &[(f32, f32); 4], half: f32, longer: f32, cut: f32| {
        let [j, a, b, c] = y.map(|q| lens.at(q));
        let tip = |t: Vec2, by: f32| t + (t - j).normalize() * by;
        let last = y == &YS[0];
        let whole = tripod(j, [tip(a, if last { 0.010 } else { longer }), tip(b, longer), tip(c, longer)], half);
        within(whole, &offset(&rim, -if last { cut } else { INSET }))
    };
    let trays = |q: &[[(f32, f32); 4]; 3]| q.iter().map(|q| inside(lens.all(q))).collect::<Vec<_>>();
    let (amber, red, reverse) = (trays(&AMBER), trays(&RED), lens.all(&REVERSE));

    // Mask with an opening for every light.
    let mut openings: Vec<Vec<Vec2>> = YS.iter().map(|y| star(y, GUIDE_HALF + GUIDE_AIR, GUIDE_AIR, CUT[0])).collect();
    openings.extend(amber.iter().chain(&red).cloned());
    openings.push(reverse.clone());
    let gloss = LAMP.with(M::GlossBlack);
    relief(m, gloss, &glass, &offset(&rim, -0.0018), &openings, MASK, 0.0009);
    relief(m, gloss, &glass, &lens.all(&INNER), &[], (MASK.1 - 0.0010, MASK.1 + 0.0022), 0.0010);

    for y in &YS {
        guide(m, &glass, y.map(|q| lens.at(q)), &star(y, GUIDE_HALF, 0.0, CUT[1]), &star(y, CORE, -0.0024, CUT[2]), y == &YS[0]);
    }
    for q in amber.iter().chain(&red).chain([&reverse]) {
        pan(m, LAMP, LAMP.with(M::GlossBlack), &glass, &offset(q, 0.0002), (MASK.0 + 0.0015, TRAY), TRAY_NARROW);
    }
    for q in &amber {
        let floor = offset(q, -TRAY_NARROW);
        bars(m, LAMP.with(M::IndicatorAmber), &glass, &floor, (RIB.0, RIB.1), (TRAY - 0.0010, TRAY + RIB.2), 0.0004);
        diodes(m, &glass, &floor);
    }
    for q in &red {
        let floor = offset(q, -TRAY_NARROW + 0.0008);
        bars(m, LAMP.with(M::AnodizedRed), &glass, &floor, (FLUTE, FLUTE - 2.0 * FLUTE_GAP), (TRAY - 0.0010, TRAY + FLUTE_HIGH), 0.0009);
    }
    pillows(m, &glass, &offset(&reverse, -TRAY_NARROW));
}

/// Light guide with a roof-shaped face: a red body, lit prisms that climb from both edges to the
/// ridge, and a bright line along it. The first arm may be `cut` by the lamp's edge.
fn guide(m: &mut MeshBuffer, glass: &Patch, [j, a, b, c]: [Vec2; 4], body: &[Vec2], core: &[Vec2], cut: bool) {
    let lit = LAMP.with(M::TailEmitterRed);
    let first = m.vertices.len();
    relief(m, LAMP.with(M::AnodizedRed), glass, body, &[], GUIDE, 0.0008);
    relief(m, LAMP.with(M::AnodizedRed), glass, &offset(core, 0.0008), &[], (GUIDE.1 - 0.0010, RIDGE - 0.0002), 0.0003);
    relief(m, lit, glass, core, &[], (RIDGE - 0.0012, RIDGE + 0.0008), 0.0004);
    for tip in [a, b, c] {
        let (d, long) = ((tip - j).normalize(), tip.distance(j));
        // Prisms start where the three arms part.
        let from = GUIDE_HALF * 1.1;
        // How far the body reaches at a distance from the arm's middle line, and how far it has climbed there.
        let end = |off: f32| {
            let o = j + d.perp() * off;
            (0..body.len())
                .filter_map(|i| {
                    let (p, q) = (body[i] - o, body[(i + 1) % body.len()] - o);
                    let (a, b) = (d.perp_dot(p), d.perp_dot(q));
                    (a * b <= 0.0 && a != b).then(|| p.lerp(q, a / (a - b)).dot(d))
                })
                .fold(0.0, f32::max)
        };
        let climb = |along: f32, off: f32| if cut && tip == a { smooth((along - end(off) + CLIMB.0) / (CLIMB.0 - CLIMB.1)) } else { 0.0 };
        if cut && tip == a {
            let h = GUIDE_HALF - 0.0003;
            let rings = (0..=8)
                .map(|k| {
                    let at = |side: f32, top: bool| {
                        let long = end(side * h) - 0.0002;
                        let s = long - CLIMB.0 * (1.0 - k as f32 / 8.0);
                        let up = climb(s, side * h);
                        let z = if top { GUIDE.1 - 0.0004 + (CLIMB_TOP.0 - GUIDE.1 + 0.0004) * up } else { GUIDE.0 };
                        // Wider as it climbs: seen from above, what stands higher moves away from the opening's upper edge.
                        glass.map((j + d * s + d.perp() * side * (h + 0.0012 * up)).extend(z))
                    };
                    vec![at(-1.0, false), at(1.0, false), at(1.0, true), at(-1.0, true)]
                })
                .collect();
            skin(m, LAMP.with(M::AnodizedRed), rings, (true, true));
        }
        for k in 0..((long - from - 0.0008) / PRISM.0) as usize {
            let c = j + d * (from + PRISM.0 * (k as f32 + 0.5));
            for side in [-1.0, 1.0] {
                let (u, low, high) = (d * PRISM.1 * 0.5, d.perp() * side * (GUIDE_HALF - 0.0007), d.perp() * side * (CORE + 0.0010));
                let foot = [c - u + high, c + u + high, c + u + low, c - u + low];
                if area(&within(ccw(foot.to_vec()), body)).abs() < 0.98 * area(&foot).abs() {
                    continue;
                }
                let up = climb((c - j).dot(d), side * GUIDE_HALF * 0.9);
                let edge = EDGE + (CLIMB_TOP.1 - EDGE) * up;
                let ridge = RIDGE.max(edge + 0.0002);
                let face = |w: Vec2, z: f32| -> Vec<Vec3> {
                    let base = GUIDE.1 - 0.0008;
                    [(c - u + w).extend(base), (c + u + w).extend(base), (c + u * 0.6 + w).extend(z), (c - u * 0.6 + w).extend(z)].map(|q| glass.map(q)).to_vec()
                };
                skin(m, lit, vec![face(low, edge), face(high, ridge)], (true, true));
            }
        }
    }
    // The shader lights the arms by diodes: its coordinates are metres from the fork along the
    // nearest arm, and metres off that arm's middle line.
    let seen_from = from_behind().inverse();
    for v in m.vertices[first..].iter_mut().filter(|v| v.material() == M::TailEmitterRed as u32) {
        let q = seen_from.transform_point3(v.pos()).truncate() - j;
        let arm = |tip: Vec2| {
            let d = (tip - j).normalize();
            let along = q.dot(d).clamp(0.0, tip.distance(j));
            v2(along, (q - d * along).length())
        };
        v.uv = [a, b, c].map(arm).into_iter().min_by(|x, y| x.y.total_cmp(&y.y)).unwrap().to_array();
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Clip a simple polygon by each edge of a convex border.
fn within(q: Vec<Vec2>, border: &[Vec2]) -> Vec<Vec2> {
    // The lens is convex but for a slight dip along its top; the hull of the border is close enough.
    let hull = crate::hardware::hull(&border.iter().map(|c| (*c, 1e-5)).collect::<Vec<_>>(), 4);
    let mut q = meet(&q, &hull);
    // Edges shorter than a bevel would fold over.
    q.dedup_by(|a, b| a.distance(*b) < SHORT);
    while q.len() > 2 && q[0].distance(q[q.len() - 1]) < SHORT {
        q.pop();
    }
    q
}

/// Upright bars side by side over a convex floor: (pitch, width).
fn bars(m: &mut MeshBuffer, s: Surf, glass: &Patch, q: &[Vec2], (pitch, wide): (f32, f32), z: (f32, f32), bevel: f32) {
    let (lo, hi) = q.iter().fold((f32::MAX, f32::MIN), |(a, b), c| (a.min(c.x), b.max(c.x)));
    let n = ((hi - lo) / pitch).round().max(1.0) as usize;
    let w = (hi - lo) / n as f32;
    for i in 0..n {
        let x = lo + w * (i as f32 + 0.5);
        let (a, b) = (x - wide * 0.5, x + wide * 0.5);
        let strip = half(&half(q, v2(a, 1.0), v2(a, 0.0)), v2(b, 0.0), v2(b, 1.0));
        if strip.len() > 2 && area(&strip) > wide * 0.0020 {
            relief(m, s, glass, &strip, &[], z, bevel);
        }
    }
}

/// Row of amber diodes on a dark ledge along the longest upper edge of a tray.
fn diodes(m: &mut MeshBuffer, glass: &Patch, q: &[Vec2]) {
    let edge = |i: usize| (q[i], q[(i + 1) % q.len()]);
    let high = |i: usize| edge(i).0.y + edge(i).1.y;
    let long = (0..q.len()).filter(|&i| edge(i).0.distance(edge(i).1) > 0.030).max_by(|&i, &j| high(i).total_cmp(&high(j)));
    let Some((a, b)) = long.map(edge) else { return };
    let (d, long) = ((b - a).normalize(), a.distance(b));
    // Counter-clockwise outline: its inside lies to the left.
    let into = d.perp();
    let ledge = |s: f32, w: (f32, f32)| vec![a + d * s + into * w.0, b - d * s + into * w.0, b - d * s + into * w.1, a + d * s + into * w.1];
    let (_, size, up) = DIODE;
    relief(m, LAMP.with(M::SatinBlackPlastic), glass, &ccw(ledge(0.0030, (-0.0006, 0.0034))), &[], (TRAY - 0.0010, TRAY + up - 0.0008), 0.0004);
    let n = ((long - 0.0100) / DIODE.0) as usize;
    for k in 0..n {
        let c = a + d * (long * 0.5 + DIODE.0 * (k as f32 - 0.5 * (n as f32 - 1.0))) + into * 0.0016;
        let (u, v) = (d * size * 0.5, into * size * 0.4);
        relief(m, LAMP.with(M::IndicatorAmber), glass, &ccw(vec![c - u - v, c + u - v, c + u + v, c - u + v]), &[], (TRAY + up - 0.0016, TRAY + up), 0.0003);
    }
}

/// Small square pillows that scatter the reversing light, over the two arms of its chevron.
fn pillows(m: &mut MeshBuffer, glass: &Patch, q: &[Vec2]) {
    let (lo, hi) = q.iter().fold((Vec2::MAX, Vec2::MIN), |(l, u), c| (l.min(*c), u.max(*c)));
    let n = ((hi - lo) / PILLOW).ceil();
    let h = PILLOW * 0.5 - 0.0001;
    // The chevron bends at its reflex corner: a level cut there leaves two convex arms.
    let bend = (0..q.len()).map(|i| (q[(i + q.len() - 1) % q.len()], q[i], q[(i + 1) % q.len()])).find(|(a, b, c)| (*b - *a).perp_dot(*c - *b) < 0.0).unwrap().1.y;
    for k in 0..(n.x * n.y) as usize {
        let c = lo + v2((k % n.x as usize) as f32 + 0.5, (k / n.x as usize) as f32 + 0.5) * PILLOW;
        let square = [v2(-h, -h), v2(h, -h), v2(h, h), v2(-h, h)].map(|e| c + e);
        for up in [1.0, -1.0] {
            let arm = half(q, v2(-up, bend), v2(up, bend));
            let part = meet(&square, &arm);
            if part.len() > 2 && area(&part) > 0.15 * PILLOW * PILLOW {
                relief(m, LAMP.with(REVERSING), glass, &part, &[], (TRAY - 0.0010, TRAY + 0.0030), 0.0012);
            }
        }
    }
}

/// Three bars of half width `w` from `j` to the tips, joined with mitred inner corners.
fn tripod(j: Vec2, tips: [Vec2; 3], w: f32) -> Vec<Vec2> {
    let mut tips = tips.to_vec();
    tips.sort_by(|a, b| (*a - j).to_angle().total_cmp(&(*b - j).to_angle()));
    let mut out = vec![];
    for i in 0..3 {
        let (d, e) = ((tips[i] - j).normalize(), (tips[(i + 1) % 3] - j).normalize());
        out.push(tips[i] - d.perp() * w);
        out.push(tips[i] + d.perp() * w);
        // Left side of this bar meets the right side of the next one.
        let (a, b) = (j + d.perp() * w, j - e.perp() * w);
        let den = d.perp_dot(e);
        out.push(if den.abs() < 0.05 { (a + b) * 0.5 } else { a + d * ((b - a).perp_dot(e) / den) });
    }
    out
}
