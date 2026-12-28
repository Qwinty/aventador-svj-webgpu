//! Interference checks: every moving part through a full engine cycle, and all of this worker's
//! parts against each other and against the suspension at rest.
use crate::{build_group, BuildGroup};
use glam::{IVec3, Vec3};
use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;
use svj_core::{AudioStateSnapshot, ControlState, PartId, PART_COUNT};
use svj_sim::{compute_pose, rest_pose};

const CELL: f32 = 0.004;
const THREADS: usize = 4;

#[derive(Clone, Copy)]
pub(crate) struct Tri {
    pub p: [Vec3; 3],
    pub part: u16,
    mat: u32,
}

type Hits = BTreeMap<(u16, u16), Vec<(Vec3, [u32; 2])>>;

/// The triangles of a group. All tests share them: building a group takes longer than most checks.
pub(crate) fn built(group: BuildGroup) -> &'static [Tri] {
    static GROUPS: [OnceLock<Vec<Tri>>; 16] = [const { OnceLock::new() }; 16];
    GROUPS[group as usize].get_or_init(|| {
        let m = build_group(group);
        let corner = |i: u32| &m.vertices[i as usize];
        m.indices.chunks_exact(3).map(|t| Tri { p: [0, 1, 2].map(|k| corner(t[k]).pos()), part: corner(t[0]).part().0, mat: corner(t[0]).material() as u32 }).collect()
    })
}

fn soup(groups: &[BuildGroup], keep: impl Fn(PartId) -> bool) -> Vec<Tri> {
    groups.iter().flat_map(|&g| built(g)).filter(|t| keep(PartId(t.part))).copied().collect()
}

/// `tris` without those that share no 2 cm cell with a part of `ours`: they cannot touch one.
fn around(tris: Vec<Tri>, ours: impl Fn(u16) -> bool) -> Vec<Tri> {
    let wide = |t: &Tri| cells((t.p[0].min(t.p[1]).min(t.p[2])) / 5.0, (t.p[0].max(t.p[1]).max(t.p[2])) / 5.0);
    let near: HashSet<IVec3> = tris.iter().filter(|t| ours(t.part)).flat_map(wide).collect();
    let (lo, hi) = near.iter().fold((IVec3::MAX, IVec3::MIN), |(lo, hi), &c| (lo.min(c), hi.max(c)));
    let inside = |c: &IVec3| c.cmpge(lo).all() && c.cmple(hi).all() && near.contains(c);
    tris.into_iter().filter(|t| ours(t.part) || wide(t).any(|c| inside(&c))).collect()
}

fn posed(rest: &[Tri], s: &AudioStateSnapshot) -> Vec<Tri> {
    steered(rest, &ControlState::default(), s)
}

fn steered(rest: &[Tri], c: &ControlState, s: &AudioStateSnapshot) -> Vec<Tri> {
    let mut pose = rest_pose();
    compute_pose(c, s, &mut pose);
    rest.iter().map(|t| Tri { p: t.p.map(|p| pose[t.part as usize].transform_point3(p)), part: t.part, mat: t.mat }).collect()
}

fn cell(p: Vec3) -> IVec3 {
    (p / CELL).floor().as_ivec3()
}

fn cells(a: Vec3, b: Vec3) -> impl Iterator<Item = IVec3> {
    let (lo, hi) = (cell(a), cell(b));
    (lo.x..=hi.x).flat_map(move |x| (lo.y..=hi.y).flat_map(move |y| (lo.z..=hi.z).map(move |z| IVec3::new(x, y, z))))
}

