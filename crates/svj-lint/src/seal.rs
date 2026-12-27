//! Holes in rubber strips: the rim of a strip has to end under the panel beside it.
use crate::contact::touches;
use crate::find::{Hit, Severity, Spot};
use crate::geo::boxes_meet;
use crate::model::{EdgeFault, Model, Solid};
use crate::surface::{hit, pick};
use glam::Vec3;
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use svj_core::MaterialId;
use svj_geom::BuildGroup;

/// How far outside the rim something has to follow.
const OUT: f32 = 0.0015;
/// Rubber lies deeper than the panels it seals, so what follows stands above it, by up to `ABOVE`. A pane that shows
/// below the rim is a gap between two ends that do not meet.
const DEEP: f32 = 0.0003;
/// The next piece of the same rubber may lie a little lower.
const LEVEL: f32 = 0.002;
const ABOVE: f32 = 0.006;
/// Cosine of the slope up to which a face counts as lying beside the strip. The cut edge of a pane stands upright.
const LYING: f32 = 0.6;
/// Spacing of the probes along a rim.
const STEP: f32 = 0.001;
/// Probes nearer to each other than this belong to one hole.
const JOIN: f32 = 0.0022;
/// Shorter holes are the mouths of panel gaps: up to 5 mm wide, and rubber may end in them at a slant.
const MOUTH: f32 = 0.010;
/// A sheet has at least this share of its triangles on its rim; tubes and mouldings do not count.
const SHEET: f32 = 0.2;
/// A window seal lies this near to a pane.
const BESIDE: f32 = 0.002;
const CELL: f32 = 0.010;

pub fn run(m: &Model) -> Vec<Hit> {
    let panes: Vec<&Solid> = m.solids.iter().filter(|s| [MaterialId::WindowGlass, MaterialId::WindowGlassTinted, MaterialId::DoorGlass, MaterialId::EngineGlass].iter().any(|g| s.material == *g as u32)).collect();
    let window = |s: &Solid| panes.iter().any(|g| boxes_meet((s.lo, s.hi), (g.lo, g.hi), BESIDE) && touches(s, g, None, BESIDE));
    let open = m.solids.par_iter().enumerate().filter(|(_, s)| strip(s) && window(s)).map(|(i, s)| bare(m, i as u32, s)).flatten_iter().collect::<Vec<_>>();
    holes(open)
}

fn strip(s: &Solid) -> bool {
    let open = s.faults.iter().filter(|f| f.0 == EdgeFault::Open).count();
    s.group == BuildGroup::Body && s.material == MaterialId::RubberSeal as u32 && open as f32 > SHEET * s.tris.len() as f32
}

type Grid = FxHashMap<[i32; 3], Vec<([Vec3; 3], bool)>>;

/// A place on a rim that nothing follows.
struct Bare {
    solid: u32,
    at: Vec3,
    up: Vec3,
}

fn cells(lo: Vec3, hi: Vec3) -> impl Iterator<Item = [i32; 3]> {
    let (a, b) = ((lo / CELL).floor().as_ivec3(), (hi / CELL).floor().as_ivec3());
    (a.x..=b.x).flat_map(move |x| (a.y..=b.y).flat_map(move |y| (a.z..=b.z).map(move |z| [x, y, z])))
}

/// Triangles near the points, of every solid.
fn around(m: &Model, s: &Solid, points: &[Vec3]) -> Grid {
    let mut grid: Grid = points.iter().flat_map(|&p| cells(p - CELL, p + CELL)).map(|c| (c, Vec::new())).collect();
    for o in m.solids.iter().filter(|o| boxes_meet((s.lo, s.hi), (o.lo, o.hi), CELL)) {
        let rubber = o.material == MaterialId::RubberSeal as u32;
        for t in 0..o.tris.len() as u32 {
            let t = o.tri(t);
            let (lo, hi) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            if boxes_meet((s.lo, s.hi), (lo, hi), CELL) {
                cells(lo, hi).for_each(|c| {
                    if let Some(own) = grid.get_mut(&c) {
                        own.push((t, rubber));
                    }
                });
            }
        }
    }
    grid
}

fn crosses(t: &[Vec3; 3], from: Vec3, to: Vec3) -> bool {
    let (d, e1, e2) = (to - from, t[1] - t[0], t[2] - t[0]);
    let h = d.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-16 {
        return false;
    }
    let s = (from - t[0]) / det;
    let k = s.cross(e1);
    let (u, v, w) = (s.dot(h), d.dot(k), e2.dot(k));
    u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002 && (0.0..=1.0).contains(&w)
}

fn bare(m: &Model, solid: u32, s: &Solid) -> Vec<Bare> {
    // (on the rim, where something must follow, up)
    let mut probes: Vec<(Vec3, Vec3, Vec3)> = Vec::new();
    for &(_, a, b, t) in s.faults.iter().filter(|f| f.0 == EdgeFault::Open) {
        let (p, q) = (s.p(a), s.p(b));
        let up = (s.vertices[a as usize].n() + s.vertices[b as usize].n()).normalize_or_zero();
        let own = s.tri(t);
        let side = (q - p).cross(up).normalize_or_zero();
        let side = side * -((own[0] + own[1] + own[2]) / 3.0 - p).dot(side).signum();
        let n = (p.distance(q) / STEP).ceil().max(1.0) as usize;
        probes.extend((0..n).map(|k| p.lerp(q, (k as f32 + 0.5) / n as f32)).map(|x| (x, x + side * OUT, up)));
    }
    let grid = around(m, s, &probes.iter().map(|p| p.1).collect::<Vec<_>>());
    let followed = |p: Vec3, up: Vec3| {
        let (from, low) = (p + up * ABOVE, p - up * LEVEL);
        cells(from.min(low), from.max(low)).filter_map(|c| grid.get(&c)).flatten().any(|(t, rubber)| {
            let lies = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero().dot(up).abs() > LYING;
            lies && crosses(t, from, p - up * if *rubber { LEVEL } else { DEEP })
        })
    };
    probes.into_iter().filter(|p| !followed(p.1, p.2)).map(|(at, _, up)| Bare { solid, at, up }).collect()
}

fn holes(mut left: Vec<Bare>) -> Vec<Hit> {
    let mut out = Vec::new();
    while let Some(first) = left.pop() {
        let mut hole = vec![first];
        let mut k = 0;
        while k < hole.len() {
            let at = hole[k].at;
            let (near, far) = left.into_iter().partition::<Vec<_>, _>(|p| p.at.distance(at) < JOIN);
            hole.extend(near);
            left = far;
            k += 1;
        }
        let (lo, hi) = hole.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(p.at), h.max(p.at)));
        let size = lo.distance(hi);
        if size < MOUTH {
            continue;
        }
        let mut h = hit("seal-hole", Severity::Error, vec![hole[0].solid], (lo + hi) * 0.5, format!("rubber ends in the open for {:.0} mm: no panel follows within {:.1} mm", size * 1e3, OUT * 1e3));
        let all: Vec<Spot> = hole.iter().map(|p| Spot { at: p.at, out: p.up, two_sided: false }).collect();
        h.spots = pick(&all, 8);
        (h.size, h.weight) = (size, size * 1e3 * 10.0);
        out.push(h);
    }
    out
}
