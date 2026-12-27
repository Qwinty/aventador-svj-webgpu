//! What a head does to a sound from a given direction and distance.
//!
//! Level: the exact solution for a rigid sphere with a point source (Duda & Martens 1998), solved
//! here at start-up. Time: the shortest way round that sphere (Woodworth). Pinna: a rear shadow, the
//! directional bands of Blauert and two notches that climb with elevation. Shoulders: one echo from
//! above, a shadow from below. Cues are relative to a diffuse field, because headphones already
//! bring the direction-independent resonance of the ear.
use super::bands::{Bands, BANDS, CENTRES};
use crate::dsp::{lerp, smoothstep};
use core::f32::consts::{PI, TAU};
use std::sync::OnceLock;
use svj_core::glam::Vec3;

pub const SOUND: f32 = 343.0;
pub const RADIUS: f32 = 0.0875;
/// Ears sit a little behind the widest point of the head and below its centre line.
const EAR_AZIMUTH_DEG: f32 = 100.0;
const EAR_DROP: f32 = 0.10;

const ANGLES: usize = 33;
const NEAR: usize = 8;
/// Head radius over source distance, at the last row of the table.
const NEAREST: f32 = 0.35;
const GRID: usize = 17;

/// Listener axes in car space.
#[derive(Clone, Copy)]
pub struct Frame {
    pub right: Vec3,
    pub up: Vec3,
    pub front: Vec3,
}

impl Frame {
    pub fn looking(forward: Vec3) -> Self {
        let front = forward.normalize_or(Vec3::Z);
        // Straight down, the top camera holds the car's nose to the left of the image.
        let right = front.cross(Vec3::Y);
        let right = if right.length_squared() > 1e-4 { right.normalize() } else { Vec3::NEG_Z * -front.y.signum() };
        Self { right, up: right.cross(front), front }
    }
    /// (right, up, front) components.
    pub fn local(&self, v: Vec3) -> Vec3 {
        Vec3::new(v.dot(self.right), v.dot(self.up), v.dot(self.front))
    }
}

const FAR_SIDE: Bands = Bands([1.0, 1.0, 1.0, 0.92, 0.82, 0.68, 0.45, 0.40]);

#[derive(Clone, Copy, Default)]
pub struct Notch {
    pub hz: f32,
    /// Linear gain at the centre.
    pub floor: f32,
}

/// One ear's view of one arriving wave.
#[derive(Clone, Copy, Default)]
pub struct Cue {
    pub gain: Bands,
    /// Seconds after the wave would pass the centre of the head; negative on the near side.
    pub lag: f32,
}

pub struct Head {
    /// [nearness][angle]: |pressure at the ear| over |free field at the centre|.
    sphere: Vec<[Bands; ANGLES]>,
    /// [up][front]
    pinna: Vec<[Bands; GRID]>,
}

