//! Which solids meet at rest, and how: crossing, lying in one plane, or only touching.
use crate::find::Spot;
use crate::geo::{self, boxes_meet, crossing, near_pairs, overlap, own_pairs, wide, Cut};
use crate::model::{family, Model, Solid};
use crate::surface::pick;
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use rustc_hash::FxHashMap;

/// Two surfaces closer than this swap places from pixel to pixel.
///
/// The renderer keeps `depth32float` with reversed Z and an infinite far plane (near 0.02 m), so depth
/// itself resolves `distance × 2^-24`: under 1 µm at 16 m, and about 8 µm after the rounding in the
/// vertex transform. The larger term is the rasteriser: D3D12 snaps vertices to 1/256 pixel, which
/// slides a surface sideways and, on a slanted face, changes its depth by the same amount. Two
/// differently cut surfaces can disagree by a full step. At 1080 lines the step is 13 µm for
/// `cam_side`, 15 µm for `cam_top` and 23 µm for the orbit camera at its 16 m limit (22° lens).
pub const GAP: f32 = 30e-6;
/// Closer than this counts as attached.
pub const TOUCH: f32 = 0.25e-3;

#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub at: Vec3,
    pub normal: Vec3,
    pub area: f32,
    pub gap: f32,
    pub materials: [u32; 2],
    /// Same outward side.
    pub aligned: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub ends: [Vec3; 2],
    pub out: Vec3,
}

impl Line {
    pub fn new(c: Cut) -> Self {
        Self { ends: c.ends.map(|p| p.as_vec3()), out: c.out.as_vec3() }
    }
    pub fn length(&self) -> f32 {
        self.ends[0].distance(self.ends[1])
    }
}

/// Up to `n` places along the lines to look at.
pub fn spots(lines: &[Line], n: usize) -> Vec<Spot> {
    let long: Vec<Line> = lines.iter().filter(|l| l.length() > 2e-5).copied().collect();
    let from = if long.is_empty() { lines } else { &long };
    pick(from, n).iter().map(|l| Spot { at: (l.ends[0] + l.ends[1]) * 0.5, out: l.out, two_sided: false }).collect()
}

#[derive(Default, Clone)]
pub struct Contact {
    pub a: u32,
    pub b: u32,
    pub crossings: Vec<Line>,
    pub patches: Vec<Patch>,
}

impl Contact {
    pub fn length(&self) -> f32 {
        self.crossings.iter().map(Line::length).sum()
    }
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.crossings.iter().flat_map(|l| l.ends).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)))
    }
}

/// First part with the same solids in the same order: the four corners, the cylinders, left and right.
pub fn originals(m: &Model) -> FxHashMap<u16, u16> {
    let mut seen: FxHashMap<(&str, Vec<u64>), u16> = FxHashMap::default();
    let mut out = FxHashMap::default();
    for own in m.solids.chunk_by(|a, b| a.part == b.part) {
        let key = (family(own[0].part), own.iter().map(|s| s.shape).collect::<Vec<_>>());
        out.insert(own[0].part, *seen.entry(key).or_insert(own[0].part));
    }
    out
}

/// Index pairs of solids whose boxes come within `margin`.
fn candidates(solids: &[Solid], margin: f32, keep: impl Fn(&Solid, &Solid) -> bool + Sync) -> Vec<(u32, u32)> {
    let mut order: Vec<u32> = (0..solids.len() as u32).collect();
    order.sort_by(|&a, &b| solids[a as usize].lo.z.total_cmp(&solids[b as usize].lo.z));
    let mut pairs: Vec<(u32, u32)> = (0..order.len())
        .into_par_iter()
        .flat_map_iter(|k| {
            let (i, keep, order) = (order[k], &keep, &order);
            let a = &solids[i as usize];
            order[k + 1..].iter().map_while(move |&j| (solids[j as usize].lo.z <= a.hi.z + margin).then_some(j)).filter_map(move |j| {
                let b = &solids[j as usize];
                (boxes_meet((a.lo, a.hi), (b.lo, b.hi), margin) && keep(a, b)).then_some((i.min(j), i.max(j)))
            })
        })
        .collect();
    pairs.sort_unstable();
    pairs
}

