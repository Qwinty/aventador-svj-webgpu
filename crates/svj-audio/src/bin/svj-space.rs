//! Measures the listener for tools/check_space.py: impulses, tones and real engine tapes through
//! `Space`, written as raw interleaved stereo f32 plus one `probe.json`.
//!
//!   cargo run --release -p svj-audio --bin svj-space -- <out-dir>
use std::f32::consts::{PI, TAU};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use svj_audio::space::{bands::BLOCK, car, hall, head, Feed, Parts, Space};
use svj_audio::Engine;
use svj_core::glam::Vec3;
use svj_core::ControlState;

const RATE: f32 = 48_000.0;
const DT: f32 = BLOCK as f32 / RATE;
const NONE: Parts = Parts { direct: false, scatter: false, floor: false, walls: false, late: false, shadow: true, sweep: true, level: false };
const HEARD: Parts = Parts { direct: true, scatter: true, floor: true, walls: true, late: true, shadow: true, sweep: true, level: false };
const REAR: Vec3 = Vec3::new(1.3, 1.25, -5.4);
const CAR: Vec3 = Vec3::new(0.0, 0.5, 0.0);

fn at(pos: Vec3, forward: Vec3) -> ControlState {
    ControlState {
        master_volume: [1.0],
        room_amount: [1.0],
        listener_pos: pos.to_array(),
        listener_forward: forward.normalize().to_array(),
        ..Default::default()
    }
}
fn facing(pos: Vec3) -> ControlState {
    at(pos, CAR - pos)
}

/// Interleaved output of `Space` for `seconds`; `feed` and `control` are filled per block.
fn listen(parts: Parts, seconds: f32, mut control: ControlState, mut each: impl FnMut(usize, &mut Feed, &mut ControlState)) -> Vec<f32> {
    let mut space = Space::new(RATE);
    space.parts = parts;
    let blocks = (seconds / DT).ceil() as usize;
    let mut out = Vec::with_capacity(blocks * BLOCK * 2);
    let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
    let mut feed = Feed::SILENT;
    for i in 0..blocks {
        each(i, &mut feed, &mut control);
        space.render(&feed, &control, &mut l, &mut r);
        out.extend(l.iter().zip(&r).flat_map(|(l, r)| [*l, *r]));
    }
    out
}

#[derive(Clone, Copy)]
enum Source {
    TipL,
    Tips,
    Intakes,
    Bay,
    Tunnel,
    All,
}

/// Response to one unit sample.
fn impulse(parts: Parts, source: Source, seconds: f32, control: ControlState) -> Vec<f32> {
    listen(parts, seconds, control, |i, f, _| {
        let x = (i == 0) as u32 as f32;
        match source {
            Source::TipL => f.tail[0][0] = x,
            Source::Tips => (f.tail[0][0], f.tail[1][0]) = (x, x),
            Source::Intakes => (f.intake[0][0], f.intake[1][0]) = (x, x),
            Source::Bay => f.bay[0] = x,
            Source::Tunnel => f.tunnel[0] = x,
            Source::All => {
                f.tail[0][0] = x;
                f.tail[1][0] = x;
                f.intake[0][0] = 0.4 * x;
                f.intake[1][0] = 0.4 * x;
                f.bay[0] = 0.2 * x;
            }
        }
    })
}

/// Steady tones on every source: whatever appears between or above them was made by the space.
fn tones(f: &mut Feed, block: usize, hz: &[f32]) {
    for i in 0..BLOCK {
        let t = (block * BLOCK + i) as f64 / RATE as f64;
        let tone = |shift: f64| hz.iter().map(|&h| ((t * h as f64 + shift).fract() * std::f64::consts::TAU).sin() as f32).sum::<f32>() / hz.len() as f32;
        (f.tail[0][i], f.tail[1][i]) = (tone(0.0), tone(0.31));
        f.bay[i] = 0.3 * tone(0.57);
        for side in &mut f.intake {
            side[i] = 0.4 * tone(0.83);
        }
        f.tunnel[i] = 0.2 * tone(0.11);
    }
}

fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn ring(angle: f32, radius: f32, height: f32) -> Vec3 {
    Vec3::new(radius * angle.sin(), height, radius * angle.cos())
}

/// Display frames: 60 Hz with a hitch now and then. Returns the time of the last frame shown.
fn frame_time(t: f32) -> f32 {
    let frame = (t * 60.0).floor();
    let late = if (frame as u32) % 7 == 3 { 1.0 } else { 0.0 };
    (frame - late) / 60.0
}

/// A real engine on tape: its dry sources, block by block.
struct Tape {
    blocks: Vec<Feed>,
    /// The same moments through the plain microphone.
    microphone: Vec<f32>,
    lift_s: f32,
}

fn tape(script: impl Fn(&Engine, f32, &mut ControlState) -> bool, warm: f32) -> Tape {
    tape_of(Engine::recorded(RATE), script, warm)
}

fn tape_of(mut engine: Engine, script: impl Fn(&Engine, f32, &mut ControlState) -> bool, warm: f32) -> Tape {
    let mut c = ControlState { drive_mode: [2], start_stop_count: [1], ..facing(REAR) };
    let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
    let (mut blocks, mut microphone) = (vec![], vec![]);
    let mut lift_s = 0.0;
    for i in 0.. {
        let t = i as f32 * DT - warm;
        let before = c.throttle[0];
        if !script(&engine, t, &mut c) {
            break;
        }
        engine.process(&c, &mut l, &mut r);
        if t >= 0.0 {
            if before > 0.5 && c.throttle[0] == 0.0 {
                lift_s = t;
            }
            blocks.push(engine.feed().clone());
            microphone.extend(l.iter().zip(&r).flat_map(|(l, r)| [*l, *r]));
        }
    }
    Tape { blocks, microphone, lift_s }
}

/// A resting foot in neutral: 0.0 idles, 0.04 turns about 4,150 rpm.
fn steady(throttle: f32, seconds: f32) -> Tape {
    tape(
        move |_, t, c| {
            c.throttle[0] = if t < -5.0 { 0.0 } else { throttle };
            t < seconds
        },
        9.0,
    )
}

/// Three seconds of the same idle with another draw of the noise.
fn idle_draw(draw: u32) -> Tape {
    tape_of(Engine::recorded_draw(RATE, draw), |_, t, _| t < 3.0, 9.0)
}

/// One stab to 8,000 rpm and three seconds of overrun and idle.
fn blip() -> Tape {
    tape(
        |e, t, c| {
            let up = e.snapshot().rpm[0];
            if (0.2..0.25).contains(&t) {
                c.throttle[0] = 1.0;
            }
            if c.throttle[0] == 1.0 && up > 8000.0 {
                c.throttle[0] = 0.0;
            }
            t < 4.5
        },
        8.0,
    )
}

/// Third gear on the dyno from 2,300 rpm to the limiter.
fn pull() -> Tape {
    let phase = std::cell::Cell::new(0u32);
    let begun = std::cell::Cell::new(f32::MAX);
    let mut t = tape(
        |e, t, c| {
            let s = e.snapshot();
            let (rpm, gear) = (s.rpm[0], s.gear[0]);
            c.dyno_enabled[0] = 1;
            c.dyno_load[0] = 0.10;
            let ready = s.shift_progress[0] == 1.0;
            match phase.get() {
                0 if t > -4.0 => {
                    c.shift_up_count[0] += 1;
                    phase.set(1);
                }
                1 if ready && gear >= 1 => {
                    c.throttle[0] = 0.55;
                    if rpm > if gear == 1 { 5200.0 } else { 3300.0 } {
                        if gear == 3 {
                            (c.throttle[0], c.brake[0]) = (0.0, 0.15);
                            phase.set(2);
                        } else {
                            c.shift_up_count[0] += 1;
                            phase.set(10 + gear as u32);
                        }
                    }
                }
                p @ 11..=12 if gear as u32 > p - 10 => phase.set(1),
                2 if rpm < 2350.0 => {
                    (c.throttle[0], c.brake[0]) = (1.0, 0.0);
                    begun.set(t);
                    phase.set(3);
                }
                3 if rpm > 8520.0 => {
                    c.throttle[0] = 0.0;
                    phase.set(4);
                    begun.set(t);
                }
                4 => return t < begun.get() + 1.5,
                _ => {}
            }
            t < 60.0
        },
        10.0,
    );
    // Keep the pull itself: ten seconds before the lift.
    let from = ((t.lift_s - 10.0).max(0.0) / DT) as usize;
    t.blocks.drain(..from);
    t.microphone.drain(..from * 2 * BLOCK);
    t.lift_s -= from as f32 * DT;
    t
}

