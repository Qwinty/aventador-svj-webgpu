//! The listener: a head standing by the car in a hall, or sitting in it.
//!
//! Every source goes into a band-split delay line. A *path* is one way from a source to the head:
//! straight, off the floor, off a wall, or through the bulkhead. Each path has a delay, an interaural
//! offset and eight gains per ear, all found from geometry once per block and glided in between.
//! What follows the first echoes comes from the feedback network in `late`.
pub mod bands;
pub mod car;
pub mod hall;
pub mod head;
pub mod late;
mod quad;

use crate::dsp::{lerp, Biquad, TINY};
use bands::{BandLine, Bands, Ramp, BLOCK};
use car::{Car, Openings, EMITTERS, ENTRIES, LINES, MAIN};
use core::f32::consts::{FRAC_PI_2, TAU};
use hall::{Surface, WALL_IMAGES};
use head::{Frame, Head, Notch, SOUND};
use late::{Cabin, Diffuser, Late, Wet};
use svj_core::glam::Vec3;
use svj_core::ControlState;

/// What the engine model hands over, one block at a time.
#[derive(Clone)]
pub struct Feed {
    pub tail: [[f32; BLOCK]; 2],
    pub intake: [[f32; BLOCK]; 2],
    pub bay: [f32; BLOCK],
    pub tunnel: [f32; BLOCK],
}

impl Feed {
    pub const SILENT: Self = Self { tail: [[0.0; BLOCK]; 2], intake: [[0.0; BLOCK]; 2], bay: [0.0; BLOCK], tunnel: [0.0; BLOCK] };
}

/// Switches for measuring one part at a time; everything is on in the app.
#[derive(Clone, Copy)]
pub struct Parts {
    pub direct: bool,
    pub scatter: bool,
    pub floor: bool,
    pub walls: bool,
    pub late: bool,
    /// The body stands in the way of sound.
    pub shadow: bool,
    /// Delays follow the listener: Doppler, and combs that sweep. Off, they stay as at the start.
    pub sweep: bool,
    /// Loudness adaptation and limiting.
    pub level: bool,
}

/// A lane collects what arrives from about one direction and passes the pinna once: five sources
/// with their scatter, their floor images, five walls with theirs, and the cabin.
const EMITTER_LANE: [usize; EMITTERS.len()] = [0, 1, 2, 3, 4, 0, 1, 3, 4];
const FLOOR_LANE: usize = MAIN;
const WALL_LANE: usize = FLOOR_LANE + MAIN;
const CABIN_LANE: usize = WALL_LANE + WALL_IMAGES.len();
/// Bulkhead, console, windscreen, left, right, roof.
const CABIN_LANES: usize = 6;
const ENTRY_LANE: [usize; ENTRIES.len()] = [0, 0, 0, 0, 0, 1, 1, 2, 2, 3, 4, 5, 3, 4, 3, 4, 3, 4];
const LANES: usize = CABIN_LANE + CABIN_LANES;
const PATHS: usize = EMITTERS.len() + MAIN + 2 + 2 * WALL_IMAGES.len() * MAIN + ENTRIES.len();
const LONGEST_S: f32 = 0.19;

/// Fastest the pitch may bend, as a fraction: about 40 cents. Beyond that the delay lags behind.
const BEND: f32 = 0.019;
/// A delay this far off is reached by a crossfade instead.
const FAR_OFF_S: f32 = 0.009;
const FADE_S: f32 = 0.040;
/// A jump of the camera that is a cut, not a movement.
const CUT_M: f32 = 2.5;

#[derive(Clone, Copy, Default)]
struct Goal {
    lane: usize,
    line: usize,
    /// Samples to the centre of the head.
    delay: f32,
    /// Samples, per ear.
    lag: [f32; 2],
    gain: [Bands; 2],
    /// Shoulder echo: samples, amplitude.
    echo: (f32, f32),
}

#[derive(Clone, Copy, Default)]
struct Path {
    delay: f32,
    /// Samples per sample.
    bend: f32,
    old: f32,
    /// 0 at the old delay .. 1 at the new one.
    fade: f32,
    lag: [f32; 2],
    gain: [Bands; 2],
    echo: (f32, f32),
}

