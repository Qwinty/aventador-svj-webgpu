//! Rules that look at one solid at a time.
use crate::contact::{spots, within, Contact, Patch};
use crate::find::{Hit, Severity, Spot};
use crate::geo::{normal, wide};
use crate::smooth::rough;
use crate::model::{uv, EdgeFault, Model, Solid};
use glam::{Vec2, Vec3};
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use svj_core::dims;

const MM2: f32 = 1e6;
/// A z-fighting patch smaller than a few pixels at 3 m is not worth a line.
pub const PATCH_MIN: f32 = 4e-6;
/// Two materials flickering over more than this cannot be missed.
const PATCH_BAD: f32 = 5e-5;

pub fn hit(rule: &'static str, severity: Severity, solids: Vec<u32>, at: Vec3, what: String) -> Hit {
    Hit { rule, severity, solids, what, spots: Vec::new(), size: 0.0, weight: 0.0, pose: String::new(), at, allowed: None }
}

/// Evenly picked, at most `n`.
pub fn pick<T: Clone>(all: &[T], n: usize) -> Vec<T> {
    let step = all.len().div_ceil(n).max(1);
    all.iter().step_by(step).cloned().collect()
}

pub fn run(m: &Model) -> Vec<Hit> {
    // Copies share every defect of their shape except those of place.
    let mut copies: FxHashMap<u64, Vec<u32>> = FxHashMap::default();
    for (i, s) in m.solids.iter().enumerate() {
        copies.entry(s.shape).or_default().push(i as u32);
    }
    let folded: FxHashMap<u64, Contact> = copies.par_iter().map(|(&k, own)| (k, within(&m.solids[own[0] as usize]))).collect();
    m.solids
        .par_iter()
        .enumerate()
        .flat_map_iter(|(i, s)| {
            let i = i as u32;
            let mut out = Vec::new();
            values(i, s, &mut out);
            edges(i, s, &mut out);
            normals(i, s, &mut out);
            texture(i, s, &mut out);
            back(i, s, &mut out);
            if copies[&s.shape][0] == i {
                let n = copies[&s.shape].len();
                own_overlap(i, s, &folded[&s.shape], n, &mut out);
            }
            out
        })
        .collect()
}

fn values(i: u32, s: &Solid, out: &mut Vec<Hit>) {
    if let Some(v) = s.vertices.iter().find(|v| !v.pos().is_finite() || !uv(v).is_finite()) {
        out.push(hit("bad-value", Severity::Error, vec![i], Vec3::ZERO, format!("position {:?}, uv {:?}", v.position, v.uv)));
        return;
    }
    let (lo, hi) = (Vec3::new(-0.5 * dims::WIDTH_MIRRORS, -0.05, dims::TAIL_Z), Vec3::new(0.5 * dims::WIDTH_MIRRORS, 1.45, dims::NOSE_Z));
    let beyond = (lo - s.lo).max(s.hi - hi).max_element();
    if beyond > 0.02 {
        let mut h = hit("out-of-range", Severity::Error, vec![i], s.centre(), format!("reaches {:.0} mm beyond the car's outline", beyond * 1e3));
        (h.size, h.weight) = (s.diagonal(), 1e4 * beyond);
        out.push(h);
    }
    let empty = s.tris.iter().filter(|t| normal(&wide(t.map(|v| s.p(v)))).length() < 2e-12).count();
    if empty > 0 {
        let mut h = hit("zero-area", Severity::Note, vec![i], s.centre(), format!("{empty} of {} triangles have no area", s.tris.len()));
        h.weight = empty as f32;
        out.push(h);
    }
}

