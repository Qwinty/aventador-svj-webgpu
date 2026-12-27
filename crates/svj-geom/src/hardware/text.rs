//! Raised lettering from two fonts defined here: a squarish block face (capitals, digits,
//! punctuation) and a brush script for `Lamborghini`.
//!
//! Glyphs are ribbons. Where ribbons of one glyph overlap, their tops are coplanar and share
//! material and normal, so the union reads as one solid letter.
use super::{density, shape::v2, solid::*};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    Block,
    /// Lowercase script; only the letters of `Lamborghini` exist.
    Script,
}

/// Lettering parameters, in metres unless noted.
#[derive(Clone, Copy, Debug)]
pub struct TextStyle {
    pub font: Font,
    /// Cap height. For the script: height of the `L`.
    pub height: f32,
    /// How far the letters stand proud.
    pub depth: f32,
    /// Stroke width as a fraction of the height.
    pub weight: f32,
    /// Horizontal stretch of the glyphs; 1 is the normal width.
    pub width: f32,
    /// Shear: horizontal shift per unit of height.
    pub slant: f32,
    /// Extra space between letters as a fraction of the height.
    pub tracking: f32,
    /// Longest ribbon segment. Lower it when wrapping text round a curve.
    pub max_seg: f32,
    /// Strokes with a round back, like bent wire, instead of a flat top.
    pub round: bool,
}

impl TextStyle {
    /// Upright block capitals.
    pub const fn block(height: f32, depth: f32) -> Self {
        Self { font: Font::Block, height, depth, weight: 0.17, width: 1.0, slant: 0.0, tracking: 0.0, max_seg: 1.0, round: false }
    }
    /// The Lamborghini script.
    pub const fn script(height: f32, depth: f32) -> Self {
        Self { font: Font::Script, height, depth, weight: 0.085, width: 1.0, slant: 0.0, tracking: 0.0, max_seg: 1.0, round: false }
    }
}

/// Length of a line of text.
pub fn text_width(text: &str, st: &TextStyle) -> f32 {
    match st.font {
        Font::Block => text.chars().map(|c| advance(c, st)).sum::<f32>() - gap(st),
        Font::Script => script(st).1,
    }
}

/// Raised text in the frame's XY plane, standing towards local +Z, centred on the origin.
pub fn text(m: &mut MeshBuffer, s: Surf, at: Mat4, text: &str, st: &TextStyle) {
    text_mapped(m, s, text, st, |p| at.transform_point3(p));
}

/// Raised text pushed through `map`, which receives x along the line, y up (both centred) and
/// z out of the surface. `map` must keep handedness, or the letters turn inside out.
pub fn text_mapped(m: &mut MeshBuffer, s: Surf, text: &str, st: &TextStyle, map: impl Fn(Vec3) -> Vec3) {
    let mut ribbons = Vec::new();
    let half = text_width(text, st) * 0.5;
    match st.font {
        Font::Block => {
            let mut x = -half;
            for c in text.chars() {
                glyph(c, st, x, &mut ribbons);
                x += advance(c, st);
            }
        }
        Font::Script => {
            debug_assert_eq!(text, "Lamborghini");
            ribbons = script(st).0;
            for p in ribbons.iter_mut().flat_map(|r| r.sides.iter_mut()) {
                p.0.x -= half;
                p.1.x -= half;
            }
        }
    }
    for r in &ribbons {
        let shear = |p: Vec2| v2(p.x + (p.y - st.height * 0.5) * st.slant, p.y - st.height * 0.5);
        let sides: Vec<(Vec2, Vec2)> = r.sides.iter().map(|&(a, b)| (shear(a), shear(b))).collect();
        ribbon(m, s, &sides, r.closed, st, &map);
    }
}

/// Left and right edge points along a stroke.
struct Ribbon {
    sides: Vec<(Vec2, Vec2)>,
    closed: bool,
}

