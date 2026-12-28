//! Sloping centre console: screen, switch rack, climate pod, drive modes, start button under its red
//! cover, menu knob; the gear buttons and the armrest over the gearbox tunnel.
//!
//! Trim follows the SVJ in the photographs: the body and its flanks are leather, and only the plate
//! that carries the controls and the frame of the screen are gloss carbon.
use super::cut::{mirror, punch, traced, whole};
use super::glyph::glyph;
use super::kit::*;
use super::switches::{rack, Rack};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::PI;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::{START_BUTTON, START_COVER};
use svj_core::{MaterialId as M, PartId};

/// Slope of the deck, radians: one plane from the tip up to the frame of the screen.
const SLOPE: f32 = 0.4540;
/// Where the deck passes under the start button, and where the plate of the controls ends under the switch rack.
const DECK: Vec3 = v(0.0, 0.5565, 0.4076);
const RACK_Z: f32 = 0.5226;
/// Rear tip and upper end of the boom.
const TIP_Z: f32 = 0.258;
const TOP_Z: f32 = 0.690;
/// Deck plate thickness.
const PLATE: f32 = 0.0032;

pub fn deck_height(z: f32) -> f32 {
    DECK.y + (z - DECK.z) * SLOPE.tan()
}

/// Frame on the deck: local x to the driver's right, y up the slope, z out of it.
fn deck(z: f32) -> Mat4 {
    frame(v(0.0, deck_height(z), z), v(0.0, SLOPE.cos(), -SLOPE.sin()), v(0.0, SLOPE.sin(), SLOPE.cos()))
}

/// Legends of the switch rack, from the driver's side.
const KEYS: [(&str, M); 7] = [
    ("window", M::BacklitLegend), ("lift", M::BacklitLegend), ("esc", M::BacklitLegend), ("hazard", M::StartButtonLit), ("", M::BacklitLegend), ("stop", M::BacklitLegend), ("window", M::BacklitLegend),
];

pub fn build(m: &mut MeshBuffer) {
    let lower = deck(DECK.z);
    let upper = deck(RACK_Z);
    let body = part(|m| {
        boom(m);
        // The screen sits in a funnel that goes below the leather.
        let hole: Vec<Vec2> = whole(&FUNNEL).iter().map(|c| *c * 1.012 + v2(0.0, SCREEN_Y)).collect();
        punch(m, upper, &hole, 0.012);
    });
    m.append(&body, Mat4::IDENTITY);
    plates(m, lower);
    screen(m, upper);
    rack(m, &Rack { at: shift(upper, 0.0, 0.0225, PLATE - 0.0010), pitch: 0.0284, height: 0.0420, bow: 0.0165, flare: 0.0040, keys: &KEYS });
    climate_pod(m, shift(lower, 0.0, 0.0960, PLATE));
    modes(m, shift(lower, 0.0, 0.0445, PLATE + 0.0008));
    start(m, lower);
    menu_knob(m, shift(lower, 0.0, -0.0635, PLATE + 0.0008));
    side_buttons(m, shift(lower, 0.0, 0.0180, PLATE));
    gear_buttons(m);
}

/// Leather body that floats over the tunnel, from the dash down to its tip.
fn boom(m: &mut MeshBuffer) {
    // Z, half width on top, depth of the side.
    const B: [[f32; 3]; 7] = [
        [TIP_Z, 0.0640, 0.0260], [0.300, 0.1000, 0.0480], [0.345, 0.1190, 0.0700], [0.420, 0.1260, 0.0900], [RACK_Z, 0.1270, 0.1120], [0.620, 0.1290, 0.1400], [TOP_Z, 0.1310, 0.1680],
    ];
    let rows: Vec<Vec<Corner>> = B
        .iter()
        .map(|&[z, w, h]| {
            let y = deck_height(z);
            // Sections stand square to the slope. The shoulder is a chamfer, and the flank below it
            // leans out to an edge from which it turns in under the tray.
            let lean = |d: f32| z + d * SLOPE.tan();
            [(-w, 0.0, 0.0050), (-w - 0.0130, 0.0110, 0.0060), (-w - 0.0200, h * 0.74, 0.0120), (-w + 0.0060, h, 0.0100), (w - 0.0060, h, 0.0100), (w + 0.0200, h * 0.74, 0.0120), (w + 0.0130, 0.0110, 0.0060), (w, 0.0, 0.0050)]
                .map(|(x, d, r)| (v(x, y - d, lean(d)), r))
                .to_vec()
        })
        .collect();
    let g = net(&rows, true, 0.030, 5);
    let c = v(0.0, 0.57, 0.50);
    let mut rings = Vec::new();
    // Rounded nose at the tip.
    let tip = g[0].iter().sum::<Vec3>() / g[0].len() as f32;
    for (k, out) in [(0.0, 0.0065), (0.55, 0.0062), (0.86, 0.0045), (0.97, 0.0018)] {
        rings.push(g[0].iter().map(|p| tip + (*p - tip) * k - Vec3::Z * out).collect::<Vec<_>>());
    }
    // The upper end closes the same way, in front of the leather under the vents.
    let end = &g[g.len() - 1];
    let middle = end.iter().sum::<Vec3>() / end.len() as f32;
    let cap: Vec<Vec<Vec3>> = [(0.97, 0.0018), (0.90, 0.0040), (0.0, 0.0044)].iter().map(|&(k, out)| end.iter().map(|p| middle + (*p - middle) * k + Vec3::Z * out).collect()).collect();
    rings.extend(g);
    rings.extend(cap);
    loops(m, surf(M::LeatherBlack), &rings, Facing::Away(c));
}

fn plates(m: &mut MeshBuffer, lower: Mat4) {
    let end = (RACK_Z - DECK.z) / SLOPE.cos() - 0.0010;
    // Narrow beside the climate pod, then a hip that carries the keys, then in to the tip.
    let low = whole(&[v2(0.0500, -0.1225), v2(0.0940, -0.1010), v2(0.1120, -0.0720), v2(0.1170, 0.0240), v2(0.1030, 0.0500), v2(0.1060, end)]);
    // The start button sinks through both plates.
    let well: Vec<Vec2> = button_face(0.0013).iter().map(|p| *p + v2(0.0, button_y(lower))).collect();
    extrude(m, surf(M::CarbonTwillGloss), shift(lower, 0.0, 0.0, -0.0012), &rounded(&low, 0.006, 5), &[well.clone()], PLATE + 0.0012, 0.0012);
    // Gloss inlay down the middle that carries the start button and the knob.
    let inlay = whole(&[v2(0.0380, -0.1165), v2(0.0510, -0.1000), v2(0.0610, -0.0780), v2(0.0610, 0.0400), v2(0.0530, 0.0530), v2(0.0340, 0.0610)]);
    extrude(m, surf(M::SwitchGloss), shift(lower, 0.0, 0.0, PLATE - 0.0010), &rounded(&inlay, 0.004, 4), &[offset(&well, 0.0001)], 0.0020, 0.0007);
    for x in [-0.0480f32, 0.0480] {
        let g = shift(lower, x, 0.0060, PLATE + 0.0008);
        ring(m, surf(M::SwitchGloss), g, 0.0044, 0.0064, 0.0012, 0.0004, 36);
        torx_bolt(m, surf(M::HardwareBlackOxide), g, 0.0040);
    }
}

