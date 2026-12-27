//! Renders the standard clips and their JSON sidecars for tools/check_audio.py, taped by a plain
//! microphone, and with `--space` the headphone clips of a listener who moves around the car.
//!
//! `--scenes` renders the situations of the first version (neutral, on headphones) for comparison
//! with recordings of the same thing.
//!
//!   cargo run --release -p svj-audio --bin svj-render -- <out-dir> [--space | --scenes] [--draw=N] [clip ...]
//!
//! `--draw=N`: another draw of all noise in the headphone clips. Compare two versions over several.
use std::fmt::Write as _;
use std::path::Path;
use svj_audio::Engine;
use svj_core::glam::Vec3;
use svj_core::ControlState;

const RATE: u32 = 48_000;
const BLOCK: usize = 128;
const STRADA: u32 = 0;
const SPORT: u32 = 1;
const CORSA: u32 = 2;

/// Which draw of the noise the listener's clips get.
static DRAW: std::sync::OnceLock<u32> = std::sync::OnceLock::new();

/// Where the listener is and what is open, `t` seconds into the recording.
type Scene = Box<dyn Fn(f32, &mut ControlState)>;

/// Drives the engine like a person would and keeps what it records.
/// Pedal that holds the free engine near 4,150 rpm.
const CRUISE: f32 = 0.04;

struct Session {
    scene: Option<Scene>,
    engine: Engine,
    control: ControlState,
    recording: bool,
    left: Vec<f32>,
    right: Vec<f32>,
    rpm: Vec<(f32, f32)>,
    events: Vec<(f32, &'static str)>,
    /// time, rpm, torque, gear, throttle, plenum, exhaust K, km/h
    log: String,
}

impl Session {
    /// A listener on headphones in the hall, led by `scene`.
    fn heard(scene: impl Fn(f32, &mut ControlState) + 'static) -> Self {
        let mut s = Self::new(CORSA, [0.0; 3], [0.0; 3]);
        s.engine = Engine::heard_draw(RATE as f32, *DRAW.get_or_init(|| 0));
        s.control.room_amount[0] = 1.0;
        scene(0.0, &mut s.control);
        s.scene = Some(Box::new(scene));
        s
    }

    fn new(mode: u32, listener: [f32; 3], towards: [f32; 3]) -> Self {
        let control = ControlState {
            drive_mode: [mode],
            master_volume: [1.0],
            listener_pos: listener,
            listener_forward: core::array::from_fn(|i| towards[i] - listener[i]),
            ..Default::default()
        };
        Self {
            scene: None,
            engine: Engine::recorded(RATE as f32),
            control,
            recording: false,
            left: vec![],
            right: vec![],
            rpm: vec![],
            events: vec![],
            log: String::from("t,rpm,torque,gear,throttle,plenum,exhaust,kmh\n"),
        }
    }

    fn behind(mode: u32) -> Self {
        Self::new(mode, [1.3, 1.25, -5.4], [0.0, 0.6, -2.3])
    }

    fn now(&self) -> f32 {
        self.left.len() as f32 / RATE as f32
    }
    fn rpm(&self) -> f32 {
        self.engine.snapshot().rpm[0]
    }
    fn mark(&mut self, event: &'static str) {
        self.events.push((self.now(), event));
    }

