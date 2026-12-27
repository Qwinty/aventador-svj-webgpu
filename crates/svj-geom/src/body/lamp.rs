//! Headlamp behind the clear lens: gloss visor, Y light guide in a black frame, projector, clear LED cells in
//! hexagonal sockets. The guide is `DrlEmitterWhite`; its uv holds the distance from the fork and from the edge.
//! The corners were solved from three close-up frames.
use super::rear::kit::Patch;
use super::solid::*;
use super::trace::Trace;
use crate::hardware::{extrude, fillet, frame, lathe as turn, ring_profile, rounded, weld_normals, Surf};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::f32::consts::{FRAC_PI_3, PI};
use std::ops::RangeInclusive;
use svj_core::{MaterialId as M, PartId as P, SurfaceVertex};

/// Metres on the plane of the lens (`u` outboard, `v` up and back) and depth under the lens.
type Uvd = [f32; 3];
const PART: P = P::LampStatic;

/// Corners of the lens with the width of the black border along the edge that starts there.
const RIM: [(f32, f32, f32); 6] = [(-0.1218, -0.0788, 0.0065), (-0.0044, -0.1512, 0.0060), (0.1134, -0.0769, 0.0020), (0.1744, 0.2592, 0.0080), (-0.0514, 0.0578, 0.0080), (-0.1102, -0.0100, 0.0065)];
/// Radius of the polished edge inside the border.
const EDGE: f32 = 0.0012;
/// Width and depth of the cover's cut edge inside it; the photographs show two fine lines 3 to 4 mm apart.
const COVER: (f32, f32) = (0.0024, 0.0026);
/// Gloss panel in the outer lower corner.
const WEDGE: [Uvd; 5] = [[0.1235, 0.0040, 0.0035], [0.1185, -0.0350, 0.0035], [0.1050, -0.0800, 0.0035], [0.0580, -0.1120, 0.0035], [0.0745, -0.0580, 0.0035]];
/// Lower edge of the visor from the tip of the Y to the inboard corner, each with its partner on the upper edge.
const VISOR: [[(f32, f32); 2]; 6] = [
    [(0.1590, 0.2000), (0.1645, 0.2360)],
    [(0.1215, 0.1480), (0.0905, 0.1720)],
    [(0.0905, 0.1240), (0.0580, 0.1420)],
    [(0.0465, 0.0880), (0.0150, 0.1040)],
    [(-0.0519, 0.0107), (-0.0510, 0.0435)],
    [(-0.0925, -0.0210), (-0.0975, -0.0135)],
];
/// Section of the visor from its upper edge: share of the width, depth. Three fine ridges, then a hollow band.
const VISOR_SECTION: [(f32, f32); 19] = [
    (0.0, 0.0050), (0.115, 0.0050), (0.130, 0.0062), (0.160, 0.0062), (0.172, 0.0052), (0.196, 0.0052), (0.208, 0.0066), (0.238, 0.0066), (0.250, 0.0056), (0.274, 0.0056),
    (0.286, 0.0072), (0.330, 0.0074), (0.480, 0.0082), (0.640, 0.0085), (0.800, 0.0083), (0.940, 0.0076), (0.975, 0.0076), (0.992, 0.0079), (1.0, 0.0084),
];
const PROJECTOR: Uvd = [0.0670, 0.1200, 0.0530];
const LEDS: [Uvd; 7] = [[-0.0545, 0.0050, 0.015], [-0.0415, -0.0196, 0.0175], [-0.0285, -0.0442, 0.020], [-0.0155, -0.0687, 0.022], [-0.0795, -0.0195, 0.018], [-0.0662, -0.0440, 0.020], [-0.0530, -0.0685, 0.022]];
/// The cells of each housing block, from the light guide inwards.
const ROWS: [&[usize]; 4] = [&[0], &[1, 4], &[2, 5], &[3, 6]];
/// From the face of a cell to the lip of its cup.
const STALK: f32 = 0.0170;
/// Bevel of the socket's face, outside and round the cup.
const BEVEL: f32 = 0.0007;
/// Half the size of the socket around one cell.
const HOUSING: Vec2 = Vec2::new(0.0120, 0.0110);
/// Ribbed tiles along the lower inboard wall: a row of four and a row of two.
const TILES: [&[Uvd]; 2] = [&[[-0.0205, -0.0985, 0.028], [-0.0342, -0.0943, 0.028], [-0.0465, -0.0913, 0.028], [-0.0582, -0.0876, 0.028]], &[[-0.0678, -0.0704, 0.028], [-0.0800, -0.0675, 0.028]]];
/// Black panel that carries the cells, from the inboard wall to the light guide.
const LED_PANEL: [(f32, f32); 6] = [(-0.1000, -0.0250), (-0.0450, 0.0250), (0.0050, -0.0400), (0.0000, -0.1250), (-0.0400, -0.1240), (-0.1020, -0.0780)];

/// Tells the shader that a part made of `LampCell` belongs to a clear cell.
const CELL_MARK: f32 = 7.0;

