//! Crankshaft, ECU, ISR gearbox, clutch, driveline and the car's own inertia. Runs per sample;
//! ECU decisions run every `TICK` samples so results do not depend on the block size.
use crate::dsp::*;
use crate::gas::GasInput;
use core::f32::consts::{PI, TAU};
use svj_core::{dims, gearbox, lift, ControlState};

const TICK: u32 = 16;
/// Crank, flywheel and clutch cover, kg m².
const J_ENGINE: f32 = 0.28;
/// Clutch discs and gearbox input side, kg m².
const J_INPUT: f32 = 0.030;
const CAR_MASS: f32 = 1700.0;
/// The four wheels with tyres, discs and drive shafts, kg m².
const J_WHEELS: f32 = 7.0;
/// Whole car referred to the rear wheel, kg m².
const J_CAR: f32 = CAR_MASS * dims::REAR_TIRE_RADIUS * dims::REAR_TIRE_RADIUS + J_WHEELS;
/// What slows wheels that hang free: seals and oil, Nm at the wheels, and the air they stir, Nm s².
const FREE_DRAG: (f32, f32) = (18.0, 0.0009);
/// With the wheels free the clutch rests at its bite: 30 Nm are enough to take them along at idle.
const CREEP: f32 = 0.020;
/// It gives way when several fast shifts at idle pull the revs down this far, before the engine stalls.
const CREEP_LETS_GO: (f32, f32) = (400.0, 650.0);
/// Sprung mass about the roll axis near the ground: 1,480 kg, radius of gyration 0.62 m.
const J_ROLL: f32 = 570.0;
/// Springs, bars and tyres of both axles: 3,000 Nm per degree, about 1.9 degrees of roll at 1 g.
const ROLL_STIFFNESS: f32 = 172_000.0;
/// What the picture shows of the roll: 1 is what the values above give, 2 shows twice as much.
const ROLL_GAIN: f32 = 1.0;
/// Fraction of critical; the dampers are in their soft setting at a standstill.
const ROLL_DAMPING: f32 = 0.28;
/// Engine and gearbox turning about the crank on their mounts: 10 Hz.
const J_BLOCK: f32 = 13.0;
const MOUNT_STIFFNESS: f32 = 51_000.0;
const MOUNT_DAMPING: f32 = 0.25;
/// Swings below this, rad and rad/s, end once the crank stands: the path tracer needs a car at rest.
const REST: f32 = 4e-6;
const SHAFT_STIFFNESS: f32 = 11_000.0;
const SHAFT_DAMPING: f32 = 190.0;
const CLUTCH_CAPACITY: f32 = 1500.0;
const RPM: f32 = 60.0 / TAU;
/// Wheel angles wrap after whole turns of everything geared to them (22 teeth on the side shafts, 11 on the front pinion).
pub const WHEEL_WRAP_TURNS: f64 = 22.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum EngineState {
    Off = 0,
    Cranking = 1,
    Running = 2,
    Stopping = 3,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum ShiftKind {
    /// From or to neutral or reverse: no torque interruption to speak of.
    Select,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug)]
struct Shift {
    kind: ShiftKind,
    to: i32,
    t: f32,
    swapped: bool,
    /// Into reverse or out of it: that is done with the key on the console.
    by_key: bool,
}

/// The shift as the rods show it. For the picture only: unlike `Shift` it also takes the gear out when the engine stops, and
/// it starts from wherever the rods stand.
#[derive(Clone, Copy, Default)]
struct RodMove {
    from: [f32; 4],
    to: i32,
    /// 0..1.
    progress: f32,
    now: [f32; 4],
}

/// Things that happened during a sample and make a noise.
#[derive(Clone, Copy, Default)]
pub struct Events {
    pub gear_engaged: bool,
    pub shift_started: bool,
    pub relight: bool,
    /// The limiter is about to let the fuel back in.
    pub refuelled: bool,
    pub starter_engaged: bool,
}

/// Fuel cut of the limiter. Four Aventadors held on it make 6 to 7.7 cuts a second, nearly in step; the revs fall
/// 340 to 670 rpm in each.
const CUT_S: f32 = 0.103;
const CUT_SPREAD: f32 = 0.20;
/// While the pedal stays down, every 12th to 22nd cut lasts long enough for the revs to drop to 6,500 to 7,200. One
/// recording of an SVJ has such falls. The seat, approved without them, does without.
const RARE_DEEP_FALLS: bool = true;
const FIRST_DEEP: u32 = 10;
const DEEP_S: f32 = 0.38;
/// The last burnt charges leave the pipes within a turn or two.
const STARVE_S: f32 = 0.010;
/// The bang comes this long before the firing, while the pipes are quiet: together with it, it would drown.
const CRACK_LEAD_S: f32 = 0.025;
/// By then the bang has come down the pipes; from there on they have their full voice.
const VOICE_LEAD_S: f32 = 0.016;
/// Late burning in the pipes during a cut.
const CUT_AFTERFIRE: f32 = 0.5;

