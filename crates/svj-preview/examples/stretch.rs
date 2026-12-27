//! How far the cloth is stretched: singular values of d(uv)/d(position) by place (1 = true to scale).
use glam::{Mat2, Vec2, Vec3};
use std::collections::BTreeMap;
use svj_core::{MaterialId as M, PartId as P};

fn main() {
    let m = svj_geom::build_group(svj_geom::BuildGroup::Body);
    let mut cells = BTreeMap::<(String, i32, i32), Vec<(f32, f32, f32)>>::new();
    for t in m.indices.chunks_exact(3) {
        let v = [0, 1, 2].map(|k| &m.vertices[t[k] as usize]);
        let p: [Vec3; 3] = v.map(|q| q.pos());
        let c = (p[0] + p[1] + p[2]) / 3.0;
        let (mat, part) = (v[0].material(), v[0].part());
        let sill = mat == M::CarbonTwillSatin as u32 && c.x > 0.6 && c.y < 0.7 && c.z.abs() < 0.7;
        let diffuser = mat == M::CarbonTwillGloss as u32 && part == P::ShellStatic && c.z < -1.65 && c.y < 0.5 && c.x > 0.0;
        if !(sill || diffuser) {
            continue;
        }
        let uv: [Vec2; 3] = v.map(|q| Vec2::from(q.uv));
        let (a, b) = (p[1] - p[0], p[2] - p[0]);
        // Only the side one sees.
        if a.cross(b).dot(Vec3::new(1.0, 0.3, 0.0)) < 0.0 {
            continue;
        }
        let area = a.cross(b).length();
        if area < 1e-9 {
            continue;
        }
        let x = a.normalize();
        let y = (a.cross(b) / area).cross(x);
        let flat = Mat2::from_cols(Vec2::new(a.dot(x), a.dot(y)), Vec2::new(b.dot(x), b.dot(y)));
        let j = Mat2::from_cols(uv[1] - uv[0], uv[2] - uv[0]) * flat.inverse();
        let g = j.transpose() * j;
        let (tr, d) = (g.x_axis.x + g.y_axis.y, g.determinant());
        let r = (tr * tr / 4.0 - d).max(0.0).sqrt();
        let part_name = part.0;
        let key = if sill {
            (format!("sill {part_name}"), (c.z * 20.0).floor() as i32, (c.y * 20.0).floor() as i32)
        } else {
            ("diffuser".into(), (c.x * 10.0).floor() as i32, (c.y * 20.0).floor() as i32)
        };
        cells.entry(key).or_default().push(((tr / 2.0 + r).sqrt(), (tr / 2.0 - r).max(0.0).sqrt(), area));
    }
    for (k, v) in cells {
        let w: f32 = v.iter().map(|q| q.2).sum();
        if w < 8e-4 {
            continue;
        }
        let mean = |f: &dyn Fn(&(f32, f32, f32)) -> f32| v.iter().map(|q| f(q) * q.2).sum::<f32>() / w;
        let bad = mean(&|q| if q.0 > 1.25 || q.1 < 0.8 { 1.0 } else { 0.0 });
        println!("{:10} {:4} {:4} area {:.4} max {:.2} min {:.2} bad {:.2}", k.0, k.1, k.2, w / 2.0, mean(&|q| q.0), mean(&|q| q.1), bad);
    }
}
