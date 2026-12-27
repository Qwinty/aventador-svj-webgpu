//! Gas exchange at twice the output rate: twelve 0D cylinders, two 6-into-1 exhaust banks as
//! nonlinear waveguides, and two intake plenums with switchable runners. SI units throughout.
use crate::dsp::*;
use core::f32::consts::PI;
use svj_core::crank;

const PATM: f32 = 101_325.0;
const R: f32 = 287.0;
const GAMMA: f32 = 1.33;
const CV: f32 = R / (GAMMA - 1.0);
const CP: f32 = CV + R;
/// Choked-flow factor: sqrt(gamma) * (2 / (gamma + 1)) ^ ((gamma + 1) / (2 (gamma - 1))).
const CHOKE: f32 = 0.6726;
const T_AIR: f32 = 305.0;

/// Exhaust pipe areas, m²: 42 mm primaries, 70 mm collectors, 90 mm tips.
const A_PRIMARY: f32 = 1.38e-3;
const A_COLLECTOR: f32 = 3.85e-3;
const A_RUNNER: f32 = 1.65e-3;
const A_SNORKEL: f32 = 7.5e-3;
/// Fully open throttle area per bank, m², discharge included.
const A_THROTTLE: f32 = 4.4e-3;
const PLENUM_VOLUME: f32 = 0.0065;
/// Gas held in one runner and in one plenum at part load, kg.
const RUNNER_MASS: f32 = 4.0e-4;
const PLENUM_MASS: f32 = 5.0e-3;

/// Primary pipe lengths. Each bank fires its cabin-end and tail-end trios alternately, and the
/// trios reach the collector over different lengths. That offset is what puts the odd multiples
/// of order 1.5 into the sound: well under orders 3 and 6 in every recording, a rasp if too wide.
const PRIMARY_LENGTH: [f32; 6] = [0.278, 0.29, 0.284, 0.205, 0.213, 0.2];
/// Collector to catalyst, catalyst to silencer, and tail, per bank. The banks are laid out
/// differently but match in total length, so at idle they cancel order 3 as the real car does.
const LENGTH_1: [f32; 2] = [0.416, 0.869];
const LENGTH_2: [f32; 2] = [0.321, 0.283];
const LENGTH_TAIL: [f32; 2] = [0.748, 0.293];
/// Left bank over right where they merge in the silencer. Equal banks cancel each other at order 3,
/// which every recording under load shows as the strongest line, so one path is clearly louder.
const BANK_LEVEL: [f32; 2] = [1.0, 0.20];

/// Unevenness of the slow stream at idle in the seat, natural log of its level. From outside it rustled like a bag in
/// the wind: there the noise follows the firings alone.
const BREATH: f32 = 0.24;
const FLUTTER: f32 = 0.12;

/// How much of a bank stays on its own side of the shared silencer.
const TIP_SPLIT: f32 = 0.10;

/// Path differences through the silencer, ms, and how much takes the longer way.
const SCATTER_MS: [[f32; 4]; 2] = [[0.53, 0.90, 1.51, 2.50], [0.63, 1.04, 1.65, 2.23]];
const SCATTER_GAIN: f32 = 0.65;

/// Spread of the travel time through the pipes.
const SWIRL: f32 = 0.018;

/// How strongly each cylinder of a bank shakes the mounts at the cabin end of the block. Twelve equal
/// firings add up to one smooth note; heard from one end of the block they are unequal, and that is
/// where the growl between the firing orders comes from.
const REACH: [[f32; 6]; 2] = [[1.0, 0.45, 0.20, 0.09, 0.04, 0.02], [0.70, 0.32, 0.14, 0.06, 0.03, 0.01]];

/// Runners by their distance from the throttle, less their mean: the plenum is not one point, so the
/// intake growls between the firing orders as well.
const NEAR: [f32; 6] = [-0.20, 0.03, 0.65, 0.03, -0.20, -0.31];
const GROWL: f32 = 0.15;

/// What is left of each randomness once the stream is fast: spread of travel time, tearing of the
/// pulses, scatter of their arrival, jet noise. In the recordings the firing lines of a pull stand
/// 13 to 28 dB over the noise at 0.5-2 kHz and stay visible up to 4 kHz. With the randomness of an
/// idle they drown in sand. An idle, the bark of a start and the sound in the seat keep all of it.
const FAST: Unrest = Unrest { swirl: 0.30, rough: 0.30, late: 0.18, hiss: 0.20, rush: 0.40 };
const SLOW: Unrest = Unrest { swirl: 1.0, rough: 1.0, late: 1.0, hiss: 1.0, rush: 1.0 };

/// A slow engine is heard through its sheet metal as well: manifolds and silencer box ring with every
/// pulse that hits their walls, between 170 and 370 Hz, and louder for the cylinders next to them. In the
/// recordings of an idle that is a dense row of lines at every half order; the tips alone leave a hole there.
/// Fast gas in the open pipe covers it. Modes of the shell per bank, Hz; their level and width.
const SHELL_HZ: [[f32; 3]; 2] = [[215.0, 270.0, 335.0], [184.0, 263.0, 328.0]];
const SHELL_LEVEL: [f32; 3] = [0.29, 0.53, 0.36];
const SHELL_Q: f32 = 2.5;
/// The shell against the tips.
const SHELL: f32 = 0.78;
/// How much nearer than the average each cylinder is. No net sum per bank, so the firing orders keep their
/// level; the half orders beside them get about the shares they have in the recordings.
const NEARNESS: [[f32; 6]; 2] = [[-0.98, 1.58, 1.41, -0.23, -0.89, -0.89], [-1.57, -0.03, -1.38, 1.13, 0.24, 1.61]];
const UNEVEN: f32 = 0.33;
/// Low growl of the same unequal pulses: middle in Hz, width, level.
const GROWL_HZ: f32 = 175.0;
const GROWL_Q: f32 = 0.8;
const GROWL_LEVEL: f32 = 0.0133;
/// No two turns of a slow engine are alike: how far the share of one cylinder and the strength of the whole
/// stray, and for how long, seconds.
const SWAY: f32 = 0.40;
const SWAY_S: f32 = 0.25;
const SURGE: f32 = 0.15;
const SURGE_S: f32 = 0.6;
/// Slow gas goes the long way, through the packing of the silencer box. What that way leaves of the wave from the
/// tips, of the tearing of the pulses, of the scatter of their arrival and of the gas noise, and the corner, Hz, below which the banks lose their
/// difference in the box: what is left of order 3, which no recording of an idle shows as strong as a pull does.
const BOXED: Boxed = Boxed { wave: 0.72, rough: 0.30, late: 0.60, hiss: 0.70, shared: 300.0 };
/// Speed of the gas at the tips below which it goes quiet.
const CALM: f32 = 0.08;
/// How far the flaps stand open at idle in the sharpest mode.
const FLAPS_AT_IDLE: f32 = 0.25;
/// Fast gas grazing the holes of the box damps what rings behind them: flow at which half is left.
const GRAZED: f32 = 0.14;
/// With the flaps shut the box belongs to the idle only: revs between which it falls silent.
const SHUT_BOX_RPM: (f32, f32) = (1100.0, 1900.0);

