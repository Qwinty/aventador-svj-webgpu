//! Painted underside of the door, which looks at the entering driver when the door is up: two holes with a rubber
//! grommet, a drain beside each, slits at the hem, and the tyre placard. Places from four photographs of three cars
//! with solved cameras. There is no seal, no screw and no hinge part on this face.
use super::kit::Field;
use crate::cockpit::cut::{inlay, Inlay};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::{MaterialId as M, PartId as P};

const PART: P = P::DoorL;

fn under(m: &MeshBuffer) -> Field {
    Field::new(m, Vec3::Y, |p, mat| p == PART && mat == M::BodyPaint)
}

/// Long hole with round ends: half lengths across the car and along it.
fn oval(x: f32, y: f32) -> Vec<Vec2> {
    rounded(&[v2(-x, -y), v2(x, -y), v2(x, y), v2(-x, y)], x.min(y) * 0.98, 6)
}

/// `rear` is the rear edge of the door by height.
pub fn holes(m: &mut MeshBuffer, rear: impl Fn(f32) -> f32) {
    let face = under(m);
    let paint = Surf::new(M::BodyPaint, PART);
    let rubber = Surf::new(M::RubberSeal, PART);
    // The sheet is thin: the dark behind it begins right under the edge.
    let at = |x: f32, z: f32| {
        let c = face.on(Vec3::new(x, 0.0, z));
        frame(c.p, c.n, Vec3::Z)
    };
    let mut open = |f: Mat4, o: &[Vec2], lip: Surf, depth: f32| {
        inlay(m, &Inlay { at: f, outline: o, gap: -0.0010, lip, wall: 0.0012, depth })
    };
    let grommets = [at(0.9160, 0.220), at(0.9160, 0.718)];
    for f in grommets {
        open(f, &oval(0.0150, 0.0050), rubber, 0.0040);
    }
    // The drains lie on the far side of the holes, one towards the tail, one towards the nose.
    for f in [at(0.9060, 0.188), at(0.9120, 0.746)] {
        open(f, &oval(0.0112, 0.0044), paint, 0.0026);
    }
    for z in [0.115, 0.440] {
        open(at(0.9440, z), &rect(0.0088, 0.0250, 0.0036), paint, 0.0026);
    }
    for f in grommets {
        extrude(m, rubber, shift(f, 0.0, 0.0, -0.0008), &oval(0.0232, 0.0128), &[oval(0.0150, 0.0050)], 0.0036, 0.0015);
    }
    // Plug on the rear face.
    let at = |y: f32| Vec3::new(0.8895, y, rear(y) + 0.0195);
    let up = (at(0.620) - at(0.600)).normalize();
    let plug = axis(at(0.610), Vec3::X.cross(up) * -Vec3::X.cross(up).z.signum());
    let shape = [(v2(0.0050, -0.0010), 0.0), (v2(0.0050, 0.0014), 0.0007), (v2(0.0034, 0.0019), 0.0007), (v2(0.0, 0.0019), 0.0)];
    lathe(m, paint, plug, &fillet(&shape, 3, false), 28);
}

/// Middle of the placard, across and along the car: between the inner edge of the face and the slit at the hem.
const PLACARD_AT: [f32; 2] = [0.9035, 0.4700];
const PLACARD: [f32; 2] = [0.1180, 0.0560];
/// Thickness of the foil.
const FOIL: f32 = 0.0004;

