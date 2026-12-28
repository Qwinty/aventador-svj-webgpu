use super::*;
use core::f32::consts::{PI, TAU};
use svj_core::{crank, gearbox};

fn posed(c: ControlState, s: AudioStateSnapshot) -> Pose {
    let mut pose = rest_pose();
    compute_pose(&c, &s, &mut pose);
    pose
}

fn at(pose: &Pose, part: PartId, p: Vec3) -> Vec3 {
    pose[part.0 as usize].transform_point3(p)
}

/// A busy but plausible instant, different for every `k`.
fn state(k: usize) -> (ControlState, AudioStateSnapshot) {
    let f = |n: usize, lo: f32, hi: f32| lo + (hi - lo) * ((k * n) as f32 * 0.6180).fract();
    let c = ControlState {
        throttle: [f(3, 0.0, 1.0)],
        brake: [f(61, 0.0, 1.0)],
        steer: [f(5, -0.55, 0.55)],
        nose_lift: [f(7, 0.0, 1.0)],
        door: [f(2, 0.0, 1.0), f(11, 0.0, 1.0)],
        engine_deck: [f(13, 0.0, 1.0)],
        ..Default::default()
    };
    let s = AudioStateSnapshot {
        crank_theta: [f(17, 0.0, 4.0 * PI)],
        input_theta: [f(67, 0.0, 4.0 * PI)],
        clutch: [f(71, 0.0, 1.0)],
        shaft_twist: [f(83, -0.5, 0.5)],
        throttle_effective: [f(73, 0.0, 1.0)],
        exhaust_valve: [f(79, 0.0, 1.0)],
        gear: [(k % 9) as i32 - 1],
        shift_rods: core::array::from_fn(|i| f(89 + 2 * i, -1.0, 1.0)),
        shift_progress: [f(19, 0.0, 1.0)],
        wheel_angle: core::array::from_fn(|i| f(23 + i, 0.0, 900.0)),
        suspension_travel: core::array::from_fn(|i| f(29 + 2 * i, -0.035, 0.035)),
        road_speed_kmh: [f(31, 0.0, 250.0)],
        engine_roll: [f(37, -0.03, 0.03)],
        ..Default::default()
    };
    (c, s)
}

#[test]
fn zero_state_is_the_rest_pose() {
    for (id, m) in posed(ControlState::default(), AudioStateSnapshot::default()).iter().enumerate() {
        let (name, n, _) = PartId(id as u16).info();
        if name.starts_with("Lift") {
            assert_eq!(*m, Mat4::ZERO, "no lift in the floor");
            continue;
        }
        for p in [Vec3::ZERO, Vec3::new(1.0, 1.0, 2.5), Vec3::new(-1.0, 0.3, -2.4)] {
            let moved = m.transform_point3(p).distance(p);
            assert!(moved < 1e-5, "{name}[{n}] moves by {moved}");
        }
    }
}

#[test]
fn an_idle_gearbox_reports_no_shift() {
    // The live snapshot holds shift_progress at 1 between shifts.
    let s = AudioStateSnapshot { shift_progress: [1.0], ..Default::default() };
    for m in posed(ControlState::default(), s) {
        assert!(m == Mat4::ZERO || m.abs_diff_eq(Mat4::IDENTITY, 1e-5));
    }
}

