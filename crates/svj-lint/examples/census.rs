//! Where the triangles are and who can see them: per part, and per shape (copies counted together).
//!   cargo run --release -p svj-lint --example census -- OUT_DIR [SAMPLES_PER_PART] [group,group | all] [RAYS]
//! The whole car is always there to hide things; the groups say which are counted.
//! Writes parts.csv, shapes.csv, solids.csv and vertices.csv; docs/LINT.md explains the columns.
//! "Seen" is found with rays from points on the triangles, so a "never" is a suspicion to be proved with pictures.
#[allow(dead_code)]
#[path = "../src/model.rs"]
mod model;

use glam::Vec3;
use model::{part_name, Model, Solid};
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use std::{fmt::Write, time::Instant};
use svj_core::{AudioStateSnapshot, ControlState, MaterialId, PartId, XrayRole};
use svj_geom::BuildGroup;
use svj_preview::{set_pose_keys, spare, Scene};
use svj_sim::{compute_pose, rest_pose};

const LIFT: f32 = 5e-5;
/// First way in which a triangle is seen, in this order.
const WAYS: [&str; 7] = ["closed", "open", "seat", "no_body", "inside", "flying", "never"];
const NEVER: u8 = 6;

/// Parts that fly off as one piece: `PIECES` in web/src/departure.ts.
const PIECES: [&[u16]; 12] = [
    &[18],
    &[19, 30, 31, 32, 33],
    &[16, 26, 28],
    &[17, 27, 29],
    &[12, 22, 23],
    &[212, 11, 20, 21],
    &[218, 219],
    &[213],
    &[214],
    &[215, 24],
    &[216, 25],
    &[1, 217],
];
/// These fade where they are, after the panels have gone.
const FADES: [u16; 12] = [220, 2, 0, 4, 241, 156, 34, 35, 36, 37, 38, 39];
const TUB: [u16; 3] = [221, 222, 253];
/// Only there while the body leaves or is gone.
const COMES: [u16; 2] = [253, 254];

fn role(p: u16) -> XrayRole {
    PartId(p).info().2
}
fn usual(p: u16) -> bool {
    role(p) != XrayRole::XrayOnly && !COMES.contains(&p)
}
fn flies(p: u16) -> bool {
    PIECES.iter().any(|q| q.contains(&p))
}
fn mechanics(p: u16) -> bool {
    !flies(p) && !FADES.contains(&p)
}

fn clear(material: u32) -> bool {
    use MaterialId as M;
    [M::WindowGlass, M::WindowGlassTinted, M::DoorGlass, M::EngineGlass, M::LampLensClear, M::LampLensRed, M::LampCell, M::ProjectorLens]
        .iter()
        .any(|&m| m as u32 == material)
}

/// By anything that is not glass.
fn blocked(scene: &Scene, mut o: Vec3, d: Vec3, mut reach: f32) -> bool {
    for _ in 0..24 {
        match scene.trace(o, d, reach) {
            None => return false,
            Some(h) if !clear(h.material) => return true,
            Some(h) => {
                o += d * (h.t + 2e-5);
                reach -= h.t + 2e-5;
            }
        }
    }
    true
}

/// Out of the car, directly or by the mirror image in the floor.
fn escapes(scene: &Scene, o: Vec3, d: Vec3) -> bool {
    let down = if d.y < 0.0 { (-o.y / d.y).max(0.0) } else { f32::MAX };
    if down > 9.0 {
        return !blocked(scene, o, d, 9.0);
    }
    if blocked(scene, o, d, down) {
        return false;
    }
    let at = o + d * down;
    !blocked(scene, Vec3::new(at.x, 1e-4, at.z), Vec3::new(d.x, -d.y, d.z), 9.0)
}

struct Sample {
    solid: u32,
    tri: u32,
    seen: u8,
}

