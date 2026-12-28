//! Rules about where solids are: attached to something, above the floor, mirrored left to right.
use crate::contact::{touches, Contact, TOUCH};
use crate::find::{Hit, Severity, Spot};
use crate::geo::{boxes_meet, closest};
use crate::model::{family, part_name, Model, Sets, Solid};
use crate::motion::Case;
use crate::surface::{hit, lettering, pick};
use glam::Vec3;
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use svj_core::PartId;

/// Pieces that touch nothing. In every part the biggest connected piece is taken to be held by the
/// car, whatever else is loaded.
pub fn floating(m: &Model, contacts: &[Contact]) -> Vec<Hit> {
    let mut sets = Sets::new(m.solids.len());
    for c in contacts {
        sets.join(c.a, c.b);
    }
    let roots: Vec<u32> = (0..m.solids.len() as u32).map(|i| sets.find(i)).collect();
    let mut anchored: rustc_hash::FxHashSet<u32> = Default::default();
    for own in (0..m.solids.len()).collect::<Vec<_>>().chunk_by(|&a, &b| m.solids[a].part == m.solids[b].part) {
        let mut area: FxHashMap<u32, f32> = FxHashMap::default();
        for &i in own {
            *area.entry(roots[i]).or_default() += m.solids[i].area;
        }
        anchored.insert(*area.iter().max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(a.0))).unwrap().0);
    }
    // The four of the lift stand on the floor, each by itself.
    anchored.extend((0..m.solids.len()).filter(|&i| family(m.solids[i].part) == "LiftRing").map(|i| roots[i]));
    let mut islands: FxHashMap<u32, Vec<u32>> = FxHashMap::default();
    for (i, &r) in roots.iter().enumerate().filter(|(_, r)| !anchored.contains(r)) {
        islands.entry(r).or_default().push(i as u32);
    }
    islands
        .into_par_iter()
        .map(|(root, own)| {
            let biggest = *own.iter().max_by(|&&a, &&b| m.solids[a as usize].area.total_cmp(&m.solids[b as usize].area)).unwrap();
            let gap = nearest_other(m, &roots, root, &own);
            let (lo, hi) = own.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), &i| (l.min(m.solids[i as usize].lo), h.max(m.solids[i as usize].hi)));
            let pieces = if own.len() > 1 { format!("{} connected pieces", own.len()) } else { "piece".into() };
            let far = gap.map_or("more than 60 mm".into(), |g| format!("{:.1} mm", g * 1e3));
            let s = &m.solids[biggest as usize];
            let mut h = hit("floating", Severity::Error, vec![biggest], (lo + hi) * 0.5, format!("{pieces} {:.0} mm across, nearest neighbour {far} away", lo.distance(hi) * 1e3));
            // A gap shows against the size of what floats: 1 mm under a screw, 2 cm beside a tank.
            if gap.is_some_and(|g| g < (0.02 * lo.distance(hi)).max(0.9e-3)) {
                h.severity = Severity::Warning;
            }
            // Running clearance: nobody sees half a millimetre beside something this big.
            if gap.is_some_and(|g| g < 0.6e-3 && g < 0.005 * lo.distance(hi)) {
                h.severity = Severity::Note;
            }
            h.spots = around(s);
            (h.size, h.weight) = (lo.distance(hi), s.area * 1e6 * 0.3);
            h
        })
        .collect()
}

/// Flat round end of a pipe: centre, outward direction, radius.
struct End {
    at: Vec3,
    out: Vec3,
    r: f32,
}

/// A clamp or ferrule round the pipe holds nothing by itself: it is small and does not go on past the end.
fn collar(o: &Solid, e: &End) -> bool {
    (o.hi - o.lo).max_element() < 4.0 * e.r && o.vertices.iter().all(|v| (v.pos() - e.at).dot(e.out) < 0.1 * e.r)
}