/// Edges of one part that pass through triangles of another, for the pairs `watch` accepts.
fn clashes(tris: &[Tri], watch: impl Fn(u16, u16) -> bool + Sync) -> Hits {
    const BUCKETS: usize = 1 << 21;
    let bucket = |c: IVec3| (c.x.wrapping_mul(73_856_093) ^ c.y.wrapping_mul(19_349_663) ^ c.z.wrapping_mul(83_492_791)) as usize & (BUCKETS - 1);
    let bounds = |t: &Tri| (t.p[0].min(t.p[1]).min(t.p[2]), t.p[0].max(t.p[1]).max(t.p[2]));
    let mut start = vec![0u32; BUCKETS + 1];
    for t in tris {
        let (lo, hi) = bounds(t);
        cells(lo, hi).for_each(|c| start[bucket(c) + 1] += 1);
    }
    for i in 0..BUCKETS {
        start[i + 1] += start[i];
    }
    let mut fill = start.clone();
    let mut items = vec![0u32; start[BUCKETS] as usize];
    for (i, t) in tris.iter().enumerate() {
        let (lo, hi) = bounds(t);
        for c in cells(lo, hi) {
            let at = &mut fill[bucket(c)];
            items[*at as usize] = i as u32;
            *at += 1;
        }
    }
    // Cells with one part only need no look.
    let mixed: Vec<bool> = start.windows(2).map(|w| items[w[0] as usize..w[1] as usize].windows(2).any(|p| tris[p[0] as usize].part != tris[p[1] as usize].part)).collect();
    let mut table = vec![false; PART_COUNT * PART_COUNT];
    for a in 0..PART_COUNT {
        for b in 0..PART_COUNT {
            table[a * PART_COUNT + b] = a != b && watch(a.min(b) as u16, a.max(b) as u16);
        }
    }
    let scan = |mine: &[Tri]| {
        let mut found = Hits::new();
        for t in mine {
            let (lo, hi) = bounds(t);
            if !cells(lo, hi).any(|c| mixed[bucket(c)]) {
                continue;
            }
            for (p, q) in [(t.p[0], t.p[1]), (t.p[1], t.p[2]), (t.p[2], t.p[0])] {
                let (lo, hi) = (p.min(q), p.max(q));
                let d = q - p;
                for c in cells(lo, hi) {
                    // Long edges: skip the cells of the box that the edge does not visit.
                    let mid = (c.as_vec3() + 0.5) * CELL;
                    let near = p + d * ((mid - p).dot(d) / d.length_squared().max(1e-20)).clamp(0.0, 1.0);
                    if near.distance_squared(mid) > 0.76 * CELL * CELL {
                        continue;
                    }
                    let b = bucket(c);
                    if !mixed[b] {
                        continue;
                    }
                    for &i in &items[start[b] as usize..start[b + 1] as usize] {
                        let o = &tris[i as usize];
                        if !table[t.part as usize * PART_COUNT + o.part as usize] {
                            continue;
                        }
                        let [u, v, w] = o.p;
                        let (e1, e2) = (v - u, w - u);
                        let h = d.cross(e2);
                        let det = e1.dot(h);
                        // Faces that lie in one plane do not count as crossing.
                        if det.abs() < 1e-4 * d.length() * e1.cross(e2).length() {
                            continue;
                        }
                        let r = p - u;
                        let (g, bu) = (r.cross(e1), r.dot(h) / det);
                        let (bv, at) = (d.dot(g) / det, e2.dot(g) / det);
                        if bu >= 0.0 && bv >= 0.0 && bu + bv <= 1.0 && (0.0..=1.0).contains(&at) {
                            found.entry((t.part.min(o.part), t.part.max(o.part))).or_default().push((p + d * at, [t.mat, o.mat]));
                        }
                    }
                }
            }
        }
        found
    };
    let mut all = Hits::new();
    std::thread::scope(|s| {
        let jobs: Vec<_> = tris.chunks(tris.len() / THREADS + 1).map(|c| s.spawn(|| scan(c))).collect();
        for j in jobs {
            for (k, points) in j.join().unwrap() {
                all.entry(k).or_default().extend(points);
            }
        }
    });
    all
}

fn name(p: u16) -> String {
    let (n, i, _) = PartId(p).info();
    format!("{n}[{i}]")
}

