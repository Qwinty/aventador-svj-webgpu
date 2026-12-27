//! Rear fascia: moulded hexagon grille, twin titanium tips, radiator ducts under the lamps.
use super::super::solid::{both, polygon, Honeycomb, Plane};
use super::kit::*;
use crate::hardware::{axis, circle, extrude_warped, fillet, grid, hull, lathe, offset, rounded, Surf};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::TAILPIPE_L;
use svj_core::{MaterialId as M, PartId as P};

const SHELL: Surf = Surf::new(M::SatinBlackPlastic, P::ShellStatic);
/// Frame of the grille and its upper cells are mid grey in every photograph, the lower cells and all behind them black.
const FRAME: Surf = Surf::new(M::SatinGreyPlastic, P::ShellStatic);
/// Barrel of a tip: burnt nearly black, only the rolled lip stays bare (six cars).
const SLEEVE: Surf = Surf::new(M::SatinBlackPlastic, P::ExhaustStatic);
/// Smooth satin metal without a mirror image (cast metal looks like concrete at this size).
const LIP: Surf = Surf::new(M::LampReflectorDark, P::ExhaustStatic);

/// The grille is one moulding, folded at its cross bar and bowed away from the viewer towards the sides
/// (`rear_mesh_exhaust_M-Bvors61aE_0546` and `_0549`). Surface, cells and frame are solved from 15 corners in three
/// photographs, `Y` (both sides), `T1` and `V4`, to about 1 pixel: 1 to 2 mm across, 4 mm in depth.
/// Height and place of the fold, how fast the part above and the part below run away from the viewer, the bow (1/m, straight beyond `BOW_END`).
/// The upper part catches the light from above, the lower one faces the ground: that is why it looks like a second, darker mesh.
const FOLD: Vec2 = v2(0.6200, -2.2085);
const LEAN: [f32; 2] = [0.555, 0.436];
const BOW: f32 = 0.342;
const BOW_END: f32 = 0.42;
/// How far the dark wall lies behind the face.
const WALL: f32 = -0.0300;
/// Front and back of the sheets of cells, relative to the front of the grille.
const SHEET: [f32; 2] = [-0.0005, -0.0055];
/// The fine mesh lies further behind the upper fields than behind the lower ones, on the back of the moulding.
const FINE: [f32; 2] = [-0.0200, -0.0150];
/// The plates end this far short of the ribbon: its sides bow inwards, and a plate that reaches
/// under them comes out through the paint. The shroud closes the gap.
const OVERLAP: f32 = -0.0026;
/// Along the lip they reach down behind its edge instead.
const TUCK: f32 = 0.0045;
const WALL_TUCK: f32 = 0.0200;
/// Moulded cells and the fine mesh behind them.
const CELLS: [Hexes; 2] = [
    Hexes { rise: 0.0181, wall: 0.0033, stretch: 0.0045, round: 0.0030, origin: Vec2::ZERO },
    Hexes { rise: 0.0187, wall: 0.0033, stretch: 0.0043, round: 0.0030, origin: Vec2::ZERO },
];
const FINE_PITCH: f32 = 0.0062;
/// The grille is one moulded frame with openings; a sheet of cells sits a little deeper in each. Everything here is
/// measured in the straight rear view of a real car, between the ribbon, the carbon below it and the two tips.
/// Half the height of the rounded cross bar, and how far it stands on the frame.
const BAR_HALF: f32 = 0.0058;
const BAR_UP: f32 = 0.0006;
/// Enough sections for its bow.
const BAR_ROWS: usize = 28;
/// Where the fields end: along the top from the middle outwards, along the leg above and below the bar (these relative to (tip, bar)), and the sill.
const HEAD: [Vec2; 3] = [v2(0.0, 0.6920), v2(0.2386, 0.6873), v2(0.3241, 0.6785)];
const SIDE: [[Vec2; 2]; 2] = [[v2(0.0582, 0.0558), v2(0.1366, 0.0009)], [v2(0.1410, -0.0140), v2(0.2473, -0.0948)]];
const SILL_Y: f32 = 0.5315;
const FRAME_FACE: f32 = 0.0045;
/// Opening round a tip relative to (tip, bar) with the car's outside at +x, and the width of the band round it.
const COLLAR: [Vec2; 6] = [v2(0.0325, 0.0385), v2(-0.0353, 0.0385), v2(-0.0740, 0.0), v2(-0.0500, -0.0860), v2(0.0500, -0.0860), v2(0.0717, 0.0)];
const BAND: f32 = 0.0072;
/// Ribs from the band up to the frame, the inner one first, and half their width.
const RIBS: [[Vec2; 2]; 2] = [[v2(-0.0379, 0.0443), v2(-0.0493, 0.0663)], [v2(0.0374, 0.0450), v2(0.0419, 0.0558)]];
const RIB_HALF: f32 = 0.0041;
/// The band widens to a foot at the bottom, towards the middle of the car.
const FOOT: [Vec2; 2] = [v2(-0.0550, -0.0890), v2(-0.0710, -0.1060)];
/// Centre of one cell: in the middle fields above and below the bar (relative to the bar), then above the tip, beside it and
/// below that (relative to (tip, bar)).
const CELL_MID: [f32; 2] = [0.0182, -0.0172];
const CELL_TIP: [Vec2; 3] = [v2(0.0037, 0.0615), v2(0.0847, 0.0140), v2(0.1344, -0.0424)];

