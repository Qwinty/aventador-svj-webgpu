//! Tread of the P Zero Corsa PZC4, cut into the rubber.
//!
//! Measured on a photograph of a 355/25 ZR21 PZC4 seen square to the tread (an unpublished file), the
//! front after Pirelli's picture of a narrow one. Across the tread a place is `q`, the share of half the width, outside
//! positive; round it a place is a share of the pitch. The 39 pitches differ in length, as counted on the wall of an SVJ's
//! front tyre: the slots of a real tyre are never evenly spaced, or it would whine.
//!
//! The tread is made of ribs between the grooves. Each rib is a stack of rings; a ring knows where every slot opens at its
//! place, and the land between two slots is sewn to the land of the next ring. So slots may lie at any angle, end round
//! or run into a groove, and nothing overlaps or gapes.
use super::super::Spec;
use super::{Section, SLOT_END};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{FRAC_PI_2, TAU};
use glam::{Vec2, Vec3};

/// Lengths of the pitches in the order they follow each other clockwise, in pixels of the unrolled photograph.
const PITCHES: [u16; 39] = [
    195, 190, 180, 185, 205, 210, 175, 175, 220, 193, 182, 205, 223, 212, 175, 182, 175, 185, 218, 195, 200, 185, 230, 205, 240, 205, 175, 185, 205, 245, 215,
    185, 215, 240, 200, 175, 190, 230, 195,
];
/// Width of the rounded edge of slots and grooves.
const EDGE: f32 = 0.00045;
/// How far the foot of a groove's wall stands out from its edge.
const BANK: f32 = 0.0007;
/// Length over which a sipe thins out.
const TAPER: f32 = 0.0016;
/// Land is divided this many times per pitch, so that it follows the round of the tyre.
const PER_PITCH: usize = 3;
pub const WEAR_MARKS: usize = 8;

#[derive(Clone, Copy, PartialEq)]
enum End {
    /// Runs into a groove.
    Open,
    Round,
    /// A sipe that thins out.
    Point,
}

/// One slot or sipe of the pattern, from `a` to `b` across the tread (metres along the section, outside positive).
struct Cut {
    a: f32,
    b: f32,
    ends: [End; 2],
    /// Half the width at both ends.
    half: [f32; 2],
    depth: f32,
    /// Place round the tyre at `a`, as a share of the pitch.
    phase: f32,
    /// Way round the tyre (metres) at places across it, measured from `phase`.
    path: Vec<Vec2>,
}

impl Cut {
    fn along(&self, s: f32) -> f32 {
        let p = &self.path;
        let i = p.partition_point(|k| k.x <= s).clamp(1, p.len() - 1);
        let (a, b) = (p[i - 1], p[i]);
        a.y + (b.y - a.y) * ((s - a.x) / (b.x - a.x)).clamp(0.0, 1.0)
    }

    /// Half the opening at `s`, widened by `grow`.
    fn open(&self, s: f32, grow: f32) -> f32 {
        let t = ((s - self.a) / (self.b - self.a)).clamp(0.0, 1.0);
        let h = self.half[0] + (self.half[1] - self.half[0]) * t + grow;
        let share = |end: End, inside: f32| match end {
            End::Open => 1.0,
            End::Round => {
                let t = ((inside + grow) / h).clamp(0.0, 1.0);
                (t * (2.0 - t)).max(0.0).sqrt()
            }
            End::Point => (inside / TAPER).clamp(0.0, 1.0),
        };
        h * share(self.ends[0], s - self.a) * share(self.ends[1], self.b - s)
    }

    /// Places across the tread where a ring is needed.
    fn rings(&self, out: &mut Vec<f32>) {
        for (end, at, way, h) in [(self.ends[0], self.a, 1.0, self.half[0]), (self.ends[1], self.b, -1.0, self.half[1])] {
            match end {
                End::Open => {}
                End::Round => out.extend([-EDGE, 0.0, 0.14 * h, 0.5 * h, h].map(|d| at + way * d)),
                End::Point => out.extend([at, at + way * TAPER]),
            }
        }
        out.extend(self.path[1..self.path.len() - 1].iter().map(|p| p.x));
    }
}

struct Groove {
    /// Centre along the section, half the width, depth.
    s: f32,
    half: f32,
    depth: f32,
}