fn edges(i: u32, s: &Solid, out: &mut Vec<Hit>) {
    if s.closed && s.volume < -1e-13 {
        let mut h = hit("inside-out", Severity::Error, vec![i], s.centre(), format!("closed solid with negative volume {:.1} mm³", s.volume * 1e9));
        (h.size, h.weight) = (s.diagonal(), s.area * MM2);
        out.push(h);
    }
    for (kind, rule, severity, text) in [
        (EdgeFault::Turned, "winding", if see_through(s) { Severity::Error } else { Severity::Warning }, "edges where neighbouring triangles face opposite ways"),
        (EdgeFault::Crowded, "non-manifold", Severity::Warning, "edges shared by more than two triangles"),
    ] {
        let own: Vec<_> = s.faults.iter().filter(|f| f.0 == kind).collect();
        if own.is_empty() {
            continue;
        }
        let length: f32 = own.iter().map(|f| s.p(f.1).distance(s.p(f.2))).sum();
        let severity = if lettering(s) || kind == EdgeFault::Crowded && length < 0.02 { Severity::Note } else { severity };
        let mut h = hit(rule, severity, vec![i], s.centre(), format!("{} {text}, {:.1} mm in total", own.len(), length * 1e3));
        h.spots = pick(&own, 8)
            .iter()
            .map(|f| Spot { at: (s.p(f.1) + s.p(f.2)) * 0.5, out: normal(&wide(s.tri(f.3))).normalize_or(glam::DVec3::Y).as_vec3(), two_sided: true })
            .collect();
        (h.size, h.weight) = (s.diagonal().min(length), length * 1e3);
        out.push(h);
    }
}

/// The renderer turns normals towards the viewer, so only glass shows which side is which.
fn see_through(s: &Solid) -> bool {
    let name = s.material_name();
    (name.contains("glass") || name.contains("lens")) && !["mirror_glass", "projector_lens"].contains(&name)
}

/// Strokes of letters overlap by design: a cut or a shared edge inside a letter is no defect.
pub fn lettering(s: &Solid) -> bool {
    let ink = ["tire_lettering", "plaque_ink", "caliper_logo", "badge_black_enamel", "badge_gold", "backlit_legend"];
    ink.contains(&s.material_name()) || (s.material_name() == "plaque_silver" && s.diagonal() < 0.06)
}

/// Shading normals more than this away from the face look wrong at any tessellation in use.
const SKEWED: f32 = 0.26; // cos 75°

fn normals(i: u32, s: &Solid, out: &mut Vec<Hit>) {
    let (mut inverted, mut skewed) = (Vec::new(), Vec::new());
    for t in 0..s.tris.len() as u32 {
        let n = normal(&wide(s.tri(t)));
        let area = n.length() as f32 * 0.5;
        if area < 1e-10 {
            continue;
        }
        let n = n.normalize().as_vec3();
        let own = s.tris[t as usize].map(|v| s.vertices[v as usize].n());
        let spot = (Spot { at: centre(&s.tri(t)), out: n, two_sided: false }, area);
        // All three wrong: wound against its normals, but it still shades evenly.
        if own.iter().all(|v| v.dot(n) < -SKEWED) {
            inverted.push(spot);
        } else if own.iter().any(|v| v.dot(n) < SKEWED) {
            skewed.push(spot);
        }
    }
    for (rule, severity, text, mut list) in [
        ("inverted-normal", if see_through(s) { Severity::Error } else { Severity::Warning }, "triangles are wound against their normals", inverted),
        ("skewed-normal", if rough(s) { Severity::Note } else { Severity::Warning }, "shading normal is over 75° off the face", skewed),
    ] {
        let area: f32 = list.iter().map(|x| x.1).sum();
        if area < 1e-6 {
            continue;
        }
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut h = hit(rule, severity, vec![i], s.centre(), format!("{text} on {} triangles, {:.1} mm²", list.len(), area * MM2));
        h.spots = list.iter().take(8).map(|x| x.0).collect();
        (h.size, h.weight) = (area.sqrt(), area * MM2);
        out.push(h);
    }
}

pub fn centre(t: &[Vec3; 3]) -> Vec3 {
    (t[0] + t[1] + t[2]) / 3.0
}

/// How a material uses the surface coordinates (`bsdf_materials.wgsl`).
#[derive(Clone, Copy, PartialEq)]
enum Needs {
    Nothing,
    /// Brushing direction and a stretched pattern.
    Direction,
    /// A pattern with a real size: weave, braid.
    Weave,
}

