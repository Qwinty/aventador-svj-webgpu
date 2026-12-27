//! Position, normal and material per pixel as raw f32 (7 per pixel), for tools that ask where a highlight comes from:
//!   cargo run --release -p svj-preview --example gbuffer -- VIEWS OUTDIR
//! VIEWS: lines of NAME EYE TARGET FOV WxH [up], vectors as x,y,z. Shut car, rest pose. All views share one build.
use glam::Vec3;
use rayon::prelude::*;
use svj_core::{AudioStateSnapshot, ControlState, PartId, XrayRole};
use svj_geom::BuildGroup;
use svj_preview::Scene;
use svj_sim::{compute_pose, rest_pose};

fn vec3(s: &str) -> Vec3 {
    let v: Vec<f32> = s.split(',').map(|x| x.parse().expect("x,y,z")).collect();
    Vec3::from_slice(&v)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let groups: Vec<BuildGroup> = BuildGroup::ALL[1..].iter().map(|g| g.0).collect();
    let mut scene = Scene::build(&groups);
    let mut pose = rest_pose();
    compute_pose(&ControlState::default(), &AudioStateSnapshot::default(), &mut pose);
    scene.set_pose(&pose, |part| !matches!(PartId(part as u16).info().2, XrayRole::XrayOnly));
    for line in std::fs::read_to_string(&args[0]).unwrap().lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let (eye, target, fov) = (vec3(f[1]), vec3(f[2]), f[3].parse::<f32>().unwrap());
        let (w, h) = f[4].split_once('x').map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap())).unwrap();
        let fwd = (target - eye).normalize();
        let hint = f.get(5).map_or(if fwd.y.abs() > 0.99 { -Vec3::X } else { Vec3::Y }, |s| vec3(s));
        let right = fwd.cross(hint).normalize();
        let up = right.cross(fwd);
        let tan = (fov.to_radians() * 0.5).tan();
        let mut out = vec![0f32; w * h * 7];
        out.par_chunks_mut(w * 7).enumerate().for_each(|(y, row)| {
            for x in 0..w {
                let (sx, sy) = ((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / h as f32 * 2.0);
                let d = (fwd + right * sx * tan * w as f32 / h as f32 + up * sy * tan).normalize();
                let cell = &mut row[x * 7..x * 7 + 7];
                cell[6] = -1.0;
                if let Some(hit) = scene.trace(eye, d, 100.0) {
                    cell[..3].copy_from_slice(&hit.position.to_array());
                    cell[3..6].copy_from_slice(&hit.normal.to_array());
                    cell[6] = hit.material as f32;
                }
            }
        });
        std::fs::write(format!("{}/{}.gb", args[1], f[0]), bytemuck::cast_slice(&out)).unwrap();
        println!("{} done", f[0]);
    }
}