struct Boxed {
    wave: f32,
    rough: f32,
    late: f32,
    hiss: f32,
    shared: f32,
}

/// With the flaps open in the cold, the pulses pass straight through, and the bare metal of tail pipe and tips rings
/// with their edges: the rasp of the bark. Modes per bank, Hz; their level and width.
const RASP_HZ: [[f32; 4]; 2] = [[540.0, 790.0, 1130.0, 1610.0], [650.0, 930.0, 1360.0, 1900.0]];
const RASP_LEVEL: [f32; 4] = [1.4, 1.8, 2.4, 3.1];
const RASP_Q: f32 = 3.0;

/// Fuel on cold walls per cylinder, against the mean: the runners beside the throttle stay coldest.
const WALL_SHARE: [f32; 12] = [-0.9, 0.7, 1.0, -0.5, -1.0, 0.7, 0.8, -1.0, 0.4, 1.0, -0.6, -0.6];

/// Voice left to the pipes while the limiter holds the fuel back.
const STARVED_LEVEL: f32 = 0.40;
/// Mean height of the bang when the limiter lets the fuel back in, atmospheres in the manifold.
const CRACK: f32 = 1.5;

struct Unrest {
    swirl: f32,
    rough: f32,
    late: f32,
    hiss: f32,
    /// The slow gas in packing and valve.
    rush: f32,
}

impl Unrest {
    /// `flow`: recent flow at the tip, 0.03 at idle, at most 0.09 in the flare of a start, 0.2 to 0.45 at
    /// 8,000 rpm.
    fn at(flow: f32, input: &GasInput) -> Self {
        // With a foot on the pedal the calm grows from the first extra gas, so that the noise of an idle never
        // swells into the pull. Tied to the pedal alone it would leave a hole before the revs rise.
        let k = input.outside * lerp(smoothstep(0.10, 0.14, flow), smoothstep(0.03, 0.10, flow), input.driven);
        let mix = |slow: f32, fast: f32| lerp(slow, fast, k);
        Self {
            swirl: mix(SLOW.swirl, FAST.swirl),
            rough: mix(SLOW.rough, FAST.rough),
            late: mix(SLOW.late, FAST.late),
            hiss: mix(SLOW.hiss, FAST.hiss),
            rush: mix(SLOW.rush, FAST.rush),
        }
    }
}

const PEAK_LIFT: f32 = 0.0115;
const FLANK: f32 = 0.55;
const TABLE: usize = 2048;

struct Tables {
    volume: Vec<f32>,
    exhaust: Vec<f32>,
    intake: Vec<f32>,
    burned: Vec<f32>,
}

impl Tables {
    fn new() -> Self {
        let theta = |i: usize| i as f32 / TABLE as f32 * 4.0 * PI;
        let grid = 0..=TABLE;
        // Two valves per side: curtain area times discharge, limited by the port throat.
        let area = |diameter: f32, throat: f32, intake: bool| {
            move |i: usize| {
                // Same timing and peak as the visible valve, with the steep flanks of a real cam:
                // the blowdown pulse, and with it the firing note, depends on them.
                let lift = crank::valve_lift(0, theta(i) + crank::firing_angle(0), intake) / PEAK_LIFT;
                let curtain = 2.0 * PI * diameter * PEAK_LIFT * lift.powf(FLANK) * 0.68;
                curtain * throat / (curtain * curtain + throat * throat).sqrt()
            }
        };
        Self {
            volume: grid.clone().map(|i| crank::cylinder_volume(0, theta(i) + crank::firing_angle(0))).collect(),
            exhaust: grid.clone().map(area(0.0325, 1.5e-3, false)).collect(),
            intake: grid.map(area(0.0385, 2.0e-3, true)).collect(),
            burned: (0..=256).map(|i| 1.0 - (-5.0 * (i as f32 / 256.0).powi(3)).exp()).collect(),
        }
    }
    fn at(table: &[f32], x: f32) -> f32 {
        let i = x as usize;
        table[i] + (table[i + 1] - table[i]) * (x - i as f32)
    }
}

/// Mass flow through an orifice whose ends move towards each other by `z * flow` in total
/// (pipe wave impedance), solved in closed form so it stays stable at any valve lift.
fn orifice(p_up: f32, t_up: f32, p_down: f32, area: f32, z: f32) -> f32 {
    let dp = p_up - p_down;
    if dp <= 0.0 || area <= 0.0 {
        return 0.0;
    }
    // Compressibility correction that meets the choked flow at the critical ratio.
    let k = 1.0 - 1.107 * (dp / p_up).min(0.46);
    let g = area * area * 2.0 * p_up / (R * t_up) * k;
    let flow = 0.5 * ((g * g * z * z + 4.0 * g * dp).sqrt() - g * z);
    flow.min(area * p_up * CHOKE / (R * t_up).sqrt())
}

#[derive(Clone, Copy, Default)]
struct Cylinder {
    mass: f32,
    energy: f32,
    volume: f32,
    /// Unburned mixture, kg.
    fresh: f32,
    /// Fuel-bearing mixture that will leave unburned, kg.
    raw: f32,
    heat: f32,
    start: f32,
    duration: f32,
    burned: f32,
    /// Fixed build tolerance.
    trim: f32,
    timing: f32,
    /// Exhaust cam and lash error in table steps, up to 2 crank degrees, and port flow. These fixed
    /// differences are what fills in the half orders.
    cam: f32,
    port: f32,
    /// Sound speed of the slug this cylinder last blew down, relative to the bank's gas.
    slug: f32,
    /// Share of the fuel this cylinder loses to or gains from cold walls.
    wall: f32,
    /// Slow cycle-to-cycle wander.
    wander: f32,
    pressure: f32,
    decided: bool,
}

#[derive(Clone, Copy, Default)]
struct Pop {
    age: f32,
    amp: f32,
    rise: f32,
    fall: f32,
    /// Second report of a double bang, seconds after the first.
    echo: f32,
}

impl Pop {
    fn value(&self) -> f32 {
        // Overpressure, then the rarefaction as the gas cools: no net push, so no false sub-bass.
        let one = |t: f32| if t < 0.0 { 0.0 } else { (1.0 - (-t / self.rise).exp()) * (-t / self.fall).exp() * (1.0 - t / self.fall) };
        self.amp * (one(self.age) + 0.6 * one(self.age - self.echo))
    }
}

