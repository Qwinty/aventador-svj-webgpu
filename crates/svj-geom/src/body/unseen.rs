//! What nobody can ever see of the body, and the step that leaves it out.
//!
//! Sheets have a back, walls run on behind the next part, and foam sits behind trim. A box here says: a triangle of this
//! material that lies in it whole (and looks that way, if a direction is given) meets no eye, wherever the doors and lids
//! are, from the seats, with the body apart, in "See inside" or while the pieces fly. It goes last, when everything has
//! been built and laid on, so nothing that stays moves by a hair.
//!
//! The boxes were fitted by casting rays from every triangle of the left half and stay clear of every one that is seen.
//! The test `nobody_sees_what_is_left_out` casts some of them again: when a part moves and it fails, make the box it names
//! smaller or take it out.
use crate::MeshBuffer;
use glam::Vec3;
use svj_core::MaterialId as M;

/// Room without witnesses, on both sides of the car: two corners for x from 0 on, and the way a face has to look, or `ALL`.
struct Blind(M, [f32; 3], [f32; 3], Vec3);
const ALL: Vec3 = Vec3::ZERO;
/// A face looks along a direction when it leans away from it by less than 69 degrees.
const LOOKS: f32 = 0.36;

impl Blind {
    fn holds(&self, corners: &[Vec3; 3]) -> bool {
        let Blind(_, lo, hi, facing) = self;
        let (lo, hi) = (Vec3::from(*lo), Vec3::from(*hi));
        let normal = || (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero();
        corners.iter().all(|p| p.cmpgt(lo).all() && p.cmplt(hi).all()) && (*facing == ALL || normal().dot(*facing) > LOOKS)
    }
}

/// Takes out every triangle that lies in one of the rooms. The vertices stay.
pub fn leave_out(m: &mut MeshBuffer) {
    let mut rooms: Vec<Vec<&Blind>> = (0..M::ALL.len()).map(|_| vec![]).collect();
    BLIND.iter().for_each(|b| rooms[b.0 as usize].push(b));
    let mut left = 0;
    for t in 0..m.indices.len() / 3 {
        let corners = [0, 1, 2].map(|k| m.indices[t * 3 + k]);
        let first = &m.vertices[corners[0] as usize];
        let rooms = &rooms[first.material() as usize];
        if !rooms.is_empty() {
            let mut at = corners.map(|i| m.vertices[i as usize].pos());
            if at[0].x + at[1].x + at[2].x < 0.0 {
                // As its mirror image on the left, turned the same way out.
                at = [at[0], at[2], at[1]].map(|p| p.with_x(-p.x));
            }
            if rooms.iter().any(|b| b.holds(&at)) {
                #[cfg(test)]
                tests::GONE.with_borrow_mut(|g| g.push((first.part(), corners.map(|i| m.vertices[i as usize].pos()))));
                continue;
            }
        }
        m.indices[left..left + 3].copy_from_slice(&corners);
        left += 3;
    }
    m.indices.truncate(left);
}

#[rustfmt::skip]
const BLIND: [Blind; 71] = [
    Blind(M::SatinBlackPlastic, [0.7469, 0.4316, 0.177], [0.8841, 0.559, 0.4352], Vec3::X),
    Blind(M::SatinBlackPlastic, [0.7664, 0.4817, 0.4898], [0.8847, 0.5922, 0.6095], ALL),
    Blind(M::SatinBlackPlastic, [0.8645, 0.4443, 0.0143], [0.8847, 0.7277, 0.4429], ALL),
    Blind(M::SatinBlackPlastic, [0.817, 0.4069, 0.1417], [0.8847, 0.695, 0.6782], Vec3::X),
    Blind(M::SatinBlackPlastic, [0.796, 0.508, 0.615], [0.8847, 0.6171, 0.6699], ALL),
    Blind(M::SatinBlackPlastic, [0.7749, 0.396, -0.0604], [0.8847, 0.753, 0.1909], Vec3::NEG_X),
    Blind(M::SatinBlackPlastic, [0.7598, 0.4008, 0.3161], [0.8789, 0.4756, 0.5564], Vec3::X),
    Blind(M::SatinBlackPlastic, [0.8409, 0.4271, 0.1645], [0.8885, 0.6637, 0.7214], ALL),
    Blind(M::SatinBlackPlastic, [0.7746, 0.4498, -0.1453], [0.8843, 0.5603, 0.4425], Vec3::X),
    Blind(M::SatinBlackPlastic, [0.7457, 0.614, 0.8602], [0.8292, 0.6986, 0.9338], ALL),
    Blind(M::SatinBlackPlastic, [0.7617, 0.4911, 0.4345], [0.884, 0.5388, 0.6094], ALL),
    Blind(M::SatinBlackPlastic, [0.8815, 0.583, -0.1549], [0.8847, 0.752, 0.0452], ALL),
    Blind(M::SatinBlackPlastic, [0.8195, 0.4403, -0.1413], [0.8356, 0.5723, 0.7234], Vec3::X),
    Blind(M::SatinBlackPlastic, [0.7406, 0.4114, 0.224], [0.8799, 0.5291, 0.4352], Vec3::X),
    Blind(M::SatinBlackPlastic, [0.7789, 0.5607, 0.5445], [0.8847, 0.6083, 0.7005], ALL),
    Blind(M::SatinBlackPlastic, [0.8295, 0.3979, 0.1645], [0.8888, 0.6969, 0.695], Vec3::Y),
    Blind(M::SatinBlackPlastic, [0.789, 0.7105, 0.868], [0.8243, 0.7217, 0.9583], ALL),
    Blind(M::SatinBlackPlastic, [0.7594, 0.5248, -0.109], [0.8821, 0.5762, 0.6757], Vec3::NEG_X),
    Blind(M::SatinBlackPlastic, [0.7558, 0.5336, 0.0143], [0.8847, 0.5871, 0.4879], Vec3::X),
    Blind(M::SatinBlackPlastic, [0.8144, 0.3934, 0.1645], [0.8831, 0.7098, 0.5505], Vec3::NEG_X),
    Blind(M::SatinBlackPlastic, [0.7386, 0.4667, -0.1315], [0.7764, 0.7622, -0.0702], Vec3::Z),
    Blind(M::SatinBlackPlastic, [0.5992, 0.7011, -2.0949], [0.6989, 0.8985, -1.7527], Vec3::NEG_Y),
    Blind(M::SatinBlackPlastic, [0.8679, 0.4994, 0.6726], [0.8847, 0.6664, 0.7503], ALL),
    Blind(M::SatinBlackPlastic, [0.8084, 0.3988, 0.1977], [0.8843, 0.475, 0.6674], Vec3::X),
    Blind(M::SatinBlackPlastic, [0.7774, 0.5852, 0.5304], [0.8847, 0.6203, 0.7237], Vec3::X),
    Blind(M::SatinBlackPlastic, [0.7042, 0.1229, -0.2858], [0.7758, 0.124, 0.5158], Vec3::NEG_Y),
    Blind(M::AlcantaraBlack, [0.7474, 0.3532, 0.5894], [0.7749, 0.6867, 0.8066], ALL),
    Blind(M::AlcantaraBlack, [0.7032, 0.3514, 0.1145], [0.8259, 0.3723, 0.7125], Vec3::NEG_Y),
    Blind(M::AlcantaraBlack, [0.6968, 0.3532, -0.0794], [0.7332, 0.3742, 0.0853], Vec3::NEG_Y),
    Blind(M::AlcantaraBlack, [0.7415, 0.3514, -0.1707], [0.7595, 0.589, 0.0853], ALL),
    Blind(M::AlcantaraBlack, [0.7742, 0.6495, 0.7667], [0.8326, 0.713, 0.78], ALL),
    Blind(M::AlcantaraBlack, [0.7183, 0.3535, 0.2506], [0.8074, 0.7111, 0.8066], Vec3::NEG_X),
    Blind(M::AlcantaraBlack, [0.6974, 0.3535, -0.0148], [0.7517, 0.3619, 0.2153], Vec3::NEG_X),
    Blind(M::AlcantaraBlack, [0.748, 0.4836, 0.7632], [0.8159, 0.6848, 0.8066], Vec3::Z),
    Blind(M::AlcantaraBlack, [0.767, 0.3937, 0.7358], [0.8259, 0.4503, 0.7686], Vec3::Z),
    Blind(M::AlcantaraBlack, [0.808, 0.3514, 0.4839], [0.8345, 0.7129, 0.78], Vec3::X),
    Blind(M::AlcantaraBlack, [0.7675, 0.3652, 0.7017], [0.8259, 0.3997, 0.7425], Vec3::NEG_Y),
    Blind(M::AlcantaraBlack, [0.7467, 0.5807, 0.7639], [0.7972, 0.7045, 0.8048], Vec3::NEG_Z),
    Blind(M::AlcantaraBlack, [0.7495, 0.3514, -0.1905], [0.7719, 0.8253, 0.2152], Vec3::X),
    Blind(M::CarbonTwillGloss, [0.7609, 0.3975, 0.2511], [0.8337, 0.485, 0.6734], Vec3::NEG_X),
    Blind(M::CarbonTwillGloss, [0.773, 0.542, 0.5106], [0.8304, 0.62, 0.7206], Vec3::NEG_X),
    Blind(M::CarbonTwillGloss, [0.751, 0.5125, 0.3924], [0.8136, 0.5794, 0.6457], ALL),
    Blind(M::CarbonTwillGloss, [0.7665, 0.6399, 0.4539], [0.7984, 0.6585, 0.5494], Vec3::Y),
    Blind(M::CarbonTwillGloss, [0.3614, 0.8924, -1.7448], [0.3653, 0.8961, -1.7402], ALL),
    Blind(M::CarbonTwillGloss, [0.4893, 0.874, -1.8403], [0.4931, 0.8776, -1.8357], ALL),
    Blind(M::CarbonTwillGloss, [0.7455, 0.5923, 0.3897], [0.7879, 0.6367, 0.4679], Vec3::X),
    Blind(M::CarbonTwillGloss, [0.7849, 0.44, 0.4907], [0.8372, 0.5047, 0.7178], Vec3::NEG_X),
    Blind(M::CarbonTwillGloss, [0.7455, 0.4005, 0.1754], [0.7769, 0.4993, 0.2884], Vec3::NEG_X),
    Blind(M::CarbonTwillSatin, [0.8249, 0.7296, 0.7837], [0.8532, 0.7469, 0.8641], ALL),
    Blind(M::CarbonTwillSatin, [0.8115, 0.3495, 0.5937], [0.8296, 0.4931, 0.7741], ALL),
    Blind(M::CarbonTwillSatin, [0.8078, 0.3493, 0.5516], [0.8461, 0.388, 0.7378], Vec3::NEG_Y),
    Blind(M::CarbonTwillSatin, [0.7765, 0.3063, -0.0838], [0.7953, 0.3804, -0.0467], Vec3::NEG_X),
    Blind(M::CarbonTwillSatin, [0.787, 0.2963, -0.0718], [0.798, 0.3468, 0.0116], Vec3::NEG_X),
    Blind(M::HardwareBlackOxide, [0.1373, 0.1233, -0.9945], [0.8405, 0.1239, 1.8175], ALL),
    Blind(M::HardwareBlackOxide, [0.7495, 0.6822, 0.8685], [0.8143, 0.6895, 0.8835], ALL),
    Blind(M::HardwareBlackOxide, [0.8641, 0.9915, -1.9625], [0.8659, 1.0127, -1.8829], Vec3::NEG_X),
    Blind(M::HardwareBlackOxide, [0.8963, 0.1156, 0.697], [0.9097, 0.1178, 0.9318], ALL),
    // Islands of a few triangles that would float once all around them is gone.
    Blind(M::AlcantaraBlack, [0.7481, 0.6782, 0.7694], [0.7749, 0.6963, 0.7983], ALL),
    Blind(M::SatinBlackPlastic, [0.8629, 0.5037, 0.1627], [0.8668, 0.5125, 0.1925], ALL),
    Blind(M::SatinBlackPlastic, [0.7721, 0.5301, 0.4602], [0.7768, 0.5420, 0.4759], ALL),
    Blind(M::AlcantaraBlack, [0.7473, 0.6842, 0.7738], [0.7506, 0.6881, 0.7860], ALL),
    Blind(M::SatinBlackPlastic, [0.8815, 0.7275, 0.1129], [0.8821, 0.7301, 0.1373], ALL),
    Blind(M::SatinBlackPlastic, [0.8825, 0.6914, 0.0246], [0.8847, 0.7388, 0.1844], ALL),
    Blind(M::SatinBlackPlastic, [0.8841, 0.6908, 0.4193], [0.8847, 0.6975, 0.4709], ALL),
    Blind(M::SatinBlackPlastic, [0.8815, 0.6307, 0.5342], [0.8821, 0.6827, 0.7142], ALL),
    Blind(M::SatinBlackPlastic, [0.7664, 0.5309, 0.4345], [0.7701, 0.5414, 0.4460], ALL),
    Blind(M::SatinBlackPlastic, [0.8326, 0.4488, -0.1128], [0.8362, 0.4552, -0.0837], ALL),
    Blind(M::SatinBlackPlastic, [0.8393, 0.4412, 0.6940], [0.8470, 0.4564, 0.7069], ALL),
    Blind(M::SatinBlackPlastic, [0.8815, 0.6847, 0.5065], [0.8821, 0.6868, 0.5204], ALL),
    Blind(M::SatinBlackPlastic, [0.8841, 0.6481, 0.0122], [0.8847, 0.6859, 0.0539], ALL),
    Blind(M::SatinBlackPlastic, [0.8841, 0.6621, 0.6452], [0.8847, 0.6701, 0.6973], ALL),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::trace::Trace;
    use crate::{build_group, BuildGroup};
    use svj_core::{AudioStateSnapshot, ControlState, PartId};

    thread_local! {
        pub static GONE: std::cell::RefCell<Vec<(PartId, [Vec3; 3])>> = const { std::cell::RefCell::new(vec![]) };
    }

    #[test]
    fn nobody_sees_what_is_left_out() {
        GONE.take();
        let mut car = build_group(BuildGroup::Body);
        let gone = GONE.take();
        assert!(gone.len() > 40_000, "only {} left out", gone.len());
        for g in [BuildGroup::Cockpit, BuildGroup::Monocoque] {
            car.append(&build_group(g), glam::Mat4::IDENTITY);
        }
        use M::*;
        let clear = [WindowGlass, WindowGlassTinted, DoorGlass, EngineGlass, LampLensClear, LampLensRed, LampCell, ProjectorLens];
        let vertices = &car.vertices;
        car.indices = car.indices.chunks_exact(3).filter(|t| !clear.iter().any(|m| *m as u32 == vertices[t[0] as usize].material() as u32)).flatten().copied().collect();
        // Halfway the engine cover hangs above the car and shows its underside; at 1 it is a speck.
        let ajar = |o: f32| ControlState { door: [o; 2], engine_deck: [o], front_hood: [o], side_intake: [o], start_cover: [o], ala: [o; 4], ..Default::default() };
        for control in [ajar(0.0), ajar(0.5), ajar(1.0)] {
            let mut pose = svj_sim::rest_pose();
            svj_sim::compute_pose(&control, &AudioStateSnapshot::default(), &mut pose);
            let mut posed = car.clone();
            posed.vertices.iter_mut().for_each(|v| v.position = pose[v.part().0 as usize].transform_point3(v.pos()).to_array());
            let around = Trace::new(&posed);
            let (mut tried, mut seen) = (0, vec![]);
            for (i, (part, at)) in gone.iter().enumerate().step_by(97) {
                if part == &PartId::EngineDeck && control.engine_deck[0] == 1.0 {
                    continue;
                }
                let c = pose[part.0 as usize].transform_point3((at[0] + at[1] + at[2]) / 3.0);
                tried += 1;
                // Evenly over the ball, turned a little for every triangle.
                let free = (0..64).any(|k| {
                    let y = 1.0 - (k as f32 + 0.5) / 32.0;
                    let (sin, cos) = (k as f32 * 2.399_96 + i as f32).sin_cos();
                    let r = (1.0 - y * y).sqrt();
                    let d = Vec3::new(r * cos, y, r * sin);
                    !around.meets(c + d * 2e-5, d)
                });
                if free {
                    seen.push((part.0, c));
                }
            }
            println!("{} left out, {tried} tried, {} seen", gone.len(), seen.len());
            // A ray may slip through a slit as thin as a hair.
            assert!(seen.len() * 250 <= tried, "{} of {tried} are seen, such as {:.3?}", seen.len(), &seen[..seen.len().min(12)]);
        }
    }
}
