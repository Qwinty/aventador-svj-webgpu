//! Leirion wheels and Pirelli Corsa tyres. Owner: worker-wheel-brake-susp.
//!
//! A wheel is built once per axle in a wheel frame (+Z outboard, +Y up). The right-hand wheel is the
//! left-hand one turned half round the vertical axis, not mirrored: lettering stays readable and
//! the asymmetric tread keeps its outer side outboard, as on the real car.
mod centre_lock;
mod rim;
pub mod tyre;

use crate::MeshBuffer;
use glam::{Mat4, Vec3};
use svj_core::{dims::*, hardpoints, PartId};

pub use centre_lock::{crest, crest_fine, shield_outline, SHIELD_H};

/// Dimensions of one axle's wheel and tyre.
pub struct Spec {
    pub rim_r: f32,
    /// Half the rim width between the bead flanges.
    pub rim_half: f32,
    pub tyre_r: f32,
    pub tyre_half: f32,
    /// How far the hub end of the spokes sits behind the lip.
    pub dish: f32,
    /// Depth of the drop centre.
    pub well: f32,
    pub marking: &'static str,
}

pub const FRONT: Spec = Spec {
    rim_r: FRONT_RIM_DIAMETER * 0.5,
    rim_half: FRONT_RIM_WIDTH * 0.5,
    tyre_r: FRONT_TIRE_RADIUS,
    tyre_half: FRONT_TIRE_WIDTH * 0.5,
    dish: 0.030,
    well: 0.0150,
    marking: "255/30 ZR20 (92Y)",
};
pub const REAR: Spec = Spec {
    rim_r: REAR_RIM_DIAMETER * 0.5,
    rim_half: REAR_RIM_WIDTH * 0.5,
    tyre_r: REAR_TIRE_RADIUS,
    tyre_half: REAR_TIRE_WIDTH * 0.5,
    dish: 0.064,
    well: 0.0220,
    marking: "355/25 ZR21 (107Y)",
};

impl Spec {
    pub fn of(corner: usize) -> &'static Spec {
        if corner < 2 { &FRONT } else { &REAR }
    }
    /// Outer radius of the rim flange.
    pub fn flange_r(&self) -> f32 {
        self.rim_r + 0.0173
    }
    /// Outboard face of the lip.
    pub fn lip_z(&self) -> f32 {
        self.rim_half + 0.0118
    }
}

/// Wheel frame of a corner: local +Z points outboard, +Y up.
pub fn wheel_frame(corner: usize) -> Mat4 {
    let side = hardpoints::corner_side(corner);
    let hub = hardpoints::corner(corner).hub;
    Mat4::from_cols(
        (Vec3::Z * -side).extend(0.0),
        Vec3::Y.extend(0.0),
        (Vec3::X * side).extend(0.0),
        hub.extend(1.0),
    )
}

pub fn build(m: &mut MeshBuffer) {
    for axle in 0..2 {
        let spec = Spec::of(axle * 2);
        let mut wheel = MeshBuffer::default();
        let part = PartId::WheelSpin;
        rim::build(&mut wheel, spec, part);
        centre_lock::build(&mut wheel, &rim::Rim::new(spec), part);
        tyre::build(&mut wheel, spec, part);
        for corner in [axle * 2, axle * 2 + 1] {
            wheel.set_part(PartId::WheelSpin.nth(corner));
            m.append(&wheel, wheel_frame(corner));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use svj_core::MaterialId;

    fn verts(corner: usize, mats: &[MaterialId]) -> Vec<Vec3> {
        let mut m = MeshBuffer::default();
        build(&mut m);
        let inv = wheel_frame(corner).inverse();
        m.vertices
            .iter()
            .filter(|v| v.part() == PartId::WheelSpin.nth(corner) && mats.iter().any(|&k| k as u32 == v.material()))
            .map(|v| inv.transform_point3(v.pos()))
            .collect()
    }
    fn radius(p: &Vec3) -> f32 {
        p.truncate().length()
    }

    #[test]
    fn tyres_match_the_factory_sizes_and_reach_the_floor() {
        for (corner, r, w, hub_y) in [(0, FRONT_TIRE_RADIUS, FRONT_TIRE_WIDTH, FRONT_HUB_Y), (3, REAR_TIRE_RADIUS, REAR_TIRE_WIDTH, REAR_HUB_Y)] {
            let v = verts(corner, &[MaterialId::TireTread, MaterialId::TireSidewall]);
            let max_r = v.iter().map(radius).fold(0.0, f32::max);
            assert!((max_r - r).abs() < 0.0008, "radius {max_r} vs {r}");
            let (lo, hi) = v.iter().fold((0.0f32, 0.0f32), |(a, b), p| (a.min(p.z), b.max(p.z)));
            assert!((hi - lo - w).abs() < 0.0015, "width {} vs {w}", hi - lo);
            // At every wheel angle the tread reaches the floor, so the footprint lies in Y = 0.
            for k in 0..72 {
                let a = k as f32 * core::f32::consts::TAU / 72.0;
                let reach = v.iter().map(|p| p.x * a.cos() + p.y * a.sin()).fold(0.0, f32::max);
                assert!(reach >= hub_y && reach - hub_y < 0.0101, "angle {a}: {reach}");
            }
        }
    }

    #[test]
    fn rims_match_the_factory_sizes() {
        for (corner, d, w) in [(1, FRONT_RIM_DIAMETER, FRONT_RIM_WIDTH), (2, REAR_RIM_DIAMETER, REAR_RIM_WIDTH)] {
            let barrel = verts(corner, &[MaterialId::WheelBarrelDark]);
            // Bead seats: the widest cylinder of the barrel at nominal radius.
            let seat: Vec<_> = barrel.iter().filter(|p| (radius(p) - d * 0.5).abs() < 2e-4).collect();
            let (lo, hi) = seat.iter().fold((0.0f32, 0.0f32), |(a, b), p| (a.min(p.z), b.max(p.z)));
            assert!((hi - lo - w).abs() < 0.006, "rim width {} vs {w}", hi - lo);
            let lip = verts(corner, &[MaterialId::WheelBronzeSatin]).iter().map(radius).fold(0.0, f32::max);
            assert!((lip - Spec::of(corner).flange_r()).abs() < 2e-4);
        }
    }

    #[test]
    fn right_wheels_are_turned_not_mirrored() {
        for i in 0..4 {
            let f = wheel_frame(i);
            assert!(f.determinant() > 0.0);
            assert!(f.transform_vector3(Vec3::Z).x * hardpoints::corner_side(i) > 0.99);
        }
    }
}
