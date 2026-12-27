//! What carries the lid: a four-link hinge on each side and one gas strut on the left. The pivots come from
//! `svj_core::hardpoints`, so the parts stay joined over the whole travel.
use super::{p, v2, LID, STATIC};
use crate::hardware::{axis, bevel_box, circle, extrude, frame, hex_bolt, hull, lathe, pin, sphere, spline, sweep, Surf};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::PI;
use svj_core::hardpoints::{HOOD, HOOD_STRUT};
use svj_core::{MaterialId as M, PartId as P};

const LINK: f32 = 0.0050;
/// Inner faces of the front link, the bracket on the lid, the rear link and the bracket on the car.
const FRONT_X: f32 = 0.4950;
const LID_X: f32 = 0.5025;
const REAR_X: f32 = 0.5080;
const CAR_X: f32 = 0.5160;
const SHEET: f32 = 0.0025;
const PIN: f32 = 0.0045;

/// Frame whose local x runs backwards, y up, z to the left.
fn side(x: f32) -> Mat4 {
    frame(p(x, 0.0, 0.0), Vec3::X, Vec3::Y)
}
/// (y, z) of the car on it.
fn flat(q: Vec2) -> Vec2 {
    v2(-q.y, q.x)
}

/// Outline of a strap of half width `r` along a bent line, with round ends.
pub fn strap(line: &[Vec2], r: f32) -> Vec<Vec2> {
    const END: usize = 8;
    let n = line.len();
    let dir = |i: usize| (line[i + 1] - line[i]).normalize();
    let arc = |c: Vec2, from: Vec2| (0..=END).map(move |k| c + Vec2::from_angle(PI * k as f32 / END as f32).rotate(from) * r);
    let mitre = |i: usize, s: f32| {
        let (a, b) = (dir(i - 1).perp(), dir(i).perp());
        let m = (a + b).normalize();
        line[i] + m * (s * r / m.dot(a))
    };
    let mut out: Vec<Vec2> = arc(line[n - 1], -dir(n - 2).perp()).collect();
    out.extend((1..n - 1).rev().map(|i| mitre(i, 1.0)));
    out.extend(arc(line[0], dir(0).perp()));
    out.extend((1..n - 1).map(|i| mitre(i, -1.0)));
    out
}

