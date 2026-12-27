//! Shift rods of the ISR gearbox: which gears hang on them and how they move through a shift. Shared by audio (which
//! runs the shift and reports the rods), sim (moves the parts) and geometry (clearances of sleeve, ring and dogs).
//!
//! Places on a rod: 0 is the middle, +1 fully forward (+Z), -1 fully back.

/// Gear pair on each of the four rods: in with the rod forward for the first, back for the second.
/// Neighbouring gears never share a rod: that is what lets the ISR overlap them.
pub const RODS: [[i32; 2]; 4] = [[1, 3], [2, 4], [5, 7], [6, -1]];
/// From the middle to a gear, metres.
pub const ROD_TRAVEL: f32 = 0.0105;
/// Here the sleeve meets the blocker ring and presses it on its cone.
pub const SYNCHRO: f32 = 0.0022 / ROD_TRAVEL;
/// From here on it holds the dogs of the gear: shaft and gear are one.
pub const DOGS: f32 = 0.0072 / ROD_TRAVEL;

/// A blocker ring gives way by this much until it sits on the cone of its gear.
pub const RING_PLAY: f32 = 0.0005;

/// Shift progress at which the engine model changes from the old ratio to the new one.
pub const SWAP: f32 = 0.42;
/// The old gear leaves up to `OUT`; the new sleeve stands at its ring from `MET` on and is home at `HOME`.
const OUT: f32 = 0.34;
const MET: f32 = 0.30;
const HOME: f32 = 0.90;

/// The rod of a gear and its place there. None for neutral.
pub fn rod_of(gear: i32) -> Option<(usize, f32)> {
    RODS.iter().enumerate().find_map(|(rod, pair)| pair.iter().position(|&g| g == gear).map(|side| (rod, 1.0 - 2.0 * side as f32)))
}

/// The gear whose dogs the sleeve holds, for each rod.
pub fn held(rods: [f32; 4]) -> [Option<i32>; 4] {
    core::array::from_fn(|i| (rods[i].abs() > DOGS).then(|| RODS[i][usize::from(rods[i] < 0.0)]))
}

fn ease(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Places of the rods at `progress` 0..1 of a shift to gear `to` that began with the rods at `from`, wherever they stood.
///
/// One rod leaves while the other already goes to its ring and waits there. Its dogs take hold only after `SWAP`, when the
/// old ones have long let go, so two gears are never in at once. On one and the same rod, one move follows the other.
pub fn rods(from: [f32; 4], to: i32, progress: f32) -> [f32; 4] {
    let goal = rod_of(to);
    core::array::from_fn(|i| {
        let leaving = from[i] * (1.0 - ease(0.0, OUT, progress));
        let Some((_, side)) = goal.filter(|g| g.0 == i) else { return leaving };
        let start = from[i] * side;
        // A shift taken back finds its sleeve past the ring: it waits where it is.
        let ring = start.max(SYNCHRO);
        let home = (1.0 - ring) * ease(SWAP, HOME, progress);
        side * if start < 0.0 {
            start * (1.0 - ease(0.0, OUT, progress)) + ring * ease(OUT, SWAP, progress) + home
        } else {
            start + (ring - start) * ease(0.0, MET, progress) + home
        }
    })
}