impl Head {
    /// The tables are the same for every listener and take a moment to solve.
    pub fn shared() -> &'static Self {
        static HEAD: OnceLock<Head> = OnceLock::new();
        HEAD.get_or_init(Self::new)
    }

    fn new() -> Self {
        let sphere = (0..NEAR)
            .map(|n| {
                let nearness = (n as f32 / (NEAR - 1) as f32 * NEAREST).max(0.004);
                // Averaged over about an octave: a real head has no sharp interference lobes.
                let level = CENTRES.0.map(|hz| [0.75, 0.9, 1.05, 1.25].map(|k| sphere(hz * k, 1.0 / nearness)));
                core::array::from_fn(|a| Bands::from_fn(|b| (level[b].iter().map(|row| row[a] * row[a]).sum::<f32>() / 4.0).sqrt()))
            })
            .map(soften_bright_spot)
            .collect();
        let pinna = (0..GRID)
            .map(|u| core::array::from_fn(|f| pinna(grid(u), grid(f))))
            .collect();
        Self { sphere, pinna }
    }

    /// `toward`: unit vector to the source in head axes. `ear`: 0 left, 1 right.
    pub fn hear(&self, toward: Vec3, distance: f32, ear: usize) -> Cue {
        let side = ear as f32 * 2.0 - 1.0;
        let (s, c) = EAR_AZIMUTH_DEG.to_radians().sin_cos();
        let axis = Vec3::new(side * s, -EAR_DROP, c).normalize();
        let angle = toward.dot(axis).clamp(-1.0, 1.0).acos();
        let r = distance.max(RADIUS / NEAREST);

        let (n, nt) = cell(RADIUS / r / NEAREST, NEAR);
        let (a, at) = cell(angle / PI, ANGLES);
        let row = |n: usize| self.sphere[n][a].lerp(self.sphere[n][a + 1], at);
        let level = row(n).lerp(row(n + 1), nt);

        let (u, ut) = cell(0.5 + 0.5 * toward.y, GRID);
        let (f, ft) = cell(0.5 + 0.5 * toward.z, GRID);
        let row = |u: usize| self.pinna[u][f].lerp(self.pinna[u][f + 1], ft);
        let shape = row(u).lerp(row(u + 1), ut);

        // In sight of the ear the wave arrives straight, past the horizon it creeps along the head.
        let horizon = (RADIUS / r).acos();
        let path = if angle < horizon {
            (r * r + RADIUS * RADIUS - 2.0 * r * RADIUS * angle.cos()).sqrt()
        } else {
            (r * r - RADIUS * RADIUS).sqrt() + RADIUS * (angle - horizon)
        };
        // Hair, cheek and the far pinna deepen the shadow that a bare sphere casts.
        let away = (-toward.x * side).max(0.0);
        let flank = Bands::ONE.lerp(FAR_SIDE, away * away);
        Cue { gain: level * shape * flank, lag: (path - r) / SOUND }
    }

    /// Concha notches for a direction; the ear nearer to the source hears them better.
    pub fn notches(toward: Vec3, ear: usize) -> [Notch; 2] {
        let side = ear as f32 * 2.0 - 1.0;
        let near = 0.5 + 0.5 * toward.x * side;
        // About 6 kHz from 45° below, 7.7 kHz level and 10.5 kHz from 45° above; gone overhead.
        let hz = 7700.0 * (0.44 * toward.y).exp() * lerp(1.0, 1.08, smoothstep(0.0, -1.0, toward.z));
        let depth = (1.0 - smoothstep(0.55, 0.97, toward.y)) * lerp(0.45, 1.0, near) * lerp(0.6, 1.0, smoothstep(-0.7, 0.5, toward.z));
        let db = |v: f32| 10f32.powf(-v * depth / 20.0);
        [Notch { hz, floor: db(14.0) }, Notch { hz: (hz * 1.42).min(16_000.0), floor: db(9.0) }]
    }

    /// Echo off the shoulders: (extra delay in seconds, amplitude) for a source at sine-elevation
    /// `rise` above the horizon.
    pub fn shoulder(rise: f32) -> (f32, f32) {
        (2.0 * 0.19 * rise.max(0.0) / SOUND, 0.30 * smoothstep(0.04, 0.45, rise))
    }
    /// The echo comes from an area some 20 cm wide, which only returns short waves.
    pub const SHOULDER: Bands = Bands([0.0, 0.0, 0.25, 0.7, 1.0, 1.0, 0.8, 0.6]);
}

fn grid(i: usize) -> f32 {
    i as f32 / (GRID - 1) as f32 * 2.0 - 1.0
}

fn cell(unit: f32, points: usize) -> (usize, f32) {
    let x = unit.clamp(0.0, 1.0) * (points - 1) as f32;
    let i = (x as usize).min(points - 2);
    (i, x - i as f32)
}

/// A sphere focuses sound at the point facing away from the source. A head with hair, a jaw and a
/// neck does not, so behind the deepest shadow most of that rise is taken out.
fn soften_bright_spot(mut row: [Bands; ANGLES]) -> [Bands; ANGLES] {
    for b in 2..BANDS {
        let mut least = f32::MAX;
        for angle in row.iter_mut() {
            least = least.min(angle.0[b]);
            angle.0[b] = lerp(least, angle.0[b], 0.15);
        }
    }
    row
}

