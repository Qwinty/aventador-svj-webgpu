//! What stands on the outside wall of an SVJ's P Zero Corsa: names, sizes, small print, the hatched flashes, mould lines
//! and the stubs of the vents.
//!
//! Places are degrees clockwise from the top. They were read off the unrolled photographs of the front tyre
//! (`08_wheel_brake/wheel_brake_p_is7qzLuFM_0444.jpg`) and the rear one (`.._0016.jpg`), turned so that `PZERO CORSA`
//! runs over the top. What stands where on the rear between 190 and 300 degrees is in the shade there and follows the front.
use super::super::Spec;
use super::{on_wall, tread, Section, BAND, RIBS};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::PI;
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use svj_core::MaterialId as M;

/// Longest edge of what lies on the wall, so that it follows its belly.
const STEP: f32 = 0.0060;
/// How far big letters, small print and hatched fields stand proud.
const BIG: f32 = 0.0007;
const SMALL: f32 = 0.0004;
const FIELD: f32 = 0.00032;
/// Width of the edge by which a hatched field rises.
const RAMP: f32 = 0.0003;
/// Left end of a flash: share of its width at a share of the height. A pointed tail with a round nose, a slope, and a round
/// hook under the thin line along the top, which starts at `FLASH_LINE`. The right end is the same turned by 180 degrees.
/// Read off the unrolled photographs, where front and rear differ in width only.
const FLASH_END: [[f32; 2]; 13] = [
    [0.0, 0.17], [0.03, 0.06], [0.10, 0.0], [0.19, 0.05], [0.33, 0.29], [0.445, 0.55], [0.55, 0.78], [0.645, 0.93], [0.74, 1.0], [0.80, 0.985], [0.845, 0.93], [0.865, 0.84], [0.87, 0.70],
];
const FLASH_LINE: f32 = 0.87;
/// Heights at which a flash has points, the same from above and from below. The wall is round across: with 6 mm between
/// them it came through the face.
const FLASH_ROWS: [f32; 13] = [0.0, 0.035, 0.10, 1.0 - FLASH_LINE, 0.20, 0.33, 0.50, 0.67, 0.80, FLASH_LINE, 0.90, 0.965, 1.0];
/// As many of them, from either edge, belong to a thin line.
const LINE_ROWS: usize = 4;
/// Longest edge along the wall. A chord of this length leaves it by 0.04 mm.
const FLASH_STEP: f32 = 0.0100;
/// The names lean like this.
const SLANT: f32 = 0.36;

/// The five letters of PZERO: outline and holes on a cap height of 1, upright; then the width. Thick stems, thin arms.
type Glyph = (&'static [[f32; 2]], &'static [[f32; 2]], f32);
const PZERO: [Glyph; 5] = [
    (
        &[[0.0, 0.0], [0.42, 0.0], [0.42, 0.38], [1.02, 0.38], [1.15, 0.49], [1.15, 0.90], [1.05, 1.0], [0.0, 1.0]],
        &[[0.42, 0.55], [0.42, 0.84], [0.80, 0.84], [0.80, 0.55]],
        1.15,
    ),
    (&[[0.0, 0.0], [1.36, 0.0], [1.36, 0.17], [0.68, 0.17], [1.36, 0.80], [1.36, 1.0], [0.06, 1.0], [0.06, 0.83], [0.70, 0.83], [0.0, 0.20]], &[], 1.36),
    (
        &[[0.0, 0.0], [1.40, 0.0], [1.40, 0.17], [0.42, 0.17], [0.42, 0.42], [1.30, 0.42], [1.30, 0.58], [0.42, 0.58], [0.42, 0.83], [1.42, 0.83], [1.42, 1.0], [0.0, 1.0]],
        &[],
        1.42,
    ),
    (
        &[[0.0, 0.0], [0.42, 0.0], [0.42, 0.36], [0.60, 0.36], [0.88, 0.0], [1.36, 0.0], [1.05, 0.39], [1.22, 0.50], [1.22, 0.90], [1.12, 1.0], [0.0, 1.0]],
        &[[0.42, 0.53], [0.42, 0.84], [0.84, 0.84], [0.84, 0.53]],
        1.36,
    ),
    (
        &[[0.12, 0.0], [1.40, 0.0], [1.52, 0.11], [1.52, 0.89], [1.40, 1.0], [0.12, 1.0], [0.0, 0.89], [0.0, 0.11]],
        &[[0.42, 0.17], [0.42, 0.83], [1.10, 0.83], [1.10, 0.17]],
        1.52,
    ),
];
const PZERO_GAP: f32 = 0.15;