fn ribbon(m: &mut MeshBuffer, s: Surf, sides: &[(Vec2, Vec2)], closed: bool, st: &TextStyle, map: &impl Fn(Vec3) -> Vec3) {
    let mut fine = Vec::new();
    let n = sides.len();
    for i in 0..if closed { n } else { n - 1 } {
        let (a, b) = (sides[i], sides[(i + 1) % n]);
        let len = (a.0 + a.1).distance(b.0 + b.1) * 0.5;
        let k = (len / st.max_seg).ceil().max(1.0) as usize;
        fine.extend((0..k).map(|j| {
            let t = j as f32 / k as f32;
            (a.0.lerp(b.0, t), a.1.lerp(b.1, t))
        }));
    }
    if !closed {
        fine.push(sides[n - 1]);
    }
    // Where the pen turns tighter than its own width the inner edge would run backwards: hold it.
    for i in 1..fine.len() {
        let (a, b) = (fine[i - 1], fine[i]);
        let dir = b.0 + b.1 - a.0 - a.1;
        if (b.0 - a.0).dot(dir) < 0.0 {
            fine[i].0 = a.0;
        }
        if (b.1 - a.1).dot(dir) < 0.0 {
            fine[i].1 = a.1;
        }
    }
    let d = st.depth;
    let bevel = (d * 0.35).min(st.weight * st.height * 0.2);
    let count = fine.len();
    // Across a round stroke: share of the width, share of the height.
    const ROUND: [[f32; 2]; 9] = [[0.0, 0.0], [0.0, 0.45], [0.08, 0.72], [0.26, 0.93], [0.5, 1.0], [0.74, 0.93], [0.92, 0.72], [1.0, 0.45], [1.0, 0.0]];
    let across = if st.round { ROUND.len() } else { 6 };
    let row = |i: usize, j: usize| {
        let (l, r) = fine[i % count];
        let w = l.distance(r).max(1e-9);
        let q = (bevel / w).min(0.45);
        // Rows run right to left so that along × across points up.
        let (t, z) = if st.round { (ROUND[j][0], ROUND[j][1] * d) } else { [(0.0, 0.0), (0.0, d - bevel), (q, d), (1.0 - q, d), (1.0, d - bevel), (1.0, 0.0)][j] };
        r.lerp(l, t).extend(z)
    };
    grid(m, s, count, across, closed, |i, j| {
        let p = row(i, j);
        (map(p), v2(p.x, p.y))
    });
    if !closed {
        for (i, front) in [(0, true), (count - 1, false)] {
            let p: Vec<Vec3> = (0..across).map(|j| map(row(i, j))).collect();
            let normal = (p[2] - p[0]).cross(p[across - 1] - p[0]).normalize_or(Vec3::Y);
            let normal = if front { normal } else { -normal };
            let base = m.vertices.len() as u32;
            let t = (p[across - 1] - p[0]).normalize_or(Vec3::X);
            for (j, q) in p.iter().enumerate() {
                m.vertex(*q, normal, t, v2(j as f32 * d, 0.0), s.mat, s.part);
            }
            for k in 1..across as u32 - 1 {
                if front { m.tri(base, base + k + 1, base + k) } else { m.tri(base, base + k, base + k + 1) }
            }
        }
        orient_caps(m, 2 * (across - 2));
    }
}

/// Winding of the last `count` triangles, the caps, follows their stored normals.
fn orient_caps(m: &mut MeshBuffer, count: usize) {
    let start = m.indices.len() - 3 * count;
    for k in (start..m.indices.len()).step_by(3) {
        let v = [0, 1, 2].map(|j| m.vertices[m.indices[k + j] as usize]);
        let g = (v[1].pos() - v[0].pos()).cross(v[2].pos() - v[0].pos());
        if g.dot(v[0].n()) < 0.0 {
            m.indices.swap(k + 1, k + 2);
        }
    }
}

