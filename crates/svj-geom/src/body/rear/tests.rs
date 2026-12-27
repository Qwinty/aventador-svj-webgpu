//! Moving parts stay clear of their neighbours through the full travel of `svj-sim`'s hinges.
use crate::MeshBuffer;
use glam::{IVec3, Mat4, Quat, Vec3};
use std::collections::{HashMap, HashSet};
use svj_core::hardpoints::{cover_pose, Hinge, ALA_REAR_L, TAILPIPE_L};
use svj_core::{MaterialId as M, PartId as P};

const CELL: f32 = 0.03;

type Tri = [Vec3; 3];

/// Static triangles in a hash grid.
struct Scene {
    tris: Vec<Tri>,
    cells: HashMap<IVec3, Vec<u32>>,
}

impl Scene {
    fn new(tris: Vec<Tri>) -> Scene {
        let mut cells: HashMap<IVec3, Vec<u32>> = HashMap::new();
        for (i, t) in tris.iter().enumerate() {
            each_cell(t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]), |c| cells.entry(c).or_default().push(i as u32));
        }
        Scene { tris, cells }
    }

    /// Point where the segment passes through a triangle.
    fn pierce(&self, a: Vec3, b: Vec3) -> Option<Vec3> {
        let mut seen = HashSet::new();
        let mut hit = None;
        each_cell(a.min(b), a.max(b), |c| {
            for &i in self.cells.get(&c).into_iter().flatten() {
                if hit.is_none() && seen.insert(i) {
                    hit = cross(a, b, &self.tris[i as usize]);
                }
            }
        });
        hit
    }

    /// First clash of the moving triangles.
    fn clash(&self, moving: &[Tri], at: Mat4) -> Option<Vec3> {
        moving.iter().find_map(|t| {
            let q = t.map(|q| at.transform_point3(q));
            (0..3).find_map(|k| self.pierce(q[k], q[(k + 1) % 3]))
        })
    }
}

fn each_cell(lo: Vec3, hi: Vec3, mut f: impl FnMut(IVec3)) {
    let (a, b) = ((lo / CELL).floor().as_ivec3(), (hi / CELL).floor().as_ivec3());
    for x in a.x..=b.x {
        for y in a.y..=b.y {
            for z in a.z..=b.z {
                f(IVec3::new(x, y, z));
            }
        }
    }
}

fn cross(a: Vec3, b: Vec3, t: &Tri) -> Option<Vec3> {
    let (d, e1, e2) = (b - a, t[1] - t[0], t[2] - t[0]);
    let h = d.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-14 {
        return None;
    }
    let s = a - t[0];
    let (u, q) = (s.dot(h) / det, s.cross(e1));
    let (v, k) = (d.dot(q) / det, e2.dot(q) / det);
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&k)).then(|| a + d * k)
}

fn tris(m: &MeshBuffer, keep: impl Fn(P, u32, Vec3) -> bool) -> Vec<Tri> {
    let v = |i: u32| &m.vertices[i as usize];
    let ids = m.indices.chunks_exact(3);
    ids.filter(|t| keep(v(t[0]).part(), v(t[0]).material(), v(t[0]).pos())).map(|t| [t[0], t[1], t[2]].map(|i| v(i).pos())).collect()
}

fn swing(h: Hinge, t: f32) -> Mat4 {
    Mat4::from_translation(h.pivot) * Mat4::from_quat(Quat::from_axis_angle(h.axis, (h.angle_deg * t).to_radians())) * Mat4::from_translation(-h.pivot)
}

fn body() -> MeshBuffer {
    let mut m = MeshBuffer::default();
    crate::body::build(&mut m);
    m
}

const STEPS: usize = 10;

fn moving(p: P) -> bool {
    [P::EngineDeck, P::AlaRearL, P::AlaRearR].contains(&p)
}

fn travel(scene: &Scene, part: &[Tri], name: &str, at: impl Fn(f32) -> Mat4) -> Vec<String> {
    assert!(!part.is_empty(), "no {name}");
    let steps = (0..=STEPS).map(|i| i as f32 / STEPS as f32);
    steps.filter_map(|t| scene.clash(part, at(t)).map(|q| format!("{name} at {t:.1}: {q}"))).collect()
}