/// Directional part of the outer ear and the torso shadow, for components up and front.
fn pinna(up: f32, front: f32) -> Bands {
    let (ahead, behind) = (front.max(0.0), (-front).max(0.0));
    let (above, below) = (up.max(0.0), (-up).max(0.0));
    let db = [
        0.0,
        0.0,
        1.5 * ahead - 1.0 * behind,
        -2.5 * ahead + 4.5 * behind - 1.0 * below,
        0.5 * ahead - 1.0 * behind + 0.5 * above - 2.5 * below,
        4.0 * ahead - 6.0 * behind - 1.0 * above - 4.0 * below,
        2.0 * ahead - 8.0 * behind + 4.0 * above - 4.5 * below,
        1.5 * ahead - 9.0 * behind + 2.0 * above - 5.0 * below,
    ];
    Bands(db.map(|v| 10f32.powf(v / 20.0)))
}

/// Pressure magnitude on a rigid sphere, relative to the free field at its centre.
/// One value per angle between ear and source, evenly from 0 to pi; `rho` source distance in radii.
fn sphere(hz: f32, rho: f32) -> [f32; ANGLES] {
    #[derive(Clone, Copy)]
    struct C(f64, f64);
    impl C {
        fn mul(self, o: C) -> C {
            C(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
        }
        fn div(self, o: C) -> C {
            let d = o.0 * o.0 + o.1 * o.1;
            C((self.0 * o.0 + self.1 * o.1) / d, (self.1 * o.0 - self.0 * o.1) / d)
        }
        fn add(self, o: C) -> C {
            C(self.0 + o.0, self.1 + o.1)
        }
        fn scale(self, k: f64) -> C {
            C(self.0 * k, self.1 * k)
        }
        fn abs(self) -> f64 {
            self.0.hypot(self.1)
        }
    }
    let x: [f64; ANGLES] = core::array::from_fn(|a| (core::f64::consts::PI * a as f64 / (ANGLES - 1) as f64).cos());
    let mu = (TAU * hz * RADIUS / SOUND) as f64;
    let rho = rho as f64;
    // Scaled spherical Hankel functions at the source (r) and on the surface (a), by recurrence.
    let (zr, za) = (C(0.0, -1.0 / (mu * rho)), C(0.0, -1.0 / mu));
    let one = C(1.0, 0.0);
    let (mut qr2, mut qr1) = (zr, zr.mul(one.add(zr.scale(-1.0))));
    let (mut qa2, mut qa1) = (za, za.mul(one.add(za.scale(-1.0))));
    let (mut p2, mut p1) = ([1.0; ANGLES], x);
    let inner = za.mul(za).scale(2.0).add(za.scale(-2.0)).add(one);
    let first = zr.div(za.mul(za.add(C(-1.0, 0.0))));
    let second = zr.mul(zr.add(C(-1.0, 0.0))).scale(3.0).div(za.mul(inner));
    let mut sum = x.map(|x| first.add(second.scale(x)));
    let mut small = 0;
    for m in 2..200 {
        let m = m as f64;
        let qr = zr.scale(1.0 - 2.0 * m).mul(qr1).add(qr2);
        let qa = za.scale(1.0 - 2.0 * m).mul(qa1).add(qa2);
        let radial = qr.scale(2.0 * m + 1.0).div(za.mul(qa).scale(m + 1.0).add(qa1.scale(-1.0)));
        // No Legendre polynomial exceeds 1, so the radial part alone bounds the term at every angle.
        let least = sum.iter().fold(f64::MAX, |l, s| l.min(s.abs()));
        small = if radial.abs() < 1e-7 * least { small + 1 } else { 0 };
        for a in 0..ANGLES {
            let p = ((2.0 * m - 1.0) * x[a] * p1[a] - (m - 1.0) * p2[a]) / m;
            sum[a] = sum[a].add(radial.scale(p));
            (p2[a], p1[a]) = (p1[a], p);
        }
        if small == 3 {
            break;
        }
        (qr2, qr1, qa2, qa1) = (qr1, qr, qa1, qa);
    }
    sum.map(|s| (s.abs() * rho / mu) as f32)
}
