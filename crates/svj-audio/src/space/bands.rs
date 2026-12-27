//! Every propagation effect here (head shadow, diffraction round the body, absorption, beaming)
//! is a smooth gain over frequency. Splitting a source into eight complementary bands once, before
//! its delay line, turns each path into one interpolated read with eight gains: no filter state per
//! path, so nothing can click when a gain moves.
use super::quad::{self, Raw};
use crate::dsp::{corner, TINY};
use core::ops::{Add, Mul, Sub};

pub const BANDS: usize = 8;
/// Longest block the space renders at once.
pub const BLOCK: usize = 128;
/// Corners of the double poles, 1.3 times the frequency where two bands meet.
const EDGES: [f32; BANDS - 1] = [143.0, 377.0, 806.0, 1690.0, 3510.0, 6890.0, 13_000.0];
/// Where the gain of each band is evaluated.
pub const CENTRES: Bands = Bands([70.0, 180.0, 425.0, 900.0, 1870.0, 3780.0, 7280.0, 13_000.0]);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C, align(16))]
pub struct Bands(pub [f32; BANDS]);

impl Bands {
    pub const ZERO: Self = Self([0.0; BANDS]);
    pub const ONE: Self = Self([1.0; BANDS]);

    pub fn from_fn(f: impl FnMut(usize) -> f32) -> Self {
        Self(core::array::from_fn(f))
    }
    #[inline(always)]
    pub fn map(self, f: impl Fn(f32) -> f32) -> Self {
        Self(self.0.map(f))
    }
    #[inline(always)]
    pub fn lerp(self, to: Self, t: f32) -> Self {
        self + (to - self) * t
    }
    pub fn is_silent(&self) -> bool {
        self.0.iter().all(|v| v.abs() < 1e-7)
    }
    #[inline(always)]
    fn halves(&self) -> [Raw; 2] {
        let (low, high) = self.0.split_at(4);
        [quad::load(low.try_into().unwrap()), quad::load(high.try_into().unwrap())]
    }
}

macro_rules! lanewise {
    ($trait:ident $method:ident $op:tt) => {
        impl $trait for Bands {
            type Output = Self;
            #[inline(always)]
            fn $method(self, o: Self) -> Self {
                Self(core::array::from_fn(|i| self.0[i] $op o.0[i]))
            }
        }
    };
}
lanewise!(Add add +);
lanewise!(Sub sub -);
lanewise!(Mul mul *);

impl Mul<f32> for Bands {
    type Output = Self;
    #[inline(always)]
    fn mul(self, k: f32) -> Self {
        Self(self.0.map(|v| v * k))
    }
}

#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Four([f32; 4]);

/// A value at the start and at the end of a block.
#[derive(Clone, Copy)]
pub struct Ramp<T>(pub T, pub T);

/// Delay line of band-split samples.
pub struct BandLine {
    frames: Vec<Bands>,
    /// The same with neighbouring bands joined: half the memory traffic, enough for wall echoes.
    coarse: Vec<Four>,
    /// Index of the first frame of the current block.
    start: usize,
    next: usize,
    low: [Bands; 2],
    k: Bands,
}

impl BandLine {
    pub fn new(max_samples: usize, rate: f32) -> Self {
        let size = (max_samples + 2 * BLOCK).next_power_of_two();
        Self {
            // Three guard frames repeat the first ones, so four taps are always contiguous.
            frames: vec![Bands::ZERO; size + 3],
            coarse: vec![Four([0.0; 4]); size + 3],
            start: 0,
            next: 0,
            low: [Bands::ZERO; 2],
            k: Bands::from_fn(|b| EDGES.get(b).map_or(1.0, |&hz| corner(hz, rate))),
        }
    }
    fn size(&self) -> usize {
        self.frames.len() - 3
    }

    pub fn push(&mut self, block: &[f32]) {
        self.start = self.next;
        for &x in block {
            let input = Bands([x + TINY; BANDS]);
            self.low[0] = self.low[0] + (input - self.low[0]) * self.k;
            self.low[1] = self.low[1] + (self.low[0] - self.low[1]) * self.k;
            let l = self.low[1].0;
            // The last poles follow their input exactly, so the bands always add up to the input.
            let frame = Bands([l[0], l[1] - l[0], l[2] - l[1], l[3] - l[2], l[4] - l[3], l[5] - l[4], l[6] - l[5], l[7] - l[6]]);
            let joined = Four([l[1], l[3] - l[1], l[5] - l[3], l[7] - l[5]]);
            self.frames[self.next] = frame;
            self.coarse[self.next] = joined;
            if self.next < 3 {
                let guard = self.size() + self.next;
                self.frames[guard] = frame;
                self.coarse[guard] = joined;
            }
            self.next = (self.next + 1) & (self.size() - 1);
        }
    }

    /// The current block through `gain`, without delay.
    pub fn add_dry(&self, gain: Ramp<Bands>, out: &mut [f32]) {
        let mut g = Glide::new(gain, out.len());
        for (i, y) in out.iter_mut().enumerate() {
            let [low, high] = self.frames[(self.start + i) & (self.size() - 1)].halves();
            *y += g.weigh(low, high);
        }
    }

