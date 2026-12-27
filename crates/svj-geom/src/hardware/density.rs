//! Tessellation density of wheels, brakes, suspension and hardware. Raise or lower these without
//! touching any shape: features (edges, bevels, holes) are placed by dimension, and only the
//! number of segments between them changes.

/// Segments round the visible lip of the rim.
pub const RIM_LIP: usize = 280;
/// Segments round the barrel; seen only in pieces through the windows.
pub const RIM_BARREL: usize = 140;
/// Longest edge along a spoke, metres.
pub const SPOKE_STEP: f32 = 0.0085;
/// Fillet segments per 90° at the window corners.
pub const SPOKE_FILLET: usize = 8;

/// Segments round the outboard sidewall, and round the hidden inboard one.
pub const SIDEWALL: usize = 240;
pub const SIDEWALL_INBOARD: usize = 96;
/// Mesh columns across the land between two tread slots.
pub const TREAD_LAND: usize = 2;

/// Fillet segments per 90° in block letters taller / lower than 8 mm.
pub const LETTER_ARC: usize = 6;
pub const LETTER_ARC_SMALL: usize = 3;
/// Curve segments between two control points of the script.
pub const SCRIPT_STEP: usize = 7;

/// Segments along each side of a rotor cell. A drilled hole gets four times as many.
pub const ROTOR_CELL_SIDE: usize = 4;
/// Segments round the rotor's rims.
pub const ROTOR_RIM: usize = 192;

/// Scale for segment counts of round hardware (bolts, tubes, bushes, springs). See [`round`].
pub const HARDWARE: f32 = 0.75;

/// Segment count for a round part that would take `n` at density 1.
pub fn round(n: usize) -> usize {
    ((n as f32 * HARDWARE) as usize).max(6)
}