/// Outline skeletons on a unit box. `s` stroke with sharp corners, `r` with rounded corners,
/// `o` closed and rounded, `b` slanted bar cut off level at both ends.
/// Second field: glyph width relative to the cap height.
fn skeleton(c: char) -> (&'static str, f32) {
    match c {
        'A' => ("b 0,0 .5,1;b 1,0 .5,1;s .22,.26 .78,.26", 0.92),
        'B' => ("s 0,0 0,1;r 0,1 .94,1 .94,.52 0,.52;r 0,.52 1,.52 1,0 0,0", 0.80),
        'C' => ("r 1,.82 1,1 0,1 0,0 1,0 1,.18", 0.82),
        'D' => ("s 0,0 0,1;r 0,0 1,0 1,1 0,1", 0.84),
        'E' => ("s 1,1 0,1 0,0 1,0;s 0,.52 .88,.52", 0.72),
        'F' => ("s 1,1 0,1 0,0;s 0,.50 .86,.50", 0.70),
        'G' => ("r 1,.82 1,1 0,1 0,0 1,0 1,.44;s 1,.44 .55,.44", 0.86),
        'H' => ("s 0,0 0,1;s 1,0 1,1;s 0,.5 1,.5", 0.84),
        'I' => ("s .5,0 .5,1", 0.0),
        'J' => ("r 1,1 1,0 0,0 0,.30", 0.68),
        'K' => ("s 0,0 0,1;b .06,.40 .98,1;b .36,.58 1,0", 0.82),
        'L' => ("s 0,1 0,0 1,0", 0.68),
        'M' => ("s 0,0 0,1;s 1,0 1,1;b 0,1 .5,.12;b 1,1 .5,.12", 1.02),
        'N' => ("s 0,0 0,1;s 1,0 1,1;b 0,1 1,0", 0.86),
        'O' => ("o 0,0 1,0 1,1 0,1", 0.88),
        'P' => ("s 0,0 0,1;r 0,1 1,1 1,.42 0,.42", 0.78),
        'Q' => ("o 0,0 1,0 1,1 0,1;b .58,.32 1.02,-.06", 0.88),
        'R' => ("s 0,0 0,1;r 0,1 1,1 1,.44 0,.44;b .46,.46 1,0", 0.82),
        'S' => ("r 1,.82 1,1 0,1 0,.5 1,.5 1,0 0,0 0,.18", 0.80),
        'T' => ("s 0,1 1,1;s .5,0 .5,1", 0.78),
        'U' => ("r 0,1 0,0 1,0 1,1", 0.84),
        'V' => ("b 0,1 .5,0;b 1,1 .5,0", 0.90),
        'W' => ("b 0,1 .26,0;b .5,1 .26,0;b .5,1 .74,0;b 1,1 .74,0", 1.25),
        'X' => ("b 0,0 1,1;b 0,1 1,0", 0.88),
        'Y' => ("b 0,1 .5,.40;b 1,1 .5,.40;s .5,0 .5,.44", 0.86),
        'Z' => ("s 0,1 1,1;s 0,0 1,0;b 0,0 1,1", 0.80),
        '0' => ("o 0,0 1,0 1,1 0,1", 0.74),
        '1' => ("s .8,0 .8,1;b .1,.66 .8,1", 0.42),
        '2' => ("r 0,.80 0,1 1,1 1,.52 0,.52 0,0;s 0,0 1,0", 0.74),
        '3' => ("r 0,1 1,1 1,.52 .2,.52;r .2,.52 1,.52 1,0 0,0", 0.72),
        '4' => ("s .76,0 .76,1;b 0,.26 .76,1;s 0,.26 1,.26", 0.80),
        '5' => ("s 1,1 0,1 0,.58;r 0,.58 1,.58 1,0 0,0 0,.18", 0.74),
        '6' => ("r 1,.83 1,1 0,1 0,0 1,0 1,.56 0,.56", 0.76),
        '7' => ("s 0,1 1,1;b .28,0 1,1", 0.72),
        '8' => ("o 0,0 1,0 1,.52 0,.52;o .04,.52 .96,.52 .96,1 .04,1", 0.76),
        '9' => ("r 0,.17 0,0 1,0 1,1 0,1 0,.44 1,.44", 0.76),
        'Ö' => ("o 0,0 1,0 1,1 0,1;s .24,1.30 .28,1.30;s .72,1.30 .76,1.30", 0.88),
        '-' => ("s .1,.5 .9,.5", 0.50),
        '+' => ("s 0,.5 1,.5;s .5,.15 .5,.85", 0.70),
        '/' => ("b 0,0 1,1", 0.60),
        '.' => ("s .5,0 .5,.02", 0.0),
        ':' => ("s .5,.2 .5,.22;s .5,.72 .5,.74", 0.0),
        '\'' => ("s .5,.80 .5,1", 0.0),
        '(' => ("r 1,1 0,1 0,0 1,0", 0.36),
        ')' => ("r 0,1 1,1 1,0 0,0", 0.36),
        ' ' => ("", 0.28),
        _ => {
            debug_assert!(false, "no glyph {c:?}");
            ("", 0.42)
        }
    }
}

fn gap(st: &TextStyle) -> f32 {
    st.height * (0.13 + st.tracking) + st.weight * st.height * 0.25
}

fn body(c: char, st: &TextStyle) -> f32 {
    (skeleton(c).1 * st.width * st.height).max(st.weight * st.height)
}

fn advance(c: char, st: &TextStyle) -> f32 {
    body(c, st) + gap(st)
}