#[test]
fn rods_keep_their_length_and_stay_attached() {
    for k in 0..200 {
        let (c, s) = state(k);
        let pose = posed(c, s);
        for i in 0..4 {
            let h = hp::corner(i);
            let joints = [
                ("lower ball", h.lower_ball, PartId::LowerWishbone, PartId::Upright),
                ("upper ball", h.upper_ball, PartId::UpperWishbone, PartId::Upright),
                ("pushrod foot", h.pushrod_outer, PartId::LowerWishbone, PartId::Pushrod),
                ("pushrod head", h.pushrod_inner, PartId::Rocker, PartId::Pushrod),
                ("damper eye", h.damper_outer, PartId::Rocker, PartId::DamperRod),
                ("tie rod end", h.tie_outboard, PartId::Upright, PartId::TieRod),
                ("drop link head", hp::mirror(hp::ROLL_BAR[i / 2].rocker, hp::corner_side(i)), PartId::Rocker, PartId::DropLink),
                ("drop link foot", hp::mirror(hp::ROLL_BAR[i / 2].arm, hp::corner_side(i)), PartId::AntiRollBar, PartId::DropLink),
                ("outer cv joint", crate::linkage::outer_joint(i), PartId::Upright, PartId::Halfshaft),
            ];
            for (name, p, a, b) in joints {
                let gap = at(&pose, a.nth(i), p).distance(at(&pose, b.nth(i), p));
                assert!(gap < 2e-5, "state {k} corner {i}: {name} opens by {gap}");
            }
            let fixed = pose[PartId::MonocoqueStatic.0 as usize];
            for (part, p) in [
                (PartId::LowerWishbone, h.lower_inboard[0]),
                (PartId::LowerWishbone, h.lower_inboard[1]),
                (PartId::UpperWishbone, h.upper_inboard[0]),
                (PartId::UpperWishbone, h.upper_inboard[1]),
                (PartId::Rocker, h.rocker_pivot),
                (PartId::DamperBody, h.damper_inner),
            ] {
                assert!(at(&pose, part.nth(i), p).distance(fixed.transform_point3(p)) < 2e-5);
            }
            // Rigid parts: no scale anywhere except in the spring.
            for part in [PartId::Pushrod, PartId::TieRod, PartId::Upright, PartId::LowerWishbone, PartId::DamperRod, PartId::Halfshaft] {
                let det = pose[part.nth(i).0 as usize].determinant();
                assert!((det - 1.0).abs() < 1e-4, "{:?} {det}", part.info());
            }
        }
        for cyl in 0..12 {
            let (pin, wrist) = (crank::pin_position(cyl, 0.0), crank::wrist_pin_position(cyl, 0.0));
            let rod = PartId::Conrod.nth(cyl);
            assert!(at(&pose, rod, pin).distance(at(&pose, PartId::Crankshaft, pin)) < 2e-5);
            assert!(at(&pose, rod, wrist).distance(at(&pose, PartId::Piston.nth(cyl), wrist)) < 2e-5);
        }
    }
}

#[test]
fn tyres_stay_on_the_floor() {
    for k in 0..200 {
        let (c, s) = state(k);
        let pose = posed(c, s);
        for i in 0..4 {
            let hub = hp::corner(i).hub;
            let now = at(&pose, PartId::WheelSpin.nth(i), hub);
            assert!((now.y - hub.y).abs() < 1e-5, "state {k} corner {i}: {now}");
            // The hub sits 0.14 m outboard of the kingpin, so full lock swings it about 0.08 m.
            assert!(now.distance(hub) < 0.09, "state {k} corner {i} wanders to {now}");
        }
    }
}

/// On the lift the wheels hang and leave the floor, the pads stay at the jacking points, and nothing rocks.
#[test]
fn the_lift_carries_the_car() {
    for k in 0..200 {
        let (mut c, s) = state(k);
        for raise in [0.2f32, 0.36, 0.5, 0.75, 1.0] {
            c.lift = [raise];
            let (pose, up) = (posed(c, s), lift::at(raise));
            for i in 0..4 {
                let h = hp::corner(i);
                let hub = at(&pose, PartId::WheelSpin.nth(i), h.hub);
                assert!((hub.y - h.hub.y - up.wheels).abs() < 2e-5, "state {k} raised {raise}, corner {i}: {hub}");
                let gap = at(&pose, PartId::LowerWishbone.nth(i), h.lower_ball).distance(at(&pose, PartId::Upright.nth(i), h.lower_ball));
                assert!(gap < 2e-5, "state {k} raised {raise}, corner {i} opens by {gap}");
                let point = lift::points()[i];
                let pad = at(&pose, PartId::LiftPad, point.with_y(lift::PAD));
                assert!((pad.y - up.pad).abs() < 1e-5);
                if up.carried == 1.0 {
                    let gap = at(&pose, PartId::Tub, point).y - pad.y;
                    assert!(gap.abs() < 2e-5, "state {k} raised {raise}: pad {i} is {gap} off");
                }
            }
        }
    }
}

#[test]
fn bump_compresses_the_damper_and_spring() {
    for i in 0..4 {
        let h = hp::corner(i);
        let length = |t: f32| {
            let mut s = AudioStateSnapshot::default();
            s.suspension_travel = [t; 4];
            let pose = posed(ControlState::default(), s);
            at(&pose, PartId::DamperRod.nth(i), h.damper_outer).distance(at(&pose, PartId::DamperBody.nth(i), h.damper_inner))
        };
        let (droop, rest, bump) = (length(-0.03), length(0.0), length(0.03));
        assert!(bump < rest - 0.004 && rest < droop - 0.004, "corner {i}: {droop} {rest} {bump}");
    }
}