/// One line per pair: how often it meets and in which 3 cm cells.
fn report(what: &str, hits: &Hits) -> Vec<String> {
    hits.iter()
        .map(|(&(a, b), points)| {
            let mut spots: BTreeMap<[i32; 3], (usize, (Vec3, [u32; 2]))> = BTreeMap::new();
            for p in points {
                spots.entry((p.0 / 0.03).round().as_ivec3().to_array()).or_insert((0, *p)).0 += 1;
            }
            let mut spots: Vec<_> = spots.into_values().collect();
            spots.sort_by_key(|s| std::cmp::Reverse(s.0));
            let list: Vec<String> = spots.iter().take(5).map(|(n, p)| format!("{n} at {:.3} materials {:?}", p.0, p.1)).collect();
            format!("{what}: {} x {}: {} in {} spots: {}", name(a), name(b), points.len(), spots.len(), list.join(", "))
        })
        .collect()
}

fn is(p: u16, first: PartId, n: usize) -> bool {
    (first.0..first.0 + n as u16).contains(&p)
}

/// What a joint holds together: pin in fork, ball in socket. Neighbouring stretches of one chain share a link.
fn linked(a: u16, b: u16) -> bool {
    let pair = |x: PartId, y: PartId| (a, b) == (x.0.min(y.0), x.0.max(y.0));
    let chassis = (0..4).any(|i| [PartId::Rocker, PartId::AntiRollBar].iter().any(|p| pair(p.nth(i), PartId::DropLink.nth(i))))
        || (0..2).any(|i| pair(PartId::AntiRollBar.nth(2 * i), PartId::AntiRollBar.nth(2 * i + 1)))
        || [PartId::SteeringWheel, PartId::SteeringShaft].iter().any(|&p| pair(p, PartId::SteeringJointUpper))
        || [PartId::SteeringPinion, PartId::SteeringShaft].iter().any(|&p| pair(p, PartId::SteeringJointLower));
    // The spindle runs in the valve's body, its lever carries the rod, whose other end is in the can.
    let valve = (0..2).any(|i| pair(PartId::ExhaustFlap.nth(i), PartId::ExhaustValve) || pair(PartId::ExhaustFlap.nth(i), PartId::ExhaustRod.nth(i)));
    if chassis || valve {
        return true;
    }
    // Both turn with the wheel: a driveshaft and the housing of its inner joint.
    let joint = |a: u16, b: u16| (0..2).any(|i| a == PartId::Halfshaft.nth(2 + i).0 && b == PartId::RearAxleFlange.nth(i).0 || a == PartId::Halfshaft.nth(i).0 && b == PartId::FrontAxleFlange.nth(i).0);
    // The wheels sit on the splines of the side shaft and turn with it.
    is(a, PartId::TimingChain, 12) && is(b, PartId::TimingChain, 12) || joint(a, b) || joint(b, a) || pair(PartId::RearShaft, PartId::RearShaftGears)
}

/// Steps the crank through two turns; every pair of the kept parts is watched.
fn cycle(from: usize, to: usize, steps: usize, keep: impl Fn(PartId) -> bool, slice: impl Fn(f32) -> bool) {
    let mut rest = soup(&[BuildGroup::Cutaway, BuildGroup::Internals, BuildGroup::EngineBay], keep);
    rest.retain(|t| slice(t.p[0].z));
    let mut bad = Vec::new();
    for k in from..to {
        let theta = k as f32 / steps as f32 * core::f32::consts::TAU * 2.0;
        let s = AudioStateSnapshot { crank_theta: [theta], ..Default::default() };
        bad.extend(report(&format!("{:.0} deg", theta.to_degrees()), &clashes(&posed(&rest, &s), |a, b| !linked(a, b))));
    }
    assert!(bad.is_empty(), "{} clashes\n{}", bad.len(), bad[..bad.len().min(40)].join("\n"));
}

fn crank_train(p: PartId) -> bool {
    is(p.0, PartId::Piston, 12) || is(p.0, PartId::Conrod, 12) || p == PartId::Crankshaft || p == PartId::EngineInternalStatic || p == PartId::EngineCasing
}

fn valve_gear(p: PartId) -> bool {
    is(p.0, PartId::Piston, 12)
        || is(p.0, PartId::Camshaft, 4)
        || is(p.0, PartId::IntakeValves, 24)
        || is(p.0, PartId::TimingChain, 12)
        || is(p.0, PartId::IntakeFollowers, 24)
        || p == PartId::EngineInternalStatic
        || p == PartId::EngineCasing
}

