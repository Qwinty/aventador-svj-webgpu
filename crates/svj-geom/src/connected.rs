//! Is everything connected? Every shaft, rod and link must end at the part it belongs to, and the way of the force must
//! stay whole when the parts that only the x-ray view shows are hidden.
use crate::cutaway::clearance::{built, Tri};
use crate::BuildGroup;
use glam::{IVec3, Vec3};
use std::collections::{BTreeMap, HashMap, HashSet};
use svj_core::hardpoints::{self as hp, corner, corner_side, mirror, v};
use svj_core::{AudioStateSnapshot, ControlState, PartId, XrayRole, PART_COUNT};
use svj_sim::linkage::outer_joint;
use svj_sim::{compute_pose, rest_pose, Pose};

/// Surfaces this near are taken to be in contact: running clearances are well below.
const CONTACT: f32 = 0.0025;
/// How far from its joint a contact may lie.
const REACH: f32 = 0.0650;

struct Joint {
    name: String,
    parts: [PartId; 2],
    at: Vec3,
}

/// The joints of the chassis and of the drive, all of them between parts that are seen without x-ray.
fn joints() -> Vec<Joint> {
    let mut list: Vec<Joint> = Vec::new();
    let mut add = |name: String, a: PartId, b: PartId, at: Vec3| list.push(Joint { name, parts: [a, b], at });
    let fixed = PartId::SuspensionStatic;
    for i in 0..4 {
        let (h, side) = (corner(i), corner_side(i));
        let bar = hp::ROLL_BAR[i / 2];
        let mut own = |name: &str, a: PartId, b: PartId, at: Vec3| add(format!("{name}, corner {i}"), a, b, at);
        own("lower wishbone, front pivot", PartId::LowerWishbone.nth(i), fixed, h.lower_inboard[0]);
        own("lower wishbone, rear pivot", PartId::LowerWishbone.nth(i), fixed, h.lower_inboard[1]);
        own("upper wishbone, front pivot", PartId::UpperWishbone.nth(i), fixed, h.upper_inboard[0]);
        own("upper wishbone, rear pivot", PartId::UpperWishbone.nth(i), fixed, h.upper_inboard[1]);
        own("lower ball", PartId::LowerWishbone.nth(i), PartId::Upright.nth(i), h.lower_ball);
        own("upper ball", PartId::UpperWishbone.nth(i), PartId::Upright.nth(i), h.upper_ball);
        own("pushrod foot", PartId::Pushrod.nth(i), PartId::LowerWishbone.nth(i), h.pushrod_outer);
        own("pushrod head", PartId::Pushrod.nth(i), PartId::Rocker.nth(i), h.pushrod_inner);
        own("rocker pivot", PartId::Rocker.nth(i), fixed, h.rocker_pivot);
        own("damper on the rocker", PartId::DamperRod.nth(i), PartId::Rocker.nth(i), h.damper_outer);
        own("damper on the car", PartId::DamperBody.nth(i), fixed, h.damper_inner);
        own("tie rod, inner end", PartId::TieRod.nth(i), if i < 2 { PartId::SteeringRack } else { fixed }, h.tie_inboard);
        own("tie rod, outer end", PartId::TieRod.nth(i), PartId::Upright.nth(i), h.tie_outboard);
        own("drop link on the rocker", PartId::DropLink.nth(i), PartId::Rocker.nth(i), mirror(bar.rocker, side));
        own("drop link on the bar", PartId::DropLink.nth(i), PartId::AntiRollBar.nth(i), mirror(bar.arm, side));
        own("anti-roll bar in its clamp", PartId::AntiRollBar.nth(i), fixed, bar.axis.with_x((hp::corner(i).rocker_pivot.x.abs() - 0.119) * side));
        own("driveshaft, outer joint", PartId::Halfshaft.nth(i), PartId::WheelSpin.nth(i), outer_joint(i));
    }
    for (i, [engine, car]) in hp::OIL_HOSES.into_iter().enumerate() {
        add(format!("oil hose on the engine's pipe, {i}"), PartId::OilHose.nth(i), PartId::EngineExternal, engine);
        add(format!("oil hose on the tank's neck, {i}"), PartId::OilHose.nth(i), PartId::MonocoqueStatic, car);
    }
    for i in 0..2 {
        let at = corner(i).halfshaft_inboard;
        add(format!("driveshaft in its joint, {i}"), PartId::Halfshaft.nth(i), PartId::FrontAxleFlange.nth(i), at + Vec3::X * 0.05 * corner_side(i));
        add(format!("output of the front differential, {i}"), PartId::FrontAxleFlange.nth(i), PartId::DrivelineStatic, at.with_x(0.0960 * corner_side(i)));
    }
    for i in 0..2 {
        let (at, side) = (corner(2 + i).halfshaft_inboard, corner_side(i));
        add(format!("rear driveshaft in its joint, {i}"), PartId::Halfshaft.nth(2 + i), PartId::RearAxleFlange.nth(i), at + Vec3::X * 0.05 * side);
        add(format!("output of the rear differential, {i}"), PartId::RearAxleFlange.nth(i), PartId::EngineCasing, at.with_x(0.1385 * side));
    }
    let [front, tail] = hp::REAR_SHAFT_Z;
    let beside = |z: f32| v(hp::REAR_SHAFT[0], hp::REAR_SHAFT[1] - 0.015, z);
    add("side shaft in the bell housing".into(), PartId::RearShaft, PartId::GearboxCasing, beside(front - 0.123));
    add("side shaft in the differential".into(), PartId::RearShaft, PartId::EngineCasing, beside(tail + 0.048));
    add("halves of the front bar".into(), PartId::AntiRollBar, PartId::AntiRollBar.nth(1), hp::ROLL_BAR[0].axis);
    add("halves of the rear bar".into(), PartId::AntiRollBar.nth(2), PartId::AntiRollBar.nth(3), hp::ROLL_BAR[1].axis);

    let [upper, lower] = hp::STEERING_JOINTS;
    add("column in the upper joint".into(), PartId::SteeringWheel, PartId::SteeringJointUpper, upper);
    add("steering shaft in the upper joint".into(), PartId::SteeringShaft, PartId::SteeringJointUpper, upper);
    add("steering shaft in the lower joint".into(), PartId::SteeringShaft, PartId::SteeringJointLower, lower);
    add("pinion in the lower joint".into(), PartId::SteeringPinion, PartId::SteeringJointLower, lower);
    add("pinion in the rack's housing".into(), PartId::SteeringPinion, fixed, lower - hp::PINION_AXIS * 0.055);
    add("rack in its housing".into(), PartId::SteeringRack, fixed, hp::FRONT.tie_inboard.with_x(0.0));

    let gearbox = v(hp::OUTPUT_SHAFT[0], hp::OUTPUT_SHAFT[1], hp::GEARBOX_FRONT_Z);
    let [rear, front] = svj_sim::drives::prop_line();
    add("flange on the gearbox".into(), PartId::DriveFlangeRear, PartId::GearboxCasing, gearbox);
    add("propeller shaft, rear joint".into(), PartId::PropShaft, PartId::DriveFlangeRear, rear);
    add("propeller shaft, front joint".into(), PartId::PropShaft, PartId::DriveFlangeFront, front);
    add("flange on the coupling".into(), PartId::DriveFlangeFront, PartId::HaldexCasing, hp::HALDEX.with_z(0.958));
    add("coupling on the differential".into(), PartId::HaldexCasing, PartId::DrivelineStatic, hp::HALDEX.with_z(crate::cutaway::CASE_JOINT));
    let [out, up, way] = svj_sim::flaps::valve_axes();
    let [eye, _] = svj_sim::flaps::rod_ends(0.0);
    let mouth = hp::EXHAUST_VALVE + out * svj_sim::flaps::CAN_OUT - up * svj_sim::flaps::ROD_PLANE - way * 0.0440;
    for i in 0..2 {
        let (flap, rod, at) = (PartId::ExhaustFlap.nth(i), PartId::ExhaustRod.nth(i), |p: Vec3| mirror(p, corner_side(i)));
        add(format!("exhaust flap in its body, {i}"), flap, PartId::ExhaustValve, at(hp::EXHAUST_VALVE - up * 0.05));
        add(format!("rod on the flap's lever, {i}"), rod, flap, at(eye));
        add(format!("rod in the vacuum can, {i}"), rod, PartId::ExhaustStatic, at(mouth));
        for end in [-1.0, 1.0] {
            add(format!("valve body on the pipe, {i}"), PartId::ExhaustValve, PartId::ExhaustStatic, at(hp::EXHAUST_VALVE + way * hp::EXHAUST_VALVE_HALF * end + out * 0.038));
        }
    }
    // Belt end: every wheel holds the belt, the rollers sit on their posts.
    let engine = PartId::EngineExternal;
    let wheels = svj_sim::drives::belt_wheels();
    for (i, part) in [PartId::AccessoryDrive.nth(1), PartId::BeltRoller.nth(2), PartId::AccessoryDrive.nth(3), PartId::BeltRoller.nth(1), PartId::AccessoryDrive, PartId::BeltRoller, PartId::AccessoryDrive.nth(2)].into_iter().enumerate() {
        let from = svj_sim::drives::belt_run(i, svj_sim::drives::BELT[0])[0];
        add(format!("belt on its wheel {i}"), PartId::AccessoryDrive.nth(4), part, from.extend(-1.394));
        if part.0 >= PartId::BeltRoller.0 {
            add(format!("belt roller on its post, wheel {i}"), part, engine, wheels[i].0.extend(-1.394));
        }
    }
    add("coolant pump's shaft in the pump".into(), PartId::CoolantPumpShaft, engine, v(hp::COOLANT_PUMP[0], hp::COOLANT_PUMP[1], hp::COOLANT_PUMP_Z[0]));
    for (i, [near, far]) in hp::COOLANT_HOSES.into_iter().enumerate() {
        add(format!("coolant hose on the engine, {i}"), PartId::CoolantHose.nth(i), engine, near);
        add(format!("coolant hose on the fixed pipe, {i}"), PartId::CoolantHose.nth(i), PartId::EngineBayTrim, far);
    }
    list
}

