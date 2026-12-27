//! The fixed outer skin as the pieces in which it leaves the car. Every stage builds into `ShellStatic` and `LampStatic`
//! and may look there for what is already built; this comes last and only renames.
use crate::MeshBuffer;
use glam::Vec3;
use std::collections::HashMap;
use svj_core::{MaterialId, PartId as P, SurfaceVertex};

/// Behind this the tail, metres along the car.
const TAIL_Z: f32 = -1.62;
/// What lies on the haunch ahead of this (lettering, side marker) leaves with the haunch, though it reaches behind `TAIL_Z`.
const HAUNCH: Vec3 = Vec3::new(0.78, 0.60, -1.90);
const DOOR_Z: [f32; 2] = [-0.60, 1.08];
/// Inside this the walls of the door opening stand, which stay with the tub.
const JAMB_X: f32 = 0.905;
/// The black step of the sill: what lies on it (the letters of the name plate) begins beyond this X, ends below this Y and
/// leaves with it.
const STEP: [f32; 2] = [0.870, 0.282];
/// Above this between the two axles everything belongs to the roof.
const ROOF_Y: f32 = 0.90;

pub fn split(m: &mut MeshBuffer) {
    let mut up: Vec<u32> = (0..m.vertices.len() as u32).collect();
    let part = |v: &SurfaceVertex| v.part();
    for t in m.indices.chunks_exact(3).filter(|t| part(&m.vertices[t[0] as usize]) == P::ShellStatic) {
        let a = root(&mut up, t[0]);
        for &i in &t[1..] {
            let b = root(&mut up, i);
            up[b as usize] = a;
        }
    }
    // A seal is laid in lengths that meet end to end, and must not part there.
    let mut ends: HashMap<[i32; 3], u32> = HashMap::new();
    for i in 0..up.len() as u32 {
        let v = &m.vertices[i as usize];
        if v.part() == P::ShellStatic && v.material() == MaterialId::RubberSeal as u32 {
            let there = *ends.entry(v.pos().to_array().map(|x| (x * 2e4).round() as i32)).or_insert(i);
            let (a, b) = (root(&mut up, i), root(&mut up, there));
            up[a as usize] = b;
        }
    }
    let mut boxes = vec![(Vec3::MAX, Vec3::MIN, false); up.len()];
    for i in 0..up.len() {
        let b = &mut boxes[root(&mut up, i as u32) as usize];
        let v = &m.vertices[i];
        *b = (b.0.min(v.pos()), b.1.max(v.pos()), b.2 || v.material() == MaterialId::BodyPaint as u32);
    }
    for i in 0..up.len() {
        let v = &m.vertices[i];
        let to = match v.part() {
            P::ShellStatic => {
                let (lo, hi, painted) = boxes[root(&mut up, i as u32) as usize];
                skin_of(lo, hi, painted)
            }
            P::LampStatic if v.pos().z < HAUNCH.z => P::TailLamps,
            P::LampStatic if v.pos().z < 0.0 => P::FlankSkin.nth((v.pos().x < 0.0) as usize),
            _ => continue,
        };
        let v = &mut m.vertices[i];
        v.material_part = (v.material_part & 0xffff) | ((to.0 as u32) << 16);
    }
}

fn root(up: &mut [u32], mut i: u32) -> u32 {
    while up[i as usize] != i {
        up[i as usize] = up[up[i as usize] as usize];
        i = up[i as usize];
    }
    i
}