/// Per-block constants shared by all paths.
struct Pace {
    n: usize,
    rate: f32,
    /// One-pole step of gains and interaural offsets.
    glide: f32,
    cut: bool,
    first: bool,
}

impl Path {
    /// Returns whether anything was added to `out`.
    fn run(&mut self, goal: &Goal, p: &Pace, line: &BandLine, out: &mut [[f32; BLOCK]; 2]) -> bool {
        let quiet = |g: &[Bands; 2]| g[0].is_silent() && g[1].is_silent();
        if p.first || (quiet(&self.gain) && quiet(&goal.gain)) {
            *self = Path { delay: goal.delay, fade: 1.0, lag: goal.lag, gain: goal.gain, echo: goal.echo, ..*self };
            self.bend = 0.0;
            if quiet(&goal.gain) {
                return false;
            }
        }
        let n = p.n as f32;
        let off = goal.delay - self.delay;
        if self.fade >= 1.0 && (off.abs() > FAR_OFF_S * p.rate || (p.cut && off.abs() > 12.0)) {
            (self.old, self.delay, self.bend, self.fade) = (self.delay, goal.delay, 0.0, 0.0);
        }
        let from = *self;

        let off = goal.delay - self.delay;
        if off.abs() < 1e-4 && self.bend.abs() < 1e-7 {
            (self.delay, self.bend) = (goal.delay, 0.0);
        } else {
            let wanted = (off / (0.015 * p.rate)).clamp(-BEND, BEND);
            self.bend += (wanted - self.bend) * (n / (0.008 * p.rate)).min(0.6);
            self.delay += self.bend * n;
        }
        for ear in 0..2 {
            self.lag[ear] += (goal.lag[ear] - self.lag[ear]) * p.glide;
            self.gain[ear] = self.gain[ear].lerp(goal.gain[ear], p.glide);
        }
        self.echo.0 += (goal.echo.0 - self.echo.0) * p.glide;
        self.echo.1 += (goal.echo.1 - self.echo.1) * p.glide;
        self.fade = (self.fade + n / (FADE_S * p.rate)).min(1.0);

        let add = |delay: Ramp<f32>, gain: Ramp<Bands>, out: &mut [f32]| {
            if (WALL_LANE..CABIN_LANE).contains(&goal.lane) {
                line.add_coarse(delay, gain, out);
            } else {
                line.add_to(delay, gain, out);
            }
        };
        for (ear, out) in out.iter_mut().enumerate() {
            let out = &mut out[..p.n];
            let delay = Ramp(from.delay + from.lag[ear], self.delay + self.lag[ear]);
            let gain = |k0: f32, k1: f32| Ramp(from.gain[ear] * k0, self.gain[ear] * k1);
            let (rise0, fall0) = (FRAC_PI_2 * from.fade).sin_cos();
            let (rise1, fall1) = (FRAC_PI_2 * self.fade).sin_cos();
            if from.fade < 1.0 {
                add(Ramp(self.old + from.lag[ear], self.old + self.lag[ear]), gain(fall0, if self.fade < 1.0 { fall1 } else { 0.0 }), out);
            }
            add(delay, gain(rise0, rise1), out);
            if from.echo.1 > 1e-4 || self.echo.1 > 1e-4 {
                let gain = Ramp(from.gain[ear] * Head::SHOULDER * (from.echo.1 * rise0), self.gain[ear] * Head::SHOULDER * (self.echo.1 * rise1));
                add(Ramp(delay.0 + from.echo.0, delay.1 + self.echo.0), gain, out);
            }
        }
        true
    }
}

/// Peaking cut whose centre and depth glide.
#[derive(Clone, Copy, Default)]
struct NotchFilter {
    /// b0, b1 = a1, b2, a2
    c: [f32; 4],
    z: [f32; 2],
}

