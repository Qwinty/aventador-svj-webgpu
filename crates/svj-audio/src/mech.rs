//! Noises that do not travel through a pipe: valvetrain, block, chains, gears, starter, dog clutches.
use crate::drivetrain::Events;
use crate::dsp::*;
use crate::gas::STILL_STRUCTURE;
use core::f32::consts::TAU;

/// Resonances of block, covers and gearbox casing: Hz, decay s, level. Closely spaced and heavily
/// damped by oil and gaskets, so no single one rings out.
const MODES: [(f32, f32, f32); 14] = [
    (310.0, 0.0026, 0.50),
    (455.0, 0.0023, 0.45),
    (590.0, 0.0019, 0.50),
    (770.0, 0.0016, 0.50),
    (1010.0, 0.0013, 0.52),
    (1290.0, 0.0010, 0.54),
    (1660.0, 0.00080, 0.56),
    (2120.0, 0.00063, 0.58),
    (2700.0, 0.00050, 0.60),
    (3420.0, 0.00040, 0.62),
    (4310.0, 0.00032, 0.68),
    (5390.0, 0.00026, 0.74),
    (6700.0, 0.00021, 0.80),
    (8300.0, 0.00017, 0.80),
];
/// Engine mounts: level per Nm, and the range they pass best.
const MOUNT: f32 = 0.035;
const MOUNT_HZ: f32 = 350.0;
const MOUNT_TOP_HZ: f32 = 500.0;
const RING_GEAR_TEETH: f32 = 132.0;
const CHAIN_TEETH: f32 = 23.0;
const GEAR_TEETH: f32 = 33.0;

pub struct Mech {
    dt: f32,
    modes: [(Mode, f32); 14],
    /// Valve seatings still bouncing around the engine bay.
    clatter: f32,
    /// Long waves the castings do not radiate.
    stiff: [OnePole; 2],
    clunk: [Mode; 4],
    /// Fixed per-valve loudness.
    tick_level: [f32; 24],
    last_slot: [i32; 2],
    structure: OnePole,
    structure_fast: OnePole,
    mount: [OnePole; 3],
    hiss: OnePole,
    phase: [f32; 3],
    wobble: OnePole,
    starter: f32,
    hit: f32,
    rng: Rng,
}

pub struct MechInput {
    pub cycle: f32,
    pub omega: f32,
    pub input_rpm: f32,
    /// 0..1
    pub load: f32,
    pub cranking: bool,
    pub structure: f32,
    /// Nm.
    pub mount: f32,
}

#[derive(Default)]
pub struct MechOutput {
    /// Airborne, from the engine bay.
    pub bay: f32,
    /// Gearbox, felt and heard in the tunnel.
    pub tunnel: f32,
}

impl Mech {
    pub fn new(rate: f32, draw: u32) -> Self {
        let mut rng = Rng::new(48 + draw);
        Self {
            dt: 1.0 / rate,
            modes: MODES.map(|(hz, decay, level)| (Mode::new(hz, decay, rate), level)),
            clatter: 0.0,
            stiff: Default::default(),
            clunk: [(145.0, 0.030), (410.0, 0.016), (1350.0, 0.007), (3100.0, 0.004)].map(|(f, d)| Mode::new(f, d, rate)),
            tick_level: core::array::from_fn(|_| 0.875 + 0.25 * rng.unit()),
            last_slot: [-1, 0],
            structure: OnePole(STILL_STRUCTURE),
            structure_fast: OnePole(STILL_STRUCTURE),
            mount: Default::default(),
            hiss: OnePole(0.0),
            phase: [0.0; 3],
            wobble: OnePole(0.0),
            starter: 0.0,
            hit: 0.0,
            rng,
        }
    }