/// Left hinge: bracket on the car, two links side by side, bracket on the lid between them, and the cable
/// that runs down the front link. `panel` is the height of the lid's inside at (x, z), lid shut.
pub fn build(m: &mut MeshBuffer, panel: &dyn Fn(Vec2) -> f32) {
    let hole = |q: Vec2| circle(flat(q), PIN + 0.0001, 20);
    let black = STATIC.with(M::HardwareBlackOxide);
    // Pressed links with a raised rib down the middle.
    let link = |m: &mut MeshBuffer, part: P, x: f32, line: &[Vec2], rib: f32| {
        let s = Surf::new(M::HardwareBlackOxide, part);
        let q: Vec<Vec2> = line.iter().map(|q| flat(*q)).collect();
        let n = q.len();
        extrude(m, s, side(x), &strap(&q, 0.0100), &[hole(line[0]), hole(line[n - 1])], LINK, 0.0012);
        let mut mid = q.clone();
        mid[0] = q[0] + (q[1] - q[0]).normalize() * 0.0190;
        mid[n - 1] = q[n - 1] + (q[n - 2] - q[n - 1]).normalize() * 0.0190;
        extrude(m, s, side(rib), &strap(&mid, 0.0042), &[], 0.0014, 0.0006);
    };
    let [front, rear] = HOOD.base;
    let [front_lid, rear_lid] = HOOD.lid;
    link(m, P::HoodLinkFront, FRONT_X, &[front, front_lid], FRONT_X - 0.0008);
    // The rear link is bent away from the front one.
    let d = rear_lid - rear;
    link(m, P::HoodLinkRear, REAR_X, &[rear, rear + d * 0.62 + d.perp().normalize() * 0.0110, rear_lid], REAR_X + LINK - 0.0006);

    let plate = hull(&[(flat(front), 0.0120), (flat(rear), 0.0120), (flat(v2(0.622, 1.755)), 0.0100), (flat(v2(0.622, 1.690)), 0.0100)], 24);
    extrude(m, black, side(CAR_X), &plate, &[], SHEET, 0.0006);
    let bolt = |m: &mut MeshBuffer, s: Surf, q: Vec2, from: f32, to: f32| {
        let at = side(from) * Mat4::from_translation(flat(q).extend(0.0));
        lathe(m, s, at, &[v2(0.0, 0.0), v2(PIN, 0.0), v2(PIN, to - from), v2(0.0, to - from)], 20);
    };
    let head = |m: &mut MeshBuffer, s: Surf, q: Vec2, x: f32, out: f32| {
        pin(m, s, axis(p(x, q.x, q.y), Vec3::X * out), 0.0082, 0.0028, 0.0010, 24);
    };
    bolt(m, black, front, FRONT_X - 0.0005, CAR_X + 0.0010);
    head(m, black, front, FRONT_X - 0.0003, -1.0);
    bolt(m, black, rear, REAR_X - 0.0005, CAR_X + 0.0010);
    head(m, black, rear, REAR_X - 0.0003, -1.0);
    bolt(m, LID, front_lid, FRONT_X - 0.0005, LID_X + 0.0010);
    head(m, LID, front_lid, FRONT_X - 0.0003, -1.0);
    bolt(m, LID, rear_lid, LID_X + 0.0010, REAR_X + LINK + 0.0005);
    head(m, LID, rear_lid, REAR_X + LINK + 0.0003, 1.0);

    // Bracket on the lid: an upright plate and a foot along the inside of the lid.
    let under = |x: f32, z: f32| panel(v2(x, z)) - 0.0006;
    let (z0, z1) = (1.5310, 1.6440);
    let foot_x = LID_X - 0.0170;
    let (a, b) = (v2(under(foot_x, z0), z0), v2(under(foot_x, z1), z1));
    let plate = hull(&[(flat(front_lid), 0.0105), (flat(rear_lid), 0.0105), (flat(a) - v2(0.0, 0.0030), 0.0010), (flat(b) - v2(0.0, 0.0030), 0.0010)], 24);
    extrude(m, LID, side(LID_X), &plate, &[], SHEET, 0.0006);
    let along = p(0.0, b.x - a.x, b.y - a.y);
    // Local z points down, away from the lid; local y towards the nose.
    let down = Vec3::X.cross(along).normalize();
    let down = if down.y > 0.0 { -down } else { down };
    let foot = frame(p(foot_x, (a.x + b.x) * 0.5, (a.y + b.y) * 0.5) + down * (SHEET * 0.5), down, along);
    bevel_box(m, LID, foot, p(0.0390, along.length(), SHEET), 0.0010);
    for t in [-0.0400, 0.0420] {
        hex_bolt(m, LID, foot * Mat4::from_translation(p(0.0020, t, SHEET * 0.5 - 0.0002)), 0.0100, true);
    }
    bevel_box(m, LID.with(M::PlaqueSilver), foot * Mat4::from_translation(p(0.0010, 0.0060, SHEET * 0.5 + 0.0001)), p(0.0170, 0.0300, 0.0006), 0.0002);
    for i in 0..4 {
        bevel_box(m, LID.with(M::PlaqueInk), foot * Mat4::from_translation(p(-0.0045 + i as f32 * 0.0034, 0.0060, SHEET * 0.5 + 0.0004)), p(0.0011, 0.0230 - 0.0030 * (i % 3) as f32, 0.0003), 0.0001);
    }

    // Cable: along the lid to the hinge, and down the front link into the well. Both pieces end at the pivot.
    let x = FRONT_X - 0.0092;
    let braid = circle(Vec2::ZERO, 0.0048, 12);
    let at = |x: f32, z: f32, gap: f32| p(x, panel(v2(x, z)) - gap, z);
    let turn = p(x, front_lid.x, front_lid.y);
    let lid_path = [at(0.4240, 1.6210, 0.0020), at(0.4260, 1.6180, 0.0085), at(0.4420, 1.5960, 0.0068), at(0.4670, 1.5820, 0.0075), turn + p(-0.0010, 0.0080, 0.0050), turn.with_x(FRONT_X - 0.0028)];
    sweep(m, LID.with(M::HoseRubber), &spline(&lid_path, 8), &braid, Vec3::Y);
    let grommet = at(0.4240, 1.6210, 0.0);
    lathe(m, LID.with(M::RubberSeal), axis(grommet + Vec3::Y * 0.0010, -Vec3::Y), &[v2(0.0, 0.0), v2(0.0150, 0.0), v2(0.0150, 0.0025), v2(0.0120, 0.0045), v2(0.0070, 0.0050), v2(0.0060, 0.0085), v2(0.0, 0.0085)], 28);
    let on_link = |t: f32, out: f32| {
        let q = front.lerp(front_lid, t);
        let n = (front_lid - front).perp().normalize() * out;
        p(x, q.x + n.x, q.y + n.y)
    };
    let into = |t: f32| on_link(t, 0.0).with_x(FRONT_X + 0.0015);
    let link_path = [into(0.925), on_link(0.86, 0.0), on_link(0.70, 0.0), on_link(0.40, 0.0), on_link(0.20, 0.0), into(0.105)];
    let s = Surf::new(M::HoseRubber, P::HoodLinkFront);
    sweep(m, s, &spline(&link_path, 8), &braid, Vec3::Y);
    let dir = p(0.0, front_lid.x - front.x, front_lid.y - front.y).normalize();
    for t in [0.36, 0.70] {
        // Cable ties round the link.
        let c = on_link(t, 0.0);
        bevel_box(m, s.with(M::SatinBlackPlastic), frame(c + p(0.0022, 0.0, 0.0), dir, Vec3::X), p(0.0120, 0.0150, 0.0045), 0.0020);
    }
}