impl NotchFilter {
    fn design(n: Notch, q: f32, rate: f32) -> [f32; 4] {
        let (s, c) = (TAU * n.hz / rate).sin_cos();
        let a = n.floor.sqrt();
        let al = s / (2.0 * q);
        let k = 1.0 / (1.0 + al / a);
        [(1.0 + al * a) * k, -2.0 * c * k, (1.0 - al * a) * k, (1.0 - al / a) * k]
    }
    /// Coefficients move in a straight line; every filter between two stable ones is stable.
    fn run(&mut self, goal: [f32; 4], glide: f32, block: &mut [f32]) {
        let to: [f32; 4] = core::array::from_fn(|i| self.c[i] + (goal[i] - self.c[i]) * glide);
        let step: [f32; 4] = core::array::from_fn(|i| (to[i] - self.c[i]) / block.len() as f32);
        let mut c = self.c;
        for x in block {
            for (c, s) in c.iter_mut().zip(step) {
                *c += s;
            }
            let y = c[0] * *x + self.z[0];
            self.z[0] = c[1] * (*x - y) + self.z[1] + TINY;
            self.z[1] = c[2] * *x - c[3] * y;
            *x = y;
        }
        self.c = to;
    }
}

pub struct Space {
    rate: f32,
    pub parts: Parts,
    head: &'static Head,
    car: Car,
    lines: Vec<BandLine>,
    /// Smear each pipe's floor echo, the bay's, and each pipe's way through mesh and tub.
    smear: [[Diffuser; 3]; 5],
    paths: Vec<Path>,
    goals: Vec<Goal>,
    /// Delays at the first block, for `Parts::sweep`.
    started: Vec<f32>,
    lanes: Vec<[[f32; BLOCK]; 2]>,
    /// Arrival direction per lane, head axes.
    from: [Vec3; LANES],
    notches: Vec<[[NotchFilter; 2]; 2]>,
    /// Power average of each source over all directions, deck shut and open.
    spread: [[Bands; 2]; LINES],
    send: [Bands; LINES],
    /// Feed of the reverberator for a source of unit power.
    late_level: Bands,
    late: Late,
    cabin: Cabin,
    window: [[f32; 2]; 2],
    window_gain: [f32; 3],

    placed: bool,
    raw: Vec3,
    /// Position and velocity of the smoothed listener, and the same for where the head points.
    pos: (Vec3, Vec3),
    aim: (Vec3, Vec3),
    seated: f32,
    room: f32,
    phones: f32,
    open: Openings,

    loud: f32,
    ride: f32,
    near: f32,
    guard: f32,
    volume: f32,
    rumble: [Biquad; 2],
}

/// Critically damped follower: display frames arrive in steps, the ears must not hear them.
fn follow(state: &mut (Vec3, Vec3), goal: Vec3, seconds: f32, dt: f32) {
    let w = 1.0 / seconds;
    let gap = state.0 - goal;
    let push = (state.1 + gap * w) * dt;
    let fade = (-w * dt).exp();
    state.0 = goal + (gap + push) * fade;
    state.1 = (state.1 - push * w) * fade;
}