    fn block(&mut self) {
        if let Some(scene) = &self.scene {
            // The page moves the camera once per display frame.
            let frame = (self.now() * 60.0).floor() / 60.0;
            scene(frame, &mut self.control);
        }
        let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
        self.engine.process(&self.control, &mut l, &mut r);
        if self.recording {
            self.left.extend_from_slice(&l);
            self.right.extend_from_slice(&r);
            let s = self.engine.snapshot();
            let t = self.now();
            self.rpm.push((t, s.rpm[0]));
            let plenum = self.engine.plenum_bar();
            let row = [s.throttle_effective[0], plenum, s.exhaust_temp[0], s.road_speed_kmh[0]].map(|v| format!("{v:.3}")).join(",");
            writeln!(self.log, "{t:.4},{:.1},{:.1},{},{row}", s.rpm[0], s.torque[0], s.gear[0]).unwrap();
        }
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * RATE as f32 / BLOCK as f32).round() as usize {
            self.block();
        }
    }
    fn until(&mut self, limit_s: f32, stop: impl Fn(&Self) -> bool) {
        for _ in 0..(limit_s * RATE as f32 / BLOCK as f32) as usize {
            if stop(self) {
                return;
            }
            self.block();
        }
    }
    fn pedal(&mut self, to: f32, seconds: f32) {
        let from = self.control.throttle[0];
        let steps = ((seconds * RATE as f32 / BLOCK as f32) as usize).max(1);
        for i in 1..=steps {
            self.control.throttle[0] = from + (to - from) * i as f32 / steps as f32;
            self.block();
        }
    }
    /// Finds the pedal that keeps `rpm`, then leaves the foot there: a governor would hunt.
    fn settle(&mut self, rpm: f32, seconds: f32) {
        let mut pedal = 0.03;
        for _ in 0..(seconds * RATE as f32 / BLOCK as f32) as usize {
            pedal = (pedal + (rpm - self.rpm()) * 5.0e-9).clamp(0.0195, 0.3);
            self.control.throttle[0] = pedal;
            self.block();
        }
        self.control.throttle[0] = pedal;
        self.run(1.5);
    }
    /// A resting foot. A governor would hunt, and every correction would crackle.
    fn hold(&mut self, throttle: f32, seconds: f32) {
        self.pedal(throttle, 0.3);
        self.run(seconds - 0.3);
    }
    fn blip(&mut self, top: f32, rest_s: f32) {
        self.pedal(1.0, 0.05);
        self.until(2.0, |s| s.rpm() > top);
        self.mark("lift");
        self.pedal(0.0, 0.04);
        self.run(rest_s);
    }
    /// A foot that is never the same twice: pressed in `press_s` to `depth`, off at `top`.
    fn stab(&mut self, depth: f32, press_s: f32, top: f32, rest_s: f32) {
        self.pedal(depth, press_s);
        self.until(2.5, |s| s.rpm() > top);
        self.mark("lift");
        self.pedal(0.0, 0.09);
        self.run(rest_s);
    }
    fn start(&mut self) {
        self.control.start_stop_count[0] += 1;
    }
    /// Running, warm and quiet, before the tape rolls.
    fn warm_up(&mut self, seconds: f32) {
        self.start();
        self.run(seconds);
    }
    fn up(&mut self) {
        self.control.shift_up_count[0] += 1;
    }

    fn save(&self, dir: &Path, name: &str) -> std::io::Result<()> {
        let mut wav = Vec::with_capacity(44 + self.left.len() * 6);
        let bytes = (self.left.len() * 2 * 3) as u32;
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + bytes).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        for v in [1u16, 2] {
            wav.extend_from_slice(&v.to_le_bytes());
        }
        wav.extend_from_slice(&RATE.to_le_bytes());
        wav.extend_from_slice(&(RATE * 6).to_le_bytes());
        for v in [6u16, 24] {
            wav.extend_from_slice(&v.to_le_bytes());
        }
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&bytes.to_le_bytes());
        for (l, r) in self.left.iter().zip(&self.right) {
            for v in [l, r] {
                let q = (v.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
                wav.extend_from_slice(&q.to_le_bytes()[..3]);
            }
        }
        let rpm: Vec<String> = self.rpm.iter().step_by(4).map(|(t, r)| format!("[{t:.4},{r:.1}]")).collect();
        let events: Vec<String> = self.events.iter().map(|(t, e)| format!("{{\"t\":{t:.4},\"type\":\"{e}\"}}")).collect();
        std::fs::write(dir.join(format!("{name}.wav")), wav)?;
        std::fs::write(dir.join(format!("{name}.csv")), &self.log)?;
        std::fs::write(
            dir.join(format!("{name}.json")),
            format!("{{\"rpm\":[{}],\"events\":[{}]}}\n", rpm.join(","), events.join(",")),
        )
    }
}

fn idle() -> Session {
    let mut s = Session::behind(CORSA);
    s.warm_up(16.0);
    s.recording = true;
    s.run(12.0);
    s
}

fn cold_start() -> Session {
    let mut s = Session::behind(CORSA);
    s.run(0.3);
    s.recording = true;
    s.run(0.4);
    s.mark("start");
    s.start();
    s.run(8.5);
    s
}

