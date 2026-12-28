//! Behaviour of the whole engine through its public surface: controls in, samples and snapshot out.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use svj_audio::drivetrain::{Drivetrain, TORQUE_CURVE};
use svj_audio::dsp::curve;
use svj_audio::Engine;
use core::f32::consts::TAU;
use svj_core::glam::Vec3;
use svj_core::{dims, AudioStateSnapshot, ControlState, PartId};
use svj_sim::drives::rear_turns;
use svj_sim::powertrain::GEAR_TEETH;
use svj_sim::{compute_pose, rest_pose};

const RATE: f32 = 48_000.0;
const BLOCK: usize = 128;

thread_local! { static ALLOCATIONS: Cell<usize> = const { Cell::new(0) }; }
struct Counting;
// SAFETY: forwards to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.set(ALLOCATIONS.get() + 1);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        System.dealloc(p, layout);
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

struct Rig {
    engine: Engine,
    control: ControlState,
    /// Hash of every sample so far, and the loudest one.
    hash: u64,
    peak: f32,
}

impl Rig {
    fn new(mode: u32) -> Self {
        let control = ControlState {
            drive_mode: [mode],
            master_volume: [1.0],
            listener_pos: [1.3, 1.25, -5.4],
            listener_forward: [-0.3, -0.1, 1.0],
            ..Default::default()
        };
        Self { engine: Engine::new(RATE), control, hash: 0, peak: 0.0 }
    }
    fn running(mode: u32) -> Self {
        let mut rig = Self::new(mode);
        rig.control.start_stop_count[0] = 1;
        rig.run(4.0);
        assert_eq!(rig.snap().engine_state[0], 2);
        rig
    }
    fn snap(&self) -> &AudioStateSnapshot {
        self.engine.snapshot()
    }
    fn block(&mut self) {
        let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
        self.engine.process(&self.control, &mut l, &mut r);
        for v in l.iter().chain(&r) {
            assert!(v.is_finite(), "sample {v} at {:?}", self.snap());
            assert!(v.abs() < 1.0, "clips at {v}");
            self.hash = (self.hash ^ v.to_bits() as u64).wrapping_mul(0x100_0000_01b3);
            self.peak = self.peak.max(v.abs());
        }
        let s = *self.snap();
        for v in [s.rpm[0], s.torque[0], s.exhaust_temp[0], s.exhaust_valve[0], s.overrun_flash[0], s.road_speed_kmh[0]] {
            assert!(v.is_finite() && !v.is_subnormal(), "{s:?}");
        }
        assert!(s.cylinder_pressure.iter().all(|p| (0.01..180.0).contains(p)), "{s:?}");
        assert!(s.wheel_angle.iter().chain(&s.suspension_travel).all(|v| v.is_finite()));
        assert!((0.0..4.0 * std::f32::consts::PI + 1e-4).contains(&s.crank_theta[0]));
        assert!((0.0..9100.0).contains(&s.rpm[0]), "{}", s.rpm[0]);
    }
    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * RATE / BLOCK as f32) as usize {
            self.block();
        }
    }
    fn until(&mut self, limit_s: f32, what: &str, done: impl Fn(&AudioStateSnapshot) -> bool) -> f32 {
        for i in 0..(limit_s * RATE / BLOCK as f32) as usize {
            if done(self.snap()) {
                return i as f32 * BLOCK as f32 / RATE;
            }
            self.block();
        }
        panic!("no {what} within {limit_s} s: {:?}", self.snap());
    }
    /// Through the gears at full throttle until `gear` is in.
    fn climb_to(&mut self, gear: i32) {
        self.control.shift_up_count[0] += 1;
        self.until(1.0, "first gear", |s| s.gear[0] == 1 && s.shift_progress[0] == 1.0);
        self.control.throttle[0] = 1.0;
        for g in 2..=gear {
            self.until(20.0, "revs", |s| s.rpm[0] > 7800.0);
            self.control.shift_up_count[0] += 1;
            self.until(1.0, "upshift", |s| s.gear[0] == g && s.shift_progress[0] == 1.0);
        }
    }
}

#[test]
fn silent_until_started() {
    let mut rig = Rig::new(2);
    rig.run(0.5);
    // The denormal guard leaves a floor far below the last bit of any converter.
    assert!(rig.peak < 1e-6, "{}", rig.peak);
    assert_eq!((rig.snap().rpm[0], rig.snap().engine_state[0]), (0.0, 0));
}