/// Outer radius of the tips; `TAILPIPE_L` is the middle of their rear opening.
const TIP_R: f32 = 0.0540;
/// The barrel climbs towards its mouth, metres per metre: 19 mm between the grille and the mouth, seen in `Y` (both sides) and `V4`. The mouth itself is upright.
/// So it stands in the middle of its opening, and its pipe comes in 2 cm lower.
const TIP_LEAN: f32 = 0.195;
/// The tip starts here and swallows the exhaust's pipe, which ends at z = −2.205 with radius 38 mm.
const TIP_START_Z: f32 = -2.108;
const PIPE_END_Z: f32 = -2.205;
const PIPE_R: f32 = 0.0380;
const TIP_SEGS: usize = 112;
/// Radius of the perforated liner at its two ends, and how far behind the lip it starts.
const LINER: [f32; 2] = [0.0470, 0.0368];
const LINER_START: f32 = 0.0125;
/// The bore inside the exhaust's own pipe: clear of its wall, along its centreline (z, y).
const BORE_R: f32 = 0.0350;
const BORE: [(f32, f32); 7] = [(-2.2030, 0.6067), (-2.1880, 0.6038), (-2.1740, 0.6014), (-2.1600, 0.6002), (-2.1400, 0.6000), (-2.1000, 0.6000), (-2.0660, 0.6000)];
/// Texture coordinate v of the liner: the shader reads -1 - v as the share of its length from the mouth, and draws burnt titanium that soot covers further in.
const LINER_V: f32 = -1.0;
/// Rows of the liner's skin, enough for its soot to darken without a step.
const LINER_ROWS: usize = 9;
/// Black of the liner's holes and of the pipe behind it. Everything else is lighter than the soot: matt black, the carpet (its sheen), black oxide (sparkles).
const HOLE: M = M::PlaqueInk;
/// Windows in the band behind the lip, and the angle each one covers.
const TIP_WINDOWS: usize = 6;
const TIP_WINDOW: f32 = 0.76;
const WINDOW_CORNER: f32 = 0.0030;
/// Rows of holes in the bronze liner.
const TIP_ROWS: usize = 8;
const TIP_HOLES: usize = 42;

pub fn build(m: &mut MeshBuffer, cage: &Anchors, flanges: &Flanges) {
    grille(m, cage, flanges);
    joint(m, cage);
    both(m, P::ExhaustStatic, tip);
    radiator(m, cage, flanges, false);
    let mut right = MeshBuffer::default();
    radiator(&mut right, cage, flanges, true);
    m.append(&right, Mat4::from_scale(p(-1.0, 1.0, 1.0)));
}

/// Keep the part of a convex polygon on the side of the line a - b where `at` lies, `gap` away from the line.
fn beside(q: &[Vec2], [a, b]: [Vec2; 2], gap: f32, at: Vec2) -> Vec<Vec2> {
    let (a, b) = if (b - a).perp_dot(at - a) < 0.0 { (b, a) } else { (a, b) };
    let side = (b - a).normalize().perp() * gap;
    half(q, a + side, b + side)
}

/// Half of a plate above or below the level `y`, with the holes that cross this level cut out of its edge.
fn halved(plate: &[Vec2], holes: &[Vec<Vec2>], y: f32, upper: bool) -> Vec<Vec2> {
    let up = if upper { 1.0 } else { -1.0 };
    let inside = |q: Vec2| (q.y - y) * up > 0.0;
    let on = |a: Vec2, b: Vec2| a.lerp(b, (y - a.y) / (b.y - a.y));
    let mut q = half(plate, v2(-up, y), v2(up, y));
    let level = |c: Vec2| (c.y - y).abs() < 1e-5;
    let cut = (0..q.len()).find(|&i| level(q[i]) && level(q[(i + 1) % q.len()])).unwrap();
    // The cut runs from the last point to the first one, counter-clockwise: the holes follow it clockwise.
    let turn = (cut + 1) % q.len();
    q.rotate_left(turn);
    let mut bites: Vec<Vec<Vec2>> = holes
        .iter()
        .map(|h| {
            let mut h: Vec<Vec2> = ccw(h.clone()).into_iter().rev().collect();
            let n = h.len();
            let enter = (0..n).find(|&i| !inside(h[i]) && inside(h[(i + 1) % n])).unwrap();
            h.rotate_left(enter);
            let last = (1..n).take_while(|&i| inside(h[i])).last().unwrap();
            let mut bite = vec![on(h[0], h[1])];
            bite.extend(&h[1..=last]);
            bite.push(on(h[last], h[(last + 1) % n]));
            bite
        })
        .collect();
    bites.sort_by(|a, b| (a[0].x * up).total_cmp(&(b[0].x * up)));
    q.extend(bites.into_iter().flatten());
    q
}

