//! Centre-lock nut and the bull crest on its cap.
use super::rim::Rim;
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use std::collections::HashMap;
use svj_core::{MaterialId as M, PartId};

pub fn build(m: &mut MeshBuffer, rim: &Rim, part: PartId) {
    let s = Surf::new(M::CenterLockAnodized, part);
    let r = rim.hub_r - 0.0028;
    let z = rim.face(rim.hub_r);
    let at = Mat4::from_translation(Vec3::Z * z);
    // Safety collar with turned steps.
    let collar = [
        (v2(r, -0.012), 0.0), (v2(r, -0.0012), 0.0010), (v2(r - 0.0030, -0.0002), 0.0006), (v2(0.0405, -0.0002), 0.0008), (v2(0.0395, -0.0040), 0.0006),
        (v2(0.0240, -0.0040), 0.0),
    ];
    lathe(m, s, at, &fillet(&collar, 3, false), 96);

    // Drive fins: a crown of wedges that slope down and run out to a point.
    let fins = 24;
    let tooth = [v2(-0.5, 0.0), v2(0.5, 0.0), v2(0.40, 0.90), v2(0.30, 1.0), v2(-0.30, 1.0), v2(-0.40, 0.90)];
    for i in 0..fins {
        let d = Vec2::from_angle(i as f32 / fins as f32 * TAU);
        let path: Vec<Vec3> = (0..=5).map(|j| at.transform_point3((d * (0.0242 + 0.0150 * j as f32 / 5.0)).extend(-0.0050))).collect();
        sweep_scaled(m, s, &path, &tooth, Vec3::Z, |t| Vec2::new(0.0006 + 0.0052 * (1.0 - t.powf(2.6)), 0.0128 - 0.0084 * t.powf(1.6)));
    }

    // Carbon disc in a thin raised rim, with the crest.
    let cup = [(v2(0.0250, -0.004), 0.0), (v2(0.0250, 0.0102), 0.0008), (v2(0.0238, 0.0102), 0.0005), (v2(0.0234, 0.0080), 0.0), (v2(0.0, 0.0080), 0.0)];
    lathe(m, s, at, &fillet(&cup, 3, false), 72);
    extrude(m, s.with(M::CarbonTwillSatin), shift(at, 0.0, 0.0, 0.0070), &circle(Vec2::ZERO, 0.0235, 72), &[], 0.0024, 0.0);
    crest(m, s, shift(at, 0.0, 0.0, 0.0092), 0.0375);
}

/// Shield with a domed frame, the name along its arched top and the bull in relief. `h` is the
/// shield's height. Origin at its centre, facing local +Z.
pub fn crest(m: &mut MeshBuffer, s: Surf, at: Mat4, h: f32) {
    shield(m, s, at, h, 0.36, 5);
}

/// The same crest for the nose, where it is seen from close by: finer, in a black housing.
pub fn crest_fine(m: &mut MeshBuffer, s: Surf, at: Mat4, h: f32) {
    let u = h / SHIELD_H;
    let housing: Vec<Vec2> = shield_outline(-0.70).iter().map(|p| *p * u).collect();
    extrude(m, s.with(M::BadgeBlackEnamel), shift(at, 0.0, 0.0, -0.60 * u), &housing, &[], 1.20 * u, 0.20 * u);
    shield(m, s, at, h, 0.20, 10);
}

/// Height of the shield in the units its shapes are drawn in.
pub const SHIELD_H: f32 = 42.0;
/// The top edge and the name lie on circles about this point below the shield's centre.
const ARCH: f32 = -24.0;
const FRAME: f32 = 1.9;