    /// Adds the line, `delay` samples late (at least 3) and weighted by `gain`, to `out`.
    pub fn add_to(&self, delay: Ramp<f32>, gain: Ramp<Bands>, out: &mut [f32]) {
        let mut g = Glide::new(gain, out.len());
        self.walk::<1>(delay, out, |first, w| {
            let taps: &[Bands; 4] = self.frames[first..first + 4].try_into().unwrap();
            let [t0, t1, t2, t3] = [taps[0].halves(), taps[1].halves(), taps[2].halves(), taps[3].halves()];
            g.weigh(cubic([t0[0], t1[0], t2[0], t3[0]], w), cubic([t0[1], t1[1], t2[1], t3[1]], w))
        });
    }

    /// `add_to` with four bands instead of eight.
    pub fn add_coarse(&self, delay: Ramp<f32>, gain: Ramp<Bands>, out: &mut [f32]) {
        let pairs = |g: Bands| core::array::from_fn::<f32, 4, _>(|i| 0.5 * (g.0[2 * i] + g.0[2 * i + 1]));
        let (from, to) = (pairs(gain.0), pairs(gain.1));
        let step = quad::load(&core::array::from_fn(|i| (to[i] - from[i]) / out.len() as f32));
        let mut g = quad::load(&from);
        self.walk::<4>(delay, out, |first, w| {
            let taps: &[Four; 4] = self.coarse[first..first + 4].try_into().unwrap();
            g = quad::add(g, step);
            quad::sum(quad::mul(cubic([quad::load(&taps[0].0), quad::load(&taps[1].0), quad::load(&taps[2].0), quad::load(&taps[3].0)], w), g))
        });
    }

    /// Calls `read` for every sample with the first of four neighbouring frames and their weights: a
    /// cubic Lagrange through the frames `delay` + 2, +1, 0 and −1 samples back. A moving delay is
    /// worked out anew every `HOLD` samples.
    #[inline(always)]
    fn walk<const HOLD: usize>(&self, delay: Ramp<f32>, out: &mut [f32], mut read: impl FnMut(usize, &[Raw; 4]) -> f32) {
        let mask = self.size() - 1;
        let bend = (delay.1 - delay.0) / out.len() as f32;
        let mut whole = delay.0 as usize;
        let mut x = delay.0 - whole as f32;
        let weights = |x: f32| {
            let (a, b, c) = (x + 1.0, x - 1.0, x - 2.0);
            [a * x * b * (1.0 / 6.0), a * x * c * -0.5, a * b * c * 0.5, x * b * c * (-1.0 / 6.0)].map(quad::splat)
        };
        let mut w = weights(x);
        for (i, y) in out.iter_mut().enumerate() {
            // A listener at rest keeps its weights.
            if bend != 0.0 && i % HOLD == 0 {
                x += bend * HOLD as f32;
                if x >= 1.0 {
                    (x, whole) = (x - 1.0, whole + 1);
                } else if x < 0.0 {
                    (x, whole) = (x + 1.0, whole - 1);
                }
                w = weights(x);
            }
            *y += read((self.start + i).wrapping_sub(whole + 2) & mask, &w);
        }
    }
}

#[inline(always)]
fn cubic(t: [Raw; 4], w: &[Raw; 4]) -> Raw {
    quad::add(quad::add(quad::mul(t[0], w[0]), quad::mul(t[1], w[1])), quad::add(quad::mul(t[2], w[2]), quad::mul(t[3], w[3])))
}

/// Eight gains moving in a straight line over a block.
struct Glide {
    now: [Raw; 2],
    step: [Raw; 2],
}

impl Glide {
    fn new(gain: Ramp<Bands>, samples: usize) -> Self {
        Self { now: gain.0.halves(), step: ((gain.1 - gain.0) * (1.0 / samples as f32)).halves() }
    }
    /// One step on, then the weighted sum of the bands.
    #[inline(always)]
    fn weigh(&mut self, low: Raw, high: Raw) -> f32 {
        self.now = [quad::add(self.now[0], self.step[0]), quad::add(self.now[1], self.step[1])];
        quad::sum(quad::add(quad::mul(low, self.now[0]), quad::mul(high, self.now[1])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_gains_return_the_input_delayed() {
        let mut line = BandLine::new(400, 48_000.0);
        let signal: Vec<f32> = (0..1024).map(|i| (i as f32 * 0.05).sin()).collect();
        let mut out = vec![0.0; 1024];
        for (x, y) in signal.chunks(BLOCK).zip(out.chunks_mut(BLOCK)) {
            line.push(x);
            line.add_to(Ramp(300.25, 300.25), Ramp(Bands::ONE, Bands::ONE), y);
        }
        for i in 400..1024 {
            let want = ((i as f32 - 300.25) * 0.05).sin();
            assert!((out[i] - want).abs() < 1e-3, "{i}: {} vs {want}", out[i]);
        }
    }
}