/// Both ends of a solid that is a pipe, hose or cable: a long wall between two flat round faces.
fn ends(s: &Solid) -> Option<[End; 2]> {
    let mut flat: FxHashMap<[i32; 4], (Vec<u32>, f32)> = FxHashMap::default();
    for (t, own) in s.tris.iter().enumerate() {
        let [a, b, c] = s.tri(t as u32);
        let n = (b - a).cross(c - a);
        let area = n.length() * 0.5;
        let n = n.normalize_or_zero();
        if n != Vec3::ZERO && own.iter().all(|&i| s.vertices[i as usize].n().dot(n) > 0.9998) {
            let v = s.vertices[own[0] as usize].n();
            let key = [v.x * 500.0, v.y * 500.0, v.z * 500.0, a.dot(v) * 2e3].map(|x| x.round() as i32);
            let e = flat.entry(key).or_default();
            e.0.extend(own);
            e.1 += area;
        }
    }
    let round = |(own, area): &(Vec<u32>, f32)| {
        let mut own = own.clone();
        own.sort_unstable();
        own.dedup();
        let at = own.iter().map(|&i| s.p(i)).sum::<Vec3>() / own.len() as f32;
        let far = |f: fn(f32, f32) -> f32, from: f32| own.iter().map(|&i| s.p(i).distance(at)).fold(from, f);
        let (lo, hi) = (far(f32::min, f32::MAX), far(f32::max, 0.0));
        let full = *area > 0.85 * std::f32::consts::PI * lo * hi;
        (own.len() >= 7 && (0.0025..0.030).contains(&hi) && hi < 1.35 * lo && full).then(|| End { at, out: s.vertices[own[0] as usize].n(), r: (lo + hi) * 0.5 })
    };
    let mut found = flat.values().filter_map(round);
    let (a, b) = (found.next()?, found.next()?);
    let wall = s.area / (std::f32::consts::TAU * a.r.max(b.r));
    (found.next().is_none() && a.r.min(b.r) > 0.8 * a.r.max(b.r) && wall > 8.0 * a.r.max(b.r)).then_some([a, b])
}

/// Loose ends that were there before the rule, each waiting for the owner of its file: warnings. Take a
/// line out when its end is fixed.
const KNOWN: &[(&str, &str)] = &[];

/// Pipes, hoses and cables that stop in the open: the end face lies in or on nothing, no sleeve goes
/// round it, and the pipe does not come out of a surface just behind it. `first`: parts that repeat
/// another part are not looked at, their contacts are copies without places.
pub fn loose_ends(m: &Model, contacts: &[Contact], first: &FxHashMap<u16, u16>) -> Vec<Hit> {
    let mut crossed: FxHashMap<u32, Vec<(u32, Vec3)>> = FxHashMap::default();
    for c in contacts {
        for (i, other) in [(c.a, c.b), (c.b, c.a)] {
            crossed.entry(i).or_default().extend(c.crossings.iter().map(|l| (other, (l.ends[0] + l.ends[1]) * 0.5)));
        }
    }
    let loose = |i: usize, e: &End| {
        let (u, v) = e.out.any_orthonormal_pair();
        let ring = |k: usize, r: f32| (0..k).map(|j| glam::Vec2::from_angle(j as f32 / k as f32 * std::f32::consts::TAU) * r).map(|q| e.at + u * q.x + v * q.y).collect::<Vec<_>>();
        let near = (0.3 * e.r).min(0.0015) as f64;
        let (mut face, rim) = (ring(6, 0.6 * e.r), ring(6, e.r));
        face.push(e.at);
        let mut held = 0;
        for (_, o) in m.solids.iter().enumerate().filter(|(j, o)| *j != i && boxes_meet((o.lo, o.hi), (e.at, e.at), 1.7 * e.r)) {
            // An open sheet has no inside to speak of, only a back.
            let reach = if o.closed { 0.040 } else { 0.004 };
            held += face.iter().filter(|&&p| closest(o, p, reach).is_some_and(|n| n.behind || n.distance < near)).count();
            if held > 1 || !collar(o, e) && rim.iter().all(|&p| closest(o, p, 0.7 * e.r).is_some()) {
                return false;
            }
        }
        // Sectors round the pipe in which it crosses another surface near its end.
        let mut round = [false; 8];
        for &(other, p) in crossed.get(&(i as u32)).into_iter().flatten() {
            let d = p - e.at;
            if d.length() < 2.5 * e.r && !collar(&m.solids[other as usize], e) {
                round[((d.dot(v).atan2(d.dot(u)) / std::f32::consts::TAU * 8.0).rem_euclid(8.0) as usize).min(7)] = true;
            }
        }
        round.iter().filter(|&&r| r).count() < 6
    };
    m.solids
        .par_iter()
        .enumerate()
        .filter(|(_, s)| first[&s.part] == s.part && family(s.part) != "Spring" && s.material_name() != "rubber_seal")
        .filter_map(|(i, s)| Some((i, s, ends(s)?)))
        .flat_map_iter(|(i, s, ends)| {
            let loose = &loose;
            ends.into_iter().filter(move |e| loose(i, e)).map(move |e| {
                let known = KNOWN.contains(&(family(s.part), s.material_name()));
                let severity = if known { Severity::Warning } else { Severity::Error };
                let mut h = hit("loose-end", severity, vec![i as u32], e.at, format!("{:.0} mm {} ends in the open", e.r * 2e3, s.material_name()));
                // The face often looks away from the viewer: its rim shows just as well.
                h.spots = round_it(&e);
                (h.size, h.weight) = (e.r * 2.0, e.r * e.r * 3e6);
                h
            })
        })
        .collect()
}