/// Outline of the shield, `d` inside its edge, counter-clockwise from the tip. The number of
/// points does not depend on `d`.
pub fn shield_outline(d: f32) -> Vec<Vec2> {
    let side = [
        [0.0, -21.0], [5.1, -16.4], [7.6, -13.7], [10.1, -10.8], [12.8, -7.2], [15.1, -2.9], [16.8, 3.0], [17.5, 8.4], [17.75, 13.0], [17.5, 17.46],
    ];
    let mut half: Vec<Vec2> = spline(&side.map(|p| Vec3::new(p[0], p[1], 0.0)), 3).iter().map(|p| p.truncate()).collect();
    let corner = half.len() - 1;
    let a = (17.5f32 / (21.0 - ARCH)).asin();
    half.extend((1..=6).map(|i| v2(0.0, ARCH) + dir(a * (1.0 - i as f32 / 6.0)) * (21.0 - ARCH)));
    let last = half.len() - 1;
    let mut all = half.clone();
    all.extend(half[1..last].iter().rev().map(|p| v2(-p.x, p.y)));
    let n = all.len();
    let r = 1.3 - 0.5 * d;
    let sharp = |i: usize| i == 0 || i == corner || i == n - corner;
    let points: Vec<(Vec2, f32)> = offset(&all, -d).into_iter().enumerate().map(|(i, p)| (p, if sharp(i) { r } else { 0.0 })).collect();
    fillet(&points, 5, true)
}

fn shield(m: &mut MeshBuffer, s: Surf, at: Mat4, h: f32, step: f32, dome: usize) {
    let gold = s.with(M::BadgeGold);
    let u = h / SHIELD_H;
    let mut local = MeshBuffer::default();

    // Frame: a flank, a half round and the inner edge sunk into the enamel.
    let mut section = vec![v2(0.0, 0.0)];
    section.extend((0..=dome).map(|i| {
        let a = PI * i as f32 / dome as f32;
        v2(FRAME * 0.5 * (1.0 - a.cos()), 0.70 + 0.95 * a.sin())
    }));
    let rows: Vec<Vec<Vec2>> = section.iter().map(|q| shield_outline(q.x)).collect();
    let n = rows[0].len();
    grid(&mut local, gold, n, section.len(), true, |i, j| (rows[j][i % n].extend(section[j].y), v2(i as f32 * 0.5, section[j].x)));
    extrude(&mut local, s.with(M::BadgeBlackEnamel), Mat4::IDENTITY, &shield_outline(FRAME - 0.35), &[], 0.75, 0.0);

    // The letters stand upright on the arch.
    let mid = 40.3;
    let mut name = TextStyle { weight: 0.175, tracking: 0.07, max_seg: 1.2, ..TextStyle::block(3.8, 0.75) };
    name.width = 28.8 / text_width("LAMBORGHINI", &name);
    name.width *= 28.8 / text_width("LAMBORGHINI", &name);
    text_mapped(&mut local, gold, "LAMBORGHINI", &name, |p| (v2(0.0, ARCH) + dir(p.x / mid) * (mid + p.y)).extend(0.60 + p.z));
    bull(&mut local, gold, step);
    m.append(&local, at * Mat4::from_scale(Vec3::splat(u)));
}

fn dir(a: f32) -> Vec2 {
    v2(a.sin(), a.cos())
}

