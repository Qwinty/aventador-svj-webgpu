//! Exhaust: per bank two 3-into-1 manifolds, the rear three cylinders into the upper catalyst, the
//! front three into the lower one, one pipe past the alternator, braided joint, then the pipe that
//! passes the silencer's end and runs up to where the body's tips begin.
//!
//! Heights and lengths after two photographs of the standing engine and one of the car's tail. The
//! chassis rails stand closer together here than on the car, so the pipes run about 6 cm further in.
use super::loft::*;
use super::{bank, heads, mirror_x, shield, ROUND_LARGE, ROUND_PIPE};
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::crank::{cylinder_z, BANK_STAGGER};
use svj_core::hardpoints::{v, EXHAUST_FLEX_L, TAILPIPE_L, EXHAUST_VALVE, EXHAUST_VALVE_HALF};
use svj_core::{MaterialId as M, PartId};

/// From the flex joints back the exhaust hangs on the body; ahead of them it rolls with the engine.
const PART: PartId = PartId::ExhaustStatic;
const ENGINE: PartId = PartId::ExhaustHeaders;
pub const HEADER_R: f32 = 0.0172;
/// The tailpipe ends here; the body's tip slides over it.
pub const TAILPIPE_END_Z: f32 = -2.205;
pub const TAILPIPE_R: f32 = 0.0380;

/// Radius of the pipe behind the catalysts.
const PIPE_R: f32 = 0.0360;
/// Merge plane of the three pipes and the way they run there, upper and lower manifold.
const MERGE: [(Vec3, Vec3); 2] = [(v(0.3350, 0.5447, -0.9700), v(0.0, -0.2660, -0.9640)), (v(0.3350, 0.4400, -0.9150), v(0.0, -0.2730, -0.9620))];
/// Catalysts, upper and lower: both ends of the full width, and its radius.
const CATS: [(Vec3, Vec3, f32); 2] = [(v(0.3300, 0.5290, -1.0230), v(0.2980, 0.5070, -1.1000), 0.0370), (v(0.3340, 0.4240, -0.9740), v(0.3200, 0.3910, -1.0750), 0.0480)];

