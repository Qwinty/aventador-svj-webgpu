//! Records what the engine tells the renderer, 60 times a second, for captures that need a running engine
//! (`window.__svj.playFrame`). JSON lines: one snapshot per frame as its 32-bit words.
//!
//!   cargo run --release -p svj-audio --example trace -- MODE WARM_S SECONDS:PEDAL[:START|:up|:down|:brake] … > trace.jsonl
//!
//! `:up` and `:down` pull a paddle at the start of the step. `@600` between steps: 600 snapshots a second from there on, for
//! slow motion.
//!
//! MODE 0 to 2; WARM_S seconds of idling before the first frame, 0 starts from a cold, standing engine.
use svj_audio::Engine;
use svj_core::ControlState;

const RATE: f32 = 48_000.0;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |s: &str| s.parse::<f32>().expect("a number");
    let mut c = ControlState { drive_mode: [number(&args[0]) as u32], ..Default::default() };
    let mut engine = Engine::new(RATE);
    let mut play = |c: &ControlState, seconds: f32, a_second: f32, print: bool| {
        let samples = (RATE / a_second) as usize;
        for _ in 0..(seconds * a_second).round() as usize {
            let (mut l, mut r) = (vec![0.0; samples], vec![0.0; samples]);
            engine.process(c, &mut l, &mut r);
            if print {
                println!("{:?}", bytemuck::cast_slice::<_, u32>(std::slice::from_ref(engine.snapshot())));
            }
        }
    };
    let warm = number(&args[1]);
    if warm > 0.0 {
        c.start_stop_count[0] = 1;
        play(&c, warm, 60.0, false);
    }
    let mut a_second = 60.0;
    for step in &args[2..] {
        if let Some(n) = step.strip_prefix('@') {
            a_second = number(n);
            continue;
        }
        let v: Vec<&str> = step.split(':').collect();
        c.throttle[0] = number(v[1]);
        let then = v.get(2).copied().unwrap_or("");
        c.brake[0] = (then == "brake") as u32 as f32;
        c.shift_up_count[0] += (then == "up") as u32;
        c.shift_down_count[0] += (then == "down") as u32;
        c.start_stop_count[0] += (then == "START" || then == "start") as u32;
        play(&c, number(v[0]), a_second, true);
    }
}