/// The bull seen from in front and to its left: back and hump at the top, head down on the right,
/// legs braced to the left, tail thrown over the back. Each form is a centre line of points
/// (x, y, radius, height).
const BULL: &[&[[f32; 4]]] = &[
    // Hump and back, from the rump down to the chest.
    &[[5.4, 7.9, 1.48, 0.9], [3.4, 7.7, 2.30, 1.7], [2.5, 5.8, 3.61, 2.1], [2.3, 3.4, 4.43, 2.2], [1.8, 0.8, 4.26, 2.0], [1.4, -1.6, 3.28, 1.7]],
    // Near shoulder and flank.
    &[[1.2, 8.5, 1.15, 1.0], [-0.5, 6.2, 1.80, 1.5], [-1.9, 3.5, 2.13, 1.7], [-2.9, 0.8, 2.21, 1.7], [-3.5, -1.3, 1.80, 1.6]],
    // Far flank.
    &[[5.7, 6.9, 1.15, 1.0], [6.8, 4.8, 1.64, 1.3], [7.5, 2.0, 1.64, 1.4], [7.1, -0.5, 1.48, 1.4]],
    // Far foreleg, straight down on the right.
    &[[6.9, 0.0, 1.64, 1.5], [6.9, -2.1, 1.19, 1.5], [7.3, -3.9, 0.78, 1.2], [6.9, -5.7, 0.66, 1.0], [6.8, -6.7, 0.82, 1.1], [7.5, -7.4, 0.61, 0.8]],
    // Long leg braced to the left.
    &[[-2.9, 1.3, 1.97, 1.9], [-4.3, -1.3, 1.64, 1.9], [-5.3, -3.6, 1.07, 1.6], [-6.2, -5.7, 0.70, 1.2], [-6.9, -7.0, 0.70, 1.1], [-7.4, -8.1, 0.90, 1.1], [-8.1, -9.0, 0.57, 0.7]],
    // Second leg.
    &[[-1.0, -0.5, 1.97, 1.7], [-2.2, -3.2, 1.39, 1.6], [-3.1, -5.2, 0.86, 1.2], [-3.7, -6.4, 0.70, 1.0], [-4.3, -7.2, 0.90, 1.0], [-5.1, -7.7, 0.49, 0.7]],
    // Third leg, bent.
    &[[0.8, -2.3, 1.64, 1.4], [0.0, -4.3, 0.98, 1.2], [-0.7, -5.7, 0.74, 1.0], [-1.5, -6.4, 0.78, 0.9], [-2.2, -6.8, 0.41, 0.6]],
    // Neck and forehead down to the muzzle.
    &[[4.2, 3.1, 1.80, 2.4], [3.7, 1.2, 2.46, 2.9], [3.4, -0.8, 2.54, 3.2], [3.2, -2.7, 2.05, 3.1], [3.2, -4.4, 1.56, 3.0], [3.1, -5.6, 1.31, 2.9], [3.0, -6.2, 0.98, 2.6]],
    // Cheek.
    &[[4.6, -0.5, 1.15, 3.1], [4.4, -2.1, 1.07, 3.1], [3.8, -3.5, 0.74, 2.9]],
    // Curls between the horns.
    &[[2.2, 1.0, 0.74, 2.9], [3.0, 1.4, 0.90, 3.3], [4.0, 1.4, 0.90, 3.3], [4.9, 1.0, 0.66, 3.0]],
    // Near horn.
    &[[5.4, 0.4, 0.57, 2.9], [6.6, -0.2, 0.74, 3.0], [8.2, -1.0, 0.69, 2.5], [9.6, -1.5, 0.54, 1.9], [10.5, -1.3, 0.38, 1.5], [10.9, -0.6, 0.18, 1.1]],
    // Far horn.
    &[[1.5, 0.1, 0.49, 2.9], [0.4, -0.2, 0.57, 2.8], [-0.6, -0.1, 0.44, 2.5], [-1.3, 0.6, 0.21, 2.2]],
    // Ears.
    &[[5.6, -0.8, 0.49, 2.9], [6.4, -1.5, 0.57, 2.7], [7.0, -2.4, 0.41, 2.2], [7.2, -2.9, 0.18, 1.8]],
    // Ear on the far side.
    &[[1.2, -0.7, 0.49, 3.2], [0.4, -1.2, 0.49, 2.8], [-0.1, -1.8, 0.25, 2.3]],
    // Muscle over the shoulder.
    &[[0.5, 8.0, 0.49, 1.9], [-0.7, 5.8, 0.82, 2.5], [-1.4, 3.7, 0.98, 2.7], [-1.1, 1.7, 0.82, 2.6], [-0.3, 0.3, 0.41, 2.2]],
    // Ridge of the spine.
    &[[5.1, 8.5, 0.49, 1.6], [3.6, 7.1, 0.66, 2.5], [2.9, 5.1, 0.74, 3.0], [3.2, 3.1, 0.66, 3.0]],
    // Fold behind the neck.
    &[[5.7, 6.5, 0.49, 1.7], [6.5, 4.4, 0.74, 2.2], [6.6, 2.4, 0.74, 2.4], [6.0, 1.0, 0.49, 2.4]],
    // Folds over the ribs.
    &[[1.3, 6.5, 0.41, 2.5], [0.6, 4.6, 0.57, 2.8], [0.7, 2.6, 0.57, 2.8], [1.3, 1.3, 0.33, 2.6]],
    // Knee and thigh of the long leg.
    &[[-3.2, 0.6, 0.66, 2.4], [-4.1, -1.3, 0.74, 2.5], [-5.0, -3.0, 0.57, 2.1], [-5.6, -4.3, 0.33, 1.7]],
    // Tail.
    &[[6.2, 6.9, 0.66, 1.2], [7.1, 8.6, 0.52, 1.0], [6.7, 10.0, 0.49, 1.0], [4.9, 10.9, 0.48, 1.0], [2.5, 11.1, 0.48, 1.0], [0.5, 11.1, 0.51, 1.0], [-1.0, 11.8, 0.54, 1.0], [-0.8, 12.8, 0.54, 1.0], [0.9, 13.1, 0.57, 1.1], [2.8, 12.9, 0.52, 1.0], [4.3, 12.3, 0.25, 0.6]],
];

