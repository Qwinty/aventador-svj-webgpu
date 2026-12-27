//! Solids of different parts that run into each other, at rest and through every motion the
//! simulation makes.
use crate::contact::{spots, Contact, Line};
use crate::find::{Hit, Severity, Spot};
use crate::geo::{boxes_meet, closest, crossing, moved_box, near_pairs, wide};
use crate::model::{family, Model, Solid};
use crate::surface::{hit, pick};
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use svj_core::{AudioStateSnapshot, ControlState};
use svj_preview::set_pose_keys;
use svj_sim::{compute_pose, rest_pose, Pose};

pub struct Case {
    /// `svj-preview --pose` argument.
    pub keys: String,
    pub pose: Pose,
}

/// Ranges: front wheels ±0.55 rad (`svj-sim` tests), wheel travel ±35 mm (`svj-audio` clamps it
/// there), every opening 0..1, two crank turns. Engine roll stays within −0.02 rad as the crank
/// speeds up and +0.012 as it slows down (`svj-audio` `body_motion`).
pub fn cases() -> Vec<Case> {
    let mut keys: Vec<String> = Vec::new();
    // Wheel angles follow the golden ratio so that spokes, tread and discs meet every phase.
    let mut n = 0;
    let mut wheel = || {
        n += 1;
        (n as f32 * 0.618034).fract() * std::f32::consts::TAU
    };
    for steer in [-0.55, -0.35, -0.15, 0.0, 0.15, 0.35, 0.55] {
        for travel in [-0.035, -0.018, 0.0, 0.018, 0.035] {
            keys.push(format!("steer={steer},travel={travel},wheel={:.3}", wheel()));
        }
    }
    for steer in [-0.55, 0.0, 0.55] {
        for lean in [-0.035, 0.035] {
            keys.push(format!("steer={steer},lean={lean},wheel={:.3}", wheel()));
            keys.push(format!("steer={steer},dive={lean},speed=200,wheel={:.3}", wheel()));
        }
        keys.push(format!("steer={steer},lift=1,wheel={:.3}", wheel()));
    }
    for k in 1..=8 {
        let v = k as f32 / 8.0;
        for name in ["door", "deck", "hood"] {
            keys.push(format!("{name}={v}"));
        }
        if k % 2 == 0 {
            for name in ["ala", "intake", "cover", "throttle", "button"] {
                keys.push(format!("{name}={v}"));
            }
        }
    }
    for k in 0..48 {
        // Uneven steps: gears meet at many phases of the tooth pitch, pistons and valves every 15°.
        let theta = k as f32 / 48.0 * 4.0 * std::f32::consts::PI + 0.013 * (k % 7) as f32;
        keys.push(format!("theta={theta:.4},wheel={:.4},gear={}", k as f32 * 0.217, k % 9 - 1));
    }
    for gear in 1..=7 {
        // Sleeves on their way: at the rings, and half over the dogs.
        keys.push(format!("theta={gear},wheel={},gear={gear},to={},shift={}", gear as f32 * 0.31, gear % 7 + 1, [0.42, 0.6][gear % 2]));
    }
    for roll in [-0.03, -0.015, 0.015] {
        keys.push(format!("roll={roll}"));
    }
    keys.into_iter()
        .map(|keys| {
            let (mut c, mut s) = (ControlState::default(), AudioStateSnapshot::default());
            set_pose_keys(&keys, &mut c, &mut s);
            let mut pose = rest_pose();
            compute_pose(&c, &s, &mut pose);
            Case { keys, pose }
        })
        .collect()
}

/// How `a` moves as seen from `b`.
fn relative(pose: &Pose, a: u16, b: u16) -> Mat4 {
    pose[b as usize].inverse() * pose[a as usize]
}

/// Largest shift of `p`, fixed to `a`, against `b`.
fn slip(cases: &[Case], a: u16, b: u16, p: Vec3) -> f32 {
    cases.iter().map(|c| relative(&c.pose, a, b).transform_point3(p).distance(p)).fold(0.0, f32::max)
}

fn still(m: &Mat4) -> bool {
    m.abs_diff_eq(Mat4::IDENTITY, 2e-5)
}

fn rigid(cases: &[Case], a: u16, b: u16) -> bool {
    a == b || cases.iter().all(|c| still(&relative(&c.pose, a, b)))
}