/// Light guide. The tip hides under the visor, the foot lies right under the lens, the fork sinks deep.
mod guide {
    use super::Uvd;
    /// Outline, counter-clockwise from the outer corner of the tip.
    pub const OUTLINE: [Uvd; 14] = [
        [0.1585, 0.1990, 0.0128], [0.1438, 0.1870, 0.0150], // tip
        [0.1160, 0.0715, 0.0120], [0.0498, -0.0095, 0.0360], // inner bend, crotch
        [-0.0040, 0.1062, 0.0290], [-0.0162, 0.1008, 0.0285], [-0.0312, 0.0942, 0.0340], // top of the upright
        [0.0208, -0.0330, 0.0380], [-0.0030, -0.1200, 0.0140], [0.0025, -0.1385, 0.0080], // root, heel
        [0.0106, -0.1349, 0.0080], [0.0430, -0.1205, 0.0080], // foot
        [0.0620, -0.0480, 0.0135], [0.1285, 0.0390, 0.0115], // fork, outer bend
    ];
    /// The ridges of upright and foot meet here; its place in the lists of faces is after the outline.
    pub const HUB: Uvd = [0.0400, -0.0261, 0.0290];
    pub const FACES: [&[usize]; 8] = [&[0, 1, 2, 13], &[13, 2, 3, 12], &[12, 14, 10, 11], &[3, 14, 12], &[14, 7, 8, 10], &[10, 8, 9], &[3, 4, 5, 14], &[14, 5, 6, 7]];
    pub const THICK: f32 = 0.0110;
    /// Radius of the edge, and the engraved line that follows it: distance from the edge and depth.
    pub const ROUND: f32 = 0.0024;
    pub const LINE: [(f32, f32); 4] = [(0.0042, 0.0), (0.0039, 0.0006), (0.0035, 0.0006), (0.0032, 0.0)];
}

/// Vertices of the finished left lens.
pub fn lens(m: &MeshBuffer) -> Vec<Vec3> {
    let clear = |v: &&svj_core::SurfaceVertex| v.material() == M::LampLensClear as u32 && v.pos().x > 0.0 && v.pos().z > 0.0;
    m.vertices.iter().filter(clear).map(|v| v.pos()).collect()
}

pub fn build(m: &mut MeshBuffer, body: &Trace, lens: &[Vec3]) {
    let pl = Plane::new(Vec3::new(0.6558, 0.5887, 2.0645), Vec3::X, Vec3::new(0.2624, 0.8303, 0.4916));
    let look = Vec3::new(0.12, 0.16, 0.98).normalize();
    let at = |[u, v, d]: Uvd| body.along(pl.at(u, v, 0.15), -pl.n) - pl.n * d;
    let facing = |mut ring: Vec<Vec3>| {
        if area_normal(&ring).dot(pl.n) < 0.0 {
            ring.reverse();
        }
        ring
    };
    let on = |q: &[(f32, f32)], d: f32| facing(q.iter().map(|&(u, v)| at([u, v, d])).collect());

    // The housing follows the lens as it came out, not as it was drawn.
    let rim_at = RIM.map(|(u, v, _)| at([u, v, 0.0]));
    let mid = rim_at.iter().sum::<Vec3>() / RIM.len() as f32;
    let corners = rim_at.map(|q| {
        let far = q + (q - mid) * 0.15;
        *lens.iter().min_by(|a, b| a.distance_squared(far).total_cmp(&b.distance_squared(far))).unwrap() - look * 0.0040
    });

    // Black border glued to the lens, then two steps down to the floor of the housing.
    let sink = |ring: &[Vec3], narrow: f32, d: f32| inset(ring, narrow).iter().map(|q| *q - pl.n * d).collect::<Vec<_>>();
    let rim = inset(&corners, 0.0035);
    let border: Vec<Vec3> = inset_edges(&rim, &RIM.map(|r| r.2)).iter().map(|q| *q - pl.n * 0.0005).collect();
    let rounded = sink(&border, EDGE, EDGE);
    let inner = sink(&rounded, COVER.0, COVER.1);
    let step = sink(&inner, 0.0009, 0.0060);
    let ledge = sink(&step, 0.0030, 0.0010);
    let neck = sink(&ledge, 0.0010, 0.0100);
    skin(m, &[border.clone(), rim], M::GlossBlack);
    // The cover's polished edge: a rounded shoulder, so that some part of it mirrors a softbox from every side.
    let shoulder: Vec<Vec<Vec3>> = (0..=6).rev().map(|i| (i as f32 * 15.0).to_radians().sin_cos()).map(|(a, b)| sink(&border, EDGE * a, EDGE * (1.0 - b))).collect();
    skin(m, &shoulder, M::Chrome);
    // Through it one sees the thickness of the cover: a pale band between the shoulder and a second, finer edge.
    skin(m, &[inner.clone(), rounded], M::ProjectorLens);
    let bead: Vec<Vec<Vec3>> = [90.0f32, 60.0, 30.0, 0.0].map(|a| a.to_radians().sin_cos()).map(|(a, b)| sink(&inner, 0.0005 * a, 0.0005 * (1.0 - b))).to_vec();
    skin(m, &bead, M::Chrome);
    skin(m, &[step.clone(), bead[0].clone()], M::GlossBlack);
    skin(m, &[ledge.clone(), step], M::SatinBlackPlastic);
    skin(m, &[neck.clone(), ledge], M::GlossBlack);
    cup(m, &neck, look * -0.100, 0.004, M::GlossBlack, M::GlossBlack, PART);
    smooth(m, 40.0, |m| prism(m, &facing(WEDGE.map(at).to_vec()), 0.0100, 0.0012, M::GlossBlack, PART));

    visor(m, &at, pl.n);
    light_guide(m, &at, look);
    projector(m, at(PROJECTOR), look, &neck, |q| (q - body.along(q + pl.n * 0.15, -pl.n)).dot(-pl.n));

    // Grey fin between the arm's tip and the visor.
    let [fin_a, fin_b, fin_c] = [[0.1425, 0.1850, 0.0190], [0.1210, 0.1470, 0.0180], [0.1290, 0.1250, 0.0200]].map(at);
    prism(m, &facing(vec![fin_a, fin_b, fin_c]), 0.0060, 0.0005, M::LampReflectorDark, PART);

    // Gloss boxes run inboard from the upright, each up to the block that carries a row of cells.
    prism(m, &on(&LED_PANEL, 0.046), 0.004, 0.001, M::GlossBlack, PART);
    let front = Plane::new(at(LEDS[0]), Vec3::X, look);
    let (top, root) = (at(guide::OUTLINE[6]), at(guide::OUTLINE[7]));
    for (row, t) in ROWS.iter().zip([0.18, 0.41, 0.64, 0.87]) {
        let cells: Vec<Plane> = row.iter().map(|&i| Plane { o: at(LEDS[i]), ..front }).collect();
        housing(m, &cells);
        for c in &cells {
            cell(m, *c);
        }
        let a = top.lerp(root, t) + Vec3::new(-0.0045, -0.0065, 0.0) - look * 0.004;
        let tab = Plane::new(a + Vec3::Y * 0.0062, Vec3::X, look);
        let half = front.v * 0.0088;
        let end = tab.at(-0.0088, 0.0, -0.0030);
        // From the side its near end stands before the socket, so its face leans outboard.
        let inner = cells[0].at(HOUSING.x + 0.0008, 0.0, 0.0040 - STALK);
        gloss_box(m, &[inner - half, end - half * 0.8, end + half * 0.8, inner + half], 0.0220, 0.0009);
        let first = m.vertices.len();
        smooth(m, 50.0, |m| prism(m, &[(-0.0085, -0.0055), (0.0, -0.0055), (0.0, 0.0060), (-0.0085, 0.0060)].map(|(x, y)| tab.at(x, y, 0.0)), 0.004, 0.0005, M::LampCell, PART));
        // Only the face stands in the light of the Y; the sides look past it.
        for v in &mut m.vertices[first..] {
            let q = tab.uv(v.pos());
            v.uv = [(-q.x).max(0.0) + (q.y + 0.0055).max(0.0) * 0.5 + 0.030 * (1.0 - v.n().dot(look)).clamp(0.0, 1.0), CELL_MARK + 3.0];
        }
    }
    let lean = (look + Vec3::new(0.34, 0.26, 0.0)).normalize();
    for row in TILES {
        tiles(m, &row.iter().map(|&q| at(q)).collect::<Vec<_>>(), lean);
    }
}