fn needs(material: u32) -> Needs {
    match svj_core::MaterialId::ALL[material as usize].1 {
        "carbon_twill_gloss" | "carbon_twill_satin" | "monocoque_carbon_matte" | "hose_braided" | "carbon_ceramic_rotor" => Needs::Weave,
        "wheel_barrel_dark" | "center_lock_anodized" | "rotor_hat_anodized" | "aluminum_machined" | "titanium_raw" | "titanium_heat_blued" | "anodized_red"
        | "anodized_blue" | "anodized_gold" | "plaque_silver" | "brake_diode" | "start_cover_red" => Needs::Direction,
        _ => Needs::Nothing,
    }
}

fn texture(i: u32, s: &Solid, out: &mut Vec<Hit>) {
    let mut faults: [Vec<(Spot, f32)>; 3] = Default::default();
    let mut worst = 1.0f32;
    for t in 0..s.tris.len() as u32 {
        let ids = s.tris[t as usize];
        let need = needs(s.vertices[ids[0] as usize].material());
        if need == Needs::Nothing {
            continue;
        }
        let p = s.tri(t);
        let n = normal(&wide(p));
        let area = n.length() as f32 * 0.5;
        if area < 1e-9 {
            continue;
        }
        let v = ids.map(|k| s.vertices[k as usize]);
        let spot = (Spot { at: centre(&p), out: n.normalize().as_vec3(), two_sided: false }, area);
        // The shader averages the three tangents and flattens them onto the surface.
        let sum = v.iter().map(|x| x.t()).sum::<Vec3>() / 3.0;
        let flat = v.iter().map(|x| x.t() - x.n() * x.t().dot(x.n())).fold(f32::MAX, |a, x| a.min(x.length()));
        if sum.length() < 0.35 || flat < 0.2 {
            faults[0].push(spot);
        }
        if need != Needs::Weave {
            continue;
        }
        let (du, dv) = stretch(p, v.map(|x| uv(&x)));
        if !(1e-3..1e3).contains(&du) || !(1e-3..1e3).contains(&dv) {
            faults[1].push(spot);
        } else if dv < 0.3 || du > 3.3 {
            worst = if du > 1.0 / dv { worst.max(du) } else { worst.max(1.0 / dv) };
            faults[2].push(spot);
        }
    }
    let texts = ["bad-tangent", "collapsed-uv", "stretched-uv"];
    for (k, mut list) in faults.into_iter().enumerate() {
        let area: f32 = list.iter().map(|x| x.1).sum();
        if area < 2e-5 || area < 0.01 * s.area {
            continue;
        }
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
        let share = area / s.area * 100.0;
        let what = match k {
            0 => format!("tangents cancel or stand on the surface over {:.0} mm² ({share:.0}% of the solid)", area * MM2),
            1 => format!("texture coordinates have no area over {:.0} mm² ({share:.0}% of the solid)", area * MM2),
            _ => format!("weave is up to {worst:.1} times too large or too small over {:.0} mm² ({share:.0}% of the solid)", area * MM2),
        };
        let mut h = hit(texts[k], Severity::Warning, vec![i], s.centre(), what);
        h.spots = list.iter().take(8).map(|x| x.0).collect();
        (h.size, h.weight) = (area.sqrt(), area * MM2);
        out.push(h);
    }
}

/// Largest and smallest change of texture coordinates per metre of surface.
fn stretch(p: [Vec3; 3], q: [Vec2; 3]) -> (f32, f32) {
    let (e1, e2) = (p[1] - p[0], p[2] - p[0]);
    let x = e1.normalize();
    let y = e1.cross(e2).cross(e1).normalize();
    let (a, b, c) = (e1.length(), e2.dot(x), e2.dot(y));
    let (f1, f2) = (q[1] - q[0], q[2] - q[0]);
    // Jacobian duv/dxy.
    let gx = f1 / a;
    let gy = (f2 - gx * b) / c;
    let (e, f, g) = (gx.length_squared(), gx.dot(gy), gy.length_squared());
    let root = ((e - g) * (e - g) + 4.0 * f * f).max(0.0).sqrt();
    (((e + g + root) * 0.5).max(0.0).sqrt(), ((e + g - root) * 0.5).max(0.0).sqrt())
}