/// Screen centre above the end of that plate, and its size.
const SCREEN_Y: f32 = 0.1115;
const SCREEN: Vec2 = Vec2::new(0.1560, 0.0920);
/// How far the glass lies below the leather.
const SUNK: f32 = 0.0090;

/// Right halves about the screen's centre, from the foot upwards: frame, mouth of the funnel, glass. The frame widens
/// downwards beside the mouth, from a slim bar round the upper corner to a broad facet at the switches.
const RIM: [Vec2; 4] = [Vec2::new(0.1190, -0.0660), Vec2::new(0.1180, 0.0100), Vec2::new(0.1130, 0.0480), Vec2::new(0.1030, 0.0660)];
const FUNNEL: [Vec2; 4] = [Vec2::new(0.0950, -0.0560), Vec2::new(0.1010, 0.0100), Vec2::new(0.1050, 0.0430), Vec2::new(0.0950, 0.0590)];
/// The frame falls this much from the mouth to its outer edge.
const FALL: f32 = 0.0022;
const GLASS: [Vec2; 4] = [Vec2::new(0.0740, -0.0460), Vec2::new(0.0780, -0.0420), Vec2::new(0.0780, 0.0420), Vec2::new(0.0740, 0.0460)];

fn contour(half: &[Vec2; 4], r: f32, per: usize) -> Vec<Vec2> {
    traced(&whole(half).into_iter().map(|p| (p, r)).collect::<Vec<_>>(), per)
}

/// Walls of the funnel, from its mouth down to the glass. Each has its own piece of cloth, folded down from the frame at
/// its upper edge; they meet in the corners.
fn walls(m: &mut MeshBuffer, f: Mat4, rings: &[Vec<Vec3>]) {
    let inv = f.inverse();
    let flat: Vec<Vec<Vec3>> = rings.iter().map(|r| r.iter().map(|p| inv.transform_point3(*p)).collect()).collect();
    let corners = whole(&FUNNEL);
    let n = flat[0].len();
    let at = |c: Vec2| (0..n).min_by(|&a, &b| flat[0][a].truncate().distance(c).total_cmp(&flat[0][b].truncate().distance(c))).unwrap();
    for k in 0..corners.len() {
        let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
        let (from, to) = (at(a), at(b));
        let count = (to + n - from) % n + 1;
        let along = (b - a).normalize();
        let inward = v2(-along.y, along.x);
        let inward = inward * -inward.dot(a + b).signum();
        let first = m.vertices.len();
        grid(m, surf(M::CarbonTwillGloss), count, flat.len(), false, |i, j| {
            let i = (from + i) % n;
            let start = (flat[0][i].truncate() - a).dot(inward);
            let down: f32 = (1..=j).map(|j| { let d = flat[j][i] - flat[j - 1][i]; d.truncate().dot(inward).hypot(d.z) }).sum();
            (rings[j][i], a + along * (flat[j][i].truncate() - a).dot(along) + inward * (start + down))
        });
        let side = f.transform_vector3(along.extend(0.0));
        for q in &mut m.vertices[first..] {
            let n = q.n();
            let fall = side.cross(n);
            let fall = fall * f.transform_vector3(inward.extend(0.0)).dot(fall).signum();
            q.tangent = svj_core::vertex::oct_encode((side * along.x + fall * inward.x).reject_from(n).normalize_or(n.any_orthonormal_vector()));
        }
    }
}

fn screen(m: &mut MeshBuffer, upper: Mat4) {
    let f = shift(upper, 0.0, SCREEN_Y, 0.0);
    let ring_at = |c: &[Vec2; 4], d: f32, z: f32| -> Vec<Vec3> { offset(&contour(c, 0.0040, 5), d).iter().map(|q| f.transform_point3(q.extend(z))).collect() };
    let top = PLATE + 0.0036;
    let first = m.vertices.len();
    let face = [
        ring_at(&RIM, 0.0, -0.0010), ring_at(&RIM, 0.0, top - FALL - 0.0010), ring_at(&RIM, -0.0004, top - FALL - 0.0003), ring_at(&RIM, -0.0012, top - FALL), ring_at(&FUNNEL, 0.0012, top), ring_at(&FUNNEL, 0.0003, top - 0.0004),
    ];
    let funnel = [
        ring_at(&FUNNEL, 0.0003, top - 0.0004), ring_at(&FUNNEL, -0.0004, top - 0.0014), ring_at(&GLASS, 0.0030, -SUNK + 0.0040), ring_at(&GLASS, 0.0008, -SUNK + 0.0030), ring_at(&GLASS, 0.0004, -SUNK - 0.0010),
    ];
    loops(m, surf(M::CarbonTwillGloss), &face, Facing::Towards(f.transform_point3(v(0.0, 0.0, 0.20))));
    folded_grain(m, first, f, &face, 3);
    walls(m, f, &funnel);
    weld_normals(m, first, 24.0);
    let glass = contour(&GLASS, 0.0020, 1);
    let edge = offset(&glass, -0.0030);
    extrude(m, surf(M::SwitchGloss), shift(f, 0.0, 0.0, -SUNK - 0.0010), &offset(&glass, 0.0012), &[edge], 0.0022, 0.0006);
    let first = m.vertices.len();
    extrude(m, surf(M::CenterScreen), shift(f, 0.0, 0.0, -SUNK - 0.0040), &offset(&glass, -0.0012), &[], 0.0040, 0.0);
    let inv = f.inverse();
    for q in &mut m.vertices[first..] {
        let p = inv.transform_point3(q.pos());
        q.uv = [p.x / (SCREEN.x - 0.0060) + 0.5, p.y / (SCREEN.y - 0.0060) + 0.5];
    }
    // A screw in each side wall, near its upper outer corner.
    let (mouth, foot) = (v(FUNNEL[2].x, 0.0360, top - 0.0014), v(GLASS[2].x + 0.0030, 0.0360, 0.0040 - SUNK));
    let n = v(mouth.z - foot.z, 0.0, foot.x - mouth.x).normalize();
    for k in [1.0f32, -1.0] {
        let mirror = |p: Vec3| f.transform_vector3(v(p.x * k, p.y, p.z));
        let g = frame(f.transform_point3(Vec3::ZERO) + mirror(mouth.lerp(foot, 0.30)), mirror(n * -1.0), f.y_axis.truncate());
        ring(m, surf(M::SwitchGloss), shift(g, 0.0, 0.0, -0.0006), 0.0032, 0.0048, 0.0012, 0.0004, 28);
        torx_bolt(m, surf(M::HardwareBlackOxide), shift(g, 0.0, 0.0, -0.0010), 0.0030);
    }
}