struct Bank {
    forward: [Delay; 6],
    back: [Delay; 6],
    wall: [OnePole; 6],
    wall_back: [OnePole; 6],
    pipe1: [Delay; 2],
    pipe2: [Delay; 2],
    tail: [Delay; 2],
    loss: [OnePole; 6],
    cat: [OnePole; 2],
    chamber: [Delay; 2],
    chamber_low: [OnePole; 4],
    /// Helmholtz mode of chamber volume and neck: the rumble at idle.
    chamber_boom: Biquad,
    /// Recent flow along the perforated pipe.
    grazing: OnePole,
    /// Rush of slow gas through packing and valve: warm band-limited noise.
    rush: [OnePole; 2],
    /// Turbulence riding on the wave itself: its roughness, and its scatter in time.
    ragged: OnePole,
    late: OnePole,
    /// A slow stream is uneven: it swells for a breath, and flutters from one firing to the next.
    breath: [OnePole; 2],
    late_line: Delay,
    open_end: OnePole,
    radiate: OnePole,
    jet: [OnePole; 2],
    /// Low end the silencer shares between the banks.
    shared: OnePole,
    /// Perforations, packing and bends between the silencer and the open air.
    scatter: Scatter,
    /// What crosses the silencer to the other tip.
    across: OnePole,
    shell: Shell,
    gust: OnePole,
    /// The same flow averaged over the length of the plume.
    plume: [OnePole; 2],
    /// The same flow at the moment, at the lip of the tip.
    puff: OnePole,
    /// Turbulence and hot spots make the travel time through the pipes wander.
    swirl: [OnePole; 2],
    port_edge: OnePole,
    beam: OnePole,
    port_noise: OnePole,
    pops: [Pop; 5],
    pop_noise: OnePole,
    /// Gas and pipe-wall temperature, K.
    gas_t: f32,
    wall_t: f32,
    /// Unburned mixture collected in the hot manifold, kg.
    pool: f32,
    // Intake side.
    runner_out: [Delay; 6],
    runner_in: [Delay; 6],
    runner_loss: [OnePole; 6],
    plenum: f32,
    /// Share of unburned air in runners and plenum. Overlap pushes exhaust back up the runners,
    /// and it must not come back as fuel-bearing charge.
    runner_purity: [f32; 6],
    plenum_purity: f32,
    snorkel: [Delay; 2],
    snorkel_loss: OnePole,
    airbox: OnePole,
    intake_radiate: OnePole,
    intake_hiss: [OnePole; 2],
}

/// Waves are small against `PATM`, crests run faster than troughs: the read point moves with the
/// wave's own height.
fn steep_read(line: &Delay, delay: f32) -> f32 {
    const SLOPE: f32 = (GAMMA + 1.0) / (2.0 * GAMMA);
    let w = line.read(delay) / PATM;
    line.read(delay * (1.0 - SLOPE * w.clamp(-0.35, 0.7)))
}

#[derive(Clone, Copy, Default)]
pub struct GasInput {
    /// Crank position over the 720° cycle, 0..1, and its advance per output sample.
    pub cycle: f32,
    pub advance: f32,
    /// Effective throttle opening, 0..1 of the full area.
    pub throttle: f32,
    pub fuel: bool,
    pub spark: bool,
    /// Extra spark retard, crank degrees.
    pub retard: f32,
    /// Scales the heat release so brake torque follows the factory curve.
    pub efficiency: f32,
    /// Relative cycle-to-cycle burn scatter.
    pub scatter: f32,
    /// 0..1: share of overrun cycles that burn late or leave raw fuel in the manifold.
    pub afterfire: f32,
    /// Weak pops close behind another one stay out.
    pub sparse: bool,
    /// Silencer bypass, 0..1.
    pub bypass: f32,
    /// The same for a warm car: the silencer box speaks by this, however far a cold start opens the flaps.
    pub warm_bypass: f32,
    /// Short intake runners, 0..1.
    pub short_runners: f32,
    /// 0 listener in the seat .. 1 outside.
    pub outside: f32,
    /// 0 foot off the pedal .. 1 on it. Exactly 0 until the pedal is first touched.
    pub driven: f32,
    /// 0 firing .. 1 the limiter holds the fuel back.
    pub starved: f32,
    /// How unequal the mixture is from cylinder to cylinder: fuel that wets cold runner walls reaches some late.
    pub wet: f32,
}

/// Summed pressure of twelve cylinders at rest, bar.
pub const STILL_STRUCTURE: f32 = 12.0 * PATM * 1e-5;

#[derive(Clone, Copy, Default)]
pub struct GasOutput {
    /// Radiated pressure at the two tips (left, right).
    pub tail: [f32; 2],
    pub intake: [f32; 2],
    /// Gas torque on the crank, Nm.
    pub torque: f32,
    /// Summed cylinder pressure for structure-borne noise, bar.
    pub structure: f32,
    /// Gas torque as the mounts next to the cabin feel it, Nm.
    pub mount: f32,
    /// Largest report started in this sample.
    pub bang: f32,
}

pub struct Gas {
    tables: Tables,
    cylinders: [Cylinder; 12],
    banks: [Bank; 2],
    rng: Rng,
    /// Its own noise, so that everything else sounds the same with or without it.
    unrest: Rng,
    sway: Rng,
    halve: [Halve; 4],
    /// What of the last pops is still in the ear.
    recent: Recent,
    /// Internal sample rate.
    rate: f32,
}

/// Strength of the pops just gone, on the scale of `GasOutput::bang`, fading.
struct Recent(f32);

/// Pops from here up always sound.
const STRONG: f32 = 1.0;
/// A weaker one needs this much of what is still in the ear. Takes a quarter to a third of the clear pops out of a lift-off.
const CROWD: f32 = 2.5;
const FADE_S: f32 = 0.30;
/// Heat of a late burn that sounds like a pop of strength 1, J.
const LATE_FULL: f32 = 1200.0;

impl Recent {
    fn fade(&mut self, dt: f32) {
        self.0 = if self.0 < 1e-4 { 0.0 } else { self.0 * (1.0 - dt / FADE_S) };
    }
    /// True if a pop of this strength is to stay out.
    fn drowns(&mut self, strength: f32, sparse: bool) -> bool {
        let out = sparse && strength < (CROWD * self.0).min(STRONG);
        if !out {
            self.0 = self.0.max(strength);
        }
        out
    }
}