/// Pipe centre lines from the port to the merge plane, bank A: least bending that keeps clear of
/// engine, chassis and each other; tightest bend 22 mm.
const RUNS: [&[[f32; 3]]; 6] = [
    &[[0.2283, 0.4765, -0.6822], [0.2457, 0.4660, -0.6869], [0.2658, 0.4531, -0.7030], [0.2785, 0.4449, -0.7177], [0.2894, 0.4383, -0.7314], [0.3015, 0.4318, -0.7485], [0.3094, 0.4283, -0.7608], [0.3189, 0.4247, -0.7773], [0.3256, 0.4225, -0.7902], [0.3320, 0.4204, -0.8037], [0.3401, 0.4189, -0.8237], [0.3453, 0.4205, -0.8410], [0.3494, 0.4253, -0.8607], [0.3528, 0.4317, -0.8886], [0.3536, 0.4307, -0.9082]],
    &[[0.2283, 0.4765, -0.7838], [0.2430, 0.4692, -0.7850], [0.2601, 0.4633, -0.7893], [0.2713, 0.4607, -0.7936], [0.2815, 0.4586, -0.7982], [0.2941, 0.4562, -0.8050], [0.3033, 0.4545, -0.8107], [0.3152, 0.4525, -0.8196], [0.3230, 0.4520, -0.8272], [0.3293, 0.4531, -0.8358], [0.3349, 0.4566, -0.8493], [0.3369, 0.4599, -0.8616], [0.3370, 0.4631, -0.8763], [0.3356, 0.4647, -0.8988], [0.3350, 0.4618, -0.9170]],
    &[[0.2283, 0.4765, -0.8873], [0.2381, 0.4690, -0.8846], [0.2493, 0.4569, -0.8755], [0.2563, 0.4490, -0.8680], [0.2625, 0.4434, -0.8619], [0.2699, 0.4388, -0.8564], [0.2754, 0.4367, -0.8540], [0.2831, 0.4348, -0.8530], [0.2889, 0.4341, -0.8537], [0.2944, 0.4338, -0.8554], [0.3012, 0.4341, -0.8595], [0.3061, 0.4349, -0.8643], [0.3106, 0.4361, -0.8712], [0.3152, 0.4354, -0.8872], [0.3164, 0.4307, -0.9082]],
    &[[0.2283, 0.4765, -0.9908], [0.2425, 0.4689, -0.9864], [0.2614, 0.4623, -0.9710], [0.2743, 0.4621, -0.9572], [0.2856, 0.4666, -0.9445], [0.2971, 0.4768, -0.9308], [0.3026, 0.4850, -0.9238], [0.3062, 0.4945, -0.9189], [0.3074, 0.5012, -0.9176], [0.3084, 0.5081, -0.9177], [0.3102, 0.5176, -0.9200], [0.3118, 0.5247, -0.9246], [0.3137, 0.5314, -0.9324], [0.3158, 0.5368, -0.9480], [0.3164, 0.5354, -0.9633]],
    &[[0.2283, 0.4765, -1.0928], [0.2410, 0.4754, -1.0826], [0.2591, 0.4840, -1.0458], [0.2669, 0.4919, -1.0101], [0.2673, 0.4976, -0.9739], [0.2643, 0.5020, -0.9298], [0.2664, 0.5038, -0.9032], [0.2780, 0.5070, -0.8778], [0.2891, 0.5134, -0.8649], [0.2984, 0.5258, -0.8560], [0.3075, 0.5483, -0.8541], [0.3141, 0.5631, -0.8658], [0.3221, 0.5714, -0.8924], [0.3320, 0.5719, -0.9399], [0.3350, 0.5665, -0.9719]],
    &[[0.2283, 0.4765, -1.1901], [0.2315, 0.4600, -1.1688], [0.2253, 0.4226, -1.0996], [0.2240, 0.4022, -1.0443], [0.2315, 0.3988, -1.0022], [0.2493, 0.4126, -0.9616], [0.2631, 0.4286, -0.9370], [0.2788, 0.4500, -0.9067], [0.2906, 0.4654, -0.8860], [0.3043, 0.4795, -0.8672], [0.3240, 0.4971, -0.8518], [0.3370, 0.5106, -0.8553], [0.3462, 0.5248, -0.8772], [0.3524, 0.5377, -0.9253], [0.3536, 0.5354, -0.9633]],
];
/// Where the three pipes sit round the collector axis.
const TRIANGLE: [Vec2; 3] = [v2(0.0, 0.0215), v2(-0.0186, -0.0108), v2(0.0186, -0.0108)];

fn blend(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * (t * t * (3.0 - 2.0 * t))
}

pub fn build(m: &mut MeshBuffer) {
    for b in 0..2 {
        let mut c = MeshBuffer::default();
        headers(&mut c);
        for k in 0..2 {
            collector(&mut c, k);
            catalyst(&mut c, k);
        }
        head_shield(&mut c);
        m.append(&c, if b == 0 { Mat4::IDENTITY } else { Mat4::from_translation(-Vec3::Z * BANK_STAGGER) * mirror_x() });
        rear_pipe(m, b);
    }
    silencer(m);
}