/// Small bar that shows whether a key is on.
fn pip(m: &mut MeshBuffer, f: Mat4, p: Vec2, turn: f32, lit: bool) {
    let g = shift(f, p.x, p.y, -0.0001) * Mat4::from_rotation_z(turn);
    extrude(m, surf(if lit { M::StartButtonLit } else { M::SatinGreyPlastic }), g, &rounded(&hexagon(0.0036, 0.0012, 0.0010), 0.0003, 2), &[], 0.0007, 0.0002);
}

/// Key set in a dark gap.
fn button(m: &mut MeshBuffer, f: Mat4, outline: &[Vec2], h: f32) {
    extrude(m, surf(M::MatteBlackCavity), shift(f, 0.0, 0.0, -0.0002), &offset(&rounded(outline, 0.0016, 3), 0.0009), &[], 0.0005, 0.0);
    cap(m, f, &outline.iter().map(|&p| (p, 0.0016)).collect::<Vec<_>>(), h, 0.0023, 0.0016);
}

fn turned(p: &[Vec2]) -> Vec<Vec2> {
    if area(p) < 0.0 { p.iter().rev().copied().collect() } else { p.to_vec() }
}

/// Ring of light round the foot of a knob, `uv.x` of the shader's `KIND_MODE_LEGEND`.
#[derive(Clone, Copy, PartialEq)]
enum Glow {
    Red,
    /// Cold on the driver's side, warm on the passenger's.
    BlueRed,
}

/// Round knob: knurled skirt with two steps, a ring of light at its foot, a gloss dome let into the top. `lift`: how far
/// the ring stands up, where keys lie round the knob.
fn knob(m: &mut MeshBuffer, f: Mat4, r: f32, h: f32, glow: Glow, lift: f32) {
    const BLUE: f32 = 5.0;
    const RED: f32 = 6.0;
    for (side, code) in [(1.0f32, RED), (-1.0, if glow == Glow::Red { RED } else { BLUE })] {
        // Two halves; a thin web between them where the colours differ.
        let web = if glow == Glow::Red { 0.0 } else { 0.03 };
        let arc = |r: f32| (0..=32).map(move |i| Vec2::from_angle(mix(web - PI * 0.5, PI * 0.5 - web, i as f32 / 32.0)) * r * v2(side, 1.0));
        let half: Vec<Vec2> = arc(r * 1.24).chain(arc(r * 1.00).rev()).collect();
        let first = m.vertices.len();
        extrude(m, surf(M::ModeLegend), f, &turned(&half), &[], 0.0014 + lift, 0.0);
        for q in &mut m.vertices[first..] {
            q.uv = [code, 0.0];
        }
    }
    if lift == 0.0 {
        ring(m, surf(M::InteriorPlastic), f, r * 1.24, r * 1.38, 0.0020, 0.0006, 64);
    }
    extrude(m, surf(M::SatinBlackPlastic), f, &toothed(60, r * 0.975, r * 1.01, 0.30, 0.20), &[], h * 0.52, 0.0003);
    let skirt = [(v2(r * 0.96, h * 0.40), 0.0), (v2(r * 0.96, h * 0.60), 0.0008), (v2(r * 0.90, h * 0.66), 0.0006), (v2(r * 0.90, h * 0.92), 0.0012), (v2(r * 0.80, h * 0.98), 0.0008), (v2(r * 0.74, h * 0.90), 0.0004), (v2(r * 0.74, h * 0.60), 0.0)];
    lathe(m, surf(M::SatinBlackPlastic), f, &fillet(&skirt, 4, false), 64);
    let dome: Vec<Vec2> = (0..=8).map(|i| { let a = i as f32 / 8.0 * PI * 0.5; v2(r * 0.735 * a.cos(), h * 0.90 + r * 0.16 * a.sin()) }).collect();
    let mut p = vec![v2(r * 0.735, h * 0.60)];
    p.extend(dome);
    lathe(m, surf(M::SwitchGloss), f, &p, 48);
}