/// A lift-off sheds its stragglers from here on: weak pops close behind another stay out.
const SPARSE_AFTER_S: f32 = 0.60;
/// Back on the pedal within this time, the foot pumps, and every pop stays.
const PUMP_S: f32 = 1.0;

struct ModeTraits {
    pedal_power: f32,
    upshift_s: f32,
    afterfire: f32,
    relight: f32,
    /// Weak pops late in a lift-off thinned out.
    sparse: bool,
}

const MODES: [ModeTraits; 3] = [
    ModeTraits { pedal_power: 2.3, upshift_s: 0.170, afterfire: 0.05, relight: 0.20, sparse: false },
    ModeTraits { pedal_power: 1.8, upshift_s: 0.090, afterfire: 0.55, relight: 0.90, sparse: false },
    ModeTraits { pedal_power: 1.4, upshift_s: 0.050, afterfire: 1.0, relight: 1.75, sparse: true },
];

/// Brake torque of the L539 on the factory curve: 720 Nm at 6,750 rpm, 566 kW at 8,500 rpm.
pub const TORQUE_CURVE: [(f32, f32); 10] = [
    (800.0, 330.0),
    (1500.0, 430.0),
    (2500.0, 525.0),
    (3500.0, 590.0),
    (4500.0, 640.0),
    (5500.0, 690.0),
    (6750.0, 720.0),
    (7600.0, 694.0),
    (8500.0, 636.0),
    (9000.0, 560.0),
];

/// Heat-release trim that turns the simulated gas exchange into `TORQUE_CURVE` at full load.
const EFFICIENCY: [(f32, f32); 12] = [
    (800.0, 1.000),
    (2500.0, 1.307),
    (3000.0, 1.221),
    (3500.0, 1.299),
    (4500.0, 1.175),
    (5000.0, 1.164),
    (5500.0, 1.285),
    (6000.0, 1.346),
    (6750.0, 1.277),
    (7600.0, 1.257),
    (8500.0, 1.151),
    (9000.0, 1.050),
];

/// Revs the ECU keeps in neutral for a light pedal, against demand. With no load to lean on, a fixed
/// throttle has no steady speed between idle and 3,500 rpm.
const NO_LOAD_RPM: [(f32, f32); 5] = [(0.004, 1000.0), (0.0091, 4000.0), (0.0132, 4600.0), (0.0205, 6000.0), (0.0300, 7400.0)];

/// How far idle speed strays, rpm, and for how long, seconds.
const HUNT_RPM: f32 = 12.0;
const HUNT_S: f32 = 0.5;
/// Fast idle after a cold start, as heard from outside: how far above the target, rpm, and how long.
const SINK_RPM: f32 = 330.0;
const SINK_S: f32 = 6.0;
/// The first seconds of a cold start, as heard from outside. The control unit heats the catalysts: throttle, extra
/// spark retard in degrees, from when to when it fades, the rise of the idle target, rpm, and how far
/// the silencer box counts the flaps as open: half, so that it roars with the pipes. Fuel on cold walls makes
/// the mixture unequal: how much, and for how long.
const HEATING: Heating = Heating { air: 0.05, retard: 45.0, fade_s: (0.30, 1.15), flare: 800.0, flaps: 0.45, wet: 0.30, wet_s: 1.5 };

/// Seen from outside, the flaps stand wide open through a cold start, and in the sharpest mode while the engine
/// is colder than this: they close from the second value to the first, 15 to 20 s after the start.
const COLD_FLAPS: (f32, f32) = (0.26, 0.36);

struct Heating {
    air: f32,
    retard: f32,
    fade_s: (f32, f32),
    flare: f32,
    flaps: f32,
    wet: f32,
    wet_s: f32,
}

