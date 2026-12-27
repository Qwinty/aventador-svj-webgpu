//! The body side of the door opening: sill, hinge pillar, shut pillar with its latch, cant rail, seal.
//!
//! Everything lands on the tub (`monocoque.rs`). Its sill and front edge follow `door_opening`.
use super::door::{half_round, STEP};
use super::kit::Anchors;
use super::{door_pillar::{self, outwards}, latch_box, plates, shut_pillar};
use super::super::sheet::{sheet, Sheet};
use crate::engine_bay::loft::{solid_rounded, Facets};
use crate::hardware::*;
use crate::{door_opening as line, MeshBuffer};
use glam::Vec3;
use svj_core::hardpoints::{DOOR_L, DOOR_STRUT_L};
use svj_core::{MaterialId as M, PartId as P};

const PART: P = P::ShellStatic;
/// Outer wall of the tub, with its raised field.
const TUB_X: f32 = 0.8665;
const SHEET: f32 = 0.0022;
/// Foot of the carbon wall on the step. From the edge beside the seal the wall leans out to it.
const WALL_X: f32 = 0.8705;
/// Height the step gains between the painted edge and the tub.
const SLOPE: f32 = 0.012;

/// Hinge slot: where the raised panel of the pillar begins and where the slot does.
const SLOT: [f32; 2] = [0.8180, 0.8630];
/// Upper end of the carbon on the front edge, under the foot of the corner window.
const TOP: f32 = 0.7430;

pub fn build(m: &mut MeshBuffer, cage: &Anchors) {
    sill(m, cage);
    hinge_pillar(m, cage);
    shut_pillar::build(m, cage);
    latch_box::build(m, cage);
    cant_rail(m, cage);
    door_pillar::build(m);
    door_pillar::seal(m, cage);
}

pub const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Step from the rocker's edge down to a ledge and up along the tub.
fn sill(m: &mut MeshBuffer, cage: &Anchors) {
    let edge = cage.all("dr3 d1 d2 d3 dr4");
    let at = |z: f32| {
        let i = edge.windows(2).position(|w| z >= w[1].z).unwrap_or(3);
        edge[i].lerp(edge[i + 1], (z - edge[i].z) / (edge[i + 1].z - edge[i].z))
    };
    // Beside the strut the wall lies flat on the tub.
    let wall = |z: f32| if z > 0.90 { 0.8638 } else { TUB_X + SHEET + 0.0012 - line::shift(z) };
    let zs = [0.938, 0.760, 0.680, 0.580, 0.480, 0.380, 0.280, 0.180, 0.080, -0.050, -0.170, -0.235];
    // The foot of the door is level at the rear, where the painted edge climbs.
    let top = |z: f32| at(z).y.min(0.279) + SLOPE;
    let row = |f: &dyn Fn(f32) -> Vec<Vec3>| zs.iter().map(|&z| f(z)).collect::<Vec<_>>();
    let f = Facets { ru: 0.006, rv: 0.012, step: STEP };
    // Black step, sloping up from the painted edge.
    let step = row(&|z| {
        let (e, x) = (at(z), wall(z));
        [(e.x - 0.0062, e.y - 0.0062), (e.x - 0.0095, e.y - 0.0145), (e.x - 0.022, e.y - 0.0165), (x + 0.006, top(z)), (x - 0.0002, top(z) + 0.004)].map(|(x, y)| v(x, y, z)).to_vec()
    });
    // Matte: the step mirrors the main strip light up to an entering driver. On photographs it stays dark, with a weak sheen.
    sheet(m, Surf::new(M::MatteBlackCavity, PART), &step, f, SHEET, v(0.5, 1.0, 0.0));
    band(m, &top, &shut_line());
    // Rubber along the painted edge, where the foot of the door closes.
    let bead: Vec<Vec3> = (0..=24).map(|i| { let z = mix(0.880, -0.150, i as f32 / 24.0); at(z) + v(-0.0165, -0.0125, 0.0) }).collect();
    sweep(m, Surf::new(M::RubberSeal, PART), &bead, &circle(glam::Vec2::ZERO, 0.0060, 14), Vec3::Y);
    for z in [0.560, 0.030] {
        socket_bolt(m, Surf::new(M::HardwareBlackOxide, PART), axis(v(wall(z) - 0.0022, line::TUB_TOP - 0.052, z), Vec3::X), 0.0042);
    }
}