#[test]
fn starts_flares_idles_and_stops() {
    let mut rig = Rig::new(2);
    rig.control.start_stop_count[0] = 1;
    rig.run(0.3);
    assert_eq!(rig.snap().engine_state[0], 1, "cranking");
    let mut top = 0.0f32;
    for _ in 0..1500 {
        rig.block();
        top = top.max(rig.snap().rpm[0]);
    }
    assert!((2000.0..3200.0).contains(&top), "flare to {top}");
    rig.run(12.0);
    let mut sum = 0.0;
    for _ in 0..750 {
        rig.block();
        sum += rig.snap().rpm[0];
    }
    let idle = sum / 750.0;
    assert!((idle - dims::IDLE_RPM).abs() < 25.0, "idles at {idle}");
    rig.control.start_stop_count[0] += 1;
    rig.until(4.0, "standstill", |s| s.engine_state[0] == 0 && s.rpm[0] == 0.0);
    rig.run(3.0);
    rig.peak = 0.0;
    rig.run(0.2);
    assert!(rig.peak < 1e-4, "still sounding at {}", rig.peak);
}

/// How far the left shoulder, a metre out, stands above its rest height, mm.
fn left_shoulder(s: &AudioStateSnapshot) -> f32 {
    let t = s.suspension_travel;
    assert!((t[0] + t[1]).abs() + (t[2] + t[3]).abs() < 1e-6, "standing still it only rolls: {t:?}");
    -t[2] / dims::REAR_HUB_X * 1e3
}

#[test]
fn a_blip_rocks_the_car_by_millimetres_and_it_settles() {
    let mut rig = Rig::running(1);
    rig.run(3.0);
    let mut watch = |seconds: f32, pedal: f32| {
        rig.control.throttle[0] = pedal;
        let (mut lo, mut hi, mut block) = (f32::MAX, f32::MIN, 0.0f32);
        for _ in 0..(seconds * RATE / BLOCK as f32) as usize {
            rig.block();
            let y = left_shoulder(rig.snap());
            (lo, hi) = (lo.min(y), hi.max(y));
            block = block.max(rig.snap().engine_roll[0].abs());
        }
        (lo, hi, block)
    };
    let (lo, hi, _) = watch(1.0, 0.0);
    assert!(hi - lo < 0.2, "trembles by {} mm at idle", hi - lo);
    // The crank turns towards +Y from +X, so the block and the car lean to the left as it speeds up.
    let (down, _, block) = watch(0.45, 1.0);
    assert!((-4.5..-1.5).contains(&down), "leans {down} mm");
    assert!((0.004..0.016).contains(&block), "engine turns {block} rad on its mounts");
    let (_, back, _) = watch(0.8, 0.0);
    assert!((0.4..3.5).contains(&back), "swings back {back} mm");
    watch(2.5, 0.0);
    let (lo, hi, _) = watch(1.0, 0.0);
    assert!(hi - lo < 0.3, "still swinging by {} mm", hi - lo);
}

#[test]
fn a_stopped_car_comes_to_rest_exactly() {
    let mut rig = Rig::running(1);
    rig.control.start_stop_count[0] += 1;
    rig.until(4.0, "standstill", |s| s.engine_state[0] == 0 && s.rpm[0] == 0.0);
    rig.run(3.0);
    assert_eq!((rig.snap().suspension_travel, rig.snap().engine_roll), ([0.0; 4], [0.0]));
}

#[test]
fn same_controls_give_the_same_samples() {
    let take = || {
        let mut rig = Rig::running(2);
        rig.climb_to(2);
        rig.control.throttle[0] = 0.0;
        rig.run(1.0);
        rig.hash
    };
    let other = std::thread::spawn(take);
    assert_eq!(take(), other.join().unwrap());
}

#[test]
fn process_never_allocates() {
    let mut rig = Rig::running(2);
    let before = ALLOCATIONS.get();
    rig.climb_to(2);
    rig.control.throttle[0] = 0.0;
    rig.control.in_cabin[0] = 1.0;
    rig.run(1.0);
    assert_eq!(ALLOCATIONS.get(), before);
}

