//! What light shows on smooth surfaces: seams in the shading, dents, and hairline cracks.
use crate::find::{Hit, Severity, Spot};
use crate::geo::{normal, wide};
use crate::model::{EdgeFault, Model, Sets, Solid};
use crate::surface::{hit, lettering, pick};
use glam::{Vec2, Vec3};
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

pub fn run(m: &Model) -> Vec<Hit> {
    let mut seen: FxHashSet<u64> = Default::default();
    let first: Vec<u32> = (0..m.solids.len() as u32).filter(|&i| seen.insert(m.solids[i as usize].shape)).collect();
    let mut out: Vec<Hit> = first
        .par_iter()
        .flat_map_iter(|&i| {
            let s = &m.solids[i as usize];
            let polish = polish(s);
            let hits = if polish == Polish::Rough || lettering(s) { [None, None] } else { [seam(i, s, polish), dents(i, s, polish)] };
            hits.into_iter().flatten()
        })
        .collect();
    out.extend(cracks(m));
    out
}

/// Rubber, castings, cloth: they show form by their own texture, not by reflections.
pub fn rough(s: &Solid) -> bool {
    polish(s) == Polish::Rough
}

/// How clearly a material mirrors the softboxes.
#[derive(Clone, Copy, PartialEq)]
enum Polish {
    Mirror,
    Satin,
    Rough,
}

fn polish(s: &Solid) -> Polish {
    match s.material_name() {
        "body_paint" | "carbon_twill_gloss" | "gloss_black" | "window_glass" | "window_glass_tinted" | "door_glass" | "engine_glass" | "mirror_glass" | "lamp_lens_clear" | "lamp_lens_red" | "chrome" | "switch_gloss" | "tft_screen" | "center_screen" => Polish::Mirror,
        n if n.starts_with("tire") || n.contains("rubber") || n.contains("foil") || n.contains("cavity") || n.contains("alcantara") || n.contains("leather") || n.contains("carpet") => Polish::Rough,
        n if n.contains("cast") || n.contains("wrinkle") || n.contains("rotor") => Polish::Rough,
        _ => Polish::Satin,
    }
}

/// A smooth surface is split where its faces meet at angle `bend`, but its normals differ by `jump`.
/// An authored edge has `jump` ≈ `bend`; a missed one has a jump without a bend.
fn seam(i: u32, s: &Solid, polish: Polish) -> Option<Hit> {
    let tolerance = if polish == Polish::Mirror { 1.5f32 } else { 5.0 }.to_radians();
    let faces: Vec<Vec3> = (0..s.tris.len() as u32).map(|t| normal(&wide(s.tri(t))).normalize_or_zero().as_vec3()).collect();
    let mut edges: Vec<(u32, u32, u32, u32, u32)> = Vec::with_capacity(s.tris.len() * 3);
    for (t, v) in s.tris.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (v[k], v[(k + 1) % 3]);
            let (wa, wb) = (s.weld[a as usize], s.weld[b as usize]);
            if wa != wb {
                edges.push(if wa < wb { (wa, wb, a, b, t as u32) } else { (wb, wa, b, a, t as u32) });
            }
        }
    }
    edges.sort_unstable();
    let (mut spots, mut length, mut worst) = (Vec::new(), 0.0f32, 0.0f32);
    for e in edges.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1)) {
        let [x, y] = e else { continue };
        if (x.2, x.3) == (y.2, y.3) {
            continue;
        }
        let (fx, fy) = (faces[x.4 as usize], faces[y.4 as usize]);
        let (p, q) = (s.p(x.2), s.p(x.3));
        if fx == Vec3::ZERO || fy == Vec3::ZERO || height(s, x.4) < 5e-5 || height(s, y.4) < 5e-5 {
            continue;
        }
        let n = |v: u32| s.vertices[v as usize].n();
        // At both ends: a patch corner may disagree at one point only.
        let jump = n(x.2).angle_between(n(y.2)).min(n(x.3).angle_between(n(y.3)));
        let bend = fx.angle_between(fy);
        if jump > bend * 1.25 + tolerance {
            length += p.distance(q);
            worst = worst.max(jump);
            spots.push((jump * p.distance(q), Spot { at: (p + q) * 0.5, out: (fx + fy).normalize_or(fx), two_sided: false }));
        }
    }
    if length < 0.015 {
        return None;
    }
    spots.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut h = hit("shading-seam", Severity::Warning, vec![i], s.centre(), format!("shading jumps by up to {:.1}° along {:.0} mm where the surface itself runs on", worst.to_degrees(), length * 1e3));
    h.spots = spots.iter().take(12).map(|x| x.1).collect();
    // A seam a pixel or two wide that catches the eye for a few millimetres around it.
    (h.size, h.weight) = (length.min(s.diagonal()), length * 1e3 * if polish == Polish::Mirror { 5.0 } else { 1.0 });
    Some(h)
}