#[test]
fn nose_lift_raises_only_the_nose() {
    let pose = posed(ControlState { nose_lift: [1.0], ..Default::default() }, AudioStateSnapshot::default());
    let tip = Vec3::new(0.0, dims::SPLITTER_CLEARANCE, dims::NOSE_Z);
    let rise = at(&pose, PartId::ShellStatic, tip).y - tip.y;
    assert!((rise - dims::NOSE_LIFT).abs() < 1e-3, "{rise}");
    let rear = Vec3::new(0.0, 0.3, dims::REAR_AXLE_Z);
    assert!(at(&pose, PartId::ShellStatic, rear).distance(rear) < 5e-3);
}

#[test]
fn positive_steer_turns_the_front_wheels_left() {
    for angle in [-0.5f32, -0.1, 0.1, 0.5] {
        let pose = posed(ControlState { steer: [angle], ..Default::default() }, AudioStateSnapshot::default());
        let nose = |i: usize| pose[PartId::Upright.nth(i).0 as usize].transform_vector3(Vec3::Z);
        let heading = |v: Vec3| v.x.atan2(v.z);
        let mean = 0.5 * (heading(nose(0)) + heading(nose(1)));
        assert!((mean - angle).abs() < 0.01, "{angle}: {mean}");
        // Counter-phase rear steering at standstill, never more than three degrees.
        let rear = 0.5 * (heading(nose(2)) + heading(nose(3)));
        assert!(rear * angle < 0.0 && rear.abs() < 0.0530, "{angle}: rear {rear}");
        // The driver sees the top of the wheel move the same way.
        let top = Vec3::new(hp::STEERING_WHEEL.x, hp::STEERING_WHEEL.y + 0.15, hp::STEERING_WHEEL.z + 0.055);
        let small = posed(ControlState { steer: [angle * 0.05], ..Default::default() }, AudioStateSnapshot::default());
        assert!((at(&small, PartId::SteeringWheel, top).x - top.x) * angle > 0.0);
    }
}

#[test]
fn struts_follow_their_doors() {
    for open in [0.0f32, 0.3, 0.7, 1.0] {
        let pose = posed(ControlState { door: [open; 2], ..Default::default() }, AudioStateSnapshot::default());
        for i in 0..2 {
            let [a, b] = hp::DOOR_STRUT_L.map(|p| hp::mirror(p, hp::corner_side(i)));
            assert!(at(&pose, PartId::DoorStrutBody.nth(i), a).distance(a) < 1e-5);
            assert!(at(&pose, PartId::DoorStrutRod.nth(i), b).distance(at(&pose, PartId::DoorL.nth(i), b)) < 1e-5);
        }
    }
}

/// Everything but the cover itself stays where it is when the engine is uncovered.
#[test]
fn only_the_cover_comes_off() {
    let shut = posed(Default::default(), AudioStateSnapshot::default());
    for open in [0.1f32, 0.5, 1.0] {
        let pose = posed(ControlState { engine_deck: [open], ..Default::default() }, AudioStateSnapshot::default());
        let moved: Vec<usize> = (0..pose.len()).filter(|&k| pose[k] != shut[k]).collect();
        assert_eq!(moved, [PartId::EngineDeck.0 as usize]);
    }
}

#[test]
fn doors_open_symmetrically() {
    let pose = posed(ControlState { door: [1.0, 1.0], ..Default::default() }, AudioStateSnapshot::default());
    let l = at(&pose, PartId::DoorL, Vec3::new(0.95, 0.5, -0.3));
    let r = at(&pose, PartId::DoorR, Vec3::new(-0.95, 0.5, -0.3));
    assert!(l.distance(hp::mirror(r, -1.0)) < 1e-5, "{l} {r}");
    assert!(l.y > 1.3 && l.x > 0.95);
}

#[test]
fn gear_teeth_give_the_factory_ratios() {
    for (g, [driver, driven]) in powertrain::GEAR_TEETH.into_iter().enumerate() {
        let ratio = driven as f32 / driver as f32;
        assert!((ratio - dims::GEAR_RATIOS[g]).abs() < 1.5e-3, "gear {g}: {ratio}");
    }
    assert!((drives::rear_turns() as f32 - dims::FINAL_DRIVE_REAR * dims::REAR_STEP).abs() < 1e-3);
    let [pinion, crown] = drives::FRONT_BEVEL_TEETH;
    assert!((crown as f32 / pinion as f32 - dims::FINAL_DRIVE_FRONT).abs() < 1e-3);
}