fn round_it(e: &End) -> Vec<Spot> {
    let (u, v) = e.out.any_orthonormal_pair();
    let rim = (0..8).map(|k| glam::Vec2::from_angle(k as f32 / 8.0 * std::f32::consts::TAU)).map(|q| u * q.x + v * q.y);
    let rim = rim.map(|d| Spot { at: e.at + (d * 1.15 - e.out * 0.2) * e.r, out: d, two_sided: false });
    rim.chain([Spot { at: e.at, out: e.out, two_sided: false }]).collect()
}

fn around(s: &Solid) -> Vec<Spot> {
    pick(&s.vertices, 8).iter().map(|v| Spot { at: v.pos(), out: v.n(), two_sided: false }).collect()
}

fn nearest_other(m: &Model, roots: &[u32], root: u32, own: &[u32]) -> Option<f32> {
    let mut reach = TOUCH * 1.5;
    while reach < 0.06 {
        let near = own.iter().any(|&i| {
            let a = &m.solids[i as usize];
            m.solids.iter().enumerate().any(|(j, b)| roots[j] != root && boxes_meet((a.lo, a.hi), (b.lo, b.hi), reach) && touches(a, b, None, reach))
        });
        if near {
            return Some(reach);
        }
        reach *= 1.4;
    }
    None
}

pub fn floor(m: &Model, cases: &[Case]) -> Vec<Hit> {
    let rides = |s: &Solid| family(s.part) == "WheelSpin" || s.material_name().starts_with("tire");
    m.solids
        .par_iter()
        .enumerate()
        .filter(|(_, s)| !rides(s) && s.part != PartId::TestRig.0)
        .filter_map(|(i, s)| {
            let low = |k: &Case| s.vertices.iter().map(|v| k.pose[s.part as usize].transform_point3(v.pos())).fold(Vec3::splat(f32::MAX), |a, p| if p.y < a.y { p } else { a });
            let rest = s.vertices.iter().map(|v| v.pos()).fold(Vec3::splat(f32::MAX), |a, p| if p.y < a.y { p } else { a });
            if rest.y > 0.25 {
                return None;
            }
            let (worst, keys) = cases.iter().map(|k| (low(k), &k.keys)).fold((rest, None), |a, b| if b.0.y < a.0.y - 1e-4 { (b.0, Some(b.1)) } else { a });
            let (what, severity) = if rest.y < 0.0 {
                (format!("{:.1} mm below the floor at rest", -rest.y * 1e3), Severity::Error)
            } else if worst.y < 0.0 {
                (format!("dips {:.1} mm below the floor", -worst.y * 1e3), Severity::Error)
            } else if rest.y < 0.06 {
                (format!("only {:.0} mm of ground clearance", rest.y * 1e3), Severity::Warning)
            } else {
                return None;
            };
            let mut h = hit("floor", severity, vec![i as u32], if rest.y < 0.0 { rest } else { worst }, what);
            h.pose = if rest.y < 0.0 { String::new() } else { keys.cloned().unwrap_or_default() };
            (h.size, h.weight) = (s.diagonal(), 1e3 * (0.06 - worst.y) * 100.0);
            Some(h)
        })
        .collect()
}

/// The part on the other side of the car, for parts that come in pairs.
fn twin(part: u16) -> Option<u16> {
    let (name, i, _) = PartId(part).info();
    // Wheels are turned, not mirrored, so that their lettering reads.
    if name == "WheelSpin" {
        return None;
    }
    let first = part - i as u16;
    let (_, n, ..) = PartId::TABLE.iter().find(|t| t.0 == first)?;
    if [2, 4].contains(n) && !["Camshaft", "ShiftRod", "GearSleeve"].contains(&name) {
        return (i % 2 == 0).then_some(part + 1);
    }
    let other = format!("{}R", name.strip_suffix('L')?);
    PartId::TABLE.iter().find(|t| t.2 == other).map(|t| t.0)
}