fn hash(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Points and directions on both sides of a triangle, in the space of its part.
fn rays(s: &Solid, tri: u32, seed: u32, count: u32) -> impl Iterator<Item = (Vec3, Vec3)> {
    let [a, b, c] = s.tri(tri);
    let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
    let (t, u) = n.any_orthonormal_pair();
    (0..count * 2).map(move |i| {
        let side = if i % 2 == 0 { n } else { -n };
        let (mut x, mut y) = (hash(seed, i * 4), hash(seed, i * 4 + 1));
        if x + y > 1.0 {
            (x, y) = (1.0 - x, 1.0 - y);
        }
        // Even over the half sphere: slits are looked through at any angle.
        let z = ((i / 2) as f32 + hash(seed, i * 4 + 2)) / count as f32;
        let (sn, cs) = (hash(seed, i * 4 + 3) * core::f32::consts::TAU).sin_cos();
        let r = (1.0 - z * z).max(0.0).sqrt();
        (a + (b - a) * x + (c - a) * y + side * LIFT, t * (r * cs) + u * (r * sn) + side * z)
    })
}

/// How far the true surface may be from a triangle, going by its corner normals, in metres.
fn bend(s: &Solid, t: [u32; 3]) -> f32 {
    (0..3)
        .map(|k| {
            let (a, b) = (&s.vertices[t[k] as usize], &s.vertices[t[(k + 1) % 3] as usize]);
            a.pos().distance(b.pos()) * a.n().dot(b.n()).clamp(-1.0, 1.0).acos() / 8.0
        })
        .fold(0.0, f32::max)
}

fn middle(v: &mut [f32]) -> f32 {
    let k = v.len() / 2;
    if v.is_empty() { 0.0 } else { *v.select_nth_unstable_by(k, f32::total_cmp).1 }
}

#[derive(Default)]
struct Row {
    group: &'static str,
    parts: FxHashSet<u16>,
    material: u32,
    solids: usize,
    tris: usize,
    area: f32,
    edges: Vec<f32>,
    longest: f32,
    bends: Vec<f32>,
    /// Triangles that are left when all that say nothing are gone.
    needed: usize,
    size: f32,
    at: Vec3,
    seen: [u32; 7],
}

impl Row {
    fn add(&mut self, s: &Solid, seen: &[u32; 7], needed: usize) {
        if self.solids == 0 {
            (self.group, self.material, self.at) = (group_name(s), s.material, s.centre());
        }
        self.parts.insert(s.part);
        self.solids += 1;
        self.tris += s.tris.len();
        self.area += s.area;
        self.size = self.size.max(s.diagonal());
        self.needed += needed;
        for &t in &s.tris {
            for k in 0..3 {
                let l = s.p(t[k]).distance(s.p(t[(k + 1) % 3]));
                self.longest = self.longest.max(l);
                self.edges.push(l);
            }
            self.bends.push(bend(s, t));
        }
        (0..7).for_each(|i| self.seen[i] += seen[i]);
    }

    const HEAD: &str = "triangles,solids,size_mm,area_cm2,tris_per_cm2,edge_median_mm,edge_longest_mm,bend_median_um,share_bend_under_5um,needed_for_50um,closed,open,seat,no_body,inside,flying,never,samples";

    fn columns(&mut self) -> String {
        let n = self.seen.iter().sum::<u32>();
        let cm2 = self.area * 1e4;
        let fine = self.bends.iter().filter(|&&b| b < 5e-6).count() as f32 / self.bends.len().max(1) as f32;
        let mut out = format!(
            "{},{},{:.1},{cm2:.2},{:.1},{:.3},{:.1},{:.1},{fine:.2},{}",
            self.tris,
            self.solids,
            self.size * 1e3,
            self.tris as f32 / cm2.max(1e-6),
            middle(&mut self.edges) * 1e3,
            self.longest * 1e3,
            middle(&mut self.bends) * 1e6,
            self.needed
        );
        self.seen.iter().for_each(|&s| write!(out, ",{:.3}", s as f32 / n.max(1) as f32).unwrap());
        write!(out, ",{n}").unwrap();
        out
    }
}

fn group_name(s: &Solid) -> &'static str {
    BuildGroup::ALL[s.group as usize].1
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().expect("OUT_DIR").clone();
    let per_part: usize = args.get(1).map_or(1500, |n: &String| n.parse().unwrap());
    let wanted: Vec<&str> = args.get(2).filter(|list| *list != "all").map_or_else(Vec::new, |list| list.split(',').collect());
    rayon::ThreadPoolBuilder::new().num_threads(4).build_global().unwrap();
    std::fs::create_dir_all(&out).unwrap();
    let start = Instant::now();
    let mut scene = Scene::build(&BuildGroup::ALL[1..].iter().map(|g| g.0).collect::<Vec<_>>());
    vertices(&scene, &out);
    let mut m = Model::new(&scene.groups);
    if !wanted.is_empty() {
        m.solids.retain(|s| wanted.contains(&group_name(s)));
    }
    println!("{:.1} s: {} solids", start.elapsed().as_secs_f32(), m.solids.len());

    let mut of_part: FxHashMap<u16, usize> = FxHashMap::default();
    m.solids.iter().for_each(|s| *of_part.entry(s.part).or_default() += s.tris.len());
    let mut samples = Vec::new();
    let mut count: FxHashMap<u16, usize> = FxHashMap::default();
    for (i, s) in m.solids.iter().enumerate() {
        // A part with many triangles gets more samples, or its small pieces get none.
        let every = (of_part[&s.part] / per_part).clamp(1, 24);
        let c = count.entry(s.part).or_default();
        for t in 0..s.tris.len() {
            if *c % every == 0 {
                samples.push(Sample { solid: i as u32, tri: t as u32, seen: NEVER });
            }
            *c += 1;
        }
    }
    println!("{} samples", samples.len());
    // Rays to each side of a triangle, per pose.
    let rays: u32 = args.get(3).map_or(20, |n| n.parse().unwrap());
    look(&mut scene, &m, &mut samples, rays, start);
    write_tables(&m, &samples, &out);
    println!("{:.1} s", start.elapsed().as_secs_f32());
}