/// Way of a slot that turns at `k`, in a bow rather than at a corner.
fn bow(a: Vec2, k: Vec2, b: Vec2) -> Vec<Vec2> {
    let near = |to: Vec2| k + (to - k) * (0.009 / (to.x - k.x).abs()).min(0.8);
    let (from, to) = (near(a), near(b));
    let mut path = vec![a];
    path.extend((0..=3).map(|i| {
        let t = i as f32 / 3.0;
        from.lerp(k, t).lerp(k.lerp(to, t), t)
    }));
    path.push(b);
    path
}

/// The slots of all ribs, inside to outside, and the grooves between them.
fn pattern(spec: &Spec, sec: &Section) -> (Vec<Vec<Cut>>, Vec<Groove>) {
    use End::*;
    let w = spec.tyre_half;
    let wide = w > 0.15;
    let at = |q: f32| sec.s_at_z(q * w);
    let sizes = if wide {
        [(-0.508, 0.0054, 0.0058), (-0.194, 0.0084, 0.0060), (0.218, 0.0056, 0.0058), (0.509, 0.0010, 0.0046)]
    } else {
        [(-0.505, 0.0050, 0.0058), (-0.195, 0.0066, 0.0060), (0.215, 0.0052, 0.0058), (0.490, 0.0009, 0.0046)]
    };
    let grooves: Vec<Groove> = sizes.iter().map(|&(q, half, depth)| Groove { s: at(q), half, depth }).collect();
    let side = |i: usize, outer: bool| grooves[i].s + if outer { grooves[i].half } else { -grooves[i].half };
    // Straight sipe between two places; `way` is how far it runs round the tyre from `a` to `b`.
    let sipe = |a: f32, b: f32, ends: [End; 2], phase: f32, way: f32, half: f32| Cut {
        a,
        b,
        ends,
        half: [half; 2],
        depth: 0.0042,
        phase,
        path: vec![v2(a, 0.0), v2(b, way)],
    };
    let edge = sec.edge();
    let last = sec.s_at_r(spec.flange_r() + SLOT_END * (spec.tyre_r - spec.flange_r()));

    // Inside shoulder: two slots a pitch, round towards the middle, running over the edge.
    let inner = |phase: f32| {
        let (a, b) = (-last, at(-0.62));
        let path = bow(v2(a, 0.0), v2(-edge, -0.0010), v2(b, -0.0078));
        Cut { a, b, ends: [Round, Round], half: [0.0017, 0.0021], depth: 0.0050, phase: phase + 0.13, path }
    };
    // Rib beside it: sipes from both sides, by turns.
    let second = if wide {
        vec![
            sipe(side(0, true), side(1, false), [Open, Open], 0.52, -0.0138, 0.00055),
            sipe(at(-0.394), side(1, false), [Point, Open], 0.84, 0.0104, 0.00055),
        ]
    } else {
        vec![
            sipe(side(0, true), at(-0.31), [Open, Point], 0.52, -0.0066, 0.00055),
            sipe(at(-0.385), side(1, false), [Point, Open], 0.84, 0.0056, 0.00055),
        ]
    };
    // Middle rib: solid but for sipes that stop half way.
    let middle = if wide {
        vec![
            sipe(side(1, true), at(0.14), [Open, Point], 0.12, 0.0172, 0.00060),
            sipe(side(1, true), at(-0.06), [Open, Point], 0.58, 0.0058, 0.00060),
            sipe(at(0.023), side(2, false), [Point, Open], 0.90, -0.0100, 0.00055),
        ]
    } else {
        vec![
            sipe(side(1, true), at(0.015), [Open, Point], 0.12, 0.0074, 0.00060),
            sipe(side(1, true), at(-0.06), [Open, Point], 0.58, 0.0034, 0.00060),
        ]
    };
    // The big slot of the outside block crosses the thin line and ends round on the wall.
    let (start, end) = (at(0.357), last);
    let way = |s: f32| {
        if s < edge { -0.0110 * (s - start) / (edge - start) } else { -0.0110 + 0.0040 * (s - edge) / (end - edge) }
    };
    let outer = |a: f32, b: f32, ends: [End; 2], half: [f32; 2]| {
        let (from, to) = (v2(a, way(a)), v2(b, way(b)));
        let path = if b > edge { bow(from, v2(edge, way(edge)), to) } else { vec![from, to] };
        Cut { a, b, ends, half, depth: 0.0045, phase: 0.0, path }
    };
    let fourth = vec![
        sipe(side(2, true), at(0.45), [Open, Point], 0.553, -0.0036, 0.00080),
        outer(start, side(3, false), [Round, Open], [0.0022, 0.0021]),
    ];
    let short = at(0.90);
    let outside = vec![
        outer(side(3, true), end, [Open, Round], [0.0019, 0.0024]),
        // Between two big ones a short slot over the edge.
        Cut { a: short, b: end, ends: [Point, Round], half: [0.0008, 0.0013], depth: 0.0036, phase: 0.30, path: vec![v2(short, 0.0), v2(end, 0.0030)] },
    ];
    (vec![vec![inner(0.145), inner(0.645)], second, middle, fourth, outside], grooves)
}