/// Outline moved inwards in its own plane, every edge by its own distance.
fn inset_edges(p: &[Vec3], d: &[f32]) -> Vec<Vec3> {
    let (n, k) = (area_normal(p), p.len());
    let side = |i: usize| n.cross((p[(i + 1) % k] - p[i]).normalize());
    (0..k)
        .map(|i| {
            let j = (i + k - 1) % k;
            let (a, b) = (side(j), side(i));
            let c = a.dot(b);
            p[i] + (a * (d[j] - d[i] * c) + b * (d[i] - d[j] * c)) / (1.0 - c * c)
        })
        .collect()
}

/// Builds something out of flat faces and rounds the shading where they meet at less than `crease` degrees.
fn smooth(m: &mut MeshBuffer, crease: f32, build: impl FnOnce(&mut MeshBuffer)) {
    let first = m.vertices.len();
    build(m);
    weld_normals(m, first, crease);
}

/// Faces between rows of points that go round counter-clockwise, from the middle outwards.
fn rows(m: &mut MeshBuffer, r: &[Vec<Vec3>], mat: M) {
    for w in r.windows(2) {
        for i in 0..w[0].len() {
            let j = (i + 1) % w[0].len();
            quad(m, [w[0][i], w[1][i], w[1][j], w[0][j]], mat, PART);
        }
    }
}
fn skin(m: &mut MeshBuffer, r: &[Vec<Vec3>], mat: M) {
    smooth(m, 50.0, |m| rows(m, r, mat));
}

/// Gloss band along the upper edge with fine ridges, and a bright line along its lower edge.
fn visor(m: &mut MeshBuffer, at: &impl Fn(Uvd) -> Vec3, n: Vec3) {
    let row = |(t, d): (f32, f32)| VISOR.map(|[lo, up]| Vec2::from(up).lerp(lo.into(), t)).map(|q| at([q.x, q.y, d]));
    let strip = |m: &mut MeshBuffer, a: &[Vec3; 6], b: &[Vec3; 6], mat: &dyn Fn(usize) -> M| {
        for i in 0..a.len() - 1 {
            quad(m, [a[i], a[i + 1], b[i + 1], b[i]], mat(i), PART);
        }
    };
    let section = VISOR_SECTION.map(row);
    smooth(m, 62.0, |m| section.windows(2).for_each(|w| strip(m, &w[0], &w[1], &|_| M::GlossBlack)));
    // The line is a round bead, so some part of it catches light from every side.
    let bead = [0.0, 22.5, 45.0, 67.5, 90.0f32].map(|a| row((1.0 + 0.026 * a.to_radians().sin(), 0.0106 - 0.0022 * a.to_radians().cos())));
    smooth(m, 62.0, |m| bead.windows(2).for_each(|w| strip(m, &w[0], &w[1], &|i| if i == 0 { M::DrlEmitterWhite } else { M::Chrome })));
    let lip = bead[bead.len() - 1];
    strip(m, &lip, &lip.map(|q| q - n * 0.0030), &|_| M::GlossBlack);
}