fn height(s: &Solid, t: u32) -> f32 {
    let [a, b, c] = s.tri(t);
    let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
    (b - a).cross(c - a).length() / longest.max(1e-9)
}

/// Dents are looked for at this scale: wider ones are a matter of shape, not of finish.
const REACH: f32 = 0.030;
/// The normal has to turn by this much one way and then back the other within `REACH` either side.
/// A reflection moves by twice as much: 2° shifts a softbox 2 m away by 14 cm.
const WAVE: f32 = 2.0;
/// Any turn beyond this nearby is a modelled edge or fold.
const FOLD: f32 = 20.0;

fn dents(i: u32, s: &Solid, polish: Polish) -> Option<Hit> {
    if polish != Polish::Mirror || s.diagonal() < 0.12 {
        return None;
    }
    // Vertices of one smooth sheet: joined by triangles, and across splits that keep the normal.
    let mut sheet = Sets::new(s.vertices.len());
    for t in &s.tris {
        sheet.join(t[0], t[1]);
        sheet.join(t[0], t[2]);
    }
    for (v, &w) in s.weld.iter().enumerate() {
        if s.vertices[v].n().dot(s.vertices[w as usize].n()) > 0.9998 {
            sheet.join(v as u32, w);
        }
    }
    let of: Vec<u32> = (0..s.vertices.len() as u32).map(|v| sheet.find(v)).collect();
    let cell = |p: Vec3| (p / REACH).floor().as_ivec3();
    let mut grid: FxHashMap<glam::IVec3, Vec<u32>> = FxHashMap::default();
    for v in 0..s.vertices.len() as u32 {
        grid.entry(cell(s.p(v))).or_default().push(v);
    }
    let mut weight = vec![0.0f32; s.vertices.len()];
    for t in 0..s.tris.len() as u32 {
        let a = normal(&wide(s.tri(t))).length() as f32 / 6.0;
        s.tris[t as usize].iter().for_each(|&v| weight[v as usize] += a);
    }
    let all: Vec<u32> = (0..s.vertices.len() as u32).filter(|&v| weight[v as usize] > 0.0).collect();
    let centres = pick(&all, 12_000);
    let share = all.len() as f32 / centres.len() as f32;
    let mut found: Vec<(f32, u32)> = centres
        .par_iter()
        .filter_map(|&v| {
            let near: Vec<u32> = around(cell(s.p(v))).filter_map(|c| grid.get(&c)).flatten().copied().filter(|&u| of[u as usize] == of[v as usize]).collect();
            let w = wave(s, v, &near, &weight)?;
            (w > WAVE.to_radians()).then_some((w, v))
        })
        .collect();
    let area: f32 = found.iter().map(|x| weight[x.1 as usize]).sum::<f32>() * share;
    if area < 2e-4 {
        return None;
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut h = hit("dent", Severity::Warning, vec![i], s.centre(), format!("the surface waves by up to {:.1}° within {:.0} mm, over {:.0} mm²", found[0].0.to_degrees(), REACH * 2e3, area * 1e6));
    h.spots = found.iter().take(12).map(|x| Spot { at: s.p(x.1), out: s.vertices[x.1 as usize].n(), two_sided: false }).collect();
    (h.size, h.weight) = (area.sqrt(), area * 1e6 * 0.5);
    Some(h)
}

fn around(c: glam::IVec3) -> impl Iterator<Item = glam::IVec3> {
    (0..27).map(move |k| c + glam::IVec3::new(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1))
}

/// The smaller of the two opposite turns of the normal along the direction in which it wavers most.
fn wave(s: &Solid, v: u32, near: &[u32], weight: &[f32]) -> Option<f32> {
    let (at, n) = (s.p(v), s.vertices[v as usize].n());
    let (t, b) = n.any_orthonormal_pair();
    let mut points: Vec<(Vec2, Vec2, f32)> = Vec::new();
    for &u in near {
        let d = s.p(u) - at;
        if d.length() > REACH || d.dot(n).abs() > 0.3 * REACH {
            continue;
        }
        let m = s.vertices[u as usize].n();
        if m.dot(n) < FOLD.to_radians().cos() {
            return None;
        }
        points.push((Vec2::new(d.dot(t), d.dot(b)), Vec2::new(m.dot(t), m.dot(b)) / m.dot(n), weight[u as usize]));
    }
    // Rims have nothing on one side; coarse sheets have too few points to tell.
    let quadrants = points.iter().fold(0, |q, p| if p.0.length() > 0.4 * REACH { q | 1 << (((p.0.x > 0.0) as u8) << 1 | (p.0.y > 0.0) as u8) } else { q });
    if points.len() < 24 || quadrants != 15 {
        return None;
    }
    [0.0f32, 0.785, 1.571, 2.356]
        .iter()
        .map(|a| {
            let u = Vec2::from_angle(*a);
            const BINS: usize = 9;
            let mut bins = [(0.0f32, 0.0f32); BINS];
            for (p, slope, w) in &points {
                if p.dot(u.perp()).abs() < 0.3 * REACH {
                    let k = (((p.dot(u) / REACH + 1.0) * 0.5 * BINS as f32) as usize).min(BINS - 1);
                    bins[k].0 += slope.dot(u) * w;
                    bins[k].1 += w;
                }
            }
            let line: Vec<f32> = bins.iter().filter(|b| b.1 > 0.0).map(|b| b.0 / b.1).collect();
            if line.len() < 6 {
                return 0.0;
            }
            // The largest rise and the largest fall along the line.
            let (mut lo, mut hi, mut up, mut down) = (f32::MAX, f32::MIN, 0.0f32, 0.0f32);
            for x in line {
                (lo, hi) = (lo.min(x), hi.max(x));
                (up, down) = (up.max(x - lo), down.max(hi - x));
            }
            up.min(down)
        })
        .reduce(f32::max)
}

/// Two rims of one part this near to each other were meant to be one edge.
const CRACK: f32 = 0.2e-3;

fn cracks(m: &Model) -> Vec<Hit> {
    struct Rim {
        solid: u32,
        ends: [Vec3; 2],
        face: Vec3,
    }
    let mut first = 0;
    let parts: Vec<(usize, &[Solid])> = m
        .solids
        .chunk_by(|a, b| a.part == b.part)
        .map(|own| {
            first += own.len();
            (first - own.len(), own)
        })
        .collect();
    parts
        .par_iter()
        .flat_map_iter(|&(first, own)| {
            let rims: Vec<Rim> = own
                .iter()
                .enumerate()
                .filter(|(_, s)| !s.closed && !lettering(s))
                .flat_map(|(k, s)| {
                    s.faults.iter().filter(|f| f.0 == EdgeFault::Open).map(move |f| Rim {
                        solid: (first + k) as u32,
                        ends: [s.p(f.1), s.p(f.2)],
                        face: normal(&wide(s.tri(f.3))).normalize_or_zero().as_vec3(),
                    })
                })
                .filter(|r| r.ends[0].distance(r.ends[1]) > 2.0 * CRACK && r.face != Vec3::ZERO)
                .collect();
            const CELL: f32 = 0.004;
            let mut grid: FxHashMap<glam::IVec3, Vec<u32>> = FxHashMap::default();
            for (i, r) in rims.iter().enumerate() {
                let n = (r.ends[0].distance(r.ends[1]) / CELL).ceil() as usize;
                let mut cells: Vec<glam::IVec3> = (0..=n).map(|k| (r.ends[0].lerp(r.ends[1], k as f32 / n as f32) / CELL).round().as_ivec3()).collect();
                cells.dedup();
                cells.into_iter().for_each(|c| grid.entry(c).or_default().push(i as u32));
            }
            let mut by_solid: FxHashMap<u32, (f32, f32, Vec<Spot>)> = FxHashMap::default();
            for (i, r) in rims.iter().enumerate() {
                let (mid, along) = ((r.ends[0] + r.ends[1]) * 0.5, (r.ends[1] - r.ends[0]).normalize());
                let gap = around((mid / CELL).round().as_ivec3())
                    .filter_map(|c| grid.get(&c))
                    .flatten()
                    .filter(|&&j| j != i as u32)
                    .map(|&j| &rims[j as usize])
                    // The other side of the crack runs the opposite way and carries the surface on.
                    .filter(|o| (o.ends[1] - o.ends[0]).normalize().dot(along) < -0.9 && o.face.dot(r.face) > 0.5)
                    .map(|o| {
                        let d = o.ends[1] - o.ends[0];
                        mid.distance(o.ends[0] + d * ((mid - o.ends[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0))
                    })
                    .fold(f32::MAX, f32::min);
                if gap < CRACK {
                    let e = by_solid.entry(r.solid).or_default();
                    e.0 += r.ends[0].distance(r.ends[1]);
                    e.1 = e.1.max(gap);
                    e.2.push(Spot { at: mid, out: r.face, two_sided: false });
                }
            }
            by_solid.into_iter().filter(|(_, e)| e.0 > 0.01).map(|(i, (length, gap, spots))| {
                let s = &m.solids[i as usize];
                // Below a sixth of a pixel in the closest view only a stray sample falls through.
                let severity = if gap > 50e-6 { Severity::Warning } else { Severity::Note };
                let mut h = hit("crack", severity, vec![i], s.centre(), format!("rims that should be one edge stay up to {:.0} µm apart along {:.0} mm", gap * 1e6, length * 1e3));
                h.spots = pick(&spots, 12);
                (h.size, h.weight) = (length.min(s.diagonal()), length * 1e3 * gap / CRACK);
                h
            })
            .collect::<Vec<_>>()
        })
        .collect()
}
