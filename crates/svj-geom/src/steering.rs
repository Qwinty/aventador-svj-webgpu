//! Steering shaft from the column through the tub's front wall to the pinion of the rack. Owner: suspension.
//!
//! No photograph shows it: route and shapes are a guess (`hardpoints::STEERING_JOINTS`), the usual shaft with two universal
//! joints. `svj_sim::steering` turns it.
use crate::hardware::*;
use crate::suspension::{PINION_JOINT, PINION_TOWER};
use crate::MeshBuffer;
use glam::{Mat4, Vec3};
use svj_core::hardpoints::{STEERING_JOINTS, STEERING_WHEEL};
use svj_core::{MaterialId as M, PartId};
use svj_sim::steering::{pins, shafts};

/// From the middle of a joint to the end of a yoke's collar.
const YOKE: f32 = 0.0460;
/// Where the column leaves its cowl, from the middle of the wheel.
const COWL_END: f32 = 0.2850;

pub fn build(m: &mut MeshBuffer) {
    let [upper, lower] = STEERING_JOINTS;
    let [column, shaft, pinion] = shafts();
    let [above, below] = pins();
    let part = |p: PartId| Surf::new(M::SteelPolished, p);
    let n = density::round(24);

    // The end of the column turns with the wheel.
    let wheel = part(PartId::SteeringWheel);
    yoke(m, wheel, upper, column, above[0]);
    let from = STEERING_WHEEL - column * COWL_END;
    pin(m, wheel.with(M::HardwareZinc), axis(from, -column), 0.0100, from.distance(upper) - YOKE + 0.0020, 0.0008, n);

    let middle = part(PartId::SteeringShaft);
    yoke(m, middle, upper, -shaft, above[1]);
    yoke(m, middle, lower, shaft, below[0]);
    let length = upper.distance(lower);
    // Splined shaft in a sleeve: it gives way when the nose is hit.
    let f = axis(lower, shaft);
    pin(m, middle.with(M::HardwareZinc), shift(f, 0.0, 0.0, YOKE - 0.0020), 0.0088, length * 0.55, 0.0008, n);
    let sleeve = [
        (v2(0.0088, length * 0.48), 0.0), (v2(0.0128, length * 0.48), 0.0010), (v2(0.0128, length * 0.55), 0.0020), (v2(0.0112, length * 0.57), 0.0030), (v2(0.0112, length - YOKE + 0.0020), 0.0), (v2(0.0088, length - YOKE + 0.0020), 0.0),
    ];
    lathe(m, middle.with(M::SatinBlackPlastic), f, &fillet(&sleeve, 3, false), n);

    let last = part(PartId::SteeringPinion);
    yoke(m, last, lower, -pinion, below[1]);
    let tower = PINION_JOINT - PINION_TOWER;
    pin(m, last.with(M::HardwareZinc), axis(lower - pinion * (YOKE - 0.0020), -pinion), 0.0085, tower - YOKE + 0.0120, 0.0008, n);

    for (p, at, [a, b]) in [(PartId::SteeringJointUpper, upper, above), (PartId::SteeringJointLower, lower, below)] {
        let s = part(p);
        for along in [a, b] {
            pin(m, s, axis(at - along * 0.0170, along), 0.0046, 0.0340, 0.0006, density::round(16));
        }
        let f = Mat4::from_cols(a.extend(0.0), b.extend(0.0), a.cross(b).extend(0.0), at.extend(1.0));
        bevel_box(m, s, f, Vec3::new(0.0135, 0.0135, 0.0120), 0.0025);
    }
}

/// Fork of a joint about `at`: two cheeks across the pin, a bridge and the collar that clamps the shaft leaving along `away`.
fn yoke(m: &mut MeshBuffer, s: Surf, at: Vec3, away: Vec3, across: Vec3) {
    let s = s.with(M::SteelDark);
    let side = away.cross(across);
    // Local x across the cheek, y along the shaft, z along the pin.
    let f = Mat4::from_cols(side.extend(0.0), away.extend(0.0), across.extend(0.0), at.extend(1.0));
    let cheek = hull(&[(v2(0.0, 0.0), 0.0092), (v2(0.0, 0.0290), 0.0110)], 28);
    for k in [-1.0f32, 1.0] {
        let mid = 0.0148 * k;
        extrude(m, s, shift(f, 0.0, 0.0, mid - 0.0026), &cheek, &[], 0.0052, 0.0010);
        ring(m, s.with(M::SteelPolished), shift(f, 0.0, 0.0, mid + 0.0024 * k - 0.0006), 0.0030, 0.0062, 0.0012, 0.0003, density::round(20));
    }
    bevel_box(m, s, shift(f, 0.0, 0.0320, 0.0), Vec3::new(0.0200, 0.0080, 0.0340), 0.0020);
    pin(m, s, axis(at + away * 0.0340, away), 0.0140, YOKE - 0.0340, 0.0016, density::round(28));
    // Pinch bolt.
    let bolt = at + away * 0.0410 + across * 0.0105;
    pin(m, s, axis(bolt - side * 0.0110, side), 0.0052, 0.0220, 0.0010, density::round(18));
    hex_bolt(m, s.with(M::HardwareZinc), axis(bolt + side * 0.0110, side), 0.0080, false);
}