/// Plate with a round opening, the projector in it, and engraved arcs around it.
fn projector(m: &mut MeshBuffer, c: Vec3, look: Vec3, neck: &[Vec3], depth: impl Fn(Vec3) -> f32) {
    // The plate fills the housing's section between the lens, the floor and the light guide's upright.
    let mut outline: Vec<Vec3> = neck.iter().map(|q| *q - look * (*q - c).dot(look)).collect();
    outline = clip(&outline, |q| (q - c).x + 0.060);
    outline = clip(&outline, |q| (q - c).y + 0.050);
    outline = clip(&outline, |q| 0.060 - (q - c).y);
    outline = clip(&outline, |q| depth(q) - 0.0185);
    let plate = frame(c - look * 0.004, look, Vec3::Y);
    let flat = |q: Vec3| plate.inverse().transform_point3(q).truncate();
    let mut outline: Vec<Vec2> = inset(&outline, 0.0015).into_iter().map(flat).collect();
    if crate::hardware::area(&outline) < 0.0 {
        outline.reverse();
    }
    let s = |mat: M| Surf::new(mat, PART);
    for piece in around(&outline, flat(c), 0.0402) {
        extrude(m, s(M::GlossBlack), plate, &piece, &[], 0.0030, 0.0008);
    }

    const SEGS: usize = 120;
    let on = frame(c, look, Vec3::Y);
    // As the close photograph of the red car shows it: a round gloss bezel, inside it one smooth satin cone down to the
    // lens. In steps it breaks into the dark and bright pieces it mirrors, polished (roughness under 0.06) into dots in
    // real time, and brushed metal shows streaks. No pane before the lens: that one and the cover threw the image of the
    // Y to and fro between them, a hard bar across the lens.
    turn(m, s(M::GlossBlack), on, &ring_profile(0.0337, 0.0396, -0.030, 0.0074, 0.0022), SEGS);
    let mut cone = vec![v2(0.0338, 0.0040), v2(0.0337, 0.0062), v2(0.0334, 0.0067), v2(0.0330, 0.0067), v2(0.0327, 0.0063)];
    cone.extend((1..=10).map(|i| i as f32 / 10.0).map(|t| v2(0.0327 - 0.0081 * t.powf(1.25), 0.0063 - 0.0180 * t)));
    turn(m, s(M::AluminumForged), on, &cone, SEGS);
    // A strongly domed lens. The shader draws bowl, cut-off blade and lamp behind it along the refracted ray.
    let first = m.vertices.len();
    turn(m, s(M::LampCell), on, &arc(0.0241, 0.0120, -0.0112, 24), SEGS);
    m.vertices[first..].iter_mut().for_each(|v| v.uv = [0.0, CELL_MARK + 2.4]);
    for (r, d, faint) in [(0.0333, 0.0068, 1.6)] {
        let round: Vec<Vec3> = (0..=SEGS).map(|i| Vec2::from_angle(i as f32 / SEGS as f32 * 2.0 * PI) * r).map(|q| Plane::new(c, Vec3::X, look).at(q.x, q.y, d)).collect();
        lit_edge(m, &round, look, faint);
    }
    let front = Plane::new(c, Vec3::X, look);
    // Engraved arcs between the projector and the upright.
    let inside = |q: Vec2| {
        let k = outline.len();
        (0..k).all(|i| (outline[(i + 1) % k] - outline[i]).normalize().perp_dot(q - outline[i]) > 0.0022)
    };
    const STEPS: usize = 72;
    for k in 0..22 {
        let r = 0.0418 + 0.0014 * k as f32;
        let p = |i: usize, r: f32| Vec2::from_angle((150.0 + 160.0 * i as f32 / STEPS as f32).to_radians()) * r;
        for i in 0..STEPS {
            if [p(i, r), p(i + 1, r), p(i, r + 0.0010), p(i + 1, r + 0.0010)].iter().all(|q| inside(flat(front.at(q.x, q.y, 0.0)))) {
                let on = |i: usize, r: f32, d: f32| front.at(p(i, r).x, p(i, r).y, d);
                let (a, b, c) = ([on(i, r, -0.0009), on(i + 1, r, -0.0009)], [on(i, r + 0.0005, -0.0004), on(i + 1, r + 0.0005, -0.0004)], [on(i, r + 0.0010, -0.0009), on(i + 1, r + 0.0010, -0.0009)]);
                quad(m, [a[0], b[0], b[1], a[1]], M::GlossBlack, PART);
                quad(m, [b[0], c[0], c[1], b[1]], M::GlossBlack, PART);
            }
        }
    }
    // Bright bracket on the outer side.
    smooth(m, 50.0, |m| prism(m, &[(0.0385, 0.0290), (0.0300, 0.0270), (0.0370, 0.0095), (0.0455, 0.0150)].map(|(x, y)| front.at(x, y, 0.004)), 0.0090, 0.0012, M::AluminumForged, PART));
}

/// Part of a flat outline where `keep` is positive.
fn clip(p: &[Vec3], keep: impl Fn(Vec3) -> f32) -> Vec<Vec3> {
    let mut out = vec![];
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (ka, kb) = (keep(a), keep(b));
        if ka >= 0.0 {
            out.push(a);
        }
        if (ka >= 0.0) != (kb >= 0.0) {
            out.push(a.lerp(b, ka / (ka - kb)));
        }
    }
    out
}