fn grille(m: &mut MeshBuffer, cage: &Anchors, flanges: &Flanges) {
    let [s2, m1, m0] = cage.all(["sh2", "M1", "M0"]);
    // The painted edge down to the carbon, one point past it for the direction there.
    let edge = cage.all(["Ri", "R1", "Rn", "Ra", "Rm", "Rb", "R2", "Rc"]);
    let r2 = edge[6];
    // Drawn as seen straight from behind: x is the car's right, y the height above the ground, z how far a point stands out of the folded face.
    // The bow comes last, when all of it is built.
    let grille = &mut MeshBuffer::default();
    let bow = |x: f32| BOW * x.abs().min(BOW_END) * (2.0 * x.abs() - x.abs().min(BOW_END));
    let flat = |q: Vec3| v2(-q.x, q.y);
    let lean = |y: f32| if y > FOLD.x { LEAN[0] } else { -LEAN[1] };
    let at = |q: Vec3| p(-q.x, q.y, FOLD.y + lean(q.y) * (q.y - FOLD.x) - q.z);
    // The painted edge is a curve: halfway between two points it leaves their chord by up to 5 mm.
    let halfway = |w: &[Vec3]| (w[1] + w[2]) * 0.5625 - (w[0] + w[3]) * 0.0625;
    let bent: Vec<Vec3> = edge.windows(4).flat_map(|w| [w[1], halfway(w)]).chain([r2]).collect();
    let left: Vec<Vec2> = bent.iter().map(|q| flat(*q)).collect();
    let mirror = |q: Vec2| v2(-q.x, q.y);
    let closed = |left: &[Vec2]| ccw(left.iter().copied().chain(left.iter().rev().filter(|q| q.x < 0.0).map(|q| mirror(*q))).collect());
    let on_leg = |y: f32| {
        let [a, b] = [edge[3], edge[5]].map(flat);
        a.lerp(b, (y - a.y) / (b.y - a.y))
    };
    // Along the lip it reaches down behind the edge.
    let (elbow, corner) = (left[left.len() - 2], flat(r2));
    let filled = |deep: f32| {
        let end = corner + (corner - elbow) * ((r2.y - s2.y + deep) / (elbow.y - corner.y));
        let q: Vec<Vec2> = left[..left.len() - 1].iter().copied().chain([end, flat(m1) - Vec2::Y * deep, flat(m0) - Vec2::Y * deep]).collect();
        offset(&closed(&q), OVERLAP)
    };
    let plate = filled(TUCK);

    // The bottom edge is searched below its line, or the sharp corners catch the ribbon's flange twice.
    let low = [s2, m1, m0].map(|q| q + p(0.0, -0.013, 0.006));
    let rim: Vec<Vec3> = bent.into_iter().chain(low).collect();
    let rim: Vec<Vec3> = rim.iter().copied().chain(rim.iter().rev().map(|q| q * p(-1.0, 1.0, 1.0))).collect();
    let ribbon = flanges.ring(&rim, 0.015);
    let bar = FOLD.x;
    let centre = v2(0.0, bar);

    // The six kinds of field; those of the +x half are mirrored to the other one.
    let hub = v2(TAILPIPE_L.x, bar);
    let both_sides = |q: &[Vec2], l: [Vec2; 2], gap: f32| beside(&beside(q, l, gap, centre), l.map(mirror), gap, centre);
    let inner = vec![v2(-0.7, SILL_Y), v2(0.7, SILL_Y), v2(0.7, 0.75), v2(-0.7, 0.75)];
    let inner = HEAD.windows(2).fold(inner, |q, l| both_sides(&q, [l[0], l[1]], 0.0));
    let level = [v2(-1.0, bar), v2(1.0, bar)];
    let ring = COLLAR.map(|q| hub + q);
    let edge = |i: usize| [ring[i], ring[(i + 1) % 6]];
    let rib = |i: usize| RIBS[i].map(|q| hub + q);
    let [upper, lower] = [1.0, 0.0].map(|y| beside(&inner, level, BAR_HALF, v2(0.0, y)));
    let [upper, lower] = [(upper, SIDE[0]), (lower, SIDE[1])].map(|(q, l)| both_sides(&q, l.map(|c| hub + c), 0.0));
    let (over, out) = (hub + v2(0.0, 0.07), hub + v2(0.10, 0.0));
    let mid_up = both_sides(&both_sides(&upper, edge(1), BAND), rib(0), RIB_HALF);
    let mid_low = both_sides(&both_sides(&lower, edge(2), BAND), FOOT.map(|q| hub + q), 0.0);
    let above = beside(&beside(&beside(&upper, rib(0), RIB_HALF, over), rib(1), RIB_HALF, over), edge(0), BAND, over);
    let out_up = beside(&beside(&upper, rib(1), RIB_HALF, out), edge(5), BAND, out);
    let out_low = beside(&lower, edge(4), BAND, out);
    let mid = |k: usize| v2(0.0, bar + CELL_MID[k]);
    // Outline, centre of one cell, one on each side.
    let fields = [
        (mid_up, mid(0), false),
        (mid_low, mid(1), false),
        (above, hub + CELL_TIP[0], true),
        (out_up, hub + CELL_TIP[1], true),
        (out_low, hub + CELL_TIP[2], true),
    ];
    let twin = |q: &[Vec2]| ccw(q.iter().map(|q| mirror(*q)).collect());
    // Edges shorter than their rounding turn an opening inside out.
    let tidy = |q: &[Vec2]| {
        let mut q = q.to_vec();
        q.dedup_by(|a, b| a.distance(*b) < 0.0040);
        q
    };

    let mut openings = [vec![], vec![]];
    for (field, origin, two) in &fields {
        let field = &tidy(field);
        let below = usize::from(origin.y < bar);
        let mut place = |outline: &[Vec2], open: &[Vec<Vec2>]| {
            extrude_warped(grille, FRAME, outline, open, SHEET[0] - SHEET[1], 0.0010, 1, |q| at(q + Vec3::Z * SHEET[1]));
            let q: Vec<Vec3> = outline.iter().map(|c| at(c.extend(FINE[below]))).collect();
            let pl = Plane::new(q[0], -Vec3::X, p(0.0, lean(origin.y), -1.0).normalize());
            Honeycomb { pitch: FINE_PITCH, bar: 0.0013, depth: 0.0030 }.build(grille, pl, &q, M::MeshGrille, P::ShellStatic);
        };
        let open = Hexes { origin: *origin, ..CELLS[below] }.fill(&offset(field, -0.0022));
        let sheet = offset(field, 0.0022);
        place(&sheet, &open);
        openings[below].push(rounded(field, 0.0050, 4));
        if *two {
            place(&twin(&sheet), &open.iter().map(|q| twin(q)).collect::<Vec<_>>());
            openings[below].push(rounded(&twin(field), 0.0050, 4));
        }
    }
    // The frame in two halves that meet under the bar, and the dark wall behind it with round holes for the tips.
    let round = [ring.to_vec(), twin(&ring)].map(|q| rounded(&ccw(q), 0.009, 4));
    // The leaning tip meets the leaning wall at another height in each half. The wall ends inside the tip, with no gap to look through.
    let middle = |k: usize| {
        let (lean, edge) = ([LEAN[0], -LEAN[1]][k], [TIP_R, -TIP_R][k]);
        let level = TAILPIPE_L.y - TIP_LEAN * (FOLD.y - WALL + bow(hub.x) - TAILPIPE_L.z);
        (level - TIP_LEAN * lean * (edge - bar)) / (1.0 + TIP_LEAN * lean)
    };
    for (k, open) in openings.iter().enumerate() {
        let pipes = [hub, mirror(hub)].map(|c| circle(v2(c.x, middle(k)), TIP_R - 0.002, 64));
        let back = FINE[k] - 0.0002;
        extrude_warped(grille, FRAME, &halved(&plate, &round, bar, k == 0), open, FRAME_FACE - back, 0.0020, 1, |q| at(q + Vec3::Z * back));
        extrude_warped(grille, SHELL.with(M::MatteBlackCavity), &halved(&filled(WALL_TUCK), &pipes, bar, k == 0), &[], 0.0015, 0.0, 1, |q| at(q + Vec3::Z * WALL));
    }
    // The bar rounds the fold: a parabola that runs into both faces.
    let crown = |d: f32| {
        let (w, t) = (BAR_HALF, d + BAR_HALF);
        FOLD.y + LEAN[1] * (w - t) + (LEAN[0] + LEAN[1]) * t * t / (4.0 * w)
    };
    let section = |x: f32| -> Vec<Vec3> {
        let front = (0..=10).map(|i| BAR_HALF * (i as f32 / 5.0 - 1.0)).map(|d| p(-x, bar + d, crown(d) - FRAME_FACE - BAR_UP));
        front.chain([BAR_HALF, -BAR_HALF].map(|d| p(-x, bar + d, crown(d) - FRAME_FACE + 0.0040))).collect()
    };
    let mut beam = |from: f32, to: f32| skin(grille, FRAME, (0..=BAR_ROWS).map(|i| section(from + (to - from) * i as f32 / BAR_ROWS as f32)).collect(), (true, true));
    let (inner_end, outer_end) = (hub.x + COLLAR[2].x - 0.0025, hub.x + COLLAR[5].x + 0.0025);
    let side_end = -on_leg(bar + BAR_HALF).x + OVERLAP - 0.0010;
    beam(-inner_end, inner_end);
    beam(outer_end, side_end);
    beam(-side_end, -outer_end);

    // Bowed by the tool that bends door parts along the car: it moves points along X, by a function of the other two.
    let turn = Mat4::from_cols(Vec3::Y.extend(0.0), Vec3::Z.extend(0.0), Vec3::X.extend(0.0), glam::Vec4::W);
    let mut turned = MeshBuffer::default();
    turned.append(grille, turn);
    crate::door_opening::bend(&mut turned, |q| -bow(q.y));
    m.append(&turned, turn.inverse());

    // Shroud between the painted ribbon and the dark wall.
    let end: Vec<Vec3> = ribbon.iter().map(|q| at(flat(*q).extend(WALL - 0.0020)) + Vec3::Z * bow(q.x)).collect();
    tunnel(m, SHELL, &ribbon, &end);
}

