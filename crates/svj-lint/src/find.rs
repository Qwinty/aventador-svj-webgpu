//! From raw hits to findings: how visible each one is, which ones share a cause, what to print.
use crate::model::{family, part_name, Model, Sets, Solid};
use crate::surface::lettering;
use crate::view::Exposure;
use glam::Vec3;
use rustc_hash::FxHashMap;
use serde::Serialize;
use svj_core::PartId;
use svj_geom::BuildGroup;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    /// Counted, never a reason to act on its own.
    Note,
}

/// Where a defect shows. `at` is on the surface, `out` points to where a viewer would stand.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: Vec3,
    pub out: Vec3,
    /// Both sides of the surface count.
    pub two_sided: bool,
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub rule: &'static str,
    pub severity: Severity,
    pub solids: Vec<u32>,
    pub what: String,
    /// Empty: visibility does not matter for this rule.
    pub spots: Vec<Spot>,
    /// Extent of the defect, metres.
    pub size: f32,
    /// Ranking weight, roughly visible square millimetres.
    pub weight: f32,
    /// `svj-preview --pose` argument; empty at rest.
    pub pose: String,
    pub at: Vec3,
    /// Why a deliberate contact was let through.
    pub allowed: Option<&'static str>,
}

#[derive(Serialize, Clone)]
pub struct Finding {
    pub rule: &'static str,
    pub severity: Severity,
    pub parts: Vec<String>,
    pub what: String,
    pub position: [f32; 3],
    pub size_mm: f32,
    /// `svj-preview --pose` argument; empty at rest.
    pub pose: String,
    /// outside, xray or hidden.
    pub seen: &'static str,
    /// Places with the same cause.
    pub count: usize,
    pub also_at: Vec<[f32; 3]>,
    pub score: f32,
    pub owner: String,
    pub command: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed: Option<&'static str>,
}

/// Rays that must get out, of 32, before a spot counts as visible.
const SEEN: f32 = 0.06;
/// Solids smaller than this are told apart by material only.
const SMALL: f32 = 0.020;
/// Collisions of two part families this near to each other, or mirrored, have one cause.
const NEAR: f32 = 0.08;

fn tag(s: &Solid) -> String {
    let id = if s.diagonal() < SMALL || lettering(s) { 0 } else { s.shape };
    format!("{}/{}/{id:x}", family(s.part), s.material)
}

fn round3(p: Vec3) -> [f32; 3] {
    p.to_array().map(|x| (x * 1e4).round() / 1e4)
}

struct Seen {
    hit: Hit,
    score: f32,
    from: &'static str,
    at: Vec3,
    out: Vec3,
}

fn see(mut hit: Hit, own: &[Exposure]) -> Seen {
    if own.is_empty() {
        return Seen { score: hit.weight, from: "outside", at: hit.at, out: Vec3::ZERO, hit };
    }
    let best = |f: fn(&Exposure) -> f32| (0..own.len()).max_by(|&a, &b| f(&own[a]).total_cmp(&f(&own[b]))).unwrap();
    let share = |f: fn(&Exposure) -> f32| own.iter().filter(|e| f(e) >= SEEN).count() as f32 / own.len() as f32;
    let (o, x) = (best(|e| e.outside), best(|e| e.xray));
    // Every casing is an open shell to the x-ray view, which shows it as glass.
    let glass = hit.rule == "hollow";
    let (from, share, at, out) = if own[o].outside >= SEEN {
        ("outside", share(|e| e.outside), hit.spots[o].at, own[o].towards)
    } else if own[x].xray >= SEEN && !glass {
        if hit.rule == "loose-end" {
            hit.severity = Severity::Warning;
        }
        ("xray", 0.3 * share(|e| e.xray), hit.spots[x].at, own[x].towards_xray)
    } else {
        hit.severity = Severity::Note;
        ("hidden", 1.0, hit.spots[0].at, hit.spots[0].out)
    };
    let score = hit.weight * share;
    if hit.rule == "pokes-out" && own.iter().all(|e| e.shut < SEEN) {
        hit.severity = Severity::Note;
    }
    // A crack through which some back shows is not worth a line.
    if glass && score < 40.0 {
        hit.severity = Severity::Note;
    }
    Seen { hit, score, from, at, out }
}

/// `looks` holds one exposure per spot, in order.
pub fn merge(m: &Model, hits: Vec<Hit>, looks: &[Exposure]) -> Vec<Finding> {
    let mut causes: FxHashMap<(&str, String, bool), Vec<Seen>> = FxHashMap::default();
    let mut next = 0;
    for h in hits {
        let own = &looks[next..next + h.spots.len()];
        next += h.spots.len();
        let s = see(h, own);
        let clash = ["collision", "penetration"].contains(&s.hit.rule);
        let mut key: Vec<String> = s.hit.solids.iter().map(|&i| &m.solids[i as usize]).map(|x| if clash { family(x.part).into() } else if s.hit.rule == "crack" { format!("{}/{}", family(x.part), x.material) } else { tag(x) }).collect();
        key.sort_unstable();
        // Hidden and let-through hits must not lend their numbers to visible ones.
        let quiet = s.hit.severity == Severity::Note;
        let rule = if clash { "clash" } else { s.hit.rule };
        causes.entry((rule, key.join("+") + s.hit.allowed.unwrap_or(""), quiet)).or_default().push(s);
    }
    let mut out: Vec<Finding> = causes
        .into_iter()
        .flat_map(|((rule, ..), same)| if rule == "clash" { neighbours(same) } else { vec![same] })
        .map(|same| finding(m, same))
        .collect();
    let place = |f: &Finding| (f.severity, f.seen == "hidden", -f.score);
    out.sort_by(|a, b| place(a).partial_cmp(&place(b)).unwrap().then(a.rule.cmp(b.rule)).then(a.position[0].total_cmp(&b.position[0])));
    out
}

