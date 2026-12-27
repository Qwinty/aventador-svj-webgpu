//! Looms, conduits and hoses that lie between the plenums, the side rails and the cross beam. Their
//! courses are read from photographs whose cameras were solved from the brace and the filler caps.
use super::ancillaries::{conduit, stub};
use super::dressing::{connector, foil_pipe};
use super::even;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::hardpoints::v;
use svj_core::{MaterialId as M, PartId};

pub fn build(m: &mut MeshBuffer) {
    let mut tail = MeshBuffer::default();
    behind_engine(&mut tail);
    m.append(&tail, Mat4::from_translation(v(-0.0050, 0.0550, 0.1250)));
    along_rail(m);
}

/// Loom wound with cloth tape: every turn leaves a small step.
pub fn taped(m: &mut MeshBuffer, s: Surf, points: &[Vec3], r: f32) {
    let coarse = spline(points, 12);
    let total: f32 = coarse.windows(2).map(|w| w[0].distance(w[1])).sum();
    let n = (total / 0.0045) as usize;
    let path = even(&coarse, n);
    let up = (path[1] - path[0]).any_orthogonal_vector();
    sweep_scaled(m, s, &path, &circle(Vec2::ZERO, r, 10), up, |t| Vec2::splat([1.0, 0.965, 0.93][((t * n as f32 + 0.5) as usize) % 3]));
}

/// Moulded sleeve round a conduit, from `a` to `b`.
fn sleeve(m: &mut MeshBuffer, s: Surf, a: Vec3, b: Vec3, r: f32) {
    let l = a.distance(b);
    let p = [(v2(0.0, 0.0), 0.0), (v2(r, 0.0), 0.001), (v2(r, 0.0050), 0.0), (v2(r - 0.0012, 0.0056), 0.0), (v2(r - 0.0012, l - 0.0056), 0.0), (v2(r, l - 0.0050), 0.0), (v2(r, l), 0.001), (v2(0.0, l), 0.0)];
    lathe(m, s, axis(a, (b - a) / l), &fillet(&p, 2, false), 20);
}

/// Across the tail of the engine, below the X tubes. Moves with the engine. Drawn 5 to 13 cm lower and
/// further back, where an earlier set of cameras had put it; `build` carries it to its place.
fn behind_engine(m: &mut MeshBuffer) {
    let rubber = Surf::new(M::HoseRubber, PartId::EngineExternal);
    let plastic = rubber.with(M::SatinBlackPlastic);
    let steel = rubber.with(M::SteelPolished);
    // Main conduit: from the coil loom of the left bank to that of the right, round the front of the steering reservoir, to the junction
    // behind the plaque; from there on to the battery side.
    conduit(m, rubber, &[v(0.1810, 0.5900, -1.3790), v(0.2100, 0.5980, -1.3670), v(0.2600, 0.6060, -1.3640), v(0.3080, 0.6170, -1.3780), v(0.3390, 0.6480, -1.4070), v(0.3440, 0.6850, -1.4180), v(0.3240, 0.7270, -1.4080), v(0.2980, 0.7520, -1.3840), v(0.2400, 0.7560, -1.3680), v(0.1750, 0.7600, -1.3750), v(0.1150, 0.7690, -1.3980), v(0.0600, 0.7740, -1.4130), v(0.0, 0.7750, -1.4190), v(-0.0560, 0.7750, -1.4190)], 0.0105);
    sleeve(m, plastic, v(-0.0420, 0.7750, -1.4190), v(-0.0980, 0.7750, -1.4180), 0.0140);
    sleeve(m, plastic, v(-0.0700, 0.7780, -1.4185), v(-0.0700, 0.7400, -1.4230), 0.0125);
    conduit(m, rubber, &[v(-0.0840, 0.7750, -1.4182), v(-0.1500, 0.7750, -1.4120), v(-0.2300, 0.7740, -1.3960), v(-0.3000, 0.7690, -1.3880), v(-0.3600, 0.7580, -1.4000), v(-0.4050, 0.7380, -1.4170), v(-0.4160, 0.7060, -1.3980), v(-0.3960, 0.6680, -1.3680), v(-0.3480, 0.6300, -1.3420), v(-0.2880, 0.6040, -1.3310), v(-0.2300, 0.5930, -1.3420), v(-0.1920, 0.5890, -1.3700), v(-0.1710, 0.5890, -1.3960)], 0.0105);
    sleeve(m, plastic, v(-0.2860, 0.7702, -1.3888), v(-0.3240, 0.7660, -1.3904), 0.0130);
    conduit(m, rubber, &[v(-0.3050, 0.7660, -1.3880), v(-0.3350, 0.7480, -1.3650), v(-0.3560, 0.7200, -1.3100), v(-0.3500, 0.6750, -1.2580), v(-0.3060, 0.6130, -1.2280), v(-0.2560, 0.5740, -1.2230)], 0.0075);
    stub(m, plastic, v(-0.2560, 0.5740, -1.2230), v(0.62, -0.78, 0.0), 0.0075, 0.0260);
    // Fluid hose with a white band beside the plaque, lying over the conduit.
    let hose = spline(&[v(0.1300, 0.7900, -1.4010), v(0.1000, 0.7930, -1.4120), v(0.0550, 0.7940, -1.4250), v(0.0050, 0.7890, -1.4380), v(-0.0350, 0.7720, -1.4500), v(-0.0450, 0.7300, -1.4550), v(-0.0340, 0.6800, -1.4520), v(-0.0130, 0.6430, -1.4450), v(-0.0050, 0.6300, -1.4430)], 6);
    tube(m, rubber, &hose, 0.0055, 12);
    // Its lower end sits on the thermostat housing.
    stub(m, steel, v(-0.0050, 0.6300, -1.4430), v(0.30, -0.95, 0.06), 0.0055, 0.0140);
    tube(m, rubber.with(M::PlaqueSilver), &hose[3..7], 0.0059, 12);
    sleeve(m, steel, hose[2], hose[0] + (hose[0] - hose[1]) * 0.8, 0.0075);
    sleeve(m, plastic, hose[0], hose[0] + v(0.0160, -0.0080, 0.0120), 0.0085);
    // Pipe with a bright elbow out of the right cam cover, crimped collar, hose down to the same bank.
    ring(m, steel, axis(v(-0.1200, 0.6260, -1.4060), Vec3::Y), 0.0050, 0.0105, 0.0060, 0.0010, 20);
    tube(m, steel, &bend(&[v(-0.1200, 0.6140, -1.4060), v(-0.1200, 0.7440, -1.4060), v(-0.1660, 0.7480, -1.4060)], 0.0160, 6), 0.0060, 14);
    sleeve(m, steel, v(-0.1500, 0.7466, -1.4060), v(-0.1740, 0.7487, -1.4060), 0.0095);
    tube(m, rubber, &spline(&[v(-0.1700, 0.7484, -1.4060), v(-0.2150, 0.7460, -1.4030), v(-0.2600, 0.7320, -1.3970), v(-0.2850, 0.7000, -1.3850), v(-0.2880, 0.6550, -1.3720), v(-0.2740, 0.6050, -1.3610), v(-0.2540, 0.5700, -1.3580)], 6), 0.0078, 14);
    stub(m, steel, v(-0.2540, 0.5700, -1.3580), v(0.50, -0.86, 0.08), 0.0078, 0.0260);
    // Coolant pipe in crumpled foil under the left X tube, from the reservoir to the left head.
    foil_pipe(m, rubber, &[v(0.2020, 0.7120, -1.4200), v(0.2360, 0.7120, -1.4020), v(0.2680, 0.7160, -1.4020), v(0.2980, 0.7080, -1.4080), v(0.3130, 0.6860, -1.4060), v(0.3140, 0.6500, -1.4000), v(0.3030, 0.6100, -1.3960), v(0.2790, 0.5710, -1.3930), v(0.2620, 0.5480, -1.3910)], 0.0145);
    // Ties that hold both to the conduit above.
    let tie = rubber.with(M::HardwareBlackOxide);
    for (low, high) in [(v(0.3000, 0.7180, -1.4040), v(0.3000, 0.7550, -1.3780)), (v(-0.2200, 0.7450, -1.4024), v(-0.2200, 0.7742, -1.3978))] {
        sweep(m, tie, &[low, high], &rect(0.0100, 0.0030, 0.0006), Vec3::X);
    }
    connector(m, PartId::EngineExternal, v(-0.2000, 0.7930, -1.4020), v(-1.0, -0.01, 0.20).normalize(), Vec3::Y);
    connector(m, PartId::EngineExternal, v(0.2750, 0.7760, -1.3740), v(1.0, -0.02, -0.20).normalize(), Vec3::Y);
}

