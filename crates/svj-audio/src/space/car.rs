//! The car as a set of sources and as an obstacle, outside and from the driver's seat.
use super::bands::{Bands, CENTRES};
use super::head::SOUND;
use crate::dsp::{lerp, smoothstep};
use core::f32::consts::TAU;
use svj_core::glam::Vec3;
use svj_core::{dims, hardpoints as hp, ControlState};

/// Band-split delay lines, one per signal.
pub const LINES: usize = 9;
pub const TIP_L: usize = 0;
pub const TIP_R: usize = 1;
pub const BAY: usize = 2;
pub const INTAKE_L: usize = 3;
pub const INTAKE_R: usize = 4;
pub const TUNNEL: usize = 5;
/// Both pipes as the floor returns them, smeared.
pub const GROUND: usize = 6;
/// The bay as the floor returns it, smeared.
pub const BAY_GROUND: usize = 7;
/// Both pipes smeared once more: off the mesh and the diffuser, and through the tub.
pub const SPREAD: usize = 8;

/// Openings, 0 shut .. 1 open.
#[derive(Clone, Copy, Default)]
pub struct Openings {
    pub deck: f32,
    /// Left, right.
    pub door: [f32; 2],
    pub scoop: f32,
}

impl Openings {
    pub fn of(c: &ControlState) -> Self {
        let unit = |v: f32| v.clamp(0.0, 1.0);
        Self {
            // X-ray shows the engine through the body, so it is heard through it too.
            deck: unit(c.engine_deck[0].max(0.8 * c.xray[0])),
            door: c.door.map(unit),
            scoop: unit(c.side_intake[0]),
        }
    }
    pub fn towards(&mut self, goal: &Self, k: f32) {
        self.deck += (goal.deck - self.deck) * k;
        self.scoop += (goal.scoop - self.scoop) * k;
        for (now, goal) in self.door.iter_mut().zip(goal.door) {
            *now += (goal - *now) * k;
        }
    }
    pub fn any_door(&self) -> f32 {
        1.0 - (1.0 - self.door[0]) * (1.0 - self.door[1])
    }
}

/// A spot on the car that sounds.
#[derive(Clone, Copy)]
pub struct Emitter {
    pub line: usize,
    pub at: Vec3,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Tip,
    Bay,
    Intake,
    /// The rear mesh and diffuser around the pipes.
    TipScatter,
    /// Cabin sound leaving through an open door.
    Door,
}

const fn emitter(line: usize, x: f32, y: f32, z: f32, kind: Kind) -> Emitter {
    Emitter { line, at: Vec3::new(x, y, z), kind }
}

/// The first `MAIN` also reflect off the floor.
///
/// No signal sounds from two places in step. Two copies of one signal beat against each other, and
/// as the listener walks the beats sweep through the spectrum like the ground echo of an aircraft.
/// The bay radiates from a hundred unlike parts over a metre, which hardly beat at all: one signal
/// is closer to that from one point than from two.
pub const MAIN: usize = 5;
pub const EMITTERS: [Emitter; 9] = [
    emitter(TIP_L, hp::TAILPIPE_L.x, hp::TAILPIPE_L.y, hp::TAILPIPE_L.z, Kind::Tip),
    emitter(TIP_R, -hp::TAILPIPE_L.x, hp::TAILPIPE_L.y, hp::TAILPIPE_L.z, Kind::Tip),
    emitter(BAY, 0.0, 0.98, -1.20, Kind::Bay),
    emitter(INTAKE_L, 1.00, 0.74, -0.72, Kind::Intake),
    emitter(INTAKE_R, -1.00, 0.74, -0.72, Kind::Intake),
    emitter(SPREAD, 0.72, 0.42, dims::TAIL_Z, Kind::TipScatter),
    emitter(SPREAD, -0.72, 0.42, dims::TAIL_Z, Kind::TipScatter),
    emitter(TUNNEL, 0.90, 0.78, -0.05, Kind::Door),
    emitter(TUNNEL, -0.90, 0.78, -0.05, Kind::Door),
];

/// How much of the beaming applies: an opening of radius `a` is omnidirectional until ka reaches 1.
fn beaming(radius: f32) -> Bands {
    CENTRES.map(|hz| {
        let ka = TAU * hz * radius / SOUND;
        ka * ka / (1.0 + ka * ka)
    })
}