/// Every cylinder has the same valve gear and goes through every phase of the cycle, so the first two
/// of each bank stand for all; the chain end is looked at too.
fn front_cylinders_and_chains(z: f32) -> bool {
    z > -0.845 || z < -1.385
}

// Two halves of a 10 degree walk, so that they run side by side.
#[test]
fn crank_train_is_clear_through_the_first_turn() {
    cycle(0, 36, 72, crank_train, |_| true);
}

#[test]
fn crank_train_is_clear_through_the_second_turn() {
    cycle(36, 72, 72, crank_train, |_| true);
}

#[test]
fn valve_gear_is_clear_through_the_first_turn() {
    cycle(0, 36, 72, valve_gear, front_cylinders_and_chains);
}

#[test]
fn valve_gear_is_clear_through_the_second_turn() {
    cycle(36, 72, 72, valve_gear, front_cylinders_and_chains);
}

#[test]
fn gears_mesh_without_touching() {
    let rest = soup(&[BuildGroup::Cutaway, BuildGroup::Internals], |p| {
        is(p.0, PartId::GearIdler, 8)
            || is(p.0, PartId::ShiftRod, 4)
            || is(p.0, PartId::GearSleeve, 12)
            || is(p.0, PartId::RearFinalDrive, 5)
            || is(p.0, PartId::RearShaft, 4)
            || is(p.0, PartId::ClutchRelease, 2)
            || [
                PartId::GearInputShaft, PartId::GearOutputShaft, PartId::ClutchFlywheel, PartId::ClutchDiscs, PartId::ClutchPlate, PartId::Crankshaft, PartId::EngineInternalStatic, PartId::GearboxCasing, PartId::ReverseIdler, PartId::PropShaft, PartId::HaldexClutch, PartId::FrontInputShaft, PartId::FrontDiffInternals,
            ]
            .contains(&p)
    });
    let mut bad = Vec::new();
    // Uneven steps meet every pair at many phases of the tooth pitch. Each gear is selected once, the rest are caught in the
    // middle of a shift: sleeves at the rings, sleeves on their way over the dogs.
    for k in 0..24 {
        let mut s = AudioStateSnapshot::default();
        s.crank_theta = [k as f32 * 0.7311];
        s.input_theta = [k as f32 * 0.5311];
        s.clutch = [(k % 3) as f32 * 0.5];
        s.wheel_angle = [k as f32 * 0.217; 4];
        svj_sim::powertrain::show_shift(&mut s, (k + 4) % 9 - 1, k % 9 - 1, if k < 9 { 1.0 } else { [0.12, 0.42, 0.60][k as usize % 3] });
        bad.extend(report(&format!("step {k}"), &clashes(&posed(&rest, &s), |a, b| !linked(a, b))));
    }
    assert!(bad.is_empty(), "{} clashes\n{}", bad.len(), bad[..bad.len().min(40)].join("\n"));
}

/// Fixed pairs whose seats meet by design: accessories, coils and hoses on the engine, hoses through
/// the bay liners, header flanges on the ports, a loom into the tub, a wrapped pipe on the exhaust; what is bolted to
/// the tub or to the liners of the bay; the engine's rear mount on the cross tube.
const SEATED: [(PartId, PartId); 21] = [
    (PartId::EngineExternal, PartId::EngineCasing), (PartId::EngineExternal, PartId::EngineBayTrim), (PartId::EngineCasing, PartId::ExhaustHeaders),
    (PartId::MonocoqueStatic, PartId::EngineBayTrim), (PartId::ExhaustStatic, PartId::EngineBayTrim),
    (PartId::MonocoqueStatic, PartId::Tub), (PartId::EngineBayTrim, PartId::BayLiner), (PartId::EngineBayTrim, PartId::Tub), (PartId::BayLiner, PartId::TubTunnel),
    (PartId::BayLiner, PartId::Tub), (PartId::MonocoqueStatic, PartId::BayLiner), (PartId::EngineExternal, PartId::BayLiner),
    (PartId::SuspensionStatic, PartId::EngineBayTrim), (PartId::ExhaustStatic, PartId::ExhaustValve),
    // The upper half of the tub is bonded to the lower one.
    (PartId::Tub, PartId::TubShell),
    // Feet of the rails and the gusset bolted to the rear wall.
    (PartId::Tub, PartId::TubFrame), (PartId::TubShell, PartId::TubFrame),
    // The X-brace ends in the wall beside the rear window.
    (PartId::MonocoqueStatic, PartId::TubShell),
    // The tall rail is the shell round the slim one; the tower's rail lies on the tail beam.
    (PartId::MonocoqueStatic, PartId::TubFrame),
    // Rail and tower welded to the wishbone frame.
    (PartId::SuspensionStatic, PartId::TubFrame),
    // The loom passes into the cabin beside the rear window.
    (PartId::EngineBayTrim, PartId::TubShell),
];

