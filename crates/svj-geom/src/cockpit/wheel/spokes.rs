//! Side spokes with the switch pods, the lower spoke and the clasp that holds the rim.
//!
//! The spokes run back from the rim to the seam of the cover, so the pods are canted 34 degrees
//! towards the middle of the wheel. Solved from six photographs together.
use super::super::cut::{inlay, mirror, Inlay};
use super::super::glyph::glyph;
use super::super::kit::*;
use super::rim::{END, END_LEAN, RIM_IN};
use super::{FLAT, RIM_D, RIM_W};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

/// Plane of the pod on the driver's right: distance in front of the rim's plane at (x, y).
fn plane(p: Vec2) -> f32 {
    0.667 * p.x - 0.102 * p.y - 0.0790
}

/// Middle of the roller, the origin of the pod's own frame.
const POD: Vec2 = Vec2::new(0.1210, -0.0101);

/// Frame of a pod: x to the driver's right, z out of the panel.
fn pod(f: Mat4, side: f32) -> Mat4 {
    let z = v(-0.667 * side, 0.102, 1.0).normalize();
    let x = Vec3::X.reject_from(z).normalize();
    let y = z.cross(x);
    f * Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), v(POD.x * side, POD.y, plane(POD)).extend(1.0))
}

/// A point read off the wheel from straight in front, in the frame of the right pod.
fn on(p: [f32; 2]) -> Vec2 {
    let q = pod(Mat4::IDENTITY, 1.0).inverse().transform_point3(v(p[0], p[1], plane(v2(p[0], p[1]))));
    q.truncate()
}

fn sided(p: Vec<Vec2>, side: f32) -> Vec<Vec2> {
    if side > 0.0 { p } else { mirror(&p) }
}

/// Six corners round the pod, from the lower one next to the cover, counter-clockwise, each with its
/// height over the panel.
type Hexagon = [[f32; 3]; 6];
/// Edge of the panel, crest of the glossy frame round it, foot of the frame.
const PANEL: Hexagon = [[0.1043, -0.0168, 0.0], [0.1193, -0.0391, 0.0], [0.1339, -0.0375, 0.0], [0.1367, -0.0078, 0.0], [0.1303, 0.0038, 0.0], [0.1054, 0.0035, 0.0]];
const FRAME: Hexagon = [[0.1003, -0.0178, 0.0006], [0.1170, -0.0436, 0.0006], [0.1362, -0.0425, 0.0008], [0.1405, -0.0080, 0.0010], [0.1326, 0.0066, 0.0008], [0.1015, 0.0063, 0.0006]];
const FOOT: Hexagon = [[0.0956, -0.0208, -0.0066], [0.1130, -0.0496, -0.0062], [0.1380, -0.0464, -0.0030], [0.1428, -0.0080, -0.0026], [0.1348, 0.0084, -0.0026], [0.0972, 0.0082, -0.0066]];
/// Edge of the flat between pod and cover, then the outline of the whole spoke.
const FLOOR: Hexagon = [[0.0755, -0.0622, -0.0066], [0.1124, -0.0511, -0.0066], [0.1384, -0.0472, -0.0040], [0.1432, -0.0080, -0.0038], [0.1352, 0.0092, -0.0036], [0.0800, 0.0089, -0.0066]];
const OUTLINE: Hexagon = [[0.0720, -0.0692, -0.0130], [0.1115, -0.0560, -0.0130], [0.1372, -0.0488, -0.0110], [0.1440, -0.0080, -0.0120], [0.1355, 0.0121, -0.0120], [0.0780, 0.0112, -0.0125]];

/// Ring between two hexagons, `t` of the way, `lift` higher.
fn between(a: &Hexagon, b: &Hexagon, t: f32, lift: f32, round: f32) -> Vec<Vec3> {
    let c: Vec<Corner> = a.iter().zip(b).map(|(a, b)| { let p = on([a[0], a[1]]).lerp(on([b[0], b[1]]), t); (p.extend(mix(a[2], b[2], t) + lift), round) }).collect();
    round_row(&c, true, &[6; 6])
}

fn outline(h: &[[f32; 2]], round: f32) -> Vec<Vec2> {
    rounded(&h.iter().map(|p| on(*p)).collect::<Vec<_>>(), round, 4)
}