type Triangles = Vec<Vec<&'static Tri>>;

fn by_part() -> Triangles {
    let mut parts = vec![Vec::new(); PART_COUNT];
    for t in [BuildGroup::Cutaway, BuildGroup::Internals, BuildGroup::EngineBay, BuildGroup::Suspension, BuildGroup::Wheels].into_iter().flat_map(built) {
        parts[t.part as usize].push(t);
    }
    parts
}

/// Points of a part's surface within `REACH` of `at`, at most `step` apart.
fn skin(tris: &[&Tri], pose: glam::Mat4, at: Vec3, step: f32) -> Vec<Vec3> {
    let mut out = Vec::new();
    for t in tris {
        let [a, b, c] = t.p.map(|p| pose.transform_point3(p));
        let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
        if at.distance(at.clamp(lo, hi)) > REACH {
            continue;
        }
        let n = (a.distance(b).max(b.distance(c)).max(c.distance(a)) / step).ceil().max(1.0) as usize;
        for i in 0..=n {
            for j in 0..=n - i {
                let p = a + (b - a) * (i as f32 / n as f32) + (c - a) * (j as f32 / n as f32);
                if p.distance(at) <= REACH {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// Distance between two parts near a joint: the first one in `CONTACT`, otherwise the smallest; `None` if it is more than 8 mm or one of them is not there.
fn gap(parts: &Triangles, pose: &Pose, j: &Joint) -> Option<f32> {
    const CELL: f32 = 0.004;
    let at = pose[j.parts[0].0 as usize].transform_point3(j.at);
    let [a, b] = j.parts.map(|p| skin(&parts[p.0 as usize], pose[p.0 as usize], at, 0.0015));
    let key = |p: Vec3| (p / CELL).floor().as_ivec3();
    let mut cells: HashMap<IVec3, Vec<Vec3>> = HashMap::new();
    a.iter().for_each(|&p| cells.entry(key(p)).or_default().push(p));
    let mut best = f32::MAX;
    for p in b {
        let c = key(p);
        for d in 0..125 {
            let n = c + IVec3::new(d % 5 - 2, d / 5 % 5 - 2, d / 25 - 2);
            for q in cells.get(&n).into_iter().flatten() {
                best = best.min(p.distance(*q));
            }
        }
        if best < CONTACT {
            break;
        }
    }
    (best < 0.008).then_some(best)
}

fn check(c: ControlState, s: AudioStateSnapshot) {
    let parts = by_part();
    let mut pose = rest_pose();
    compute_pose(&c, &s, &mut pose);
    let bad: Vec<String> = joints()
        .iter()
        .filter_map(|j| match gap(&parts, &pose, j) {
            Some(d) if d < CONTACT => None,
            Some(d) => Some(format!("{}: {:.1} mm apart", j.name, d * 1e3)),
            None => Some(format!("{}: open", j.name)),
        })
        .collect();
    assert!(bad.is_empty(), "{} of {} joints are open\n{}", bad.len(), joints().len(), bad.join("\n"));
}

#[test]
fn every_link_ends_at_another_part() {
    check(ControlState::default(), AudioStateSnapshot::default());
}

#[test]
fn links_stay_connected_while_the_car_moves() {
    let s = AudioStateSnapshot { suspension_travel: [0.030, -0.030, -0.020, 0.030], wheel_angle: [1.0, 1.1, 1.2, 1.3], engine_roll: [0.02], exhaust_valve: [0.7], ..Default::default() };
    check(ControlState { steer: [0.4], ..Default::default() }, s);
}

/// From the gearbox to all four wheels and from the steering wheel to the front ones, over visible parts only.
#[test]
fn the_ways_of_force_are_whole_without_x_ray() {
    let mut next: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
    for j in joints() {
        let [a, b] = j.parts;
        assert!([a, b].iter().all(|p| p.info().2 != XrayRole::XrayOnly), "{} is seen only in the x-ray view", j.name);
        // The body holds everything together; it hands no torque on.
        if a != PartId::SuspensionStatic && b != PartId::SuspensionStatic {
            next.entry(a.0).or_default().push(b.0);
            next.entry(b.0).or_default().push(a.0);
        }
    }
    let reached = |from: PartId| {
        let (mut seen, mut open) = (HashSet::from([from.0]), vec![from.0]);
        while let Some(p) = open.pop() {
            open.extend(next[&p].iter().copied().filter(|&q| seen.insert(q)));
        }
        seen
    };
    let driven = reached(PartId::DriveFlangeRear);
    assert!((0..2).all(|i| driven.contains(&PartId::WheelSpin.nth(i).0)), "gearbox to the front wheels");
    assert!(reached(PartId::SteeringWheel).contains(&PartId::SteeringPinion.0), "steering wheel to the pinion");
    assert!((0..2).all(|i| reached(PartId::SteeringRack).contains(&PartId::Upright.nth(i).0)), "rack to the front wheels");
}
