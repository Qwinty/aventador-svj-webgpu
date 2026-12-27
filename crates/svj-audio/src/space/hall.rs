//! The studio hall: a concrete box 31 × 33 × 10 m with an epoxy floor and thin absorbers on the
//! walls and roof. They soak up mids and highs and leave the bass to bloom, as such halls do.
use super::bands::{Bands, BANDS, CENTRES};
use svj_core::glam::Vec3;

/// The car stands off centre, so no two walls answer at the same moment.
pub const LO: Vec3 = Vec3::new(-16.4, 0.0, -17.2);
pub const HI: Vec3 = Vec3::new(14.6, 10.0, 15.8);

/// Fraction of the power each surface keeps, per band.
const FLOOR: Bands = Bands([0.01, 0.01, 0.015, 0.02, 0.02, 0.025, 0.03, 0.04]);
const WALLS: Bands = Bands([0.17, 0.22, 0.36, 0.48, 0.54, 0.54, 0.54, 0.55]);
const ROOF: Bands = Bands([0.23, 0.30, 0.52, 0.68, 0.72, 0.70, 0.68, 0.66]);
/// Air, power per metre (ISO 9613-1, 20 °C, 50 %).
const AIR: Bands = Bands([0.00002, 0.0001, 0.0004, 0.0010, 0.0021, 0.0062, 0.021, 0.055]);
/// The openings and the ground under them are not points: across their height the floor echo
/// arrives slightly spread, which fills the interference dips of short waves.
const FLOOR_SPREAD: Bands = Bands([1.0, 1.0, 0.96, 0.90, 0.84, 0.78, 0.74, 0.70]);

/// Share of the first floor echo, as amplitude, that arrives as one clean copy. A tailpipe is no point:
/// its jet, the mesh and the diffuser radiate from most of a metre, each part with its own way to the
/// floor. Waves longer than that stay in step and add to the direct sound; shorter ones arrive
/// smeared, so no fixed comb colours them. The slope is chosen to flatten the measured comb, not derived.
pub const PIPES: Bands = Bands([1.0, 1.0, 0.90, 0.68, 0.46, 0.34, 0.27, 0.22]);
/// The same for the engine bay: 0.9 m wide, half a metre high, more than a metre long.
pub const BAY: Bands = Bands([1.0, 0.95, 0.72, 0.35, 0.10, 0.0, 0.0, 0.0]);

/// The first floor echo: the part in step with the direct sound and the smeared rest.
pub fn ground(in_step: Bands) -> [Bands; 2] {
    let kept = FLOOR.map(|a| (1.0 - a).sqrt());
    [kept * in_step, kept * in_step.map(|c| (1.0 - c * c).sqrt())]
}

/// Amplitude the walls and roof send back as a mirror would. Ribs, trusses and panels scatter the
/// rest, which joins the late sound.
const MIRRORED: Bands = Bands([1.0, 0.97, 0.90, 0.82, 0.75, 0.70, 0.67, 0.65]);

#[derive(Clone, Copy, PartialEq)]
pub enum Surface {
    Floor,
    Roof,
    Left,
    Right,
    Front,
    Back,
}

/// The five surfaces that belong to the hall alone; the floor is there outdoors too.
pub const WALL_IMAGES: [Surface; 5] = [Surface::Left, Surface::Right, Surface::Back, Surface::Front, Surface::Roof];

impl Surface {
    pub fn mirror(self, p: Vec3) -> Vec3 {
        match self {
            Surface::Floor => Vec3::new(p.x, -p.y, p.z),
            Surface::Roof => Vec3::new(p.x, 2.0 * HI.y - p.y, p.z),
            Surface::Left => Vec3::new(2.0 * HI.x - p.x, p.y, p.z),
            Surface::Right => Vec3::new(2.0 * LO.x - p.x, p.y, p.z),
            Surface::Front => Vec3::new(p.x, p.y, 2.0 * HI.z - p.z),
            Surface::Back => Vec3::new(p.x, p.y, 2.0 * LO.z - p.z),
        }
    }
    /// Amplitude kept in one bounce.
    pub fn bounce(self) -> Bands {
        let absorbed = match self {
            Surface::Floor => FLOOR,
            Surface::Roof => ROOF,
            _ => WALLS,
        };
        let kept = absorbed.map(|a| (1.0 - a).sqrt());
        if self == Surface::Floor {
            kept * FLOOR_SPREAD
        } else {
            kept * MIRRORED
        }
    }
}

/// Amplitude left after `metres` of air.
pub fn air(metres: f32) -> Bands {
    AIR.map(|m| 1.0 / (1.0 + 0.5 * m * metres))
}

/// Keeps the listener inside; the orbit camera can back out through a wall.
pub fn inside(p: Vec3) -> Vec3 {
    p.clamp(LO + Vec3::new(0.6, 0.05, 0.6), HI - Vec3::splat(0.6))
}

/// Reverberation time per band (Sabine).
pub fn decay() -> Bands {
    let size = HI - LO;
    let volume = size.x * size.y * size.z;
    let flat = size.x * size.z;
    let walls = 2.0 * (size.x + size.z) * size.y;
    Bands::from_fn(|b| {
        let area = flat * (FLOOR.0[b] + ROOF.0[b]) + walls * WALLS.0[b] + 4.0 * volume * AIR.0[b];
        0.161 * volume / area
    })
}

/// Power of the late sound at any place, against a source heard directly at one metre: the diffuse
/// field 16 pi / R of the whole hall, less the echoes that are drawn one by one.
pub fn late_power() -> Bands {
    let size = HI - LO;
    let surface = 2.0 * (size.x * size.z + (size.x + size.z) * size.y);
    let volume = size.x * size.y * size.z;
    let t60 = decay();
    Bands::from_fn(|b| {
        let area = 0.161 * volume / t60.0[b];
        let lost = (area / surface).min(0.9);
        let kept = 1.0 - lost;
        let mirrored = MIRRORED.0[b] * MIRRORED.0[b];
        // Of 18 second-order images only the five that also touch the floor have their own path.
        let drawn = lost * mirrored + lost * kept * mirrored * (5.0 / 18.0);
        16.0 * core::f32::consts::PI * kept / area * (1.0 - drawn)
    })
}

/// One-line description for the measuring tools.
pub fn describe() -> String {
    let list = |b: Bands| (0..BANDS).map(|i| format!("{:.3}", b.0[i])).collect::<Vec<_>>().join(",");
    format!(
        "\"hall\":{{\"lo\":[{},{},{}],\"hi\":[{},{},{}],\"centres\":[{}],\"t60\":[{}]}}",
        LO.x, LO.y, LO.z, HI.x, HI.y, HI.z, list(CENTRES), list(decay())
    )
}