/// Carbon between seal and step, in one piece along the sill and up the front edge: a flat strip beside the seal, a round
/// edge, and the upright wall under it, which runs under the raised panel of the hinge pillar. Behind the door it goes on
/// round the wide corner as one slanted face between seal and paint. `foot` is the height of the step, `shut` the edge
/// of the paint behind the door.
fn band(m: &mut MeshBuffer, foot: &impl Fn(f32) -> f32, shut: &[Vec3]) {
    let edge = line::EDGE_X;
    let mut places = line::places(&[0.060, 0.120, 0.180, 0.240, 0.300, 0.360, 0.420, 0.480, 0.540, 0.590], 10, 4);
    places.push(line::front(TOP));
    places.push(line::towards(SLOT[0] + 0.008, foot(SLOT[0]) + 0.0010));
    places.sort_by(|a, b| (a.at.x + a.at.y).total_cmp(&(b.at.x + b.at.y)));
    let back: Vec<Vec<Vec3>> = (0..=20).rev().map(|i| behind(line::REAR_STEPS * i as f32 / 20.0, foot, shut)).collect();
    let mut rows = back.clone();
    rows.extend(places
        .iter()
        .map(|q| {
            let end = q.reach(SLOT[0] + 0.008, foot(q.at.x.min(SLOT[0])) + 0.0010);
            [(line::SEAL_X - 0.008, 0.0100), (line::SEAL_X + 0.0130, 0.0095), (edge - 0.0050, 0.0100), (edge, 0.0160), (edge + 0.0030, 0.0300), (WALL_X, end)]
                .map(|(x, d)| {
                    let p = q.p(0.0, d);
                    // Its inner edge stays under the seal, which moves out beside the dash.
                    v((x + outwards(p.y)).min(x.max(edge - 0.0100)) - line::shift(p.z) - line::lean(p.y), p.y, p.z)
                })
                .to_vec()
        }));
    // Behind the door the weave is unrolled from the outer edge: nearest place on the rows, and the length from there.
    let unrolled = |p: Vec3| {
        let mut best = (f32::MAX, glam::Vec2::ZERO, Vec3::X);
        for w in back.windows(2) {
            for j in 0..w[0].len() - 1 {
                let run = |r: &[Vec3]| (j + 1..r.len() - 1).map(|k| r[k].distance(r[k + 1])).sum::<f32>();
                let (a, b, c, d) = (w[0][j + 1], w[1][j + 1], w[0][j], w[1][j]);
                let mut t = [0.5f32, 0.5];
                for _ in 0..3 {
                    let (e, f) = (a.lerp(b, t[0]), c.lerp(d, t[0]));
                    t[1] = ((p - e).dot(f - e) / (f - e).length_squared().max(1e-9)).clamp(0.0, 1.0);
                    let (e, f) = (a.lerp(c, t[1]), b.lerp(d, t[1]));
                    t[0] = ((p - e).dot(f - e) / (f - e).length_squared().max(1e-9)).clamp(0.0, 1.0);
                }
                let (e, f) = (a.lerp(b, t[0]), c.lerp(d, t[0]));
                let far = e.lerp(f, t[1]).distance(p);
                if far < best.0 {
                    let (o, i) = (w[0][5].lerp(w[1][5], t[0]), w[0][1].lerp(w[1][1], t[0]));
                    let across = glam::Vec2::new(i.z - o.z, i.y - o.y).normalize_or(glam::Vec2::Y);
                    let long = mix(run(&w[0]), run(&w[1]), t[0]) + e.distance(f) * t[1];
                    let (x, y) = ((f - e).normalize_or_zero(), (b - a).normalize_or_zero());
                    best = (far, glam::Vec2::new(o.z, o.y) + across * long, x * across.x + y * glam::Vec2::new(y.z, y.y).x);
                }
            }
        }
        (best.1, best.2)
    };
    let mut fine = Sheet::new(Surf::new(M::CarbonTwillSatin, PART), &rows, Facets { ru: 0.0055, rv: 0.012, step: 0.020 }, SHEET, v(1.0, 0.4, -0.2));
    // The weave of the wall runs straight along the car, also round the corner, and bends over the edge onto the strip.
    for q in &mut fine.mesh.vertices {
        let (p, n) = (q.pos(), q.n());
        if p.z < line::REAR_Z {
            let (uv, warp) = unrolled(p);
            q.uv = uv.to_array();
            q.tangent = svj_core::vertex::oct_encode((warp - n * n.dot(warp)).normalize_or(Vec3::Y));
            continue;
        }
        let flat = glam::Vec2::new(p.z, p.y);
        let near = line::beside(flat);
        // Not on the back of the wall, which lies further in as well.
        let across = if n.x.abs() > 0.9 { 0.0 } else { (edge - line::shift(p.z) - line::lean(p.y) - p.x).max(0.0) };
        let on = if across > 0.0 { flat - near.out * ((flat - near.at).dot(near.out) - 0.0160 + across) } else { flat };
        q.uv = on.to_array();
        let (along, way) = (near.out.perp(), near.out);
        let warp = v(0.0, along.y, along.x) * along.x + v(1.0, way.y, way.x) * way.x;
        q.tangent = svj_core::vertex::oct_encode((warp - n * n.dot(warp)).normalize_or(Vec3::Y));
    }
    // Round the corner behind the door that layout squeezes the tows to 0.6 and draws them to 1.3 of their width.
    super::cloth::relax(&mut fine.mesh, 0, |p| p.z > line::REAR_Z + 0.050, v(1.0, 0.3, 0.0));
    fine.add(m);
}

