//! Can anybody see it? Rays leave the spot; those that reach the open tell from where.
use crate::find::Spot;
use glam::Vec3;
use rayon::prelude::*;
use svj_core::{PartId, XrayRole};
use svj_preview::Scene;
use svj_sim::Pose;

#[derive(Clone, Copy, Debug, Default)]
pub struct Exposure {
    /// Share of rays that get out, with everything shut or with doors, deck and bonnet away.
    pub outside: f32,
    /// Share of rays that get out with everything shut.
    pub shut: f32,
    /// The same in the x-ray view, where shells and casings are glass.
    pub xray: f32,
    pub towards: Vec3,
    pub towards_xray: Vec3,
}

const RAYS: usize = 32;
/// Clear of the surface itself and of anything that fights with it.
const LIFT: f32 = 1.2e-4;

fn opens(part: u32) -> bool {
    [PartId::DoorL, PartId::DoorR, PartId::EngineDeck, PartId::FrontHood].iter().any(|p| p.0 as u32 == part)
}

fn role(part: u32) -> XrayRole {
    PartId(part as u16).info().2
}

/// `pose` is the pose the spots were found in.
pub fn exposures(scene: &mut Scene, pose: &Pose, spots: &[(Spot, u16)]) -> Vec<Exposure> {
    let mut out = vec![Exposure::default(); spots.len()];
    scene.set_pose(pose, |p| role(p) != XrayRole::XrayOnly);
    let shut = look(scene, spots);
    scene.set_pose(pose, |p| role(p) != XrayRole::XrayOnly && !opens(p));
    let open = look(scene, spots);
    scene.set_pose(pose, |p| matches!(role(p), XrayRole::XrayOnly | XrayRole::Opaque));
    let xray = look(scene, spots);
    for (i, e) in out.iter_mut().enumerate() {
        let part = spots[i].1 as u32;
        let o = if opens(part) || shut[i].0 >= open[i].0 { shut[i] } else { open[i] };
        if role(part) != XrayRole::XrayOnly {
            (e.outside, e.towards) = o;
            e.shut = shut[i].0;
        }
        (e.xray, e.towards_xray) = xray[i];
    }
    out
}

fn look(scene: &Scene, spots: &[(Spot, u16)]) -> Vec<(f32, Vec3)> {
    spots
        .par_iter()
        .map(|(s, _)| {
            let one = leave(scene, s.at, s.out);
            let two = if s.two_sided { leave(scene, s.at, -s.out) } else { (0.0, Vec3::ZERO) };
            if one.0 >= two.0 { one } else { two }
        })
        .collect()
}

fn leave(scene: &Scene, at: Vec3, n: Vec3) -> (f32, Vec3) {
    let n = n.normalize_or(Vec3::Y);
    let (t, b) = n.any_orthonormal_pair();
    let from = at + n * LIFT;
    let (mut free, mut sum, mut best) = (0, Vec3::ZERO, (f32::MIN, n));
    let dirs = (0..RAYS).map(|i| {
        let r = ((i as f32 + 0.5) / RAYS as f32).sqrt();
        let (sn, cs) = (i as f32 * 2.399963).sin_cos();
        t * (r * cs) + b * (r * sn) + n * (1.0 - r * r).max(0.0).sqrt()
    });
    let mut out = Vec::new();
    for d in dirs {
        if scene.trace(from, d, 8.0).is_none() {
            free += 1;
            sum += d;
            out.push(d);
        }
    }
    // The free ray nearest to the middle of the opening is a place to look from.
    for d in out {
        let k = d.dot(sum);
        if k > best.0 {
            best = (k, d);
        }
    }
    (free as f32 / RAYS as f32, best.1)
}