/// Thick Y of frosted plastic with rounded edges and an engraved line along them, seated in a black frame.
fn light_guide(m: &mut MeshBuffer, at: &impl Fn(Uvd) -> Vec3, look: Vec3) {
    use guide::*;
    let mut points: Vec<Vec3> = OUTLINE.map(at).to_vec();
    points.push(at(HUB));
    let k = OUTLINE.len();
    let planes = FACES.map(|f| {
        let ring: Vec<Vec3> = f.iter().map(|&i| points[i]).collect();
        (ring.iter().sum::<Vec3>() / ring.len() as f32, area_normal(&ring))
    });
    let along = |a: Vec3, b: Vec3| (b - a - look * (b - a).dot(look)).normalize();
    // The outline moved inwards by `d` on the folded faces, or outwards in front of them, then sunk by `down`.
    let ring = |d: f32, down: f32| -> Vec<Vec3> {
        (0..k)
            .map(|i| {
                let p = points[i];
                let (a, b) = (look.cross(along(points[(i + k - 1) % k], p)), look.cross(along(p, points[(i + 1) % k])));
                let mitre = (a + b).normalize();
                let q = p + mitre * (d / mitre.dot(a).max(0.45));
                if d <= 0.0 {
                    return q - look * down;
                }
                // The face the point has moved onto carries it.
                let holds = |f: &[usize]| {
                    let Some(j) = f.iter().position(|&x| x == i) else { return false };
                    let (next, last) = (points[f[(j + 1) % f.len()]] - p, points[f[(j + f.len() - 1) % f.len()]] - p);
                    next.cross(mitre).dot(look) >= 0.0 && mitre.cross(last).dot(look) >= 0.0
                };
                let (c, n) = planes[FACES.iter().position(|f| holds(f)).unwrap()];
                let drop = |q: Vec3| (c - q).dot(n) / look.dot(n);
                q + look * (drop(q) - drop(p) - down)
            })
            .collect()
    };
    let first = m.vertices.len();
    smooth(m, 34.0, |m| {
        let mut middle = ring(LINE[0].0, LINE[0].1);
        middle.push(points[k]);
        for f in FACES {
            polygon(m, &f.iter().map(|&i| middle[i]).collect::<Vec<_>>(), M::DrlEmitterWhite, PART);
        }
        let mut section: Vec<Vec<Vec3>> = LINE.iter().map(|&(d, down)| ring(d, down)).collect();
        let (shoulder, side) = (ring(ROUND, 0.0), ring(0.0, ROUND));
        for i in 0..=5 {
            let t = i as f32 / 5.0;
            section.push((0..k).map(|j| shoulder[j].lerp(points[j], t).lerp(points[j].lerp(side[j], t), t)).collect());
        }
        section.push(ring(0.0, THICK));
        rows(m, &section, M::DrlEmitterWhite);
    });
    let flat = |p: Vec3| p - look * p.dot(look);
    for v in &mut m.vertices[first..] {
        let p = flat(v.pos());
        let edge = (0..k)
            .map(|i| (flat(points[i]), flat(points[(i + 1) % k])))
            .map(|(a, b)| p.distance(a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0)))
            .fold(LINE[0].0, f32::min);
        // On the side walls the depth under the shoulder takes the place of the distance from the edge.
        let down = (0..k)
            .map(|i| (points[i], points[(i + 1) % k]))
            .map(|(a, b)| (a, b, ((p - flat(a)).dot(flat(b) - flat(a)) / (flat(b) - flat(a)).length_squared()).clamp(0.0, 1.0)))
            .min_by(|x, y| p.distance(flat(x.0.lerp(x.1, x.2))).total_cmp(&p.distance(flat(y.0.lerp(y.1, y.2)))))
            .map_or(0.0, |(a, b, h)| (a.lerp(b, h) - v.pos()).dot(look) - ROUND);
        v.uv = [p.distance(flat(points[k])), if edge < 1e-4 && down > 0.0 { -down } else { edge }];
    }
    // Frame around it and the trays behind.
    skin(m, &[ring(-0.0005, THICK + 0.004), ring(-0.0005, 0.0036), ring(-0.0008, 0.0031), ring(-0.0015, 0.0031), ring(-0.0019, 0.0037), ring(-0.0019, THICK + 0.004)], M::GlossBlack);
    for (arm, depth) in [(&[0, 1, 2, 13][..], 0.018), (&[13, 2, 3, 12], 0.022), (&[12, 3, 7, 8, 9, 10, 11], 0.028), (&[3, 4, 5, 6, 7], 0.038)] {
        let tray: Vec<Vec3> = arm.iter().map(|&i| points[i] - look * (THICK - 0.0008)).collect();
        prism(m, &inset(&tray, -0.0018), depth, 0.001, M::GlossBlack, PART);
    }
}

fn hexagon(r: f32) -> Vec<Vec2> {
    rounded(&(0..6).map(|k| Vec2::from_angle(k as f32 * FRAC_PI_3) * r).collect::<Vec<_>>(), r * 0.09, 3)
}

/// Radius of a cell over its corners, and of the cup it stands in.
const CELL: f32 = 0.0084;
const CUP: f32 = 0.0107;

/// Flat clear bar that carries a cell, from its lower half: half width, bottom and top. Two photographs from the side show
/// 0.35 to 0.40 of the lens height; seen from the front the lens hides it.
const BAR: (f32, f32, f32) = (0.0050, -0.0066, -0.0011);