impl Space {
    pub fn new(rate: f32) -> Self {
        let car = Car::new();
        // Mean over a sphere of evenly spread directions.
        let average = |e: usize, open: &Openings| {
            const N: usize = 256;
            let mut sum = Bands::ZERO;
            for i in 0..N {
                let y = 1.0 - (2.0 * i as f32 + 1.0) / N as f32;
                let (s, c) = (i as f32 * 2.399_963).sin_cos();
                let r = (1.0 - y * y).sqrt();
                let g = car.radiation(&EMITTERS[e], Vec3::new(r * c, y, r * s), open);
                sum = sum + g * g;
            }
            (sum * (1.0 / N as f32)).map(f32::sqrt)
        };
        let open = Openings { deck: 1.0, ..Default::default() };
        let spread = core::array::from_fn(|line| {
            if line < MAIN {
                [average(line, &Openings::default()), average(line, &open)]
            } else {
                [Bands::ZERO; 2]
            }
        });
        Self {
            rate,
            parts: Parts { direct: true, scatter: true, floor: true, walls: true, late: true, shadow: true, sweep: true, level: true },
            started: vec![0.0; PATHS],
            head: Head::shared(),
            car,
            lines: (0..LINES).map(|_| BandLine::new((LONGEST_S * rate) as usize, rate)).collect(),
            smear: [[0.83, 1.97, 3.41], [1.09, 2.33, 2.89], [1.31, 2.71, 4.57], [1.73, 3.19, 5.03], [1.43, 3.67, 4.19]].map(|ms| ms.map(|ms| Diffuser::new(ms * 1e-3, 0.6, rate))),
            paths: vec![Path::default(); PATHS],
            goals: vec![Goal::default(); PATHS],
            lanes: vec![[[0.0; BLOCK]; 2]; LANES],
            from: [Vec3::Z; LANES],
            notches: vec![Default::default(); LANES],
            spread,
            send: [Bands::ZERO; LINES],
            late_level: {
                let (wanted, given) = (hall::late_power(), Late::energy(hall::decay()));
                Bands::from_fn(|b| (wanted.0[b] / given.0[b]).sqrt())
            },
            late: Late::new(rate, hall::decay()),
            cabin: Cabin::new(rate),
            window: [[0.0; 2]; 2],
            window_gain: [1.0; 3],
            placed: false,
            raw: Vec3::ZERO,
            pos: Default::default(),
            aim: Default::default(),
            seated: 0.0,
            room: 0.0,
            phones: 1.0,
            open: Openings::default(),
            loud: 0.0,
            ride: 0.0,
            near: 0.0,
            guard: 1.0,
            volume: 0.0,
            rumble: [Biquad::high(14.0, 0.707, rate); 2],
        }
    }

    /// Render one block of at most `BLOCK` samples. Does not allocate.
    pub fn render(&mut self, feed: &Feed, c: &ControlState, left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        let dt = n as f32 / self.rate;
        let ease = |seconds: f32| 1.0 - (-dt / seconds).exp();

        let pos = Vec3::from(c.listener_pos);
        let aim = Vec3::from(c.listener_forward).normalize_or(Vec3::Z);
        let cut = self.placed && pos.distance(self.raw) > CUT_M;
        self.raw = pos;
        let first = !self.placed;
        let goal_open = Openings::of(c);
        let phones = if c.audio_output[0] == 0 { 1.0 } else { 0.0 };
        let was_room = self.room;
        if first {
            self.seated = c.in_cabin[0].clamp(0.0, 1.0);
            self.room = c.room_amount[0].clamp(0.0, 1.0);
            self.phones = phones;
            self.open = goal_open;
            self.placed = true;
        }
        if first || cut {
            self.pos = (pos, Vec3::ZERO);
            self.aim = (aim, Vec3::ZERO);
        }
        follow(&mut self.pos, pos, 0.028, dt);
        follow(&mut self.aim, aim, 0.022, dt);
        self.seated += (c.in_cabin[0].clamp(0.0, 1.0) - self.seated) * ease(0.050);
        self.room += (c.room_amount[0].clamp(0.0, 1.0) - self.room) * ease(0.060);
        self.phones += (phones - self.phones) * ease(0.040);
        self.open.towards(&goal_open, ease(0.030));

        self.push(feed, n);
        self.aim_paths();
        for (start, goal) in self.started.iter_mut().zip(&mut self.goals) {
            if first {
                *start = goal.delay;
            } else if !self.parts.sweep {
                goal.delay = *start;
            }
        }

        let pace = Pace { n, rate: self.rate, glide: ease(0.010), cut, first };
        for lane in &mut self.lanes {
            for ear in lane {
                ear[..n].fill(0.0);
            }
        }
        let mut heard = [false; LANES];
        for (path, goal) in self.paths.iter_mut().zip(&self.goals) {
            heard[goal.lane] |= path.run(goal, &pace, &self.lines[goal.line], &mut self.lanes[goal.lane]);
        }
        let mut outside: Wet = [[0.0; BLOCK]; 2];
        let mut inside: Wet = [[0.0; BLOCK]; 2];
        for (i, lane) in self.lanes.iter_mut().enumerate() {
            // The notches ring for a fraction of a millisecond; a lane falls silent slower than that.
            if !heard[i] && !first {
                continue;
            }
            // Echoes come softer and later: the first notch is enough for them.
            let notches = if i < FLOOR_LANE { 2 } else { 1 };
            let sum = if i < CABIN_LANE { &mut outside } else { &mut inside };
            for ear in 0..2 {
                let block = &mut lane[ear][..n];
                let cues = Head::notches(self.from[i], ear);
                for (filter, cue) in self.notches[i][ear].iter_mut().zip(cues).take(notches) {
                    let cue = Notch { floor: lerp(1.0, cue.floor, self.phones), ..cue };
                    let goal = NotchFilter::design(cue, 3.2, self.rate);
                    if first {
                        filter.c = goal;
                    }
                    filter.run(goal, pace.glide, block);
                }
                for (y, x) in sum[ear].iter_mut().zip(block.iter()) {
                    *y += x;
                }
            }
        }

        if self.seated > 1e-4 {
            self.cabin.run(&mut inside, n);
        }
        let mut wet: Wet = [[0.0; BLOCK]; 2];
        if self.parts.late {
            self.reverb(n, if first { self.room } else { was_room }, first, &mut wet);
        }
        for ear in 0..2 {
            for i in 0..n {
                outside[ear][i] += inside[ear][i] + wet[ear][i];
            }
        }
        self.finish(feed, c, &outside, left, right);
    }