/// Hollow: the back of an open surface can be seen. Closed solids never show theirs.
fn back(i: u32, s: &Solid, out: &mut Vec<Hit>) {
    if s.closed {
        return;
    }
    let mut own: Vec<(u32, f32)> = (0..s.tris.len() as u32).map(|t| (t, normal(&wide(s.tri(t))).length() as f32 * 0.5)).filter(|x| x.1 > 0.0).collect();
    let total: f32 = own.iter().map(|x| x.1).sum();
    // A flat or gently bent sheet has two good sides; a cup or a tube with an open end has an inside.
    let facing = (0..s.tris.len() as u32).map(|t| normal(&wide(s.tri(t)))).sum::<glam::DVec3>().length() as f32 * 0.5;
    if total < 1e-6 || facing > 0.7 * total {
        return;
    }
    // Area-weighted picks.
    own.sort_unstable_by_key(|x| x.0);
    const N: usize = 24;
    let (mut spots, mut sum, mut k) = (Vec::with_capacity(N), 0.0, 0);
    for (t, a) in own {
        sum += a;
        while k < N && sum >= (k as f32 + 0.5) / N as f32 * total {
            let p = s.tri(t);
            spots.push(Spot { at: centre(&p), out: -normal(&wide(p)).normalize().as_vec3(), two_sided: false });
            k += 1;
        }
    }
    let mut h = hit("hollow", Severity::Warning, vec![i], s.centre(), format!("open shell of {:.0} mm² shows its back", total * MM2));
    h.spots = spots;
    (h.size, h.weight) = (s.diagonal(), total * MM2);
    out.push(h);
}

pub fn fight(patches: &[Patch], solids: Vec<u32>) -> Option<Hit> {
    let area: f32 = patches.iter().map(|p| p.area).sum();
    if area < PATCH_MIN {
        return None;
    }
    let mut list = patches.to_vec();
    list.sort_by(|a, b| b.area.total_cmp(&a.area));
    let big = list[0];
    let differ = list.iter().filter(|p| p.materials[0] != p.materials[1]).map(|p| p.area).sum::<f32>() > 0.3 * area;
    let gap = list.iter().map(|p| p.gap).fold(0.0, f32::max);
    let same = if differ { "two materials" } else if big.aligned { "one material" } else { "one material, facing opposite ways" };
    let what = format!("{:.1} mm² of surface lie within {:.0} µm of each other, {same}", area * MM2, (gap * 1e6).max(1.0));
    // One material against itself looks the same whichever wins, apart from the grain.
    let severity = if differ && area > PATCH_BAD { Severity::Error } else { Severity::Warning };
    let mut h = hit("z-fight", severity, solids, big.at, what);
    let (lo, hi) = list.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(p.at), h.max(p.at)));
    h.spots = pick(&list, 16).iter().map(|p| Spot { at: p.at, out: p.normal, two_sided: true }).collect();
    (h.size, h.weight) = (lo.distance(hi).max(big.area.sqrt()), area * MM2 * if differ { 1.0 } else { 0.3 });
    Some(h)
}

fn own_overlap(i: u32, s: &Solid, c: &Contact, copies: usize, out: &mut Vec<Hit>) {
    let times = if copies > 1 { format!(" (×{copies} copies)") } else { String::new() };
    if let Some(mut h) = fight(&c.patches, vec![i]) {
        h.what = format!("surface doubles back on itself: {}{times}", h.what);
        if lettering(s) {
            h.severity = Severity::Note;
        }
        out.push(h);
    }
    let length = c.length();
    if length > 1e-3 {
        let severity = if lettering(s) { Severity::Note } else { Severity::Warning };
        let mut h = hit("self-crossing", severity, vec![i], s.centre(), format!("surface cuts through itself along {:.1} mm{times}", length * 1e3));
        h.spots = spots(&c.crossings, 16);
        (h.size, h.weight) = (c.bounds().0.distance(c.bounds().1), length * 1e3);
        out.push(h);
    }
}