fn glyph(c: char, st: &TextStyle, x0: f32, out: &mut Vec<Ribbon>) {
    let (w, h, hw) = (body(c, st), st.height, st.weight * st.height * 0.5);
    for piece in skeleton(c).0.split(';').filter(|p| !p.is_empty()) {
        let (kind, rest) = piece.split_at(1);
        let pts: Vec<Vec2> = rest
            .split_whitespace()
            .map(|p| {
                let (x, y) = p.split_once(',').unwrap();
                v2(x.parse().unwrap(), y.parse().unwrap())
            })
            .collect();
        let inset = |p: Vec2| v2(x0 + hw + p.x * (w - 2.0 * hw), hw + p.y * (h - 2.0 * hw));
        if kind == "b" {
            // Slanted bars keep their visual weight by widening with the slope.
            let d = (pts[1] - pts[0]) * v2(w - 2.0 * hw, h);
            let half = hw * (d.length() / d.y.abs()).min(1.7);
            let q = |p: Vec2| v2(x0 + half + p.x * (w - 2.0 * half), p.y * h);
            let (a, b) = (q(pts[0]), q(pts[1]));
            let e = v2(half, 0.0);
            let up = b.y > a.y;
            let (a, b) = if up { (a, b) } else { (b, a) };
            out.push(Ribbon { sides: vec![(a - e, a + e), (b - e, b + e)], closed: false });
            continue;
        }
        let closed = kind == "o";
        let mut p: Vec<Vec2> = pts.into_iter().map(inset).collect();
        if !closed {
            let n = p.len();
            let (d0, d1) = ((p[0] - p[1]).normalize(), (p[n - 1] - p[n - 2]).normalize());
            p[0] += d0 * hw;
            p[n - 1] += d1 * hw;
        }
        if kind != "s" {
            let r = (w.min(h) * 0.36).max(hw * 1.15);
            p = super::shape::fillet(&p.iter().map(|&q| (q, r)).collect::<Vec<_>>(), if h < 0.008 { density::LETTER_ARC_SMALL } else { density::LETTER_ARC }, closed);
        }
        out.push(Ribbon { sides: stroke(&p, closed, |_| hw), closed });
    }
}

/// Offset a centre line to both sides with mitred joins.
fn stroke(p: &[Vec2], closed: bool, half: impl Fn(usize) -> f32) -> Vec<(Vec2, Vec2)> {
    let n = p.len();
    (0..n)
        .map(|i| {
            let prev = if i > 0 { Some(p[i] - p[i - 1]) } else if closed { Some(p[0] - p[n - 1]) } else { None };
            let next = if i + 1 < n { Some(p[i + 1] - p[i]) } else if closed { Some(p[0] - p[n - 1]) } else { None };
            let (a, b) = (prev.or(next).unwrap().normalize_or(Vec2::X), next.or(prev).unwrap().normalize_or(Vec2::X));
            let t = (a + b).normalize_or(a);
            let k = half(i) / t.dot(a).max(0.5);
            (p[i] + t.perp() * k, p[i] - t.perp() * k)
        })
        .collect()
}

