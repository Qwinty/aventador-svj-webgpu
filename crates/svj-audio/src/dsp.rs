//! Small DSP parts. Everything allocates in `new` only.
use core::f32::consts::{PI, TAU};

/// Added to recursive filters: wasm has no flush-to-zero, and denormals stall the audio thread.
pub const TINY: f32 = 1e-18;

/// Deterministic noise.
#[derive(Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// 0..1
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 * (1.0 / 16_777_216.0)
    }
    /// White, uniform in −1..1.
    pub fn white(&mut self) -> f32 {
        self.next() as i32 as f32 * (1.0 / 2_147_483_648.0)
    }
    /// Roughly normal, unit variance, bounded to ±3.
    pub fn normal(&mut self) -> f32 {
        self.white() + self.white() + self.white()
    }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Piecewise-linear curve through (x, y) points with ascending x, clamped at the ends.
pub fn curve(points: &[(f32, f32)], x: f32) -> f32 {
    if x <= points[0].0 {
        return points[0].1;
    }
    for w in points.windows(2) {
        if x < w[1].0 {
            return lerp(w[0].1, w[1].1, (x - w[0].0) / (w[1].0 - w[0].0));
        }
    }
    points[points.len() - 1].1
}

/// One-pole coefficient for a time constant in seconds.
pub fn tau(seconds: f32, rate: f32) -> f32 {
    1.0 - (-1.0 / (seconds * rate)).exp()
}

/// One-pole low-pass coefficient for a corner in Hz.
pub fn corner(hz: f32, rate: f32) -> f32 {
    1.0 - (-TAU * hz / rate).exp()
}

#[derive(Clone, Copy, Default)]
pub struct OnePole(pub f32);

impl OnePole {
    pub fn low(&mut self, x: f32, a: f32) -> f32 {
        self.0 += a * (x - self.0) + TINY;
        self.0
    }
    pub fn high(&mut self, x: f32, a: f32) -> f32 {
        x - self.low(x, a)
    }
}

/// Delay line with linear interpolation.
pub struct Delay {
    buf: Vec<f32>,
    write: usize,
}

impl Delay {
    pub fn new(max_samples: usize) -> Self {
        Self { buf: vec![0.0; (max_samples + 4).next_power_of_two()], write: 0 }
    }
    pub fn push(&mut self, x: f32) {
        self.write = (self.write + 1) & (self.buf.len() - 1);
        self.buf[self.write] = x;
    }
    /// `samples` ≥ 0 behind the newest value.
    pub fn read(&self, samples: f32) -> f32 {
        let mask = self.buf.len() - 1;
        let whole = samples as usize;
        let frac = samples - whole as f32;
        let i = self.write.wrapping_sub(whole);
        let (a, b) = (self.buf[i & mask], self.buf[i.wrapping_sub(1) & mask]);
        a + (b - a) * frac
    }
}

/// Many short paths at once: spreads a pulse in time and leaves its spectrum alone.
pub struct Scatter {
    lines: [Delay; 4],
    length: [f32; 4],
    gain: f32,
}

impl Scatter {
    pub fn new(milliseconds: [f32; 4], gain: f32, rate: f32) -> Self {
        let length = milliseconds.map(|ms| ms * 1e-3 * rate);
        Self { lines: length.map(|l| Delay::new(l as usize + 2)), length, gain }
    }
    pub fn run(&mut self, mut x: f32) -> f32 {
        for (line, length) in self.lines.iter_mut().zip(self.length) {
            let late = line.read(length - 1.0);
            let kept = x + self.gain * late;
            line.push(kept + TINY);
            x = late - self.gain * kept;
        }
        x
    }
}