/// Climate panel. Solved from `04_center_console_LdOZ0cFGitY_1022`, which looks square at it; its two halves agree within
/// 1 mm: slots and columns of keys, their lamps and the lever across.
fn climate_pod(m: &mut MeshBuffer, f: Mat4) {
    let half = [v2(0.0455, -0.0310), v2(0.0725, -0.0238), v2(0.0880, -0.0203), v2(0.0990, -0.0075), v2(0.0990, 0.0075), v2(0.0880, 0.0203), v2(0.0725, 0.0238), v2(0.0455, 0.0310)];
    let pod = rounded(&whole(&half), 0.0030, 4);
    extrude(m, surf(M::InteriorPlastic), shift(f, 0.0, 0.0, -0.0008), &pod, &[offset(&pod, -0.0028)], 0.0062, 0.0013);
    // Under the slots at its ends it is open.
    let base = part(|m| {
        extrude(m, surf(M::InteriorPlastic), shift(f, 0.0, 0.0, -0.0008), &offset(&pod, -0.0024), &[], 0.0034, 0.0004);
        for k in [1.0f32, -1.0] {
            punch(m, f, &turned(&GRILLE.map(|q| v2(q.x * k, q.y))), 0.010);
        }
    });
    m.append(&base, Mat4::IDENTITY);
    let g = shift(f, 0.0, 0.0, 0.0025);
    for k in [1.0f32, -1.0] {
        grille(m, g, k);
        // Round the knob the inner keys are cut out.
        let arc = |from: f32, to: f32| (0..=8).map(move |i| (Vec2::from_angle(mix(from, to, i as f32 / 8.0)) * 0.0207, 0.0));
        let upper: Vec<(Vec2, f32)> = [(v2(0.0462, 0.0042), 0.0008), (v2(0.0462, 0.0243), 0.0012), (v2(0.0345, 0.0275), 0.0012), (v2(0.0205, 0.0275), 0.0012)].into_iter().chain(arc(1.27, 0.205)).collect();
        let lower: Vec<(Vec2, f32)> = [(v2(0.0462, 0.0004), 0.0008), (v2(0.0462, -0.0225), 0.0012), (v2(0.0350, -0.0268), 0.0012), (v2(0.0215, -0.0268), 0.0012)].into_iter().chain(arc(-1.24, 0.02)).collect();
        let outer = [(v2(0.0482, 0.0010), 0.0008), (v2(0.0722, 0.0010), 0.0008), (v2(0.0722, 0.0178), 0.0012), (v2(0.0482, 0.0232), 0.0012)];
        let under = [(v2(0.0482, -0.0008), 0.0008), (v2(0.0722, -0.0008), 0.0008), (v2(0.0722, -0.0180), 0.0012), (v2(0.0482, -0.0216), 0.0012)];
        // Symbol with its middle and height, lamp with its middle and half length.
        type Key<'a> = (&'a [(Vec2, f32)], &'a str, [f32; 3], [f32; 3]);
        let left = k < 0.0;
        let keys: [Key; 4] = [
            (&upper, if left { "fan" } else { "air" }, [0.0289, 0.0168, 0.0066], [0.0284, 0.0250, 0.0056]),
            (&lower, if left { "heat" } else { "heat_mirrored" }, [0.0288, -0.0112, 0.0088], [0.0290, -0.0236, 0.0060]),
            (&outer, if left { "AUTO" } else { "AC" }, [0.0600, 0.0108, 0.0064], [0.0580, 0.0180, 0.0036]),
            (&under, if left { "recirc" } else { "glass" }, [0.0598, -0.0092, 0.0056], [0.0580, -0.0165, 0.0036]),
        ];
        for (i, (shape, name, [x, y, h], [lx, ly, long])) in keys.into_iter().enumerate() {
            // The keys fall away from the knob in two steps.
            let (foot, high, lean) = if i < 2 { (0.0200, 0.0052, 0.055) } else { (0.0482, 0.0036, 0.030) };
            let t = shift(g, foot * k, 0.0, 0.0) * Mat4::from_rotation_y(lean * k);
            let at = |p: Vec2| v2((p.x - foot) * k, p.y);
            let o = fillet(&shape.iter().map(|&(p, r)| (at(p), r)).collect::<Vec<_>>(), 3, true);
            let o = turned(&o);
            extrude(m, surf(M::MatteBlackCavity), shift(g, foot * k, 0.0, 0.0002), &offset(&o, 0.0007), &[], 0.0005, 0.0);
            cap(m, shift(t, 0.0, 0.0, -0.0010), &shape.iter().map(|&(p, r)| (at(p), r)).collect::<Vec<_>>(), high + 0.0010, 0.0013, 0.0009);
            let top = shift(t, 0.0, 0.0, high);
            let c = at(v2(x, y));
            glyph(m, shift(top, c.x, c.y, -0.0001), name, h, M::BacklitLegend);
            if name == "fan" {
                text(m, surf(M::BacklitLegend), shift(top, c.x, c.y - 0.0056, -0.0001), "OFF", &label(0.0025));
            }
            lens(m, shift(top, at(v2(lx, ly)).x, ly, 0.0), &hexagon(long, 0.0016, 0.0016), i == 2);
            // Small button at the outer edge of the inner keys.
            if i < 2 {
                let y = if i == 0 { [0.0184, 0.0190, 0.0080, 0.0094] } else { [-0.0034, -0.0028, -0.0146, -0.0132] };
                let nub = [v2(0.0402, y[0]), v2(0.0456, y[1]), v2(0.0456, y[2]), v2(0.0400, y[3])].map(at);
                lens(m, top, &rounded(&turned(&nub), 0.0008, 3), false);
            }
        }
        // Lever across the middle.
        let lever = turned(&[v2(0.0198, 0.0014), v2(0.0460, 0.0020), v2(0.0660, 0.0004), v2(0.0664, 0.0024), v2(0.0462, 0.0042), v2(0.0198, 0.0036)].map(|p| v2(p.x * k, p.y)));
        extrude(m, surf(M::InteriorPlastic), g, &rounded(&lever, 0.0006, 2), &[], 0.0074, 0.0008);
    }
    knob(m, g, 0.0145, 0.0190, Glow::BlueRed, 0.0);
}

/// Opening under the slots, right half.
const GRILLE: [Vec2; 6] = [Vec2::new(0.0730, -0.0168), Vec2::new(0.0880, -0.0162), Vec2::new(0.0945, -0.0080), Vec2::new(0.0945, 0.0080), Vec2::new(0.0880, 0.0162), Vec2::new(0.0730, 0.0168)];

/// Seven open slots at one end of the climate panel: bars over a dark floor.
fn grille(m: &mut MeshBuffer, g: Mat4, k: f32) {
    const PITCH: f32 = 0.00412;
    let floor = turned(&GRILLE.map(|q| v2(q.x * k, q.y)));
    extrude(m, surf(M::SwitchGloss), shift(g, 0.0, 0.0, -0.0029), &offset(&floor, 0.0010), &[], 0.0006, 0.0);
    let s = surf(M::InteriorPlastic);
    for i in 0..8 {
        let y = (i as f32 - 3.5) * PITCH;
        let far = if i == 0 || i == 7 { 0.0880 } else { 0.0945 };
        bevel_box(m, s, shift(g, (0.0728 + far) * 0.5 * k, y, 0.0007), Vec3::new(far - 0.0728, 0.0013, 0.0042), 0.0003);
    }
    for (x, wide, high) in [(0.0737, 0.0020, 0.0330), (0.0937, 0.0030, 0.0210)] {
        bevel_box(m, s, shift(g, x * k, 0.0, 0.0007), Vec3::new(wide, high, 0.0042), 0.0003);
    }
    // The first and the last slot are shorter.
    for y in [-3.0 * PITCH, 3.0 * PITCH] {
        bevel_box(m, s, shift(g, 0.0890 * k, y, 0.0007), Vec3::new(0.0064, 0.0036, 0.0042), 0.0003);
    }
}