/// Rolling straight on, the propeller shaft leads the front axle's half of the coupling by 0.7 %.
#[test]
fn the_coupling_hardly_slips_on_a_straight_road() {
    // Half a metre: less than one turn of either shaft.
    let wheel_angle = [dims::FRONT_TIRE_RADIUS, dims::FRONT_TIRE_RADIUS, dims::REAR_TIRE_RADIUS, dims::REAR_TIRE_RADIUS].map(|r| 0.5 / r);
    let pose = posed(Default::default(), AudioStateSnapshot { wheel_angle, ..Default::default() });
    let turned = |p: PartId| {
        let x = pose[p.0 as usize].transform_vector3(Vec3::X);
        (-x.y).atan2(x.x).rem_euclid(TAU)
    };
    let slip = turned(PartId::HaldexClutch) / turned(PartId::FrontInputShaft) - 1.0;
    assert!((slip - 0.007).abs() < 1e-3, "{slip}");
}

/// Both snapshot angles wrap; nothing visible may jump when they do.
#[test]
fn angle_wraps_are_invisible() {
    let turn = |theta: f32| AudioStateSnapshot { crank_theta: [theta], input_theta: [theta], ..Default::default() };
    let (before, after) = (posed(Default::default(), turn(4.0 * PI)), posed(Default::default(), turn(0.0)));
    let new = [PartId::ReverseIdler, PartId::TimingChain, PartId::IntakeFollowers, PartId::ExhaustFollowers].map(|p| p.0 as usize);
    for part in (84..137).chain([137, 138, new[0]]).chain(new[1]..new[1] + 12).chain(new[2]..new[3] + 12) {
        assert!(before[part].abs_diff_eq(after[part], 1e-4), "part {part}");
    }
    for (g, [_, driven]) in powertrain::GEAR_TEETH.into_iter().enumerate() {
        let x = before[PartId::GearIdler.nth(g).0 as usize].transform_vector3(Vec3::X);
        let teeth = x.y.atan2(x.x) / TAU * driven as f32;
        assert!((teeth - teeth.round()).abs() < 1e-3, "gear {g} lands {teeth} teeth on");
    }
}

#[test]
fn valves_open_into_the_cylinder() {
    for cyl in 0..12 {
        let peak = crank::firing_angle(cyl) + 470f32.to_radians();
        let s = AudioStateSnapshot { crank_theta: [peak % (4.0 * PI)], ..Default::default() };
        let pose = posed(Default::default(), s);
        let head = crank::bore_axis(cyl) * 0.25;
        let moved = at(&pose, PartId::IntakeValves.nth(cyl), head) - head;
        let rest_lift = crank::valve_lift(cyl, 0.0, true);
        assert!(moved.dot(crank::bore_axis(cyl)) <= 1e-6 - (0.0115 - rest_lift) * 0.95, "cyl {}: {moved}", cyl + 1);
    }
}

/// The pad of every finger stays on its stem tip, whatever the lift.
#[test]
fn followers_ride_on_the_stem_tips() {
    for k in 0..60 {
        let (c, s) = state(k);
        let pose = posed(c, s);
        for cyl in 0..12 {
            for (intake, valve, finger) in [(true, PartId::IntakeValves, PartId::IntakeFollowers), (false, PartId::ExhaustValves, PartId::ExhaustFollowers)] {
                let [base, _, z] = drives::stem_frame(cyl, intake);
                let open = crank::valve_lift(cyl, 0.0, intake);
                // Points of the rest pose: stem tip, and the middle of the pad's arc.
                let tip = base + z * (drives::VALVE_TIP - open);
                let pad = drives::follower(cyl, intake, open).transform_point3(base + z * (drives::VALVE_TIP + drives::PAD_R));
                let now = at(&pose, finger.nth(cyl), pad) - at(&pose, valve.nth(cyl), tip);
                let stem = pose[valve.nth(cyl).0 as usize].transform_vector3(z);
                assert!((now.dot(stem) - drives::PAD_R).abs() < 1e-5, "state {k} cylinder {cyl}: {now}");
                let aside = (now - stem * now.dot(stem)).length();
                assert!(aside < 0.0025, "state {k} cylinder {cyl}: the pad is {aside} off the stem");
            }
        }
    }
}

/// Stretches of chain hand over to each other without a visible step.
#[test]
fn chains_stay_closed() {
    for k in 0..60 {
        let (c, s) = state(k);
        let pose = posed(c, s);
        for bank in 0..2 {
            for i in 0..3 {
                let [from, to] = drives::chain_run(bank, i).map(|p| p.extend(0.0));
                let part = PartId::TimingChain.nth(bank * 6 + i);
                let next = PartId::TimingChain.nth(bank * 6 + (i + 1) % 3);
                for (wheel, p) in [(part, from), (next, to)] {
                    let gap = at(&pose, wheel, p).distance(at(&pose, part.nth(3), p));
                    assert!(gap < 4e-4, "state {k} bank {bank} run {i}: {gap}");
                }
            }
        }
    }
}

