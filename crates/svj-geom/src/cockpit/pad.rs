//! Padded top of the dash: a suede field up to the windscreen, a rolled edge sewn to it all the way round the end
//! corners, and the dark strip the edge hangs over.
//!
//! Everything about its place and profile is in the constants below; the dash hangs its other parts on [`edge`],
//! [`crown`] and [`foot`].
use super::glyph::glyph;
use super::kit::*;
use super::stitch::{seam, Kind};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec3};
use svj_core::MaterialId as M;

/// Outermost point of the pad across the car.
pub const END: f32 = 0.755;
/// Rear edge of the pad: Z in the middle of the car, how far it runs forward per metre towards the door, and the
/// radius that rounds it in the middle. Solved from photographs: the seam lies at Z 0.787 at x 0.173, 0.873 at x 0.584.
const EDGE: [f32; 3] = [0.742, 0.212, 0.050];
/// Over the middle vents it lies further forward: how far, and up to which station.
const BACK: [f32; 2] = [0.0165, 0.240];
/// On the driver's side it turns forward beside them and is back before the end vent, both under the instrument hood:
/// how far, and the stations where it sets in, is complete, begins to return and is back.
const HOOD: [f32; 5] = [0.0150, 0.095, 0.170, 0.250, 0.500];
/// Height of the pad behind its seam in the middle, and how much higher it is at its ends.
const CROWN: [f32; 2] = [0.7655, 0.0175];
/// The pad climbs from its edge to a crest before the windscreen: how far behind the edge that starts, height and Z of
/// the crest, and how much lower it is at the ends. From there it falls to the defroster slots.
const CREST: [f32; 4] = [0.032, 0.836, 1.085, 0.024];
const FRONT: f32 = 0.7755;
/// Radius of the end corner in plan, and where its side ends under the pillar (x, z).
const CORNER: f32 = 0.050;
const SIDE: [f32; 2] = [0.745, 1.255];
/// From the edge back to the seam.
const SEAM: f32 = 0.0175;
/// The foot of the pillar covers the seam from here on.
const HIDDEN: f32 = 0.922;
/// From the top down to the underside.
pub const THICK: f32 = 0.0170;
/// Section of the edge from the field over the seam and the nose to where it tucks in: outwards from the edge, height.
/// A slim lip: the seam lies on a slope of 38 degrees, as the crosses in the photographs show.
const ROLL: [[f32; 2]; 17] = [
    [-0.0290, 0.0], [-0.0246, -0.0006], [-0.0212, -0.0020], [-0.0175, -0.0045], [-0.0140, -0.0073], [-0.0108, -0.0095], [-0.0078, -0.0114], [-0.0050, -0.0130], [-0.0026, -0.0143],
    [-0.0009, -0.0152], [0.0, -0.0160], [-0.0004, -0.0165], [-0.0018, -0.0169], [-0.0045, -THICK], [-0.0100, -THICK], [-0.0170, 0.0002 - THICK], [-0.0260, 0.0010 - THICK],
];
/// Place of the seam in it.
const SEWN: usize = 3;
/// How far the strip lies behind the edge, and how high it is.
pub const STRIP: f32 = 0.0140;
const STRIP_HIGH: f32 = 0.0112;
/// It ends beside the panel of the middle vents: driver's side, passenger's side.
const VENTS: [f32; 2] = [0.1272, 0.1370];
/// Airbag lid on the passenger's side: x and distance from the edge, rear corners first.
const LID: [[f32; 2]; 4] = [[-0.193, 0.0320], [-0.595, 0.0320], [-0.560, 0.1650], [-0.234, 0.2150]];
/// Middle of the word on it (x, z) and its length.
const WORD: [f32; 3] = [-0.2525, 0.8610, 0.0460];
/// Middle of the lamp "PASSENGER AIR BAG OFF".
const LAMP_X: f32 = -0.236;
/// Foot of the windscreen: half width, Z. The dash runs up to it.
const SCREEN_FOOT: [[f32; 2]; 5] = [[0.0, 1.492], [0.300, 1.462], [0.560, 1.386], [0.700, 1.310], [0.760, 1.270]];