/// LED cell: a clear disc 2.7 mm thick (thicker ones look like pegs) with ribs under its face, on a flat clear bar that comes out of a black socket. The ribbed
/// part is opaque and drawn as clear plastic; its uv holds the distance from the rim and `CELL_MARK`.
fn cell(m: &mut MeshBuffer, c: Plane) {
    let (r, length) = (CELL, STALK);
    let ring = |r: f32, d: f32| hexagon(r).iter().map(|q| c.at(q.x, q.y, d)).collect::<Vec<_>>();
    smooth(m, 50.0, |m| {
        polygon(m, &ring(r - 0.0007, 0.0023), M::LampLensClear, PART);
        rows(m, &[ring(r - 0.0007, 0.0023), ring(r - 0.0002, 0.0021), ring(r, 0.0016), ring(r, 0.0002)], M::LampLensClear);
    });
    let first = m.vertices.len();
    skin(m, &[ring(r - 0.0008, 0.0004), ring(r, 0.0002), ring(r, 0.0), ring(r - 0.0004, -0.0004)], M::LampCell);
    polygon(m, &ring(r - 0.0004, -0.0004).into_iter().rev().collect::<Vec<_>>(), M::GlossBlack, PART);
    ribbed(m, c.shifted(0.0005), r - 0.0009, 7, 0.10, M::LampCell);
    for v in &mut m.vertices[first..] {
        let q = c.uv(v.pos());
        let out = (0..6).map(|k| Vec2::from_angle((k as f32 + 0.5) * FRAC_PI_3).dot(q)).fold(0.0, f32::max);
        v.uv = [(r * 0.75f32.sqrt() - out).max(0.0), CELL_MARK];
    }
    // Real panes would mirror the studio in real time even this deep inside the lamp.
    let first = m.vertices.len();
    let (wide, low, high) = BAR;
    let corners = [(-wide, low), (wide, low), (wide, high), (-wide, high)].map(|(x, y)| Vec2::new(x, y));
    let bars = [-0.0004, -length - 0.0060].map(|d| corners.map(|q| c.at(q.x, q.y, d)));
    for k in 0..4 {
        let (a, b) = (k, (k + 1) % 4);
        let mid = |r: &[Vec3]| (r[a] + r[b]) * 0.5;
        quad(m, [bars[0][a], bars[1][a], mid(&bars[1]), mid(&bars[0])], M::LampCell, PART);
        quad(m, [mid(&bars[0]), mid(&bars[1]), bars[1][b], bars[0][b]], M::LampCell, PART);
    }
    for v in &mut m.vertices[first..] {
        let q = c.uv(v.pos());
        // The upper edges shine less.
        let edge = corners.iter().map(|k| q.distance(*k) + if k.y > low { 0.0004 } else { 0.0 }).fold(f32::MAX, f32::min);
        v.uv = [edge, CELL_MARK + 1.0 + ((c.o - v.pos()).dot(c.n) / length).clamp(0.0, 1.0)];
    }
    // Socket, sunk in the housing block: black, without an outline, or the cell looks like a peg.
    let cone = [(1.0, 0.0), (0.985, -0.0012), (0.93, -0.0040), (0.82, -0.0068), (0.66, -0.0088), (0.50, -0.0094)];
    rows(m, &cone.map(|(k, d)| ring(CUP * k, d - length - BEVEL)).into_iter().rev().collect::<Vec<_>>(), M::GlossBlack);
}

/// Fine polished edge along a line of points, 0.6 mm wide, facing `n`: `CELL_MARK` makes the shader light it in places.
fn lit_edge(m: &mut MeshBuffer, line: &[Vec3], n: Vec3, faint: f32) {
    let first = m.vertices.len();
    for w in line.windows(2) {
        let side = n.cross(w[1] - w[0]).normalize() * 0.0003;
        let up = n * 0.00015;
        quad(m, [w[0] - side + up, w[1] - side + up, w[1] + side + up, w[0] + side + up], M::LampCell, PART);
    }
    for v in &mut m.vertices[first..] {
        v.uv = [0.0, CELL_MARK + faint];
    }
}

/// Gloss black box from the socket (first and last point) to the upright; the shader lights its bevels and, as in the
/// photographs, faintly the upper edge alone. Lit all round, it reads as a frame that floats.
fn gloss_box(m: &mut MeshBuffer, p: &[Vec3], depth: f32, bevel: f32) {
    let n = area_normal(p);
    let down = |d: f32| p.iter().map(|q| *q - n * d).collect::<Vec<_>>();
    let top = inset(p, bevel);
    let face = inset(&top, EDGE_SEEN);
    let first = m.vertices.len();
    polygon(m, &face, M::LampCell, PART);
    rows(m, &[face.clone(), top.clone(), down(bevel)], M::LampCell);
    let off = |p: Vec3, a: Vec3, b: Vec3| p.distance(a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0));
    for v in &mut m.vertices[first..] {
        let p = v.pos();
        v.uv = [off(p, top[2], top[3]) + 0.0005, CELL_MARK + 2.2];
    }
    rows(m, &[down(bevel), down(depth)], M::GlossBlack);
}
/// The lit edge has faded this far from it.
const EDGE_SEEN: f32 = 0.0016;

/// Carrier of a row of cells: a closed gloss block round every cup, with a rounded outline and bevelled edges, and
/// between two of them a lower bridge.
fn housing(m: &mut MeshBuffer, cells: &[Plane]) {
    let c = cells[0];
    let deep = |q: &Plane| (q.o - c.o).dot(c.n);
    let low = cells.iter().map(deep).fold(0.0, f32::min) - STALK - 0.0200;
    let block = |m: &mut MeshBuffer, o: Vec2, half: Vec2, lip: f32, cup: &[Vec<Vec2>]| {
        let outline = rounded(&[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| half * Vec2::new(x, y)), 0.0016, 4);
        let base = Mat4::from_cols(c.u.extend(0.0), c.v.extend(0.0), c.n.extend(0.0), c.at(o.x, o.y, low).extend(1.0));
        let first = m.vertices.len();
        extrude(m, Surf::new(M::GlossBlack, PART), base, &outline, cup, lip - low, BEVEL);
        // The face carries the faint sheen of the carrier, but no line: in the photographs the sockets vanish in the black.
        for v in m.vertices[first..].iter_mut().filter(|v| v.n().dot(c.n) > 0.9) {
            v.material_part = v.material_part & !0xffff | M::LampCell as u32;
            v.uv = [EDGE_SEEN, CELL_MARK + 2.2];
        }
    };
    for q in cells {
        block(m, c.uv(q.o), HOUSING, deep(q) - STALK, &[hexagon(CUP)]);
    }
    for w in cells.windows(2) {
        let (a, b) = (c.uv(w[0].o), c.uv(w[1].o));
        let half = Vec2::new((b.x - a.x).abs() * 0.5 - HOUSING.x + 0.0010, HOUSING.y - 0.0022 - (b.y - a.y).abs() * 0.5);
        block(m, (a + b) * 0.5, half, deep(&w[0]).min(deep(&w[1])) - STALK - 0.0030, &[]);
    }
}

