//! What is printed on the panes: the black ceramic border with its rows of dots, the maker's stamp and the numbered plaque.
//! Measured on photographs projected onto our glass; see `docs/areas/glass.md`.
use super::kit::{Anchors, Contact, Field};
use super::trim::decal_around;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::{MaterialId as M, PartId as P};

/// Below the outer face: behind the inner one, which lies at 4 mm, strays by 0.2 between its corners and rises to the rim.
const DEPTH: f32 = 0.0045;
/// Within this of its edge the outer face is rounded or ends under the rubber.
const RIM: f32 = 0.012;
const BLACK: M = M::GlassPrint;

/// A pane as a sheet over a plane: `look` finds its outer face, `base` the point over which `up` leads there, `edge` is its
/// outline and `middle` a place well inside.
struct Sheet<L, B> {
    look: L,
    base: B,
    up: Vec3,
    edge: Vec<Vec2>,
    middle: Vec2,
}

impl<L: Fn(Vec2) -> Contact, B: Fn(Vec2) -> Vec3> Sheet<L, B> {
    fn to_edge(&self, q: Vec2) -> f32 {
        let e = &self.edge;
        let far = |i: usize| {
            let (a, d) = (e[i], e[(i + 1) % e.len()] - e[i]);
            q.distance(a + d * ((q - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0))
        };
        (0..e.len()).map(far).fold(f32::MAX, f32::min)
    }
    /// Place of print at `q`, and the normal there. At the rim the face falls away, but print runs straight on: there the
    /// plane from the next place counts that is far enough from the edge.
    fn print(&self, q: Vec2) -> (Vec3, Vec3) {
        let (p, n) = if self.to_edge(q) > RIM {
            let c = (self.look)(q);
            (c.p, c.n)
        } else {
            let way = (self.middle - q).normalize_or_zero() * RIM * 0.5;
            let f = (1..24).map(|k| q + way * k as f32).find(|q| self.to_edge(*q) > RIM && inside(&self.edge, *q)).unwrap_or(self.middle);
            let c = (self.look)(f);
            let base = (self.base)(q);
            let p = base + self.up * (c.n.dot(c.p - base) / c.n.dot(self.up));
            // The pane curves away under that plane: radius about 250 mm, 150 at the upper corners of the windscreen.
            (p - c.n * (p.distance_squared(c.p) / 0.3).min(0.0007), c.n)
        };
        (p - n * DEPTH, n)
    }
}

fn inside(outline: &[Vec2], q: Vec2) -> bool {
    (0..outline.len()).filter(|&i| {
        let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
        (a.y > q.y) != (b.y > q.y) && q.x < a.x + (b.x - a.x) * (q.y - a.y) / (b.y - a.y)
    }).count() % 2 == 1
}

/// Dots along the inside of a border: how far from it, one from the next, and their radius.
struct Row(f32, f32, f32);

fn dots(m: &mut MeshBuffer, s: Surf, clear: &[Vec2], row: Row, on: &impl Fn(Vec2) -> (Vec3, Vec3)) {
    let line = offset(clear, -row.0 * area(clear).signum());
    let long: f32 = (0..line.len()).map(|i| line[i].distance(line[(i + 1) % line.len()])).sum();
    let mut left = (long / row.1).round();
    let step = long / left;
    let mut ahead = 0.0;
    for i in 0..line.len() {
        let (a, b) = (line[i], line[(i + 1) % line.len()]);
        let d = a.distance(b);
        while ahead < d && left > 0.0 {
            left -= 1.0;
            let at = a.lerp(b, ahead / d);
            let first = m.vertices.len() as u32;
            let ring: Vec<(Vec3, Vec3)> = (0..6).map(|k| on(at + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_3) * row.2)).collect();
            for (p, n) in &ring {
                // Close to the pane, or each dot is a loose piece.
                m.vertex(*p + *n * 0.0004, *n, (Vec3::Z - *n * n.z).normalize(), at, s.mat, s.part);
            }
            let turned = (ring[1].0 - ring[0].0).cross(ring[2].0 - ring[0].0).dot(ring[0].1) < 0.0;
            for k in 1..5 {
                let (a, b) = if turned { (k + 1, k) } else { (k, k + 1) };
                m.tri(first, first + a, first + b);
            }
            ahead += step;
        }
        ahead -= d;
    }
}

