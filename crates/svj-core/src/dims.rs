//! Factory dimensions, metres. Source: docs/AVENTADOR_SVJ_FACT_SHEET.md, except the length and both ends:
//! photographs of the car, solved together, put them here. The factory quotes 4.943 m overall.

/// Sign of X on the car's left (driver) side.
pub const LEFT: f32 = 1.0;
pub const RIGHT: f32 = -1.0;

pub const LENGTH: f32 = 4.898;
pub const WIDTH: f32 = 2.098;
pub const WIDTH_MIRRORS: f32 = 2.273;
pub const HEIGHT: f32 = 1.136;
pub const WHEELBASE: f32 = 2.700;
pub const FRONT_AXLE_Z: f32 = 1.350;
pub const REAR_AXLE_Z: f32 = -1.350;
pub const NOSE_Z: f32 = 2.550;
pub const TAIL_Z: f32 = -2.348;
pub const SPLITTER_CLEARANCE: f32 = 0.115;
pub const NOSE_LIFT: f32 = 0.040;

pub const FRONT_HUB_X: f32 = 0.860;
pub const REAR_HUB_X: f32 = 0.840;
pub const FRONT_HUB_Y: f32 = 0.322;
pub const REAR_HUB_Y: f32 = 0.346;
pub const FRONT_TIRE_RADIUS: f32 = 0.3305;
pub const REAR_TIRE_RADIUS: f32 = 0.3555;
pub const FRONT_TIRE_WIDTH: f32 = 0.255;
pub const REAR_TIRE_WIDTH: f32 = 0.355;
pub const FRONT_RIM_DIAMETER: f32 = 20.0 * 0.0254;
pub const REAR_RIM_DIAMETER: f32 = 21.0 * 0.0254;
pub const FRONT_RIM_WIDTH: f32 = 9.0 * 0.0254;
pub const REAR_RIM_WIDTH: f32 = 13.0 * 0.0254;
pub const FRONT_ROTOR_DIAMETER: f32 = 0.400;
pub const REAR_ROTOR_DIAMETER: f32 = 0.380;
pub const ROTOR_THICKNESS: f32 = 0.038;

pub const PANEL_GAP: f32 = 0.0035;
pub const PANEL_BEVEL: f32 = 0.0015;

pub const IDLE_RPM: f32 = 850.0;
pub const REDLINE_RPM: f32 = 8500.0;
pub const FUEL_CUT_RPM: f32 = 8700.0;
/// Index 0 = reverse, 1..=7 forward.
pub const GEAR_RATIOS: [f32; 8] = [2.929, 3.909, 2.438, 1.810, 1.458, 1.185, 0.967, 0.844];
/// Lamborghini's sheet of the SVJ (3 Aug 2018): "Final drive ratio (rear – front) 2.867 – 3.273".
pub const FINAL_DRIVE_REAR: f32 = 2.867;
pub const FINAL_DRIVE_FRONT: f32 = 3.273;
/// Gear step between the gearbox and the rear axle, which the sheet leaves out: the rear wheels are driven through
/// `FINAL_DRIVE_REAR * REAR_STEP` = 3.546. Derived, no source names it: the published 3.54 of the LP 700-4 over 2.867 is
/// 1.235, and the speeds published for each gear fit the real tyre with 3.54 only. It sits in the way to the rear axle
/// alone: only then does the propeller shaft turn a little faster (+0.7 %) than the front axle's half of the coupling.
pub const REAR_STEP: f32 = 47.0 / 38.0;

/// Wheel order everywhere: FL, FR, RL, RR.
pub const WHEEL_HUBS: [[f32; 3]; 4] = [
    [FRONT_HUB_X, FRONT_HUB_Y, FRONT_AXLE_Z],
    [-FRONT_HUB_X, FRONT_HUB_Y, FRONT_AXLE_Z],
    [REAR_HUB_X, REAR_HUB_Y, REAR_AXLE_Z],
    [-REAR_HUB_X, REAR_HUB_Y, REAR_AXLE_Z],
];