fn headers(m: &mut MeshBuffer) {
    let s = Surf::new(M::InconelHeader, ENGINE);
    let steel = s.with(M::SteelPolished);
    let bank = bank(0);
    let out = bank.transform_vector3(Vec3::X);
    for (cyl, run) in RUNS.iter().enumerate() {
        let port = bank.transform_point3(v(heads::PORT_X, heads::PORT_H, cylinder_z(cyl)));
        let mut path = vec![port + out * 0.0010];
        path.extend(run.iter().map(|&p| Vec3::from(p)));
        path.push(*path.last().unwrap() + MERGE[usize::from(cyl < 3)].1 * 0.0040);
        tube(m, s, &spline(&path, 3), HEADER_R, 26);
        // Weld bead and flange.
        lathe(m, steel, axis(port + out * 0.0080, out), &fillet(&[(v2(0.0165, -0.002), 0.0), (v2(0.0205, 0.0), 0.0015), (v2(0.0188, 0.0045), 0.0015), (v2(0.0165, 0.0050), 0.0)], 2, false), ROUND_PIPE);
        let f = frame(port + out * 0.0004, out, Vec3::Z);
        let plate = hull(&[(v2(0.0, 0.0), 0.0250), (v2(0.0, 0.0340), 0.0095), (v2(0.0, -0.0340), 0.0095)], 32);
        extrude(m, steel, f, &plate, &[], 0.0080, 0.0010);
        for k in [-1.0f32, 1.0] {
            hex_nut(m, s.with(M::HardwareZinc), shift(f, 0.0, 0.0340 * k, 0.0080), 0.0065);
        }
    }
}

/// Inlet and outlet of a catalyst on its axis, where its end cones finish.
fn cat_ends(k: usize) -> [Vec3; 2] {
    let (a, b, _) = CATS[k];
    let d = (b - a).normalize();
    [a - d * 0.0190, b + d * 0.0310]
}

/// Three pipes swallowed by a waisted cone that leads into the catalyst, with clamp and probe.
fn collector(m: &mut MeshBuffer, k: usize) {
    let s = Surf::new(M::InconelHeader, ENGINE);
    let (c, d) = MERGE[k];
    let inlet = cat_ends(k)[0];
    let end = (CATS[k].1 - CATS[k].0).normalize();
    let trefoil = |t: f32, r: f32| -> Vec<Vec2> {
        (0..36)
            .map(|i| {
                let a = i as f32 / 36.0 * TAU;
                let lobe = 0.0375 + 0.0032 * (3.0 * (a - PI * 0.5)).cos();
                Vec2::from_angle(a) * (lobe * (1.0 - t) + r * t)
            })
            .collect()
    };
    let rows: Vec<Vec<Vec3>> = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.0;
            let o = blend(c - d * 0.0100, inlet, t);
            let n = d.lerp(end, t).normalize();
            let up = (Vec3::Y - n * n.y).normalize();
            trefoil((t * 1.4).min(1.0), 0.0260).iter().map(|q| o + Vec3::X * q.x + up * q.y).collect()
        })
        .collect();
    solid(m, s, &rows, Facets::new(0.0005, 0.0100).step(0.02));
    // Band clamp in front of the catalyst, its screw towards the wheel.
    let f = axis(inlet - end * 0.0040, end);
    lathe(m, s.with(M::SteelPolished), f, &fillet(&[(v2(0.0250, 0.0), 0.0), (v2(0.0330, 0.0020), 0.0010), (v2(0.0330, 0.0090), 0.0010), (v2(0.0250, 0.0110), 0.0)], 2, false), ROUND_LARGE);
    bevel_box(m, s.with(M::HardwareZinc), Mat4::from_translation(inlet + end * 0.0015 + (Vec3::X - end * end.x).normalize() * 0.0350), Vec3::new(0.0090, 0.0180, 0.0090), 0.0012);
    let side = if k == 0 { v(0.10, 1.0, 0.0) } else { v(0.75, -0.66, 0.0) }.normalize();
    probe(m, c.lerp(inlet, 0.55) + side * 0.0290, side);
}

fn probe(m: &mut MeshBuffer, at: Vec3, d: Vec3) {
    let s = Surf::new(M::SteelPolished, ENGINE);
    let f = axis(at, d);
    pin(m, s, f, 0.0095, 0.0060, 0.0010, 24);
    hex_nut(m, s.with(M::HardwareZinc), shift(f, 0.0, 0.0, 0.0060), 0.0110);
    pin(m, s, shift(f, 0.0, 0.0, 0.0150), 0.0060, 0.0180, 0.0010, 20);
    pin(m, s.with(M::RubberSeal), shift(f, 0.0, 0.0, 0.0330), 0.0050, 0.0080, 0.0015, 16);
}