/// Windscreen in (x, z). Widths from a photograph of an Ultimae: 46 mm along the pillars, 57 under the roof, and a tab
/// 135 mm long that hides the foot of the mirror and the sensors. The foot, about 90 mm, is an estimate.
fn windscreen(m: &mut MeshBuffer, cage: &Anchors, screen: &Field) {
    let whole = |half: Vec<(Vec2, f32)>| -> Vec<(Vec2, f32)> {
        let other = half.iter().rev().filter(|p| p.0.x > 0.0).map(|p| (v2(-p.0.x, p.0.y), p.1)).collect::<Vec<_>>();
        half.into_iter().chain(other).collect()
    };
    let edge = whole(cage.all("gb0 gb2 gb3 gA ap1i ap2i wsT rw1 wsTC").iter().map(|p| (v2(p.x, p.z), 0.0)).collect());
    let edge = edge.iter().map(|p| p.0).collect::<Vec<_>>();
    let clear = whole(vec![
        (v2(0.300, 1.402), 0.30),
        (v2(0.520, 1.335), 0.10),
        (v2(0.733, 1.222), 0.060),
        (v2(0.6735, 1.000), 0.50),
        (v2(0.6065, 0.715), 0.50),
        (v2(0.553, 0.5455), 0.022),
        (v2(0.300, 0.573), 0.50),
        (v2(0.0425, 0.586), 0.006),
        (v2(0.0355, 0.720), 0.012),
    ]);
    let clear = fillet(&clear, 8, true);
    let look = |q: Vec2| {
        // The surface is looked up along a slant, so go there step by step.
        let mut y = 1.33 - 0.36 * q.y - 0.10 * q.x * q.x;
        for _ in 0..4 {
            y = screen.on(Vec3::new(q.x, y, q.y)).p.y;
        }
        screen.on(Vec3::new(q.x, y, q.y))
    };
    let pane = Sheet { look, base: |q: Vec2| Vec3::new(q.x, 0.0, q.y), up: Vec3::Y, edge, middle: v2(0.0, 1.0) };
    let on = |q: Vec2| pane.print(q);
    let s = Surf::new(BLACK, P::GlazingStatic);
    decal_around(m, s, &pane.edge, &[clear.clone()], on);
    dots(m, s, &clear, Row(0.0036, 0.0023, 0.00055), &on);
}

/// Panes of the sides that do not move, in (z, y): the dark one behind the door and the one before it.
fn sides(m: &mut MeshBuffer, cage: &Anchors, glass: &Field) {
    let flat = |names: &str| cage.all(names).iter().map(|p| v2(p.z, p.y)).collect::<Vec<_>>();
    let inner = |p: Vec<Vec2>, d: f32| {
        let sign = area(&p).signum();
        offset(&p, -d * sign)
    };
    let middle = |p: &[Vec2]| p.iter().sum::<Vec2>() / p.len() as f32;
    const REAR: &str = "b3 dr6 B1 qgT cr3o cr2o";
    const CORNER: &str = "qT bt1 dr1 ap2o ap1o";
    let s = Surf::new(BLACK, P::GlazingStatic);
    // Five corners, two rows of dots: photograph `roof_glass_pillars_TD4-hkDuAoI_0014`, flattened.
    let rear = [(-0.2910, 1.0360, 0.010), (-0.3920, 1.0260, 0.012), (-0.4470, 0.9500, 0.020), (-0.4540, 0.9000, 0.006), (-0.2910, 0.8740, 0.012)];
    let rear = fillet(&rear.map(|(z, y, r)| (v2(z, y), r)), 6, true);
    // The corner pane has a border too (`mirror_M-Bvors61aE_0723`); its width is an estimate.
    let corner = rounded(&inner(flat(CORNER), 0.026), 0.010, 6);
    for sx in [1.0f32, -1.0] {
        let turn = Vec3::new(sx, 1.0, 1.0);
        let on = |names: &str, clear: &[Vec2]| {
            let look = |q: Vec2| glass.on(Vec3::new(0.8, q.y, q.x));
            let pane = Sheet { look, base: |q: Vec2| Vec3::new(0.0, q.y, q.x), up: Vec3::X, edge: flat(names), middle: middle(clear) };
            move |q: Vec2| {
                let (p, n) = pane.print(q);
                (p * turn, n * turn)
            }
        };
        let on_rear = on(REAR, &rear);
        decal_around(m, s, &flat(REAR), &[rear.clone()], &on_rear);
        dots(m, s, &rear, Row(0.0025, 0.0032, 0.0006), &on_rear);
        dots(m, s, &rear, Row(0.0055, 0.0032, 0.0006), &on_rear);
        let on_corner = on(CORNER, &corner);
        decal_around(m, s, &flat(CORNER), &[corner.clone()], &on_corner);
        dots(m, s, &corner, Row(0.0030, 0.0028, 0.0006), &on_corner);
    }
}

