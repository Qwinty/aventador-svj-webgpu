//! L539 acoustic model. The crankshaft lives here: gas dynamics, drivetrain and mix advance
//! together, and the snapshot tells the renderer where every part is.
//!
//! `gas` cylinders, exhaust and intake · `drivetrain` ECU, gearbox, car · `mech` structure noise ·
//! `mix` listener or microphone · `space` head, hall and body around the listener · `wasm` C ABI for the worklet.
pub mod drivetrain;
pub mod dsp;
pub mod gas;
pub mod mech;
pub mod mix;
pub mod space;
pub mod wasm;

use core::f32::consts::PI;
use drivetrain::{Drivetrain, EngineState, Events};
use gas::{Gas, GasOutput, STILL_STRUCTURE};
use mech::{Mech, MechInput};
use mix::Mix;
use space::{bands::BLOCK, Feed};
use svj_core::{AudioStateSnapshot, ControlState};

/// Source balance at one metre.
const TAIL_LEVEL: f32 = 1.0;
/// Mouth area times sound speed against the tips' gives 0.88; filter and airbox take 7 dB of it.
const INTAKE_LEVEL: f32 = 0.40;
const BAY_LEVEL: f32 = 0.0045;

const SILENT: GasOutput = GasOutput { tail: [0.0; 2], intake: [0.0; 2], torque: 0.0, structure: STILL_STRUCTURE, mount: 0.0, bang: 0.0 };

pub struct Engine {
    sample_rate: f32,
    state: AudioStateSnapshot,
    drive: Drivetrain,
    gas: Gas,
    mech: Mech,
    mix: Mix,
    feed: Feed,
    last: GasOutput,
    /// Samples since the crank stopped; the pipes ring out before the gas model sleeps.
    still: u32,
}

impl Engine {
    /// Heard by a person at `ControlState::listener_pos`.
    pub fn new(sample_rate: f32) -> Self {
        Self::heard_draw(sample_rate, 0)
    }
    /// The same for another draw of its noise: two versions of the model are compared over several draws,
    /// or one lucky pop decides.
    pub fn heard_draw(sample_rate: f32, draw: u32) -> Self {
        Self::with(sample_rate, Mix::listener(sample_rate), draw)
    }
    /// Taped by a plain microphone there, for comparison with recordings.
    pub fn recorded(sample_rate: f32) -> Self {
        Self::recorded_draw(sample_rate, 0)
    }
    /// The same car with another draw of its noise and of the small differences between cylinders, for
    /// measurements that must not hang on one draw.
    pub fn recorded_draw(sample_rate: f32, draw: u32) -> Self {
        Self::with(sample_rate, Mix::microphone(sample_rate), draw)
    }

    fn with(sample_rate: f32, mix: Mix, draw: u32) -> Self {
        let mut engine = Self {
            sample_rate,
            state: AudioStateSnapshot::default(),
            drive: Drivetrain::new(sample_rate, draw),
            gas: Gas::new(sample_rate, draw),
            mech: Mech::new(sample_rate, draw),
            mix,
            feed: Feed::SILENT,
            last: SILENT,
            still: u32::MAX,
        };
        engine.publish(1.0, 0);
        engine
    }

    /// Render one block. Does not allocate.
    pub fn process(&mut self, control: &ControlState, left: &mut [f32], right: &mut [f32]) {
        for (left, right) in left.chunks_mut(BLOCK).zip(right.chunks_mut(BLOCK)) {
            self.synthesize(control, left.len());
            self.mix.render(&self.feed, control, left, right);
        }
        self.publish(self.drive.shift_progress(control), left.len());
    }

    /// The next `n` samples of every source, dry, into `feed`.
    fn synthesize(&mut self, control: &ControlState, n: usize) {
        for i in 0..n {
            let mut events = Events::default();
            let input = self.drive.step(control, self.last.torque, &mut events);
            if events.refuelled {
                let bang = self.gas.crack(self.drive.refuel_strength(control));
                self.drive.note_bang(bang);
            }
            if events.relight {
                let strength = self.drive.relight_strength(control);
                self.gas.detonate(strength);
                self.drive.note_bang(strength);
            }
            let asleep = self.drive.state == EngineState::Off && self.drive.omega == 0.0;
            self.still = if asleep { self.still.saturating_add(1) } else { 0 };
            if self.still < self.sample_rate as u32 {
                self.last = self.gas.step(&input);
                self.drive.note_bang(self.last.bang);
            } else {
                self.last = SILENT;
            }
            let mech = self.mech.step(
                &MechInput {
                    cycle: self.drive.cycle,
                    omega: self.drive.omega,
                    input_rpm: self.drive.input_shaft_rpm(),
                    load: self.drive.load(),
                    cranking: self.drive.state == EngineState::Cranking,
                    structure: self.last.structure,
                    mount: self.last.mount,
                },
                &events,
            );
            for side in 0..2 {
                self.feed.tail[side][i] = self.last.tail[side] * TAIL_LEVEL;
                self.feed.intake[side][i] = self.last.intake[side] * INTAKE_LEVEL;
            }
            self.feed.bay[i] = mech.bay * BAY_LEVEL;
            self.feed.tunnel[i] = mech.tunnel * BAY_LEVEL;
        }
    }

    fn publish(&mut self, shift_progress: f32, samples: usize) {
        let d = &self.drive;
        let s = &mut self.state;
        let torque = d.brake_torque();
        s.engine_state = [d.state as u32];
        s.crank_theta = [d.cycle * 4.0 * PI];
        s.rpm = [d.rpm()];
        s.throttle_effective = [d.throttle];
        s.gear = [d.gear];
        s.shift_cut = [d.shift_cut() as u32 as f32];
        s.shift_progress = [shift_progress];
        s.torque = [torque];
        s.power_kw = [torque * d.omega * 1e-3];
        s.exhaust_temp = [self.gas.wall_temperature()];
        s.exhaust_valve = [d.bypass];
        s.overrun_flash = [d.overrun_flash()];
        s.cylinder_pressure = self.gas.pressures();
        s.wheel_angle = d.wheel_angle.map(|a| a as f32);
        s.shift_rods = d.shift_rods();
        s.input_theta = [d.input_angle as f32];
        s.clutch = [d.clutch()];
        // Below a hair's breadth the car stands still, or the path tracer never rests.
        s.shaft_twist = [if d.shown_twist.abs() < 1e-5 { 0.0 } else { d.shown_twist }];
        s.road_speed_kmh = [d.speed_kmh()];
        s.suspension_travel = d.suspension_travel();
        s.engine_roll = [d.engine_roll()];
        s.time[0] += samples as f32 / self.sample_rate;
    }

    pub fn snapshot(&self) -> &AudioStateSnapshot {
        &self.state
    }
    /// The dry sources of the last block.
    pub fn feed(&self) -> &Feed {
        &self.feed
    }
    pub fn plenum_bar(&self) -> f32 {
        self.gas.plenum_bar()
    }
}