fn blips(mode: u32) -> Session {
    let mut s = Session::behind(mode);
    s.warm_up(12.0);
    s.recording = true;
    s.run(0.8);
    for (top, hold) in [(7500.0, 1.5), (8200.0, 1.6), (8500.0, 2.4)] {
        s.pedal(1.0, 0.05);
        s.until(2.0, |s| s.rpm() > top);
        s.mark("lift");
        s.pedal(0.0, 0.04);
        s.run(hold);
    }
    s.run(1.0);
    s
}

/// Third gear on the dyno: settle at 2,300 rpm, then foot down to the limiter.
fn dyno_pull(mode: u32) -> Session {
    let mut s = Session::behind(mode);
    pull_in_third(&mut s);
    s
}

fn pull_in_third(s: &mut Session) {
    s.warm_up(6.0);
    s.control.dyno_enabled[0] = 1;
    s.control.dyno_load[0] = 0.10;
    for gear in 1..=3 {
        s.up();
        s.run(0.5);
        s.control.throttle[0] = 0.55;
        s.until(8.0, |s| s.rpm() > if gear == 1 { 5200.0 } else { 3300.0 });
    }
    s.control.throttle[0] = 0.0;
    s.control.brake[0] = 0.15;
    s.until(8.0, |s| s.rpm() < 2350.0);
    s.control.brake[0] = 0.0;
    s.recording = true;
    s.pedal(1.0, 0.15);
    s.until(25.0, |s| s.rpm() >= 8520.0);
    s.mark("lift");
    s.pedal(0.0, 0.05);
    s.run(1.2);
}

fn shifts() -> Session {
    let mut s = Session::behind(CORSA);
    s.warm_up(6.0);
    s.up();
    s.run(0.4);
    s.control.throttle[0] = 0.8;
    s.until(8.0, |s| s.rpm() > 6500.0);
    s.up();
    s.run(0.3);
    s.until(8.0, |s| s.rpm() > 5200.0);
    s.recording = true;
    s.pedal(1.0, 0.05);
    for _ in 0..2 {
        s.until(9.0, |s| s.rpm() > 8350.0);
        s.mark("upshift");
        s.up();
        s.run(0.3);
    }
    s.until(9.0, |s| s.rpm() > 7600.0);
    s.mark("lift");
    s.pedal(0.0, 0.05);
    s.control.brake[0] = 0.8;
    s.run(0.7);
    for _ in 0..2 {
        s.mark("downshift");
        s.control.shift_down_count[0] += 1;
        s.run(0.9);
    }
    s.control.brake[0] = 0.0;
    s.run(0.6);
    s
}

fn cabin() -> Session {
    let mut s = Session::new(CORSA, [0.37, 0.94, -0.12], [0.37, 0.9, 3.0]);
    s.control.in_cabin[0] = 1.0;
    s.warm_up(6.0);
    s.recording = true;
    s.up();
    s.run(0.4);
    s.pedal(1.0, 0.1);
    for _ in 0..2 {
        s.until(9.0, |s| s.rpm() > 8300.0);
        s.up();
        s.run(0.3);
    }
    s.run(2.0);
    s.pedal(0.0, 0.1);
    s.run(1.5);
    s
}

/// Neutral, foot still: nothing changes, so every too-regular thing in the sound stands out.
fn steady(rpm: f32) -> Session {
    let mut s = Session::behind(CORSA);
    s.warm_up(6.0);
    s.settle(rpm, 12.0);
    s.recording = true;
    s.run(6.0);
    s
}

/// Neutral, pedal down and kept there: into the limiter, four seconds on it, then off.
fn limiter() -> Session {
    let mut s = Session::behind(CORSA);
    s.warm_up(10.0);
    s.recording = true;
    s.run(0.6);
    s.pedal(1.0, 0.06);
    s.run(4.5);
    s.mark("lift");
    s.pedal(0.0, 0.05);
    s.run(2.8);
    s
}

/// Neutral, pedal squeezed: a slow climb to the limiter.
fn slow_rise() -> Session {
    let mut s = Session::behind(CORSA);
    s.warm_up(10.0);
    s.recording = true;
    s.run(0.4);
    s.pedal(0.0195, 0.1);
    s.pedal(0.085, 6.0);
    s.pedal(0.2, 1.2);
    s.run(0.5);
    s.mark("lift");
    s.pedal(0.0, 0.05);
    s.run(2.5);
    s
}