/// The P of the maker's name, whose head runs over all the other letters: height 1, `LOGO` wide.
const LOGO: f32 = 5.0;
const LOGO_P: &[[f32; 2]] = &[
    [0.0, 0.0], [0.30, 0.0], [0.30, 0.22], [0.70, 0.22], [0.84, 0.33], [0.84, 0.70], [0.76, 0.79], [4.90, 0.79], [5.0, 0.85], [5.0, 0.94], [4.90, 1.0], [0.0, 1.0],
];
const LOGO_HOLE: &[[f32; 2]] = &[[0.30, 0.38], [0.30, 0.79], [0.54, 0.79], [0.54, 0.38]];

/// Where things stand: from and to, in degrees.
struct Layout {
    pzero: [f32; 2],
    corsa: [f32; 2],
    /// Flashes: the thin line along the top starts, the field starts (below) and ends (above), the line below ends.
    flash: [[f32; 4]; 2],
    /// Width of a flash's left and right end in degrees, and where on the wall it lies, from the ring (0) to the ribs (1).
    ends: [f32; 2],
    high: [f32; 2],
    /// The circled L, for Lamborghini, and the 1 behind it.
    mark: f32,
    /// Where its middle is on the wall, from the ring (0) to the ribs (1): clear of the thin line above it or below it.
    mark_at: f32,
    radial: [f32; 2],
    /// `EXTRA LOAD` and `OUTSIDE`; on the rear `OUTSIDE` stands over the size.
    extra: [f32; 2],
    outside: [f32; 2],
    size: [f32; 2],
    load: [f32; 2],
    /// Line over the DOT code, and the code, which ends before the bulge over the footprint.
    line: [f32; 2],
    dot: [f32; 2],
    print: [[f32; 2]; 2],
    pirelli: [f32; 2],
    approvals: [f32; 2],
    grades: [f32; 2],
}
const FRONT: Layout = Layout {
    pzero: [-25.3, -2.0],
    corsa: [5.0, 21.0],
    flash: [[2.2, 37.2, 50.6, 87.5], [245.0, 281.2, 294.5, 330.0]],
    ends: [2.05, 1.45],
    high: [0.25, 0.92],
    mark: 26.8,
    mark_at: 0.46,
    radial: [52.5, 64.0],
    extra: [67.0, 76.0],
    outside: [77.4, 87.8],
    size: [92.0, 124.0],
    load: [126.8, 134.4],
    line: [138.8, 189.0],
    dot: [140.0, 165.5],
    print: [[195.5, 209.0], [211.0, 222.0]],
    pirelli: [231.8, 242.4],
    approvals: [248.0, 275.6],
    grades: [296.0, 329.0],
};
const REAR: Layout = Layout {
    pzero: [-25.0, 6.5],
    corsa: [15.0, 31.0],
    flash: [[12.0, 41.0, 57.0, 91.0], [148.0, 173.0, 187.0, 228.0]],
    ends: [4.3, 3.0],
    high: [0.12, 0.96],
    mark: 60.0,
    mark_at: 0.60,
    radial: [70.0, 80.0],
    extra: [82.0, 90.0],
    outside: [108.0, 123.0],
    size: [96.7, 131.5],
    load: [133.8, 143.7],
    line: [262.0, 262.5],
    dot: [145.5, 165.5],
    print: [[262.0, 276.0], [280.0, 290.0]],
    pirelli: [236.0, 249.0],
    approvals: [292.0, 318.0],
    grades: [197.0, 227.0],
};