/// The bull as one relief: every point stands as high as the forms above it, blended, so limbs and
/// muscles run into each other like in a casting. The net is `step` wide and follows the silhouette.
fn bull(m: &mut MeshBuffer, s: Surf, step: f32) {
    const PER: usize = 4;
    let forms: Vec<Vec<(Vec3, f32)>> = BULL
        .iter()
        .map(|line| {
            let path = spline(&line.iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect::<Vec<_>>(), PER);
            let height = |i: usize| {
                let (a, b) = (line[i / PER][3], line[(i / PER + 1).min(line.len() - 1)][3]);
                a + (b - a) * (i % PER) as f32 / PER as f32
            };
            path.into_iter().enumerate().map(|(i, p)| (p, height(i))).collect()
        })
        .collect();
    // How far inside the silhouette (0 on it, 1 on a centre line), and the height.
    let field = |q: Vec2| -> (f32, f32) {
        let (mut inside, mut sum) = (-1.0f32, 0.0f32);
        for line in &forms {
            let mut top = 0.0f32;
            for w in line.windows(2) {
                let (a, b) = (w[0].0.truncate(), w[1].0.truncate());
                let t = ((q - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
                let mix = |a: f32, b: f32| a + (b - a) * t;
                let (r, h) = (mix(w[0].0.z, w[1].0.z), mix(w[0].1, w[1].1));
                let k = 1.0 - (q.distance(a.lerp(b, t)) / r).powi(2);
                inside = inside.max(k);
                if k > 0.0 {
                    // Round like a wire as far as the form is thick; the rest rises gently.
                    let round = h.min(0.45 * r);
                    top = top.max(round * k.sqrt() + (h - round) * k * (2.0 - k));
                }
            }
            sum += top.powi(7);
        }
        (inside - 0.10, sum.powf(1.0 / 7.0))
    };
    let lo = v2(-12.0, -13.0);
    let (nx, ny) = ((24.0 / step) as usize, (27.0 / step) as usize);
    let id = |i: usize, j: usize| j * (nx + 1) + i;
    let mut pos: Vec<Vec2> = (0..=ny).flat_map(|j| (0..=nx).map(move |i| lo + v2(i as f32, j as f32) * step)).collect();
    let depth: Vec<f32> = pos.iter().map(|q| field(*q).0).collect();
    let cross = |a: Vec2, b: Vec2| {
        // From inside to outside.
        let (mut p, mut q) = (a, b);
        for _ in 0..12 {
            let c = p.lerp(q, 0.5);
            if field(c).0 > 0.0 { p = c } else { q = c }
        }
        p.lerp(q, 0.5)
    };
    // Nodes close to the silhouette move onto it, so that no slivers are cut.
    const NEAR: [(i32, i32); 6] = [(1, 0), (0, 1), (1, 1), (-1, 0), (0, -1), (-1, -1)];
    let mut on = vec![false; pos.len()];
    let grid_pos = pos.clone();
    for j in 1..ny {
        for i in 1..nx {
            let k = id(i, j);
            let best = NEAR
                .iter()
                .map(|(a, b)| id((i as i32 + a) as usize, (j as i32 + b) as usize))
                .filter(|&o| (depth[o] > 0.0) != (depth[k] > 0.0))
                .map(|o| if depth[k] > 0.0 { cross(grid_pos[k], grid_pos[o]) } else { cross(grid_pos[o], grid_pos[k]) })
                .min_by(|a, b| a.distance(grid_pos[k]).total_cmp(&b.distance(grid_pos[k])));
            if let Some(q) = best.filter(|q| q.distance(grid_pos[k]) < 0.32 * step) {
                pos[k] = q;
                on[k] = true;
            }
        }
    }

    // Triangles, with cut edges shared.
    let mut cuts: HashMap<(usize, usize), usize> = HashMap::new();
    let mut tris: Vec<[usize; 3]> = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            for t in [[id(i, j), id(i + 1, j), id(i + 1, j + 1)], [id(i, j), id(i + 1, j + 1), id(i, j + 1)]] {
                let within = |k: usize| !on[k] && depth[k] > 0.0;
                let without = |k: usize| !on[k] && depth[k] <= 0.0;
                if t.iter().all(|&k| on[k]) {
                    if field((pos[t[0]] + pos[t[1]] + pos[t[2]]) / 3.0).0 > 0.0 {
                        tris.push(t);
                    }
                    continue;
                }
                if !t.iter().any(|&k| within(k)) {
                    continue;
                }
                let mut poly: Vec<usize> = Vec::new();
                for e in 0..3 {
                    let (a, b) = (t[e], t[(e + 1) % 3]);
                    if !without(a) {
                        poly.push(a);
                    }
                    if (within(a) && without(b)) || (without(a) && within(b)) {
                        let (p, q) = if within(a) { (a, b) } else { (b, a) };
                        let c = *cuts.entry((p, q)).or_insert_with(|| {
                            pos.push(cross(grid_pos[p], grid_pos[q]));
                            pos.len() - 1
                        });
                        poly.push(c);
                    }
                }
                for k in 1..poly.len() - 1 {
                    tris.push([poly[0], poly[k], poly[k + 1]]);
                }
            }
        }
    }

    let lift = |q: Vec2| q.extend(0.70 + field(q).1);
    let mut top: HashMap<usize, (Vec3, Vec3)> = HashMap::new();
    let mut rim: HashMap<(usize, usize), ()> = HashMap::new();
    for t in &tris {
        let p = t.map(|k| lift(pos[k]));
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        for e in 0..3 {
            top.entry(t[e]).or_insert((p[e], Vec3::ZERO)).1 += n;
            if rim.remove(&(t[(e + 1) % 3], t[e])).is_none() {
                rim.insert((t[e], t[(e + 1) % 3]), ());
            }
        }
    }
    let put = |m: &mut MeshBuffer, p: Vec3, n: Vec3| {
        let n = n.normalize_or(Vec3::Z);
        m.vertex(p, n, (Vec3::X - n * n.x).normalize_or(Vec3::Y), p.truncate(), s.mat, s.part)
    };
    let mut keys: Vec<usize> = top.keys().copied().collect();
    keys.sort_unstable();
    let index: HashMap<usize, u32> = keys.iter().map(|k| (*k, put(m, top[k].0, top[k].1))).collect();
    for t in &tris {
        m.tri(index[&t[0]], index[&t[1]], index[&t[2]]);
    }
    // Wall down into the enamel.
    let mut edges: Vec<(usize, usize)> = rim.into_keys().collect();
    edges.sort_unstable();
    let mut out: HashMap<usize, Vec3> = HashMap::new();
    for &(a, b) in &edges {
        let d = pos[b] - pos[a];
        for k in [a, b] {
            *out.entry(k).or_default() += v2(d.y, -d.x).extend(0.0);
        }
    }
    let mut wall: HashMap<usize, [u32; 2]> = HashMap::new();
    for &(a, b) in &edges {
        let [a, b] = [a, b].map(|k| *wall.entry(k).or_insert_with(|| [top[&k].0, pos[k].extend(0.60)].map(|p| put(m, p, out[&k]))));
        m.quad(a[1], b[1], b[0], a[0]);
    }
}