/// Level through the shut deck. Louvres, the rear mesh and an open underside make the bay a leaky
/// box: long waves leave it almost whole, short ones only where they can see out.
const DECK_SHUT: Bands = Bands([0.85, 0.74, 0.55, 0.41, 0.29, 0.19, 0.12, 0.08]);
/// Scattered copies only exist where the opening is not small against the wave.
const SCATTER: Bands = Bands([0.0, 0.0, 0.10, 0.22, 0.32, 0.36, 0.36, 0.34]);
/// Structure noise through an open door.
const DOORWAY: Bands = Bands([0.5, 0.5, 0.5, 0.45, 0.4, 0.35, 0.3, 0.25]);

/// Beaming weights, computed once.
pub struct Car {
    tip: Bands,
    intake: Bands,
    bay: Bands,
}

impl Car {
    pub fn new() -> Self {
        // Tip radius 55 mm; scoop and deck by their equivalent circles.
        Self { tip: beaming(0.055), intake: beaming(0.13), bay: beaming(0.35) }
    }

    /// Pressure in direction `away` relative to on-axis at the same distance, before distance.
    pub fn radiation(&self, e: &Emitter, away: Vec3, open: &Openings) -> Bands {
        let side = e.at.x.signum();
        let beam = |axis: Vec3, floor: f32, power: f32, weight: Bands| {
            let c = (0.5 + 0.5 * away.dot(axis.normalize())).max(0.0);
            weight.map(|w| lerp(1.0, floor + (1.0 - floor) * c.powf(power), w))
        };
        match e.kind {
            Kind::Tip => beam(Vec3::new(0.0, 0.06, -1.0), 0.07, 1.8, self.tip),
            Kind::TipScatter => beam(Vec3::new(0.4 * side, 0.0, -1.0), 0.10, 1.2, self.tip) * SCATTER,
            Kind::Intake => {
                let b = beam(Vec3::new(side, 0.25, 0.25), 0.12, 1.4, self.intake);
                b * (1.0 + 0.25 * open.deck + 0.12 * open.scoop)
            }
            Kind::Bay => {
                let axis = Vec3::Y.lerp(Vec3::new(0.0, 0.62, -0.78), open.deck);
                beam(axis, lerp(0.35, 0.15, open.deck), 1.2, self.bay) * DECK_SHUT.lerp(Bands::ONE, open.deck)
            }
            Kind::Door => {
                let open = open.door[(side < 0.0) as usize];
                beam(Vec3::new(side, 0.2, 0.0), 0.2, 1.0, self.intake) * DOORWAY * open
            }
        }
    }
}

struct Slab {
    lo: Vec3,
    hi: Vec3,
}

const fn slab(x: [f32; 2], y: [f32; 2], z: [f32; 2]) -> Slab {
    Slab { lo: Vec3::new(x[0], y[0], z[0]), hi: Vec3::new(x[1], y[1], z[1]) }
}

const BODY: [Slab; 4] = [
    slab([-0.94, 0.94], [0.12, 0.70], [1.00, dims::NOSE_Z - 0.08]),
    slab([-0.98, 0.98], [0.12, 0.74], [-0.70, 1.00]),
    slab([-0.70, 0.70], [0.70, dims::HEIGHT - 0.04], [-0.80, 0.75]),
    // The pipes end just outside it, wherever they are.
    slab([-0.96, 0.96], [0.12, 0.94], [hp::TAILPIPE_L.z + 0.05, -0.80]),
];

/// Longest detour, in metres, that a wave must make round the obstacles between two points. Quick, and good deep in
/// the shadow; at its edge it can jump.
pub fn detour(from: Vec3, to: Vec3, open: &Openings) -> f32 {
    hardest(open, |part| round(part, from, to))
}

/// The same for a listener who walks: it sets in as softly as the true way round the corners. The pipes end 5 cm
/// behind the body, and `detour` alone would switch their hiss within two steps.
pub fn walked_detour(e: &Emitter, to: Vec3, open: &Openings) -> f32 {
    let from = e.at;
    let pipe = matches!(e.kind, Kind::Tip | Kind::TipScatter);
    hardest(open, |part| {
        let true_way = NEAR_EDGE * corners(part, from, to);
        let deep = round(part, from, to).min(true_way);
        if !pipe {
            return deep;
        }
        let past = if true_way > 0.0 { true_way } else { -clearance(part, from, to) };
        // Meets the true way at `EDGE_M` behind the edge, with the same slope.
        deep.max(EDGE_M * ((past + 2.0 * EDGE_M) / (3.0 * EDGE_M)).clamp(0.0, 1.0).powi(3))
    })
}
/// A wave does not graze an edge unharmed: it dims from twice this before it, as a detour in metres, about 20 degrees
/// for the pipes, and has the full shadow this far behind it.
const EDGE_M: f32 = 0.022;
/// Above 1, so that everything but the edge of the shadow stays with `detour`.
const NEAR_EDGE: f32 = 1.2;