struct Wall<'a> {
    m: &'a mut MeshBuffer,
    rubber: Surf,
    /// Radius and axial place from the bead over the shoulder.
    profile: &'a [Vec2],
}

const DEG: f32 = PI / 180.0;

impl Wall<'_> {
    /// Text that fills the way between two angles at radius `r`. Returns nothing narrower than its letters allow.
    fn text(&mut self, text: &str, span: [f32; 2], r: f32, style: &TextStyle, surf: Surf) {
        let want = (span[1] - span[0]) * DEG * r - style.slant * style.height;
        let mut st = TextStyle { max_seg: STEP, ..*style };
        // The gaps do not stretch with the letters: two steps settle it.
        for _ in 0..3 {
            st.width *= (want / text_width(text, &st)).clamp(0.5, 2.0);
        }
        text_mapped(self.m, surf, text, &st, on_wall(self.profile, (span[0] + span[1]) * 0.5 * DEG, r));
    }

    fn small(&mut self, text: &str, span: [f32; 2], r: f32, height: f32) {
        self.text(text, span, r, &TextStyle { weight: 0.15, tracking: 0.12, ..TextStyle::block(height, SMALL) }, self.rubber);
    }

    /// Solid with a rounded edge standing on the wall. Points are metres along the wall and outwards from the middle.
    fn emboss(&mut self, outline: &[Vec2], hole: &[Vec2], height: f32, surf: Surf, map: &impl Fn(Vec3) -> Vec3) {
        let fine = |p: &[Vec2], turn: bool| {
            let mut p = p.to_vec();
            if (area(&p) > 0.0) != turn {
                p.reverse();
            }
            (0..p.len())
                .flat_map(|i| {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    let n = (a.distance(b) / STEP).ceil().max(1.0) as usize;
                    (0..n).map(move |k| a.lerp(b, k as f32 / n as f32))
                })
                .collect::<Vec<Vec2>>()
        };
        let mut loops = vec![fine(outline, true)];
        if !hole.is_empty() {
            loops.push(fine(hole, false));
        }
        let bevel = height * 0.4;
        for l in &loops {
            let (n, inset) = (l.len(), offset(l, -bevel));
            let rows = [(l, 0.0), (l, height - bevel), (&inset, height)];
            grid(self.m, surf, n, rows.len(), true, |i, j| {
                let p = rows[j].0[i % n];
                (map(p.extend(rows[j].1)), p)
            });
        }
        let inner: Vec<Vec<Vec2>> = loops.iter().map(|l| offset(l, -bevel)).collect();
        let (pts, tris) = triangulate(&inner[0], &inner[1..]);
        let (pts, tris) = refine(pts, tris, STEP * 1.6);
        let base = self.m.vertices.len() as u32;
        for p in &pts {
            let at = |x: f32, y: f32| map(Vec3::new(p.x + x, p.y + y, height));
            let (x, y) = (at(3e-4, 0.0) - at(-3e-4, 0.0), at(0.0, 3e-4) - at(0.0, -3e-4));
            self.m.vertex(at(0.0, 0.0), x.cross(y).normalize(), x.normalize(), *p, surf.mat, surf.part);
        }
        for t in tris {
            self.m.tri(base + t[0], base + t[1], base + t[2]);
        }
    }

    /// Hatched field between two radii. `low` and `high`: from and to in degrees at either radius.
    fn field(&mut self, low: [f32; 2], high: [f32; 2], r: [f32; 2], surf: Surf) {
        let n = ((low[1] - low[0]).max(high[1] - high[0]) * DEG * r[1] / STEP).ceil().max(2.0) as usize;
        let k = ((r[1] - r[0]) / STEP).ceil() as usize;
        // Both ways a first and a last step rise from the wall.
        let step = |i: usize, n: usize, len: f32| match i {
            0 => (0.0, 0.0),
            i if i == n + 2 => (1.0, 0.0),
            i => ((RAMP + (len - 2.0 * RAMP) * (i - 1) as f32 / n as f32) / len, 1.0),
        };
        let mid = (low[0] + high[1]) * 0.5;
        let map = on_wall(self.profile, 0.0, 1.0);
        grid(self.m, surf, n + 3, k + 3, false, |i, j| {
            let (v, zv) = step(j, k, r[1] - r[0]);
            let (a, b) = (low[0] + (high[0] - low[0]) * v, low[1] + (high[1] - low[1]) * v);
            let (u, zu) = step(i, n, (b - a) * DEG * r[1]);
            let (deg, rad) = (a + (b - a) * u, r[0] + (r[1] - r[0]) * v);
            (map(Vec3::new(deg * DEG, rad - 1.0, zu * zv * FIELD)), v2((deg - mid) * DEG * r[1], rad))
        });
    }

    /// Flash: a hatched field with swept ends, and the thin lines that run on along its top to the left and along its
    /// bottom to the right, all with one edge round them. `r`: bottom and top; the rest as in [`Layout`].
    fn flash(&mut self, [from, a, b, to]: [f32; 4], ends: [f32; 2], r: [f32; 2], surf: Surf) {
        let (mid, middle) = ((a + b) * 0.5, (r[0] + r[1]) * 0.5);
        let map = on_wall(self.profile, mid * DEG, middle);
        let end = |v: f32| {
            let i = FLASH_END.partition_point(|p| p[0] < v).clamp(1, FLASH_END.len() - 1);
            let ([v0, x0], [v1, x1]) = (FLASH_END[i - 1], FLASH_END[i]);
            x0 + (x1 - x0) * ((v - v0) / (v1 - v0)).clamp(0.0, 1.0)
        };
        let (left, right) = (|v: f32| a + ends[0] * end(v), |v: f32| b - ends[1] * end(1.0 - v));
        // Rows of field, upper and lower line: from and to in degrees at a height. The far ends of the lines lean a little.
        let thin = 1.0 - FLASH_LINE;
        let field = FLASH_ROWS.map(|v| (v, left(v), right(v)));
        let upper: Vec<_> = FLASH_ROWS[FLASH_ROWS.len() - LINE_ROWS..].iter().map(|&v| (v, from + 0.3 * (1.0 - v) / thin, left(1.0))).collect();
        let lower: Vec<_> = FLASH_ROWS[..LINE_ROWS].iter().map(|&v| (v, right(0.0), to - 0.3 * v / thin)).collect();
        let points = |rows: &[(f32, f32, f32)]| -> Vec<Vec<Vec2>> {
            let n = ((rows[0].2 - rows[0].1) * DEG * middle / FLASH_STEP).ceil() as usize;
            let at = |(v, a, b): (f32, f32, f32), i: usize| v2((a + (b - a) * i as f32 / n as f32 - mid) * DEG * middle, (r[1] - r[0]) * (v - 0.5));
            rows.iter().map(|&row| (0..=n).map(|i| at(row, i)).collect()).collect()
        };
        let [field, upper, lower] = [points(&field), points(&upper), points(&lower)];
        for p in [&field, &upper, &lower] {
            grid(self.m, surf, p[0].len(), p.len(), false, |i, j| (map(p[j][i].extend(FIELD)), p[j][i]));
        }
        // Once round, counter-clockwise from the tail.
        let (last, k) = (field.len() - 1, lower.len() - 1);
        let mut edge = field[0].clone();
        edge.extend(&lower[0][1..]);
        edge.extend(lower[1..k].iter().map(|row| row[row.len() - 1]));
        edge.extend(lower[k].iter().rev());
        edge.extend(field[k + 1..last].iter().map(|row| row[row.len() - 1]));
        edge.extend(field[last].iter().rev());
        edge.extend(upper[k].iter().rev().skip(1));
        edge.extend(upper[1..k].iter().rev().map(|row| row[0]));
        edge.extend(&upper[0]);
        edge.extend(field[1..last - k].iter().rev().map(|row| row[0]));
        let foot = offset(&edge, RAMP);
        grid(self.m, surf, edge.len(), 2, true, |i, j| {
            let p = [&foot, &edge][j][i % edge.len()];
            (map(p.extend(j as f32 * FIELD)), p)
        });
    }

    /// Stub of a vent of the mould.
    fn stub(&mut self, angle: f32, r: f32, size: f32) {
        let map = on_wall(self.profile, angle, r);
        let (p, q) = (map(Vec3::ZERO), map(Vec3::Z * 1e-3));
        lathe(self.m, self.rubber, axis(p, (q - p).normalize()), &[v2(size, 0.0), v2(size * 0.72, size * 0.55), v2(0.0, size * 0.75)], 7);
    }

    /// Fine raised line across the ring beside the rim, where two parts of the mould meet.
    fn seam(&mut self, angle: f32, r: [f32; 2], surf: Surf) {
        let map = on_wall(self.profile, angle, r[0]);
        let n = 5;
        grid(self.m, surf, 3, n, false, |i, j| {
            let x = (i as f32 - 1.0) * 0.00035;
            let y = (r[1] - r[0]) * j as f32 / (n - 1) as f32;
            (map(Vec3::new(x, y, if i == 1 { 0.0004 } else { 0.0 })), v2(x, y))
        });
    }
}