    /// Sources into their delay lines.
    fn push(&mut self, feed: &Feed, n: usize) {
        let [left, right] = &feed.tail;
        for (line, signal) in [(car::TIP_L, left), (car::TIP_R, right), (car::BAY, &feed.bay), (car::INTAKE_L, &feed.intake[0]), (car::INTAKE_R, &feed.intake[1]), (car::TUNNEL, &feed.tunnel)] {
            self.lines[line].push(&signal[..n]);
        }
        let mut chains = self.smear.iter_mut();
        for (line, signals) in [(car::GROUND, &[left, right][..]), (car::BAY_GROUND, &[&feed.bay][..]), (car::SPREAD, &[left, right][..])] {
            let mut sum = [0.0; BLOCK];
            for (signal, chain) in signals.iter().zip(&mut chains) {
                let mut one = **signal;
                for d in chain {
                    d.run(&mut one[..n]);
                }
                for (y, x) in sum.iter_mut().zip(one) {
                    *y += x;
                }
            }
            self.lines[line].push(&sum[..n]);
        }
    }

    /// Geometry of every path for this block.
    fn aim_paths(&mut self) {
        let head = Frame::looking(self.aim.0);
        let ear = hall::inside(self.pos.0);
        let open = self.open;
        let (seated, room, phones, rate) = (self.seated, self.room, self.phones, self.rate);
        let (indoors, outdoors) = (FRAC_PI_2 * seated).sin_cos();
        let window = Bands::ONE.lerp(car::cabin_window(&open), seated);
        self.window_gain = [window.0[0], window.0[3], window.0[6]];
        let parts = self.parts;

        let shadow = |detour: f32| if parts.shadow { car::shadow(detour) } else { Bands::ONE };
        // One path from a (possibly mirrored) source. `body` is everything but the head.
        let hear = |lane: usize, line: usize, image: Vec3, late_s: f32, body: Bands, spreading: bool| -> (Goal, Vec3) {
            let way = image - ear;
            let distance = way.length().max(1e-3);
            let way = way / distance;
            let toward = head.local(way);
            let mut goal = Goal { lane, line, delay: ((distance / SOUND + late_s) * rate).max(40.0), ..Default::default() };
            let near = if spreading { 1.0 / distance.max(0.45) } else { 1.0 };
            for side in 0..2 {
                let cue = self.head.hear(toward, distance, side);
                // Loudspeakers bring their own angles: plain panning, no head in between.
                let pan = (1.0 + 0.85 * toward.x * (side as f32 * 2.0 - 1.0)).sqrt();
                let level = Bands([pan; 8]).lerp(cue.gain, phones);
                goal.lag[side] = cue.lag * phones * rate;
                goal.gain[side] = level * body * near;
            }
            let (late, amount) = Head::shoulder(way.y);
            goal.echo = (late * rate, amount * phones);
            (goal, toward)
        };

        let mut next = 0;
        let mut put = |goals: &mut Vec<Goal>, goal: Goal| {
            goals[next] = goal;
            next += 1;
        };

        let (pipes, bay) = (hall::ground(hall::PIPES), hall::ground(hall::BAY));
        for (i, e) in EMITTERS.iter().enumerate() {
            let on = if i < MAIN { parts.direct } else { parts.scatter };
            let way = ear - e.at;
            let distance = way.length().max(1e-3);
            let shade = shadow(car::walked_detour(e, ear, &open));
            let level = outdoors * on as u32 as f32;
            let body = self.car.radiation(e, way / distance, &open) * shade * hall::air(distance) * level;
            let (goal, toward) = hear(EMITTER_LANE[i], e.line, e.at, 0.0, body, true);
            if i < MAIN {
                self.from[i] = toward;
            }
            put(&mut self.goals, goal);

            if i < MAIN {
                let image = Surface::Floor.mirror(e.at);
                let mut way = ear - image;
                let distance = way.length().max(1e-3);
                way.y = -way.y;
                let level = outdoors * parts.floor as u32 as f32;
                let whole = self.car.radiation(e, way / distance, &open) * shade * hall::air(distance) * level;
                let [in_step, smeared] = if e.line == car::BAY { bay } else { pipes };
                let (goal, toward) = hear(FLOOR_LANE + i, e.line, image, 0.0, whole * in_step, true);
                self.from[FLOOR_LANE + i] = toward;
                put(&mut self.goals, goal);
                let rest = match e.line {
                    car::TIP_L => car::GROUND,
                    car::BAY => car::BAY_GROUND,
                    _ => continue,
                };
                let between = Vec3::new(0.0, image.y, image.z);
                put(&mut self.goals, hear(FLOOR_LANE + i, rest, between, 0.0, whole * smeared, true).0);
            }
        }

        for (w, wall) in WALL_IMAGES.into_iter().enumerate() {
            let behind_wall = wall.mirror(ear);
            for (i, e) in EMITTERS.iter().enumerate().take(MAIN) {
                let shade = shadow(car::detour(e.at, behind_wall, &open));
                let level = room * parts.walls as u32 as f32;
                for twin in 0..2 {
                    let start = if twin == 0 { e.at } else { Surface::Floor.mirror(e.at) };
                    let mut way = behind_wall - start;
                    let distance = way.length();
                    let floor = if twin == 0 { Bands::ONE } else { Surface::Floor.bounce() };
                    if twin == 1 {
                        way.y = -way.y;
                    }
                    let body = self.car.radiation(e, way / distance, &open) * shade * wall.bounce() * floor * hall::air(distance) * window * level;
                    let lane = WALL_LANE + w;
                    let (goal, toward) = hear(lane, e.line, wall.mirror(start), 0.0, body, true);
                    if i == 0 && twin == 0 {
                        self.from[lane] = toward;
                    }
                    put(&mut self.goals, goal);
                }
            }
        }

        for (entry, lane) in ENTRIES.iter().zip(ENTRY_LANE) {
            let gate = entry.door.map_or(1.0, |d| open.door[d]);
            let distance = entry.at.distance(self.pos.0);
            // The seat is the reference; leaning towards a panel brings it a little closer.
            let lean = (0.8 / distance.max(0.3)).sqrt().min(1.5);
            let level = indoors * gate * lean * parts.direct as u32 as f32;
            let (goal, toward) = hear(CABIN_LANE + lane, entry.line, entry.at, entry.late_s, entry.gain * level, false);
            self.from[CABIN_LANE + lane] = toward;
            put(&mut self.goals, goal);
        }
        debug_assert_eq!(next, PATHS);
    }