#[test]
fn driveline_and_exhaust_follow_the_engine_mounts() {
    let s = AudioStateSnapshot { engine_roll: [-0.03], wheel_angle: [3.0; 4], ..Default::default() };
    let pose = posed(Default::default(), s);
    let [rear, front] = drives::prop_line();
    assert!(at(&pose, PartId::PropShaft, rear).distance(at(&pose, PartId::GearOutputShaft, rear)) < 1e-4);
    assert!(at(&pose, PartId::PropShaft, front).distance(at(&pose, PartId::HaldexClutch, front)) < 1e-4);
    let [engine, body] = hp::EXHAUST_FLEX_L;
    assert!(at(&pose, PartId::ExhaustFlex, engine).distance(at(&pose, PartId::ExhaustHeaders, engine)) < 1e-5);
    assert!(at(&pose, PartId::ExhaustFlex, body).distance(body) < 2e-3);
}

/// From the gearbox round the engine to the differential: equal wheels keep the speed, and the step is the factory's.
#[test]
fn the_side_shaft_hands_the_drive_on() {
    let pose = posed(Default::default(), AudioStateSnapshot { wheel_angle: [0.1; 4], ..Default::default() });
    let turn = |p: PartId| {
        let x = pose[p.0 as usize].transform_vector3(Vec3::X);
        x.y.atan2(x.x)
    };
    let output = turn(PartId::GearOutputShaft);
    assert!(output < -0.3, "{output}");
    assert!((turn(PartId::RearShaft) - output).abs() < 1e-5 && (turn(PartId::RearStepIdler) + output).abs() < 1e-5);
    let step = -output / turn(PartId::RearPinion);
    assert!((step - dims::REAR_STEP).abs() < 2e-3, "{step}");
}

/// The rear differential rolls with the engine: its driveshafts go along at the inner end and stay in the hub at the outer.
#[test]
fn rear_driveshafts_follow_the_rolling_engine() {
    for (roll, travel) in [(-0.03f32, 0.0f32), (0.03, 0.0), (0.03, 0.03), (-0.03, -0.03)] {
        let pose = posed(Default::default(), AudioStateSnapshot { engine_roll: [roll], suspension_travel: [travel; 4], ..Default::default() });
        for i in 0..2 {
            let (inner, outer) = (hp::corner(2 + i).halfshaft_inboard, crate::linkage::outer_joint(2 + i));
            let shaft = PartId::Halfshaft.nth(2 + i);
            let hub = at(&pose, PartId::Upright.nth(2 + i), outer);
            assert!(at(&pose, shaft, outer).distance(hub) < 1e-4, "outer end, roll {roll}, travel {travel}");
            // The inner joint lets the shaft slide along itself, not leave it sideways.
            let cup = at(&pose, PartId::RearAxleFlange.nth(i), inner);
            let off = at(&pose, shaft, inner) - cup;
            let along = (cup - hub).normalize();
            assert!(off.reject_from_normalized(along).length() < 1e-4 && off.length() < 3.5e-3, "inner end {off}, roll {roll}, travel {travel}");
        }
    }
}

/// Hoses between the rolling engine and the car keep both their ends.
#[test]
fn hoses_hold_on_to_engine_and_car() {
    let hoses = || (0..3).map(|i| (PartId::OilHose.nth(i), hp::OIL_HOSES[i])).chain((0..2).map(|i| (PartId::CoolantHose.nth(i), hp::COOLANT_HOSES[i])));
    for roll in [-0.03f32, 0.03] {
        let pose = posed(Default::default(), AudioStateSnapshot { engine_roll: [roll], ..Default::default() });
        for (part, [engine, body]) in hoses() {
            assert!(at(&pose, part, engine).distance(at(&pose, PartId::EngineExternal, engine)) < 1e-5, "{:?}", part.info());
            let off = at(&pose, part, body).distance(body);
            assert!(off < 2e-3, "{:?} leaves the car by {off} at roll {roll}", part.info());
        }
    }
}