/// The painted frame stands over the carbon shelf with a dark joint between them: this strip closes it behind the rim.
fn joint(m: &mut MeshBuffer, cage: &Anchors) {
    let rim = cage.all(["R2", "Rc", "Rd", "R3"]);
    let (high, deep) = (rim.map(|q| (q.x, q.y)), rim.map(|q| (q.x, q.z)));
    let (from, to, n) = (0.590, 0.875, 24);
    for side in [1.0, -1.0] {
        grid(m, SHELL.with(M::MatteBlackCavity), n + 1, 2, false, |i, j| {
            // Both sides face backwards.
            let k = if side > 0.0 { n - i } else { i };
            let x = from + (to - from) * k as f32 / n as f32;
            // It runs out at both ends.
            let tall = 0.0220 * ((x - from).min(to - x) / 0.030).clamp(0.0, 1.0);
            let q = p(x * side, curve(&high, x) - 0.0020 - [tall, 0.0][j], curve(&deep, x) + 0.0120);
            (q, v2(x, q.y))
        });
    }
}

/// One tip: sleeve with a slotted band and a rolled lip, wide inner pipe, collar over the exhaust.
fn tip(m: &mut MeshBuffer) {
    let c = TAILPIPE_L;
    let mut level = MeshBuffer::default();
    barrel(&mut level);
    m.append(&level, Mat4::from_cols(Vec3::X.extend(0.0), Vec3::Y.extend(0.0), p(0.0, -TIP_LEAN, 1.0).extend(0.0), p(0.0, TIP_LEAN * c.z, 0.0).extend(1.0)));
    // The bore runs on inside the exhaust's own pipe until it is lost in the dark.
    let depth = |k: usize| BORE[k.min(BORE.len() - 1)];
    let ring = |k: usize| circle(Vec2::ZERO, BORE_R, TIP_SEGS / 2).iter().map(|q| p(c.x + q.x, depth(k).1 + q.y, depth(k).0)).collect::<Vec<_>>();
    for k in 1..BORE.len() {
        tunnel(m, SLEEVE.with(HOLE), &ring(k - 1), &ring(k));
    }
    let mut end = ring(BORE.len() - 1);
    if (end[1] - end[0]).cross(end[2] - end[1]).z > 0.0 {
        end.reverse();
    }
    polygon(m, &end, HOLE, P::ExhaustStatic);
}