    fn reverb(&mut self, n: usize, was_room: f32, first: bool, wet: &mut Wet) {
        let mut feeds: Wet = [[0.0; BLOCK]; 2];
        for (line, spread) in self.spread.iter().enumerate().take(MAIN) {
            let gain = spread[0].lerp(spread[1], self.open.deck) * self.late_level;
            let feed = &mut feeds[(line >= car::BAY) as usize][..n];
            self.lines[line].add_dry(Ramp(if first { gain } else { self.send[line] }, gain), feed);
            self.send[line] = gain;
        }
        self.late.run(&mut feeds, n, self.phones, wet);
        // Through glass when seated: the same three bands the network decays in.
        let [low, mid, high] = self.window_gain;
        let k = [crate::dsp::corner(260.0, self.rate), crate::dsp::corner(3500.0, self.rate)];
        let step = (self.room - was_room) / n as f32;
        for (ear, z) in wet.iter_mut().zip(&mut self.window) {
            let mut room = was_room;
            for x in &mut ear[..n] {
                room += step;
                z[0] += k[0] * (*x - z[0]) + TINY;
                z[1] += k[1] * (*x - z[1]) + TINY;
                *x = (low * z[0] + mid * (z[1] - z[0]) + high * (*x - z[1])) * room;
            }
        }
    }