impl Gas {
    pub fn new(output_rate: f32, draw: u32) -> Self {
        let rate = output_rate * 2.0;
        let tables = Tables::new();
        let mut rng = Rng::new(539 + draw);
        let max = |metres: f32, speed: f32| Delay::new((metres / speed * rate * 1.5) as usize + 8);
        let mut cylinders = [Cylinder::default(); 12];
        for (i, c) in cylinders.iter_mut().enumerate() {
            let phase = (1.0 - crank::FIRING_ORDER.iter().position(|&f| f as usize == i + 1).unwrap() as f32 / 12.0).fract();
            c.volume = Tables::at(&tables.volume, phase * TABLE as f32);
            c.mass = PATM * c.volume / (R * T_AIR);
            c.energy = c.mass * CV * T_AIR;
            c.pressure = PATM;
            c.trim = 1.0 + 0.05 * rng.white();
            c.timing = 1.5 * rng.white();
            c.cam = 2.0 * rng.white() * TABLE as f32 / 720.0; 
            c.port = 1.0 + 0.06 * rng.white();
            c.slug = 1.0;
            c.wall = WALL_SHARE[i];
            c.duration = 0.08;
        }
        let bank = |b: usize| Bank {
            shared: OnePole(0.0),
            across: OnePole(0.0),
            shell: Shell::new(b, rate),
            scatter: Scatter::new(SCATTER_MS[b], SCATTER_GAIN, rate),
            forward: PRIMARY_LENGTH.map(|l| max(l, 330.0)),
            back: PRIMARY_LENGTH.map(|l| max(l, 330.0)),
            wall: Default::default(),
            wall_back: Default::default(),
            pipe1: [0; 2].map(|_| max(LENGTH_1[b], 330.0)),
            pipe2: [0; 2].map(|_| max(LENGTH_2[b], 330.0)),
            tail: [0; 2].map(|_| max(LENGTH_TAIL[b], 330.0)),
            loss: Default::default(),
            cat: Default::default(),
            chamber: [0; 2].map(|_| max(1.6, 330.0)),
            chamber_low: Default::default(),
            grazing: OnePole(0.0),
            rush: Default::default(),
            ragged: OnePole(0.0),
            late: OnePole(0.0),
            breath: Default::default(),
            late_line: Delay::new(256),
            chamber_boom: Biquad::low(98.0 + 9.0 * b as f32, 1.7, rate),
            open_end: Default::default(),
            radiate: Default::default(),
            jet: Default::default(),
            gust: Default::default(),
            plume: Default::default(),
            puff: OnePole(0.0),
            swirl: Default::default(),
            port_edge: Default::default(),
            beam: Default::default(),
            port_noise: Default::default(),
            pops: Default::default(),
            pop_noise: Default::default(),
            gas_t: 320.0,
            wall_t: 305.0,
            pool: 0.0,
            runner_out: [0; 6].map(|_| max(0.5, 330.0)),
            runner_in: [0; 6].map(|_| max(0.5, 330.0)),
            runner_loss: Default::default(),
            plenum: PATM,
            runner_purity: [1.0; 6],
            plenum_purity: 1.0,
            snorkel: [0; 2].map(|_| max(0.8, 330.0)),
            snorkel_loss: Default::default(),
            airbox: Default::default(),
            intake_radiate: Default::default(),
            intake_hiss: Default::default(),
        };
        let banks = [bank(0), bank(1)];
        Self { tables, cylinders, banks, rng, unrest: Rng::new(1603 + draw), sway: Rng::new(2207 + draw), halve: Default::default(), recent: Recent(0.0), rate }
    }

    /// Cylinder pressures 1..12, bar.
    pub fn pressures(&self) -> [f32; 12] {
        self.cylinders.map(|c| c.pressure * 1e-5)
    }
    pub fn wall_temperature(&self) -> f32 {
        0.5 * (self.banks[0].wall_t + self.banks[1].wall_t)
    }
    pub fn plenum_bar(&self) -> f32 {
        0.5e-5 * (self.banks[0].plenum + self.banks[1].plenum)
    }

    /// Light whatever fuel sits in the manifolds now (the re-light after a shift cut).
    pub fn detonate(&mut self, strength: f32) {
        for b in 0..2 {
            let scale = strength * (0.85 + 0.3 * self.rng.unit());
            let pop = Pop { age: -0.002 * b as f32, amp: scale * PATM, rise: 2.0e-4, fall: 0.9e-3, echo: 0.011 + 0.006 * self.rng.unit() };
            self.banks[b].add_pop(pop);
            self.banks[b].pool *= 0.2;
        }
    }

    /// The first charges after a cut on the limiter light what the last ones left in the manifolds: a bang of
    /// the same kind as those of the overrun, now from one bank, now from the other.
    pub fn crack(&mut self, strength: f32) -> f32 {
        let b = (self.rng.unit() < 0.5) as usize;
        let amp = strength * CRACK * (0.6 + 0.8 * self.rng.unit() * self.rng.unit());
        let pop = Pop {
            age: 0.0,
            amp: amp * PATM,
            rise: 1.2e-4 + 2.5e-4 * self.rng.unit(),
            fall: (3.0 + 4.0 * self.rng.unit()) * 1e-3,
            echo: 0.006 + 0.010 * self.rng.unit(),
        };
        self.banks[b].add_pop(pop);
        amp
    }

    /// One output sample (two internal steps).
    pub fn step(&mut self, input: &GasInput) -> GasOutput {
        let mut sub = [GasOutput::default(); 2];
        for (k, out) in sub.iter_mut().enumerate() {
            let cycle = input.cycle + input.advance * 0.5 * (k as f32 + 1.0);
            *out = self.substep(cycle - cycle.floor(), input);
        }
        let mut h = self.halve.iter_mut();
        let mut join = |f: fn(&GasOutput) -> f32| h.next().unwrap().run(f(&sub[0]), f(&sub[1]));
        GasOutput {
            tail: [join(|o| o.tail[0]), join(|o| o.tail[1])],
            intake: [join(|o| o.intake[0]), join(|o| o.intake[1])],
            torque: 0.5 * (sub[0].torque + sub[1].torque),
            structure: 0.5 * (sub[0].structure + sub[1].structure),
            mount: 0.5 * (sub[0].mount + sub[1].mount),
            bang: sub[0].bang.max(sub[1].bang),
        }
    }