/// Splits every edge longer than `max` in the middle until none is left. Neighbours split the same edge alike.
fn refine(mut pts: Vec<Vec2>, mut tris: Vec<[u32; 3]>, max: f32) -> (Vec<Vec2>, Vec<[u32; 3]>) {
    loop {
        let mut middle: HashMap<(u32, u32), u32> = HashMap::new();
        let mut out = Vec::with_capacity(tris.len() * 2);
        for t in &tris {
            let mut cut = |a: u32, b: u32| {
                let (p, q) = (pts[a as usize], pts[b as usize]);
                (p.distance(q) > max).then(|| {
                    *middle.entry((a.min(b), a.max(b))).or_insert_with(|| {
                        pts.push((p + q) * 0.5);
                        pts.len() as u32 - 1
                    })
                })
            };
            let [a, b, c] = *t;
            match (cut(a, b), cut(b, c), cut(c, a)) {
                (None, None, None) => out.push(*t),
                (Some(x), None, None) => out.extend([[a, x, c], [x, b, c]]),
                (None, Some(x), None) => out.extend([[b, x, a], [x, c, a]]),
                (None, None, Some(x)) => out.extend([[c, x, b], [x, a, b]]),
                (Some(x), Some(y), None) => out.extend([[x, b, y], [a, x, y], [a, y, c]]),
                (None, Some(x), Some(y)) => out.extend([[x, c, y], [b, x, y], [b, y, a]]),
                (Some(y), None, Some(x)) => out.extend([[x, a, y], [c, x, y], [c, y, b]]),
                (Some(x), Some(y), Some(z)) => out.extend([[a, x, z], [x, b, y], [z, y, c], [x, y, z]]),
            }
        }
        tris = out;
        if middle.is_empty() {
            return (pts, tris);
        }
    }
}