/// Second to third at full throttle: `BEFORE` seconds before the paddle, one after.
fn shift(at_rpm: f32) -> Tape {
    const BEFORE: f32 = 0.6;
    let (asked, done) = (std::cell::Cell::new(0u32), std::cell::Cell::new(f32::MAX));
    let mut t = tape(
        |e, t, c| {
            let s = e.snapshot();
            let (rpm, gear) = (s.rpm[0], s.gear[0].max(0) as u32);
            if t > -4.0 && asked.get() == 0 {
                c.shift_up_count[0] += 1;
                asked.set(1);
            }
            if gear == asked.get() && gear > 0 && s.shift_progress[0] == 1.0 && asked.get() < 3 {
                c.throttle[0] = 1.0;
                if rpm > if gear == 1 { 6500.0 } else { at_rpm } {
                    c.shift_up_count[0] += 1;
                    asked.set(gear + 1);
                    if gear == 2 {
                        done.set(t);
                    }
                }
            }
            t < done.get().min(40.0) + 1.0
        },
        10.0,
    );
    assert!(done.get() < 40.0, "never reached third gear");
    let from = t.blocks.len() - ((1.0 + BEFORE) / DT) as usize;
    t.blocks.drain(..from);
    t.microphone.drain(..from * 2 * BLOCK);
    t.lift_s = BEFORE;
    t
}

fn play(tape: &Tape, parts: Parts, control: ControlState, mut each: impl FnMut(f32, &mut ControlState)) -> Vec<f32> {
    listen(parts, tape.blocks.len() as f32 * DT - 0.5 * DT, control, |i, f, c| {
        f.clone_from(&tape.blocks[i.min(tape.blocks.len() - 1)]);
        each(i as f32 * DT, c);
    })
}

/// All sources added up with no space at all, as if at one metre.
fn dry(tape: &Tape) -> Vec<f32> {
    let mut out = vec![];
    for f in &tape.blocks {
        for i in 0..BLOCK {
            let v = f.tail[0][i] + f.tail[1][i] + f.intake[0][i] + f.intake[1][i] + f.bay[i];
            out.extend([v, v]);
        }
    }
    out
}

struct Out {
    dir: PathBuf,
    notes: Mutex<Vec<String>>,
}

impl Out {
    fn save(&self, name: &str, samples: &[f32]) {
        let bytes: Vec<u8> = samples.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(self.dir.join(format!("{name}.f32")), bytes).expect("write probe");
    }
    fn note(&self, text: String) {
        self.notes.lock().unwrap().push(text);
    }
}

fn head_probes(out: &Out) {
    // The head turns on its own axis four metres behind the left pipe, so only the head changes.
    let tip = car::EMITTERS[0].at;
    let direct = Parts { direct: true, ..NONE };
    let spot = tip - Vec3::Z * 4.0;
    let turned = |pos: Vec3, yaw: f32, pitch: f32| at(pos, Vec3::new(-yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()));
    let mut around = vec![];
    for i in 0..72 {
        // Azimuth grows clockwise: 90 means the source is to the right.
        let azimuth = i as f32 * PI / 36.0;
        around.extend(impulse(direct, Source::TipL, 0.03, turned(spot, -azimuth, 0.0)));
    }
    out.save("head_azimuth", &around);
    let mut over = vec![];
    for i in 0..36 {
        // Median plane: 0 ahead, 90 above, 180 behind, 270 below.
        let e = i as f32 * PI / 18.0;
        let (yaw, pitch) = if e.cos() >= -1e-6 { (0.0, -e.sin().asin()) } else { (PI, e.sin().asin()) };
        over.extend(impulse(direct, Source::TipL, 0.03, turned(spot, yaw, pitch.clamp(-1.55, 1.55))));
    }
    out.save("head_median", &over);
    let mut near = vec![];
    for d in [0.25f32, 0.35, 0.5, 1.0, 2.0, 4.0] {
        near.extend(impulse(direct, Source::TipL, 0.03, turned(tip - Vec3::Z * d, -PI / 2.0, 0.0)));
    }
    out.save("head_near", &near);
    let speakers = ControlState { audio_output: [1], ..turned(spot, -PI / 2.0, 0.0) };
    out.save("speakers_right", &impulse(direct, Source::TipL, 0.03, speakers));
    out.note(format!("\"head_radius\":{},\"sound\":{}", head::RADIUS, head::SOUND));
}