    fn substep(&mut self, cycle: f32, input: &GasInput) -> GasOutput {
        let mut out = GasOutput::default();
        let dt = 1.0 / self.rate;
        self.recent.fade(dt);
        let mut arriving = [[0.0f32; 6]; 2];
        for (b, bank) in self.banks.iter_mut().enumerate() {
            let speed = 19.54 * bank.gas_t.sqrt();
            let z_port = speed / A_PRIMARY;
            let runner = lerp(0.40, 0.23, input.short_runners);
            let runner_delay = runner / 350.0 * self.rate - 1.0;
            let mut into_plenum = 0.0;
            let mut uneven = 0.0;
            let mut out_mass = 0.0;
            let mut out_heat = 0.0;
            let port_hiss = bank.port_noise.low(self.rng.white(), 0.55);
            let port_hiss = bank.port_edge.high(port_hiss, corner(2500.0, self.rate));
            bank.swirl_noise(&mut self.rng, self.rate);
            for row in 0..6 {
                let index = b * 6 + row;
                let cyl = &mut self.cylinders[index];
                let mut phase = cycle - SLOT[index] as f32 / 12.0;
                if phase < 0.0 {
                    phase += 1.0;
                }
                // A tiny negative phase can round up to exactly one turn.
                let x = (phase * TABLE as f32).min(TABLE as f32 - 0.01);

                // Compression, expansion, combustion.
                let volume = Tables::at(&self.tables.volume, x);
                let dv = volume - cyl.volume;
                let k = (GAMMA - 1.0) * dv / (volume + cyl.volume);
                cyl.energy *= (1.0 - k) / (1.0 + k);
                cyl.volume = volume;
                cyl.combust(phase, input, &self.tables.burned, &mut self.rng, &mut self.recent);
                let mut temperature = cyl.energy / (cyl.mass * CV);
                cyl.energy -= cyl.mass * CV * (temperature - 430.0) * (28.0 * dt);
                let mut pressure = (GAMMA - 1.0) * cyl.energy / volume;

                // Exhaust valve into the primary pipe.
                let length = PRIMARY_LENGTH[row] / (speed * cyl.slug) * self.rate - 1.0;
                let w_in = bank.wall_back[row].low(bank.back[row].read(length), 0.62) * 0.985;
                let base = PATM + 2.0 * w_in;
                let area = Tables::at(&self.tables.exhaust, (x + cyl.cam).clamp(0.0, TABLE as f32 - 0.01)) * cyl.port;
                let flow = if area <= 0.0 {
                    0.0
                } else if pressure > base {
                    let m = orifice(pressure, temperature, base, area, z_port).min(0.2 * cyl.mass / dt);
                    let part = m * dt / cyl.mass;
                    cyl.energy -= m * dt * CP * temperature;
                    cyl.fresh -= cyl.fresh * part;
                    let raw = cyl.raw * part;
                    cyl.raw -= raw;
                    bank.pool += raw;
                    cyl.mass -= m * dt;
                    out_mass += m;
                    out_heat += m * temperature;
                    m
                } else {
                    let m = orifice(base, bank.gas_t, pressure, area, z_port);
                    cyl.energy += m * dt * CP * bank.gas_t;
                    cyl.mass += m * dt;
                    -m
                };
                // Separated flow past the valve is loud and never the same twice. It follows the jet's
                // speed, not its mass, so it hisses with every pulse even at idle.
                let jet = (flow.abs() / (area.max(1e-6) * 260.0)).min(1.0);
                let turbulent = flow * (1.0 + 0.03 * jet * port_hiss + (flow.abs() * 0.18).min(0.036) * self.rng.white() * (area > 0.0) as u32 as f32);
                bank.forward[row].push(w_in + z_port * turbulent);
                arriving[b][row] = steep_read(&bank.forward[row], length);

                // Intake valve from its runner.
                let w_run = bank.runner_loss[row].low(bank.runner_in[row].read(runner_delay), 0.5) * 0.97;
                let z_run = 350.0 / A_RUNNER;
                let area = Tables::at(&self.tables.intake, x);
                temperature = cyl.energy / (cyl.mass * CV);
                pressure = (GAMMA - 1.0) * cyl.energy / volume;
                let head = PATM + 2.0 * w_run;
                let flow = if area <= 0.0 {
                    0.0
                } else if head > pressure {
                    let m = orifice(head, T_AIR, pressure, area, z_run);
                    cyl.energy += m * dt * CP * T_AIR;
                    cyl.mass += m * dt;
                    cyl.fresh += m * dt * bank.runner_purity[row];
                    m
                } else {
                    let m = orifice(pressure, temperature, head, area, z_run).min(0.2 * cyl.mass / dt);
                    let fresh = cyl.fresh * (m * dt / cyl.mass);
                    let purity = &mut bank.runner_purity[row];
                    *purity += (cyl.fresh / cyl.mass - *purity) * (m * dt / RUNNER_MASS).min(1.0);
                    cyl.fresh -= fresh;
                    cyl.energy -= m * dt * CP * temperature;
                    cyl.mass -= m * dt;
                    -m
                };
                bank.runner_out[row].push(w_run - z_run * flow);
                // Open end at the plenum: total pressure there is the plenum's.
                let arrive = bank.runner_out[row].read(runner_delay);
                let reflect = (bank.plenum - PATM) - arrive;
                bank.runner_in[row].push(reflect);
                let up = (arrive - reflect) / z_run;
                into_plenum += up;
                uneven += up * NEAR[row];
                let purity = &mut bank.runner_purity[row];
                if up > 0.0 {
                    bank.plenum_purity += (*purity - bank.plenum_purity) * (up * dt / PLENUM_MASS);
                } else {
                    *purity += (bank.plenum_purity - *purity) * (-up * dt / RUNNER_MASS).min(1.0);
                }

                cyl.pressure = (GAMMA - 1.0) * cyl.energy / volume;
                let slope = (self.tables.volume[x as usize + 1] - self.tables.volume[x as usize]) * TABLE as f32;
                let torque = (cyl.pressure - PATM) * slope / (4.0 * PI);
                out.torque += torque;
                out.mount += torque * REACH[b][row];
                out.structure += cyl.pressure * 1e-5;
            }

            // Plenum, throttle and snorkel.
            let z = 345.0 / A_SNORKEL;
            let snorkel_delay = 0.55 / 345.0 * self.rate - 1.0;
            let w = bank.snorkel_loss.low(bank.snorkel[0].read(snorkel_delay), 0.4) * 0.96;
            let area = A_THROTTLE * input.throttle;
            let head = PATM + 2.0 * w;
            // The throttle feels the runners beside it more than the far ones.
            let beside = bank.plenum + GROWL * 350.0 / A_RUNNER * uneven;
            let mut flow = if head > beside {
                orifice(head, T_AIR, beside, area, z)
            } else {
                -orifice(beside, T_AIR, head, area, z)
            };
            let edge = (1.0 - bank.plenum / PATM).clamp(0.0, 0.5);
            // Filter and airbox lining hold back nearly all of the rush past the throttle plate.
            flow *= 1.0 + (0.0004 + 0.0020 * edge) * self.rng.white();
            bank.plenum_purity += (1.0 - bank.plenum_purity) * (flow.max(0.0) * dt / PLENUM_MASS);
            bank.plenum = (bank.plenum + dt * 1.4 * R * T_AIR / PLENUM_VOLUME * (flow + into_plenum)).clamp(2000.0, 2.0 * PATM);
            bank.snorkel[1].push(w - z * flow);
            let arrive = bank.snorkel[1].read(snorkel_delay);
            bank.snorkel[0].push(-0.93 * arrive);
            let mouth = (arrive * 1.93) / PATM;
            let speed_in = (flow / 0.05).abs().min(3.0);
            let hiss = bank.intake_hiss[0].low(self.rng.white(), 0.28);
            let hiss = bank.intake_hiss[1].high(hiss, 0.03) * speed_in * speed_in * 0.0009;
            // The airbox passes the low orders and soaks up the rest.
            let boxed = bank.airbox.low(mouth, corner(600.0, self.rate));
            out.intake[b] = bank.intake_radiate.high(0.2 * mouth + 0.8 * boxed, corner(1213.0, self.rate)) + hiss;

            // Temperatures: gas follows the outflow, the pipe wall follows the gas.
            if out_mass > 0.0 {
                let blend = (out_mass * dt / 6.0e-3).min(0.05);
                bank.gas_t += blend * ((out_heat / out_mass * 0.86).clamp(320.0, 1450.0) - bank.gas_t);
            }
            bank.gas_t += (bank.wall_t - bank.gas_t) * dt * 1.5;
            bank.wall_t += dt * ((bank.gas_t - bank.wall_t) * (0.05 + 4.0 * out_mass.min(0.4)) - (bank.wall_t - 300.0) * 0.012);
        }

        // Exhaust network from the collectors to the tips.
        let mut to_cross = [0.0f32; 2];
        let mut from_cross = [0.0f32; 2];
        for b in 0..2 {
            let bank = &mut self.banks[b];
            let bang = bank.afterburn(input, dt, &mut self.rng, &mut self.recent);
            out.bang = out.bang.max(bang);
            let source = bank.pop_source(dt, &mut self.rng);
            let speed = 19.0 * bank.gas_t.sqrt() * (1.0 + SWIRL * Unrest::at(bank.grazing.0, input).swirl * bank.swirl[1].0);
            let d1 = LENGTH_1[b] / speed * self.rate - 1.0;
            let back = bank.loss[0].low(bank.pipe1[1].read(d1), 0.55) * 0.97;
            let total = 6.0 * A_PRIMARY + A_COLLECTOR;
            let sum: f32 = arriving[b].iter().sum();
            let junction = 2.0 * (A_PRIMARY * sum + A_COLLECTOR * back) / total + source;
            for row in 0..6 {
                bank.back[row].push(bank.wall[row].low(junction - arriving[b][row], 0.6) * 0.20);
            }
            // Above ka = 1 a pulse beams straight on through the merge instead of spreading back up
            // the other primaries.
            let beam = 0.50 * bank.beam.high(sum, corner(2700.0, self.rate));
            bank.pipe1[0].push(junction - back + beam);
            let ahead = steep_read(&bank.pipe1[0], d1);
            // Catalyst: flow resistance and scattering in the substrate.
            to_cross[b] = 0.86 * bank.cat[0].low(ahead, 0.50);
            let d2 = LENGTH_2[b] / speed * self.rate - 1.0;
            from_cross[b] = bank.loss[1].low(bank.pipe2[1].read(d2), 0.55) * 0.97;
            let up = 0.30 * bank.cat[1].low(from_cross[b], 0.45);
            bank.pipe1[1].push(up + 0.05 * ahead);
        }
        for b in 0..2 {
            let bank = &mut self.banks[b];
            let unrest = Unrest::at(bank.grazing.0, input);
            // Open flaps let the gas pass the box by.
            let through = ((1.0 - input.warm_bypass) / (1.0 - FLAPS_AT_IDLE)).min(1.0);
            // Shut flaps keep the gas slow at any revs, so there the revs themselves end it.
            let shut = (1.0 - input.warm_bypass / FLAPS_AT_IDLE).max(0.0);
            let revs = input.advance * self.rate * 60.0;
            let idling = 1.0 - shut * smoothstep(SHUT_BOX_RPM.0, SHUT_BOX_RPM.1, revs);
            let boxed = input.outside * through * idling / (1.0 + (bank.grazing.0 / GRAZED).powi(4));
            let speed = 17.4 * bank.gas_t.sqrt() * (1.0 + SWIRL * unrest.swirl * bank.swirl[1].0);
            let d2 = LENGTH_2[b] / (speed * 1.09) * self.rate - 1.0;
            bank.pipe2[0].push(to_cross[b]);
            let x = steep_read(&bank.pipe2[0], d2);
            // Silencer: straight through past the open valve, or via two packed chambers.
            bank.chamber[0].push(x);
            let c1 = bank.chamber_low[0].low(bank.chamber[0].read(0.42 / speed * self.rate), corner(1500.0, self.rate));
            let c2 = bank.chamber_low[1].low(bank.chamber[0].read(0.97 / speed * self.rate), corner(900.0, self.rate));
            let boom = bank.chamber_boom.run(x);
            let muffled = bank.chamber_low[2].low(0.55 * c1 + 0.45 * c2, corner(720.0, self.rate)) + 0.75 * boom;
            let direct = bank.loss[2].low(x, 0.75);
            // The open pipe is perforated: the chambers keep breathing through it, less so when fast
            // gas grazes the holes. Without that a shift cut leaves them booming on their own.
            let breath = 0.60 / (1.0 + (4.0 * bank.grazing.0).powi(2));
            let sent = lerp(muffled, 0.95 * direct + breath * boom, input.bypass);

            let dt_tail = LENGTH_TAIL[b] / speed * self.rate - 1.0;
            let up = bank.loss[3].low(bank.tail[1].read(dt_tail), 0.6);
            let returned = up * lerp(0.0, 0.30, input.bypass) - 0.12 * (1.0 - input.bypass) * x;
            bank.pipe2[1].push(returned);
            bank.tail[0].push(sent - 0.12 * up);
            let end = steep_read(&bank.tail[0], dt_tail);
            // Open end: low frequencies reflect inverted, high frequencies leave.
            let reflected = -0.82 * bank.open_end.low(end, corner(2600.0, self.rate));
            bank.tail[1].push(reflected);
            let velocity = (end - reflected) / PATM;
            // Far field of a small source rises 6 dB per octave up to ka = 1: 680 Hz in the cold air
            // outside a 160 mm tip.
            let wave = bank.radiate.high(velocity, corner(680.0, self.rate));
            // Turbulence tears at the pulses: noise that exists only where a pulse is, and arrival times
            // that scatter by 0.08 ms rms. More of the first and the idle chops, as on no recording.
            let unit = |k: f32| (3.0 * (2.0 - k) / k).sqrt();
            let (k_rough, k_late) = (corner(3000.0, self.rate), corner(300.0, self.rate));
            let rough = bank.ragged.low(self.rng.white(), k_rough) * unit(k_rough);
            let late = bank.late.low(self.rng.white(), k_late) * unit(k_late);
            bank.late_line.push(wave * (1.0 + 0.25 * unrest.rough * lerp(1.0, BOXED.rough, boxed) * rough));
            let delay = (6.7e-4 + 8.0e-5 * unrest.late * lerp(1.0, BOXED.late, boxed) * late) * self.rate;
            let wave = bank.scatter.run(bank.late_line.read(delay.clamp(1.0, 250.0)));
            // Jet noise rises steeply with exit speed. It is made along several diameters of plume, which
            // takes a few milliseconds to pass, so it swells with the pulses but never gates on them.
            let gust = bank.gust.low(velocity.abs(), 0.25);
            bank.grazing.low(gust, tau(0.15, self.rate));
            let k_plume = tau(0.003, self.rate);
            let first = bank.plume[0].low(gust, k_plume);
            let gust = bank.plume[1].low(first, k_plume);
            // Slow gas hardly hisses: the power of flow noise grows with the sixth power of the speed at the moment, and
            // its pitch with the speed. An idle has it only in the crest of each puff, and dull.
            let speed_now = bank.puff.low(velocity.abs(), tau(0.0007, self.rate));
            let crest = speed_now / (speed_now + CALM);
            let puff = lerp(1.0, crest * crest, input.outside);
            let hiss = bank.jet[0].low(self.rng.white(), corner(5200.0, self.rate) * lerp(1.0, 0.25 + 0.75 * crest, input.outside));
            let hiss = bank.jet[1].high(hiss, corner(420.0, self.rate));
            // A slow stream still rushes through the packing and past the valve, whatever the jet does. It
            // swells with every firing, so an idle breathes instead of hissing.
            let swell = (1.0 + 2.0 * (first - gust) / (gust + 1.0e-4)).clamp(0.0, 1.8);
            let trickle = 0.08 * (-10.0 * gust).exp() * swell;
            let (k_breath, k_flutter) = (tau(0.30, self.rate), corner(40.0, self.rate));
            let breath = bank.breath[0].low(self.unrest.white(), k_breath) * unit(k_breath);
            let flutter = bank.breath[1].low(self.unrest.white(), k_flutter) * unit(k_flutter);
            let slow = 1.0 / (1.0 + (4.0 * bank.grazing.0).powi(2));
            let uneven = (slow * (1.0 - input.outside) * (BREATH * breath + FLUTTER * flutter)).exp();
            let rush = bank.rush[0].low(self.rng.white(), corner(1800.0, self.rate));
            let rush = bank.rush[1].high(rush, corner(260.0, self.rate));
            let hush = lerp(1.0, BOXED.hiss, boxed);
            // Long waves see one silencer volume and lose their bank; more so with the valves closed.
            let shared = bank.shared.low(wave, corner(lerp(lerp(260.0, 100.0, input.bypass), BOXED.shared, boxed), self.rate));
            let even = 0.5 * (BANK_LEVEL[0] + BANK_LEVEL[1]);
            let own = BANK_LEVEL[b] * wave + (even - BANK_LEVEL[b]) * shared;
            // Unfired cylinders only pump. The lossless valves make too much of that: in the recordings the sound
            // falls by 10 dB and more within 30 ms of a cut, bangs aside.
            let own = own * lerp(1.0, STARVED_LEVEL, input.starved) * lerp(1.0, BOXED.wave, boxed);
            // One silencer box feeds both tips. Only long waves cross it: the packing absorbs short ones.
            // Were they to reach both tips, the pair would comb-filter at every fixed listening point.
            out.tail[b] += (0.5 + TIP_SPLIT) * own + hush * unrest.hiss * hiss * gust * (0.036 + 0.032 * gust.min(1.2)) * lerp(0.10, 1.0, input.warm_bypass) * uneven * puff + hush * unrest.rush * rush * gust * trickle * uneven * puff;
            if boxed > 0.0 {
                out.tail[b] += boxed * SHELL * bank.shell.ring(b, &arriving[b], &mut self.sway);
                out.tail[b] += boxed * bank.shell.rasp(direct * (input.bypass - input.warm_bypass));
            }
            out.tail[1 - b] += (0.5 - TIP_SPLIT) * bank.across.low(own, corner(600.0, self.rate));
        }
        out
    }
}