    pub fn step(&mut self, i: &MechInput, events: &Events) -> MechOutput {
        let turns = i.omega / TAU;
        let speed = i.omega / 890.0;
        let mut strike = 0.0;
        // Valve seatings: exhaust at 380°, intake at 600° after each firing TDC.
        for (k, offset) in [0.0278, 0.0].into_iter().enumerate() {
            let slot = ((i.cycle - offset) * 12.0).floor() as i32;
            if slot != self.last_slot[k] {
                self.last_slot[k] = slot;
                let level = self.tick_level[slot.rem_euclid(12) as usize + 12 * k];
                // A cam sets the valve down faster the faster it turns: near silent while cranking.
                strike += level * (0.75 + 0.5 * self.rng.unit()) * 1.7 * speed.powf(0.75);
            }
        }
        // Rate of change of the summed cylinder pressure drives the castings.
        let fast = self.structure_fast.low(i.structure, 0.35);
        let thump = fast - self.structure.low(fast, 0.06);
        let noise = self.rng.white();
        let k_stiff = corner(420.0, 1.0 / self.dt);
        // Seatings overlap in the closed bay: a steady rustle, not one chop per firing.
        let dt_clatter = self.dt / 0.012;
        self.clatter += strike * 0.012 - self.clatter * dt_clatter;
        let excite = strike * 0.05 + self.clatter * noise + thump * 0.005 + noise * 0.05 * (speed + 0.6 * speed * speed);
        let mut bay = 0.0;
        // Injectors tick as hard at idle as at full load; higher up the rest of the engine covers them.
        let thin = 0.3 * (1.0 - smoothstep(0.12, 0.35, speed));
        for (n, (mode, level)) in self.modes.iter_mut().enumerate() {
            bay += mode.run(excite) * *level * (1.0 + thin * ((n as f32 - 4.0) / 5.0).clamp(0.0, 1.0));
        }
        // Stiff castings are poor radiators of long waves.
        for stage in &mut self.stiff {
            bay = stage.high(bay, k_stiff);
        }

        let wobble = self.wobble.low(noise, 0.002) * 12.0;
        let dt = self.dt;
        let phase = &mut self.phase;
        let mut tone = |k: usize, hz: f32| {
            phase[k] = (phase[k] + hz * dt).fract();
            phase[k] * TAU
        };
        let chain = tone(0, turns * CHAIN_TEETH * 0.5);
        bay += (chain.sin() + 0.5 * (2.0 * chain + 0.7).sin()) * 0.020 * speed.min(1.0) * (1.0 + wobble);
        let mesh = tone(1, i.input_rpm / 60.0 * GEAR_TEETH);
        let whine = (mesh.sin() + 0.35 * (2.0 * mesh).sin()) * (0.01 + 0.05 * i.load) * (i.input_rpm / 6000.0).min(1.2) * (1.0 + wobble);

        self.starter += 0.002 * (i.cranking as u32 as f32 - self.starter) + TINY;
        if self.starter > 1e-4 {
            let ring = tone(2, turns * RING_GEAR_TEETH);
            // Reduction-gear growl, brushes and the motor's own howl.
            let growl = ring.sin() + 0.8 * (2.0 * ring + 0.4).sin() + 0.35 * (3.0 * ring).sin() + 0.2 * (6.0 * ring).sin();
            let brush = self.hiss.high(noise, 0.25) * (0.6 + 0.4 * ring.sin());
            bay += self.starter * (growl * 0.09 * (1.0 + 1.5 * wobble) + brush * 0.10) * (turns / 3.0).min(1.3);
        }

        // Dog rings and starter solenoid: a struck casing, not a click.
        if events.gear_engaged {
            self.hit = 1.0;
        } else if events.starter_engaged {
            self.hit = 0.7;
        }
        let knock = self.hit * (0.35 + 0.65 * noise);
        self.hit = if self.hit > 1e-4 { self.hit * 0.985 } else { 0.0 };
        let mut clunk = 0.0;
        for (m, level) in self.clunk.iter_mut().zip([0.10, 0.10, 0.09, 0.07]) {
            clunk += m.run(knock) * level;
        }
        // The block leans on its mounts with every firing; the tub answers better the faster it is shaken.
        let k_mount = corner(MOUNT_HZ, 1.0 / self.dt);
        let shake = self.mount[0].high(i.mount, k_mount);
        let shake = self.mount[1].high(shake, k_mount);
        let shake = self.mount[2].low(shake, corner(MOUNT_TOP_HZ, 1.0 / self.dt)) * MOUNT;
        MechOutput { bay: bay + clunk * 0.5, tunnel: whine + clunk + shake }
    }
}