fn side_spoke(m: &mut MeshBuffer, f: Mat4, side: f32) {
    let (gloss, satin) = (surf(M::SwitchGloss), surf(M::SatinBlackPlastic));
    let o = pod(f, side);
    let place = |r: Vec<Vec3>| -> Vec<Vec3> {
        let mut r = r;
        if side < 0.0 {
            r.reverse();
            r.iter_mut().for_each(|q| q.x = -q.x);
        }
        r.iter().map(|q| o.transform_point3(*q)).collect()
    };
    let rings = [
        between(&PANEL, &FRAME, 0.0, -0.0060, 0.0024), between(&PANEL, &FRAME, 0.0, -0.0006, 0.0024), between(&PANEL, &FRAME, 0.03, -0.0002, 0.0025), between(&PANEL, &FRAME, 0.12, 0.0001, 0.0026),
        between(&PANEL, &FRAME, 0.78, 0.0001, 0.0030), between(&FRAME, &FOOT, 0.0, -0.0002, 0.0032), between(&FRAME, &FOOT, 0.10, -0.0003, 0.0033), between(&FRAME, &FOOT, 0.24, 0.0, 0.0034),
        between(&FRAME, &FOOT, 0.90, 0.0, 0.0036), between(&FOOT, &FLOOR, 0.0, 0.0003, 0.0036), between(&FOOT, &FLOOR, 0.06, 0.0, 0.0036), between(&FOOT, &FLOOR, 0.95, 0.0, 0.0036),
        between(&FLOOR, &OUTLINE, 0.03, -0.0001, 0.0036), between(&FLOOR, &OUTLINE, 0.12, -0.0002, 0.0036), between(&FLOOR, &OUTLINE, 0.90, 0.0, 0.0036), between(&OUTLINE, &OUTLINE, 0.0, -0.0008, 0.0036),
        between(&OUTLINE, &OUTLINE, 0.0, -0.0050, 0.0036), between(&OUTLINE, &FOOT, 0.10, -0.0080, 0.0036), between(&OUTLINE, &PANEL, 0.60, -0.0190, 0.0036), vec![on([0.1100, -0.0200]).extend(-0.0260); 60],
    ];
    let n = rings[0].len();
    let first = m.vertices.len();
    // From the back forward, as `Facing::Rings` wants it.
    let rings: Vec<Vec<Vec3>> = rings.into_iter().rev().map(|r| place(if r.len() == n { r } else { vec![r[0]; n] })).collect();
    loops(m, gloss, &rings, Facing::Rings);
    weld_normals(m, first, 26.0);

    // Insert between the pod and the cover, gloss like everything round the switches.
    let insert: Vec<Vec2> = [[0.0948, 0.0058], [0.0915, 0.0058], [0.0880, -0.0572], [0.1106, -0.0502], [0.0940, -0.0215]].map(on).to_vec();
    extrude(m, gloss, shift(o, 0.0, 0.0, -0.0080), &sided(rounded(&insert, 0.0010, 3), side), &[], 0.0020, 0.0004);

    // Dark behind the joint round the panel, then the panel: its faces slope down to a flat with the
    // roller and the key.
    let edge: Vec<[f32; 2]> = PANEL.iter().map(|p| [p[0], p[1]]).collect();
    let hole = outline(&edge, 0.0024);
    extrude(m, surf(M::MatteBlackCavity), shift(o, 0.0, 0.0, -0.0070), &sided(offset(&hole, 0.0010), side), &[], 0.0014, 0.0);
    const FLAT_Z: f32 = -0.0019;
    let flat: Hexagon = [[0.1080, -0.0174, FLAT_Z], [0.1202, -0.0377, FLAT_Z], [0.1329, -0.0363, FLAT_Z], [0.1328, -0.0105, FLAT_Z], [0.1292, 0.0006, FLAT_Z], [0.1108, 0.0004, FLAT_Z]];
    let shrink = |p: Vec<Vec3>, d: f32| -> Vec<Vec3> { let q = offset(&p.iter().map(|q| q.truncate()).collect::<Vec<_>>(), -d); q.into_iter().zip(p).map(|(q, p)| q.extend(p.z)).collect() };
    let panel_rings = [
        vec![Vec3::new(0.0, -0.0060, -0.0060); n], shrink(between(&PANEL, &PANEL, 0.0, -0.0060, 0.0024), 0.0002), shrink(between(&PANEL, &PANEL, 0.0, -0.0006, 0.0024), 0.0002), shrink(between(&PANEL, &PANEL, 0.0, -0.0003, 0.0024), 0.0003),
        between(&PANEL, &flat, 0.38, 0.0003, 0.0021), between(&PANEL, &flat, 0.94, 0.0, 0.0012), between(&flat, &flat, 0.0, 0.0, 0.0010), vec![Vec3::new(0.0, -0.0060, FLAT_Z); n],
    ];
    let mut panel = MeshBuffer::default();
    loops(&mut panel, satin, &panel_rings.map(place), Facing::Rings);
    weld_normals(&mut panel, 0, 12.0);
    let key = outline(&[[0.1141, -0.0260], [0.1206, -0.0361], [0.1316, -0.0348], [0.1319, -0.0277], [0.1300, -0.0222], [0.1140, -0.0228]], 0.0012);
    let key = sided(key, side);
    let face = shift(o, 0.0, 0.0, FLAT_Z);
    inlay(&mut panel, &Inlay { at: face, outline: &key, gap: 0.0004, lip: satin, wall: 0.0004, depth: 0.0040 });
    let window = rounded(&rect(0.0168, 0.0112, 0.0), 0.0010, 3);
    inlay(&mut panel, &Inlay { at: face, outline: &window, gap: -0.0010, lip: satin, wall: 0.0008, depth: 0.0040 });
    m.append(&panel, Mat4::IDENTITY);
    extrude(m, satin, shift(o, 0.0, 0.0, -0.0052), &offset(&key, -0.0004), &[], 0.0054, 0.0010);

    // Knurled roller: small pyramids, every other row set off by half a tooth.
    let roller = shift(face, 0.0, 0.0, -0.0034) * Mat4::from_rotation_y(PI * 0.5);
    const TEETH: usize = 60;
    const ROWS: usize = 24;
    let first = m.vertices.len();
    let bands: Vec<Vec<Vec3>> = (0..=ROWS)
        .map(|j| {
            let z = (j as f32 / ROWS as f32 - 0.5) * 0.0152;
            (0..TEETH).map(|i| { let r = if j == 0 || j == ROWS { 0.0 } else if j == 1 || j == ROWS - 1 { 0.0050 } else if j % 2 == 0 && i % 2 == j / 2 % 2 { 0.0058 } else { 0.0053 }; roller.transform_point3((Vec2::from_angle(i as f32 / TEETH as f32 * TAU) * r).extend(z)) }).collect()
        })
        .collect();
    loops(m, satin, &bands, Facing::Away(roller.transform_point3(Vec3::ZERO)));
    weld_normals(m, first, 20.0);
    let (above, below) = if side < 0.0 { ("rise", "fall") } else { ("louder", "softer") };
    let mark = |p: [f32; 2], z: f32| { let q = on(p); shift(o, q.x * side, q.y, z) };
    glyph(m, mark([0.1210, -0.0019], FLAT_Z), above, 0.0036, M::BacklitLegend);
    glyph(m, mark([0.1200, -0.0186], FLAT_Z), below, 0.0036, M::BacklitLegend);
    glyph(m, mark([0.1236, -0.0290], 0.0002), if side < 0.0 { "MODE" } else { "speak" }, 0.0072, M::BacklitLegend);
}