/// Every gear from a lugging engine to the limiter, then overrun; `Rig::block` checks each block.
fn sweep(mode: u32, gears: std::ops::RangeInclusive<i32>) {
    let mut rig = Rig::running(mode);
    rig.control.dyno_enabled[0] = 1;
    rig.climb_to(*gears.start());
    for gear in gears.clone() {
        rig.control.throttle[0] = 1.0;
        rig.control.dyno_load[0] = 0.0;
        // Seventh runs out of power against the air before the limiter; there drag sets the end.
        for _ in 0..(9.0 * RATE / BLOCK as f32) as usize {
            if rig.snap().rpm[0] > 8650.0 {
                break;
            }
            rig.block();
        }
        rig.run(0.4);
        rig.control.throttle[0] = 0.0;
        rig.control.brake[0] = 0.5;
        rig.until(20.0, "low revs", |s| s.rpm[0] < 1600.0 || s.gear[0] < gear);
        rig.control.brake[0] = 0.0;
        if gear < *gears.end() {
            rig.control.throttle[0] = 1.0;
            rig.until(20.0, "revs", |s| s.rpm[0] > 2800.0);
            let from = rig.snap().gear[0];
            for next in from + 1..=gear + 1 {
                rig.control.shift_up_count[0] += 1;
                rig.until(1.0, "upshift", |s| s.gear[0] == next && s.shift_progress[0] == 1.0);
            }
        }
    }
}

#[test]
fn finite_through_gears_1_to_3_corsa() {
    sweep(2, 1..=3);
}
#[test]
fn finite_through_gears_4_and_5_sport() {
    sweep(1, 4..=5);
}
#[test]
fn finite_through_gears_6_and_7_strada() {
    sweep(0, 6..=7);
}

#[test]
fn reverse_drives_backwards() {
    let mut rig = Rig::running(0);
    rig.control.shift_down_count[0] = 1;
    rig.until(1.0, "reverse", |s| s.gear[0] == -1);
    let before = rig.snap().wheel_angle[2];
    rig.control.throttle[0] = 0.4;
    rig.run(0.6);
    assert!(rig.snap().wheel_angle[2] < before, "{:?}", rig.snap().wheel_angle);
}

#[test]
fn full_load_torque_follows_the_factory_curve() {
    let mut rig = Rig::running(2);
    rig.climb_to(3);
    rig.control.throttle[0] = 0.0;
    rig.control.brake[0] = 0.4;
    rig.until(20.0, "low revs", |s| s.rpm[0] < 2300.0);
    rig.control.brake[0] = 0.0;
    rig.control.throttle[0] = 1.0;
    rig.until(5.0, "2800 rpm", |s| s.rpm[0] > 2800.0);
    let mut best = (0.0f32, 0.0f32);
    while rig.snap().rpm[0] < 8450.0 {
        rig.run(0.05);
        let s = rig.snap();
        let want = curve(&TORQUE_CURVE, s.rpm[0]);
        assert!((s.torque[0] / want - 1.0).abs() < 0.10, "{:.0} Nm at {:.0} rpm, want {want:.0}", s.torque[0], s.rpm[0]);
        best = (best.0.max(s.torque[0]), best.1.max(s.power_kw[0]));
    }
    assert!((best.0 - 720.0).abs() < 30.0 && (best.1 - 566.0).abs() < 25.0, "peaks {best:?}");
}

#[test]
fn corsa_upshift_cuts_torque_for_50_ms() {
    let mut rig = Rig::running(2);
    rig.climb_to(2);
    rig.until(10.0, "revs", |s| s.rpm[0] > 8200.0);
    rig.control.shift_up_count[0] += 1;
    rig.until(0.02, "torque cut", |s| s.shift_cut[0] == 1.0);
    let cut = rig.until(0.2, "end of cut", |s| s.shift_cut[0] == 0.0);
    assert!((cut - 0.050).abs() < 0.004, "{cut}");
    assert_eq!(rig.snap().gear[0], 3);
}

#[test]
fn downshift_matches_revs_and_never_overspeeds() {
    let mut rig = Rig::running(2);
    rig.climb_to(3);
    rig.until(10.0, "revs", |s| s.rpm[0] > 5000.0);
    rig.control.throttle[0] = 0.0;
    rig.control.shift_down_count[0] += 1;
    rig.until(0.7, "second gear", |s| s.gear[0] == 2 && s.shift_progress[0] == 1.0);
    let s = *rig.snap();
    let synced = s.road_speed_kmh[0] / 3.6 / dims::REAR_TIRE_RADIUS * dims::GEAR_RATIOS[2] * dims::FINAL_DRIVE_REAR * dims::REAR_STEP * 60.0 / std::f32::consts::TAU;
    assert!((s.rpm[0] / synced - 1.0).abs() < 0.06, "{} vs {synced}", s.rpm[0]);
    // At high revs the box refuses.
    rig.control.throttle[0] = 1.0;
    rig.until(10.0, "high revs", |s| s.rpm[0] > 8000.0);
    rig.control.shift_down_count[0] += 1;
    rig.run(0.3);
    assert_eq!(rig.snap().gear[0], 2);
}