/// Transposed direct form II biquad.
#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    fn from(b: [f32; 3], a: [f32; 3]) -> Self {
        let k = 1.0 / a[0];
        Self { b: b.map(|v| v * k), a: [a[1] * k, a[2] * k], z: [0.0; 2] }
    }
    fn angle(hz: f32, q: f32, rate: f32) -> (f32, f32) {
        let (s, c) = (TAU * hz / rate).sin_cos();
        (s / (2.0 * q), c)
    }
    /// Unit gain at the centre.
    pub fn band(hz: f32, q: f32, rate: f32) -> Self {
        let (al, c) = Self::angle(hz, q, rate);
        Self::from([al, 0.0, -al], [1.0 + al, -2.0 * c, 1.0 - al])
    }
    pub fn low(hz: f32, q: f32, rate: f32) -> Self {
        let (al, c) = Self::angle(hz, q, rate);
        Self::from([(1.0 - c) * 0.5, 1.0 - c, (1.0 - c) * 0.5], [1.0 + al, -2.0 * c, 1.0 - al])
    }
    pub fn high(hz: f32, q: f32, rate: f32) -> Self {
        let (al, c) = Self::angle(hz, q, rate);
        Self::from([(1.0 + c) * 0.5, -1.0 - c, (1.0 + c) * 0.5], [1.0 + al, -2.0 * c, 1.0 - al])
    }
    pub fn peak(hz: f32, q: f32, db: f32, rate: f32) -> Self {
        let (al, c) = Self::angle(hz, q, rate);
        let g = 10f32.powf(db / 40.0);
        Self::from([1.0 + al * g, -2.0 * c, 1.0 - al * g], [1.0 + al / g, -2.0 * c, 1.0 - al / g])
    }
    pub fn high_shelf(hz: f32, db: f32, rate: f32) -> Self {
        let (al, c) = Self::angle(hz, 0.707, rate);
        let g = 10f32.powf(db / 40.0);
        let r = 2.0 * g.sqrt() * al;
        let (p, m) = (g + 1.0, g - 1.0);
        Self::from(
            [g * (p + m * c + r), -2.0 * g * (m + p * c), g * (p + m * c - r)],
            [p - m * c + r, 2.0 * (m - p * c), p - m * c - r],
        )
    }
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1] + TINY;
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// Half-band low-pass for 2:1 decimation; call `run` with two consecutive input samples.
#[derive(Clone, Default)]
pub struct Halve {
    x: [f32; 16],
    i: usize,
}

impl Halve {
    /// Windowed-sinc taps at odd offsets ±1, ±3, ±5, ±7; the centre tap is 0.5.
    fn tap(k: usize) -> f32 {
        const T: [f32; 4] = [0.3082, -0.0826, 0.0287, -0.0063];
        T[k]
    }
    pub fn run(&mut self, a: f32, b: f32) -> f32 {
        self.x[self.i] = a;
        self.x[(self.i + 1) & 15] = b;
        self.i = (self.i + 2) & 15;
        // Newest sample is at i − 1; the centre sits 7 behind it.
        let at = |back: usize| self.x[(self.i + 31 - back) & 15];
        let mut y = 0.5 * at(7);
        for k in 0..4 {
            let o = 2 * k + 1;
            y += Self::tap(k) * (at(7 - o) + at(7 + o));
        }
        y
    }
}

/// Schroeder-style diffuse field: eight damped delays mixed by a Householder matrix.
pub struct Room {
    lines: [Delay; 8],
    length: [f32; 8],
    gain: [f32; 8],
    damp: [OnePole; 8],
    a: f32,
}

impl Room {
    pub fn new(rate: f32, seconds: f32) -> Self {
        const MS: [f32; 8] = [13.7, 17.9, 23.3, 29.1, 34.7, 41.3, 47.9, 55.1];
        let length = MS.map(|m| m * 1e-3 * rate);
        Self {
            lines: length.map(|l| Delay::new(l as usize + 2)),
            length,
            gain: length.map(|l| 10f32.powf(-3.0 * l / (seconds * rate))),
            damp: Default::default(),
            a: corner(3800.0, rate),
        }
    }
    pub fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        let mut v = [0.0f32; 8];
        for i in 0..8 {
            v[i] = self.damp[i].low(self.lines[i].read(self.length[i]), self.a) * self.gain[i];
        }
        let s = v.iter().sum::<f32>() * 0.25;
        for i in 0..8 {
            self.lines[i].push(v[i] - s + if i & 1 == 0 { l } else { r });
        }
        (v[0] + v[2] - v[4] + v[6], v[1] - v[3] + v[5] + v[7])
    }
}


/// Two-pole ringing mode, excited by impulses; peak response to a unit impulse is about 1.
#[derive(Clone, Copy)]
pub struct Mode {
    c: f32,
    r2: f32,
    g: f32,
    y: [f32; 2],
}

impl Mode {
    pub fn new(hz: f32, decay_s: f32, rate: f32) -> Self {
        let r = (-1.0 / (decay_s * rate)).exp();
        let w = 2.0 * PI * hz / rate;
        Self { c: 2.0 * r * w.cos(), r2: r * r, g: w.sin(), y: [0.0; 2] }
    }
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.g * x + self.c * self.y[0] - self.r2 * self.y[1] + TINY;
        self.y = [y, self.y[0]];
        y
    }
}