/// What enters through a flat face crosses it in one plane and lies deeper than that plane.
fn deeper((lo, hi): (Vec3, Vec3)) -> (Vec3, Vec3) {
    let grow = Vec3::splat(0.5 * lo.distance(hi));
    (lo - grow, hi + grow)
}

pub struct Bite {
    /// Deepest point of one solid under the other's surface.
    pub depth: f32,
    pub at: Vec3,
    /// Shared volume, m³, when both solids are closed.
    pub volume: f32,
}

/// `m` maps `a` into the space of `b`; `around` is the box to search there.
pub fn bite(a: &Solid, b: &Solid, m: &Mat4, around: (Vec3, Vec3)) -> Bite {
    let back = m.inverse();
    let mut best = Bite { depth: 0.0, at: (around.0 + around.1) * 0.5, volume: 0.0 };
    for (own, other, to_other, to_b) in [(a, b, *m, *m), (b, a, back, Mat4::IDENTITY)] {
        let points: Vec<Vec3> = own
            .tris
            .iter()
            .flat_map(|t| {
                let [p, q, r] = t.map(|i| own.p(i));
                // Corners and edge middles: long triangles can dip in between their corners.
                [p, (p + q) * 0.5, (q + r) * 0.5, (r + p) * 0.5]
            })
            .filter(|&p| {
                let w = to_b.transform_point3(p);
                boxes_meet((w, w), around, 1e-3)
            })
            .collect();
        for p in pick(&points, 1500) {
            let q = to_other.transform_point3(p);
            if let Some(n) = closest(other, q, 0.2).filter(|n| n.behind && n.distance as f32 > best.depth) {
                best.depth = n.distance as f32;
                best.at = to_b.transform_point3(p);
            }
        }
    }
    if a.closed && b.closed {
        let (la, ha) = moved_box(m, a.lo, a.hi);
        let (lo, hi) = (la.max(b.lo), ha.min(b.hi));
        const N: usize = 1500;
        let size = (hi - lo).max(Vec3::ZERO);
        let inside = (0..N)
            .filter(|&i| {
                // R3 low-discrepancy points.
                let p = lo + size * (Vec3::new(0.819_172_5, 0.671_043_6, 0.549_700_5) * (i as f32 + 0.5)).fract();
                closest(b, p, 0.2).is_some_and(|n| n.behind) && closest(a, back.transform_point3(p), 0.2).is_some_and(|n| n.behind)
            })
            .count();
        best.volume = inside as f32 / N as f32 * size.element_product();
    }
    best
}

/// Contacts that are there on purpose. Every line needs its reason.
struct Allow {
    /// Part and material on either side; an empty string stands for anything.
    one: (&'static str, &'static str),
    other: (&'static str, &'static str),
    /// Deeper than this it is reported all the same.
    depth: f32,
    why: &'static str,
}
const LINER: &str = "the edge of a shut panel dips into the black liner behind its gap";
const SEAL: &str = "a shut panel presses into its rubber seal";
const ALLOWED: &[Allow] = &[
    Allow { one: ("", "hose_rubber"), other: ("", ""), depth: 0.0015, why: "a rubber boot or hose gives way" },
    Allow { one: ("WheelSpin", ""), other: ("Upright", "tire_sidewall"), depth: f32::MAX, why: "the still bulge over the footprint lies on the turning tyre and is tucked under the rim" },
    Allow { one: ("PaddleDown", ""), other: ("InteriorStatic", "interior_plastic"), depth: 0.007, why: "a shift paddle dips into the slot of its column" },
    Allow { one: ("DoorL", ""), other: ("", "matte_black_cavity"), depth: 0.006, why: LINER },
    Allow { one: ("FrontHood", ""), other: ("", "matte_black_cavity"), depth: 0.006, why: LINER },
    Allow { one: ("EngineDeck", ""), other: ("", "matte_black_cavity"), depth: 0.006, why: LINER },
    Allow { one: ("DoorL", ""), other: ("", "rubber_seal"), depth: 0.006, why: SEAL },
    Allow { one: ("FrontHood", ""), other: ("", "rubber_seal"), depth: 0.006, why: SEAL },
    Allow { one: ("EngineDeck", ""), other: ("", "rubber_seal"), depth: 0.006, why: SEAL },
];