/// The tip lying level, its mouth in place.
fn barrel(m: &mut MeshBuffer) {
    let c = TAILPIPE_L;
    let at = axis(c.with_z(TIP_START_Z), -Vec3::Z);
    let l = TIP_START_Z - c.z;
    let r = TIP_R;
    let dull = SLEEVE.with(M::SteelDark);
    let liner = SLEEVE.with(M::HardwareBlackOxide);
    let band = l - 0.0370;
    let gap = 0.0190;
    // Outside, up to the slotted band, closed inwards at the front.
    let sleeve = [
        (v2(r - 0.0022, 0.0), 0.0), (v2(r - 0.0006, 0.0), 0.0006), (v2(r - 0.0004, band - 0.0010), 0.0008), (v2(r - 0.0030, band), 0.0),
    ];
    lathe(m, SLEEVE, at, &fillet(&sleeve, 3, false), TIP_SEGS);
    // Rolled lip and the bore down to the pipe.
    let joint = TIP_START_Z - PIPE_END_Z;
    let lip = [
        (v2(r - 0.0032, band + gap - 0.0002), 0.0), (v2(r + 0.0002, band + gap + 0.0006), 0.0012), (v2(r + 0.0010, l - 0.0070), 0.0040), (v2(r - 0.0008, l), 0.0034),
        (v2(r - 0.0066, l), 0.0034), (v2(LINER[0], l - LINER_START), 0.0030),
    ];
    lathe(m, LIP, at, &fillet(&lip, 5, false), TIP_SEGS);
    let on_liner = |t: f32| v2(LINER[0], l - LINER_START).lerp(v2(LINER[1], joint + 0.0070), t);
    let first = m.vertices.len();
    let share = |j: usize| j as f32 / (LINER_ROWS - 1) as f32;
    lathe(m, SLEEVE.with(M::TitaniumHeatBlued), at, &(0..LINER_ROWS).map(|j| on_liner(share(j))).collect::<Vec<_>>(), TIP_SEGS);
    let (y0, y1) = (on_liner(0.0).y, on_liner(1.0).y);
    for v in &mut m.vertices[first..] {
        v.uv[1] = LINER_V - ((TIP_START_Z - v.position[2] - y0) / (y1 - y0)).clamp(0.0, 1.0);
    }
    // Collar over the exhaust's own pipe, which climbs like the tip: cut upright it is 0.7 mm taller than round.
    let collar = [
        (v2(PIPE_R + 0.0014, joint + 0.0012), 0.0), (v2(PIPE_R + 0.0014, joint - 0.0300), 0.0008), (v2(PIPE_R + 0.0036, joint - 0.0300), 0.0008), (v2(PIPE_R + 0.0036, joint + 0.0060), 0.0),
    ];
    lathe(m, dull, at, &fillet(&collar, 5, false), TIP_SEGS);
    // A step after the liner, down to the bore.
    let step = [
        (v2(LINER[1], joint + 0.0070), 0.0), (v2(LINER[1] - 0.0002, joint + 0.0040), 0.0008), (v2(BORE_R + 0.0006, joint + 0.0036), 0.0006), (v2(BORE_R, joint - 0.0020), 0.0),
    ];
    lathe(m, SLEEVE.with(HOLE), at, &fillet(&step, 5, false), TIP_SEGS);
    // Band clamp where the collar grips the pipe.
    crate::hardware::hose_clamp(m, SLEEVE.with(M::SteelPolished), at * Mat4::from_translation(Vec3::Z * (joint - 0.0240)), PIPE_R + 0.0038, 0.0090);

    // Band with long windows, one tile per window, bent round the sleeve.
    let rb = r - 0.0030;
    let w = std::f32::consts::TAU * rb / TIP_WINDOWS as f32;
    let reach = w * TIP_WINDOW * 0.5;
    let slot = dense(&rounded(&[v2(-reach, 0.0032), v2(reach, 0.0032), v2(reach, gap - 0.0032), v2(-reach, gap - 0.0032)], WINDOW_CORNER, 4), 0.0040);
    for k in 0..TIP_WINDOWS {
        let bent = |x: f32, y: f32, s: f32| {
            let a = (k as f32 * w + x) / rb;
            at.transform_point3(p(s * a.cos(), s * a.sin(), band + y))
        };
        // Below and above the window, then the web between two windows.
        let n = 20;
        for (edge, up) in [(0.0, 1.0), (gap, -1.0)] {
            grid(m, SLEEVE, n + 1, 2, false, |i, j| {
                let x = -reach * (std::f32::consts::PI * i as f32 / n as f32).cos();
                let d = (x.abs() - (reach - WINDOW_CORNER)).max(0.0);
                let y = 0.0032 + WINDOW_CORNER - (WINDOW_CORNER * WINDOW_CORNER - d * d).max(0.0).sqrt();
                let y = edge + up * if j == 0 { 0.0 } else { y };
                (bent(x * up, y, rb), v2(x, y))
            });
        }
        let web = w - 2.0 * reach;
        grid(m, SLEEVE, 6, 2, false, |i, j| {
            let (x, y) = (reach + web * i as f32 / 5.0, gap * j as f32);
            (bent(x, y, rb), v2(x, y))
        });
        // Thickness of the sleeve round the window.
        let ring = |s: f32| slot.iter().map(|q| bent(q.x, q.y, s)).collect::<Vec<_>>();
        tunnel(m, SLEEVE, &ring(rb), &ring(rb - 0.0016));
    }
    // The perforated liner: its outside shows in the windows, its inside in the bore.
    lathe(m, liner, at, &[v2(r - 0.0062, band - 0.004), v2(r - 0.0062, band + gap + 0.003)], TIP_SEGS);
    for row in 0..TIP_ROWS {
        let z = l - LINER_START - 0.0030 - row as f32 * 0.0054;
        let deep = (l - LINER_START - z) / (l - LINER_START - joint - 0.0070);
        let rr = LINER[0] + (LINER[1] - LINER[0]) * deep - 0.0002;
        for k in 0..TIP_HOLES {
            let a = (k as f32 + 0.5 * (row & 1) as f32) / TIP_HOLES as f32 * std::f32::consts::TAU;
            let hole: Vec<Vec3> = circle(Vec2::ZERO, 0.0019, 12).iter().rev().map(|q| {
                let b = a + q.x / rr;
                at.transform_point3(p(rr * b.cos(), rr * b.sin(), z + q.y))
            }).collect();
            polygon(m, &hole, HOLE, P::ExhaustStatic);
        }
    }
    let ro = r - 0.0060;
    for row in 0..3 {
        for k in 0..TIP_HOLES {
            let a = (k as f32 + 0.5 * (row & 1) as f32) / TIP_HOLES as f32 * std::f32::consts::TAU;
            let hole: Vec<Vec3> = circle(Vec2::ZERO, 0.0021, 10).iter().map(|q| {
                let b = a + q.x / ro;
                at.transform_point3(p(ro * b.cos(), ro * b.sin(), band + gap * 0.5 + (row as f32 - 1.0) * 0.0055 + q.y))
            }).collect();
            polygon(m, &hole, M::MatteBlackCavity, P::ExhaustStatic);
        }
    }
}