#[test]
fn parts_that_move_together() {
    let poses: Vec<Pose> = (1..40)
        .map(|k| {
            let (mut c, mut s) = state(k);
            let f = |n: usize| ((k * n) as f32 * 0.6180).fract();
            (c.front_hood, c.side_intake, c.start_cover, c.start_button) = ([f(41)], [f(43)], [f(47)], [f(53)]);
            c.ala = core::array::from_fn(|i| f(59 + 2 * i));
            c.lift = [f(97)];
            s.shift_cut = [(k % 2) as f32];
            posed(c, s)
        })
        .collect();
    let together = |a: PartId, b: PartId| poses.iter().all(|p| p[a.0 as usize].abs_diff_eq(p[b.0 as usize], 0.0));
    let part = |i: usize| PartId(i as u16);
    let mut missed = vec![];
    for i in 0..svj_core::PART_COUNT {
        let lead = part(i).moves_with();
        assert_eq!(lead.moves_with(), lead);
        assert!(together(part(i), lead), "{:?} leaves {:?}", part(i).info(), lead.info());
        // Parts seen only in the x-ray view are not worth a mention.
        // Nor is the rig of the tests.
        let waits = |p: PartId| p == PartId::TestRig;
        let shown = |p: PartId| p.info().2 as u32 != 3 && !waits(p);
        missed.extend((0..i).map(part).filter(|&o| o == o.moves_with() && lead == part(i) && shown(o) && shown(lead) && together(o, lead)).map(|o| (o.info(), lead.info())));
    }
    assert!(missed.is_empty(), "also move together: {missed:?}");
}

#[test]
fn the_rockers_twist_the_anti_roll_bars() {
    // Turn of each half of a bar about its axis, in the body's frame.
    let turns = |travel: [f32; 4]| -> [f32; 4] {
        let pose = posed(ControlState::default(), AudioStateSnapshot { suspension_travel: travel, ..Default::default() });
        let body = pose[PartId::SuspensionStatic.0 as usize].inverse();
        core::array::from_fn(|i| {
            let y = (body * pose[PartId::AntiRollBar.nth(i).0 as usize]).transform_vector3(Vec3::Y);
            y.z.atan2(y.y)
        })
    };
    let (both, lean) = (turns([0.035; 4]), turns([0.035, -0.035, 0.035, -0.035]));
    for axle in [0, 2] {
        assert!(both[axle].abs() > 0.06, "35 mm of bump turn the bar by {}", both[axle]);
        assert!((both[axle] - both[axle + 1]).abs() < 1e-3, "equal bump does not twist it");
        assert!((lean[axle] - lean[axle + 1]).abs() > 0.12, "one wheel up, one down: twist {}", lean[axle] - lean[axle + 1]);
    }
}

#[test]
fn the_steering_wheel_turns_the_pinion() {
    use crate::steering::{pins, pose, shafts};
    let [column, shaft, pinion] = shafts();
    let rest = pins();
    let mut last = 0.0;
    let mut uneven: f32 = 0.0;
    for k in 1..=720 {
        let angle = k as f32 / 720.0 * 2.0 * TAU;
        let [upper, middle, lower, end] = pose(angle);
        // Both pins of a cross sit in the forks of the two shafts it links.
        let wheel = rotate_about(Vec3::ZERO, column, angle);
        for (cross, before, after, [a, b]) in [(upper, wheel, middle, rest[0]), (lower, middle, end, rest[1])] {
            assert!(cross.transform_vector3(a).distance(before.transform_vector3(a)) < 1e-4);
            assert!(cross.transform_vector3(b).distance(after.transform_vector3(b)) < 1e-4);
        }
        for (m, at) in [(middle, hp::STEERING_JOINTS[0]), (middle, hp::STEERING_JOINTS[1]), (end, hp::STEERING_JOINTS[1])] {
            assert!(m.transform_point3(at).distance(at) < 1e-5);
        }
        assert!(middle.transform_vector3(shaft).distance(shaft) < 1e-4);
        let side = pinion.any_orthonormal_vector();
        let to = end.transform_vector3(side);
        let turn = side.cross(to).dot(pinion).atan2(side.dot(to));
        let step = (turn - last + PI).rem_euclid(TAU) - PI;
        assert!(step > 0.0, "the pinion always follows the wheel");
        last += step;
        uneven = uneven.max((last - angle).abs());
    }
    assert!((last - 2.0 * TAU).abs() < 1e-3, "turn for turn");
    // The upper bend is the sharper one, so a little unevenness stays.
    assert!(uneven < 0.10, "{uneven}");
}