/// Gas strut on the left: tube on the car, rod on the lid.
pub fn strut(m: &mut MeshBuffer, panel: &dyn Fn(Vec2) -> f32) {
    let [low, high] = HOOD_STRUT;
    let d = (high - low).normalize();
    let socket = [v2(0.0, -0.0080), v2(0.0050, -0.0080), v2(0.0078, -0.0045), v2(0.0078, 0.0050), v2(0.0056, 0.0090), v2(0.0056, 0.0165), v2(0.0, 0.0165)];
    let tube = Surf::new(M::SatinBlackPlastic, P::HoodStrutBody);
    let at = axis(low, d);
    lathe(m, tube, at, &socket, 24);
    let sleeve = [v2(0.0, 0.0155), v2(0.0088, 0.0155), v2(0.0095, 0.0170), v2(0.0095, 0.1650), v2(0.0101, 0.1660), v2(0.0101, 0.1870), v2(0.0090, 0.1900), v2(0.0, 0.1900)];
    lathe(m, tube.with(M::HardwareBlackOxide), at, &sleeve, 32);
    let rod = Surf::new(M::SatinBlackPlastic, P::HoodStrutRod);
    let at = axis(high, -d);
    lathe(m, rod, at, &socket, 24);
    lathe(m, rod.with(M::SteelPolished), at, &[v2(0.0, 0.0150), v2(0.0038, 0.0150), v2(0.0038, 0.2140), v2(0.0, 0.2140)], 20);
    // Balls on their studs: a tab on the car, a painted lug on the lid.
    let stud = |m: &mut MeshBuffer, s: Surf, c: Vec3| {
        sphere(m, s, axis(c, Vec3::X), 0.0050, 16);
        pin(m, s, axis(c, Vec3::X), 0.0032, 0.0140, 0.0004, 16);
    };
    stud(m, STATIC.with(M::SteelDark), low);
    bevel_box(m, STATIC.with(M::HardwareBlackOxide), Mat4::from_translation(p(low.x + 0.0130, low.y - 0.0040, low.z)), p(0.0025, 0.0320, 0.0220), 0.0008);
    stud(m, LID.with(M::SteelDark), high);
    let top = |z: f32| flat(v2(panel(v2(high.x + 0.013, z)), z)) + v2(0.0, 0.0010);
    let lug = hull(&[(flat(v2(high.y, high.z)), 0.0085), (top(high.z - 0.0240), 0.0010), (top(high.z + 0.0240), 0.0010)], 20);
    extrude(m, LID.with(M::BodyPaint), side(high.x + 0.0115), &lug, &[], 0.0030, 0.0010);
}