const INNER_CORNER: f32 = 0.030;
/// The two radiators differ on every SVJ photographed. Left: level slats, 14 over the height, that end inboard at a post
/// (`rear_mesh_exhaust_M-Bvors61aE_0602`, `rear_lights_t8H2iQAirOs_0130`). Right: upright ones in two groups, the outer
/// one finer and deeper: seen straight from behind they touch (`rear_straight_white`, `rear_straight_yellow`), at an angle the step opens a gap (`diffuser_12uHkk5SEw8_0032`, `rear_lights_p_is7qzLuFM_0433`). Inboard of both stands the gloss panel.
const SLAT_PITCH: f32 = 0.0125;
const SLAT_POST: f32 = 0.5600;
const UPRIGHT_PITCH: f32 = 0.0108;
/// The step between the groups, how much deeper the outer one lies, its pitch, and the post at its outer end.
const UPRIGHT_STEP: f32 = 0.6464;
const UPRIGHT_DEEPER: f32 = 0.0700;
const UPRIGHT_FINE: f32 = 0.0081;
const UPRIGHT_END: f32 = 0.8250;
/// Thickness and depth of a blade, how far its nose stands before the dark wall, and its rise towards the nose:
/// seen from behind only the nose catches light, the underside and the gap stay dark.
const SLAT_THICK: f32 = 0.0032;
const SLAT_DEEP: f32 = 0.0180;
const SLAT_NOSE: f32 = 0.0340;
const SLAT_TILT: f32 = 0.21;