fn hardest(open: &Openings, way: impl Fn(&Slab) -> f32) -> f32 {
    let mut worst = 0.0f32;
    for (i, part) in BODY.iter().enumerate() {
        // Two open doors turn the cabin into a passage with seats in it.
        let through = if i == 2 { 1.0 - 0.45 * open.door[0] * open.door[1] } else { 1.0 };
        worst = worst.max(way(part) * through);
    }
    if open.deck > 0.02 {
        // The raised lid stands behind the roof; its tail edge ends about 0.8 m above the hinge.
        let lid = slab([-0.62, 0.62], [0.9, 1.0 + 0.78 * open.deck], [-1.12, -0.86]);
        worst = worst.max(way(&lid));
    }
    for (door, side) in open.door.into_iter().zip([1.0f32, -1.0]) {
        if door > 0.02 {
            let (inner, outer) = (0.86 * side, 1.22 * side);
            let raised = slab([inner.min(outer), inner.max(outer)], [0.62, 0.85 + 1.05 * door], [0.15, 0.85]);
            worst = worst.max(way(&raised));
        }
    }
    worst
}

/// Where the straight way enters and leaves a slab, as shares of it, looking only along `axes`.
fn crossing(s: &Slab, from: Vec3, way: Vec3, axes: &[usize]) -> (f32, f32) {
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    for &axis in axes {
        let step = if way[axis].abs() < 1e-6 { 1e-6 } else { way[axis] };
        let (a, b) = ((s.lo[axis] - from[axis]) / step, (s.hi[axis] - from[axis]) / step);
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
    }
    (enter, leave)
}

/// Detour of a string pulled tight round the slab: past either flank, or over the top.
fn corners(s: &Slab, from: Vec3, to: Vec3) -> f32 {
    let way = to - from;
    let (enter, leave) = crossing(s, from, way, &[0, 1, 2]);
    if enter >= leave {
        return 0.0;
    }
    let length = way.length();
    let flat = way.x.hypot(way.z).max(1e-6);
    // The four upright edges seen from above: along the way, and out from it to one side.
    let edges = |side: f32| {
        [(s.lo.x, s.lo.z), (s.hi.x, s.lo.z), (s.lo.x, s.hi.z), (s.hi.x, s.hi.z)].map(|(x, z)| {
            let (dx, dz) = (x - from.x, z - from.z);
            ((dx * way.x + dz * way.z) / flat, side * (dx * way.z - dz * way.x) / flat)
        })
    };
    let flank = |side: f32| string(flat, edges(side)).hypot(way.y);
    // The rims of the top where the way passes under them, seen from the side.
    let (near, far) = crossing(s, from, way, &[0, 2]);
    let up = s.hi.y - from.y;
    let rim = |t: f32| ((t * flat * flat + up * way.y) / length, (up * flat - t * flat * way.y) / length);
    let top = string(length, [rim(near), rim(far)]);
    (flank(1.0).min(flank(-1.0)).min(top) - length).max(0.0)
}

/// Detour that touching the nearest edge of the slab would cost a way that passes it freely.
fn clearance(s: &Slab, from: Vec3, to: Vec3) -> f32 {
    let mut least = f32::MAX;
    let mut touch = |p: Vec3| least = least.min(from.distance(p) + p.distance(to));
    // On an edge the way bends where its two unrolled halves form a straight line.
    let on = |a: f32, b: f32, near: f32, far: f32| a + (b - a) * near / (near + far).max(1e-6);
    for z in [s.lo.z, s.hi.z] {
        for x in [s.lo.x, s.hi.x] {
            let y = on(from.y, to.y, (x - from.x).hypot(z - from.z), (x - to.x).hypot(z - to.z));
            touch(Vec3::new(x, y.clamp(s.lo.y, s.hi.y), z));
        }
        let x = on(from.x, to.x, (s.hi.y - from.y).hypot(z - from.z), (s.hi.y - to.y).hypot(z - to.z));
        touch(Vec3::new(x.clamp(s.lo.x, s.hi.x), s.hi.y, z));
    }
    (least - from.distance(to)).max(0.0)
}