fn neighbours(same: Vec<Seen>) -> Vec<Vec<Seen>> {
    let mut sets = Sets::new(same.len());
    let fold = |p: Vec3| Vec3::new(p.x.abs(), p.y, p.z);
    for i in 0..same.len() {
        for j in 0..i {
            if fold(same[i].at).distance(fold(same[j].at)) < NEAR {
                sets.join(i as u32, j as u32);
            }
        }
    }
    let mut out: FxHashMap<u32, Vec<Seen>> = FxHashMap::default();
    for (i, s) in same.into_iter().enumerate() {
        out.entry(sets.find(i as u32)).or_default().push(s);
    }
    out.into_values().collect()
}

fn finding(m: &Model, mut same: Vec<Seen>) -> Finding {
    same.sort_by(|a, b| a.hit.severity.cmp(&b.hit.severity).then(b.score.total_cmp(&a.score)).then(a.at.x.total_cmp(&b.at.x)));
    let Seen { hit: h, score, from, at, out } = &same[0];
    let solids: Vec<&Solid> = h.solids.iter().map(|&i| &m.solids[i as usize]).collect();
    let mut parts: Vec<String> = solids.iter().map(|s| s.label()).collect();
    parts.dedup();
    let mut owners: Vec<&str> = solids.iter().map(|s| owner(s)).collect();
    owners.dedup();
    let mut f = Finding {
        rule: h.rule,
        severity: h.severity,
        parts,
        what: h.what.clone(),
        position: round3(*at),
        size_mm: (h.size * 1e4).round() / 10.0,
        pose: h.pose.clone(),
        seen: from,
        count: same.len(),
        also_at: same[1..].iter().take(7).map(|x| round3(x.at)).collect(),
        score: (score * 10.0).round() / 10.0,
        owner: owners.join(", "),
        command: String::new(),
        image: None,
        allowed: h.allowed,
    };
    f.command = command(&f, &solids, *out);
    f
}

/// A close look with the spot in the middle of the picture.
fn command(f: &Finding, solids: &[&Solid], out: Vec3) -> String {
    let mut groups: Vec<&str> = solids.iter().map(|s| BuildGroup::ALL[s.group as usize].1).collect();
    groups.sort_unstable();
    groups.dedup();
    let at = Vec3::from(f.position);
    let small = solids.iter().map(|s| s.diagonal()).fold(f32::MAX, f32::min);
    let reach = (f.size_mm * 2.5e-3).max(small.min(0.10)).clamp(0.015, 0.5);
    let from = out.try_normalize().unwrap_or(Vec3::new(0.55, 0.45, if at.z > 0.0 { 0.7 } else { -0.7 }).normalize());
    let from = if from.y.abs() > 0.99 { (from + Vec3::X * 0.2).normalize() } else { from };
    // With a 20° lens the picture is about a third of the distance high.
    let eye = at + from * reach / 0.35;
    let list = |p: Vec3| format!("{:.4},{:.4},{:.4}", p.x, p.y, p.z);
    let mut c = format!("svj-preview render --groups {} --eye {} --target {} --fov 20 --light fast", groups.join(","), list(eye), list(at));
    if !f.pose.is_empty() {
        c += &format!(" --pose {}", f.pose);
    }
    if f.seen != "outside" {
        let mut only: Vec<&str> = solids.iter().map(|s| PartId(s.part).info().0).collect();
        only.sort_unstable();
        only.dedup();
        c += &format!(" --only {}", only.join(","));
    }
    if f.rule == "z-fight" {
        c += " --mode material";
    }
    c
}

/// The file whose worker fixes it, under `crates/svj-geom/src/`.
pub fn owner(s: &Solid) -> &'static str {
    let name = part_name(s.part);
    match s.group {
        BuildGroup::TestRig => "test_rig.rs",
        BuildGroup::Wheels => match s.material_name() {
            n if n.starts_with("tire") => "wheels/tyre.rs",
            n if n.starts_with("badge") || n.starts_with("center_lock") => "wheels/centre_lock.rs",
            _ => "wheels/rim.rs",
        },
        BuildGroup::Brakes => "brakes.rs",
        BuildGroup::Suspension => "suspension.rs",
        BuildGroup::Body => "body/",
        BuildGroup::EngineBay => match name.as_str() {
            n if n.starts_with("Exhaust") => "engine_bay/exhaust.rs",
            "EngineBayTrim" | "BayLiner" => "engine_bay/trim.rs",
            "EngineCasing" => "engine_bay/{block,heads}.rs",
            n if n.starts_with("Accessory") => "engine_bay/ancillaries.rs",
            _ => "engine_bay/{plenum,ancillaries,brace}.rs",
        },
        BuildGroup::Monocoque => "monocoque.rs",
        BuildGroup::Cutaway | BuildGroup::Internals => match name.as_str() {
            n if n.starts_with("Gear") || n.starts_with("Shift") || n.starts_with("Clutch") || n.starts_with("Reverse") => "cutaway/gearbox.rs",
            n if n.starts_with("Cam") || n.contains("Valves") || n.contains("Followers") || n.starts_with("Timing") => "cutaway/valvetrain.rs",
            n if n == "PropShaft" || n.starts_with("Haldex") || n.starts_with("Front") || n.starts_with("Rear") => "cutaway/driveline.rs",
            "EngineInternalStatic" => "cutaway/{crank_train,valvetrain}.rs",
            _ => "cutaway/crank_train.rs",
        },
        BuildGroup::Cockpit => "cockpit.rs",
    }
}
