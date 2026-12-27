//! What a photograph's camera sees of the car, as numbers, for `tools/shape/outline.py`.
//!   cargo run --release -p svj-preview --example buffers -- VIEWS OUT_DIR [groups] [bend ...]
//! VIEWS: lines of NAME, eye 3, rotation 9 row by row, focal length, k1, width and height of the photograph, and STEP: one
//! ray for each square of STEP pixels.
//! OUT_DIR/NAME.bin: per ray its length (f32, 0: nothing hit) and part | material << 16 | facing << 24 (u32).
use glam::{Vec2, Vec3};
use rayon::prelude::*;
use svj_core::{PartId, XrayRole};
use svj_geom::{build_group, pack, BuildGroup};
use svj_preview::{bend::Bend, Scene};
use svj_sim::rest_pose;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [views, out, rest @ ..] = &args[..] else { panic!("VIEWS OUT_DIR [groups] [bend ...]") };
    let groups = rest.first().map_or("body,wheels,brakes,suspension,engine_bay,monocoque", |s| s.as_str());
    let bends: Vec<Bend> = rest.iter().skip(1).map(|s| Bend::parse(s).unwrap_or_else(|e| panic!("{e}"))).collect();
    let groups: Vec<BuildGroup> = groups.split(',').map(|n| BuildGroup::from_name(n).unwrap_or_else(|| panic!("no group {n}"))).collect();
    let built = groups.par_iter().map(|&g| {
        let mut m = build_group(g);
        bends.iter().for_each(|b| b.apply(&mut m));
        (g, pack::pack(m))
    });
    let mut scene = Scene::of(built.collect());
    scene.set_pose(&rest_pose(), |p| PartId(p as u16).info().2 != XrayRole::XrayOnly);
    let views = std::fs::read_to_string(views).unwrap_or_else(|e| panic!("{views}: {e}"));
    for line in views.lines().filter(|l| !l.trim().is_empty()) {
        let w: Vec<&str> = line.split_whitespace().collect();
        let v: Vec<f32> = w[1..].iter().map(|s| s.parse().unwrap_or_else(|_| panic!("{line}: numbers"))).collect();
        let (eye, r, focal, k1) = (Vec3::from_slice(&v), &v[3..12], v[12], v[13]);
        let (width, height, step) = (v[14], v[15], v[16]);
        let (cols, rows) = ((width / step) as usize, (height / step) as usize);
        let mut data = vec![0u8; cols * rows * 8];
        data.par_chunks_mut(cols * 8).enumerate().for_each(|(y, row)| {
            for x in 0..cols {
                let wanted = Vec2::new((x as f32 + 0.5) * step - width * 0.5, height * 0.5 - (y as f32 + 0.5) * step) / focal;
                let at = (0..8).fold(wanted, |at, _| wanted / (1.0 + k1 * at.length_squared()));
                let d = (Vec3::from_slice(r) * at.x + Vec3::from_slice(&r[3..]) * at.y - Vec3::from_slice(&r[6..])).normalize();
                let Some(h) = scene.trace(eye, d, 1e3) else { continue };
                let facing = (h.normal.dot(d).abs().min(1.0) * 255.0) as u32;
                let id = h.part | h.material << 16 | facing << 24;
                row[x * 8..][..4].copy_from_slice(&h.t.to_le_bytes());
                row[x * 8 + 4..][..4].copy_from_slice(&id.to_le_bytes());
            }
        });
        std::fs::write(format!("{out}/{}.bin", w[0]), data).unwrap_or_else(|e| panic!("{out}: {e}"));
    }
}