/// Two taped looms out of the bulkhead on the left: down its corner and back into the tub, and along the
/// wall under the ledge until it dives between duct and tank behind the air box, out through the sheet ahead of the wheel. Fixed to the chassis.
fn along_rail(m: &mut MeshBuffer) {
    let s = Surf::new(M::HoseRubber, PartId::EngineBayTrim);
    let steel = s.with(M::HardwareBlackOxide);
    taped(m, s, &[v(0.4830, 1.0000, -0.5745), v(0.4830, 0.9990, -0.5980), v(0.4825, 0.9830, -0.6170), v(0.4780, 0.9500, -0.6200), v(0.4730, 0.9000, -0.6140), v(0.4710, 0.8500, -0.6060), v(0.4730, 0.7900, -0.6020), v(0.4900, 0.7200, -0.6080), v(0.5320, 0.6560, -0.6180), v(0.5560, 0.6080, -0.5960)], 0.0115);
    taped(m, s, &[v(0.4860, 0.9780, -0.6060), v(0.4880, 0.9740, -0.6800), v(0.4880, 0.9500, -0.8200), v(0.4870, 0.9280, -0.9200), v(0.4860, 0.9000, -0.9900), v(0.5050, 0.8700, -1.0260), v(0.5360, 0.8300, -1.0340), v(0.5480, 0.7600, -1.0300), v(0.5480, 0.6900, -1.0350), v(0.5480, 0.6200, -1.0380), v(0.5500, 0.5700, -1.0310), v(0.5570, 0.5350, -1.0000), v(0.5720, 0.5200, -0.9750)], 0.0095);
    for (y, z) in [(0.9745, -0.6600), (0.9500, -0.8260), (0.9290, -0.9220)] {
        ring(m, steel, axis(v(0.4876, y, z), Vec3::Z), 0.0090, 0.0108, 0.0120, 0.0004, 20);
        bevel_box(m, steel, Mat4::from_translation(v(0.4982, y + 0.0150, z + 0.0060)), Vec3::new(0.0060, 0.0220, 0.0120), 0.0006);
        torx_bolt(m, steel, axis(v(0.4953, y + 0.0190, z + 0.0060), -Vec3::X), 0.0042);
    }
}