/// The clutch parts the crank from everything behind it: closed, the discs may turn with the plate; open, they need not.
#[test]
fn the_clutch_stands_between_crank_and_gearbox() {
    let turn = |pose: &Pose, p: PartId| {
        let x = pose[p.0 as usize].transform_vector3(Vec3::X);
        x.y.atan2(x.x)
    };
    let pose = posed(Default::default(), AudioStateSnapshot { crank_theta: [1.0], input_theta: [0.4], ..Default::default() });
    for (part, angle) in [(PartId::Crankshaft, 1.0), (PartId::ClutchFlywheel, 1.0), (PartId::ClutchPlate, 1.0), (PartId::ClutchDiscs, 0.4), (PartId::GearInputShaft, 0.4)] {
        assert!((turn(&pose, part) - angle).abs() < 1e-5, "{part:?}: {}", turn(&pose, part));
    }
    for (g, [driver, driven]) in powertrain::GEAR_TEETH.into_iter().enumerate().skip(1) {
        assert!((turn(&pose, PartId::GearIdler.nth(g)) + 0.4 * driver as f32 / driven as f32).abs() < 1e-5, "gear {g}");
    }
    let closed = posed(Default::default(), AudioStateSnapshot { clutch: [1.0], ..Default::default() });
    assert!((at(&closed, PartId::ClutchPlate, Vec3::ZERO).z + powertrain::CLUTCH_LIFT).abs() < 1e-6, "it presses towards the flywheel");
    for part in [PartId::ClutchRelease, PartId::ClutchFingers] {
        assert!((at(&closed, part, Vec3::ZERO).z - powertrain::RELEASE_TRAVEL).abs() < 1e-6, "the bearing lets go of the fingers");
    }
}

#[test]
fn the_brake_pedal_closes_the_pads() {
    let pose = posed(ControlState { brake: [1.0], ..Default::default() }, Default::default());
    let pad = Vec3::new(0.452, 0.379, 0.953);
    let way = at(&pose, PartId::BrakePedal, pad) - pad;
    assert!((0.010..0.016).contains(&way.z) && way.y.abs() < 0.010, "{way}");
    for i in 0..4 {
        for face in [-1.0f32, 1.0] {
            let half = 0.5 * dims::ROTOR_THICKNESS;
            let plane = hp::corner(i).hub.x + hp::corner_side(i) * hp::ROTOR_PLANE[i / 2];
            let p = hp::corner(i).hub.with_x(plane + face * (half + hp::PAD_AIR));
            let air = (at(&pose, PartId::BrakePads.nth(i), p).x - plane) * face - half;
            assert!((0.0..5e-5).contains(&air), "corner {i}: {air}");
        }
    }
}

/// Every shift the paddles can ask for, and the skips a demonstration may show.
fn every_shift() -> impl Iterator<Item = (i32, i32)> {
    (-1..=7).flat_map(|a| (-1..=7).map(move |b| (a, b))).filter(|(a, b)| a != b)
}

/// The rods through a shift that began at `from`, in 400 steps.
fn course(from: [f32; 4], to: i32) -> Vec<[f32; 4]> {
    (0..=400).map(|k| gearbox::rods(from, to, k as f32 / 400.0)).collect()
}

fn in_gear(gear: i32) -> [f32; 4] {
    gearbox::rods([0.0; 4], gear, 1.0)
}

/// Fails if two sleeves hold a gear at once, a rod jumps, or the shift does not end in `to`.
fn check_course(what: &str, course: &[[f32; 4]], to: i32) {
    for (k, rods) in course.iter().enumerate() {
        let held: Vec<i32> = gearbox::held(*rods).into_iter().flatten().collect();
        assert!(held.len() < 2, "{what}: {held:?} are in together at step {k}: {rods:?}");
        assert!(rods.iter().all(|r| r.abs() <= 1.0 + 1e-6), "{what}: too far at step {k}: {rods:?}");
    }
    for w in course.windows(2) {
        assert!((0..4).all(|i| (w[1][i] - w[0][i]).abs() < 0.02), "{what}: a rod jumps from {:?} to {:?}", w[0], w[1]);
    }
    let end = course.last().unwrap();
    assert!((0..4).all(|i| (end[i] - in_gear(to)[i]).abs() < 1e-6), "{what} ends at {end:?}");
}

#[test]
fn no_shift_ever_has_two_gears_in() {
    for (from, to) in every_shift() {
        let course = course(in_gear(from), to);
        assert_eq!(course[0], in_gear(from));
        check_course(&format!("{from} to {to}"), &course, to);
    }
    assert_eq!(in_gear(0), [0.0; 4]);
}