/// Where print on a side pane goes: `middle` in (z, y), the reader's right there, and the side of the car.
struct Place<'a> {
    glass: &'a Field,
    middle: Vec2,
    right: Vec2,
    side: f32,
}

impl Place<'_> {
    fn up(&self) -> Vec2 {
        let q = v2(-self.right.y, self.right.x);
        q * q.y.signum()
    }
    /// `h`: height of the middle of the line over the middle of the place.
    fn line(&self, m: &mut MeshBuffer, s: Surf, h: f32, line: &str, st: TextStyle) {
        let st = TextStyle { max_seg: 0.004, ..st };
        text_mapped(m, s, line, &st, |q| {
            let at = self.middle + self.right * q.x + self.up() * (q.y + h);
            let c = self.glass.on(Vec3::new(0.8, at.y, at.x));
            (c.p - c.n * (DEPTH + 0.0002 - q.z)) * Vec3::new(self.side, 1.0, 1.0)
        });
    }
}

/// Maker's stamp in the lower rear corner of each door glass (`10_roof_bulkhead_p_is7qzLuFM_0251`), and the number of the
/// car on the corner pane of the left side (`mirror_M-Bvors61aE_0723`: "1 di 900").
fn marks(m: &mut MeshBuffer, cage: &Anchors, door: &Field, glass: &Field) {
    let foot = |names: [&str; 2]| {
        let [a, b] = names.map(|n| cage.at(n)).map(|p| v2(p.z, p.y));
        (b, (b - a).normalize())
    };
    let above = |d: Vec2| v2(d.y, -d.x);
    let (back, along) = foot(["b2", "b3"]);
    for (side, part) in [(1.0f32, P::DoorL), (-1.0, P::DoorR)] {
        // The reader's right is the tail on the left side and the nose on the right.
        let at = Place { glass: door, middle: back - along * 0.055 + above(along) * 0.030, right: along * side, side };
        let s = Surf::new(M::SatinGreyPlastic, part);
        let long = text_width("Lamborghini", &TextStyle::script(1.0, 0.0));
        at.line(m, s, 0.0145, "Lamborghini", TextStyle { weight: 0.10, ..TextStyle::script(0.030 / long, 0.0002) });
        for (k, line) in ["PILKINGTON", "43R - 011028", "E3   AS2"].iter().enumerate() {
            at.line(m, s, 0.0060 - 0.0036 * k as f32, line, TextStyle { weight: 0.14, ..TextStyle::block(0.0021, 0.0002) });
        }
    }
    let (back, along) = foot(["bt1", "dr1"]);
    let at = Place { glass, middle: back - along * 0.075 + above(along) * 0.050, right: along, side: 1.0 };
    let white = Surf::new(M::CaliperLogo, P::GlazingStatic);
    at.line(m, white, 0.0085, "AVENTADOR SVJ", TextStyle { weight: 0.15, ..TextStyle::block(0.0040, 0.0002) });
    at.line(m, white, 0.0, "1 DI 900", TextStyle::block(0.0058, 0.0002));
    let on = |q: Vec2| {
        let c = glass.on(Vec3::new(0.8, q.y, q.x));
        (c.p - c.n * DEPTH, c.n)
    };
    for (k, mat) in [M::BadgeGreenEnamel, M::CaliperLogo, M::StartCoverRed].into_iter().enumerate() {
        let a = at.middle + along * (-0.027 + 0.018 * k as f32) - at.up() * 0.0062;
        let (b, h) = (along * 0.018, at.up() * 0.0010);
        decal_around(m, white.with(mat), &[a, a + b, a + b + h, a + h], &[], on);
    }
}

pub fn build(m: &mut MeshBuffer, cage: &Anchors, screen: &Field, door: &Field, glass: &Field) {
    windscreen(m, cage, screen);
    sides(m, cage, glass);
    marks(m, cage, door, glass);
}