fn look(solids: &[Solid], a: u32, b: u32) -> Option<Contact> {
    let (sa, sb) = (&solids[a as usize], &solids[b as usize]);
    let mut c = Contact { a, b, ..Default::default() };
    near_pairs(sa, sb, None, GAP, |t, u| {
        let (ta, tb) = (sa.tri(t), sb.tri(u));
        if geo::boxes_meet(box_of(&ta), box_of(&tb), GAP) {
            compare(&mut c, (sa, t), (sb, u));
        }
        true
    });
    if !c.crossings.is_empty() || !c.patches.is_empty() {
        return Some(c);
    }
    touches(sa, sb, None, TOUCH).then_some(c)
}

fn box_of(t: &[Vec3; 3]) -> (Vec3, Vec3) {
    (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]))
}

fn compare(c: &mut Contact, (sa, t): (&Solid, u32), (sb, u): (&Solid, u32)) {
    let (ta, tb) = (wide(sa.tri(t)), wide(sb.tri(u)));
    if let Some(s) = crossing(&ta, &tb) {
        c.crossings.push(Line::new(s));
    }
    if let Some(o) = overlap(&ta, &tb, GAP as f64) {
        let (na, nb) = (geo::normal(&ta).normalize(), geo::normal(&tb));
        c.patches.push(Patch {
            at: o.centre.as_vec3(),
            normal: na.as_vec3(),
            area: o.area as f32,
            gap: o.gap as f32,
            materials: [sa.vertices[sa.tris[t as usize][0] as usize].material(), sb.vertices[sb.tris[u as usize][0] as usize].material()],
            aligned: na.dot(nb) > 0.0,
        });
    }
}

pub fn touches(a: &Solid, b: &Solid, m: Option<&Mat4>, reach: f32) -> bool {
    let mut met = false;
    near_pairs(a, b, m, reach, |t, u| {
        let place = |p: Vec3| m.map_or(p, |m| m.transform_point3(p));
        let (ta, tb) = (a.tri(t).map(place), b.tri(u));
        if boxes_meet(box_of(&ta), box_of(&tb), reach) {
            let (wa, wb) = (wide(ta), wide(tb));
            met = geo::apart(&wa, &wb) < reach as f64 || crossing(&wa, &wb).is_some();
        }
        !met
    });
    met
}

/// All contacts at rest. Contacts inside a part that repeats another part are found once and copied.
pub fn at_rest(m: &Model, originals: &FxHashMap<u16, u16>) -> Vec<Contact> {
    let pairs = candidates(&m.solids, TOUCH, |a, b| a.part != b.part || originals[&a.part] == a.part);
    let mut found: Vec<Contact> = pairs.par_iter().with_max_len(8).filter_map(|&(a, b)| look(&m.solids, a, b)).collect();
    let mut first: FxHashMap<u16, u32> = FxHashMap::default();
    for (i, s) in m.solids.iter().enumerate() {
        first.entry(s.part).or_insert(i as u32);
    }
    let mut copies = Vec::new();
    for c in &found {
        let part = m.solids[c.a as usize].part;
        if part != m.solids[c.b as usize].part {
            continue;
        }
        for (&copy, _) in originals.iter().filter(|(&p, &o)| o == part && p != part) {
            let by = first[&copy] - first[&part];
            copies.push(Contact { a: c.a + by, b: c.b + by, ..Default::default() });
        }
    }
    found.extend(copies);
    found
}

/// The same questions within one solid: folds, doubled triangles and self-crossings.
pub fn within(s: &Solid) -> Contact {
    let mut c = Contact::default();
    own_pairs(s, GAP, |t, u| {
        let (wt, wu) = (s.tris[t as usize].map(|i| s.weld[i as usize]), s.tris[u as usize].map(|i| s.weld[i as usize]));
        let shared = wt.iter().filter(|w| wu.contains(w)).count();
        if shared == 1 || shared == 2 || !boxes_meet(box_of(&s.tri(t)), box_of(&s.tri(u)), GAP) {
            return;
        }
        compare(&mut c, (s, t), (s, u));
    });
    c
}