/// Rear edge of the pad at a station.
pub fn edge(x: f32) -> f32 {
    let ease = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let hood = HOOD[0] * ease(HOOD[1], HOOD[2], x) * (1.0 - ease(HOOD[3], HOOD[4], x));
    EDGE[0] + EDGE[1] * (x.hypot(EDGE[2]) - EDGE[2]) + BACK[0] * (1.0 - ease(0.0, BACK[1], x.abs())) + hood
}

/// Way out of the pad at a station of its rear edge, level.
pub fn out(x: f32) -> Vec3 {
    const STEP: f32 = 0.002;
    v((edge(x + STEP) - edge(x - STEP)) / (2.0 * STEP), 0.0, -1.0).normalize()
}

/// Height of the pad: it rises a little towards the doors.
pub fn crown(x: f32) -> f32 {
    CROWN[0] + CROWN[1] * (x / END).powi(2)
}

/// Lower end of the strip: here the leather starts.
pub fn foot(x: f32) -> f32 {
    crown(x) - THICK - STRIP_HIGH
}

/// Height of the field.
fn top(x: f32, z: f32) -> f32 {
    let front = lookup(&SCREEN_FOOT, x.abs(), 1);
    let start = edge(x) + CREST[0];
    let high = CREST[1] - CREST[3] * (x / END).powi(4);
    let ease = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    if z < CREST[2] {
        let t = ((z - start) / (CREST[2] - start)).clamp(0.0, 1.0);
        // Almost straight up, and round at the crest.
        mix(crown(x), high, mix(ease(t), t * (1.5 - 0.5 * t * t), 0.6))
    } else {
        mix(high, FRONT, ease((z - CREST[2]) / (front - CREST[2])))
    }
}

/// Edge of the pad in plan, from the driver's pillar round to the passenger's: place on it (height 0) and the way out.
fn outline() -> Vec<(Vec3, Vec3)> {
    let mut half: Vec<(Vec3, Vec3)> = Vec::new();
    // The corner touches the rear edge and the side.
    let (corner, side) = (v(END, 0.0, edge(END)), v(SIDE[0], 0.0, SIDE[1]));
    let ahead = (side - corner).normalize();
    let (from, to) = (out(END - CORNER), v(ahead.z, 0.0, -ahead.x));
    let turn = from.angle_between(to);
    let start = END - CORNER * (turn * 0.5).tan();
    const REAR: usize = 34;
    half.extend((0..=REAR).map(|i| start * i as f32 / REAR as f32).map(|x| (v(x, 0.0, edge(x)), out(x))));
    let from = out(start);
    let centre = half[REAR].0 - from * CORNER;
    const BEND: usize = 14;
    half.extend((1..=BEND).map(|i| { let n = from.lerp(to, 0.0).normalize().slerp(to, i as f32 / BEND as f32); (centre + n * CORNER, n) }));
    let last = half[half.len() - 1].0;
    const ALONG: usize = 24;
    half.extend((1..=ALONG).map(|i| (last.lerp(side, i as f32 / ALONG as f32), to)));
    let mirrored = |p: Vec3| v(-p.x, p.y, p.z);
    // The corners are alike, the rear edge is not.
    let other = half.iter().enumerate().skip(1).map(|(i, &(p, n))| if i <= REAR { (v(-p.x, 0.0, edge(-p.x)), out(-p.x)) } else { (mirrored(p), mirrored(n)) });
    half.iter().rev().copied().chain(other).collect()
}

/// Place on or under the pad: `out` from its edge, `high` from its top there.
fn place((p, n): (Vec3, Vec3), out: f32, high: f32) -> Vec3 {
    let q = p + n * out;
    // The height is taken at the seam, so that the edge keeps its section round the corner.
    let s = p - n * SEAM;
    v(q.x, top(s.x, s.z) + high, q.z)
}