    /// Loudness adaptation, ear protection, volume.
    fn finish(&mut self, feed: &Feed, c: &ControlState, ears: &Wet, left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        let dt = n as f32 / self.rate;
        let ease = |seconds: f32| 1.0 - (-dt / seconds).exp();
        let volume = self.volume + (c.master_volume[0].clamp(0.0, 1.0) - self.volume) * ease(0.045);
        if !self.parts.level {
            for i in 0..n {
                (left[i], right[i]) = (ears[0][i], ears[1][i]);
            }
            return;
        }

        // The ride follows how hard the engine works, never where the listener stands: distance,
        // shadow and an opening lid keep their full effect.
        let power = |x: &[f32; BLOCK]| x[..n].iter().map(|v| v * v).sum::<f32>() / n as f32;
        let source = 0.5 * (power(&feed.tail[0]) + power(&feed.tail[1])) + 0.5 * (power(&feed.intake[0]) + power(&feed.intake[1])) + power(&feed.bay);
        // Outside it lets go slowly: a quick return would pump the quiet up between two blips. In the seat
        // the engine is never far away, and the quick return keeps it dense.
        let release = lerp(3.0, 0.60, self.seated);
        self.loud += (source - self.loud) * ease(if source > self.loud { 0.12 } else { release }) + TINY;
        const FULL_LOAD: f32 = 0.06;
        // Share of the real swing between idle and full load that is left.
        let keep = lerp(0.715, 0.70, self.seated);
        const OUTPUT: f32 = 15.0;
        let ride = OUTPUT * (self.loud.sqrt() / FULL_LOAD).max(0.002).powf(keep - 1.0);
        let ride = if self.ride == 0.0 { ride } else { self.ride + (ride - self.ride) * ease(0.060) };

        // Close to the pipes at full load the ear protects itself.
        let loudest = power(&ears[0]).max(power(&ears[1])) * ride * ride;
        self.near += (loudest - self.near) * ease(if loudest > self.near { 0.008 } else { 0.250 }) + TINY;
        const CEILING: f32 = 0.30;
        let guard = (CEILING / self.near.sqrt().max(CEILING)).powf(0.8);
        let guard = self.guard + (guard - self.guard) * ease(0.006);

        let (from, to) = (self.ride * self.guard * self.volume, ride * guard * volume);
        let step = (to - from) / n as f32;
        // The soft clip sits after the volume's share of the gain, so quiet listening stays clean.
        for (ear, out) in [left, right].into_iter().enumerate() {
            let mut gain = from;
            for (y, x) in out.iter_mut().zip(&ears[ear]) {
                gain += step;
                *y = 0.97 * (self.rumble[ear].run(*x) * gain / 0.97).tanh();
            }
        }
        (self.ride, self.guard, self.volume) = (ride, guard, volume);
    }
}