fn look(scene: &mut Scene, m: &Model, samples: &mut [Sample], count: u32, start: Instant) {
    type Shows = Box<dyn Fn(u16) -> bool + Sync>;
    let wide = "door=1,deck=1,hood=1,intake=1,cover=1,ala=1,flaps=1,throttle=1,brake=1";
    let mut looks: Vec<(u8, &str, Shows)> = vec![
        (0, "", Box::new(usual)),
        (0, "steer=0.55,travel=-0.035,wheel=1.1,gear=2", Box::new(usual)),
        (0, "steer=-0.55,travel=0.035,wheel=2.3", Box::new(usual)),
        (1, wide, Box::new(usual)),
        (1, "door=0.4,deck=0.4,hood=0.4,cover=0.4,intake=0.5,lift=1,ala=0.5,button=1", Box::new(usual)),
        (2, "", Box::new(usual)),
        (2, "door=1,cover=1,steer=0.4,throttle=1,brake=1", Box::new(usual)),
        (3, "", Box::new(|p| mechanics(p) && role(p) != XrayRole::XrayOnly)),
        (3, "theta=2.1,wheel=0.7", Box::new(|p| mechanics(p) && role(p) != XrayRole::XrayOnly && !TUB.contains(&p))),
        // The cabin and the liners in the moment in which they fade.
        (3, "", Box::new(|p| !flies(p) && role(p) != XrayRole::XrayOnly)),
    ];
    for pose in ["", "theta=2.1,gear=3,input=1,throttle=1,plates=1,clutch=1", "theta=5.3,gear=6,input=2", "theta=9.4,gear=-1"] {
        looks.push((4, pose, Box::new(|p| mechanics(p) && role(p) != XrayRole::GlassCasing)));
    }
    for own in PIECES {
        looks.push((5, "", Box::new(move |p| own.contains(&p))));
    }
    let eyes: Vec<Vec3> = (0..24)
        .map(|i| {
            let side = if i % 2 == 0 { 0.37 } else { -0.37 };
            Vec3::new(side, 0.955, -0.17) + (Vec3::new(hash(i, 1), hash(i, 2), hash(i, 3)) - 0.5) * 0.1
        })
        .collect();

    for (n, (way, keys, shows)) in looks.iter().enumerate() {
        let (mut control, mut snap) = (ControlState::default(), AudioStateSnapshot::default());
        set_pose_keys(keys, &mut control, &mut snap);
        let mut pose = rest_pose();
        compute_pose(&control, &snap, &mut pose);
        scene.set_pose(&pose, |p| shows(p as u16));
        let scene = &*scene;
        samples.par_iter_mut().with_min_len(64).for_each(|x| {
            let s = &m.solids[x.solid as usize];
            if x.seen != NEVER || !shows(s.part) {
                return;
            }
            let to_world = pose[s.part as usize];
            let seed = x.solid.wrapping_mul(7919) ^ x.tri.wrapping_mul(104_729) ^ (n as u32).wrapping_mul(1_299_709);
            let seen = rays(s, x.tri, seed, count).enumerate().any(|(i, (o, d))| {
                let o = to_world.transform_point3(o);
                if *way == 2 {
                    let to = eyes[i / 2 % eyes.len()] - o;
                    return !blocked(scene, o, to.normalize(), to.length());
                }
                escapes(scene, o, to_world.transform_vector3(d))
            });
            if seen {
                x.seen = *way;
            }
        });
        println!("{:.1} s: {} {keys}", start.elapsed().as_secs_f32(), WAYS[*way as usize]);
    }
}

