//! Prints how the car moves while it stands in neutral. Every scenario starts its own engine, so they run
//! side by side. CSV: scenario, time s, rpm, pedal, body roll mrad, shoulder mm, engine on its mounts
//! mrad, exhaust temperature K, torque Nm.
//!
//!   cargo run --release -p svj-audio --example sway > sway.csv
use std::fmt::Write;
use svj_audio::Engine;
use svj_core::{dims, ControlState};

const RATE: f32 = 48_000.0;
const BLOCK: usize = 128;
/// Outer edge of the haunch, where the eye sees the movement.
const SHOULDER_X: f32 = 1.0;
/// Seconds between the start and the scenario.
const WARM_UP: f32 = 7.0;

/// Seconds, pedal, start/stop presses.
type Step = (f32, f32, u32);
const SCENARIOS: [(&str, bool, &[Step]); 6] = [
    ("cold_start", false, &[(0.2, 0.0, 0), (7.0, 0.0, 1)]),
    ("idle", true, &[(5.0, 0.0, 0)]),
    ("light_blip", true, &[(0.25, 0.45, 0), (3.5, 0.0, 0)]),
    ("hard_blip", true, &[(0.45, 1.0, 0), (4.0, 0.0, 0)]),
    ("limiter", true, &[(1.5, 1.0, 0), (5.0, 0.0, 0)]),
    ("stop", true, &[(8.0, 0.0, 1)]),
];

fn play(engine: &mut Engine, c: &ControlState, seconds: f32, mut each: impl FnMut(&Engine)) {
    for _ in 0..(seconds * RATE / BLOCK as f32) as usize {
        let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
        engine.process(c, &mut l, &mut r);
        each(engine);
    }
}

fn run(name: &str, warm: bool, steps: &[Step]) -> String {
    let mut c = ControlState { drive_mode: [1], listener_pos: [1.3, 1.25, -5.4], listener_forward: [-0.3, -0.1, 1.0], ..Default::default() };
    let mut engine = Engine::new(RATE);
    let mut out = String::new();
    if warm {
        c.start_stop_count[0] = 1;
        play(&mut engine, &c, WARM_UP, |_| {});
    }
    let mut t = 0.0;
    for &(seconds, pedal, presses) in steps {
        c.throttle[0] = pedal;
        c.start_stop_count[0] += presses;
        play(&mut engine, &c, seconds, |engine| {
            t += BLOCK as f32 / RATE;
            let s = engine.snapshot();
            let w = s.suspension_travel;
            let roll = (w[1] - w[0] + w[3] - w[2]) * 0.5 / (dims::FRONT_HUB_X + dims::REAR_HUB_X);
            writeln!(
                out,
                "{name},{t:.4},{:.0},{pedal},{:.4},{:.3},{:.4},{:.0},{:.0}",
                s.rpm[0],
                roll * 1e3,
                roll * SHOULDER_X * 1e3,
                s.engine_roll[0] * 1e3,
                s.exhaust_temp[0],
                s.torque[0]
            )
            .unwrap();
        });
    }
    out
}

fn main() {
    println!("phase,t,rpm,pedal,roll_mrad,shoulder_mm,engine_mrad,exhaust_k,torque");
    let runs = SCENARIOS.map(|(name, warm, steps)| std::thread::spawn(move || run(name, warm, steps)));
    for r in runs {
        print!("{}", r.join().unwrap());
    }
}