#[test]
fn overrun_pops_belong_to_the_sporty_modes() {
    let flashes = |mode: u32| {
        let mut rig = Rig::running(mode);
        rig.control.throttle[0] = 1.0;
        rig.until(3.0, "revs", |s| s.rpm[0] > 8000.0);
        rig.control.throttle[0] = 0.0;
        let (mut count, mut last) = (0, 0.0);
        for _ in 0..450 {
            rig.block();
            let now = rig.snap().overrun_flash[0];
            count += (now > last + 0.1) as u32;
            last = now;
        }
        count
    };
    let (strada, corsa) = (flashes(0), flashes(2));
    assert!(corsa >= 4 && strada * 3 <= corsa, "STRADA {strada}, CORSA {corsa}");
}

/// How far shaft `part` has turned since `before`, the short way round.
fn turned(before: &AudioStateSnapshot, now: &AudioStateSnapshot, part: PartId) -> f32 {
    let angle = |s: &AudioStateSnapshot| {
        let mut pose = rest_pose();
        compute_pose(&ControlState::default(), &AudioStateSnapshot { engine_roll: [0.0], suspension_travel: [0.0; 4], ..*s }, &mut pose);
        let x = pose[part.0 as usize].transform_vector3(Vec3::X);
        x.y.atan2(x.x)
    };
    (angle(now) - angle(before) + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5
}

#[test]
fn an_engaged_gear_turns_with_its_shaft() {
    let mut rig = Rig::running(2);
    rig.control.shift_up_count[0] = 1;
    rig.until(1.0, "first gear", |s| s.gear[0] == 1);
    rig.control.throttle[0] = 0.5;
    rig.until(3.0, "a closed clutch", |s| s.clutch[0] > 0.99);
    rig.control.throttle[0] = 0.25;
    rig.run(0.5);
    // The gear starts over by whole teeth when the input's angle wraps.
    let tooth = TAU / GEAR_TEETH[1][1] as f32;
    let (mut way, mut lag, mut worst) = (0.0f32, 0.0f32, 0.0f32);
    for _ in 0..375 {
        let before = *rig.snap();
        rig.block();
        let shaft = turned(&before, rig.snap(), PartId::GearOutputShaft);
        let ahead = (turned(&before, rig.snap(), PartId::GearIdler.nth(1)) - shaft) / tooth;
        way += shaft.abs();
        lag += (ahead - ahead.round()) * tooth;
        worst = worst.max(lag.abs());
    }
    assert_eq!(rig.snap().gear[0], 1);
    assert!(way > 10.0, "the shaft turns: {way}");
    // The wind-up of the drive shafts, 2 rad at this shaft, must not show here, only that the picture has it 4 ms late: a
    // degree at the wheels. (Under 0.0175 rad on one processor, 0.0178 on another.)
    assert!(worst < 0.0190 * rear_turns() as f32, "the gear leaves its shaft by {worst} rad on {way} rad");
}

/// The wheels' angles start over after whole turns of all that is geared to them: nothing may jump then.
#[test]
fn the_wrap_of_the_wheels_is_invisible() {
    let pose = |angle: f64| {
        let mut pose = rest_pose();
        compute_pose(&ControlState::default(), &AudioStateSnapshot { wheel_angle: [angle as f32; 4], ..Default::default() }, &mut pose);
        pose
    };
    let (before, after) = (pose(svj_audio::drivetrain::WHEEL_WRAP_TURNS * std::f64::consts::TAU), pose(0.0));
    for (part, (b, a)) in before.iter().zip(&after).enumerate() {
        assert!(b.abs_diff_eq(*a, 2e-4), "{:?} jumps", PartId(part as u16).info());
    }
}

#[test]
fn the_input_shaft_leaves_the_crank_when_the_clutch_opens() {
    let mut rig = Rig::running(2);
    assert!(rig.snap().clutch[0] < 0.01, "neutral: {}", rig.snap().clutch[0]);
    rig.control.throttle[0] = 0.3;
    rig.run(0.5);
    let (crank, input) = (rig.snap().crank_theta[0], rig.snap().input_theta[0]);
    rig.block();
    let step = |a: f32, b: f32| (b - a).rem_euclid(2.0 * TAU);
    assert!(step(crank, rig.snap().crank_theta[0]) > 0.3, "the crank turns");
    assert!(step(input, rig.snap().input_theta[0]) < 0.01, "nothing drives the gearbox");
}

/// The rods of the picture follow the shifts of the sound: up, down, to neutral, and out when the engine stops.
#[test]
fn the_shift_rods_follow_every_shift() {
    use svj_core::gearbox::{held, rods};
    let mut rig = Rig::running(2);
    let (mut last, mut together) = (rig.snap().shift_rods, 0);
    let mut watch = |rig: &mut Rig, seconds: f32| {
        for _ in 0..(seconds * RATE / BLOCK as f32) as usize {
            rig.block();
            let now = rig.snap().shift_rods;
            assert!(held(now).iter().flatten().count() < 2, "{now:?}");
            assert!((0..4).all(|i| (now[i] - last[i]).abs() < 0.30), "a rod jumps: {last:?} {now:?}");
            together += ((0..4).filter(|&i| now[i] != last[i]).count() == 2) as u32;
            last = now;
        }
        let s = rig.snap();
        assert_eq!(s.shift_progress[0], 1.0);
        assert!((0..4).all(|i| (s.shift_rods[i] - rods([0.0; 4], s.gear[0], 1.0)[i]).abs() < 1e-6), "gear {}: {:?}", s.gear[0], s.shift_rods);
    };
    rig.control.shift_down_count[0] += 1;
    watch(&mut rig, 0.3);
    assert_eq!(rig.snap().gear[0], -1);
    for gear in 0..=1 {
        rig.control.shift_up_count[0] += 1;
        watch(&mut rig, 0.3);
        assert_eq!(rig.snap().gear[0], gear);
    }
    rig.control.throttle[0] = 1.0;
    for gear in 2..=4 {
        // No shift from here on that is not watched: the revs come within one gear.
        for _ in 0..80 {
            if rig.snap().rpm[0] < 7800.0 {
                watch(&mut rig, 0.25);
            }
        }
        rig.control.shift_up_count[0] += 1;
        watch(&mut rig, 0.25);
        assert_eq!(rig.snap().gear[0], gear);
    }
    rig.control.throttle[0] = 0.0;
    for gear in [3, 2] {
        for _ in 0..80 {
            if rig.snap().rpm[0] > 4000.0 {
                watch(&mut rig, 0.25);
            }
        }
        rig.control.shift_down_count[0] += 1;
        watch(&mut rig, 0.7);
        assert_eq!(rig.snap().gear[0], gear);
    }
    rig.control.start_stop_count[0] += 1;
    watch(&mut rig, 0.7);
    assert_eq!((rig.snap().gear[0], rig.snap().shift_rods), (0, [0.0; 4]));
    assert!(together > 10, "two rods moved at once in {together} blocks");
}

/// On the lift every gear goes in at idle and takes the wheels along; the wheels run up freely, brake, and come to rest.
#[test]
fn on_the_lift_the_gears_turn_the_free_wheels() {
    let mut rig = Rig::running(2);
    rig.control.lift = [1.0];
    for gear in 1..=7 {
        rig.control.shift_up_count[0] += 1;
        rig.until(1.0, "gear", |s| s.gear[0] == gear && s.shift_progress[0] == 1.0);
        rig.run(2.0);
        let s = *rig.snap();
        assert_eq!((s.gear[0], s.engine_state[0]), (gear, 2), "{} rpm", s.rpm[0]);
        let driven = s.rpm[0] * std::f32::consts::TAU / 60.0 / Drivetrain::ratio(gear) * svj_core::dims::REAR_TIRE_RADIUS * 3.6;
        assert!((s.road_speed_kmh[0] / driven - 1.0).abs() < 0.1, "gear {gear}: {} km/h of {driven} at {} rpm", s.road_speed_kmh[0], s.rpm[0]);
        assert_eq!(s.suspension_travel.map(|t| t.abs() < 0.004), [true; 4], "{:?}", s.suspension_travel);
    }
    // Both paddles, brakes: how the car is let down.
    rig.control.shift_up_count[0] += 1;
    rig.control.shift_down_count[0] += 1;
    rig.control.brake[0] = 1.0;
    let stopped = rig.until(3.0, "standstill", |s| s.gear[0] == 0 && s.road_speed_kmh[0] < 0.5);
    println!("stopped within {stopped} s");
    rig.control.brake[0] = 0.0;
    // Second gear at full throttle.
    for _ in 0..2 {
        rig.control.shift_up_count[0] += 1;
        rig.run(0.5);
    }
    rig.control.throttle[0] = 1.0;
    let up = rig.until(3.0, "top of second gear", |s| s.rpm[0] > 8000.0);
    assert!(up > 0.2, "{up} s");
    rig.control.throttle[0] = 0.0;
    rig.run(4.0);
    assert_eq!((rig.snap().gear[0], rig.snap().engine_state[0]), (2, 2));
}

/// Loudest sample, and the loudest step from one to the next, in the 0.4 s after a gear is asked for.
fn engagement(rig: &mut Rig, gear: i32) -> (f32, f32) {
    let now = rig.snap().gear[0];
    rig.control.shift_up_count[0] += u32::from(gear > now);
    rig.control.shift_down_count[0] += u32::from(gear < now);
    let (mut peak, mut step, mut last) = (0.0f32, 0.0f32, None);
    for _ in 0..150 {
        let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
        rig.engine.process(&rig.control, &mut l, &mut r);
        for (a, b) in l.into_iter().zip(r) {
            assert!(a.is_finite() && b.is_finite());
            peak = peak.max(a.abs()).max(b.abs());
            let (x, y) = last.replace((a, b)).unwrap_or((a, b));
            step = step.max((a - x).abs()).max((b - y).abs());
        }
    }
    assert_eq!(rig.snap().gear[0], gear, "{:?}", rig.snap());
    (peak, step)
}

/// Reverse on the lift, for the ear by numbers: no louder and no sharper than first gear, at rest and against wheels that
/// still roll forwards; the engine pulls it like any other gear.
#[test]
fn reverse_on_the_lift_goes_in_as_quietly_as_first() {
    for in_cabin in [0.0, 1.0] {
        let on_lift = || {
            let mut rig = Rig::running(2);
            rig.control.lift = [1.0];
            rig.control.in_cabin = [in_cabin];
            rig.run(4.0);
            rig
        };
        let (mut a, mut b) = (on_lift(), on_lift());
        let from_rest = [engagement(&mut a, 1), engagement(&mut b, -1)];
        // Out of first, with the wheels just slow enough: the hardest reverse can meet. First gear once more on the same way.
        let mut again = |gear: i32| {
            let mut rig = on_lift();
            engagement(&mut rig, 1);
            rig.control.shift_down_count[0] += 1;
            rig.until(3.0, "slow wheels", |s| s.gear[0] == 0 && s.shift_progress[0] == 1.0 && s.road_speed_kmh[0] < 7.0);
            let heard = engagement(&mut rig, gear);
            a = rig;
            heard
        };
        for (what, [first, reverse]) in [("from rest", from_rest), ("against rolling wheels", [again(1), again(-1)])] {
            println!("cabin {in_cabin}, {what}: peak and step of 1st {first:.4?}, R {reverse:.4?}");
            assert!(reverse.0 < first.0 * 1.1 && reverse.1 < first.1 * 1.1);
        }
        a.run(1.5);
        assert!(a.snap().rpm[0] > 500.0 && a.snap().engine_state[0] == 2, "{:?}", a.snap());
        let before = b.snap().wheel_angle[2];
        b.control.throttle[0] = 0.5;
        b.run(0.5);
        assert!(b.snap().wheel_angle[2] < before && b.snap().rpm[0] > 2000.0, "{:?}", b.snap());
        b.control.throttle[0] = 0.0;
        b.run(3.0);
        assert_eq!((b.snap().gear[0], b.snap().engine_state[0]), (-1, 2));
    }
}

/// Three gears as fast as the box takes them, from idle: the revs sink, the engine lives.
#[test]
fn fast_shifts_at_idle_on_the_lift_do_not_stall_the_engine() {
    let mut rig = Rig::running(2);
    rig.control.lift = [1.0];
    rig.run(6.0);
    for gear in 1..=7 {
        rig.control.shift_up_count[0] += 1;
        rig.until(1.0, "gear", |s| s.gear[0] == gear);
    }
    let mut low = f32::MAX;
    for _ in 0..1500 {
        rig.block();
        low = low.min(rig.snap().rpm[0]);
    }
    println!("lowest revs {low}");
    assert_eq!((rig.snap().gear[0], rig.snap().engine_state[0]), (7, 2), "{low} rpm at the lowest");
}
