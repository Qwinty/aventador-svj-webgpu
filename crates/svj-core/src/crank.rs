//! L539 crank-train geometry, shared by geometry (rest pose), sim (part transforms) and audio
//! (cylinder volumes). θ is the crank angle in radians over the 720° cycle, 0..4π.
//!
//! Bank A = cylinders 1–6 on the car's left (+X), bank B = 7–12 on the right (−X).
//! Cylinder i and i+6 share a crankpin; 1 and 7 are at the cabin end, 6 and 12 at the tail end.
use core::f32::consts::PI;
use glam::Vec3;

pub const BORE: f32 = 0.0950;
pub const STROKE: f32 = 0.0764;
pub const CRANK_RADIUS: f32 = STROKE * 0.5;
/// Not published by the factory; estimate.
pub const ROD_LENGTH: f32 = 0.1375;
pub const COMPRESSION_RATIO: f32 = 11.8;
pub const BANK_HALF_ANGLE: f32 = PI / 6.0;
/// Bore pitch; estimate from the block length.
pub const BORE_PITCH: f32 = 0.1035;
/// Crank axis: parallel to Z at x = 0.
pub const CRANK_Y: f32 = 0.300;
/// Z midway between cylinders 3 and 4. Two photographs of the bare engine put the plenum right above
/// the heads; photographs of the open bay, taken together with the body, say where the plenum is.
pub const ENGINE_MID_Z: f32 = -0.950;
/// Bank B sits this far towards −Z of bank A (side-by-side big ends).
pub const BANK_STAGGER: f32 = 0.022;

/// 1-based cylinder numbers.
pub const FIRING_ORDER: [u8; 12] = [1, 12, 4, 9, 2, 11, 6, 7, 3, 10, 5, 8];

/// Crank angle (rad, 0..4π) at which cylinder `cyl` (0-based) is at firing TDC.
pub fn firing_angle(cyl: usize) -> f32 {
    let slot = FIRING_ORDER.iter().position(|&c| c as usize == cyl + 1).unwrap();
    slot as f32 * PI / 3.0
}

/// Unit vector from the crank axis up the bore of `cyl` (0-based).
pub fn bore_axis(cyl: usize) -> Vec3 {
    let side = if cyl < 6 { 1.0 } else { -1.0 };
    Vec3::new(side * BANK_HALF_ANGLE.sin(), BANK_HALF_ANGLE.cos(), 0.0)
}

pub fn cylinder_z(cyl: usize) -> f32 {
    let row = (cyl % 6) as f32;
    let stagger = if cyl < 6 { 0.5 } else { -0.5 } * BANK_STAGGER;
    ENGINE_MID_Z + (2.5 - row) * BORE_PITCH + stagger
}

/// Crankpin angle from +Y towards −X at crank angle θ. Increasing θ swings a pin from bank A
/// (+X) over the top to bank B (−X), i.e. a positive rotation about +Z.
pub fn pin_angle(cyl: usize, theta: f32) -> f32 {
    -BANK_HALF_ANGLE + theta - firing_angle(cyl % 6)
}

/// Crankpin centre for `cyl` at θ.
pub fn pin_position(cyl: usize, theta: f32) -> Vec3 {
    let a = pin_angle(cyl, theta);
    Vec3::new(-a.sin() * CRANK_RADIUS, CRANK_Y + a.cos() * CRANK_RADIUS, cylinder_z(cyl))
}

/// Distance from the crank axis to the wrist pin along the bore.
pub fn wrist_pin_height(cyl: usize, theta: f32) -> f32 {
    let bore = if cyl < 6 { -BANK_HALF_ANGLE } else { BANK_HALF_ANGLE };
    let (s, c) = (pin_angle(cyl, theta) - bore).sin_cos();
    CRANK_RADIUS * c + (ROD_LENGTH * ROD_LENGTH - (CRANK_RADIUS * s).powi(2)).sqrt()
}

/// Wrist-pin centre in car space.
pub fn wrist_pin_position(cyl: usize, theta: f32) -> Vec3 {
    Vec3::new(0.0, CRANK_Y, cylinder_z(cyl)) + bore_axis(cyl) * wrist_pin_height(cyl, theta)
}

/// Instantaneous cylinder volume, m³.
pub fn cylinder_volume(cyl: usize, theta: f32) -> f32 {
    let area = PI * BORE * BORE * 0.25;
    let clearance = area * STROKE / (COMPRESSION_RATIO - 1.0);
    clearance + area * (CRANK_RADIUS + ROD_LENGTH - wrist_pin_height(cyl, theta))
}

/// Valve lift in metres (single raised-cosine lobe; audio may use a finer profile).
/// Exhaust peaks 250° after firing TDC, intake 470°.
pub fn valve_lift(cyl: usize, theta: f32, intake: bool) -> f32 {
    let phase = (theta - firing_angle(cyl)).rem_euclid(4.0 * PI).to_degrees();
    let centre = if intake { 470.0 } else { 250.0 };
    let d: f32 = (phase - centre) / 130.0;
    if d.abs() >= 1.0 { 0.0 } else { 0.0115 * (0.5 + 0.5 * (PI * d).cos()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displacement_is_6498cc() {
        let cc = PI * BORE * BORE * 0.25 * STROKE * 12.0 * 1e6;
        assert!((cc - 6498.0).abs() < 5.0, "{cc}");
    }

    #[test]
    fn every_cylinder_is_at_tdc_when_it_fires() {
        for cyl in 0..12 {
            let h = wrist_pin_height(cyl, firing_angle(cyl));
            assert!((h - (CRANK_RADIUS + ROD_LENGTH)).abs() < 1e-5, "cyl {} h {h}", cyl + 1);
        }
    }

    #[test]
    fn rods_keep_their_length() {
        for cyl in 0..12 {
            for k in 0..48 {
                let t = k as f32 * 4.0 * PI / 48.0;
                let l = pin_position(cyl, t).distance(wrist_pin_position(cyl, t));
                assert!((l - ROD_LENGTH).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn engine_sits_behind_the_seats() {
        let half = BORE * 0.5;
        assert!(cylinder_z(0) + half < -0.60 && cylinder_z(11) - half > -1.45);
    }
}