/// Builds the pad; `cut` opens it for the instrument hood.
pub fn build(m: &mut MeshBuffer, cut: impl Fn(&mut MeshBuffer)) {
    let line = outline();
    let pad = part(|m| {
        field(m, &line);
        let rows: Vec<Vec<Vec3>> = line.iter().map(|&at| ROLL.iter().map(|q| place(at, q[0], q[1])).collect()).collect();
        sheet(m, surf(M::AlcantaraBlack), &rows, 0.0025, v(0.0, 0.6, -0.8));
        cut(m);
    });
    let skin = Skin::new(&pad, -Vec3::Y);
    // The hood interrupts the seam. Field and edge meet right under it, so the place itself comes from the section.
    let open = |at| skin.on(place(at, -SEAM - 0.0060, 0.1)).is_none_or(|c| c.p.y < foot(c.p.x));
    let [behind, sewn, before] = [SEWN - 1, SEWN, SEWN + 1].map(|i| ROLL[i]);
    let rise = (behind[1] - before[1]) / (before[0] - behind[0]);
    let places: Vec<Option<Contact>> = line.iter().map(|&at| (at.0.z < HIDDEN && !open(at)).then(|| Contact { p: place(at, -SEAM, sewn[1]), n: (Vec3::Y + at.1 * rise).normalize() })).collect();
    for run in places.split(|c| c.is_none()) {
        seam(m, &skin, &run.iter().flatten().copied().collect::<Vec<_>>(), Kind::BroadCross, Some([M::AlcantaraBlack; 2]));
    }
    lid(m, &skin);
    m.append(&pad, Mat4::IDENTITY);
    strip(m, &line, cut);
    lamp(m);
}

/// Suede from the seam to the windscreen. Its columns start round the end corner and run forward.
fn field(m: &mut MeshBuffer, line: &[(Vec3, Vec3)]) {
    // Share of the way; the first steps follow the roll of the edge.
    const ALONG: [f32; 24] = [0.0, 0.005, 0.012, 0.03, 0.05, 0.08, 0.12, 0.16, 0.20, 0.25, 0.30, 0.35, 0.40, 0.45, 0.50, 0.55, 0.60, 0.65, 0.70, 0.76, 0.82, 0.88, 0.94, 1.0];
    let first = ROLL[0];
    let ends = line.iter().position(|q| q.0.z < SIDE[1] - 1e-4 && q.1.z < -0.02).unwrap_or(0);
    let rows: Vec<Vec<Vec3>> = line[ends..line.len() - ends]
        .iter()
        .map(|&at| {
            let p = place(at, first[0], first[1]);
            let to = v(p.x, 0.0, lookup(&SCREEN_FOOT, p.x.abs(), 1));
            ALONG.iter().map(|&t| { let q = p.lerp(to, t); if t == 0.0 { p } else { v(q.x, top(q.x, q.z), q.z) } }).collect()
        })
        .collect();
    sheet(m, surf(M::AlcantaraBlack), &rows, 0.0025, Vec3::Y);
}

/// Line pressed into suede: both sides swell a little towards it.
fn pressed(m: &mut MeshBuffer, skin: &Skin, line: &[Contact]) {
    const SECTION: [[f32; 2]; 11] = [[-0.0070, -0.00010], [-0.0036, 0.00040], [-0.0020, 0.00090], [-0.0013, 0.00095], [-0.0007, 0.00050], [0.0, 0.00003], [0.0007, 0.00050], [0.0013, 0.00095], [0.0020, 0.00090], [0.0036, 0.00040], [0.0070, -0.00010]];
    // The bottom of the line lies in the dark: matt black would be no darker there than the suede.
    let edges = [-0.0005f32, 0.0005].map(|d| beside(line, d));
    grid(m, surf(M::SwitchGloss), line.len(), 2, false, |i, j| {
        let c = skin.near(edges[j][i].p, edges[j][i].n).unwrap_or(edges[j][i]);
        (c.p + c.n * 0.00040, v2(0.0, 0.0))
    });
    let sides: Vec<Vec<Contact>> = SECTION.iter().map(|q| beside(line, q[0])).collect();
    let mut along = vec![0.0f32];
    along.extend(line.windows(2).scan(0.0, |s, w| { *s += w[0].p.distance(w[1].p); Some(*s) }));
    grid(m, surf(M::AlcantaraBlack), line.len(), SECTION.len(), false, |i, j| {
        let c = sides[j][i];
        let c = skin.near(c.p, c.n).unwrap_or(c);
        (c.p + c.n * SECTION[j][1], v2(along[i], SECTION[j][0]))
    });
}