fn stand(c: &mut ControlState, at: Vec3, look_at: Vec3) {
    c.listener_pos = at.to_array();
    c.listener_forward = (look_at - at).normalize().to_array();
}
/// 0 before `from`, 1 after `to`, eased in between.
fn during(t: f32, from: f32, to: f32) -> f32 {
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
const CAR: Vec3 = Vec3::new(0.0, 0.55, 0.0);
const DRIVER: Vec3 = svj_core::hardpoints::DRIVER_EYE;

/// Once around, clockwise seen from above, starting ahead of the car.
fn orbit(t: f32, c: &mut ControlState) {
    let angle = 0.35 + t / 20.0 * std::f32::consts::TAU;
    stand(c, Vec3::new(5.5 * angle.sin(), 1.6, 5.5 * angle.cos()), CAR);
}

fn space_orbit_steady() -> Session {
    let mut s = Session::heard(orbit);
    s.warm_up(6.0);
    s.hold(CRUISE, 5.0);
    s.recording = true;
    s.hold(CRUISE, 20.0);
    s
}

fn space_orbit_blips() -> Session {
    let mut s = Session::heard(orbit);
    s.warm_up(10.0);
    s.recording = true;
    s.run(0.6);
    while s.now() < 19.0 {
        s.blip(7600.0, 2.3);
    }
    s
}

/// Behind the car at idle: lid up at 2.5 s, a stab with it open, lid down at 9 s, another stab.
fn space_deck_opening() -> Session {
    let mut s = Session::heard(|t, c| {
        stand(c, Vec3::new(0.7, 1.70, -3.9), Vec3::new(0.0, 0.8, -1.2));
        c.engine_deck[0] = during(t, 2.5, 4.2) - during(t, 9.0, 10.4);
    });
    s.warm_up(12.0);
    s.recording = true;
    s.run(6.0);
    s.blip(6500.0, 1.5);
    s.run(12.0 - s.now());
    s.blip(6500.0, 2.5);
    s
}

/// From the nose along the driver's side to the pipes while the engine pulls to the limiter.
fn space_walk_pull() -> Session {
    let mut s = Session::heard(|t, c| {
        let walk = during(t, 0.5, 8.5);
        let angle = 0.25 + walk * 2.65;
        stand(c, Vec3::new(3.0 * angle.sin(), 1.65, 5.6 * angle.cos() - 0.4), CAR);
    });
    pull_in_third(&mut s);
    s.run(1.8);
    s
}

/// Beside the open door at idle, a stab, into the seat, door shut; idle, two blips, then third gear
/// from 2,300 rpm to the limiter.
fn space_into_cabin() -> Session {
    let mut s = Session::heard(|t, c| {
        let seat = during(t, 4.4, 6.0);
        c.door[0] = 1.0 - during(t, 7.0, 7.9);
        c.in_cabin[0] = seat;
        let outside = Vec3::new(2.5, 1.6, -0.5);
        let look = (CAR - outside).normalize().lerp(Vec3::new(0.0, -0.05, 1.0), seat);
        let at = outside.lerp(DRIVER, seat);
        stand(c, at, at + look);
    });
    s.warm_up(12.0);
    s.recording = true;
    s.run(1.0);
    s.blip(5500.0, 1.6);
    s.run(9.6 - s.now());
    s.blip(5000.0, 2.2);
    s.blip(7800.0, 3.0);
    s.control.dyno_enabled[0] = 1;
    s.control.dyno_load[0] = 0.10;
    for gear in 1..=3 {
        s.up();
        s.run(0.4);
        s.control.throttle[0] = 0.30;
        s.until(8.0, |s| s.rpm() > if gear == 1 { 3800.0 } else { 2700.0 });
    }
    s.pedal(1.0, 0.25);
    s.until(25.0, |s| s.rpm() >= 8450.0);
    s.mark("lift");
    s.pedal(0.0, 0.05);
    s.run(2.0);
    s
}

/// The same blip in the open and in the hall.
fn space_blip_room_off_on() -> Session {
    let mut s = Session::heard(|t, c| {
        stand(c, Vec3::new(1.3, 1.6, -5.4), CAR);
        c.room_amount[0] = (t >= 5.0) as u32 as f32;
    });
    s.warm_up(12.0);
    s.recording = true;
    s.run(0.6);
    s.blip(8000.0, 1.0);
    s.run(5.6 - s.now());
    s.blip(8000.0, 4.0);
    s
}

/// Where people film from: three metres behind the bumper, a little to one side.
fn filming(mode: u32) -> Session {
    let mut s = Session::heard(|_, c| stand(c, Vec3::new(0.7, 1.4, -5.2), Vec3::new(0.0, 0.7, -2.3)));
    s.control.drive_mode[0] = mode;
    s
}

fn scene_start_idle() -> Session {
    let mut s = filming(CORSA);
    s.run(0.3);
    s.recording = true;
    s.run(0.5);
    s.mark("start");
    s.start();
    s.run(15.0);
    s
}

/// Idle, one short blip, and back to idle.
fn scene_blip() -> Session {
    let mut s = filming(CORSA);
    s.warm_up(20.0);
    s.recording = true;
    s.run(4.0);
    s.stab(0.45, 0.16, 4200.0, 7.0);
    s
}

fn scene_revs() -> Session {
    let mut s = filming(CORSA);
    s.warm_up(20.0);
    s.recording = true;
    s.run(1.5);
    s.stab(0.45, 0.16, 4200.0, 1.9);
    s.stab(0.8, 0.12, 6600.0, 2.3);
    s.stab(1.0, 0.08, 8300.0, 0.55);
    s.stab(1.0, 0.10, 8100.0, 3.0);
    s.pedal(0.0195, 0.1);
    s.pedal(0.075, 5.0);
    s.pedal(0.16, 0.8);
    s.mark("lift");
    s.pedal(0.0, 0.09);
    s.run(3.0);
    s
}

fn scene_limiter() -> Session {
    let mut s = filming(CORSA);
    s.warm_up(20.0);
    s.recording = true;
    s.run(1.0);
    s.pedal(1.0, 0.10);
    s.run(7.0);
    s.mark("lift");
    s.pedal(0.0, 0.09);
    s.run(3.5);
    s
}

/// Six strokes of the pedal, pressed and let go when the driver of a filmed LP 700-4 did: four of them
/// touch the limiter for a moment, and the revs fall freely in between.
fn scene_pumped() -> Session {
    const STROKES: [(f32, f32); 6] = [(0.50, 1.35), (1.92, 2.28), (2.73, 3.00), (3.85, 4.34), (5.27, 5.35), (5.81, 6.27)];
    let mut s = filming(CORSA);
    s.warm_up(20.0);
    s.recording = true;
    let mut now = 0.0;
    for (press, release) in STROKES {
        s.run(press - now);
        s.pedal(1.0, 0.03);
        s.run(release - press - 0.03);
        s.mark("lift");
        s.pedal(0.0, 0.03);
        now = release + 0.03;
    }
    s.run(9.0 - now);
    s
}

/// In the seat, everything shut.
fn scene_cabin() -> Session {
    let mut s = Session::heard(|_, c| {
        c.in_cabin[0] = 1.0;
        stand(c, DRIVER, DRIVER + Vec3::new(0.0, -0.05, 1.0));
    });
    s.warm_up(20.0);
    s.recording = true;
    s.run(6.0);
    s.stab(0.45, 0.16, 4200.0, 2.0);
    s.stab(0.8, 0.12, 6600.0, 2.4);
    s.stab(1.0, 0.08, 8300.0, 3.5);
    s
}

/// In the seat, everything shut: held on the limiter.
fn scene_cabin_limiter() -> Session {
    let mut s = Session::heard(|_, c| {
        c.in_cabin[0] = 1.0;
        stand(c, DRIVER, DRIVER + Vec3::new(0.0, -0.05, 1.0));
    });
    s.warm_up(20.0);
    s.recording = true;
    s.run(1.0);
    s.pedal(1.0, 0.10);
    s.run(7.0);
    s.mark("lift");
    s.pedal(0.0, 0.09);
    s.run(3.5);
    s
}

/// In the seat, everything shut: third gear on the dyno from 2,300 rpm to the limiter, as on the
/// recordings of a full-load pull.
fn scene_cabin_pull() -> Session {
    let mut s = Session::heard(|_, c| {
        c.in_cabin[0] = 1.0;
        stand(c, DRIVER, DRIVER + Vec3::new(0.0, -0.05, 1.0));
    });
    pull_in_third(&mut s);
    s
}

/// Idling: from the nose along the side to the pipes, then the lid opens and the ear goes near.
fn scene_walk() -> Session {
    let mut s = Session::heard(|t, c| {
        let walk = during(t, 1.0, 13.0);
        let angle = 0.2 + walk * 2.75;
        let near = during(t, 18.0, 21.0);
        let round = Vec3::new(2.3 * angle.sin(), 1.6, 4.4 * angle.cos() - 0.3);
        let look = CAR.lerp(Vec3::new(0.0, 0.8, -1.3), during(t, 12.0, 14.0));
        stand(c, round.lerp(Vec3::new(0.9, 1.55, -3.0), near), look);
        c.engine_deck[0] = during(t, 15.0, 16.7) - during(t, 25.0, 26.4);
    });
    s.warm_up(20.0);
    s.recording = true;
    s.run(29.0);
    s
}

fn scene_mode(mode: u32) -> Session {
    let mut s = filming(mode);
    s.warm_up(20.0);
    s.recording = true;
    s.run(3.0);
    s.stab(0.7, 0.12, 4000.0, 1.7);
    s.stab(0.8, 0.12, 5000.0, 2.0);
    s.stab(1.0, 0.10, 8000.0, 3.5);
    s
}

type Clip = (&'static str, fn() -> Session);

fn main() -> std::io::Result<()> {
    let clips: [Clip; 16] = [
        ("idle_850rpm", idle),
        ("cold_start_bark", cold_start),
        ("free_rev_blips", || blips(CORSA)),
        ("dyno_pull_3rd_to_8500", || dyno_pull(CORSA)),
        ("aux_dyno_pull_strada", || dyno_pull(STRADA)),
        ("corsa_isr_shifts", shifts),
        ("aux_cabin_corsa", cabin),
        ("modes_strada", || blips(STRADA)),
        ("modes_sport", || blips(SPORT)),
        ("modes_corsa", || blips(CORSA)),
        ("neutral_limiter", limiter),
        ("neutral_slow_rise", slow_rise),
        ("steady_2000", || steady(2000.0)),
        ("steady_3000", || steady(3000.0)),
        ("steady_4200", || steady(4200.0)),
        ("steady_6000", || steady(6000.0)),
    ];
    let space: [Clip; 6] = [
        ("space_orbit_steady", space_orbit_steady),
        ("space_orbit_blips", space_orbit_blips),
        ("space_deck_opening", space_deck_opening),
        ("space_walk_pull", space_walk_pull),
        ("space_into_cabin", space_into_cabin),
        ("space_blip_room_off_on", space_blip_room_off_on),
    ];
    let scenes: [Clip; 12] = [
        ("scene_start_idle", scene_start_idle),
        ("scene_revs", scene_revs),
        ("scene_blip", scene_blip),
        ("scene_limiter", scene_limiter),
        ("scene_pumped", scene_pumped),
        ("scene_cabin", scene_cabin),
        ("scene_cabin_pull", scene_cabin_pull),
        ("scene_cabin_limiter", scene_cabin_limiter),
        ("scene_walk", scene_walk),
        ("scene_strada", || scene_mode(STRADA)),
        ("scene_sport", || scene_mode(SPORT)),
        ("scene_corsa", || scene_mode(CORSA)),
    ];
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("usage: svj-render <out-dir> [--space | --scenes] [clip ...]");
    let mut wanted: Vec<String> = args.collect();
    let asked = |flag: &str| wanted.iter().any(|w| w == flag);
    let set = if asked("--space") {
        space.as_slice()
    } else if asked("--scenes") {
        scenes.as_slice()
    } else {
        clips.as_slice()
    };
    if let Some(n) = wanted.iter().find_map(|w| w.strip_prefix("--draw=")) {
        DRAW.set(n.parse().expect("--draw=<number>")).expect("set once");
    }
    wanted.retain(|w| !w.starts_with("--"));
    let dir = Path::new(&out);
    std::fs::create_dir_all(dir)?;
    std::thread::scope(|scope| {
        for &(name, render) in set {
            if !wanted.is_empty() && !wanted.iter().any(|w| w == name) {
                continue;
            }
            scope.spawn(move || {
                let begun = std::time::Instant::now();
                let s = render();
                s.save(dir, name).expect("write clip");
                let peak = s.left.iter().chain(&s.right).fold(0.0f32, |m, v| m.max(v.abs()));
                println!("{name:24} {:5.1} s  peak {peak:.3}  rendered in {:.1} s", s.now(), begun.elapsed().as_secs_f32());
            });
        }
    });
    Ok(())
}