pub fn allowed(a: &Solid, b: &Solid, depth: f32) -> Option<&'static str> {
    let is = |s: &Solid, (part, material): (&str, &str)| (part.is_empty() || family(s.part) == part) && (material.is_empty() || s.material_name() == material);
    ALLOWED.iter().find(|r| depth <= r.depth && ((is(a, r.one) && is(b, r.other)) || (is(b, r.one) && is(a, r.other)))).map(|r| r.why)
}

/// Outer panels. What comes through them from another group shows, however shallow its seat.
fn skin(s: &Solid) -> bool {
    s.group == svj_geom::BuildGroup::Body && ["body_paint", "window_glass", "window_glass_tinted", "door_glass", "carbon_twill_gloss"].contains(&s.material_name())
}

/// A joint: the place where both solids meet stays where it is while they turn against each other.
const JOINT_SLIP: f32 = 0.002;
/// Deeper than this inside a neighbour of the same assembly is no longer a seat.
const SEAT: f32 = 0.010;
/// Contact shallower than this is tessellation, not collision.
const GRAZE: f32 = 0.15e-3;

pub fn run(m: &Model, contacts: &[Contact], cases: &[Case]) -> Vec<Hit> {
    let joints: Vec<(u64, Option<Hit>)> = contacts
        .par_iter()
        .filter(|c| !c.crossings.is_empty() && m.solids[c.a as usize].part != m.solids[c.b as usize].part)
        .map(|c| {
            let (a, b) = (&m.solids[c.a as usize], &m.solids[c.b as usize]);
            let around = c.bounds();
            let middle = (around.0 + around.1) * 0.5;
            let key = pair_key(c.a, c.b);
            let rigid = rigid(cases, a.part, b.part);
            // How far a bolt goes into its hole is nobody's business: fixed parts count at the surface.
            let b_ = bite(a, b, &Mat4::IDENTITY, if rigid { around } else { deeper(around) });
            let slip = if rigid { 0.0 } else { slip(cases, a.part, b.part, middle) };
            let why = allowed(a, b, b_.depth).or(if b_.depth < GRAZE {
                Some("contact shallower than the tessellation")
            } else if rigid && b_.depth < SEAT {
                Some("seated in a part that never moves against it")
            } else if !rigid && slip < JOINT_SLIP {
                Some("joint: the shared place stays put while the parts turn")
            } else {
                None
            });
            let how = if rigid { "fixed parts".to_string() } else { format!("moving parts, {:.0} mm of sliding at the spot", slip * 1e3) };
            let mut h = clash(&[c.a, c.b], &b_, around, &how, String::new(), Mat4::IDENTITY);
            h.spots = spots(&c.crossings, 16);
            h.rule = "penetration";
            h.allowed = why;
            // A joint modelled off its centre: wrong, but it moves by a fraction of its size.
            if rigid || slip < 0.12 * around.0.distance(around.1) {
                h.severity = Severity::Warning;
            }
            if why.is_some() {
                h.severity = Severity::Note;
            }
            if h.severity != Severity::Error && a.group != b.group && (skin(a) || skin(b)) {
                h.rule = "pokes-out";
                h.severity = Severity::Warning;
                h.allowed = None;
            }
            (key, Some(h))
        })
        .collect();
    let at_rest: FxHashMap<u64, ()> = joints.iter().map(|j| (j.0, ())).collect();
    let mut hits: Vec<Hit> = joints.into_iter().filter_map(|j| j.1).collect();
    hits.extend(sweep(m, cases, &at_rest));
    hits
}

fn pair_key(a: u32, b: u32) -> u64 {
    (a.min(b) as u64) << 32 | a.max(b) as u64
}

fn clash(solids: &[u32], b: &Bite, around: (Vec3, Vec3), how: &str, pose: String, to_world: Mat4) -> Hit {
    let at = to_world.transform_point3(b.at);
    let volume = if b.volume > 0.0 { format!(", {:.2} cm³ shared", b.volume * 1e6) } else { String::new() };
    let what = format!("{:.1} mm deep{volume}; {how}", b.depth * 1e3);
    let mut h = hit("collision", Severity::Error, solids.to_vec(), at, what);
    let size = around.0.distance(around.1);
    h.pose = pose;
    (h.size, h.weight) = (size, b.depth * 1e3 * size.max(1e-3) * 1e3);
    h
}