/// One blade across the region with its nose at `at`: level, or upright with the same section and no tilt, `deeper` than the others.
fn slat(m: &mut MeshBuffer, core: &Patch, region: &[Vec2], at: f32, upright: bool, deeper: f32) {
    let turn = |along: f32, across: f32| if upright { v2(across, along) } else { v2(along, across) };
    let ends = meet(&ccw(vec![turn(-2.0, at), turn(2.0, at), turn(2.0, at + 0.0005), turn(-2.0, at + 0.0005)]), region);
    let along = |q: &Vec2| if upright { q.y } else { q.x };
    let (lo, hi) = ends.iter().map(along).fold((f32::MAX, f32::MIN), |(l, u), t| (l.min(t), u.max(t)));
    if hi - lo < 0.010 {
        return;
    }
    // Section as (across, distance from the wall): round nose, square back.
    let h = SLAT_THICK * 0.5;
    let nose = (0..=6).map(|i| std::f32::consts::PI * i as f32 / 6.0).map(|a| v2(-h * a.cos(), h * 0.7 * a.sin()));
    let tilt = Vec2::from_angle(if upright { 0.0 } else { -SLAT_TILT });
    let section: Vec<Vec2> = nose.chain([v2(h, -SLAT_DEEP), v2(-h, -SLAT_DEEP)]).map(|q| tilt.rotate(q)).collect();
    let n = ((hi - lo) / 0.02).ceil() as usize;
    let ring = |i: usize| {
        let t = lo + (hi - lo) * i as f32 / n as f32;
        section.iter().map(|q| core.map(turn(t, at + q.x).extend(SLAT_NOSE - deeper + q.y))).collect()
    };
    skin(m, SHELL, (0..=n).map(ring).collect(), (true, true));
}

/// The gloss black panel inboard of the slats, on both sides of every car photographed: from the inboard corner of the
/// opening it leads back to the slats, bulges, rolls over at its free edges and ends in a point below. Its outer edge (x)
/// on the left and on the right, triangulated from three cars each; how far the point lies inboard of the edge's top.
const PANEL_EDGE: [f32; 2] = [0.5080, 0.5440];
const PANEL_POINT: f32 = 0.0190;
/// Inboard corner, and height of the outer edge's top.
const PANEL_TIP: Vec3 = p(0.3800, 0.6900, -2.1220);
const PANEL_TOP: f32 = 0.6750;
/// It faces backwards for half its length and mirrors what stands behind the car, then it curls away towards the slats:
/// how deep, and with which power. All of it leans back, so that it looks a little upwards.
const PANEL_CURL: (f32, f32) = (0.0800, 2.2);
const PANEL_LEAN: f32 = 0.36;
/// Lower edge of the opening as (height at `PANEL_TIP`, fall per metre outwards), and the dark gap the panel leaves above it.
const PANEL_FLOOR: (f32, f32) = (0.6812, 0.7130);
const PANEL_GAP: f32 = 0.0070;
/// How far the middle stands out, and the radius of the rolled edges.
const PANEL_CROWN: f32 = 0.0060;
const PANEL_ROLL: f32 = 0.0130;

fn panel(m: &mut MeshBuffer, outer: f32) {
    let (nu, nv) = (40, 24);
    let face = |u: f32, v: f32| {
        let x = PANEL_TIP.x + (outer - PANEL_POINT * v * v - PANEL_TIP.x) * u;
        let floor = PANEL_FLOOR.0 - PANEL_FLOOR.1 * (x - PANEL_TIP.x) + PANEL_GAP * (u * 4.0).min(1.0);
        let top = PANEL_TIP.y + (PANEL_TOP - PANEL_TIP.y) * (u * 2.0).min(1.0);
        // It starts as a point, a little deeper than the edge of the opening.
        let tall = (top - floor).max(0.002) * (u * 6.0).min(1.0);
        let y = top - tall * v;
        let z = PANEL_TIP.z + PANEL_CURL.0 * u.powf(PANEL_CURL.1) - PANEL_LEAN * (top - y) + 0.0100 * (1.0 - u * 6.0).max(0.0).powi(2);
        // Distance from the free edges, outer and lower.
        let d = v2((outer - PANEL_TIP.x) * (1.0 - u), tall * (1.0 - v));
        let short = (Vec2::splat(PANEL_ROLL) - d).max(Vec2::ZERO).length().min(PANEL_ROLL);
        let roll = PANEL_ROLL - (PANEL_ROLL * PANEL_ROLL - short * short).max(0.0).sqrt();
        let crown = PANEL_CROWN * (std::f32::consts::PI * v).sin() * (std::f32::consts::PI * u.powf(1.3)).sin();
        p(x, y, z - crown + roll * (u * 4.0).min(1.0))
    };
    // One more row and column behind the free edges closes the panel towards the wall.
    grid(m, SHELL.with(M::GlossBlack), nu + 2, nv + 2, false, |i, j| {
        // Stations close up towards the rolled edges.
        let ease = |k: usize, n: usize| 1.0 - (1.0 - k.min(n) as f32 / n as f32).powf(1.6);
        let q = face(ease(i, nu), ease(j, nv));
        let deep = if i > nu || j > nv { 0.0300 } else { 0.0 };
        (q + Vec3::Z * deep, v2(q.x, q.y))
    });
}

