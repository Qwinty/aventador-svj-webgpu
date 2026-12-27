//! Steel of the moving internals, by what was done to the part. Real ones are ground or phosphated under a film of oil, not
//! polished: a mirror finish on this many small faces is a jumble of specks in motion, a satin one carries broad highlights.
//! Only for parts of See inside (`XrayOnly`). The materials are taken for how they reflect, not for their names: raw titanium is
//! ground steel, the dark lamp reflector a phosphated surface.
use crate::MeshBuffer;
use glam::{Mat4, Vec3};
use svj_core::MaterialId as M;

/// Working sides of the gear teeth.
const FLANK: M = M::TitaniumRaw;
/// Ground: journals, lobes, rods, sleeves, shafts, bearing races.
pub const GROUND: M = M::TitaniumRaw;
/// Turned and left as they are: sides, tips and webs of the gears, crank cheeks, fingers, chains, springs.
pub const BODY: M = M::LampReflectorDark;

/// Gives the flanks of the gear that was built since vertex `from` their finish. `at`: its frame, turning about local Z.
pub fn grind_teeth(m: &mut MeshBuffer, from: usize, at: Mat4) {
    let (centre, axis) = (at.w_axis.truncate(), at.z_axis.truncate());
    for i in from..m.vertices.len() {
        let round = axis.cross(m.vertices[i].pos() - centre).normalize_or(Vec3::ZERO);
        // Tips, gaps and the bore face outwards or inwards, the sides along the axis.
        if m.vertices[i].n().dot(round).abs() > 0.5 {
            m.vertices[i].material_part = FLANK as u32 | (m.vertices[i].part().0 as u32) << 16;
        }
    }
}