/// Length of a string pulled tight from (0, 0) to (`length`, 0) above all `points`.
fn string<const N: usize>(length: f32, mut points: [(f32, f32); N]) -> f32 {
    points.sort_unstable_by(|p, q| p.0.total_cmp(&q.0));
    let mut hull = [(0.0f32, 0.0f32); 8];
    let mut last = 0;
    for p in points.into_iter().filter(|p| p.1 > 0.0).chain([(length, 0.0)]) {
        // Points below the line past them do not touch the string.
        while last > 0 {
            let (a, b) = (hull[last - 1], hull[last]);
            if (b.1 - a.1) * (p.0 - a.0) > (p.1 - a.1) * (b.0 - a.0) {
                break;
            }
            last -= 1;
        }
        last += 1;
        hull[last] = p;
    }
    hull[..=last].windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum()
}

fn round(s: &Slab, from: Vec3, to: Vec3) -> f32 {
    let way = to - from;
    let (enter, leave) = crossing(s, from, way, &[0, 1, 2]);
    if enter >= leave {
        return 0.0;
    }
    let length = way.length();
    // Along each way out, the hardest of three points inside decides; the easiest way out wins.
    let mut out = [0.0f32; 3];
    for t in [enter, 0.5 * (enter + leave), leave] {
        let p = from + way * t;
        let (near, far) = (t * length, (1.0 - t) * length);
        for (most, push) in out.iter_mut().zip([s.hi.y - p.y, s.hi.x - p.x, p.x - s.lo.x]) {
            let push = push.max(0.0);
            *most = most.max(near.hypot(push) + far.hypot(push) - length);
        }
    }
    out[0].min(out[1]).min(out[2])
}

/// Barrier diffraction after Kurze & Anderson / Maekawa: power falls as 1 + 20 N, N the detour in
/// half waves. The body is no endless wall: waves longer than about its height close behind it.
pub fn shadow(detour: f32) -> Bands {
    CENTRES.map(|hz| {
        let size = hz * hz / (hz * hz + 550.0 * 550.0);
        1.0 / (1.0 + 40.0 * detour * hz / SOUND * size).sqrt()
    })
}

/// A way into the cabin, heard from the seat.
#[derive(Clone, Copy)]
pub struct Entry {
    pub line: usize,
    /// Where it seems to come from.
    pub at: Vec3,
    /// Travel time to that point.
    pub late_s: f32,
    pub gain: Bands,
    /// Only while this door is open.
    pub door: Option<usize>,
}

const fn entry(line: usize, at: [f32; 3], late_ms: f32, gain: [f32; 8]) -> Entry {
    Entry { line, at: Vec3::new(at[0], at[1], at[2]), late_s: late_ms * 1e-3, gain: Bands(gain), door: None }
}
const fn doorway(door: usize, line: usize, at: [f32; 3], late_ms: f32, gain: [f32; 8]) -> Entry {
    Entry { door: Some(door), ..entry(line, at, late_ms, gain) }
}