/// Air outlet under the lamp: duct, level slats before a dark wall, vented blade at the outboard end.
fn radiator(m: &mut MeshBuffer, cage: &Anchors, flanges: &Flanges, upright: bool) {
    let ring = cage.all(["bp", "by", "tl2", "bmA", "O3", "Od", "Oc", "O2", "Ob", "Om", "Oa"]);
    let centre = ring.iter().copied().sum::<Vec3>() / ring.len() as f32;
    let grow = |q: Vec3, k: f32| q + (q - centre).with_z(0.0).normalize() * k;
    let sharp = cage.at("Oa");
    let mut ring = flanges.ring(&ring, 0.012);
    // At its inner corner the shell has no deep flange: the duct passes behind the panels there.
    ring.retain(|q| q.truncate().distance(sharp.truncate()) > INNER_CORNER);
    let gap = |i: usize| ring[i].distance(ring[(i + 1) % ring.len()]);
    let next = (0..ring.len()).max_by(|&i, &j| gap(i).total_cmp(&gap(j))).unwrap();
    let behind = [sharp + p(0.002, -0.009, 0.010), sharp + p(-0.020, 0.004, 0.010), sharp + p(-0.014, 0.020, 0.010), sharp.lerp(cage.at("bp"), 0.5) + p(0.0, 0.026, 0.010)];
    ring.splice(next + 1..next + 1, behind);
    let front = ring.clone();
    // The wheel stands close behind the outboard end, so the duct gets shallower there.
    let back: Vec<Vec3> = ring.iter().map(|q| grow(*q, -0.012) + Vec3::Z * (0.105 - 0.09 * (q.x - 0.55).max(0.0))).collect();
    tunnel(m, SHELL.with(M::GlossBlack), &front, &back);

    let view = from_behind();
    let inv = view.inverse();
    let local: Vec<Vec3> = back.iter().map(|q| inv.transform_point3(*q)).collect();
    let mut fit = local.clone();
    fit.push(local.iter().copied().sum::<Vec3>() / local.len() as f32);
    let core = Patch::through(view, &fit);
    let outline = ccw(local.iter().map(|q| q.truncate()).collect());
    let dark = SHELL.with(M::MatteBlackCavity);
    let floor = offset(&outline, 0.012);
    if upright {
        // The duct goes on behind the step; the floor's thick edge there is the step's wall.
        let deep: Vec<Vec3> = back.iter().map(|q| *q + Vec3::Z * UPRIGHT_DEEPER).collect();
        // Gloss like the duct before it: matt black took a pale strip of lamp light along the bottom in real time.
        tunnel(m, SHELL.with(M::GlossBlack), &back, &deep);
        let edge = [v2(-UPRIGHT_STEP, -2.0), v2(-UPRIGHT_STEP, 2.0)];
        relief(m, dark, &core, &half(&floor, edge[1], edge[0]), &[], (-UPRIGHT_DEEPER - 0.0060, 0.0), 0.0);
        relief(m, dark, &core, &half(&floor, edge[0], edge[1]), &[], (-UPRIGHT_DEEPER - 0.0060, -UPRIGHT_DEEPER), 0.0);
    } else {
        relief(m, dark, &core, &floor, &[], (-0.0060, 0.0), 0.0);
    }
    let (lo, hi) = outline.iter().fold((Vec2::MAX, Vec2::MIN), |(l, u), q| (l.min(*q), u.max(*q)));
    // The duct widens towards its mouth: the slats end inside its walls.
    let whole = offset(&hull(&outline.iter().map(|q| (*q, 0.0001)).collect::<Vec<_>>(), 4), 0.0040);
    let region = half(&whole, v2(-SLAT_POST, -2.0), v2(-SLAT_POST, 2.0));
    let stand = |m: &mut MeshBuffer, x: f32, deeper: f32| {
        let bar = meet(&[v2(-x - 0.0010, -2.0), v2(-x + 0.0050, -2.0), v2(-x + 0.0050, 2.0), v2(-x - 0.0010, 2.0)], &whole);
        relief(m, SHELL.with(M::GlossBlack), &core, &bar, &[], (-deeper, SLAT_NOSE + 0.0030 - deeper), 0.0012);
    };
    stand(m, SLAT_POST, 0.0);
    panel(m, PANEL_EDGE[usize::from(upright)]);
    if upright {
        stand(m, UPRIGHT_STEP, 0.0);
        stand(m, UPRIGHT_END, UPRIGHT_DEEPER);
        for i in 1..((UPRIGHT_STEP - SLAT_POST) / UPRIGHT_PITCH).round() as usize {
            slat(m, &core, &region, -(SLAT_POST + UPRIGHT_PITCH * i as f32), true, 0.0);
        }
        for i in 1..((UPRIGHT_END - UPRIGHT_STEP) / UPRIGHT_FINE) as usize {
            slat(m, &core, &region, -(UPRIGHT_STEP + 0.0020 + UPRIGHT_FINE * i as f32), true, UPRIGHT_DEEPER);
        }
    } else {
        let mut y = lo.y + SLAT_PITCH * 0.6;
        while y < hi.y {
            slat(m, &core, &region, y, false, 0.0);
            y += SLAT_PITCH;
        }
    }

    // Vented blade: follows the outboard edge of the opening.
    let [tl2, bma, o3] = cage.all(["tl2", "bmA", "O3"]);
    let at = |q: Vec3, dx: f32, dy: f32| (q.x + dx, q.y + dy);
    let blade = seen(&[at(tl2, -0.045, -0.006), at(tl2, -0.006, -0.006), at(bma, -0.010, 0.012), at(o3, 0.006, 0.014)]);
    let vents = Hexes { rise: 0.0125, wall: 0.0028, stretch: 0.0008, round: 0.0012, origin: v2(-0.87, 0.6) }.fill(&offset(&blade, -0.0055));
    relief(m, SHELL, &core, &blade, &vents, (0.0480, 0.0540), 0.0010);
}