/// Row of ribbed tiles on a black bar.
fn tiles(m: &mut MeshBuffer, at: &[Vec3], n: Vec3) {
    const R: f32 = 0.0069;
    let run = (at[at.len() - 1] - at[0]).normalize();
    let bar = Plane::new(at[0], -run, n);
    let ends = [bar.uv(at[0]).x + R + 0.0012, bar.uv(at[at.len() - 1]).x - R - 0.0012];
    let outline = [(ends[1], -0.0085), (ends[0], -0.0085), (ends[0], 0.0085), (ends[1], 0.0085)].map(|(x, y)| bar.at(x, y, -0.0012));
    smooth(m, 50.0, |m| prism(m, &outline, 0.0100, 0.0010, M::GlossBlack, PART));
    for &q in at {
        let tile = Plane::new(q - n * bar.n.dot(q - bar.o), Vec3::new(0.80, 0.60, 0.0), n);
        ribbed(m, tile, R, 7, 0.40, M::GlossBlack);
    }
}

/// Hexagonal plate covered with round upright ribs; its upper third leans back by `lean`. Where that is steep, the ribs
/// seem to end in points.
fn ribbed(m: &mut MeshBuffer, c: Plane, r: f32, ribs: usize, lean: f32, mat: M) {
    const PER: usize = 6;
    const ROWS: [f32; 6] = [-1.0, -0.5, 0.0, 0.36, 0.42, 1.0];
    let ring = |r: f32, d: f32| hexagon(r).iter().map(|q| c.at(q.x, q.y, d)).collect::<Vec<_>>();
    skin(m, &[ring(r, 0.0), ring(r + 0.0003, -0.0002), ring(r + 0.0003, -0.0020)], mat);
    let (n, w) = (ribs * PER, r * 0.97);
    let at = |i: usize, j: usize| {
        let x = w * (2.0 * i as f32 / n as f32 - 1.0);
        let y = ROWS[j] * ((r - x.abs()) * 3f32.sqrt()).min(r * 0.75f32.sqrt());
        let rib = (PI * (i % PER) as f32 / PER as f32).sin() * w / ribs as f32 * 0.75;
        c.at(x, y, rib + 0.0004 - (y - r * 0.33).max(0.0) * lean - y * y * 6.0)
    };
    smooth(m, 50.0, |m| {
        polygon(m, &ring(r, 0.0), mat, PART);
        for i in 0..n {
            for j in 0..ROWS.len() - 1 {
                quad(m, [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], mat, PART);
            }
        }
    });
}

/// Side marker bowed with the panel: corners as (z, height), and the paint `on` looked at from the twelfth parts `at` of
/// its length, which leave out where the paint rolls into the arch. Built flat over its corners, then bent onto an even
/// surface through the paint. What the paint has besides, the lamp stands clear of, or its joint would lie in the paint.
pub fn bent_marker(m: &mut MeshBuffer, corners: [(f32, f32); 4], at: RangeInclusive<u8>, on: impl Fn(Vec3) -> Vec3) {
    let corners = corners.map(|(z, y)| Vec3::new(0.0, y, z));
    let under: Vec<Vec3> = at
        .flat_map(|i| [0.0, 0.5, 1.0].map(|t| (i as f32 / 12.0, t)))
        .map(|(u, t)| on(corners[0].lerp(corners[3], u).lerp(corners[1].lerp(corners[2], u), t)))
        .collect();
    let turn = Mat4::from_cols(Vec4::NEG_Z, Vec4::Y, Vec4::X, Vec4::W);
    let even = Patch::through(turn, &under.iter().map(|q| Vec3::new(-q.z, q.y, q.x)).collect::<Vec<_>>());
    let x = |q: Vec3| even.map(Vec3::new(-q.z, q.y, 0.0)).x;
    let clear = under.iter().map(|q| q.x - x(*q)).fold(0.0, f32::max);
    let outline = corners.map(|q| q.with_x(x(q) + clear));
    let (n, middle) = (area_normal(&outline), outline.iter().sum::<Vec3>() / 4.0);
    let mut lamp = MeshBuffer::default();
    marker(&mut lamp, &outline);
    crate::door_opening::bend(&mut lamp, |q| middle.x - (q - middle).with_x(0.0).dot(n) / n.x - x(q) - clear);
    m.append(&lamp, Mat4::IDENTITY);
}