/// Lower spoke: a closed panel between two ridges, from under the tip of the cover forward to a fold in
/// the shape of a roof, and the clasp that grips the rim below it.
fn lower_spoke(m: &mut MeshBuffer, f: Mat4) {
    let gloss = surf(M::SwitchGloss);
    let at = |x: f32, y: f32, z: f32| f.transform_point3(v(x, y, z));
    let floor = |y: f32| -0.0394 + (y + 0.1024) * -0.849;
    let rows: Vec<Vec<Corner>> = (-1..=6)
        .map(|k| {
            let t = k as f32 / 6.0;
            // Ridge, outer foot, and the middle, which ends higher up at the fold.
            let (x, y) = (mix(0.0500, 0.0313, t), mix(-0.0900, -0.1452, t));
            let (ox, oy) = (mix(0.0595, 0.0368, t), mix(-0.0890, -0.1480, t));
            let my = mix(-0.0900, -0.1320, t);
            // The first row lies inside the frame behind the cover.
            let z = if k < 0 { -0.0400 } else { floor(y).max(-0.0430) };
            // The paddles stand right behind: nothing here may reach further back than this.
            let back = |d: f32| (z - d).max(-0.0478);
            let half = [(v(ox, oy, back(0.0150)), 0.0016), (v(ox - 0.0008, oy, z - 0.0020), 0.0014), (v(x + 0.0010, y, z + 0.0012), 0.0008), (v(x - 0.0024, y, z + 0.0010), 0.0008), (v(x - 0.0044, y + 0.0008, z - 0.0010), 0.0010)];
            let mut row: Vec<Corner> = half.to_vec();
            row.push((v(0.0, my, z.max(floor(my)) - 0.0010), 0.004));
            row.extend(half.iter().rev().map(|&(p, r)| (v(-p.x, p.y, p.z), r)));
            row.push((v(-ox + 0.0040, oy, back(0.0190) - 0.0004), 0.003));
            row.push((v(ox - 0.0040, oy, back(0.0190) - 0.0004), 0.003));
            row.iter().map(|&(p, r)| (f.transform_point3(p), r)).collect()
        })
        .collect();
    let mut g = net(&rows, true, 0.006, 3);
    let end = |r: &[Vec3]| vec![r.iter().sum::<Vec3>() / r.len() as f32; r.len()];
    let (head, foot) = (end(&g[0]), end(&g[g.len() - 1]));
    g.insert(0, head);
    g.push(foot);
    let first = m.vertices.len();
    loops(m, gloss, &g, Facing::Away(at(0.0, -0.112, -0.040)));
    weld_normals(m, first, 28.0);

    // Clasp: one closed section across the rim for every step along it. `q` is 0 in the middle and 1 at
    // the ends, where the roof of the fold comes down.
    let section = |q: f32| -> Vec<Corner> {
        let (a, b) = (-0.1318 - 0.0135 * q, -0.1420 - 0.0110 * q);
        // Fuller in the middle; at the ends it runs flush into the leather, also behind the fold.
        let full = 0.0022 * (1.0 - q);
        let behind = v2(-0.1369, 0.0018).lerp(v2(-0.1480, 0.0094), q);
        [
            (a, floor(a) - 0.0006, 0.0010), (behind.x, behind.y, 0.0030), (b, 0.0168 + full, 0.0012), (b - 0.0040, 0.0181 + full, 0.0030), (-0.1625, 0.0177 + full, 0.0008), (-0.1636, 0.0164 + full, 0.0006), (-0.1650, 0.0162 + full, 0.0006), (-0.1662, 0.0160 + full, 0.0010),
            (FLAT - 0.0126, 0.0120, 0.0040), (FLAT - 0.0165, 0.0040, 0.0040), (FLAT - 0.0165, -0.0050, 0.0040), (FLAT - 0.0118, -0.0132, 0.0040), (FLAT, 0.0010 - RIM_D, 0.0050), (FLAT + 0.0110, -0.0170, 0.0040), (a - 0.0020, floor(a) - 0.0120, 0.0020),
        ]
        .map(|(y, z, r)| (v(0.0, y, z), r))
        .to_vec()
    };
    let counts = [2; 15];
    // The clasp stops a hair before the leather, whose end leans outwards towards the hub (`Rim::at`).
    let half = |y: f32| END - 0.0003 + END_LEAN * ((y - FLAT) / if y > FLAT { RIM_IN } else { RIM_W }).clamp(-1.0, 1.0);
    let ends = [(-1.0f32, 1.0f32), (-1.0, 0.09), (-1.0, 0.018), (-0.985, 0.0)];
    let mut steps = ends.to_vec();
    steps.extend((1..16).map(|i| (-0.985 + 1.97 * i as f32 / 16.0, 0.0)));
    steps.extend(ends.iter().rev().map(|&(s, k)| (-s, k)));
    let rings: Vec<Vec<Vec3>> = steps
        .iter()
        .map(|&(s, close)| {
            let r = round_row(&section(s.abs()), true, &counts);
            let c = r.iter().sum::<Vec3>() / r.len() as f32;
            r.iter().map(|p| { let q = p.lerp(c, close); at(half(p.y) * s, q.y, q.z) }).collect()
        })
        .collect();
    let first = m.vertices.len();
    loops(m, gloss, &rings, Facing::Away(at(0.0, -0.156, 0.0)));
    weld_normals(m, first, 30.0);
    // Dark core under the joint between clasp and leather.
    let core: Vec<Vec<Vec3>> = [(-0.0420, 0.0f32), (-0.0420, 1.0), (0.0420, 1.0), (0.0420, 0.0)]
        .iter()
        .map(|&(x, k)| (0..28).map(|i| { let (sn, cs) = (i as f32 / 28.0 * TAU).sin_cos(); at(x, FLAT + k * cs * if cs > 0.0 { RIM_IN - 0.0026 } else { RIM_W - 0.0026 }, k * sn * (RIM_D - 0.0026)) }).collect())
        .collect();
    loops(m, surf(M::MatteBlackCavity), &core, Facing::Away(at(0.0, FLAT, 0.0)));
}

pub fn build(m: &mut MeshBuffer, f: Mat4) {
    for side in [1.0f32, -1.0] {
        side_spoke(m, f, side);
    }
    lower_spoke(m, f);
    // Hub between the spokes and the column.
    let hub = [(v2(0.0, -0.0700), 0.0), (v2(0.0480, -0.0700), 0.004), (v2(0.0530, -0.0480), 0.006), (v2(0.0, -0.0480), 0.0)];
    lathe(m, surf(M::SatinBlackPlastic), f, &fillet(&hub, 4, false), 64);
}