pub struct Drivetrain {
    dt: f32,
    tick: u32,
    pub state: EngineState,
    state_time: f32,
    /// Crank speed, rad/s, and position over 720°, 0..1.
    pub omega: f32,
    pub cycle: f32,
    /// Gearbox input shaft and rear wheels, rad/s; shaft wind-up at the wheels, rad.
    omega_in: f32,
    omega_wheel: f32,
    twist: f32,
    pub gear: i32,
    /// The studio's lift holds the car up, and the engine turns nothing but the wheels.
    free: bool,
    shift: Option<Shift>,
    clutch: f32,
    seen: [u32; 3],
    pedal: f32,
    pub throttle: f32,
    idle_air: f32,
    /// Mixture upset after the throttle snaps open, 0..1.
    stir: f32,
    idle_target: f32,
    /// 1 at the first cold start, falls as the engine warms.
    cold: f32,
    /// Seconds since the pedal closed, and the load just before it did.
    lifted: f32,
    /// The foot came back soon after the last lift.
    pumping: bool,
    recent_load: f32,
    /// Seconds left of the limiter's fuel cut.
    limiter: f32,
    coasting: bool,
    blip: f32,
    /// Seconds since the last upshift re-lit.
    lit_since: f32,
    pub bypass: f32,
    /// Where the flaps would stand in a warm car.
    warm_bypass: f32,
    runners: f32,
    runners_short: bool,
    gas: GasInput,
    pub torque: f32,
    torque_smooth: f32,
    flash: f32,
    /// For the picture only, and in double precision: with small steps on a large angle, single precision would let a gear
    /// creep on the shaft it is locked to.
    pub wheel_angle: [f64; 4],
    /// Gearbox input shaft, 0..4π.
    pub input_angle: f64,
    /// `twist`, without the step it makes when a gear goes in.
    pub shown_twist: f32,
    rods: RodMove,
    acceleration: f32,
    /// Slow wander of mixture and air: a warm engine under a still foot drifts by about 1 %.
    drift: OnePole,
    hunt: OnePole,
    rng: Rng,
    unrest: Rng,
    /// Decides the limiter's cuts and nothing else.
    unrest_cut: Rng,
    /// Cuts until the next deep fall.
    next_deep: u32,
    /// Crank speed at the last tick: its change is what twists the block the other way.
    omega_seen: f32,
    /// Position and speed of the swinging masses. Both rolls are about +Z, radians; the block's is against the body.
    roll: [f32; 2],
    block: [f32; 2],
    /// Wheel travel from braking and accelerating, metres.
    pitch: [f32; 2],
}

/// One step of a swinging mass; with the crank `still`, the last invisible trace of it ends.
fn swing([x, v]: &mut [f32; 2], acceleration: f32, dt: f32, still: bool) {
    *v += dt * acceleration;
    *x += dt * *v;
    if still && x.abs() < REST && v.abs() < 10.0 * REST {
        (*x, *v) = (0.0, 0.0);
    }
}

impl Drivetrain {
    pub fn new(rate: f32, draw: u32) -> Self {
        Self {
            dt: 1.0 / rate,
            tick: 0,
            state: EngineState::Off,
            state_time: 0.0,
            omega: 0.0,
            cycle: 0.0,
            omega_in: 0.0,
            omega_wheel: 0.0,
            twist: 0.0,
            gear: 0,
            free: false,
            shift: None,
            clutch: 0.0,
            seen: [0; 3],
            pedal: 0.0,
            throttle: 0.0,
            idle_air: 0.0065,
            stir: 0.0,
            idle_target: dims::IDLE_RPM,
            cold: 1.0,
            lifted: 10.0,
            pumping: false,
            recent_load: 0.0,
            limiter: 0.0,
            coasting: false,
            blip: 0.0,
            lit_since: 10.0,
            bypass: 0.0,
            warm_bypass: 0.0,
            runners: 0.0,
            runners_short: false,
            gas: GasInput::default(),
            torque: 0.0,
            torque_smooth: 0.0,
            flash: 0.0,
            wheel_angle: [0.0; 4],
            input_angle: 0.0,
            shown_twist: 0.0,
            rods: RodMove::default(),
            acceleration: 0.0,
            drift: OnePole(0.0),
            hunt: OnePole(0.0),
            rng: Rng::new(77 + draw),
            unrest: Rng::new(1711 + draw),
            unrest_cut: Rng::new(2903 + draw),
            next_deep: FIRST_DEEP,
            omega_seen: 0.0,
            roll: [0.0; 2],
            block: [0.0; 2],
            pitch: [0.0; 2],
        }
    }

    pub fn rpm(&self) -> f32 {
        self.omega * RPM
    }
    pub fn speed_kmh(&self) -> f32 {
        self.omega_wheel.abs() * dims::REAR_TIRE_RADIUS * 3.6
    }
    pub fn input_shaft_rpm(&self) -> f32 {
        self.omega_in.abs() * RPM
    }
    /// 0 open .. 1 closed.
    pub fn clutch(&self) -> f32 {
        self.clutch
    }
    pub fn brake_torque(&self) -> f32 {
        self.torque_smooth
    }
    pub fn shift_cut(&self) -> bool {
        matches!(self.shift, Some(Shift { kind: ShiftKind::Up, .. }))
    }
    pub fn overrun_flash(&self) -> f32 {
        self.flash
    }
    pub fn load(&self) -> f32 {
        self.recent_load
    }
    pub fn note_bang(&mut self, size: f32) {
        self.flash = self.flash.max((size * 0.9).min(1.0));
    }

    /// 0..1 progress of the shift in hand, 1 when idle.
    fn progress(&self, control: &ControlState) -> f32 {
        self.shift.map_or(1.0, |s| (s.t / Self::shift_time(s.kind, control)).min(1.0))
    }

    /// The same as everybody sees it. The paddles swing with this, so it rests while the key R is at work.
    pub fn shift_progress(&self, control: &ControlState) -> f32 {
        if self.shift.is_some_and(|s| s.by_key) { 1.0 } else { self.progress(control) }
    }