fn room_probes(out: &Out) {
    let spots = [("rear", REAR), ("side", Vec3::new(7.0, 1.5, 0.0)), ("front", Vec3::new(0.4, 1.5, 6.5)), ("quarter", Vec3::new(5.6, 1.45, 6.1))];
    let walls = Parts { walls: true, ..NONE };
    for (name, pos) in spots {
        out.save(&format!("walls_{name}"), &impulse(walls, Source::TipL, 0.25, facing(pos)));
        out.save(&format!("full_{name}"), &impulse(HEARD, Source::All, 3.5, facing(pos)));
        let outdoors = ControlState { room_amount: [0.0], ..facing(pos) };
        out.save(&format!("outdoors_{name}"), &impulse(HEARD, Source::All, 0.5, outdoors));
        // The pipes alone, for what the ground and the hall add to long waves.
        for (part, parts, room, seconds) in [("free", Parts { direct: true, ..NONE }, 0.0, 0.5), ("ground", HEARD, 0.0, 0.5), ("hall", HEARD, 1.0, 4.0)] {
            let c = ControlState { room_amount: [room], ..facing(pos) };
            out.save(&format!("tips_{part}_{name}"), &impulse(parts, Source::Tips, seconds, c));
        }
        out.note(format!("\"spot_{name}\":[{},{},{}]", pos.x, pos.y, pos.z));
    }
    // One pipe alone, so that nothing but the floor can interfere with it.
    let quarter_back = Vec3::new(3.2, 1.6, -5.6);
    for (name, pos) in [("rear", REAR), ("quarter", quarter_back), ("low", Vec3::new(-1.2, 0.8, -5.0))] {
        for (part, floor) in [("free", false), ("floor", true)] {
            out.save(&format!("pipe_{part}_{name}"), &impulse(Parts { direct: true, floor, ..NONE }, Source::TipL, 0.17, facing(pos)));
        }
    }
    out.save("floor_rear", &impulse(Parts { direct: true, floor: true, ..NONE }, Source::TipL, 0.05, facing(REAR)));
    out.save("late", &impulse(Parts { late: true, ..NONE }, Source::All, 6.0, facing(REAR)));
    let speakers = ControlState { audio_output: [1], ..facing(REAR) };
    out.save("late_speakers", &impulse(Parts { late: true, ..NONE }, Source::All, 1.5, speakers));
    let tip = car::EMITTERS[0].at;
    out.note(format!("\"tip\":[{},{},{}]", tip.x, tip.y, tip.z));
}

fn body_probes(out: &Out) {
    // Bay from behind and scoops from the front, shut and open.
    let direct = Parts { direct: true, scatter: true, ..NONE };
    let behind = facing(Vec3::new(0.0, 1.6, -5.0));
    let mut lid = vec![];
    for deck in [0.0, 0.25, 0.5, 0.75, 1.0] {
        lid.extend(impulse(direct, Source::Bay, 0.06, ControlState { engine_deck: [deck], ..behind }));
    }
    out.save("deck", &lid);
    let ahead = facing(Vec3::new(1.3, 1.4, 5.5));
    let mut doors = vec![];
    for door in [0.0, 0.5, 1.0] {
        doors.extend(impulse(direct, Source::Intakes, 0.06, ControlState { door: [door; 2], ..ahead }));
    }
    out.save("doors", &doors);
    let seat = |door: f32| ControlState { in_cabin: [1.0], door: [door; 2], ..at(Vec3::new(0.37, 0.94, -0.12), Vec3::Z) };
    for (name, source) in [("tips", Source::TipL), ("intakes", Source::Intakes), ("bay", Source::Bay)] {
        out.save(&format!("cabin_shut_{name}"), &impulse(HEARD, source, 0.6, seat(0.0)));
        out.save(&format!("cabin_open_{name}"), &impulse(HEARD, source, 0.6, seat(1.0)));
    }
}