/// Row of the carbon behind the door at step `t` of `door_opening::rear`: from under the seal out to step or paint. On the
/// sill it has the same strip, edge and wall as along the door; round the corner these melt into one slanted face.
fn behind(t: f32, foot: &impl Fn(f32) -> f32, shut: &[Vec3]) -> Vec<Vec3> {
    // Where the rows end: along the step (Z) up to the corner of the paint, then up along the paint (Y).
    const END: [[f32; 2]; 9] = [[line::REAR_Z, 0.0], [-0.0450, 0.0], [-0.0800, 0.0], [-0.3000, 0.3500], [0.0, 0.4450], [0.0, 0.5450], [0.0, 0.6300], [0.0, 0.7300], [0.0, 0.8110]];
    let (q, x) = line::rear(t);
    let paint = |y: f32| {
        let i = shut.windows(2).position(|w| y <= w[1].y).unwrap_or(shut.len() - 2);
        shut[i].lerp(shut[i + 1], ((y - shut[i].y) / (shut[i + 1].y - shut[i].y)).clamp(0.0, 1.0))
    };
    let i = (t as usize).min(END.len() - 2);
    let k = t - i as f32;
    // Towards the paint the wall goes in a little, to stay behind it.
    let wall = WALL_X - line::shift(line::REAR_Z) - mix(0.0, 0.0035, (t * 0.5).min(1.0));
    let end = if i < 2 || i == 2 && k < 0.5 {
        // Along the step; half a step before the corner it turns up along the paint.
        let z = if i < 2 { mix(END[i][0], END[i + 1][0], k) } else { mix(END[2][0], paint(foot(-0.240) + 0.0010).z, k * 2.0) };
        v(wall, foot(z) + 0.0010, z)
    } else {
        let y = if i == 2 { mix(foot(-0.240) + 0.0010, END[3][1], k * 2.0 - 1.0) } else { mix(END[i][1], END[i + 1][1], k) };
        let p = paint(y);
        // Over the end of the paint on the wall, up to it on the pillar.
        v(p.x.max(mix(wall, p.x, ((y - 0.340) / 0.100).clamp(0.0, 1.0))), y, p.z)
    };
    let slant = { let k = ((q.at.y - line::TUB_TOP - 0.0100) / 0.0900).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) };
    let edge = line::EDGE_X - line::shift(line::REAR_Z);
    let from = q.p(x + 0.0130, 0.0095);
    let mut row = vec![q.p(x - 0.0080, 0.0100), from];
    for (p, k) in [(q.p(edge - 0.0050, 0.0100), 0.35), (q.p(edge, 0.0160), 0.50), (q.p(edge + 0.0030, 0.0300), 0.70)] {
        row.push(p.lerp(from.lerp(end, k), slant));
    }
    row.push(end);
    row
}