    fn mode(control: &ControlState) -> &'static ModeTraits {
        &MODES[control.drive_mode[0].min(2) as usize]
    }

    fn shift_time(kind: ShiftKind, control: &ControlState) -> f32 {
        match kind {
            ShiftKind::Select => 0.14,
            ShiftKind::Up => Self::mode(control).upshift_s,
            ShiftKind::Down => Self::mode(control).upshift_s + 0.09,
        }
    }

    /// Engine turns per rear-wheel turn, signed; 0 in neutral.
    pub fn ratio(gear: i32) -> f32 {
        match gear {
            0 => 0.0,
            -1 => -dims::GEAR_RATIOS[0] * dims::FINAL_DRIVE_REAR * dims::REAR_STEP,
            g => dims::GEAR_RATIOS[g as usize] * dims::FINAL_DRIVE_REAR * dims::REAR_STEP,
        }
    }

    fn enter(&mut self, state: EngineState) {
        self.state = state;
        self.state_time = 0.0;
    }

    fn begin_shift(&mut self, kind: ShiftKind, to: i32, events: &mut Events) {
        self.shift = Some(Shift { kind, to, t: 0.0, swapped: false, by_key: to == -1 || self.gear == -1 });
        events.shift_started = kind != ShiftKind::Select;
    }

    fn requests(&mut self, control: &ControlState, events: &mut Events) {
        let toggles = control.start_stop_count[0].wrapping_sub(self.seen[2]);
        self.seen[2] = control.start_stop_count[0];
        if toggles & 1 == 1 {
            match self.state {
                EngineState::Off | EngineState::Stopping => {
                    self.enter(EngineState::Cranking);
                    events.starter_engaged = true;
                }
                _ => self.enter(EngineState::Stopping),
            }
        }
        if self.shift.is_some() {
            return;
        }
        let up = control.shift_up_count[0] != self.seen[0];
        let down = control.shift_down_count[0] != self.seen[1];
        self.seen[0] = control.shift_up_count[0];
        self.seen[1] = control.shift_down_count[0];
        if self.state != EngineState::Running {
            self.gear = 0;
            return;
        }
        let wheel_rpm = self.omega_wheel * RPM;
        let safe = |g: i32| (wheel_rpm * Self::ratio(g)).abs() < dims::FUEL_CUT_RPM - 100.0;
        if up && down {
            // Both paddles at once: neutral, as in the car.
            if self.gear != 0 {
                self.begin_shift(ShiftKind::Select, 0, events);
            }
        } else if up && self.gear < 7 {
            let to = self.gear + 1;
            let kind = if self.gear <= 0 { ShiftKind::Select } else { ShiftKind::Up };
            // Never select a gear that would over-rev, or first while rolling backwards.
            if safe(to) && (to != 1 || wheel_rpm > -30.0) {
                self.begin_shift(kind, to, events);
            }
        } else if down && self.gear > -1 {
            let to = self.gear - 1;
            // Reverse against wheels that still roll forwards would grind; rolling backwards they are on their way already.
            let slow = wheel_rpm < 60.0 && safe(to);
            if to >= 1 && safe(to) {
                self.begin_shift(ShiftKind::Down, to, events);
            } else if to == 0 || (to == -1 && slow) {
                self.begin_shift(ShiftKind::Select, to, events);
            }
        } else if self.gear > 1 && !self.free && wheel_rpm * Self::ratio(self.gear) < 1150.0 {
            // The robotised box never lets the engine lug. Free wheels are no load.
            self.begin_shift(ShiftKind::Down, self.gear - 1, events);
        }
    }

    fn ecu(&mut self, control: &ControlState, events: &mut Events) {
        let dt = self.dt * TICK as f32;
        let mode = Self::mode(control);
        let rpm = self.rpm();
        self.state_time += dt;
        self.free = lift::at(control.lift[0]).wheels > 0.5 * (lift::RISE - lift::DROOP);
        self.requests(control, events);

        let pedal = control.throttle[0].clamp(0.0, 1.0);
        self.pedal += tau(0.018, 1.0 / dt) * (pedal - self.pedal);
        let demand = self.pedal.powf(mode.pedal_power);
        self.recent_load += tau(if demand > self.recent_load { 0.05 } else { 0.35 }, 1.0 / dt) * (demand - self.recent_load);
        if demand > 0.004 && self.lifted > 0.05 {
            self.pumping = self.lifted < PUMP_S;
        }
        self.lifted = if demand > 0.004 { 0.0 } else { self.lifted + dt };

        // Idle target: flare after the start, fast idle while cold, then 850.
        let t = self.state_time;
        self.cold *= 1.0 - if self.state == EngineState::Running { dt / 14.0 } else { 0.0 };
        self.idle_target = if self.state == EngineState::Running && t < 12.0 {
            let flare = (lerp(1450.0, HEATING.flare, self.gas.outside) * self.cold + 350.0) * (-(t / 0.80).powf(1.5)).exp();
            let seat = dims::IDLE_RPM + flare + 190.0 * self.cold * (-t / 3.2).exp();
            // Behind the car the fast idle is heard to sink for five seconds and more, as in every recording.
            let sinking = SINK_RPM * self.cold * (-t / SINK_S).exp() * (1.0 - smoothstep(8.0, 12.0, t));
            lerp(seat, dims::IDLE_RPM + flare + sinking, self.gas.outside)
        } else {
            dims::IDLE_RPM
        };
        // Idle control never sits still: mixture and air hunt around the target for seconds at a time.
        let k_hunt = tau(HUNT_S, 1.0 / dt);
        let hunt = self.hunt.low(self.unrest.white(), k_hunt) * (3.0 * (2.0 - k_hunt) / k_hunt).sqrt();
        let error = self.idle_target + HUNT_RPM * hunt - rpm;
        // The flare after a start is idle control all the way down: no overrun cut, no hand-over.
        let starting = self.state == EngineState::Running && t < 3.0;
        let idling = demand < 0.004 && (error > -650.0 || starting) && self.state == EngineState::Running;
        if idling {
            self.idle_air = (self.idle_air + error * dt * 2.2e-5).clamp(if starting { 0.0070 } else { 0.0004 }, 0.03);
        } else {
            self.idle_air += tau(0.8, 1.0 / dt) * (0.0065 - self.idle_air);
        }
        let light = (self.gear == 0 && self.state == EngineState::Running && demand > 0.004) as u32 as f32;
        let drift = 1.0 + 0.8 * self.drift.low(self.rng.white(), tau(0.6, 1.0 / dt));
        let hold = light * (1.0 - smoothstep(0.022, 0.030, demand)) * (curve(&NO_LOAD_RPM, demand) * drift - rpm);
        let mut air = (self.idle_air + (error * 1.3e-5).clamp(-0.004, 0.012) * idling as u32 as f32 + (hold * 1.0e-5).clamp(-0.004, 0.006)).max(0.0004);

        // Fuel: hard limiter, overrun cut-off, and the raw-fuel overrun of the sporty modes.
        let before = self.limiter;
        self.limiter = if self.limiter <= 0.0 && rpm > dims::FUEL_CUT_RPM { self.cut_length() } else { self.limiter - dt };
        let limited = self.limiter > 0.0;
        // A foot that pumps never waits for a deep fall: only a long hold gets there.
        self.next_deep = if demand > 0.004 { self.next_deep } else { FIRST_DEEP };
        events.refuelled = before > CRACK_LEAD_S && self.limiter <= CRACK_LEAD_S && demand > 0.004;
        let floor = self.idle_target + if self.coasting { 320.0 } else { 750.0 };
        self.coasting = self.lifted > 0.06 && rpm > floor && self.blip == 0.0 && !starting;
        let heat = (-self.lifted / 0.5).exp() * smoothstep(1700.0, 3600.0, rpm);
        let afterfire = if self.coasting { mode.afterfire * heat } else { 0.0 };
        air += 0.12 * afterfire;

        let mut spark = true;
        let mut fuel = !limited && !self.coasting;
        // Idle runs far from best timing: torque in reserve, hot and lively exhaust.
        let part = smoothstep(0.012, 0.10, self.throttle);
        let mut retard = 17.0 * (1.0 - part);
        let mut opening = air + demand * (1.0 - air);
        let mut first_fire = 1.0;
        match self.state {
            EngineState::Off => fuel = false,
            EngineState::Cranking => {
                fuel = self.state_time > 0.80;
                // The first charges find a full plenum: they go off whole, late, and loud.
                opening = 0.085;
                retard = 20.0;
                first_fire = 2.0;
                if rpm > 520.0 {
                    self.enter(EngineState::Running);
                    self.idle_air = 0.0120;
                }
            }
            EngineState::Running => {
                let catching = 1.0 - smoothstep(0.05, 0.60, self.state_time);
                if catching > 0.0 {
                    // Late spark while it catches: little torque, much noise.
                    opening = opening.max((0.026 + 0.018 * self.cold) * catching);
                    retard += 10.0 * self.cold * catching;
                }
                // A cold engine heats its catalysts: much air and late spark, so that the charges push little and burn
                // on into the pipes. That is the roar of the flare.
                let heating = self.gas.outside * self.cold * (1.0 - smoothstep(HEATING.fade_s.0, HEATING.fade_s.1, self.state_time));
                if heating > 0.0 {
                    opening = opening.max(HEATING.air * heating);
                    retard += HEATING.retard * heating;
                }
                if rpm < 280.0 && self.state_time > 0.5 {
                    self.enter(EngineState::Off);
                }
            }
            EngineState::Stopping => {
                fuel = false;
                opening = 0.004;
                if self.omega < 3.0 {
                    self.enter(EngineState::Off);
                }
            }
        }

        // Free revving: no load holds the crank back, so the ECU trims torque with late spark.
        if self.gear == 0 && self.state == EngineState::Running {
            retard += 35.0 * smoothstep(0.05, 0.5, self.throttle);
        }
        self.stir *= 1.0 - tau(0.30, 1.0 / dt);
        self.stir = self.stir.max(((opening - self.throttle).max(0.0) * 3.0).min(1.0));

        self.advance_shift(dt, control, events, &mut spark, &mut opening, &mut retard);
        self.move_rods(dt, control);

        // Clutch: closed above walking pace, slips on launch, open when the car would stall it.
        let synced = (self.omega_wheel * Self::ratio(self.gear) * RPM).max(0.0);
        let target = if self.gear == 0 || self.shift.is_some() && self.clutch_open() || self.state != EngineState::Running {
            0.0
        } else if synced > 1250.0 {
            1.0
        } else {
            let launch = ((rpm - 1000.0) / 2600.0).clamp(0.0, 1.0) * smoothstep(0.01, 0.08, pedal);
            let rolling = smoothstep(950.0, 1250.0, synced);
            launch.max(rolling).max(if self.free { CREEP * smoothstep(CREEP_LETS_GO.0, CREEP_LETS_GO.1, rpm) } else { 0.0 })
        };
        let speed = if target < self.clutch { 0.006 } else { 0.022 };
        self.clutch += tau(speed, 1.0 / dt) * (target - self.clutch);

        let open = match control.drive_mode[0] {
            0 => 0.0,
            1 => smoothstep(2500.0, 3300.0, rpm).max(smoothstep(0.35, 0.7, self.recent_load)),
            _ => (0.25 + 0.75 * smoothstep(1050.0, 1900.0, rpm)).max(smoothstep(0.02, 0.10, pedal)),
        };
        // The valves have their own place through a cold start, whatever the revs do: wide open in the seat, that is the
        // bark. Outside they are as wide open, but the silencer box goes on as if they were half shut and roars along.
        let starting_up = self.state == EngineState::Cranking || self.state == EngineState::Running && t < 1.6;
        let open = if starting_up { lerp(open.max(0.9), HEATING.flaps, self.gas.outside) } else { open };
        let kept_open = if self.state == EngineState::Running && control.drive_mode[0] > 1 { smoothstep(COLD_FLAPS.0, COLD_FLAPS.1, self.cold) } else { 0.0 };
        let cold_open = self.gas.outside * if starting_up { 1.0 } else { kept_open };
        let k_flaps = tau(if self.lit_since < 0.15 || self.shift_cut() { 0.007 } else { 0.09 }, 1.0 / dt);
        self.bypass += k_flaps * (open.max(cold_open) - self.bypass);
        self.warm_bypass += k_flaps * (open - self.warm_bypass);
        // Vacuum actuators: a dead band so they never hunt, and real travel time.
        self.runners_short = rpm > if self.runners_short { 4900.0 } else { 5300.0 };
        self.runners += tau(0.22, 1.0 / dt) * (self.runners_short as u32 as f32 - self.runners);
        self.throttle += tau(if self.shift.is_some() { 0.008 } else { 0.020 }, 1.0 / dt) * (opening.clamp(0.0, 1.0) - self.throttle);

        let trim = if idling { (1.0 + error * 0.0030).clamp(0.45, 1.25) } else { (1.0 + hold * 0.0012).clamp(0.45, 1.25) };
        self.gas = GasInput {
            throttle: self.throttle,
            fuel,
            spark,
            retard,
            efficiency: curve(&EFFICIENCY, rpm) * lerp(0.62, 1.0, part) * first_fire * trim,
            scatter: 0.062 + 0.072 * (1.0 - smoothstep(0.01, 0.12, self.throttle)) + 0.06 * self.cold * idling as u32 as f32 + 0.24 * self.stir,
            afterfire: afterfire.max(if self.shift_cut() { 0.25 * mode.afterfire } else if limited { CUT_AFTERFIRE * mode.afterfire } else { 0.0 }),
            sparse: mode.sparse && self.coasting && self.lifted > SPARSE_AFTER_S && !self.pumping && self.gas.outside > 0.5,
            bypass: self.bypass,
            warm_bypass: self.warm_bypass,
            short_runners: self.runners,
            outside: self.gas.outside + tau(0.05, 1.0 / dt) * (1.0 - control.in_cabin[0].clamp(0.0, 1.0) - self.gas.outside),
            driven: self.gas.driven + tau(0.15, 1.0 / dt) * ((self.pedal > 0.003) as u32 as f32 - self.gas.driven),
            starved: {
                let (goal, seconds) = if self.limiter > VOICE_LEAD_S && demand > 0.004 { (1.0, STARVE_S) } else { (0.0, 0.002) };
                let next = self.gas.starved + tau(seconds, 1.0 / dt) * (goal - self.gas.starved);
                if next < 1e-4 { 0.0 } else { next }
            },
            wet: self.gas.outside * HEATING.wet * self.cold * (-self.state_time / HEATING.wet_s).exp() * (self.state == EngineState::Running) as u32 as f32,
            ..self.gas
        };
        self.torque_smooth += tau(0.030, 1.0 / dt) * (self.torque - self.torque_smooth);
        self.flash *= 1.0 - tau(0.055, 1.0 / dt);
        // Slow decays end up in denormals, which are slow to compute with.
        for v in [&mut self.flash, &mut self.bypass, &mut self.warm_bypass, &mut self.clutch, &mut self.pedal, &mut self.recent_load, &mut self.runners, &mut self.cold, &mut self.stir] {
            *v = if *v < 1e-9 { 0.0 } else { *v };
        }
        self.body_motion(dt);
    }

    fn clutch_open(&self) -> bool {
        match self.shift {
            Some(Shift { kind: ShiftKind::Up, swapped, .. }) => !swapped,
            Some(_) => true,
            None => false,
        }
    }

    fn advance_shift(&mut self, dt: f32, control: &ControlState, events: &mut Events, spark: &mut bool, opening: &mut f32, retard: &mut f32) {
        self.lit_since += dt;
        let Some(mut s) = self.shift else {
            self.blip = 0.0;
            return;
        };
        s.t += dt;
        let duration = Self::shift_time(s.kind, control);
        let mut done = s.t >= duration;
        match s.kind {
            ShiftKind::Select => {}
            ShiftKind::Up => {
                // Torque goes by cutting most cylinders and firing the rest late. Below idle there is none to take: one
                // shift after the other would stall the engine.
                *spark = ((s.t / dt) as u32 * 7) % 40 < 6 || self.rpm() < dims::IDLE_RPM;
                *retard = 20.0;
                // The plenum empties in about 30 ms, so this is heard as well as felt.
            }
            ShiftKind::Down => {
                // Rev-match: open the throttle until the crank reaches the new gear's speed.
                let goal = (self.omega_wheel * Self::ratio(s.to)).max(90.0);
                // Look ahead by the time the plenum takes to react.
                let short = goal * 1.01 - self.omega - self.torque / J_ENGINE * 0.030;
                self.blip = (short / 90.0).clamp(0.0, 1.0).max(0.001);
                *opening = opening.max(0.9 * self.blip);
                *spark &= self.omega < goal * 1.02;
                done = (done && (self.omega - goal).abs() < goal * 0.03) || s.t > duration + 0.30;
            }
        }
        if !s.swapped && s.t >= duration * gearbox::SWAP {
            s.swapped = true;
            self.gear = s.to;
            self.twist = 0.0;
            self.omega_in = if s.to == 0 { self.omega_in } else { self.omega_wheel * Self::ratio(s.to) };
            events.gear_engaged = true;
        }
        self.shift = Some(s);
        if done {
            events.relight = s.kind == ShiftKind::Up;
            self.lit_since = if events.relight { 0.0 } else { self.lit_since };
            self.shift = None;
        }
    }

    fn move_rods(&mut self, dt: f32, control: &ControlState) {
        let to = self.shift.map_or(self.gear, |s| s.to);
        let last = if to == self.rods.to { self.rods } else { RodMove { from: self.rods.now, to, progress: 0.0, now: self.rods.now } };
        let progress = if self.shift.is_some() { self.progress(control) } else { (last.progress + dt / Self::shift_time(ShiftKind::Select, control)).min(1.0) };
        self.rods = RodMove { progress, now: gearbox::rods(last.from, to, progress), ..last };
    }

    /// Places of the shift rods, see `svj_core::gearbox`.
    pub fn shift_rods(&self) -> [f32; 4] {
        self.rods.now
    }

    /// Seconds of the next fuel cut on the limiter.
    fn cut_length(&mut self) -> f32 {
        let spread = 1.0 + CUT_SPREAD * self.unrest_cut.white();
        self.next_deep = self.next_deep.saturating_sub(1);
        if self.next_deep > 0 || !RARE_DEEP_FALLS || self.gas.outside < 0.5 {
            return CUT_S * spread;
        }
        self.next_deep = 12 + (11.0 * self.unrest_cut.unit()) as u32;
        DEEP_S * spread
    }

    /// Strength of the bang when the limiter lets the fuel back in: that of the mode's overrun bangs.
    pub fn refuel_strength(&self, control: &ControlState) -> f32 {
        Self::mode(control).afterfire
    }

    /// Strength of the manifold bang when the spark returns after an upshift.
    pub fn relight_strength(&self, control: &ControlState) -> f32 {
        Self::mode(control).relight * (0.25 + 0.75 * self.recent_load) * smoothstep(1800.0, 5500.0, self.rpm())
    }

    /// The crank's angular momentum comes out of the block, whatever turns it: firing, drag or starter.
    /// The block hands it to the body through its mounts, the body to the ground through the springs.
    /// Wheel torque acts about the axles, so it pitches the car and never rolls it.
    fn body_motion(&mut self, dt: f32) {
        let reaction = -J_ENGINE * (self.omega - self.omega_seen) / dt;
        self.omega_seen = self.omega;
        let damping = |ratio: f32, k: f32, j: f32| 2.0 * ratio * (k * j).sqrt();
        let mounts = MOUNT_STIFFNESS * self.block[0] + damping(MOUNT_DAMPING, MOUNT_STIFFNESS, J_BLOCK) * self.block[1];
        let springs = ROLL_STIFFNESS * self.roll[0] + damping(ROLL_DAMPING, ROLL_STIFFNESS, J_ROLL) * self.roll[1];
        const PITCH_W: f32 = TAU * 1.7;
        let settle = PITCH_W * PITCH_W * (self.acceleration * 0.0011 - self.pitch[0]) - 2.0 * 0.40 * PITCH_W * self.pitch[1];
        let still = self.omega == 0.0;
        swing(&mut self.roll, (mounts - springs) / J_ROLL, dt, still);
        swing(&mut self.block, (reaction - mounts) / J_BLOCK, dt, still);
        swing(&mut self.pitch, settle, dt, still);
    }

    pub fn engine_roll(&self) -> f32 {
        self.block[0]
    }

    /// Wheel travel, metres, positive in bump: FL FR RL RR.
    pub fn suspension_travel(&self) -> [f32; 4] {
        let (roll, pitch) = (self.roll[0] * ROLL_GAIN, self.pitch[0]);
        let (front, rear) = (roll * dims::FRONT_HUB_X, roll * dims::REAR_HUB_X);
        [-front - pitch, front - pitch, -rear + pitch, rear + pitch].map(|t| t.clamp(-0.035, 0.035))
    }

    /// Advance one sample with the gas torque of the previous one; returns the next gas input.
    pub fn step(&mut self, control: &ControlState, gas_torque: f32, events: &mut Events) -> GasInput {
        if self.tick == 0 {
            self.ecu(control, events);
        }
        self.tick = (self.tick + 1) % TICK;
        let dt = self.dt;

        let rpm = self.rpm();
        let drag = (36.0 + 0.0046 * rpm + 3.4e-7 * rpm * rpm + 14.0 * self.cold) * (self.omega * 0.5).min(1.0);
        self.torque = gas_torque - drag;
        let starter = if self.state == EngineState::Cranking { 260.0 * (1.0 - self.omega / 32.0).max(0.0) } else { 0.0 };

        let slip = self.omega - self.omega_in;
        let limit = CLUTCH_CAPACITY * self.clutch;
        let through = (slip * 260.0).clamp(-limit, limit);

        let ratio = Self::ratio(self.gear);
        let connected = ratio != 0.0;
        let wheel_torque = if connected {
            let rate = self.omega_in / ratio - self.omega_wheel;
            self.twist += rate * dt;
            SHAFT_STIFFNESS * self.twist + SHAFT_DAMPING * rate
        } else {
            0.0
        };
        self.omega_in += dt / J_INPUT * (through - if connected { wheel_torque / ratio } else { self.omega_in * 0.02 });

        let v = self.omega_wheel * dims::REAR_TIRE_RADIUS;
        let moving = (v * 4.0).clamp(-1.0, 1.0);
        let road = moving * if self.free { FREE_DRAG.0 + FREE_DRAG.1 * self.omega_wheel * self.omega_wheel } else { (CAR_MASS * 9.81 * 0.012 + 0.55 * v * v) * dims::REAR_TIRE_RADIUS };
        let dyno = if control.dyno_enabled[0] != 0 { control.dyno_load[0].clamp(0.0, 1.0) * 3200.0 * (v * 0.25).clamp(-1.0, 1.0) } else { 0.0 };
        let brakes = control.brake[0].clamp(0.0, 1.0) * 6500.0 * moving;
        let net = wheel_torque - road - dyno - brakes;
        self.omega_wheel += dt / if self.free { J_WHEELS } else { J_CAR } * net;
        self.acceleration = if self.free { 0.0 } else { net / J_CAR * dims::REAR_TIRE_RADIUS };

        self.omega = (self.omega + dt / J_ENGINE * (self.torque + starter - through)).max(0.0);
        if self.state == EngineState::Off {
            // Static friction beats the last compressed charge.
            self.omega = (self.omega - dt * 260.0).max(0.0);
        }
        let advance = self.omega * dt / (4.0 * PI);
        let mut gas = self.gas;
        gas.cycle = self.cycle;
        gas.advance = advance;
        self.cycle += advance;
        self.cycle -= self.cycle.floor();

        let turn = self.omega_wheel * dt;
        let front = turn * dims::REAR_TIRE_RADIUS / dims::FRONT_TIRE_RADIUS;
        for (angle, step) in self.wheel_angle.iter_mut().zip([front, front, turn, turn]) {
            *angle = (*angle + f64::from(step)) % (WHEEL_WRAP_TURNS * core::f64::consts::TAU);
        }
        let twist = if connected { self.twist } else { 0.0 };
        self.shown_twist += dt / 0.004 * (twist - self.shown_twist);
        self.input_angle = (self.input_angle + f64::from(self.omega_in * dt)).rem_euclid(2.0 * core::f64::consts::TAU);
        gas
    }
}