/// What the ISR is for: one rod is still on its way out while the other already goes to its ring.
#[test]
fn neighbouring_shifts_overlap() {
    for low in 1..7 {
        for (from, to) in [(low, low + 1), (low + 1, low)] {
            let ((out, _), (into, side)) = (gearbox::rod_of(from).unwrap(), gearbox::rod_of(to).unwrap());
            assert_ne!(out, into, "{from} and {to} hang on one rod");
            let course = course(in_gear(from), to);
            let both = course.windows(2).filter(|w| w[1][out].abs() < w[0][out].abs() && (w[1][into] - w[0][into]) * side > 0.0).count();
            assert!(both > 80, "{from} to {to}: both rods move for {both} of 400 steps");
            // The new sleeve stands at its ring before the engine changes ratio, and takes hold only after that.
            let swap = (gearbox::SWAP * 400.0) as usize;
            assert!((course[swap][into] * side - gearbox::SYNCHRO).abs() < 1e-3 && course[swap][out].abs() < 1e-6);
        }
    }
}

#[test]
fn shifts_on_one_rod_follow_each_other() {
    let rod = |gear: i32| gearbox::rod_of(gear).map(|r| r.0);
    let mut seen = 0;
    for (from, to) in every_shift().filter(|&(a, b)| rod(a).is_some() && rod(a) == rod(b)) {
        let (rod, side) = gearbox::rod_of(to).unwrap();
        let course = course(in_gear(from), to);
        assert!(course.windows(2).all(|w| (w[1][rod] - w[0][rod]) * side >= -1e-6), "{from} to {to}: the rod turns back");
        let middle = course.iter().position(|r| r[rod] * side >= -1e-6).unwrap();
        assert!(middle > 100 && middle < (gearbox::SWAP * 400.0) as usize, "{from} to {to}: out at step {middle}");
        assert!(course.iter().all(|r| (0..4).all(|i| i == rod || r[i] == 0.0)), "no other rod moves");
        seen += 1;
    }
    assert_eq!(seen, 8, "1 and 3, 2 and 4, 5 and 7, 6 and R, both ways");
}

/// A new shift takes the rods from wherever the last one left them.
#[test]
fn a_shift_broken_off_by_the_next_stays_safe() {
    for (from, to) in every_shift() {
        let first = course(in_gear(from), to);
        for at in (0..=400).step_by(20) {
            for next in -1..=7 {
                check_course(&format!("{from} to {to}, at {at} on to {next}"), &course(first[at], next), next);
            }
        }
    }
}

/// The belt touches every wheel, crosses nothing and drives all of them the right way.
#[test]
fn the_belt_goes_round_all_its_wheels() {
    use drives::{belt_radius, belt_run, belt_wheels, BELT};
    let w = belt_wheels();
    let run = |i: usize| belt_run(i % w.len(), BELT[0]);
    let mut turned = 0.0f32;
    for (i, &(c, r, side)) in w.iter().enumerate() {
        let ([from, to], next) = (run(i), run(i + 1));
        let dir = |r: [svj_core::glam::Vec2; 2]| (r[1] - r[0]).normalize();
        assert!((from.distance(c) - belt_radius(w[i], BELT[0]).abs()).abs() < 1e-6);
        // Round the next wheel it bends towards that wheel, and holds it over a fair part of its rim.
        let bend = dir([from, to]).angle_to(dir(next)).to_degrees();
        let (_, _, way) = w[(i + 1) % w.len()];
        assert!(bend * way > if way > 0.0 { 110.0 } else { 30.0 }, "wheel {}: {bend}", (i + 1) % w.len());
        turned += bend;
        // No straight run comes near any other wheel.
        for (k, &(o, radius, _)) in w.iter().enumerate().filter(|&(k, _)| k != i && k != (i + 1) % w.len()) {
            let t = ((o - from).dot(to - from) / from.distance_squared(to)).clamp(0.0, 1.0);
            assert!(from.lerp(to, t).distance(o) > radius + 0.010, "run {i} at wheel {k}");
        }
        assert!(r > 0.0 && side.abs() == 1.0);
    }
    assert!((turned - 360.0).abs() < 0.01, "{turned}");
    // The crank starts over after two turns: each wheel looks as before then (bolts of the pump, webs of the rollers).
    let whole = |r: f32, marks: f32| { let n = 2.0 * drives::PULLEYS[1].1 / r * marks; (n - n.round()).abs() < 1e-3 };
    assert!(whole(drives::PULLEYS[0].1, 3.0) && whole(drives::PULLEYS[2].1, 1.0) && whole(drives::PULLEYS[3].1, 1.0));
    assert!(drives::ROLLERS.iter().all(|r| whole(r.1, 1.0)));
}