/// Catalyst can with drawn end cones and the seams where they are welded on.
fn catalyst(m: &mut MeshBuffer, k: usize) {
    let s = Surf::new(M::InconelHeader, ENGINE);
    let (a, b, r) = CATS[k];
    let [inlet, outlet] = cat_ends(k);
    let len = inlet.distance(outlet);
    let (z0, z1) = (0.0190, len - 0.0310);
    let end_r = if k == 0 { UPPER_R } else { PIPE_R };
    let f = axis(inlet, b - a);
    let can = [(v2(0.0250, 0.0), 0.0), (v2(0.0275, 0.0040), 0.0030), (v2(r, z0), 0.0100), (v2(r, z1), 0.0120), (v2(end_r, len - 0.0040), 0.0060), (v2(end_r, len + 0.0030), 0.0)];
    lathe(m, s, f, &fillet(&can, 5, false), ROUND_LARGE);
    for z in [z0 + 0.0060, z1 - 0.0080] {
        ring(m, s.with(M::SteelPolished), shift(f, 0.0, 0.0, z), r - 0.0010, r + 0.0012, 0.0040, 0.0008, ROUND_LARGE);
    }
}

/// Dark sheet along the foot of the cam cover that keeps the heat of the pipes from the coils, with
/// a bright rolled edge. It steps down where the collectors come close.
fn head_shield(m: &mut MeshBuffer) {
    let s = Surf::new(M::SteelDark, ENGINE);
    let bank = bank(0);
    let p = |x: f32, y: f32, z: f32| bank.transform_point3(v(x, y, z));
    let outline = [(-0.6350, 0.3920), (-0.8200, 0.3920), (-0.8750, 0.3560), (-1.2600, 0.3560)];
    let rows: Vec<Vec<Vec3>> = outline.iter().map(|&(z, top)| vec![p(0.1168, 0.3260, z), p(0.1168, 0.3480, z), p(0.1200, top, z)]).collect();
    panel(m, s, &rows, Facets::new(0.0040, 0.0100).step(0.06), 0.0012, bank.transform_vector3(Vec3::X));
    let edge: Vec<Vec3> = outline.iter().map(|&(z, top)| p(0.1196, top, z)).collect();
    tube(m, s.with(M::AluminumMachined), &bend(&edge, 0.0200, 4), 0.0026, 8);
    // Spacers on the flange of the cover.
    for z in [-0.6700, -0.8300, -0.9900, -1.1500, -1.2500] {
        let f = frame(p(0.1132, 0.3420, z), bank.transform_vector3(Vec3::X), Vec3::Z);
        pin(m, s.with(M::HardwareZinc), f, 0.0055, 0.0030, 0.0004, 14);
        hex_bolt(m, s.with(M::HardwareZinc), shift(f, 0.0, 0.0, 0.0036), 0.0065, true);
    }
}

/// Pipe behind the upper catalyst.
const UPPER_R: f32 = 0.0280;