/// Small raised window or button in a dark joint.
fn lens(m: &mut MeshBuffer, top: Mat4, outline: &[Vec2], lit: bool) {
    extrude(m, surf(M::MatteBlackCavity), shift(top, 0.0, 0.0, -0.0003), &offset(outline, 0.0004), &[], 0.0004, 0.0);
    extrude(m, surf(if lit { M::StartButtonLit } else { M::SatinGreyPlastic }), shift(top, 0.0, 0.0, -0.0003), outline, &[], 0.0010, 0.0003);
}

/// Drive mode strip: one long key with four names, an arrow key at either end.
fn modes(m: &mut MeshBuffer, f: Mat4) {
    let bar = whole(&[v2(0.0190, -0.0100), v2(0.0240, -0.0125), v2(0.0350, -0.0125), v2(0.0385, 0.0085), v2(0.0270, 0.0125)]);
    let tip = [v2(0.0362, -0.0125), v2(0.0480, -0.0100), v2(0.0510, -0.0030), v2(0.0490, 0.0040), v2(0.0397, 0.0080)];
    let mut tray = whole(&[v2(0.0190, -0.0100), v2(0.0240, -0.0125), v2(0.0480, -0.0112), v2(0.0510, -0.0030), v2(0.0490, 0.0045), v2(0.0270, 0.0125)]);
    tray = offset(&tray, 0.0012);
    extrude(m, surf(M::MatteBlackCavity), shift(f, 0.0, 0.0, -0.0004), &rounded(&tray, 0.0030, 3), &[], 0.0012, 0.0);
    cap(m, f, &bar.iter().map(|&p| (p, 0.0018)).collect::<Vec<_>>(), 0.0052, 0.0027, 0.0017);
    for (o, name) in [(tip.to_vec(), "forth"), (mirror(&tip), "back")] {
        let k = if name == "back" { -1.0 } else { 1.0 };
        cap(m, f, &o.iter().map(|&p| (p, 0.0014)).collect::<Vec<_>>(), 0.0048, 0.0022, 0.0016);
        glyph(m, shift(f, 0.0438 * k, -0.0025, 0.0047), name, 0.0062, M::BacklitLegend);
    }
    // The shader lights the word whose number is the current drive mode; EGO has none yet.
    for (name, x, y, mode) in [("STRADA", -0.0235, 0.0005, 0.0), ("SPORT", 0.0, 0.0050, 1.0), ("CORSA", 0.0240, 0.0005, 2.0), ("EGO", 0.0, -0.0040, 3.0)] {
        let first = m.vertices.len();
        text(m, surf(M::ModeLegend), shift(f, x, y, 0.0051), name, &label(0.0036));
        for q in &mut m.vertices[first..] {
            q.uv = [mode, 0.0];
        }
    }
}

/// Right half of the start cover seen from above, from the lifting lip up to the hinge.
const COVER: [Vec2; 4] = [Vec2::new(0.0128, -0.0240), Vec2::new(0.0226, -0.0095), Vec2::new(0.0239, 0.0105), Vec2::new(0.0135, 0.0285)];
/// Top of the start cover over the tray, from photographs 05_start_cover (1027, 0205, 0207, 0203): a plate that climbs from
/// the hinge to a soft fold across the middle, a tongue from there down to the lip with the window in it, and beside the
/// tongue a facet on each side that falls away to the edge. All edges are rounded narrowly.
struct Crown;
impl Crown {
    /// Fold: place up the slope, height. Then heights at the hinge and the lip.
    const FOLD: Vec2 = Vec2::new(0.0020, 0.0160);
    const HINGE: Vec2 = Vec2::new(0.0285, 0.0112);
    const LIP: Vec2 = Vec2::new(-0.0240, 0.0092);
    /// Facet beside the tongue: its tip at the fold, its foot at the lip, the corner in the side where it is lowest.
    const FACET: [Vec3; 3] = [v(0.0195, 0.0030, 0.0159), v(0.0104, -0.0240, 0.0092), v(0.0228, -0.0095, 0.0078)];
    const EDGE: f32 = 0.0011;

    /// The lower of two heights, with a soft edge `e` wide between them.
    fn lower(a: f32, b: f32, e: f32) -> f32 {
        0.5 * (a + b - ((a - b) * (a - b) + e * e).sqrt())
    }
    /// Height without the rounded edge.
    fn plate(p: Vec2) -> f32 {
        let line = |to: Vec2| Self::FOLD.y + (to.y - Self::FOLD.y) / (to.x - Self::FOLD.x) * (p.y - Self::FOLD.x);
        let [a, b, c] = Self::FACET;
        let n = (b - a).cross(c - a);
        let facet = a.z - (n.x * (p.x.abs() - a.x) + n.y * (p.y - a.y)) / n.z;
        Self::lower(Self::lower(line(Self::HINGE), line(Self::LIP), 0.0014), facet, 0.0003)
    }
    /// `corners` counter-clockwise.
    fn height(corners: &[Vec2], p: Vec2) -> f32 {
        let n = corners.len();
        let inside = (0..n).map(|i| { let (a, b) = (corners[i], corners[(i + 1) % n]); (b - a).normalize().perp_dot(p - a) }).fold(f32::MAX, f32::min);
        let up = 1.0 - (inside / Self::EDGE).clamp(0.0, 1.0);
        Self::plate(p) - Self::EDGE * (1.0 - (1.0 - up * up).sqrt())
    }
}

/// Button face grown by `d`. Rounded last: an inset deeper than the corner radius would fold over.
fn button_face(d: f32) -> Vec<Vec2> {
    rounded(&offset(&hexagon(0.0166, 0.0140, 0.0065), d), (0.0020 + d).max(0.0005), 4)
}

/// Place of the start button up the slope from the deck's origin.
fn button_y(deck: Mat4) -> f32 {
    deck.inverse().transform_point3(START_BUTTON).y
}

/// The word in the window of the cover: its middle on the button's face, its length.
const STOP: [f32; 2] = [-0.0091, 0.0083];