/// Beginning and length of every pitch, in metres round the tread, and the whole way round.
fn pitches(spec: &Spec) -> (Vec<Vec2>, f32) {
    let round = TAU * spec.tyre_r;
    let total: u32 = PITCHES.iter().map(|&p| p as u32).sum();
    let mut u = 0.0;
    // Clockwise seen from outside is backwards here.
    let starts = PITCHES
        .iter()
        .rev()
        .map(|&p| {
            let len = p as f32 / total as f32 * round;
            u += len;
            v2(u - len, len)
        })
        .collect();
    (starts, round)
}

/// Angle, clockwise from the top, of every slot where it ends on the outside wall, and whether it is a big one.
pub fn slot_ends(spec: &Spec, sec: &Section) -> Vec<(f32, bool)> {
    let (ribs, _) = pattern(spec, sec);
    let (starts, _) = pitches(spec);
    let turn = |u: f32| FRAC_PI_2 - u / spec.tyre_r;
    let outside = &ribs[4];
    starts.iter().flat_map(|p| outside.iter().enumerate().map(move |(i, c)| (turn(p.x + c.phase * p.y + c.along(c.b)), i == 0))).collect()
}

/// A place on a ring: way round the tyre and vertex.
type Point = (f32, u32);

/// Opening of one slot at one ring: edges on the land, and the vertices of rounded edge, wall and floor on both sides.
#[derive(Clone, Copy)]
struct Mouth {
    land: [Point; 2],
    bevel: [Point; 2],
    foot: [u32; 2],
    floor: [u32; 2],
}

impl Mouth {
    fn shut(&self) -> bool {
        self.land[0].1 == self.land[1].1
    }
}

struct Ring {
    s: f32,
    /// Depth of the land: not 0 only on the rounded edge of a groove.
    drop: f32,
    /// Sorted; three turns, so that a stretch across the start is found too.
    points: Vec<Point>,
    mouths: Vec<Option<Mouth>>,
}

impl Ring {
    /// The points from one to another, both included.
    fn stretch(&self, from: Point, to: Point) -> Vec<Point> {
        let mut row = vec![from];
        let k = self.points.partition_point(|p| p.0 <= from.0 + 1e-6);
        row.extend(self.points[k..].iter().take_while(|p| p.0 < to.0 - 1e-6).filter(|p| p.1 != from.1 && p.1 != to.1));
        row.push(to);
        row
    }
}

struct Tread<'a> {
    m: &'a mut MeshBuffer,
    surf: Surf,
    sec: &'a Section,
    r: f32,
    round: f32,
}