/// Below about 500 Hz a car's cabin hears its engine through the structure, above 1 kHz through the
/// air. The bay is a hard box, 15 dB louder inside than its sources at one metre outdoors; a bulkhead
/// and window of 8 kg/m2 take 13 dB of that at 125 Hz, 25 at 500, 31 at 1 kHz and, with their leaks,
/// about 39 at 4 kHz; the lined cabin takes 4 more. Seat, cavity and head add 9 dB to the numbers here.
pub const ENTRIES: [Entry; 18] = [
    // Airboxes against the bulkhead, half a metre behind the ears. Bulkhead and trim take their
    // treble as they take that of the block and the pipes.
    entry(INTAKE_L, [0.42, 0.98, -0.66], 1.2, [1.90, 1.90, 1.80, 1.30, 0.55, 0.15, 0.035, 0.008]),
    entry(INTAKE_R, [-0.42, 0.98, -0.66], 1.4, [1.90, 1.90, 1.80, 1.30, 0.55, 0.15, 0.035, 0.008]),
    // Block and heads through the bulkhead and its small window.
    entry(BAY, [0.0, 0.86, -0.70], 1.0, [0.28, 0.22, 0.09, 0.04, 0.02, 0.0126, 0.008, 0.0045]),
    // Pipes: long waves through the tub and the glass, low and far back.
    entry(TIP_L, [0.40, 0.42, -0.95], 5.6, [0.55, 0.32, 0.27, 0.12, 0.050, 0.020, 0.01, 0.0]),
    entry(TIP_R, [-0.40, 0.42, -0.95], 5.7, [0.55, 0.32, 0.27, 0.12, 0.050, 0.020, 0.01, 0.0]),
    // Combustion through mounts, tub and seat: from everywhere below, no point of its own.
    entry(SPREAD, [0.15, 0.30, -0.45], 1.6, [0.26, 0.14, 0.36, 0.17, 0.055, 0.016, 0.0, 0.0]),
    // Gearbox and engine mounts under the console, beside and below the driver.
    entry(TUNNEL, [0.0, 0.42, 0.02], 0.6, [0.45, 0.45, 0.44, 0.40, 0.30, 0.20, 0.12, 0.07]),
    // Glass sends it back: windscreen, both side windows, roof. On the way there and back, seats, dash and
    // headlining soak up the treble; a bright copy would hiss from the wrong side and comb the engine.
    entry(INTAKE_L, [0.30, 0.98, 1.00], 6.2, [0.28, 0.32, 0.37, 0.30, 0.13, 0.032, 0.009, 0.002]),
    entry(INTAKE_R, [-0.50, 0.98, 1.00], 6.9, [0.28, 0.32, 0.37, 0.30, 0.13, 0.032, 0.009, 0.002]),
    entry(INTAKE_R, [0.86, 0.95, -0.12], 4.6, [0.22, 0.27, 0.34, 0.27, 0.12, 0.030, 0.008, 0.002]),
    entry(INTAKE_L, [-0.80, 0.95, -0.12], 7.6, [0.22, 0.27, 0.30, 0.25, 0.10, 0.025, 0.006, 0.002]),
    entry(TUNNEL, [0.1, 1.30, 0.0], 3.4, [0.0, 0.07, 0.14, 0.16, 0.12, 0.07, 0.04, 0.02]),
    // Open doors let the scoop, the pipes and what leaves the shut bay in from the side.
    doorway(0, BAY, [0.96, 0.95, -0.50], 3.1, [0.11, 0.105, 0.09, 0.078, 0.060, 0.042, 0.028, 0.020]),
    doorway(1, BAY, [-0.96, 0.95, -0.50], 4.4, [0.08, 0.07, 0.064, 0.053, 0.039, 0.028, 0.019, 0.013]),
    doorway(0, INTAKE_L, [0.95, 0.90, -0.40], 2.6, [0.80, 0.90, 1.00, 1.10, 1.10, 1.00, 0.85, 0.70]),
    doorway(1, INTAKE_R, [-0.95, 0.90, -0.40], 4.0, [0.62, 0.68, 0.75, 0.82, 0.80, 0.72, 0.60, 0.48]),
    doorway(0, TIP_L, [0.98, 0.80, -0.55], 7.4, [0.34, 0.34, 0.32, 0.28, 0.22, 0.17, 0.13, 0.10]),
    doorway(1, TIP_R, [-0.98, 0.80, -0.55], 8.6, [0.30, 0.30, 0.27, 0.23, 0.18, 0.13, 0.10, 0.07]),
];

/// What the shut cabin lets through from the hall, and what one open door adds.
pub fn cabin_window(open: &Openings) -> Bands {
    const SHUT: Bands = Bands([0.50, 0.38, 0.24, 0.13, 0.07, 0.04, 0.02, 0.01]);
    const OPEN: Bands = Bands([0.80, 0.76, 0.70, 0.64, 0.58, 0.52, 0.46, 0.40]);
    SHUT.lerp(OPEN, smoothstep(0.0, 1.0, open.any_door()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_takes_the_shortest_way() {
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-5, "{a} for {b}");
        near(string(4.0, [(1.0, -1.0), (2.0, -0.1)]), 4.0);
        near(string(8.0, [(4.0, 3.0), (5.0, 0.1)]), 10.0);
        near(string(8.0, [(5.0, 4.0), (3.0, 4.0)]), 12.0);
    }

    /// Walking round the car, no source may be switched by the edge of a shadow. `detour` alone gives 16.8 dB here.
    #[test]
    fn shadows_set_in_softly_for_a_walker() {
        let open = Openings::default();
        for height in [1.2, 1.6, 1.8] {
            for e in &EMITTERS {
                // Steps of 2 cm on the round of the walk scene.
                let at = |i: usize| {
                    let angle = i as f32 * 0.02 / 3.3;
                    Vec3::new(2.3 * angle.sin(), height, 4.4 * angle.cos() - 0.3)
                };
                let level = |i: usize| shadow(walked_detour(e, at(i), &open)).0[5];
                for i in 0..1036 {
                    let step = 20.0 * (level(i + 10) / level(i)).log10();
                    assert!(step.abs() < 7.0, "{step} dB at 3.8 kHz within 20 cm at {} from {}", at(i), e.at);
                }
            }
        }
    }
}