/// The script as (letter origin, control points) on an x-height of 1, baseline 0, `L` 2.3 tall.
/// Strokes overlap where the pen runs on into the next letter.
const SCRIPT: &[(f32, &[[f32; 2]])] = &[
    // L: leaning stem with a loop open to the right at the top and a low loop into the foot.
    (0.0, &[[1.20, 1.42], [1.38, 1.86], [1.24, 2.26], [0.96, 2.18], [0.76, 1.66], [0.60, 0.92], [0.44, 0.34], [0.20, 0.02], [-0.06, 0.06], [-0.04, 0.27], [0.24, 0.27], [0.62, 0.06], [1.02, -0.02], [1.42, 0.22]]),
    // a
    (1.42, &[[0.78, 0.86], [0.56, 1.00], [0.24, 0.80], [0.06, 0.40], [0.12, 0.06], [0.34, 0.04], [0.62, 0.40], [0.82, 0.92]]),
    (1.42, &[[0.84, 0.98], [0.70, 0.46], [0.70, 0.08], [0.88, 0.04], [1.10, 0.28]]),
    // m
    (2.44, &[[0.04, 0.20], [0.20, 0.78], [0.28, 0.96], [0.26, 0.70], [0.10, 0.02]]),
    (2.44, &[[0.14, 0.24], [0.36, 0.76], [0.58, 0.98], [0.68, 0.84], [0.60, 0.46], [0.48, 0.02]]),
    (2.44, &[[0.52, 0.24], [0.74, 0.76], [0.96, 0.98], [1.08, 0.84], [0.98, 0.42], [0.98, 0.08], [1.14, 0.04], [1.34, 0.28]]),
    // b
    (3.72, &[[0.06, 0.28], [0.36, 1.10], [0.56, 1.80], [0.50, 2.06], [0.36, 1.80], [0.20, 1.00], [0.12, 0.30], [0.24, 0.02], [0.50, 0.08], [0.72, 0.44], [0.72, 0.84], [0.60, 0.94], [0.62, 0.76], [0.92, 0.76]]),
    // o
    (4.56, &[[0.58, 0.96], [0.28, 0.84], [0.08, 0.44], [0.14, 0.08], [0.36, 0.02], [0.62, 0.30], [0.70, 0.72], [0.56, 0.96], [0.48, 0.80], [0.66, 0.70], [0.96, 0.80]]),
    // r
    (5.44, &[[0.06, 0.78], [0.20, 1.06], [0.28, 0.92], [0.52, 0.90], [0.56, 0.78], [0.44, 0.40], [0.46, 0.06], [0.62, 0.04], [0.84, 0.28]]),
    // g
    (6.20, &[[0.76, 0.86], [0.54, 1.00], [0.24, 0.80], [0.08, 0.42], [0.14, 0.10], [0.34, 0.08], [0.60, 0.40], [0.80, 0.90]]),
    (6.20, &[[0.82, 0.98], [0.66, 0.36], [0.44, -0.44], [0.16, -0.80], [-0.06, -0.72], [0.02, -0.44], [0.44, -0.12], [1.02, 0.30]]),
    // h
    (7.16, &[[0.02, 0.28], [0.36, 1.10], [0.58, 1.84], [0.50, 2.08], [0.36, 1.80], [0.20, 0.90], [0.04, 0.02]]),
    (7.16, &[[0.10, 0.26], [0.34, 0.76], [0.58, 0.98], [0.70, 0.84], [0.60, 0.42], [0.60, 0.08], [0.76, 0.04], [0.96, 0.28]]),
    // i n i
    (8.06, &[[0.06, 0.28], [0.26, 0.96], [0.14, 0.42], [0.14, 0.08], [0.30, 0.04], [0.50, 0.28]]),
    (8.52, &[[0.04, 0.20], [0.20, 0.78], [0.28, 0.96], [0.26, 0.70], [0.10, 0.02]]),
    (8.52, &[[0.14, 0.24], [0.36, 0.76], [0.58, 0.98], [0.70, 0.84], [0.60, 0.42], [0.60, 0.08], [0.76, 0.04], [0.96, 0.28]]),
    (9.42, &[[0.06, 0.28], [0.26, 0.96], [0.14, 0.42], [0.14, 0.08], [0.30, 0.04], [0.56, 0.30]]),
    // dots
    (8.06, &[[0.30, 1.36], [0.36, 1.50]]),
    (9.42, &[[0.30, 1.36], [0.36, 1.50]]),
];
const SCRIPT_LENGTH: f32 = 10.0;
const SCRIPT_CAP: f32 = 2.32;

fn script(st: &TextStyle) -> (Vec<Ribbon>, f32) {
    let k = st.height / SCRIPT_CAP;
    let nib = Vec2::from_angle(0.62);
    let ribbons = SCRIPT
        .iter()
        .map(|(x, pts)| {
            let pts: Vec<Vec3> = pts.iter().map(|p| Vec3::new((x + p[0]) * k * st.width, p[1] * k, 0.0)).collect();
            let dot = pts.len() == 2;
            let line: Vec<Vec2> = spline(&pts, if dot { 1 } else { density::SCRIPT_STEP }).iter().map(|p| p.truncate()).collect();
            let n = line.len();
            let half = |i: usize| {
                let t = (line[(i + 1).min(n - 1)] - line[i.saturating_sub(1)]).normalize_or(Vec2::X);
                // Broad nib: thin along the nib angle, full across it; tapered at the ends.
                let w = if dot { 1.1 } else { 0.42 + 0.72 * t.perp_dot(nib).abs() };
                let end = (i.min(n - 1 - i) as f32 / 3.0).min(1.0);
                st.weight * st.height * 0.5 * w * if dot { 1.0 } else { 0.45 + 0.55 * end }
            };
            Ribbon { sides: stroke(&line, false, half), closed: false }
        })
        .collect();
    (ribbons, SCRIPT_LENGTH * k * st.width)
}