const CLEAN: [f32; 4] = [90.0, 180.0, 360.0, 720.0];

fn motion_probes(out: &Out) {
    // Noise from one kind of source on the clips' orbit, outdoors: any pattern in it was made by the path.
    std::thread::scope(|s| {
        for (name, seeds) in [("bay", [0u32, 0, 0, 0, 5]), ("pipes", [1, 2, 0, 0, 0]), ("scoops", [0, 0, 3, 4, 0])] {
            s.spawn(move || {
                let mut seeds = seeds;
                let noise = listen(HEARD, 20.0, ControlState { room_amount: [0.0], ..clip_orbit(0.0) }, |i, f, c| {
                    *c = ControlState { room_amount: [0.0], ..clip_orbit(frame_time(i as f32 * DT).max(0.0)) };
                    let [l, r] = &mut f.tail;
                    let [il, ir] = &mut f.intake;
                    for (x, seed) in [l, r, il, ir, &mut f.bay].into_iter().zip(&mut seeds).filter(|(_, seed)| **seed != 0) {
                        for v in x.iter_mut() {
                            *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                            *v = *seed as i32 as f32 / 2_147_483_648.0;
                        }
                    }
                });
                out.save(&format!("fringe_{name}"), &noise);
            });
        }
    });
    type Move = Box<dyn Fn(f32, &mut ControlState) + Send + Sync>;
    let look = |c: &mut ControlState, pos: Vec3| {
        c.listener_pos = pos.to_array();
        c.listener_forward = (CAR - pos).normalize().to_array();
    };
    let moves: Vec<(&str, f32, Move)> = vec![
        ("still", 2.0, Box::new(|_, _| {})),
        ("fast_orbit", 4.0, Box::new(move |t, c| look(c, ring(frame_time(t) * TAU / 1.5, 6.0, 1.4)))),
        ("cut", 3.0, Box::new(move |t, c| look(c, if t < 1.0 { ring(0.3, 6.0, 1.4) } else if t < 2.0 { REAR } else { Vec3::new(1.4, 1.0, 2.6) }))),
        ("fly", 3.0, Box::new(move |t, c| {
            // The orbit camera's own glide to a preset.
            let k = 1.0 - (-9.0 * (frame_time(t) - 0.8).max(0.0)).exp();
            look(c, ring(0.7 + 2.6 * k, 8.4 - 3.0 * k, 1.5));
        })),
        ("seat", 4.0, Box::new(|t, c| {
            // In over 0.7 s, sit, out again.
            let k = eased((t - 0.8) / 0.7) * (1.0 - eased((t - 2.6) / 0.7));
            c.in_cabin[0] = k;
            c.door[0] = 1.0 - eased((t - 1.6) / 0.6) + eased((t - 2.2) / 0.3);
            c.listener_pos = Vec3::new(2.6, 1.5, -0.4).lerp(Vec3::new(0.37, 0.94, -0.12), k).to_array();
            c.listener_forward = Vec3::new(-1.0, -0.2, 0.2).lerp(Vec3::Z, k).to_array();
        })),
        ("openings", 3.0, Box::new(|t, c| {
            c.engine_deck[0] = eased((t - 0.5) / 0.8) - eased((t - 1.8) / 0.4);
            c.door = [eased((t - 0.7) / 0.6), eased((t - 1.0) / 0.5)];
        })),
        ("switches", 3.0, Box::new(|t, c| {
            c.room_amount[0] = if (1.0..2.0).contains(&t) { 0.0 } else { 1.0 };
            c.audio_output[0] = if (1.5..2.5).contains(&t) { 1 } else { 0 };
        })),
    ];
    std::thread::scope(|s| {
        for (name, seconds, step) in &moves {
            s.spawn(move || {
                let start = if matches!(*name, "openings" | "switches" | "still") { facing(Vec3::new(1.5, 1.6, -5.0)) } else { facing(ring(0.3, 6.0, 1.4)) };
                let run = |parts: Parts| {
                    listen(parts, *seconds, start, |i, f, c| {
                        tones(f, i, &CLEAN);
                        step(i as f32 * DT, c);
                    })
                };
                out.save(&format!("move_{name}"), &run(HEARD));
                out.save(&format!("move_{name}_levelled"), &run(Parts { level: true, ..HEARD }));
            });
        }
        // One tone, direct sound only, for the pitch.
        for (name, turn_s) in [("slow", 16.0), ("fast", 1.5)] {
            s.spawn(move || {
                let y = listen(Parts { direct: true, ..NONE }, 6.0, facing(ring(0.0, 6.0, 1.4)), |i, f, c| {
                    for k in 0..BLOCK {
                        let t = (i * BLOCK + k) as f64 / RATE as f64;
                        f.tail[0][k] = ((t * 1000.0).fract() * std::f64::consts::TAU).sin() as f32;
                    }
                    let pos = ring(1.0 + frame_time(i as f32 * DT) * TAU / turn_s, 6.0, 1.4);
                    c.listener_pos = pos.to_array();
                    c.listener_forward = (CAR - pos).normalize().to_array();
                });
                out.save(&format!("pitch_{name}"), &y);
            });
        }
    });
}

