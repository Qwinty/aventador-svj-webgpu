//! Moving internals shown in x-ray: crank train, valvetrain, clutch, gearbox, driveline; and the casings round them.
//! Owner: worker-engine-monocoque.
//!
//! Every part is authored in the rest pose (crank angle 0) and built to the pivots of `svj-core`
//! and `svj-sim`. Running clearances are real gaps, checked over a full cycle in `clearance`.
#[cfg(test)]
pub(crate) mod clearance;
mod clutch;
mod crank_train;
mod driveline;
mod flaps;
mod gearbox;
mod lean;
mod rear_axle;
mod skin;
mod steel;
mod valvetrain;

pub use driveline::CASE_JOINT;

use crate::buried::drop_buried;
use crate::MeshBuffer;
use svj_core::PartId;

/// Segments round shafts, bearings and pistons.
pub const ROUND: usize = 40;
/// Points round a cam lobe.
pub const LOBE: usize = 80;

/// Casings, flanges, propeller shaft, open rear shaft, starter and exhaust valves: what shows without looking inside.
pub fn build(m: &mut MeshBuffer) {
    valvetrain::bosses(m);
    gearbox::build(m);
    clutch::build(m);
    driveline::build(m);
    rear_axle::build(m);
    flaps::build(m);
}

/// What shows only through casings of glass.
pub fn internals(m: &mut MeshBuffer) {
    let mut all = MeshBuffer::default();
    crank_train::build(&mut all);
    valvetrain::build(&mut all);
    gearbox::internals(&mut all);
    clutch::internals(&mut all);
    driveline::internals(&mut all);
    rear_axle::internals(&mut all);
    flaps::throttles(&mut all);
    let [mut sunk, rest] = apart(all, |p| SUNK.iter().any(|&(first, n)| (first.0..first.0 + n).contains(&p.0)));
    drop_buried(&mut sunk);
    for part in [sunk, rest] {
        let base = m.vertices.len() as u32;
        m.vertices.extend(part.vertices);
        m.indices.extend(part.indices.iter().map(|i| base + i));
    }
}

/// Parts (first, how many) made of solids that run far into each other. On the others the search costs more time at load
/// than its triangles are worth.
const SUNK: [(PartId, u16); 3] = [(PartId::Conrod, 12), (PartId::GearInputShaft, 1), (PartId::FrontInputShaft, 1)];

/// The triangles of the parts that `pick` names, and all others.
fn apart(m: MeshBuffer, pick: impl Fn(PartId) -> bool) -> [MeshBuffer; 2] {
    let mut out = [MeshBuffer::default(), MeshBuffer::default()];
    let to: Vec<(usize, u32)> = m
        .vertices
        .into_iter()
        .map(|v| {
            let k = usize::from(!pick(v.part()));
            out[k].vertices.push(v);
            (k, out[k].vertices.len() as u32 - 1)
        })
        .collect();
    for t in m.indices.chunks_exact(3) {
        out[to[t[0] as usize].0].indices.extend(t.iter().map(|&i| to[i as usize].1));
    }
    out
}