fn flip(p: Vec3) -> Vec3 {
    Vec3::new(-p.x, p.y, p.z)
}

/// Off by less than this is rounding.
const EVEN: f32 = 0.3e-3;

pub fn symmetry(m: &Model) -> Vec<Hit> {
    let mut by_part: FxHashMap<u16, Vec<u32>> = FxHashMap::default();
    for (i, s) in m.solids.iter().enumerate() {
        by_part.entry(s.part).or_default().push(i as u32);
    }
    let reads = lettering;
    let mut out = Vec::new();
    for (&left, own) in &by_part {
        let Some(right) = twin(left) else { continue };
        let Some(others) = by_part.get(&right) else {
            out.push(hit("asymmetry", Severity::Error, vec![own[0]], m.solids[own[0] as usize].centre(), format!("{} has no {} on the other side", part_name(left), part_name(right))));
            continue;
        };
        for (from, to) in [(own, others), (others, own)] {
            for &i in from {
                let s = &m.solids[i as usize];
                let there = flip(s.centroid);
                let near = to.iter().map(|&j| &m.solids[j as usize]).filter(|o| (o.area / s.area - 1.0).abs() < 0.02).map(|o| o.centroid.distance(there)).fold(f32::MAX, f32::min);
                if near > EVEN && !reads(s) {
                    let what = if near < 0.02 { format!("its mirror image in the opposite part is {:.1} mm out of place", near * 1e3) } else { "no mirror image in the opposite part".into() };
                    let mut h = hit("asymmetry", Severity::Warning, vec![i], s.centre(), what);
                    h.spots = around(s);
                    (h.size, h.weight) = (s.diagonal(), s.area * 1e6 * 0.1);
                    out.push(h);
                }
            }
        }
    }
    // A copy that nearly mirrors another one was meant to do so exactly.
    let mut shapes: FxHashMap<(u16, u64), Vec<u32>> = FxHashMap::default();
    for (i, s) in m.solids.iter().enumerate().filter(|(_, s)| twin(s.part).is_none() && family(s.part) != "WheelSpin" && !reads(s)) {
        shapes.entry((s.part, s.shape)).or_default().push(i as u32);
    }
    for own in shapes.values().filter(|o| o.len() > 1) {
        for &i in own {
            let s = &m.solids[i as usize];
            if s.centroid.x < 2e-3 {
                continue;
            }
            let there = flip(s.centroid);
            let off = own.iter().map(|&j| m.solids[j as usize].centroid.distance(there)).fold(f32::MAX, f32::min);
            if off > EVEN && off < 0.25 * s.diagonal().min(0.02) {
                let mut h = hit("asymmetry", Severity::Warning, vec![i], s.centre(), format!("its mirror image is {:.1} mm out of place", off * 1e3));
                h.spots = around(s);
                (h.size, h.weight) = (s.diagonal(), s.area * 1e6 * 0.2);
                out.push(h);
            }
        }
    }
    // Panels that span the car must match themselves.
    for (i, s) in m.solids.iter().enumerate() {
        let even = ["ShellStatic", "GlazingStatic", "UnderbodyStatic", "LampStatic", "RearWingStatic", "EngineDeck", "FrontHood", "MonocoqueStatic", "NoseSkin", "RoofSkin", "TailSkin", "TailLamps", "BayLiner", "Tub", "TubTunnel", "TubShell", "TubFrame"].contains(&family(s.part));
        if !even || (s.lo.x + s.hi.x).abs() > 0.02 || s.hi.x - s.lo.x < 0.2 || reads(s) {
            continue;
        }
        let worst = pick(&s.vertices, 1500)
            .par_iter()
            .map(|v| (closest(s, flip(v.pos()), 0.1).map_or(0.1, |n| n.distance as f32), v.pos()))
            .reduce(|| (0.0, Vec3::ZERO), |a, b| if b.0 > a.0 { b } else { a });
        if worst.0 > 0.5e-3 {
            let mut h = hit("asymmetry", Severity::Warning, vec![i as u32], worst.1, format!("left and right differ by up to {:.1} mm", worst.0 * 1e3));
            (h.size, h.weight) = (worst.0, worst.0 * 1e6);
            out.push(h);
        }
    }
    out
}
