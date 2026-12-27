//! What fills the gaps of the real bay: corrugated conduits, foil-wrapped pipes, connectors with
//! paper labels, the control unit at the bulkhead. Fixed to the chassis.
use super::ancillaries::conduit;
use super::even;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};

const PART: PartId = PartId::EngineBayTrim;

pub fn build(m: &mut MeshBuffer) {
    let s = Surf::new(M::HoseRubber, PART);
    for side in [-1.0f32, 1.0] {
        corner_looms(m, s, side);
    }
    control_unit(m);
    tank_hoses(m, s);
}

/// Pipe wrapped in crumpled aluminium foil: the radius wanders from ring to ring.
pub fn foil_pipe(m: &mut MeshBuffer, s: Surf, points: &[Vec3], r: f32) {
    let coarse = spline(points, 12);
    let total: f32 = coarse.windows(2).map(|w| w[0].distance(w[1])).sum();
    let n = (total / 0.0068) as usize;
    let path = even(&coarse, n);
    let up = (path[1] - path[0]).any_orthogonal_vector();
    let crumple = |k: f32, w: f32| 1.0 + 0.075 * (k * 2.3 + w).sin() + 0.055 * (k * 5.1 + 2.0 * w).sin();
    sweep_scaled(m, s.with(M::AluminumMachined), &path, &circle(Vec2::ZERO, r, 11), up, |t| v2(crumple(t * n as f32, 0.4), crumple(t * n as f32, 2.1)));
}

/// Paper label in the XY plane of `at`, with two lines of print.
pub fn tag(m: &mut MeshBuffer, s: Surf, at: Mat4, size: Vec2) {
    bevel_box(m, s, at, Vec3::new(size.x, size.y, 0.0010), 0.0);
    let ink = s.with(M::PlaqueInk);
    for (y, w) in [(0.22, 0.74), (-0.02, 0.58), (-0.26, 0.66)] {
        bevel_box(m, ink, shift(at, (w - 0.78) * 0.5 * size.x, y * size.y, 0.0006), Vec3::new(w * size.x, 0.10 * size.y, 0.0004), 0.0);
    }
}

/// Black connector on a loom at `p`, running along `d`, its label facing `n`.
pub fn connector(m: &mut MeshBuffer, part: PartId, p: Vec3, d: Vec3, n: Vec3) {
    let s = Surf::new(M::InteriorPlastic, part);
    let f = frame(p, n, n.cross(d).normalize());
    bevel_box(m, s, f, Vec3::new(0.0340, 0.0210, 0.0190), 0.0022);
    bevel_box(m, s, shift(f, 0.0060, 0.0, 0.0), Vec3::new(0.0110, 0.0245, 0.0220), 0.0016);
    tag(m, s.with(M::PlaqueSilver), shift(f, -0.0080, 0.0, 0.0096), v2(0.0150, 0.0150));
}

/// Loom and conduits that run from the brace corner down past the damper to the tail lamps.
fn corner_looms(m: &mut MeshBuffer, s: Surf, side: f32) {
    let x = |p: &[[f32; 3]]| -> Vec<Vec3> { p.iter().map(|p| v(p[0] * side, p[1], p[2])).collect() };
    // Both come from the shelf under the brace, the thin one branching off, and dive into the tail beam,
    // like the loom beside the brace.
    let thick = x(&[[0.4830, 0.8570, -1.4960], [0.4860, 0.8300, -1.5130], [0.5040, 0.7900, -1.5700], [0.5260, 0.7400, -1.6500], [0.5160, 0.7120, -1.7150], [0.4920, 0.7040, -1.7800], [0.4780, 0.7120, -1.8450]]);
    conduit(m, s, &thick, 0.0125);
    let thin = x(&[[0.4870, 0.8280, -1.5150], [0.5140, 0.8100, -1.5400], [0.5500, 0.7600, -1.6000], [0.5640, 0.7220, -1.6700], [0.5420, 0.6980, -1.7300], [0.5120, 0.6960, -1.7900], [0.5030, 0.7080, -1.8450]]);
    conduit(m, s, &thin, 0.0078);
    // Cable with a labelled connector, branching off the thick conduit.
    let cable = x(&[[0.4280, 0.7150, -1.8450], [0.4240, 0.7020, -1.8000], [0.4120, 0.7120, -1.7560], [0.4100, 0.7160, -1.7200], [0.4260, 0.7000, -1.6920], [0.4760, 0.6920, -1.6940], [0.5190, 0.7110, -1.7140]]);
    tube(m, s, &spline(&cable, 5), 0.0040, 10);
    connector(m, PART, v(0.4106 * side, 0.7160, -1.7360), v(0.0, 0.0, -1.0), v(-0.25 * side, 0.95, 0.0).normalize());
}

