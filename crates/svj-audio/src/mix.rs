//! Two ways to hear the car: the listener in `space`, and the plain microphone that
//! `tools/check_audio.py` compares with recordings. The microphone never changes with the listener.
use crate::dsp::*;
use crate::space::{Feed, Space};
use svj_core::glam::Vec3;
use svj_core::{hardpoints as hp, ControlState};

/// Tips left and right, engine bay, intake mouths left and right.
const SOURCES: usize = 5;
const MAX_DELAY_S: f32 = 0.12;
const SOUND: f32 = 343.0;
const EAR: f32 = 0.09;

fn source_positions() -> [Vec3; SOURCES] {
    let tip = hp::TAILPIPE_L;
    [
        tip,
        hp::mirror(tip, -1.0),
        Vec3::new(0.0, 0.80, -1.05),
        Vec3::new(0.90, 0.72, -0.70),
        Vec3::new(-0.90, 0.72, -0.70),
    ]
}

#[derive(Clone, Copy, Default)]
struct Tap {
    delay: f32,
    gain: f32,
    /// Low-pass coefficient.
    tone: f32,
}

impl Tap {
    fn towards(&mut self, goal: Tap, k: f32) {
        self.delay += (goal.delay - self.delay) * k;
        self.gain += (goal.gain - self.gain) * k;
        self.tone += (goal.tone - self.tone) * k;
    }
}

/// One sample of every source.
struct Sources {
    tail: [f32; 2],
    intake: [f32; 2],
    bay: f32,
    tunnel: f32,
}

pub enum Mix {
    Listener(Box<Space>),
    Microphone(Box<Microphone>),
}

impl Mix {
    pub fn listener(rate: f32) -> Self {
        Self::Listener(Box::new(Space::new(rate)))
    }
    pub fn microphone(rate: f32) -> Self {
        Self::Microphone(Box::new(Microphone::new(rate)))
    }
    /// At most `space::bands::BLOCK` samples.
    pub fn render(&mut self, feed: &Feed, c: &ControlState, left: &mut [f32], right: &mut [f32]) {
        match self {
            Self::Listener(space) => space.render(feed, c, left, right),
            Self::Microphone(mic) => {
                mic.place(c);
                for (i, (l, r)) in left.iter_mut().zip(right).enumerate() {
                    let s = Sources {
                        tail: feed.tail.map(|x| x[i]),
                        intake: feed.intake.map(|x| x[i]),
                        bay: feed.bay[i],
                        tunnel: feed.tunnel[i],
                    };
                    (*l, *r) = mic.step(&s, c);
                }
            }
        }
    }
}

/// A stereo pair with a floor bounce, a little room and a recorder that rides the gain.
pub struct Microphone {
    rate: f32,
    lines: [Delay; SOURCES],
    /// [source][ear][direct, floor]
    taps: [[[Tap; 2]; 2]; SOURCES],
    goals: [[[Tap; 2]; 2]; SOURCES],
    filters: [[[OnePole; 2]; 2]; SOURCES],
    floor_low: [OnePole; 2],
    placed: bool,
    room: Room,
    cabin: f32,
    cabin_low: [OnePole; 4],
    cabin_modes: [[Biquad; 4]; 2],
    glass: [OnePole; 2],
    rumble: [Biquad; 2],
    level: f32,
    gain: f32,
    volume: f32,
}

impl Microphone {
    fn new(rate: f32) -> Self {
        let cabin = |offset: f32| {
            [(58.0, 3.0, 5.0), (112.0, 3.5, 5.0), (171.0, 3.0, 4.0), (263.0, 2.5, 3.0)]
                .map(|(f, q, db)| Biquad::peak(f * offset, q, db, rate))
        };
        Self {
            rate,
            lines: core::array::from_fn(|_| Delay::new((MAX_DELAY_S * rate) as usize + 8)),
            taps: Default::default(),
            goals: Default::default(),
            filters: Default::default(),
            floor_low: Default::default(),
            placed: false,
            room: Room::new(rate, 0.55),
            cabin: 0.0,
            cabin_low: Default::default(),
            cabin_modes: [cabin(1.0), cabin(1.045)],
            glass: Default::default(),
            rumble: [Biquad::high(24.0, 0.707, rate); 2],
            level: 0.0,
            gain: 1.0,
            volume: 0.0,
        }
    }