/// From the lower catalyst up past the alternator, joined there by the pipe of the upper one, then
/// level through a braided joint to the silencer.
fn rear_pipe(m: &mut MeshBuffer, b: usize) {
    let side = if b == 0 { 1.0 } else { -1.0 };
    // Bank B stands further back; behind the joint both sides are alike.
    let x = |p: Vec3, k: f32| v(p.x * side, p.y, p.z - BANK_STAGGER * b as f32 * k);
    let (s, fixed) = (Surf::new(M::InconelHeader, ENGINE), Surf::new(M::InconelHeader, PART));
    let r = PIPE_R;
    let flex = EXHAUST_FLEX_L.map(|p| x(p, 0.0));
    let [upper, lower] = [0, 1].map(|k| (cat_ends(k)[1], (CATS[k].1 - CATS[k].0).normalize()));
    let main = [(lower.0 - lower.1 * 0.0020, 1.0), (lower.0 + lower.1 * 0.0100, 1.0), (v(0.2900, 0.3700, -1.1420), 1.0), (v(0.2750, 0.3860, -1.1850), 1.0), (v(0.2730, 0.4280, -1.2250), 0.9), (v(0.2740, 0.4550, -1.2700), 0.6), (v(0.2740, 0.4590, -1.3200), 0.2), (EXHAUST_FLEX_L[0], 0.0)];
    tube(m, s, &spline(&main.map(|(p, k)| x(p, k)), 6), r, ROUND_PIPE);
    let branch = [(upper.0 - upper.1 * 0.0020, 1.0), (upper.0 + upper.1 * 0.0080, 1.0), (v(0.2760, 0.4880, -1.1650), 1.0), (v(0.2740, 0.4680, -1.2150), 0.9), (v(0.2740, 0.4560, -1.2620), 0.6)];
    tube(m, s, &spline(&branch.map(|(p, k)| x(p, k)), 6), UPPER_R, ROUND_PIPE);
    // Flex joint: braid bulge between two collars.
    let d = (flex[1] - flex[0]).normalize();
    let f = axis(flex[0], d);
    let len = flex[0].distance(flex[1]);
    let sunk = 0.0130;
    let mut bulge: Vec<Vec2> = (0..=14).map(|i| i as f32 / 14.0).map(|t| v2(r + 0.0020 + 0.0065 * (t * PI).sin().max(0.0).powf(0.6), sunk + t * (len - 2.0 * sunk))).collect();
    bulge.insert(0, v2(r + 0.0016, 0.0054));
    bulge.push(v2(r + 0.0016, len - 0.0054));
    lathe(m, Surf::new(M::HoseBraided, PartId::ExhaustFlex.nth(b)), f, &bulge, ROUND_LARGE);
    for (s, z) in [(s, -0.0040), (fixed, len - 0.0070)] {
        // Welded to the pipe on the outside, open towards the braid.
        let c = if z < 0.0 { shift(f, 0.0, 0.0, z) } else { shift(f, 0.0, 0.0, z + 0.0110) * Mat4::from_rotation_x(PI) };
        let sleeve = [(v2(r - 0.0010, 0.0), 0.0), (v2(r + 0.0076, 0.0), 0.0016), (v2(r + 0.0076, 0.0140), 0.0010), (v2(r + 0.0050, 0.0140), 0.0006), (v2(r + 0.0050, 0.0034), 0.0006), (v2(r - 0.0010, 0.0034), 0.0)];
        lathe(m, s.with(M::SteelPolished), c, &fillet(&sleeve, 3, false), ROUND_LARGE);
    }
    let s = fixed;
    // V-band clamp behind the joint: here the engine comes out without the silencer.
    let c = shift(f, 0.0, 0.0, len + 0.0100);
    lathe(m, s.with(M::SteelPolished), c, &fillet(&[(v2(r, 0.0), 0.0), (v2(r + 0.0085, 0.0050), 0.001), (v2(r + 0.0085, 0.0110), 0.001), (v2(r, 0.0160), 0.0)], 2, false), ROUND_LARGE);
    bevel_box(m, s.with(M::HardwareZinc), c * Mat4::from_translation(v(0.0, -(r + 0.0130), 0.0080)), Vec3::new(0.0200, 0.0120, 0.0110), 0.0015);
}

/// Side pipe of the silencer, left: from the joint past the box to the height of the tips. The bypass
/// valve sits in the straight between the two middle corners.
const SIDE_PIPE: [Vec3; 4] = [v(0.2573, 0.4590, -1.4906), v(0.2580, 0.4590, -1.6860), v(TAILPIPE_L.x, 0.6000, -1.9680), v(TAILPIPE_L.x, 0.6000, -2.0400)];