/// Where a piece with this box goes. Paint always belongs to the skin: the painted face of the shut pillar leaves with the
/// flank it continues.
fn skin_of(lo: Vec3, hi: Vec3, painted: bool) -> P {
    let c = (lo + hi) * 0.5;
    let right = (c.x < 0.0) as usize;
    let out = lo.x.abs().max(hi.x.abs());
    let on_haunch = lo.x.abs().min(hi.x.abs()) > HAUNCH.x && lo.y > HAUNCH.y && lo.z > HAUNCH.z;
    if c.z < TAIL_Z && !on_haunch {
        P::TailSkin
    } else if c.z > DOOR_Z[1] {
        // The fender ends ahead of the wheel, the bumper goes on behind that line only with its side vents.
        if c.x.abs() > 0.56 && c.z < 1.66 { P::FenderSkin.nth(right) } else { P::NoseSkin }
    } else if c.y > ROOF_Y && c.z > -0.72 {
        P::RoofSkin
    } else if c.z < DOOR_Z[0] {
        if c.x.abs() > 0.5 { P::FlankSkin.nth(right) } else { P::TailSkin }
    } else if !painted && out < JAMB_X && (lo.x.abs().min(hi.x.abs()) < STEP[0] || hi.y > STEP[1]) {
        P::ShellStatic
    } else {
        P::FlankSkin.nth(right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The J of the left lettering and the side marker once left with the bumper.
    #[test]
    fn what_lies_on_the_haunch_leaves_with_it() {
        let mut m = MeshBuffer::default();
        super::super::build(&mut m);
        // The J is the only red out there, the marker's reflector the only silver.
        let mut seen = [[0; 2]; 2];
        for v in m.vertices.iter().filter(|v| v.pos().x.abs() > HAUNCH.x && v.pos().y > HAUNCH.y && (HAUNCH.z..DOOR_Z[0]).contains(&v.pos().z)) {
            let Some(what) = [MaterialId::StartCoverRed, MaterialId::PlaqueSilver].iter().position(|&mat| v.material() == mat as u32) else { continue };
            let right = (v.pos().x < 0.0) as usize;
            assert_eq!(v.part(), P::FlankSkin.nth(right), "at {}", v.pos());
            seen[what][right] += 1;
        }
        assert!(seen.iter().flatten().all(|&n| n > 0), "J or marker missing: {seen:?}");
    }

    /// The small renderer cuts each stage by itself (`svj_body_skins`), the shell once more after the rear has cut holes into
    /// it. Every triangle has to leave with the same piece as in the whole body.
    #[test]
    fn stages_cut_one_by_one_give_the_same_pieces() {
        let mut stages = super::super::Stages::default();
        let names = super::super::Stages::NAMES;
        let mut staged: Vec<(&str, MeshBuffer)> = vec![];
        for (k, name) in names.iter().enumerate() {
            let added = stages.run(k);
            staged.push((name, MeshBuffer { vertices: added.vertices.to_vec(), indices: added.indices }));
            if *name == "rear" {
                // As `shellIn` in worker.ts: what is left of the shell.
                let shell = staged[0].1.vertices.len() as u32;
                let left = stages.mesh.indices.chunks_exact(3).filter(|t| t.iter().any(|&i| i < shell)).flatten().copied().collect();
                staged[0].1 = MeshBuffer { vertices: stages.mesh.vertices.clone(), indices: left };
            }
        }
        // Found by place: the last stage leaves out what nobody sees and numbers anew. The bay has been cut already.
        let key = |m: &MeshBuffer, t: &[u32]| {
            let v = |i: u32| &m.vertices[i as usize];
            (v(t[0]).material(), [0, 1, 2].map(|k| v(t[k]).position.map(f32::to_bits)))
        };
        let whole = &stages.mesh;
        let mut parts: HashMap<_, Vec<u16>> = HashMap::new();
        for t in whole.indices.chunks_exact(3) {
            parts.entry(key(whole, t)).or_default().push(whole.vertices[t[0] as usize].part().0);
        }
        let (mut found, mut lost) = (0, 0);
        for (name, mut mesh) in staged {
            if name != "bay" {
                split(&mut mesh);
            }
            let mut wrong: HashMap<(u16, u16), (usize, Vec3)> = HashMap::new();
            for t in mesh.indices.chunks_exact(3) {
                let own = &mesh.vertices[t[0] as usize];
                let Some(there) = parts.get(&key(&mesh, t)) else {
                    lost += 1;
                    continue;
                };
                found += 1;
                if !there.contains(&own.part().0) {
                    wrong.entry((own.part().0, there[0])).or_insert((0, own.pos())).0 += 1;
                }
            }
            assert!(wrong.is_empty(), "{name}: (here, in the whole body): (triangles, one of them) {wrong:?}");
        }
        assert!(found >= whole.indices.len() / 3, "every triangle of the whole body comes from one stage");
        assert!(lost < found / 20, "{lost} of the stages' triangles are not in the whole body");
    }
}