/// Start button in its well and the red cover over it. Both are parts of their own.
fn start(m: &mut MeshBuffer, deck: Mat4) {
    let f = shift(deck, 0.0, button_y(deck), PLATE + 0.0006);
    // Surround: a thin bright rim that follows the cover and runs on to a point, with a scoop in it for
    // the finger that lifts the lip.
    let tray = rounded(&whole(&[v2(0.0105, -0.0350), v2(0.0252, -0.0105), v2(0.0266, 0.0115), v2(0.0154, 0.0320)]), 0.0024, 4);
    extrude(m, surf(M::SteelPolished), shift(f, 0.0, 0.0, -0.0006), &tray, &[offset(&tray, -0.0010)], 0.0046, 0.0004);
    extrude(m, surf(M::SatinBlackPlastic), shift(f, 0.0, 0.0, -0.0004), &offset(&tray, -0.0008), &[button_face(0.0013)], 0.0012, 0.0);
    let scoop: Vec<Vec<Corner>> = [(-0.0340, 0.0088, 0.0038), (-0.0318, 0.0100, 0.0026), (-0.0280, 0.0122, 0.0012), (-0.0232, 0.0150, 0.0010)]
        .iter()
        .map(|&(y, w, z)| [(-w, z + 0.0014), (-w * 0.55, z), (w * 0.55, z), (w, z + 0.0014)].map(|(x, z)| (f.transform_point3(v(x, y, z)), 0.004)).to_vec())
        .collect();
    sheet(m, surf(M::SwitchGloss), &net(&scoop, false, 0.004, 5), 0.0006, f.z_axis.truncate());

    // The button stands a little proud, square to the deck; its travel is vertical.
    // It reaches up close under the cover, so that the driver, who looks from the side, reads the whole last word in the
    // window.
    const HIGH: f32 = 0.0070;
    let b = Surf::new(M::SwitchGloss, PartId::StartButton);
    let g = shift(f, 0.0, 0.0, 0.0007);
    let face = button_face(0.0);
    extrude(m, b, g, &face, &[button_face(-0.0022)], HIGH, 0.0008);
    extrude(m, b.with(M::SatinBlackPlastic), g, &button_face(-0.0021), &[], HIGH - 0.0006, 0.0003);
    extrude(m, b.with(M::StartButtonLit), shift(g, 0.0, 0.0, HIGH - 0.0008), &button_face(-0.0024), &[button_face(-0.0031)], 0.0006, 0.0001);
    let st = |h: f32| TextStyle { tracking: 0.10, ..TextStyle::block(h, 0.0004) };
    let stop = TextStyle { width: st(0.0034).width * STOP[1] / text_width("STOP", &st(0.0034)), ..st(0.0034) };
    for (line, x, y, st) in [("START", 0.0, 0.0062, st(0.0031)), ("ENGINE", 0.0, 0.0009, st(0.0031)), ("STOP", 0.0005, STOP[0], stop)] {
        text(m, b.with(M::StartButtonLit), shift(g, x, y, HIGH - 0.0007), line, &st);
    }
    cover(m, f);
}

/// Red cap with a window, hinged at its upper edge.
fn cover(m: &mut MeshBuffer, f: Mat4) {
    const N: usize = 240;
    let s = Surf::new(M::StartCoverRed, PartId::StartCover);
    let base = 0.0046;
    let corners = whole(&COVER);
    let hole = v2(0.0, -0.0151);
    let outline = rounded(&corners, 0.0020, 5);
    let outer = |d: f32| polar_about(&offset(&outline, d), hole, N);
    // The window looks at the driver out of the tongue.
    let window = |d: f32| {
        let q = [v2(-0.0061, -0.0202), v2(0.0061, -0.0202), v2(0.0089, -0.0073), v2(-0.0089, -0.0073)];
        polar_about(&offset(&rounded(&q, 0.0011, 5), d), hole, N)
    };
    let top = |p: Vec2| Crown::height(&corners, p);
    let ring = |p: &[Vec2], z: &dyn Fn(Vec2) -> f32| -> Vec<Vec3> { p.iter().map(|q| f.transform_point3(q.extend(z(*q)))).collect() };
    let first = m.vertices.len();
    let mut rings = vec![ring(&outer(-0.0022), &|_| base), ring(&outer(-0.0004), &|_| base), ring(&outer(0.0), &|_| base + 0.0004)];
    // Close together over the rounded edge, evenly from there to the window.
    rings.extend([0.0f32, 0.05, 0.16, 0.34, 0.60].iter().map(|k| ring(&outer(-Crown::EDGE * k), &top)));
    let (rim, lip) = (outer(-Crown::EDGE), window(0.0006));
    rings.extend((0..=26).map(|i| ring(&rim.iter().zip(&lip).map(|(a, b)| a.lerp(*b, i as f32 / 26.0)).collect::<Vec<_>>(), &top)));
    let on_top = 3..rings.len();
    rings.extend([ring(&window(0.0002), &|p| top(p) - 0.0002), ring(&window(0.0), &|p| top(p) - 0.0006), ring(&window(0.0), &|p| top(p) - 0.0024), ring(&window(0.0006), &|p| top(p) - 0.0030)]);
    // Back along the underside.
    let under: Vec<Vec2> = outer(-0.0040);
    rings.extend((1..=4).map(|i| ring(&window(0.0006).iter().zip(&under).map(|(a, b)| a.lerp(*b, i as f32 / 4.0)).collect::<Vec<_>>(), &|p| top(p) - 0.0030)));
    rings.extend([ring(&outer(-0.0024), &|p| (Crown::plate(p) - 0.0036).max(base + 0.0004)), ring(&outer(-0.0022), &|_| base)]);
    loops(m, s, &rings, Facing::Away(f.transform_point3(v(0.0, 0.0, 0.008))));
    weld_normals(m, first, 20.0);
    // The gloss shows every facet of the mesh: the top takes its normals from the form itself.
    let places: std::collections::HashSet<[u32; 3]> = rings[on_top].iter().flatten().map(|p| p.to_array().map(f32::to_bits)).collect();
    let (inv, up) = (f.inverse(), f.z_axis.truncate());
    for q in &mut m.vertices[first..] {
        if q.n().dot(up) > 0.15 && places.contains(&q.position.map(f32::to_bits)) {
            const H: f32 = 0.00004;
            let p = inv.transform_point3(q.pos()).truncate();
            let d = |e: Vec2| (top(p + e * H) - top(p - e * H)) / (2.0 * H);
            let n = f.transform_vector3(v(-d(Vec2::X), -d(Vec2::Y), 1.0)).normalize();
            q.normal = svj_core::vertex::oct_encode(n);
        }
    }
    // Hinge: knuckles on the cover between ears on the deck, with a bright pin through them.
    let h = START_COVER.pivot;
    let barrel = |x: f32| axis(v(x, h.y, h.z), Vec3::X);
    for x in [-0.0080, 0.0030] {
        pin(m, s, barrel(x), 0.0027, 0.0050, 0.0004, 24);
    }
    let across = f * Mat4::from_cols(Vec3::Y.extend(0.0), Vec3::Z.extend(0.0), Vec3::X.extend(0.0), glam::Vec4::W);
    let at = f.inverse().transform_point3(h);
    for x in [-0.0028, 0.0082, -0.0132] {
        let ear = [v2(at.x - 0.0030, -0.0002), v2(at.x + 0.0044, -0.0002), v2(at.x + 0.0030, at.z + 0.0020), v2(at.x, at.z + 0.0031), v2(at.x - 0.0030, at.z + 0.0010)].map(|p| v2(p.x + at.y, p.y));
        extrude(m, surf(M::SatinBlackPlastic), across * Mat4::from_translation(Vec3::Z * x), &rounded(&ear, 0.0012, 3), &[], 0.0050, 0.0005);
    }
    pin(m, surf(M::SteelPolished), barrel(-0.0142), 0.0012, 0.0284, 0.0002, 14);
}