    /// Recompute the geometry for this block.
    fn place(&mut self, c: &ControlState) {
        let pos = Vec3::from(c.listener_pos);
        let forward = Vec3::from(c.listener_forward).normalize_or(Vec3::Z);
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::NEG_X);
        let open = c.engine_deck[0].max(0.8 * c.xray[0]).clamp(0.0, 1.0);
        for (s, at) in source_positions().into_iter().enumerate() {
            for ear in 0..2 {
                let side = if ear == 0 { -1.0 } else { 1.0 };
                let head = pos + right * (EAR * side);
                for (bounce, mirror) in [1.0, -1.0].into_iter().enumerate() {
                    let from = Vec3::new(at.x, at.y * mirror, at.z);
                    let way = head - from;
                    let distance = way.length().max(0.35);
                    let dir = way / distance;
                    let (mut gain, mut hz) = match s {
                        0 | 1 => {
                            // Tips fire backwards; ahead of them the body casts a shadow.
                            let behind = 0.5 - 0.5 * dir.z;
                            (lerp(0.30, 1.0, behind), lerp(1300.0, 15_000.0, behind * behind))
                        }
                        2 => (lerp(0.30, 1.0, open), lerp(2600.0, 13_000.0, open)),
                        _ => {
                            let outward = 0.5 + 0.5 * dir.x * at.x.signum();
                            (lerp(0.35, 0.9, outward) + 0.35 * open, lerp(1500.0, 7000.0, outward.max(open)))
                        }
                    };
                    let toward_ear = -dir.dot(right) * side;
                    gain *= (1.0 + 0.38 * toward_ear) * 2.6 / (distance + 0.35);
                    hz *= 1.0 + 0.5 * toward_ear.min(0.0);
                    if bounce == 1 {
                        gain *= 0.50;
                        hz *= 0.6;
                    }
                    let air = 1.0 / (1.0 + distance * 0.012);
                    self.goals[s][ear][bounce] = Tap {
                        delay: (distance / SOUND * self.rate).min(MAX_DELAY_S * self.rate),
                        gain,
                        tone: corner((hz * air).clamp(300.0, 20_000.0), self.rate),
                    };
                }
            }
        }
        if !self.placed {
            self.taps = self.goals;
            self.cabin = c.in_cabin[0];
            self.placed = true;
        }
    }

    fn step(&mut self, s: &Sources, c: &ControlState) -> (f32, f32) {
        let k = 1.0 / (0.045 * self.rate);
        self.cabin += (c.in_cabin[0].clamp(0.0, 1.0) - self.cabin) * k;
        for (line, x) in self.lines.iter_mut().zip([s.tail[0], s.tail[1], s.bay, s.intake[0], s.intake[1]]) {
            line.push(x);
        }
        let mut ears = [0.0f32; 2];
        let mut floor = [0.0f32; 2];
        for source in 0..SOURCES {
            for (ear, sum) in ears.iter_mut().enumerate() {
                for bounce in 0..2 {
                    let tap = &mut self.taps[source][ear][bounce];
                    tap.towards(self.goals[source][ear][bounce], k);
                    let x = self.lines[source].read(tap.delay) * tap.gain;
                    let x = self.filters[source][ear][bounce].low(x, tap.tone);
                    *sum += x;
                    floor[ear] += if bounce == 1 { x } else { 0.0 };
                }
            }
        }
        // A hard floor returns long waves whole; short ones scatter.
        let k_floor = corner(120.0, self.rate);
        for ear in 0..2 {
            ears[ear] += 0.9 * self.floor_low[ear].low(floor[ear], k_floor);
        }
        let (wet_l, wet_r) = self.room.run(ears[0] * 0.5, ears[1] * 0.5);
        ears[0] += wet_l * 0.10;
        ears[1] += wet_r * 0.10;

        if self.cabin > 1e-3 {
            // Through the bulkhead: intake roar and structure, with the pipes as a low bed.
            let intake = self.cabin_low[0].low(s.intake[0] + s.intake[1], 0.26);
            let block = self.cabin_low[1].low(s.bay, 0.18);
            for ear in 0..2 {
                let pipes = self.cabin_low[2 + ear].low(0.7 * s.tail[ear] + 0.3 * s.tail[1 - ear], 0.085);
                let mut inside = 3.3 * intake + 0.9 * block + 1.1 * pipes + 1.6 * s.tunnel;
                for mode in &mut self.cabin_modes[ear] {
                    inside = mode.run(inside);
                }
                let outside = self.glass[ear].low(ears[ear], 0.09) * 0.35;
                ears[ear] = lerp(ears[ear], inside + outside, self.cabin);
            }
        }

        // Recording chain: rumble filter, slow gain riding, soft clip.
        for (x, filter) in ears.iter_mut().zip(&mut self.rumble) {
            *x = filter.run(*x);
        }
        let power = 0.5 * (ears[0] * ears[0] + ears[1] * ears[1]);
        let seconds = if power > self.level { 0.090 } else { 0.350 };
        self.level += (power - self.level) / (seconds * self.rate) + TINY;
        const TARGET: f32 = 0.43;
        const KEEP: f32 = 0.33;
        let wanted = (self.level.sqrt() / TARGET).max(0.0015).powf(KEEP - 1.0);
        self.gain += (wanted - self.gain) / (0.050 * self.rate);
        self.volume += (c.master_volume[0].clamp(0.0, 1.0) - self.volume) * k;
        let finish = |x: f32| 0.97 * (x * self.gain / 0.97).tanh() * self.volume;
        (finish(ears[0]), finish(ears[1]))
    }
}