struct Part {
    id: u16,
    solids: std::ops::Range<u32>,
    lo: Vec3,
    hi: Vec3,
}

struct Meeting {
    a: u32,
    b: u32,
    case: usize,
    lines: Contact,
}

fn sweep(m: &Model, cases: &[Case], at_rest: &FxHashMap<u64, ()>) -> Vec<Hit> {
    let mut parts = Vec::new();
    let mut first = 0;
    for own in m.solids.chunk_by(|a, b| a.part == b.part) {
        let (lo, hi) = own.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), s| (l.min(s.lo), h.max(s.hi)));
        parts.push(Part { id: own[0].part, solids: first..first + own.len() as u32, lo, hi });
        first += own.len() as u32;
    }
    let pairs: Vec<(usize, usize)> = (0..parts.len()).flat_map(|i| (i + 1..parts.len()).map(move |j| (i, j))).collect();
    let meetings: Vec<Meeting> = (0..cases.len())
        .into_par_iter()
        .flat_map(|k| pairs.par_iter().map(move |&p| (k, p)))
        .flat_map_iter(|(k, (i, j))| {
            let (p, q) = (&parts[i], &parts[j]);
            let rel = relative(&cases[k].pose, p.id, q.id);
            let mut out = Vec::new();
            let whole = moved_box(&rel, p.lo, p.hi);
            if still(&rel) || !boxes_meet(whole, (q.lo, q.hi), 0.0) {
                return out;
            }
            let near: Vec<u32> = q.solids.clone().filter(|&b| boxes_meet(whole, (m.solids[b as usize].lo, m.solids[b as usize].hi), 0.0)).collect();
            for a in p.solids.clone() {
                let sa = &m.solids[a as usize];
                let ba = moved_box(&rel, sa.lo, sa.hi);
                if !boxes_meet(ba, (q.lo, q.hi), 0.0) {
                    continue;
                }
                for &b in &near {
                    let sb = &m.solids[b as usize];
                    if at_rest.contains_key(&pair_key(a, b)) || !boxes_meet(ba, (sb.lo, sb.hi), 0.0) {
                        continue;
                    }
                    let mut lines = Contact::default();
                    near_pairs(sa, sb, Some(&rel), 0.0, |t, u| {
                        let ta = sa.tri(t).map(|p| rel.transform_point3(p));
                        if let Some(s) = crossing(&wide(ta), &wide(sb.tri(u))) {
                            lines.crossings.push(Line::new(s));
                        }
                        true
                    });
                    if !lines.crossings.is_empty() {
                        out.push(Meeting { a, b, case: k, lines });
                    }
                }
            }
            out
        })
        .collect();

    let mut by_pair: FxHashMap<u64, Vec<Meeting>> = FxHashMap::default();
    for x in meetings {
        by_pair.entry(pair_key(x.a, x.b)).or_default().push(x);
    }
    by_pair
        .into_par_iter()
        .map(|(_, mut own)| {
            own.sort_by(|x, y| y.lines.length().total_cmp(&x.lines.length()).then(x.case.cmp(&y.case)));
            let count = own.len();
            let (a, b) = (&m.solids[own[0].a as usize], &m.solids[own[0].b as usize]);
            // The longest contact lines are where the deepest bite is; measure a few of them.
            let (x, deepest) = own
                .iter()
                .take(4)
                .map(|x| (x, bite(a, b, &relative(&cases[x.case].pose, a.part, b.part), deeper(x.lines.bounds()))))
                .max_by(|p, q| p.1.depth.total_cmp(&q.1.depth))
                .unwrap();
            let case = &cases[x.case];
            let mut h = clash(&[x.a, x.b], &deepest, x.lines.bounds(), &format!("in {count} of {} poses, worst here", cases.len()), case.keys.clone(), case.pose[b.part as usize]);
            let place = case.pose[b.part as usize];
            h.spots = spots(&x.lines.crossings, 16)
                .iter()
                .map(|s| Spot { at: place.transform_point3(s.at), out: place.transform_vector3(s.out), ..*s })
                .collect();
            h.allowed = allowed(a, b, deepest.depth).or((deepest.depth < GRAZE).then_some("contact shallower than the tessellation"));
            if h.allowed.is_some() {
                h.severity = Severity::Note;
            }
            h
        })
        .collect()
}