fn engine_probes(out: &Out) {
    let tapes = std::thread::scope(|s| {
        [s.spawn(|| steady(0.0, 3.0)), s.spawn(|| steady(0.04, 2.0)), s.spawn(blip), s.spawn(pull)].map(|h| h.join().unwrap())
    });
    let [idle, hold, blip, pull] = &tapes;
    std::thread::scope(|s| {
        for (name, tape) in [("idle", idle), ("hold", hold), ("blip", blip), ("pull", pull)] {
            out.note(format!("\"lift_{name}\":{:.4}", tape.lift_s));
            out.save(&format!("dry_{name}"), &dry(tape));
            for (room, amount) in [("off", 0.0), ("on", 1.0)] {
                s.spawn(move || {
                    let c = ControlState { room_amount: [amount], ..facing(REAR) };
                    out.save(&format!("ears_{room}_{name}"), &play(tape, HEARD, c, |_, _| {}));
                    out.save(&format!("live_{room}_{name}"), &play(tape, Parts { level: true, ..HEARD }, c, |_, _| {}));
                });
            }
        }
        // Three seconds of idle are half a decibel louder or quieter from one draw to the next.
        for draw in 1..=6 {
            s.spawn(move || {
                let c = ControlState { room_amount: [1.0], ..facing(REAR) };
                out.save(&format!("live_on_idle_{draw}"), &play(&idle_draw(draw), Parts { level: true, ..HEARD }, c, |_, _| {}));
            });
        }
        // Shifts at different revs: one alone may sweep into a resonance of the hall, or out of one.
        for rpm in [6900, 7200, 7500, 7800, 8100, 8400] {
            s.spawn(move || {
                let tape = shift(rpm as f32);
                out.save(&format!("shift_microphone_{rpm}"), &tape.microphone);
                for (room, amount) in [("off", 0.0), ("on", 1.0)] {
                    let c = ControlState { room_amount: [amount], ..facing(ring(PI + 0.4, 5.5, 1.5)) };
                    out.save(&format!("shift_{room}_{rpm}"), &play(&tape, Parts { level: true, ..HEARD }, c, |_, _| {}));
                }
            });
        }
        // The same held note from 48 places on a ring.
        s.spawn(move || {
            let clip = Tape { blocks: hold.blocks[..(1.0 / DT) as usize].to_vec(), microphone: vec![], lift_s: 0.0 };
            let rings: Vec<Vec<f32>> = std::thread::scope(|s| {
                let clip = &clip;
                let work: Vec<_> = (0..4)
                    .map(|w| s.spawn(move || (w * 12..w * 12 + 12).map(|i| play(clip, HEARD, facing(ring(i as f32 * TAU / 48.0, 6.0, 1.4)), |_, _| {})).collect::<Vec<_>>()))
                    .collect();
                work.into_iter().flat_map(|h| h.join().unwrap()).collect()
            });
            out.save("ring", &rings.concat());
        });
        // And every frequency at once from the same places: a held note alone paints standing waves.
        s.spawn(move || {
            let all: Vec<f32> = (0..48).flat_map(|i| impulse(HEARD, Source::All, 1.2, facing(ring(i as f32 * TAU / 48.0, 6.0, 1.4)))).collect();
            out.save("ring_impulse", &all);
        });
        s.spawn(move || {
            let mut near = vec![];
            for d in [1.0f32, 2.0, 4.0, 8.0, 12.0] {
                near.extend(play(hold, HEARD, facing(Vec3::new(0.0, 1.4, svj_core::hardpoints::TAILPIPE_L.z - d)), |_, _| {}));
            }
            out.save("distance", &near);
        });
        s.spawn(move || {
            let seat = at(Vec3::new(0.37, 0.94, -0.12), Vec3::Z);
            for (name, tape) in [("hold", hold), ("pull", pull)] {
                out.save(&format!("ears_cabin_{name}"), &play(tape, HEARD, ControlState { in_cabin: [1.0], ..seat }, |_, _| {}));
            }
        });
    });
}