#[test]
fn flaps_move_without_touching() {
    let m = body();
    let near = Scene::new(tris(&m, |p, _, q| !moving(p) && q.x.abs() < 0.3 && q.z < -1.5));
    let faults = travel(&near, &tris(&m, |p, _, _| p == P::AlaRearL), "flap", |t| swing(ALA_REAR_L, t));
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

/// The cover leaves its clips, the roof edge, the lip and the wing without touching anything. Closed
/// it rests on the shell's own gutters and seals, so the check starts two millimetres up.
#[test]
fn the_cover_lifts_off_without_touching() {
    let m = body();
    let still = Scene::new(tris(&m, |p, _, q| !moving(p) && q.x > -0.02 && q.z < -0.6));
    let cover = tris(&m, |p, _, q| p == P::EngineDeck && q.x > -0.02);
    // Fine steps through the clips and up to the wing, then coarse ones.
    let steps = (1..=16).map(|k| k as f32 * 0.012).chain((1..=14).map(|k| 0.192 + k as f32 * 0.03));
    let faults: Vec<String> = steps.filter_map(|t| still.clash(&cover, cover_pose(t)).map(|q| format!("cover at {t:.3}: {q}"))).collect();
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

/// The engine's pipes end inside the tips with no gap to look through, and touch nothing.
#[test]
fn tips_take_over_the_exhaust_pipes() {
    let m = body();
    let mut e = MeshBuffer::default();
    crate::engine_bay::build(&mut e);
    let near = |q: Vec3| q.truncate().distance(TAILPIPE_L.truncate()) < 0.07 && q.z < -2.10;
    let pipe = tris(&e, |_, _, q| near(q));
    assert!(!pipe.is_empty());
    let end = pipe.iter().flatten().map(|q| q.z).fold(0.0, f32::min);
    let tip = tris(&m, |p, _, q| p == P::ExhaustStatic && near(q));
    let front = tip.iter().flatten().map(|q| q.z).fold(-9.0, f32::max);
    assert!(front > end + 0.02, "tip starts at {front}, pipe ends at {end}");
    if let Some(q) = Scene::new(tip).clash(&pipe, Mat4::IDENTITY) {
        panic!("pipe and tip meet at {q}");
    }
}

/// Not a check: triangles per area of the rear, for the report.
#[test]
#[ignore]
fn count_triangles() {
    let mut shell = MeshBuffer::default();
    crate::body::build(&mut shell);
    let mut n: HashMap<String, usize> = HashMap::new();
    for t in shell.indices.chunks_exact(3) {
        *n.entry(format!("{:?}", shell.vertices[t[0] as usize].part())).or_default() += 1;
    }
    let mut n: Vec<_> = n.into_iter().collect();
    n.sort();
    for (p, k) in n {
        println!("part {p} {k}");
    }
}

#[test]
fn nothing_at_the_tail_reaches_into_the_cabin() {
    let far: Vec<_> = tris(&body(), |_, _, _| true).into_iter().filter(|t| t.iter().any(|q| q.z < -1.9) && t.iter().any(|q| q.z > -1.2)).collect();
    assert!(far.is_empty(), "{} triangles, first {:?}", far.len(), far[0]);
}

/// The grille's plates once came out through the painted ribbon round it.
#[test]
fn nothing_comes_through_the_ribbon() {
    let mut m = MeshBuffer::default();
    super::super::build(&mut m);
    let near = |q: Vec3| (0.40..0.80).contains(&q.y) && q.z < -2.0;
    let scene = Scene::new(tris(&m, |_, mat, q| mat != M::BodyPaint as u32 && near(q)));
    let paint = |mat: u32, part: P| mat == M::BodyPaint as u32 && [P::TailSkin, P::FlankSkin, P::FlankSkin.nth(1)].contains(&part);
    let mut seen = 0;
    for t in m.indices.chunks_exact(3) {
        let v = [t[0], t[1], t[2]].map(|i| &m.vertices[i as usize]);
        let c = v.iter().map(|v| v.pos()).sum::<Vec3>() / 3.0;
        // Well inside the ribbon: its edges stand against their neighbours.
        if !paint(v[0].material(), v[0].part()) || !(0.53..0.66).contains(&c.y) || c.z > -2.09 || c.x.abs() < 0.36 {
            continue;
        }
        seen += 1;
        let n = (v[1].pos() - v[0].pos()).cross(v[2].pos() - v[0].pos()).normalize_or_zero();
        let hit = scene.pierce(c + n * 0.0002, c + n * 0.004);
        assert!(hit.is_none(), "something stands on the paint at {:?}", hit.unwrap());
    }
    assert!(seen > 200, "{seen} faces checked");
}