/// Big menu knob on a base of four plates, and the row of keys in front of it.
fn menu_knob(m: &mut MeshBuffer, f: Mat4) {
    let base = whole(&[v2(0.0190, -0.0355), v2(0.0430, -0.0190), v2(0.0430, 0.0140), v2(0.0265, 0.0258)]);
    extrude(m, surf(M::SatinBlackPlastic), shift(f, 0.0, 0.0, -0.0008), &rounded(&base, 0.0030, 4), &[], 0.0030, 0.0010);
    let g = shift(f, 0.0, 0.0, 0.0021);
    // Upper plates and lower plates, with a gap along both axes.
    let up = [v2(0.0012, 0.0205), v2(0.0205, 0.0012), v2(0.0416, 0.0012), v2(0.0416, 0.0132), v2(0.0258, 0.0244), v2(0.0012, 0.0244)];
    let low = [v2(0.0012, -0.0205), v2(0.0205, -0.0012), v2(0.0416, -0.0012), v2(0.0416, -0.0182), v2(0.0182, -0.0341), v2(0.0012, -0.0341)];
    for k in [1.0f32, -1.0] {
        for (i, q) in [up, low].iter().enumerate() {
            let q = turned(&q.map(|p| v2(p.x * k, p.y)));
            cap(m, g, &q.iter().map(|&p| (p, 0.0014)).collect::<Vec<_>>(), 0.0042, 0.0020, 0.0013);
            let y = if i == 0 { 1.0 } else { -1.0 };
            let top = shift(g, 0.0, 0.0, 0.0042);
            pip(m, top, v2(0.0335 * k, if i == 0 { 0.0152 } else { -0.0205 }), -0.80 * k * y, k < 0.0 && i == 1);
            glyph(m, shift(top, 0.0345 * k, 0.0078 * y, -0.0001), if k > 0.0 { "more" } else { "less" }, 0.0048, M::BacklitLegend);
        }
    }
    knob(m, g, 0.0176, 0.0195, Glow::Red, 0.0034);
    let mid = [v2(-0.0165, -0.0500), v2(0.0165, -0.0500), v2(0.0190, -0.0382), v2(-0.0190, -0.0382)];
    button(m, f, &mid, 0.0048);
    text(m, surf(M::BacklitLegend), shift(f, 0.0, -0.0441, 0.0047), "RETURN", &label(0.0042));
    for (k, name) in [(1.0f32, "more"), (-1.0, "less")] {
        let q = turned(&[v2(0.0185, -0.0500), v2(0.0290, -0.0482), v2(0.0400, -0.0318), v2(0.0320, -0.0290), v2(0.0210, -0.0374)].map(|p| v2(p.x * k, p.y)));
        button(m, f, &q, 0.0044);
        glyph(m, shift(f, 0.0282 * k, -0.0398, 0.0043), name, 0.0050, M::BacklitLegend);
    }
}

/// Lettering on a key, `h` high.
fn label(h: f32) -> TextStyle {
    TextStyle { tracking: 0.12, width: 0.9, ..TextStyle::block(h, 0.0004) }
}

/// Keys down both edges, each column in a gloss frame, and the volume knob on the passenger's side.
fn side_buttons(m: &mut MeshBuffer, f: Mat4) {
    for (k, names) in [(1.0f32, ["RADIO", "MEDIA", "NAME", "TEL"]), (-1.0, ["NAV", "INFO", "CAR", "SETUP"])] {
        let place = |p: &[Vec2]| turned(&p.iter().map(|q| v2(q.x * k, q.y)).collect::<Vec<_>>());
        // Bed that both long edges of the column share; it leans in towards the tip like the plate.
        let inner = |y: f32| 0.0665 + 0.06 * (y + 0.05).min(0.0);
        let outer = |y: f32| 0.1005 + 0.10 * (y + 0.02).min(0.0);
        let bed = [v2(inner(-0.112) - 0.002, -0.1122), v2(outer(-0.112) - 0.013, -0.1167), v2(outer(-0.099) + 0.002, -0.0985), v2(outer(0.0) + 0.002, -0.0110), v2(outer(0.0) - 0.004, -0.0060), v2(inner(0.0) - 0.002, -0.0020)];
        extrude(m, surf(M::SwitchGloss), shift(f, 0.0, 0.0, -0.0010), &rounded(&place(&bed), 0.0030, 3), &[], 0.0024, 0.0007);
        for (i, name) in names.iter().enumerate() {
            let (top, foot) = (-0.0040 - 0.0268 * i as f32, -0.0040 - 0.0268 * (i + 1) as f32 + 0.0016);
            let slant = 0.0035;
            let mut q = vec![v2(inner(foot), foot), v2(outer(foot), foot - slant), v2(outer(top), top - slant), v2(inner(top), top)];
            if i == 3 {
                q[1] = v2(outer(foot) - 0.0130, foot - slant);
                q.insert(2, v2(outer(foot + 0.010), foot + 0.0100));
            }
            button(m, shift(f, 0.0, 0.0, 0.0012), &place(&q), 0.0056);
            let c = v2((inner(top) + outer(top)) * 0.5 - 0.0008, (top + foot) * 0.5 - slant * 0.5);
            let g = shift(f, 0.0, 0.0, 0.0067);
            text(m, surf(M::BacklitLegend), shift(g, (c.x - 0.0015) * k, c.y - 0.0010, 0.0) * Mat4::from_rotation_z(-0.10 * k), name, &label(0.0042));
            pip(m, shift(g, 0.0, 0.0, 0.0001), v2((inner(top) + 0.0038) * k, c.y + 0.0060), 1.3 * k, *name == "NAV");
        }
    }
    knob(m, shift(f, 0.0865, 0.0140, 0.0), 0.0098, 0.0150, Glow::Red, 0.0);
    glyph(m, shift(f, 0.0850, 0.0345, -0.0002), "volume", 0.0056, M::BacklitLegend);
}