impl Tread<'_> {
    /// `normal` is given as (round the tyre, along the section, out).
    fn put(&mut self, u: f32, s: f32, depth: f32, normal: Vec3) -> u32 {
        let (p, n) = self.sec.at(s);
        let q = p - n * depth;
        let (sn, cs) = (u.rem_euclid(self.round) / self.r).sin_cos();
        let out = Vec3::new(n.x * cs, n.x * sn, n.y);
        let round = Vec3::new(-sn, cs, 0.0);
        let along = Vec3::new(-n.y * cs, -n.y * sn, n.x);
        let normal = (round * normal.x + along * normal.y + out * normal.z).normalize();
        let tangent = (round - normal * normal.dot(round)).try_normalize().unwrap_or(along);
        // For the shader: how deep below the tread, and how far inside its edge.
        let uv = v2(depth, self.sec.edge() - s.abs());
        self.m.vertex(Vec3::new(q.x * cs, q.x * sn, q.y), normal, tangent, uv, self.surf.mat, self.surf.part)
    }

    /// Triangle, unless two of its corners are one place.
    fn tri(&mut self, t: [u32; 3]) {
        let p = t.map(|i| self.m.vertices[i as usize].pos());
        if p[0] != p[1] && p[1] != p[2] && p[0] != p[2] {
            self.m.tri(t[0], t[1], t[2]);
        }
    }

    /// Sews two rows of points together; both run the same way, `b` further along the section.
    fn sew(&mut self, a: &[Point], b: &[Point]) {
        let (mut i, mut k) = (0, 0);
        while i + 1 < a.len() || k + 1 < b.len() {
            if k + 1 >= b.len() || (i + 1 < a.len() && a[i + 1].0 + a[i].0 <= b[k + 1].0 + b[k].0) {
                self.tri([a[i].1, a[i + 1].1, b[k].1]);
                i += 1;
            } else {
                self.tri([a[i].1, b[k + 1].1, b[k].1]);
                k += 1;
            }
        }
    }

    fn mouth(&mut self, c: &Cut, u: f32, s: f32, drop: f32, up: Vec3) -> Mouth {
        // A sipe is too thin for the edge of a slot.
        let rim = if c.half[0].max(c.half[1]) < 0.001 { EDGE * 0.4 } else { EDGE };
        let (wide, open) = (c.open(s, rim), c.open(s, 0.0));
        let mut mouth = Mouth { land: [(0.0, 0); 2], bevel: [(0.0, 0); 2], foot: [0; 2], floor: [0; 2] };
        for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let line = |s: f32| c.along(s) + side * c.open(s.clamp(c.a, c.b), 0.0);
            let slope = ((line(s + 2e-4) - line(s - 2e-4)) / 4e-4).clamp(-6.0, 6.0);
            let wall = Vec3::new(-side, side * slope, 0.0).normalize();
            mouth.land[k] = if k == 1 && wide <= 0.0 { mouth.land[0] } else { (u + side * wide, self.put(u + side * wide, s, drop, up)) };
            mouth.bevel[k] = (u + side * open, self.put(u + side * open, s, drop + rim, wall + Vec3::Z * 0.35));
            let foot = u + side * open * 0.88;
            mouth.foot[k] = self.put(foot, s, c.depth, wall + Vec3::Z * 0.12);
            mouth.floor[k] = self.put(foot, s, c.depth, Vec3::Z);
        }
        mouth
    }

    fn ring(&mut self, each: &[(&Cut, f32)], regular: &[f32], s: f32, drop: f32, lean: f32) -> Ring {
        let up = Vec3::new(0.0, lean, 1.0);
        let one = |u: f32, round: f32| u.rem_euclid(round);
        let mut points: Vec<Point> = Vec::new();
        // Stretches without regular points, as centre and half the length.
        let mut taken: Vec<Vec2> = Vec::new();
        let mut mouths = Vec::with_capacity(each.len());
        for &(c, u0) in each {
            if s < c.a - 2.0 * EDGE || s > c.b + 2.0 * EDGE {
                mouths.push(None);
                continue;
            }
            let u = u0 + c.along(s);
            let mouth = self.mouth(c, u, s, drop, up);
            taken.push(v2(one(u, self.round), mouth.land[1].0 - u + 0.0006));
            points.push(mouth.land[0]);
            if !mouth.shut() {
                points.push(mouth.land[1]);
            }
            mouths.push(Some(mouth));
        }
        for &u in regular {
            let free = |t: &Vec2| {
                let d = (u - t.x).abs();
                d.min(self.round - d) > t.y
            };
            if taken.iter().all(free) {
                points.push((u, self.put(u, s, drop, up)));
            }
        }
        for p in &mut points {
            p.0 = one(p.0, self.round);
        }
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        let points = [-self.round, 0.0, self.round].iter().flat_map(|t| points.iter().map(move |p| (p.0 + t, p.1))).collect();
        Ring { s, drop, points, mouths }
    }

    /// The rib between two places along the section. `grooves`: whether one lies on either side.
    fn rib(&mut self, cuts: &[Cut], starts: &[Vec2], from: f32, to: f32, grooves: [bool; 2]) -> [Ring; 2] {
        let (lo, hi) = (from + if grooves[0] { EDGE } else { 0.0 }, to - if grooves[1] { EDGE } else { 0.0 });
        let mut at: Vec<f32> = self.sec.rings(from, to);
        for c in cuts {
            c.rings(&mut at);
        }
        at.retain(|&s| s > lo + 0.0002 && s < hi - 0.0002);
        at.sort_by(f32::total_cmp);
        at.dedup_by(|b, a| *b - *a < 0.0003);
        let mut lines: Vec<Vec3> = std::iter::once(lo).chain(at).chain([hi]).map(|s| Vec3::new(s, 0.0, 0.0)).collect();
        if grooves[0] {
            lines.insert(0, Vec3::new(from, EDGE, -1.0));
        }
        if grooves[1] {
            lines.push(Vec3::new(to, EDGE, 1.0));
        }
        let each: Vec<(&Cut, f32)> = starts.iter().flat_map(|p| cuts.iter().map(move |c| (c, p.x + c.phase * p.y))).collect();
        let regular: Vec<f32> = starts.iter().flat_map(|p| (0..PER_PITCH).map(move |i| p.x + p.y * (i as f32 + 0.4) / PER_PITCH as f32)).collect();
        let rings: Vec<Ring> = lines.iter().map(|l| self.ring(&each, &regular, l.x, l.y, l.z)).collect();
        for pair in rings.windows(2) {
            self.join(&pair[0], &pair[1]);
        }
        let mut rings = rings;
        let end = rings.pop().unwrap();
        [rings.swap_remove(0), end]
    }

    /// Land and slots between two rings.
    fn join(&mut self, a: &Ring, b: &Ring) {
        let both = a.mouths.iter().zip(&b.mouths).filter_map(|(x, y)| Some((x.as_ref()?, y.as_ref()?)));
        let mut open: Vec<(Mouth, Mouth)> = both.filter(|(x, y)| !(x.shut() && y.shut())).map(|(x, y)| (*x, *y)).collect();
        if open.is_empty() {
            let first = a.points[a.points.len() / 3];
            let near = *b.points.iter().min_by(|x, y| (x.0 - first.0).abs().total_cmp(&(y.0 - first.0).abs())).unwrap();
            let turn = |p: Point| (p.0 + self.round, p.1);
            let (row, next) = (a.stretch(first, turn(first)), b.stretch(near, turn(near)));
            self.sew(&row, &next);
            return;
        }
        open.sort_by(|x, y| x.0.land[0].0.total_cmp(&y.0.land[0].0));
        for i in 0..open.len() {
            let (x, y) = open[i];
            let (p, q) = open[(i + 1) % open.len()];
            let t = if i + 1 == open.len() { self.round } else { 0.0 };
            let turn = |p: Point| (p.0 + t, p.1);
            let (row, next) = (a.stretch(x.land[1], turn(p.land[0])), b.stretch(y.land[1], turn(q.land[0])));
            self.sew(&row, &next);
            for [a, b, c, d] in [
                [x.land[0].1, x.bevel[0].1, y.bevel[0].1, y.land[0].1],
                [x.bevel[0].1, x.foot[0], y.foot[0], y.bevel[0].1],
                [x.floor[0], x.floor[1], y.floor[1], y.floor[0]],
                [x.foot[1], x.bevel[1].1, y.bevel[1].1, y.foot[1]],
                [x.bevel[1].1, x.land[1].1, y.land[1].1, y.bevel[1].1],
            ] {
                self.tri([a, b, c]);
                self.tri([a, c, d]);
            }
        }
    }

    /// Wall of a groove below the ring `edge`; `way` is 1 where the groove lies further along the section. Returns the
    /// places of its foot.
    fn bank(&mut self, edge: &Ring, cuts: &[Cut], depth: f32, way: f32) -> Vec<f32> {
        let n = edge.points.len() / 3;
        // Top of the wall, as (way round, depth): the land, and the floor of every slot that opens here.
        let mut tops: Vec<Vec<Vec2>> = Vec::new();
        let mut taken = Vec::new();
        for (i, m) in edge.mouths.iter().enumerate() {
            let Some(m) = m.as_ref().filter(|m| !m.shut()) else { continue };
            taken.extend(m.land.map(|p| p.1));
            let floor = cuts[i % cuts.len()].depth;
            let t = m.land[0].0.rem_euclid(self.round) - m.land[0].0;
            let [a, b, c, d] = [m.land[0].0, m.bevel[0].0, m.bevel[1].0, m.land[1].0].map(|u| u + t);
            let e = edge.drop + EDGE;
            tops.push(vec![v2(a, edge.drop), v2(b, e), v2(b, floor), v2(c, floor), v2(c, e), v2(d, edge.drop)]);
        }
        tops.extend(edge.points[n..2 * n].iter().filter(|p| !taken.contains(&p.1)).map(|p| vec![v2(p.0, edge.drop)]));
        tops.sort_by(|a, b| a[0].x.total_cmp(&b[0].x));
        let mut top: Vec<Vec2> = tops.concat();
        top.push(top[0] + v2(self.round, 0.0));
        let foot = edge.s + way * BANK;
        let normal = Vec3::new(0.0, way, 0.22);
        for k in 0..top.len() - 1 {
            let (p, q) = (top[k], top[k + 1]);
            if q.x - p.x < 1e-6 {
                continue;
            }
            let v = [(p.x, edge.s, p.y), (q.x, edge.s, q.y), (q.x, foot, depth), (p.x, foot, depth)].map(|(u, s, d)| self.put(u, s, d, normal));
            if way > 0.0 { self.m.quad(v[0], v[1], v[2], v[3]) } else { self.m.quad(v[0], v[3], v[2], v[1]) }
        }
        let mut feet: Vec<f32> = top.iter().map(|p| p.x).collect();
        feet.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        feet
    }

    /// Wear mark: a low bar across a groove.
    fn bar(&mut self, u: f32, g: &Groove) {
        let (a, b) = (g.s - g.half + BANK * 0.4, g.s + g.half - BANK * 0.4);
        let (half, top) = (0.0050, g.depth - 0.0017);
        let rows = [(-half - 0.0008, g.depth, -0.9), (-half, top, -0.4), (half, top, 0.4), (half + 0.0008, g.depth, 0.9)];
        let ids = rows.map(|(d, depth, lean)| [a, b].map(|s| self.put(u + d, s, depth, Vec3::new(lean, 0.0, 1.0))));
        for i in ids.concat() {
            // For the shader it is the floor of the groove: a slot of that depth would be dark.
            self.m.vertices[i as usize].uv[0] = g.depth;
        }
        for k in ids.windows(2) {
            self.m.quad(k[0][0], k[1][0], k[1][1], k[0][1]);
        }
    }
}

