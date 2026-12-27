//! Late sound: what is left of the hall after the first echoes, and the small echo of the cabin.
use super::bands::{Bands, BLOCK};
use crate::dsp::{corner, lerp, Biquad, OnePole, TINY};

const LINES: usize = 32;
/// Samples at 48 kHz, 24 to 96 ms, spread evenly in log time. The order is the one, of 260 tried,
/// whose tail repeats itself least at either ear.
const LENGTHS: [u16; LINES] = [
    3547, 3769, 1689, 4201, 1959, 1537, 4017, 1891, 1169, 3199, 3657, 2123, 3063, 1249, 2311, 2505, 3353, 1367, 4419, 1151,
    2825, 1399, 1297, 2195, 4595, 2915, 2419, 1783, 2695, 1463, 1651, 2015,
];

struct Ring {
    buf: Vec<f32>,
    at: usize,
}

impl Ring {
    fn new(max: usize) -> Self {
        Self { buf: vec![0.0; (max + BLOCK + 4).next_power_of_two()], at: 0 }
    }
    fn write(&mut self, block: &[f32]) {
        let mask = self.buf.len() - 1;
        for &x in block {
            self.buf[self.at] = x;
            self.at = (self.at + 1) & mask;
        }
    }
    /// The next block of a loop of `delay` samples, which is at least one block long.
    fn read(&self, delay: usize, out: &mut [f32]) {
        let mask = self.buf.len() - 1;
        let first = self.at.wrapping_sub(delay);
        for (i, y) in out.iter_mut().enumerate() {
            *y = self.buf[first.wrapping_add(i) & mask];
        }
    }
}

/// All-pass delay: smears a click without colouring it.
pub struct Diffuser {
    buf: Vec<f32>,
    at: usize,
    g: f32,
}

impl Diffuser {
    pub fn new(seconds: f32, g: f32, rate: f32) -> Self {
        Self { buf: vec![0.0; (seconds * rate) as usize | 1], at: 0, g }
    }
    pub fn run(&mut self, block: &mut [f32]) {
        for x in block {
            let old = self.buf[self.at];
            let v = *x + self.g * old + TINY;
            self.buf[self.at] = v;
            self.at = if self.at + 1 == self.buf.len() { 0 } else { self.at + 1 };
            *x = old - self.g * v;
        }
    }
}

struct Line {
    ring: Ring,
    length: usize,
    /// Gain per pass in the bass, the mids and the treble.
    gain: [f32; 3],
    low: OnePole,
    mid: OnePole,
}

/// Feedback delay network: 32 lines, 1.7 s of delay in all, mixed by a Hadamard matrix.
pub struct Late {
    lines: Vec<Line>,
    k: [f32; 2],
    wait: [Ring; 2],
    diffusers: [Vec<Diffuser>; 2],
    side: OnePole,
    centre: OnePole,
    k_ears: f32,
    /// Samples before the first late sound.
    pause: usize,
}

/// One block for two ears.
pub type Wet = [[f32; BLOCK]; 2];

impl Late {
    /// Energy one ear gets from a unit impulse on one feed.
    pub fn energy(decay: Bands) -> Bands {
        decay.map(|t| {
            let lost = (0..LINES).map(|i| 1.0 - 10f32.powf(-6.0 * Self::length(i) / t)).sum::<f32>() / LINES as f32;
            // Half the lines take a feed, at 1 / LINES of its power each; all are heard at the same share.
            0.5 / (LINES as f32 * lost)
        })
    }

    /// Seconds.
    fn length(i: usize) -> f32 {
        LENGTHS[i] as f32 / 48_000.0
    }

    pub fn new(rate: f32, decay: Bands) -> Self {
        let lines = (0..LINES)
            .map(|i| {
                let length = Self::length(i);
                // Two poles per line follow the hall's decay within a few percent up to 8 kHz with
                // these plateaus and corners (least squares over 50 Hz to 12 kHz).
                let gain = [1.05 * decay.0[0], 0.91 * decay.0[3], 0.64 * decay.0[7]].map(|t| 10f32.powf(-3.0 * length / t));
                Line {
                    ring: Ring::new((length * rate) as usize + 16),
                    length: (length * rate).round() as usize,
                    gain,
                    low: OnePole::default(),
                    mid: OnePole::default(),
                }
            })
            .collect();
        let chain = |ms: [f32; 4]| ms.into_iter().map(|m| Diffuser::new(m * 1e-3, 0.62, rate)).collect::<Vec<_>>();
        Self {
            lines,
            k: [corner(324.0, rate), corner(7000.0, rate)],
            wait: core::array::from_fn(|_| Ring::new((0.03 * rate) as usize)),
            diffusers: [chain([4.31, 7.73, 12.9, 20.3]), chain([5.17, 8.81, 14.7, 18.1])],
            side: OnePole::default(),
            centre: OnePole::default(),
            // Between two ears a diffuse field agrees below 200 Hz and is unrelated above 1 kHz.
            k_ears: corner(500.0, rate),
            pause: (0.012 * rate) as usize,
        }
    }