/// Front end of the armrest, on both sides of the gear buttons (Z).
pub const REST: f32 = 0.2340;

/// Height of the armrest over the tunnel.
pub fn armrest(z: f32) -> f32 {
    lookup(&[[-0.5600, 0.4860], [-0.4000, 0.4830], [-0.0800, 0.4760], [REST, 0.4690], [REST + 0.0140, 0.4650], [REST + 0.0800, 0.4430]], z, 1)
}

/// Where the gear keys lie: they lean back into the tray of the armrest.
pub fn gear_frame() -> Mat4 {
    frame(v(0.0, 0.4745, 0.2210), v(0.0, 0.97, -0.25).normalize(), Vec3::Z)
}

/// Plate of the gear keys, seen from above: it runs back to a point between the tips of the armrest's leather
/// (`04_center_console_p_is7qzLuFM_0302`, `07_seats_t8H2iQAirOs_0216`).
pub fn gear_plate() -> Vec<Vec2> {
    rounded(&[v2(-0.0130, -0.0730), v2(0.0130, -0.0730), v2(0.0530, -0.0215), v2(0.0660, 0.0010), v2(0.0560, 0.0300), v2(-0.0560, 0.0300), v2(-0.0660, 0.0010), v2(-0.0530, -0.0215)], 0.004, 4)
}

/// Reverse, parking brake and manual: keys between the console and the armrest.
fn gear_buttons(m: &mut MeshBuffer) {
    let f = gear_frame();
    let plate = gear_plate();
    // Ahead of the rocker it is open: the channel is deep and dark there.
    let slab = |from: f32, to: f32| [v2(-0.0152, from), v2(0.0152, from), v2(0.0152, to), v2(-0.0152, to)];
    let deep = slab(-0.0075, 0.0265);
    extrude(m, surf(M::SwitchGloss), shift(f, 0.0, 0.0, -0.0100), &offset(&plate, -0.0010), &[deep.to_vec()], 0.0130, 0.0004);
    extrude(m, surf(M::MatteBlackCavity), shift(f, 0.0, 0.0, -0.0098), &offset(&deep, 0.0010), &[], 0.0010, 0.0);
    // A rim runs round it, soft at the top. It goes down through the suede, which falls away from it towards the console.
    extrude(m, surf(M::InteriorPlastic), shift(f, 0.0, 0.0, -0.0320), &offset(&plate, 0.0020), &[offset(&plate, -0.0012)], 0.0378, 0.0012);
    // Outer keys are hexagons with a fine light edge on a sloping shoulder, whose arms run back beside a channel. In it lie a
    // smooth panel, the rocker of the brake with a light lip, and the dark towards the console.
    for (k, name) in [(-1.0f32, "R"), (1.0, "M")] {
        let shoulder = turned(&[v2(0.0165, -0.0600), v2(0.0205, -0.0600), v2(0.0495, -0.0215), v2(0.0610, 0.0020), v2(0.0510, 0.0240), v2(0.0165, 0.0240)].map(|p| v2(p.x * k, p.y)));
        extrude(m, surf(M::SatinBlackPlastic), shift(f, 0.0, 0.0, 0.0026), &rounded(&shoulder, 0.0020, 3), &[], 0.0050, 0.0012);
        let hexa = turned(&[v2(0.0230, -0.0110), v2(0.0440, -0.0140), v2(0.0530, 0.0020), v2(0.0450, 0.0170), v2(0.0230, 0.0150)].map(|p| v2(p.x * k, p.y)));
        button(m, shift(f, 0.0, 0.0, 0.0075), &hexa, 0.0044);
        let rim = rounded(&hexa, 0.0016, 3);
        extrude(m, surf(M::SatinGreyPlastic), shift(f, 0.0, 0.0, 0.0075), &offset(&rim, 0.0005), &[offset(&rim, -0.0003)], 0.0036, 0.0002);
        text(m, surf(M::StartButtonLit), shift(f, 0.0370 * k, 0.0010, 0.0118), name, &TextStyle::block(0.0084, 0.0004));
    }
    extrude(m, surf(M::SatinBlackPlastic), shift(f, 0.0, 0.0, 0.0024), &rounded(&slab(-0.0680, -0.0425), 0.0016, 3), &[], 0.0030, 0.0008);
    let rocker = shift(f, 0.0, -0.0290, 0.0026) * Mat4::from_rotation_x(0.10);
    button(m, rocker, &slab(-0.0125, 0.0120), 0.0048);
    text(m, surf(M::StartButtonLit), shift(rocker, 0.0, 0.0, 0.0047), "P", &TextStyle::block(0.0050, 0.0004));
    ring(m, surf(M::StartButtonLit), shift(rocker, 0.0, 0.0, 0.0046), 0.0042, 0.0050, 0.0005, 0.0001, 32);
    let lip = shift(f, 0.0, 0.0, 0.0026);
    extrude(m, surf(M::InteriorPlastic), lip, &rounded(&slab(-0.0155, -0.0085), 0.0016, 3), &[], 0.0120, 0.0012);
    extrude(m, surf(M::SatinGreyPlastic), lip, &rounded(&slab(-0.0092, -0.0072).map(|p| p * v2(0.94, 1.0)), 0.0006, 2), &[], 0.0112, 0.0005);
}

/// The page finds the key by its place: `REVERSE_KEY` in web/src/interaction/targets.ts.
#[test]
fn the_page_knows_where_the_key_r_is() {
    let (low, high) = (v(0.021, 0.474, 0.203), v(0.055, 0.494, 0.240));
    let m = part(gear_buttons);
    // Its letter is the only red print on this side.
    let letter: Vec<Vec3> = m.vertices.iter().filter(|q| q.material() == M::StartButtonLit as u32 && q.pos().x > 0.02).map(|q| q.pos()).collect();
    assert!(letter.len() > 20, "{} corners", letter.len());
    let (a, b) = letter.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    assert!(a.cmpgt(low + 0.004).all() && b.cmplt(high - 0.004).all(), "{a} to {b}");
    // The whole cap of the key lies in the box.
    let cap = [v2(-0.0230, -0.0110), v2(-0.0440, -0.0140), v2(-0.0530, 0.0020), v2(-0.0450, 0.0170), v2(-0.0230, 0.0150)];
    for p in cap.map(|c| gear_frame().transform_point3((c * 0.97).extend(0.0119))) {
        assert!(p.cmpge(low).all() && p.cmple(high).all(), "{p}");
    }
}