/// The airbag lid is one piece with the suede: only a pressed line shows it.
fn lid(m: &mut MeshBuffer, skin: &Skin) {
    let corner = |q: [f32; 2]| v(q[0], 1.0, edge(q[0]) + q[1]);
    // The rear side follows the edge of the pad. The line starts in the middle of it, where it is smooth.
    let rear = |a: f32, b: f32| (0..8).map(move |i| mix(a, b, i as f32 / 8.0)).map(|x| corner([x, LID[0][1]]));
    let middle = (LID[0][0] + LID[1][0]) * 0.5;
    let mut p: Vec<Vec3> = rear(middle, LID[1][0]).collect();
    p.extend(LID[1..].iter().map(|q| corner(*q)));
    p.extend(rear(LID[0][0], middle));
    p.push(corner([middle, LID[0][1]]));
    pressed(m, skin, &skin.trace(&bend(&p, 0.016, 8), 0.005));
    let st = |h: f32| TextStyle { tracking: 0.12, max_seg: 0.006, ..TextStyle::block(h, 0.0005) };
    let st = st(0.0085 * WORD[2] / text_width("AIRBAG", &st(0.0085)));
    // Read by the passenger.
    letters(m, M::SatinGreyPlastic, skin, "AIRBAG", &st, v(WORD[0], 1.0, WORD[1]), -Vec3::X, Vec3::Z);
}

/// Dark strip under the edge, from the pad's underside down behind the leather.
fn strip(m: &mut MeshBuffer, line: &[(Vec3, Vec3)], cut: impl Fn(&mut MeshBuffer)) {
    let end = |x: f32| (v(x, 0.0, edge(x)), out(x));
    let driver = line.iter().copied().filter(|q| q.0.x > VENTS[0]).chain([end(VENTS[0])]);
    let passenger = [end(-VENTS[1])].into_iter().chain(line.iter().copied().filter(|q| q.0.x < -VENTS[1]));
    for side in [driver.collect::<Vec<_>>(), passenger.collect()] {
        let rows: Vec<Vec<Vec3>> = side.iter().map(|&at| [0.0030, -STRIP_HIGH * 0.5, -STRIP_HIGH - 0.0080].map(|h| place(at, -STRIP, h - THICK)).to_vec()).collect();
        m.append(&part(|m| { sheet(m, surf(M::SwitchGloss), &rows, 0.0020, -Vec3::Z); cut(m) }), Mat4::IDENTITY);
    }
}

/// "PASSENGER AIR BAG OFF" on its plate in the strip.
fn lamp(m: &mut MeshBuffer) {
    let x = LAMP_X;
    let f = frame(v(x, crown(x) - THICK - STRIP_HIGH * 0.52, edge(x)) - out(x) * STRIP, out(x), Vec3::Y);
    extrude(m, surf(M::SwitchGloss), shift(f, 0.0, 0.0, -0.0010), &rect(0.0740, 0.0082, 0.0016), &[], 0.0016, 0.0003);
    let st = TextStyle { width: 0.82, tracking: 0.06, ..TextStyle::block(0.0036, 0.0002) };
    let words = "PASSENGER AIR BAG";
    let l = text_width(words, &st);
    text(m, surf(M::SatinGreyPlastic), shift(f, -0.0350 + l * 0.5, 0.0, 0.0006), words, &st);
    let st = TextStyle { weight: 0.22, ..st };
    text(m, surf(M::IndicatorAmber), shift(f, -0.0350 + l + 0.0062, 0.0, 0.0006), "OFF", &st);
    glyph(m, shift(f, 0.0320, 0.0, 0.0005), "belt", 0.0052, M::IndicatorAmber);
}