    /// `feeds`: exhaust and engine, already scaled. Overwrites `wet` with the two ears.
    /// `headphones` 1 gives the ears a head between them, 0 leaves two independent channels.
    pub fn run(&mut self, feeds: &mut Wet, n: usize, headphones: f32, wet: &mut Wet) {
        for ((feed, wait), chain) in feeds.iter_mut().zip(&mut self.wait).zip(&mut self.diffusers) {
            let feed = &mut feed[..n];
            wait.write(feed);
            wait.read(self.pause + n, feed);
            for d in chain {
                d.run(feed);
            }
        }

        let mut v = [[0.0f32; BLOCK]; LINES];
        for (line, v) in self.lines.iter_mut().zip(&mut v) {
            let v = &mut v[..n];
            line.ring.read(line.length, v);
            let [low, mid, high] = line.gain;
            for x in v {
                let l = line.low.low(*x, self.k[0]);
                let m = line.mid.low(*x, self.k[1]);
                *x = low * l + mid * (m - l) + high * (*x - m);
            }
        }

        // Half the lines make what both ears share, the other half what sets them apart.
        let ear = 1.0 / (LINES as f32).sqrt();
        let (centre, side) = wet.split_at_mut(1);
        let (centre, side) = (&mut centre[0][..n], &mut side[0][..n]);
        centre.fill(0.0);
        side.fill(0.0);
        for (i, v) in v.iter().enumerate() {
            let sign = if (i * 7 + (i >> 2) * 3) & 4 == 0 { ear } else { -ear };
            let part = if i & 2 == 0 { &mut *centre } else { &mut *side };
            for (y, x) in part.iter_mut().zip(&v[..n]) {
                *y += sign * x;
            }
        }
        for (m, s) in centre.iter_mut().zip(side.iter_mut()) {
            let apart = self.side.high(*s, self.k_ears);
            let joined = *m + (core::f32::consts::SQRT_2 - 1.0) * self.centre.low(*m, self.k_ears);
            let (mid, wide) = (lerp(*m, joined, headphones), lerp(*s, apart, headphones));
            (*m, *s) = (mid + wide, mid - wide);
        }

        // Hadamard by butterflies, one whole block at a time.
        let mut half = LINES / 2;
        while half > 0 {
            for group in v.chunks_exact_mut(2 * half) {
                let (a, b) = group.split_at_mut(half);
                for (a, b) in a.iter_mut().zip(b) {
                    for (x, y) in a[..n].iter_mut().zip(&mut b[..n]) {
                        (*x, *y) = (*x + *y, *x - *y);
                    }
                }
            }
            half /= 2;
        }
        let spread = 1.0 / (LINES as f32).sqrt();
        for (i, (line, v)) in self.lines.iter_mut().zip(&mut v).enumerate() {
            let sign = if (i * 5 + (i >> 3)) & 2 == 0 { spread } else { -spread };
            for (x, f) in v[..n].iter_mut().zip(&feeds[i & 1][..n]) {
                *x = *x * spread + f * sign;
            }
            line.ring.write(&v[..n]);
        }
    }
}

/// Inside the tub: two metres of leather, carbon and glass. Gone in less than a tenth of a second.
pub struct Cabin {
    /// Seats, dash and roof break every wave up before it goes round.
    thicken: [[Diffuser; 2]; 2],
    lines: [Ring; 8],
    length: [usize; 8],
    gain: [f32; 8],
    damp: [OnePole; 8],
    k: f32,
    modes: [[Biquad; 3]; 2],
}

impl Cabin {
    pub fn new(rate: f32) -> Self {
        const MS: [f32; 8] = [3.07, 3.71, 4.33, 5.03, 5.87, 6.61, 7.69, 8.87];
        const T60: f32 = 0.075;
        // First modes along the tub, across it and from floor to roof. The driver sits near one
        // side, where the cross mode is strong and reaches the two ears unequally.
        let modes = |along: f32, across: f32, up: f32| {
            [(98.0, 2.2, along), (131.0, 2.6, across), (176.0, 2.6, up)].map(|(hz, q, db)| Biquad::peak(hz, q, db, rate))
        };
        Self {
            thicken: [[1.13, 0.71], [1.37, 0.59]].map(|ear| ear.map(|ms| Diffuser::new(ms * 1e-3, 0.6, rate))),
            lines: MS.map(|m| Ring::new((m * 1e-3 * rate) as usize)),
            length: MS.map(|m| (m * 1e-3 * rate) as usize),
            gain: MS.map(|m| 10f32.powf(-3.0 * m * 1e-3 / T60)),
            damp: Default::default(),
            k: corner(4000.0, rate),
            modes: [modes(2.5, 3.0, 2.5), modes(2.5, 2.0, 2.5)],
        }
    }

    /// Adds modes and echo to what reaches the ears inside.
    pub fn run(&mut self, ears: &mut Wet, n: usize) {
        let mut thick = *ears;
        for (ear, chain) in thick.iter_mut().zip(&mut self.thicken) {
            for d in chain {
                d.run(&mut ear[..n]);
            }
        }
        for i in 0..n {
            let mut v = [0.0f32; 8];
            for k in 0..8 {
                let ring = &self.lines[k];
                let old = ring.buf[ring.at.wrapping_sub(self.length[k]) & (ring.buf.len() - 1)];
                v[k] = self.damp[k].low(old, self.k) * self.gain[k];
            }
            let shared = v.iter().sum::<f32>() * 0.25;
            for (k, line) in self.lines.iter_mut().enumerate() {
                line.write(&[v[k] - shared + 0.35 * thick[k & 1][i]]);
            }
            ears[0][i] += 0.5 * (v[0] - v[3] + v[4] - v[7]);
            ears[1][i] += 0.5 * (v[1] - v[2] + v[5] - v[6]);
        }
        for (ear, modes) in ears.iter_mut().zip(&mut self.modes) {
            for x in &mut ear[..n] {
                for m in modes.iter_mut() {
                    *x = m.run(*x);
                }
            }
        }
    }
}