/// Firing slot (0..11) of each cylinder.
const SLOT: [u8; 12] = {
    let mut slot = [0; 12];
    let mut i = 0;
    while i < 12 {
        slot[crank::FIRING_ORDER[i] as usize - 1] = i as u8;
        i += 1;
    }
    slot
};

impl Cylinder {
    /// `phase` 0..1 with 0 at firing TDC.
    fn combust(&mut self, phase: f32, input: &GasInput, burned: &[f32], rng: &mut Rng, recent: &mut Recent) {
        const DEGREES: f32 = 1.0 / 720.0;
        // The charge is trapped by now and the earliest spark is still ahead.
        if phase > 0.93 && !self.decided {
            self.decided = true;
            self.burned = 0.0;
            self.heat = 0.0;
            self.slug = 1.0 + 0.02 * rng.normal();
            self.wander = 0.55 * self.wander + 0.45 * rng.normal();
            let scatter = input.scatter;
            // 2.9 MJ per kg of stoichiometric charge, less dissociation and crevice losses.
            let full = self.fresh * 2.05e6 * input.efficiency * self.trim * (1.0 + input.wet * self.wall) * (1.0 + scatter * self.wander).clamp(0.3, 1.4);
            let dilution = 1.0 - self.fresh / self.mass;
            // A burn can drag on, but it cannot be much quicker than a good one: without the floor a rare draw burns
            // the charge almost at once and the cylinder peaks above 200 bar.
            self.duration = (50.0 + 45.0 * dilution) * DEGREES * (1.0 + 1.6 * scatter * rng.normal()).max(0.75);
            let advance = 24.0 + 22.0 * dilution - input.retard + self.timing + 28.0 * scatter * rng.normal();
            self.start = -advance * DEGREES;
            let late = !input.fuel && rng.unit() < 0.06 * input.afterfire;
            if input.fuel && input.spark {
                self.heat = full;
                self.fresh = 0.0;
            } else if late {
                self.heat = if recent.drowns(full / LATE_FULL, input.sparse) { 0.0 } else { 0.75 * full };
                self.start = (35.0 + 45.0 * rng.unit()) * DEGREES;
                self.duration = 0.13;
                self.fresh = 0.0;
            } else if input.fuel || rng.unit() < 0.5 * input.afterfire {
                self.raw = self.fresh;
            }
        }
        if (0.4..0.9).contains(&phase) {
            self.decided = false;
        }
        if self.heat > 0.0 && self.burned < 0.99 {
            let p = if phase > 0.5 { phase - 1.0 } else { phase };
            let s = (p - self.start) / self.duration;
            if s > 0.0 {
                let x = Tables::at(burned, (s * 256.0).min(255.99));
                if x > self.burned {
                    self.energy += self.heat * (x - self.burned);
                    self.burned = x;
                }
            }
        }
    }
}