const FIXED: [PartId; 15] = [
    PartId::EngineCasing, PartId::EngineExternal, PartId::EngineBayTrim, PartId::ExhaustStatic, PartId::GearboxCasing, PartId::DrivelineStatic, PartId::MonocoqueStatic, PartId::UnderbodyStatic, PartId::SuspensionStatic, PartId::ExhaustHeaders, PartId::HaldexCasing,
    PartId::BayLiner, PartId::Tub, PartId::TubTunnel, PartId::ExhaustValve,
];

/// Where a shaft runs through a wall that is modelled closed: the seal sits there.
fn sealed(a: u16, b: u16, p: Vec3) -> bool {
    use svj_core::hardpoints::{FRONT_DIFF, REAR, REAR_FINAL_DRIVE, REAR_PINION};
    let round = |c: Vec3, r: f32| (p.y - c.y).hypot(p.z - c.z) < r;
    let any = |first: PartId, n: usize| is(a, first, n) || is(b, first, n);
    let casing = any(PartId::EngineCasing, 1) || any(PartId::DrivelineStatic, 1);
    let pinion = |r: f32| (p.x - REAR_PINION[0]).hypot(p.y - REAR_PINION[1]) < r;
    casing
        && (any(PartId::RearPinion, 1) && pinion(0.014)
            || any(PartId::RearFinalDrive, 5) && (round(REAR_FINAL_DRIVE, 0.012) || round(REAR.halfshaft_inboard, 0.016))
            || any(PartId::FrontDiffInternals, 1) && round(FRONT_DIFF, 0.022)
            || any(PartId::AccessoryDrive, 2) && p.x.hypot(p.y - svj_core::crank::CRANK_Y) < 0.013
            || any(PartId::FrontInputShaft, 1) && (p.x - FRONT_DIFF.x).hypot(p.y - FRONT_DIFF.y) < 0.014)
}

/// Where the brake hydraulics (`brake_lines.rs`) are bolted on: feet and shelves on the tub's front wall, clips along the
/// tunnel and on the rear rail, brackets of the front hoses. Anywhere else a pipe may touch nothing.
fn bolted(a: u16, b: u16, p: Vec3) -> bool {
    let to = |part: PartId| (a, b) == (part.0.min(PartId::SuspensionStatic.0), part.0.max(PartId::SuspensionStatic.0));
    to(PartId::Tub) && (p.z - 1.034).abs() < 0.006
        || to(PartId::TubTunnel) && [0.78f32, 0.36, -0.04, -0.46].iter().any(|z| (p.z - z).abs() < 0.008)
        || to(PartId::MonocoqueStatic) && ((p.z + 0.720).abs() < 0.008 || (p.x.abs() - 0.354).abs() < 0.004 && (p.z - 1.569).abs() < 0.020)
}

#[test]
fn nothing_moving_touches_its_surroundings_at_rest() {
    let all = soup(&[BuildGroup::Cutaway, BuildGroup::Internals, BuildGroup::EngineBay, BuildGroup::Monocoque, BuildGroup::Suspension], |_| true);
    let fixed = |p: u16| FIXED.iter().any(|f| f.0 == p);
    let mut hits = clashes(&all, |a, b| !linked(a, b) && !SEATED.contains(&(PartId(a), PartId(b))));
    for (&(a, b), points) in &mut hits {
        points.retain(|p| !sealed(a, b, p.0) && !bolted(a, b, p.0));
    }
    hits.retain(|_, points| !points.is_empty());
    // Joints inside the suspension are the business of its own tests.
    let own = |p: u16| (PartId::Crankshaft.0..=PartId::HaldexClutch.0).contains(&p) && p != PartId::SteeringRack.0 || p >= PartId::ReverseIdler.0 || (fixed(p) && p != PartId::SuspensionStatic.0);
    let bad = report("rest", &hits.into_iter().filter(|&((a, b), _)| own(a) || own(b)).collect());
    assert!(bad.is_empty(), "{} clashes\n{}", bad.len(), bad.join("\n"));
}