/// Tyre and loading placard. Only the driver's door has one, so it is laid on that side alone.
pub fn placard(m: &mut MeshBuffer) {
    let face = under(m);
    let on = |x: f32, z: f32| face.on(Vec3::new(x, 0.0, z)).p;
    let [x, z] = PLACARD_AT;
    // Flat, on the highest of the points under it.
    let along = (on(x, z + 0.050) - on(x, z - 0.050)).normalize();
    let across = (on(x - 0.020, z) - on(x + 0.020, z)).normalize();
    let (c, n) = (on(x, z), along.cross(across).normalize());
    let lift = (0..25)
        .map(|i| on(x + 0.0135 * (i % 5 - 2) as f32, z + 0.0290 * (i / 5 - 2) as f32))
        .map(|p| (p - c).dot(n))
        .fold(0.0, f32::max);
    // The lines run towards the nose, their upper side is at the cabin.
    let f = frame(c + n * lift, n, across);
    let white = Surf::new(M::TestWhite, PART);
    let black = Surf::new(M::BadgeBlackEnamel, PART);
    let yellow = Surf::new(M::SpringOhlinsYellow, PART);
    let [w, h] = PLACARD.map(|a| a * 0.5);
    let area = |x0: f32, y0: f32, x1: f32, y1: f32| vec![v2(x0, y0), v2(x1, y0), v2(x1, y1), v2(x0, y1)];
    // The paint below is slightly curved: the back reaches well into it, or the two would touch in places.
    let sunk = 0.0012;
    extrude(m, white, shift(f, 0.0, 0.0, -sunk), &rounded(&area(-w, -h, w, h), 0.0030, 5), &[], FOIL + sunk, 0.0001);
    let ink = |m: &mut MeshBuffer, o: Vec<Vec2>| extrude(m, black, shift(f, 0.0, 0.0, FOIL - 0.0001), &o, &[], 0.0002, 0.0);
    // Counted from the left end; a line with a given width is squeezed or drawn out as a whole.
    let write = |m: &mut MeshBuffer, s: Surf, z: f32, at: Vec2, size: f32, wide: Option<f32>, what: &str| {
        let st = TextStyle { tracking: 0.24, ..TextStyle::block(size, 0.0002) };
        let long = text_width(what, &st);
        let k = wide.map_or(1.0, |w| w / long);
        text(m, s, shift(f, at.x + long * k * 0.5, at.y, z) * Mat4::from_scale(Vec3::new(k, 1.0, 1.0)), what, &st);
    };
    // Head: a tyre, and the title on a black bar.
    let wheel = v2(-w + 0.0085, h - 0.0080);
    for (r, hole) in [(0.0058, 0.0036), (0.0026, 0.0012)] {
        extrude(m, black, shift(f, wheel.x, wheel.y, FOIL - 0.0001), &circle(Vec2::ZERO, r, 32), &[circle(Vec2::ZERO, hole, 24)], 0.0002, 0.0);
    }
    let title = area(-w + 0.0180, h - 0.0116, w - 0.0035, h - 0.0044);
    let (from, to) = (title[0].x, title[1].x);
    write(m, yellow, FOIL + 0.0001, v2(from + 0.0020, h - 0.0080), 0.0042, Some(to - from - 0.0040), "TIRE AND LOADING INFORMATION");
    ink(m, title);
    write(m, black, FOIL - 0.0001, v2(from, h - 0.0158), 0.0021, None, "SEATING CAPACITY   TOTAL 2   FRONT 2   REAR 0");
    // Table: tyre and size, with thin rules between the lines.
    let (left, right, top, line) = (-w + 0.0035, 0.0215, h - 0.0200, 0.0080);
    for i in 0..5 {
        let y = top - line * i as f32;
        ink(m, area(left, y - 0.00015, right, y + 0.00015));
    }
    for x in [left, left + 0.0220, right] {
        ink(m, area(x - 0.00015, top - line * 4.0, x + 0.00015, top));
    }
    for (i, (a, b)) in [("TIRE", "SIZE"), ("FRONT", "255/30 ZR20"), ("REAR", "355/25 ZR21"), ("SPARE", "NONE")].into_iter().enumerate() {
        let y = top - line * (i as f32 + 0.5);
        write(m, black, FOIL - 0.0001, v2(left + 0.0025, y), 0.0028, None, a);
        write(m, black, FOIL - 0.0001, v2(left + 0.0250, y), 0.0028, None, b);
    }
    // Black field at the end of the table.
    let field = area(0.0245, top - line * 4.0, w - 0.0035, top);
    let (from, to) = (field[0].x, field[1].x);
    for (i, what) in ["SEE OWNERS", "MANUAL FOR", "ADDITIONAL", "INFORMATION"].into_iter().enumerate() {
        write(m, yellow, FOIL + 0.0001, v2(from + 0.0022, top - line * (i as f32 + 0.5)), 0.0044, Some(to - from - 0.0044), what);
    }
    ink(m, field);
}