/// What rings beside the tips while the engine idles.
struct Shell {
    modes: [Biquad; 3],
    growl: Biquad,
    metal: [Biquad; 4],
    sway: [OnePole; 6],
    surge: OnePole,
    k_sway: f32,
    k_surge: f32,
}

impl Shell {
    fn new(b: usize, rate: f32) -> Self {
        Self {
            modes: SHELL_HZ[b].map(|hz| Biquad::band(hz, SHELL_Q, rate)),
            growl: Biquad::band(GROWL_HZ, GROWL_Q, rate),
            metal: RASP_HZ[b].map(|hz| Biquad::band(hz, RASP_Q, rate)),
            sway: Default::default(),
            surge: OnePole(0.0),
            k_sway: tau(SWAY_S, rate),
            k_surge: tau(SURGE_S, rate),
        }
    }
    /// The bare metal behind the open flaps, struck by the wave `through` them.
    fn rasp(&mut self, through: f32) -> f32 {
        let modes = self.metal.iter_mut().zip(RASP_LEVEL).zip([1.0, -1.0, 1.0, -1.0]);
        modes.map(|((mode, level), sign)| sign * level * mode.run(through / PATM)).sum()
    }
    /// Sound of the waves that reach the collector of bank `b`.
    fn ring(&mut self, b: usize, arriving: &[f32; 6], rng: &mut Rng) -> f32 {
        let unit = |k: f32| (3.0 * (2.0 - k) / k).sqrt();
        let sway = SWAY * unit(self.k_sway);
        let (mut sum, mut near) = (0.0, 0.0);
        for ((wave, share), stray) in arriving.iter().zip(NEARNESS[b]).zip(&mut self.sway) {
            sum += wave / PATM;
            near += wave / PATM * (share + sway * stray.low(rng.white(), self.k_sway));
        }
        let hit = sum + UNEVEN * near;
        let mut out = GROWL_LEVEL * self.growl.run(near);
        // Neighbouring modes move against each other, so they fill the gap between them.
        for ((mode, level), sign) in self.modes.iter_mut().zip(SHELL_LEVEL).zip([1.0, -1.0, 1.0]) {
            out += sign * level * mode.run(hit);
        }
        out * (SURGE * unit(self.k_surge) * self.surge.low(rng.white(), self.k_surge)).exp()
    }
}