fn write_tables(m: &Model, samples: &[Sample], out: &str) {
    let mut seen = vec![[0u32; 7]; m.solids.len()];
    samples.iter().for_each(|x| seen[x.solid as usize][x.seen as usize] += 1);
    let mut parts: FxHashMap<(u32, u16), Row> = FxHashMap::default();
    let mut shapes: FxHashMap<(u32, u64), Row> = FxHashMap::default();
    let mut list = String::from("group,part,nth,material,shape,watertight,triangles,size_mm,area_cm2,x,y,z,never,samples\n");
    let needed: Vec<usize> = m.solids.par_iter().map(|s| spare::needed(&s.vertices, s.tris.clone(), spare::Limits::UNSEEN).len()).collect();
    for ((s, seen), &needed) in m.solids.iter().zip(&seen).zip(&needed) {
        parts.entry((s.group as u32, s.part)).or_default().add(s, seen, needed);
        shapes.entry((s.group as u32, s.shape)).or_default().add(s, seen, needed);
        let (c, n) = (s.centre(), seen.iter().sum::<u32>());
        let never = seen[NEVER as usize] as f32 / n.max(1) as f32;
        let name = part_name(s.part);
        writeln!(
            list,
            "{},{name},{},{},{:016x},{},{},{:.1},{:.2},{:.3},{:.3},{:.3},{never:.2},{n}",
            group_name(s),
            s.nth,
            s.material_name(),
            s.shape,
            s.closed as u8,
            s.tris.len(),
            s.diagonal() * 1e3,
            s.area * 1e4,
            c.x,
            c.y,
            c.z
        )
        .unwrap();
    }
    std::fs::write(format!("{out}/solids.csv"), list).unwrap();

    let table = |name: &str, first: &str, mut rows: Vec<(String, Row)>| {
        rows.sort_by_key(|r| std::cmp::Reverse(r.1.tris));
        let mut text = format!("{first},{}\n", Row::HEAD);
        for (key, mut r) in rows {
            writeln!(text, "{key},{}", r.columns()).unwrap();
        }
        std::fs::write(format!("{out}/{name}.csv"), text).unwrap();
    };
    table("parts", "group,part,role", parts.into_iter().map(|((_, p), r)| (format!("{},{},{:?}", r.group, part_name(p), role(p)), r)).collect());
    let shapes = shapes.into_iter().map(|((_, h), r)| {
        let mut p: Vec<u16> = r.parts.iter().copied().collect();
        p.sort_unstable();
        let mut names = p.iter().take(3).map(|&p| part_name(p)).collect::<Vec<_>>().join(" ");
        if p.len() > 3 {
            write!(names, " +{}", p.len() - 3).unwrap();
        }
        (format!("{},{names},{},{h:016x},{:.3},{:.3},{:.3}", r.group, MaterialId::ALL[r.material as usize].1, r.at.x, r.at.y, r.at.z), r)
    });
    table("shapes", "group,parts,material,shape,x,y,z", shapes.collect());
}

/// What is stored twice.
fn vertices(scene: &Scene, out: &str) {
    let rows: Vec<String> = scene
        .groups
        .par_iter()
        .map(|(g, p)| {
            let mut used = vec![false; p.vertices.len()];
            p.indices.iter().for_each(|&i| used[i as usize] = true);
            let live = || p.vertices.iter().zip(&used).filter(|v| *v.1).map(|v| v.0);
            let place = |v: &svj_core::SurfaceVertex| v.position.map(f32::to_bits);
            let n = live().count();
            let all: FxHashSet<_> = live().map(|v| (place(v), v.normal, v.tangent, v.uv.map(f32::to_bits), v.material_part)).collect();
            let some: FxHashSet<_> = live().map(|v| (place(v), v.normal, v.material_part)).collect();
            let places: FxHashSet<_> = live().map(place).collect();
            let thin = p.indices.chunks_exact(3).filter(|t| {
                let q = [0, 1, 2].map(|k| p.vertices[t[k] as usize].pos());
                (q[1] - q[0]).cross(q[2] - q[0]).length() < 1e-12
            });
            let twice = [p.vertices.len() - n, n - all.len(), n - some.len(), n - places.len(), thin.count()].map(|v| v.to_string()).join(",");
            format!("{},{},{},{twice}\n", BuildGroup::ALL[*g as usize].1, p.vertices.len(), p.indices.len() / 3)
        })
        .collect();
    let head = "group,vertices,triangles,unused,same_bits,same_but_uv_tangent,same_position,no_area\n";
    std::fs::write(format!("{out}/vertices.csv"), head.to_string() + &rows.concat()).unwrap();
}