pub fn build(m: &mut MeshBuffer, spec: &Spec, sec: &Section, surf: Surf) {
    let (ribs, grooves) = pattern(spec, sec);
    let (starts, round) = pitches(spec);
    let mut t = Tread { m, surf, sec, r: spec.tyre_r, round };
    let (from, to) = sec.ends();
    let mut left: Vec<f32> = Vec::new();
    for (i, cuts) in ribs.iter().enumerate() {
        let a = if i == 0 { from } else { grooves[i - 1].s + grooves[i - 1].half };
        let b = if i == grooves.len() { to } else { grooves[i].s - grooves[i].half };
        let [first, last] = t.rib(cuts, &starts, a, b, [i > 0, i < grooves.len()]);
        if i > 0 {
            let g = &grooves[i - 1];
            let right = t.bank(&first, cuts, g.depth, -1.0);
            let mut row = |feet: &[f32], s: f32| feet.iter().map(|&u| (u, t.put(u, s, g.depth, Vec3::Z))).collect::<Vec<Point>>();
            let (p, q) = (row(&left, g.s - g.half + BANK), row(&right, a - BANK));
            t.sew(&p, &q);
        }
        if i < grooves.len() {
            left = t.bank(&last, cuts, grooves[i].depth, 1.0);
        }
    }
    for k in 0..WEAR_MARKS {
        let u = (k as f32 + 0.31) / WEAR_MARKS as f32 * round;
        for g in &grooves[..3] {
            t.bar(u, g);
        }
    }
}