/// What rolls with the engine against the cabin, the tub's tunnel and the bay: there are only millimetres round the bell and the
/// open shaft.
#[test]
fn bell_and_side_shaft_are_clear_when_the_engine_rolls() {
    use BuildGroup::*;
    let ours = |p: u16| p == PartId::GearboxCasing.0 || is(p, PartId::RearShaft, 1) || is(p, PartId::RearAxleFlange, 2);
    // The tail of the gearbox and what is behind it; hoses and mounts are bolted to both sides.
    let rest: Vec<Tri> = soup(&[Cutaway, EngineBay, Monocoque, Suspension, Cockpit], |_| true).into_iter().filter(|t| t.p.iter().all(|p| p.z < -0.50 || !ours(t.part)) && !is(t.part, PartId::Halfshaft, 4)).collect();
    let rest = around(rest, ours);
    let mut bad = Vec::new();
    for roll in [-0.03, 0.0, 0.03] {
        let s = AudioStateSnapshot { engine_roll: [roll], ..Default::default() };
        bad.extend(report(&format!("roll {roll}"), &clashes(&posed(&rest, &s), |a, b| ours(a) != ours(b) && !linked(a, b))));
    }
    assert!(bad.is_empty(), "{} clashes\n{}", bad.len(), bad.join("\n"));
}

/// Anti-roll bars, drop links, exhaust flaps with their rods and the steering shaft against everything round them, over the wheels' whole travel and lock.
fn chassis_links(states: impl Iterator<Item = (f32, f32, f32)>) {
    use BuildGroup::*;
    let link = |p: u16| is(p, PartId::ExhaustFlap, 4) || is(p, PartId::AntiRollBar, 4) || is(p, PartId::DropLink, 4) || is(p, PartId::SteeringShaft, 4);
    let ours = |p: u16| link(p) || p == PartId::SteeringWheel.0;
    // The cabin's own joints round the wheel and its cowl are not ours.
    let rest = soup(&[Cutaway, Internals, EngineBay, Monocoque, Suspension, Brakes, Wheels, Cockpit], |_| true).into_iter().filter(|t| ours(t.part) || t.p[0].z.abs() > 0.60).filter(|t| t.part != PartId::SteeringWheel.0 || t.p[0].z > 0.75).collect::<Vec<_>>();
    let mut bad = Vec::new();
    for (left, right, steer) in states {
        let s = AudioStateSnapshot { suspension_travel: [left, right, left, right], exhaust_valve: [(steer * 1.8 + left * 14.0).abs()], ..Default::default() };
        let c = ControlState { steer: [steer], ..Default::default() };
        bad.extend(report(&format!("travel {left} {right} steer {steer}"), &clashes(&around(steered(&rest, &c, &s), ours), |a, b| (ours(a) || ours(b)) && !linked(a, b))));
    }
    assert!(bad.is_empty(), "{} clashes\n{}", bad.len(), bad[..bad.len().min(40)].join("\n"));
}

#[test]
fn chassis_links_are_clear_when_the_wheels_travel() {
    chassis_links([(0.0, 0.0, 0.0), (0.035, 0.035, 0.0), (-0.035, -0.035, 0.0), (0.035, -0.035, 0.0), (0.017, -0.017, 0.0)].into_iter());
}

#[test]
fn chassis_links_are_clear_when_the_wheels_steer() {
    chassis_links([(0.0, 0.0, 0.55), (0.0, 0.0, -0.55), (0.035, -0.035, 0.31), (-0.035, 0.035, -0.17), (0.0, 0.0, 0.09)].into_iter());
}