/// Side marker as in Europe, clear in front and behind (American cars: amber and red): a field of small prisms under a
/// clear cover with a rounded edge. On four close photographs it sits in the paint with a dark joint of about 0.6 mm and no
/// rubber frame; its corners are round at the narrow end and nearly sharp beside the arch. Two frames of a film
/// (`wheel_brake_p_is7qzLuFM_0016`, `_0444`) show the inside: a bright bead 2 to 3 mm wide all round, a cross bar before
/// the end at the arch, and between them the field, which `marker_prisms` in bsdf_materials.wgsl draws from `uv`, metres
/// along the lamp and across it. `outline` has four corners, faces outwards and is the edge of the paint.
fn marker(m: &mut MeshBuffer, outline: &[Vec3]) {
    const JOINT: f32 = 0.0006;
    /// Inner foot of the bead.
    const BEAD: f32 = 0.0030;
    /// Height of the field, and of the bead above the paint's edge.
    const LOW: f32 = 0.0004;
    const HIGH: f32 = 0.0026;
    /// Distance of the bar from the end at the arch, and half its width.
    const BAR: [f32; 2] = [0.0180, 0.0011];
    let n = area_normal(outline);
    let side = |i: usize| outline[i].distance(outline[(i + 1) % 4]);
    // The ends are the sides 0-1 and 2-3.
    let narrow = if side(0) < side(2) { [0, 1] } else { [2, 3] };
    // Edge `d` inside the outline, `h` above it, with the same number of points for every `d`.
    let ring = |d: f32, h: f32| {
        let q = inset(outline, d);
        let corner = |i: usize| {
            let (a, b) = (q[(i + 3) % 4] - q[i], q[(i + 1) % 4] - q[i]);
            let plane = Plane::new(q[i], a, n);
            let r = (if narrow.contains(&i) { 0.0050 } else { 0.0012 } - d).max(0.0001);
            fillet(&[(plane.uv(q[i] + a), 0.0), (Vec2::ZERO, r), (plane.uv(q[i] + b), 0.0)], 8, false)[1..].iter().rev().skip(1).rev().map(|c| plane.at(c.x, c.y, h)).collect::<Vec<_>>()
        };
        (0..4).flat_map(corner).collect::<Vec<_>>()
    };
    prism(m, &ring(0.0, 0.0002), 0.006, 0.0001, M::RubberSeal, PART);

    let first = m.vertices.len();
    polygon(m, &ring(BEAD - 0.0002, LOW), M::PlaqueSilver, PART);
    let q = inset(outline, BEAD);
    // The long edges, each from the narrow end to the arch.
    let edges = [(q[narrow[0]], q[(narrow[0] + 3) % 4]), (q[narrow[1]], q[(narrow[1] + 1) % 4])];
    let from = (edges[0].0 + edges[1].0) * 0.5;
    let along = Plane::new(from, (edges[0].1 + edges[1].1) * 0.5 - from, n);
    for v in &mut m.vertices[first..] {
        *v = SurfaceVertex::new(v.pos(), n, along.u, along.uv(v.pos()), M::PlaqueSilver, PART);
    }
    let bead = [(BEAD, LOW), (JOINT + 0.0019, 0.0019), (JOINT + 0.0014, HIGH), (JOINT + 0.0008, HIGH), (JOINT + 0.0004, 0.0019), (JOINT + 0.0002, LOW)];
    let first = m.vertices.len();
    smooth(m, 50.0, |m| {
        rows(m, &bead.map(|(d, h)| ring(d, h)), M::PlaqueSilver);
        let bar = [(1.0, LOW), (0.55, 0.0017), (0.0, 0.0020), (-0.55, 0.0017), (-1.0, LOW)]
            .map(|(x, h)| edges.map(|(a, b)| b + (a - b).normalize() * (BAR[0] + x * BAR[1]) + n * h));
        for w in bar.windows(2) {
            let mut face = [w[0][0], w[0][1], w[1][1], w[1][0]];
            if area_normal(&face).dot(n) < 0.0 {
                face.reverse();
            }
            quad(m, face, M::PlaqueSilver, PART);
        }
    });
    // Tells the shader that this is plain moulding.
    for v in &mut m.vertices[first..] {
        v.uv[0] += 9.0;
    }

    let round = fillet(&[(v2(0.0, 0.0), 0.0), (v2(0.0, 0.0030), 0.0012), (v2(0.0030, 0.0034), 0.0), (v2(0.0042, 0.0034), 0.0)], 6, false);
    smooth(m, 40.0, |m| {
        let section: Vec<Vec<Vec3>> = round.iter().rev().map(|q| ring(JOINT + q.x, q.y)).collect();
        polygon(m, &section[0], M::LampLensClear, PART);
        rows(m, &section, M::LampLensClear);
    });
}

const fn v2(r: f32, h: f32) -> Vec2 {
    Vec2::new(r, h)
}

/// What is left of a convex plate around a round opening that reaches past its edge: one piece for every stretch where
/// the plate is wider than the opening. As a hole it would cross the outline, and the plate would come out whole.
fn around(outline: &[Vec2], c: Vec2, r: f32) -> Vec<Vec<Vec2>> {
    const STEPS: usize = 180;
    let k = outline.len();
    let mut turns: Vec<f32> = (0..STEPS).map(|i| i as f32 / STEPS as f32 * 2.0 * PI).chain(outline.iter().map(|q| (*q - c).to_angle().rem_euclid(2.0 * PI))).collect();
    turns.sort_by(f32::total_cmp);
    turns.dedup_by(|a, b| *a - *b < 1e-4);
    let edge = |a: f32| {
        let d = Vec2::from_angle(a);
        let far = (0..k).filter_map(|i| {
            let (p, e) = (outline[i] - c, outline[(i + 1) % k] - outline[i]);
            let out = d.perp_dot(e);
            (out > 1e-9).then(|| p.perp_dot(e) / out)
        });
        far.fold(f32::MAX, f32::min)
    };
    let wide: Vec<bool> = turns.iter().map(|a| edge(*a) > r + 0.0025).collect();
    let n = turns.len();
    let starts = (0..n).filter(|&i| wide[i] && !wide[(i + n - 1) % n]);
    let runs = starts.map(|i| (i..i + n).take_while(|j| wide[j % n]).map(|j| turns[j % n]).collect::<Vec<f32>>()).filter(|run| run.len() > 2);
    runs.map(|run| run.iter().map(|a| c + Vec2::from_angle(*a) * edge(*a)).chain(run.iter().rev().map(|a| c + Vec2::from_angle(*a) * r)).collect()).collect()
}

/// Lens profile: rim radius, sag, height of the rim.
fn arc(r: f32, sag: f32, base: f32, n: usize) -> Vec<Vec2> {
    (0..=n).map(|i| i as f32 / n as f32 * std::f32::consts::FRAC_PI_2).map(|a| v2(r * a.cos(), base + sag * a.sin())).collect()
}