/// Name plate on the slope of the step. Laid per side because it must not be mirrored.
pub fn sill_name(m: &mut MeshBuffer, cage: &Anchors) {
    let (d1, d2) = (cage.at("d1"), cage.at("d2"));
    // Slope of the step across the car at `z`, from beside the painted edge up to the foot of the wall.
    let slope = |z: f32| { let e = d1.lerp(d2, (d1.z - z) / (d1.z - d2.z)); (e + v(-0.022, -0.0165, 0.0), v(TUB_X + SHEET + 0.0072 - line::shift(z), e.y + SLOPE, z)) };
    let (low, high) = slope(0.330);
    let up = high - low;
    let middle = low + up * 0.46;
    // The step is a little twisted: along the car the plate follows it beside its middle.
    let beside = |z: f32| { let (a, b) = slope(z); a.lerp(b, (middle.x + (d1.x - d2.x) / (d1.z - d2.z) * (z - middle.z) - a.x) / (b.x - a.x)) };
    let along = (beside(0.480) - beside(0.180)).normalize();
    let n = along.cross(up).normalize();
    let n = n * n.y.signum();
    for side in [1.0f32, -1.0] {
        let turn = Vec3::new(side, 1.0, 1.0);
        plates::sill(m, frame(middle * turn, n * turn, n.cross(along) * n.cross(along).y.signum() * turn));
    }
}