/// Share of real time the listener takes on this core: the best of several runs of one second.
/// The orbit of the listening clips: 5.5 m, once in twenty seconds.
fn clip_orbit(t: f32) -> ControlState {
    facing(ring(0.35 + t / 20.0 * TAU, 5.5, 1.6))
}

/// One engine tape through the path with one part missing at a time, to find who does what.
/// `sources_*`: six channels, as in `Feed`. Everything else is what two ears hear.
fn lab(out: &Out) {
    let (cruise, idle, blip, pull) = std::thread::scope(|s| {
        let (a, b, c, d) = (s.spawn(|| steady(0.04, 20.0)), s.spawn(|| steady(0.0, 6.0)), s.spawn(blip), s.spawn(pull));
        (a.join().unwrap(), b.join().unwrap(), c.join().unwrap(), d.join().unwrap())
    });
    for (name, tape) in [("cruise", &cruise), ("idle", &idle), ("blip", &blip), ("pull", &pull)] {
        let all: Vec<f32> = tape.blocks.iter().flat_map(|f| (0..BLOCK).flat_map(move |i| [f.tail[0][i], f.tail[1][i], f.intake[0][i], f.intake[1][i], f.bay[i], f.tunnel[i]])).collect();
        out.save(&format!("sources_{name}"), &all);
    }
    let steps: Vec<Box<dyn Fn() + Send + Sync + '_>> = {
        let mut v: Vec<Box<dyn Fn() + Send + Sync + '_>> = vec![];
        let orbit = [
            ("orbit", HEARD),
            ("orbit_no_floor", Parts { floor: false, ..HEARD }),
            ("orbit_no_hall", Parts { walls: false, late: false, ..HEARD }),
            ("orbit_no_walls", Parts { walls: false, ..HEARD }),
            ("orbit_no_late", Parts { late: false, ..HEARD }),
            ("orbit_no_shadow", Parts { shadow: false, ..HEARD }),
            ("orbit_no_sweep", Parts { sweep: false, ..HEARD }),
            ("orbit_no_scatter", Parts { scatter: false, ..HEARD }),
            ("orbit_direct", Parts { direct: true, ..NONE }),
        ];
        for (name, parts) in orbit {
            let cruise = &cruise;
            v.push(Box::new(move || out.save(name, &play(cruise, parts, clip_orbit(0.0), |t, c| *c = clip_orbit((t * 60.0).floor() / 60.0)))));
        }
        // The same orbit with one source sounding.
        for (name, keep) in [("tails", 0..2), ("tail_l", 0..1), ("intakes", 2..4), ("bay", 4..5)] {
            let cruise = &cruise;
            v.push(Box::new(move || {
                let mut solo = cruise.blocks.clone();
                for f in &mut solo {
                    for i in (0..5).filter(|i| !keep.contains(i)) {
                        *match i { 0 | 1 => &mut f.tail[i], 2 | 3 => &mut f.intake[i - 2], _ => &mut f.bay } = [0.0; BLOCK];
                    }
                }
                let solo = Tape { blocks: solo, microphone: vec![], lift_s: 0.0 };
                out.save(&format!("solo_{name}"), &play(&solo, HEARD, clip_orbit(0.0), |t, c| *c = clip_orbit((t * 60.0).floor() / 60.0)));
            }));
        }
        for t in [2.0f32, 5.0, 8.7, 12.0, 16.0] {
            let cruise = &cruise;
            v.push(Box::new(move || out.save(&format!("still_{t:.0}"), &play(cruise, HEARD, clip_orbit(t), |_, _| {}))));
        }
        for (deck, room) in [(0.0f32, 0.0f32), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)] {
            let idle = &idle;
            let pos = Vec3::new(0.7, 1.70, -3.9);
            let c = ControlState { engine_deck: [deck], room_amount: [room], ..at(pos, Vec3::new(0.0, 0.8, -1.2) - pos) };
            v.push(Box::new(move || out.save(&format!("deck{deck:.0}_room{room:.0}"), &play(idle, HEARD, c, |_, _| {}))));
        }
        let seat = ControlState { in_cabin: [1.0], ..at(Vec3::new(0.37, 0.94, -0.12), Vec3::Z) };
        for (name, tape) in [("cruise", &cruise), ("idle", &idle), ("blip", &blip), ("pull", &pull)] {
            v.push(Box::new(move || out.save(&format!("seat_{name}"), &play(tape, HEARD, seat, |_, _| {}))));
        }
        for (name, source) in [("tips", Source::Tips), ("intakes", Source::Intakes), ("bay", Source::Bay), ("tunnel", Source::Tunnel)] {
            v.push(Box::new(move || out.save(&format!("seat_ir_{name}"), &impulse(HEARD, source, 0.7, seat))));
        }
        v
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..5 {
            s.spawn(|| while let Some(step) = steps.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) { step() });
        }
    });
}