/// Slim control unit on a wire bracket in the right front corner, with its plug and red catch.
fn control_unit(m: &mut MeshBuffer) {
    let s = Surf::new(M::SatinBlackPlastic, PART);
    let c = v(-0.4700, 0.9350, -0.6900);
    bevel_box(m, s, Mat4::from_translation(c), Vec3::new(0.0230, 0.0960, 0.1000), 0.0030);
    for i in 0..5 {
        bevel_box(m, s, Mat4::from_translation(c + v(0.0125, -0.0320 + 0.0160 * i as f32, 0.0)), Vec3::new(0.0040, 0.0050, 0.0860), 0.0010);
    }
    bevel_box(m, s.with(M::InteriorPlastic), Mat4::from_translation(c + v(0.0, 0.0540, -0.0160)), Vec3::new(0.0170, 0.0150, 0.0420), 0.0020);
    bevel_box(m, s.with(M::AnodizedRed), Mat4::from_translation(c + v(0.0, 0.0625, -0.0160)), Vec3::new(0.0090, 0.0030, 0.0150), 0.0008);
    let steel = s.with(M::HardwareBlackOxide);
    let arm = [c + v(0.0060, 0.0100, 0.0490), v(c.x + 0.0060, c.y + 0.0100, -0.5880), v(c.x - 0.0160, c.y + 0.0100, -0.5880)];
    sweep(m, steel, &bend(&arm, 0.006, 3), &rect(0.0260, 0.0030, 0.0008), Vec3::Y.cross(arm[1] - arm[0]).normalize());
    let lead = [c + v(0.0, 0.0600, -0.0340), c + v(-0.0040, 0.0630, -0.0500), c + v(-0.0130, 0.0480, -0.0660), c + v(-0.0180, 0.0280, -0.0860), c + v(-0.0180, 0.0180, -0.1100)];
    tube(m, s.with(M::HoseRubber), &spline(&lead, 5), 0.0062, 12);
}

/// Lower end of the tank's feed hose, on the coolant pipe.
pub const TANK_FEED: Vec3 = v(0.4960, 0.6620, -1.3000);

/// The hoses of the expansion tank: overflow along its inner side, clamp, filler warning label.
fn tank_hoses(m: &mut MeshBuffer, s: Surf) {
    // Thick hose out of the tail face down to the coolant pipe, which comes from the radiators.
    let out = [v(0.3850, 0.7520, -1.2660), v(0.3850, 0.7490, -1.2830), v(0.3880, 0.7330, -1.2950), v(0.3960, 0.7060, -1.2960), v(0.4030, 0.6800, -1.2920)];
    hose(m, s, &spline(&out, 6), 0.0115);
    let pipe = s.with(M::AluminumMachined);
    tube(m, pipe, &bend(&[v(0.3990, 0.6960, -1.2940), v(0.4080, 0.6520, -1.2900), v(0.5000, 0.6440, -1.2980), v(0.5860, 0.6380, -1.2980), v(0.5890, 0.6440, -1.3400), v(0.5920, 0.6700, -1.4240), v(0.5924, 0.6733, -1.4346)], 0.0240, 6), 0.0098, 20);
    // Sleeve on the pipe from the radiators.
    lathe(m, s.with(M::HoseRubber), axis(v(0.5908, 0.6595, -1.3900), v(0.0068, 0.2960, -0.9560).normalize()), &fillet(&[(v2(0.0090, 0.0), 0.0), (v2(0.0165, 0.0), 0.002), (v2(0.0165, 0.0600), 0.002), (v2(0.0090, 0.0600), 0.0)], 2, false), 24);
    super::ancillaries::stub(m, pipe, TANK_FEED, v(0.02, -1.0, 0.10), 0.0125, 0.0160);
    tag(m, s.with(M::PlaqueSilver), frame(v(0.4660, 0.8660, -1.1980), v(0.0, 1.0, 0.0), v(0.0, 0.0, 1.0)), v2(0.0360, 0.0200));
}