impl Bank {
    /// Unit-variance noise with the bandwidth of eddies convected through a pipe.
    fn swirl_noise(&mut self, rng: &mut Rng, rate: f32) -> f32 {
        let k = corner(250.0, rate);
        let drive = rng.white() * (12.0 / k).sqrt();
        let a = self.swirl[0].low(drive, k);
        self.swirl[1].low(a, k)
    }

    fn add_pop(&mut self, pop: Pop) {
        let oldest = self.pops.iter_mut().max_by(|a, b| a.age.total_cmp(&b.age)).unwrap();
        *oldest = pop;
    }

    /// Raw mixture in a hot manifold lights at random; bigger pools make bigger bangs.
    fn afterburn(&mut self, input: &GasInput, dt: f32, rng: &mut Rng, recent: &mut Recent) -> f32 {
        self.pool -= self.pool * dt * 2.2;
        let hot = smoothstep(400.0, 740.0, self.gas_t.max(self.wall_t));
        // One full-load charge is about 0.6 g.
        let charge = (self.pool / 6.0e-4).min(2.0);
        let rate = 40.0 * hot * charge * input.afterfire;
        if input.fuel || rng.unit() >= rate * dt {
            return 0.0;
        }
        let share = 0.35 + 0.65 * rng.unit();
        let size = charge * share;
        self.pool *= 1.0 - share;
        let amp = (0.3 + 0.7 * input.afterfire) * (0.35 + 1.1 * size) * (0.45 + 0.9 * rng.unit() * rng.unit() + 0.25 * rng.unit());
        // A pop that stays out still burns, too faintly to hear: it draws its random numbers, so the others keep
        // their place.
        let out = recent.drowns(amp, input.sparse);
        let amp = if out { 1.0e-6 } else { amp };
        self.add_pop(Pop {
            age: 0.0,
            amp: 0.45 * amp * PATM,
            rise: 1.2e-4 + 2.5e-4 * rng.unit(),
            fall: (3.0 + 7.0 * rng.unit() * size.max(0.3)) * 1e-3,
            echo: 0.006 + 0.022 * rng.unit(),
        });
        if out { 0.0 } else { amp }
    }

    fn pop_source(&mut self, dt: f32, rng: &mut Rng) -> f32 {
        let mut sum = 0.0;
        let mut flame = 0.0;
        for p in &mut self.pops {
            if p.amp > 0.0 {
                p.age += dt;
                sum += p.value();
                // The flame runs on down the pipe after the report: a short roar, not a dry click.
                let t = p.age.max(0.0);
                flame += p.amp * (1.0 - (-t / 0.004).exp()) * (-t / 0.030).exp();
                if p.age > 0.09 {
                    p.amp = 0.0;
                }
            }
        }
        if sum == 0.0 {
            return 0.0;
        }
        // Turbulent flame, not a clean pulse.
        let rough = self.pop_noise.low(rng.white(), 0.35);
        sum * (0.52 + 0.77 * rough) + 0.30 * flame * rough
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_weak_pops_close_behind_another_stay_out() {
        let after = |seconds: f32, strength: f32, sparse: bool| {
            let mut recent = Recent(0.0);
            assert!(!recent.drowns(0.5, sparse), "the first one always sounds");
            for _ in 0..(seconds * 96_000.0) as usize {
                recent.fade(1.0 / 96_000.0);
            }
            recent.drowns(strength, sparse)
        };
        assert!(after(0.05, 0.6, true));
        assert!(!after(0.05, 1.0, true), "a strong one never stays out");
        assert!(!after(0.60, 0.6, true), "nor a weak one on its own");
        assert!(!after(0.05, 0.6, false), "nor any while nothing is thinned");
    }
}