fn load(moving: bool, seated: f32) -> f32 {
    (0..6)
        .map(|_| {
            // Starts with the first block, after the set-up.
            let mut begun = std::time::Instant::now();
            listen(Parts { level: true, ..HEARD }, 1.0, facing(REAR), |i, f, c| {
                if i == 0 {
                    begun = std::time::Instant::now();
                }
                f.tail[0] = [((i * 37) % 11) as f32 * 0.01; BLOCK];
                if moving {
                    c.listener_pos = ring(i as f32 * DT * 3.0, 6.0, 1.4).to_array();
                }
                c.in_cabin[0] = seated;
            });
            begun.elapsed().as_secs_f32()
        })
        .fold(f32::MAX, f32::min)
}

fn main() {
    let dir = std::env::args().nth(1).expect("usage: svj-space <out-dir>");
    std::fs::create_dir_all(&dir).expect("create output folder");
    if std::env::args().any(|a| a == "--lab") {
        lab(&Out { dir: Path::new(&dir).to_path_buf(), notes: Mutex::new(vec![]) });
        return;
    }
    let speed = format!("\"native_load\":{{\"still\":{:.4},\"moving\":{:.4},\"seated\":{:.4}}}", load(false, 0.0), load(true, 0.0), load(true, 0.5));
    println!("{speed}");
    if std::env::args().any(|a| a == "--speed") {
        return;
    }
    let out = Out { dir: Path::new(&dir).to_path_buf(), notes: Mutex::new(vec![format!("\"rate\":{RATE}"), hall::describe(), speed]) };
    std::thread::scope(|s| {
        s.spawn(|| head_probes(&out));
        s.spawn(|| room_probes(&out));
        s.spawn(|| body_probes(&out));
    });
    motion_probes(&out);
    engine_probes(&out);
    let notes = out.notes.lock().unwrap().join(",\n ");
    std::fs::write(out.dir.join("probe.json"), format!("{{{notes}}}\n")).expect("write probe.json");
}