/// Point on the inclined straight of the side pipe, 0 at its front corner.
fn on_slope(t: f32) -> Vec3 {
    SIDE_PIPE[1].lerp(SIDE_PIPE[2], t)
}

/// The SVJ's silencer after photographs of the loose part: a foil-wrapped box 42 cm wide between two
/// through pipes, each joined to it behind the valve, hung on a pin per side. Its depth is estimated
/// against the pipe; the thin branch ahead of the valve is a guess, only its size is documented.
fn silencer(m: &mut MeshBuffer) {
    let foil = Surf::new(M::GoldHeatFoil, PART);
    let steel = foil.with(M::SteelPolished);
    // Outline from the side, (z, y): the front leans back to pass under the tail beam.
    let outline = [(-2.0110, 0.5300), (-2.0110, 0.7600), (-1.9720, 0.8060), (-1.9450, 0.8060), (-1.9160, 0.7800), (-1.8180, 0.5320), (-1.8440, 0.5030), (-1.9990, 0.5030)];
    let row = |x: f32, inset: f32| -> Vec<Vec3> {
        let c = v2(-1.9300, 0.6450);
        outline.iter().map(|&(z, y)| v2(z, y)).map(|p| p - (p - c).normalize() * inset).map(|p| v(x, p.y, p.x)).collect()
    };
    const HALF: f32 = 0.2100;
    // Shallow beads round the wrapping, a folded seam at either end.
    let mut rows = vec![row(-HALF + 0.0030, 0.0060), row(-HALF + 0.0032, 0.0), row(-HALF + 0.0080, 0.0), row(-HALF + 0.0100, 0.0030)];
    for x in [-0.1260, -0.0420, 0.0420, 0.1260] {
        rows.extend([row(x - 0.0080, 0.0026), row(x, 0.0056), row(x + 0.0080, 0.0026)]);
    }
    rows.extend([row(HALF - 0.0100, 0.0030), row(HALF - 0.0080, 0.0), row(HALF - 0.0032, 0.0), row(HALF - 0.0030, 0.0060)]);
    solid(m, foil, &rows, Facets::new(0.0140, 0.0012).step(0.05));
    // Closed socket and maker's plate on the leaning front.
    let lean = v(0.0, 0.0980, 0.2480).normalize();
    let up = lean.cross(Vec3::X);
    let front = |x: f32, y: f32| v(x, y, -1.8180 - (y - 0.5320) * 0.0980 / 0.2480) - lean * 0.0034;
    let socket = [(v2(0.0, 0.0050), 0.0), (v2(0.0250, 0.0050), 0.002), (v2(0.0270, 0.0130), 0.002), (v2(0.0310, 0.0130), 0.002), (v2(0.0330, -0.0080), 0.0)];
    lathe(m, steel.with(M::SteelDark), axis(front(0.0, 0.5800), lean), &fillet(&socket, 3, false), ROUND_LARGE);
    bevel_box(m, steel.with(M::AnodizedGold), frame(front(0.0850, 0.5800) + lean * 0.0010, lean, up), Vec3::new(0.0700, 0.0380, 0.0014), 0.0004);

    shield::build(m);
    for side in [-1.0f32, 1.0] {
        let x = |p: Vec3| v(p.x * side, p.y, p.z);
        let blued = steel.with(M::TitaniumHeatBlued);
        // Through pipe, wrapped as far as the shield, then bare up to where the tip takes over.
        let gap = (SIDE_PIPE[2] - SIDE_PIPE[1]).normalize() * EXHAUST_VALVE_HALF;
        for half in [&[v(0.2620, 0.4590, -1.4610), SIDE_PIPE[0], SIDE_PIPE[1], EXHAUST_VALVE - gap][..], &[EXHAUST_VALVE + gap, SIDE_PIPE[2], SIDE_PIPE[3]][..]] {
            pipe(m, foil, &bend(&half.iter().map(|&p| x(p)).collect::<Vec<_>>(), 0.1200, 24), TAILPIPE_R, 0.0016, ROUND_LARGE);
        }
        // It runs level and climbs only inside the leaning tip, whose mouth stands 2 cm higher. Cut square to its climb, its lower edge ends at `TAILPIPE_END_Z`.
        let at = |y: f32, z: f32| v(TAILPIPE_L.x, y, z);
        let path = [SIDE_PIPE[3], at(0.6000, -2.1000), at(0.6000, -2.1400), at(0.6014, -2.1740), at(0.6061, TAILPIPE_END_Z + 0.0050)].map(x);
        pipe(m, blued, &spline(&path, 5), TAILPIPE_R, 0.0016, ROUND_LARGE);
        ring(m, steel.with(M::SteelDark), axis(x(SIDE_PIPE[3]) + Vec3::Z * 0.0030, -Vec3::Z), TAILPIPE_R - 0.0008, TAILPIPE_R + 0.0024, 0.0070, 0.0012, ROUND_LARGE);
        // Main branch into the end of the box, and the thin one that stays open past a closed valve.
        let branch = [on_slope(0.8300), v(0.2480, 0.5810, -1.9280), v(HALF - 0.0080, 0.5850, -1.9340)].map(x);
        tube(m, foil, &spline(&branch, 6), 0.0300, ROUND_PIPE);
        ring(m, steel.with(M::SteelDark), axis(x(v(HALF - 0.0040, 0.5847, -1.9336)), Vec3::X * side), 0.0290, 0.0345, 0.0060, 0.0020, ROUND_PIPE);
        let thin = [on_slope(0.0500), v(0.2220, 0.4720, -1.7180), v(0.1930, 0.4920, -1.7560), v(0.1800, 0.5270, -1.7960), front(0.1760, 0.5620)].map(x);
        tube(m, foil, &spline(&thin, 7), 0.0190, 24);
        ring(m, steel.with(M::SteelDark), axis(x(front(0.1760, 0.5620)), lean), 0.0180, 0.0230, 0.0050, 0.0016, 24);
        // Hanger: folded plate on the end of the box, its pin through the shield into a rubber block, and
        // the arm that carries the block on the tail beam.
        let c = v(0.3500, 0.7490, -1.9500);
        let plate = Mat4::from_cols((-Vec3::Z).extend(0.0), Vec3::Y.extend(0.0), Vec3::X.extend(0.0), v(HALF * side - 0.0020, 0.0, 0.0).extend(1.0));
        extrude(m, steel.with(M::SteelDark), plate, &hull(&[(v2(1.9500, 0.7490), 0.0190), (v2(1.9920, 0.6900), 0.0100), (v2(1.9150, 0.6700), 0.0100)], 24), &[], 0.0040, 0.0010);
        pin(m, steel, axis(x(v(HALF - 0.0020, c.y, c.z)), Vec3::X * side), 0.0100, 0.1160, 0.0010, 24);
        pin(m, steel.with(M::HardwareZinc), axis(x(v(0.3200, c.y, c.z)), Vec3::X * side), 0.0070, 0.0600, 0.0010, 20);
        let block = [(0.3300, 0.0230), (0.3340, 0.0270), (0.3660, 0.0270), (0.3700, 0.0230)].map(|(px, h)| [(-0.0170, -h), (0.0170, -h), (0.0170, h), (-0.0170, h)].map(|(z, y)| x(v(px, c.y + y, c.z + z))).to_vec());
        solid(m, steel.with(M::HoseRubber), &block, Facets::new(0.0080, 0.0020).step(0.05));
        let arm = [v(c.x, c.y - 0.0290, -1.8745), v(c.x, c.y - 0.0290, c.z - 0.0200)].map(x);
        sweep(m, steel.with(M::SteelDark), &arm, &rect(0.0300, 0.0050, 0.0012), Vec3::Y);
    }
}