/// The outside wall. `profile` runs from the bead over the shoulder.
pub fn outside(m: &mut MeshBuffer, s: &Spec, sec: &Section, profile: &[Vec2], rubber: Surf) {
    let l = if s.tyre_half < 0.15 { &FRONT } else { &REAR };
    let (rf, h) = (s.flange_r(), s.tyre_r - s.flange_r());
    let (r0, r1) = (rf + BAND * h + 0.0015, rf + RIBS[0] * h - 0.0010);
    let (zone, mid) = (r1 - r0, (r0 + r1) * 0.5);
    let at = |share: f32| r0 + zone * share;
    let hatched = rubber.with(M::TireLettering);
    let mut w = Wall { m, rubber, profile };

    // Names.
    let cap = zone * 0.74;
    let natural = PZERO.iter().map(|g| g.2).sum::<f32>() + 4.0 * PZERO_GAP;
    let stretch = ((l.pzero[1] - l.pzero[0]) * DEG * mid / cap - SLANT) / natural;
    let mut x = -(natural * stretch + SLANT) * 0.5;
    for (outline, hole, width) in PZERO {
        let place = |p: &[f32; 2]| v2(x + p[0] * stretch + p[1] * SLANT, p[1] - 0.5) * cap;
        let map = on_wall(profile, (l.pzero[0] + l.pzero[1]) * 0.5 * DEG, mid);
        w.emboss(&outline.iter().map(place).collect::<Vec<_>>(), &hole.iter().map(place).collect::<Vec<_>>(), BIG, hatched, &map);
        x += (width + PZERO_GAP) * stretch;
    }
    w.small("TM", [l.pzero[1] + 0.9, l.pzero[1] + 2.4], at(0.76), 0.0028);
    let bold = TextStyle { weight: 0.27, width: 1.5, slant: SLANT, tracking: 0.04, ..TextStyle::block(zone * 0.54, BIG) };
    w.text("CORSA", l.corsa, at(0.42), &bold, hatched);

    // Maker's name: clear letters on a hatched plate.
    let (a, b) = (l.pirelli[0], l.pirelli[1]);
    let unit = (b - a) * DEG * mid / LOGO;
    let map = on_wall(profile, (a + b) * 0.5 * DEG, mid);
    let place = |p: &[f32; 2]| v2(p[0] - LOGO * 0.5, p[1] - 0.5) * unit;
    w.emboss(&LOGO_P.iter().map(place).collect::<Vec<_>>(), &LOGO_HOLE.iter().map(place).collect::<Vec<_>>(), BIG, rubber, &map);
    let deg = |x: f32| a + (b - a) * x / LOGO;
    let letters = TextStyle { weight: 0.30, ..TextStyle::block(unit * 0.66, BIG) };
    w.text("IRELLI", [deg(1.0), deg(4.95)], mid - unit * 0.17, &letters, rubber);
    let edge = [deg(-0.25), deg(LOGO + 0.25)];
    w.field(edge, edge, [mid - unit * 0.62, mid + unit * 0.62], hatched);

    for places in l.flash {
        w.flash(places, l.ends, l.high.map(at), hatched);
    }
    w.field(l.line, l.line, [r1 - 0.0008, r1], rubber);

    // Size.
    let rear = s.tyre_half > 0.15;
    let figures = TextStyle { weight: 0.25, width: 1.3, slant: 0.26, tracking: 0.05, ..TextStyle::block(zone * if rear { 0.56 } else { 0.66 }, BIG) };
    let (size, load) = s.marking.rsplit_once(' ').unwrap();
    let line = if rear { at(0.33) } else { mid };
    w.text(size, l.size, line, &figures, hatched);
    let half = TextStyle { height: zone * 0.36, ..figures };
    w.text(load, l.load, line - zone * 0.05, &half, hatched);
    let half = TextStyle { height: zone * if rear { 0.27 } else { 0.34 }, ..half };
    w.text("OUTSIDE", l.outside, if rear { at(0.83) } else { at(0.62) }, &half, hatched);

    // Small print.
    w.small("RADIAL TUBELESS", l.radial, at(0.60), 0.0033);
    w.small("EXTRA LOAD", l.extra, at(0.60), 0.0033);
    let part = |span: [f32; 2], a: f32, b: f32| [span[0] + (span[1] - span[0]) * a, span[0] + (span[1] - span[0]) * b];
    w.small("DOT XB F8 UG00", part(l.dot, 0.0, 0.56), at(0.40), 0.0052);
    w.small("4720", part(l.dot, 0.62, 0.76), at(0.40), 0.0048);
    w.small("PZC4", part(l.dot, 0.84, 1.0), at(0.40), 0.0050);
    for (k, line) in ["INFLATED TO MAX 50 PSI", "MAX LOAD 1389 LBS", "MAX PRESS 350 KPA"].into_iter().enumerate() {
        w.small(line, part(l.print[0], 0.04 * k as f32, 1.0 - 0.06 * k as f32), at(0.80 - 0.27 * k as f32), 0.0020);
    }
    for (k, line) in ["TREAD 1 RAYON 2 STEEL", "PLIES 1 POLYAMIDE", "SIDEWALL 2 RAYON"].into_iter().enumerate() {
        w.small(line, part(l.print[1], 0.0, 1.0 - 0.1 * k as f32), at(0.80 - 0.27 * k as f32), 0.0020);
    }
    w.small("A011623", part(l.approvals, 0.10, 0.28), at(0.52), 0.0033);
    w.small("003644", part(l.approvals, 0.39, 0.50), at(0.66), 0.0026);
    w.small("2012", part(l.approvals, 0.41, 0.49), at(0.36), 0.0026);
    w.small("024755 S2WR2", part(l.approvals, 0.66, 1.0), at(0.72), 0.0032);
    w.small("0282895", part(l.approvals, 0.66, 0.86), at(0.28), 0.0032);
    w.small("TREADWEAR 80", part(l.grades, 0.0, 0.32), at(0.60), 0.0032);
    w.small("TRACTION AA", part(l.grades, 0.39, 0.63), at(0.60), 0.0032);
    w.small("TEMPERATURE A", part(l.grades, 0.68, 1.0), at(0.60), 0.0032);
    // Marks in a circle.
    for (angle, letter, high) in [(l.mark, "L", l.mark_at), (l.approvals[0], "C", 0.46), (part(l.approvals, 0.60, 1.0)[0], "E4", 0.46)] {
        let map = on_wall(profile, angle * DEG, at(high));
        w.emboss(&circle(Vec2::ZERO, zone * 0.33, 28), &circle(Vec2::ZERO, zone * 0.28, 28), SMALL, rubber, &map);
        let wide = zone * if letter.len() > 1 { 0.40 } else { 0.26 } / mid / DEG;
        w.small(letter, [angle - wide * 0.5, angle + wide * 0.5], at(high), zone * 0.32);
        if letter == "L" {
            let one = angle + zone * 0.62 / mid / DEG;
            w.small("1", [one - 0.3, one + 0.3], at(high), zone * 0.32);
        }
    }

    // What the mould leaves behind: seams across the ring beside the rim, stubs of the vents.
    for k in 0..24 {
        // The parts of a mould are not all alike.
        let a = (k as f32 * 15.0 + 1.3 * (k as f32 * 2.4).sin()) * DEG;
        w.seam(a, [rf + 0.0022, rf + BAND * h - 0.0004], rubber.with(M::RubberSeal));
        w.stub(a, rf + BAND * h * 0.52, 0.0006);
        w.stub(a + 5.0 * DEG, at(0.06), 0.0006);
        if k % 2 == 0 {
            w.stub(a - 2.0 * DEG, at(0.95), 0.0005);
        }
    }
    let r = rf + 0.63 * h;
    for (a, big) in tread::slot_ends(s, sec) {
        let d = if big { 0.0043 } else { 0.0030 } / r;
        for side in [-d, d] {
            w.stub(a + side, r, 0.0007);
        }
    }
    for k in 0..tread::WEAR_MARKS {
        let a = (k as f32 + 0.5) / tread::WEAR_MARKS as f32 * 360.0;
        w.small("TWI", [a - 0.7, a + 0.7], rf + 0.535 * h, 0.0020);
    }
}

/// The wall towards the car carries less. Built facing +Z; the caller turns it round.
pub fn inside(m: &mut MeshBuffer, s: &Spec, profile: &[Vec2], rubber: Surf) {
    let (rf, h) = (s.flange_r(), s.tyre_r - s.flange_r());
    let mid = rf + (BAND + RIBS[0]) * 0.5 * h;
    let mut w = Wall { m, rubber, profile };
    let style = TextStyle { weight: 0.22, width: 1.2, ..TextStyle::block(0.0075, 0.0005) };
    for (text, a, b) in [("PIRELLI", 330.0, 346.0), ("INSIDE", 60.0, 69.0), (s.marking, 95.0, 125.0), ("PIRELLI", 200.0, 216.0), ("P ZERO CORSA", 270.0, 296.0)] {
        w.text(text, [a, b], mid, &style, rubber);
    }
}