/// Slot between the front wheel and the door for the hinge arm and the strut: black walls, a
/// carbon cover behind it, the bracket of the hinge on the tub.
fn hinge_pillar(m: &mut MeshBuffer, cage: &Anchors) {
    let s = Surf::new(M::SatinBlackPlastic, PART);
    // Front wall, from behind the fender's edge to the back of the wheel arch.
    let rows: Vec<Vec<Vec3>> = [("dr2", 0.0, 0.9780), ("dE1", 0.0, 0.9500), ("dr3", 0.024, 0.9355), ("dr3", 0.0, 0.9355)]
        .iter()
        .map(|&(name, up, z)| {
            let e = cage.at(name) + v(0.0, up - 0.008, 0.0);
            [v(e.x - 0.012, e.y, e.z + 0.007), v(e.x - 0.022, e.y, mix(e.z, z, 0.7)), v(0.920, e.y, z), v(0.904, e.y, z)].to_vec()
        })
        .collect();
    sheet(m, s, &rows, Facets { ru: 0.006, rv: 0.020, step: STEP }, SHEET, v(0.3, 0.0, -1.0));
    // Side wall on the tub.
    let wall = |y: f32, x: f32| vec![v(x, y, 0.944), v(x, y, 0.905), v(x, y, 0.852)];
    sheet(m, s, &[wall(0.585, 0.8505), wall(0.420, 0.8535), wall(0.262, 0.8700)], Facets { ru: 0.004, rv: 0.020, step: STEP }, SHEET, Vec3::X);
    // Raised carbon panel between slot and opening, from the step up, turned in at the slot and over the top.
    let cover: Vec<Vec<Vec3>> = [(SLOT[0], 0.8712), (SLOT[0] + 0.0070, 0.8740), (0.8420, 0.8755), (0.8570, 0.8725), (0.8620, 0.8645), (SLOT[1], 0.8580)]
        .iter()
        .map(|&(z, x)| {
            let at = |y: f32| v(x - line::lean(y), y, z);
            [at(0.2620), at(0.4400), at(0.5700), at(TOP - 0.0100), v(0.8420, TOP + 0.0030, z), v(0.8260, TOP + 0.0036, z)].to_vec()
        })
        .collect();
    let mut cover = Sheet::new(Surf::new(M::CarbonTwillSatin, PART), &cover, Facets { ru: 0.007, rv: 0.006, step: STEP }, SHEET, Vec3::X);
    for q in &mut cover.mesh.vertices {
        // Upright weave, as on the photographs.
        let (p, n) = (q.pos(), q.n());
        let over = p.y > TOP - 0.004;
        q.uv = [p.z, p.y + if over { 0.8700 - line::lean(p.y) - p.x } else { 0.0 }];
        let warp = if over { Vec3::Z } else { v(-n.z, 0.0, n.x) };
        q.tangent = svj_core::vertex::oct_encode((warp - n * n.dot(warp)).normalize_or(Vec3::Z));
    }
    cover.add(m);

    // Hinge bracket: two cheeks round the arm's eye, joined ahead of it, on a foot on the tub.
    let (pivot, a) = (DOOR_L.pivot, DOOR_L.axis.normalize());
    let cast = Surf::new(M::SatinBlackPlastic, PART);
    for (d, t) in [(0.0130, 0.0055), (-0.0210, 0.0080)] {
        // Local x runs towards the tail.
        let o = hull(&[(v2(0.0, 0.0), 0.0200), (v2(-0.0300, 0.0060), 0.0110)], 40);
        drilled_plate(m, cast, frame(pivot + a * d, a, Vec3::Y), &o, &[(v2(0.0, 0.0), 0.0088)], t, 0.0012);
    }
    let web = hull(&[(v2(-0.0320, 0.0110), 0.0060), (v2(-0.0330, 0.0010), 0.0060)], 24);
    extrude(m, cast, frame(pivot - a * 0.0210, a, Vec3::Y), &web, &[], 0.0395, 0.0012);
    hex_bolt(m, cast.with(M::HardwareBlackOxide), frame(pivot + a * 0.0185, a, Vec3::Y), 0.0140, true);
    pin(m, cast.with(M::SteelPolished), axis(pivot + a * 0.0190, -a), 0.0082, 0.0400, 0.0008, 28);
    let block = |c: Vec3, w: f32, h: f32| [(-w, -h), (w, -h), (w, h), (-w, h)].map(|(z, y)| c + v(0.0, y, z)).to_vec();
    let side = pivot - a * 0.0235;
    let rows = [block(side, 0.0170, 0.0150), block(side + v(-0.020, 0.004, -0.018), 0.0190, 0.0140), block(v(0.798, 0.695, 0.955), 0.0260, 0.0140), block(v(0.770, 0.687, 0.925), 0.0260, 0.0140)];
    solid_rounded(m, cast, &rows, Facets { ru: 0.005, rv: 0.008, step: STEP }, 0.002);
    let foot = frame(v(0.782, 0.6705, 0.910), Vec3::Y, Vec3::Z);
    extrude(m, cast, foot, &rounded(&[v2(-0.036, -0.044), v2(0.036, -0.044), v2(0.036, 0.034), v2(-0.036, 0.034)], 0.008, 4), &[], 0.0120, 0.0018);
    for (x, y) in [(-0.025, -0.034), (0.025, -0.034)] {
        hex_bolt(m, cast.with(M::HardwareBlackOxide), shift(foot, x, y, 0.0120), 0.0090, true);
    }
    // Lid over the foot, from under the leather at the end of the dash to the arm, which swings past its outer edge.
    let lid: Vec<Vec<Vec3>> = [(0.8605, -0.094), (0.8605, -0.048), (0.8680, -0.004), (0.950, 0.0), (1.030, 0.0), (1.090, -0.004), (1.096, -0.030)]
        .iter()
        .map(|&(z, d)| [(0.7900, 0.7205), (0.8080, 0.7215), (0.8215, 0.7210), (0.8285, 0.7090)].map(|(x, y)| v(x, y + d, z)).to_vec())
        .collect();
    sheet(m, s, &lid, Facets { ru: 0.005, rv: 0.008, step: STEP }, SHEET, Vec3::Y);
    // Lower ball stud of the strut, on the side wall.
    let ball = DOOR_STRUT_L[0];
    pin(m, cast.with(M::SteelPolished), axis(v(0.862, ball.y, ball.z), Vec3::X), 0.0034, ball.x - 0.864, 0.0004, 18);
    lathe(m, cast.with(M::SteelPolished), axis(ball, Vec3::X), &half_round(0.0053), 18);
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Outer end of the carbon behind the door, upwards: just under the edge of the paint.
fn shut_line() -> Vec<Vec3> {
    // Beside the wall of the sill that is inwards, further up backwards.
    shut_pillar::PAINT.map(|p| p + v(-0.0060, 0.0, -0.0036).lerp(v(0.0010, 0.0, -0.0040), ((p.y - 0.400) / 0.060).clamp(0.0, 1.0))).to_vec()
}

/// Glass edge of the opening, from the foot of the corner glass over the roof to the quarter glass.
pub fn glass_line(cage: &Anchors) -> Vec<Vec3> {
    cage.all("ap2o ap3o cr1o cr2o")
}

/// Black trim between the outer skin and the roof frame.
fn cant_rail(m: &mut MeshBuffer, cage: &Anchors) {
    let mut line = vec![cage.at("ap1o") + v(0.004, -0.014, 0.03)];
    line.extend(glass_line(cage));
    line.push(cage.at("cr3o"));
    let rows: Vec<Vec<Vec3>> = line.iter().map(|p| [v(-0.006, -0.0050, 0.0), v(-0.018, -0.0130, 0.0), v(-0.046, -0.0170, 0.0), v(-0.068, -0.0060, 0.0)].map(|d| *p + d).to_vec()).collect();
    sheet(m, Surf::new(M::SatinBlackPlastic, PART), &rows, Facets { ru: 0.006, rv: 0.050, step: STEP }, SHEET, -Vec3::Y);
}
