//! Clearances of the parts that move past this module: the wheels in their arches, and the door
//! through its swing. Left side only; the right one is its mirror image.
use crate::{build_group, BuildGroup, MeshBuffer};
use glam::{IVec3, Vec3};
use std::collections::HashMap;
use std::sync::OnceLock;
use svj_core::{AudioStateSnapshot, ControlState, MaterialId, PartId as P};
use svj_sim::{compute_pose, rest_pose, Pose};

/// Everything closer than this is looked at.
const REACH: f32 = 0.006;
/// Spacing of the points laid on the smaller side of a comparison.
const PITCH: f32 = 0.004;

/// Corners, part, material, and whether this module made it.
type Tri = ([Vec3; 3], P, u32, bool);

fn soup(m: &MeshBuffer, own_from: usize, keep: impl Fn(P, MaterialId) -> bool) -> Vec<Tri> {
    let mut out = vec![];
    for (i, t) in m.indices.chunks_exact(3).enumerate() {
        let v = [0, 1, 2].map(|k| &m.vertices[t[k] as usize]);
        if v.iter().any(|v| v.pos().x > 0.0) && keep(v[0].part(), MaterialId::ALL[v[0].material() as usize].0) {
            out.push((v.map(|v| v.pos()), v[0].part(), v[0].material() as u32, i * 3 >= own_from));
        }
    }
    out
}

fn groups(list: &[BuildGroup]) -> Vec<Tri> {
    list.iter().flat_map(|&g| soup(&build_group(g), usize::MAX, |_, _| true)).collect()
}

/// The body, and where this module's share of its indices begins.
fn body() -> &'static (MeshBuffer, usize) {
    static BODY: OnceLock<(MeshBuffer, usize)> = OnceLock::new();
    BODY.get_or_init(|| {
        let m = build_group(BuildGroup::Body);
        (m, super::OWN_FROM.load(std::sync::atomic::Ordering::SeqCst))
    })
}

fn pose(control: &ControlState, travel: f32) -> Pose {
    let mut p = rest_pose();
    compute_pose(control, &AudioStateSnapshot { suspension_travel: [travel; 4], ..Default::default() }, &mut p);
    p
}

/// Moves triangles into the frame of the body.
fn posed(tris: &[Tri], pose: &Pose) -> Vec<Tri> {
    let back = pose[P::ShellStatic.0 as usize].inverse();
    tris.iter().map(|&(t, p, m, own)| (t.map(|v| back.transform_point3(pose[p.0 as usize].transform_point3(v))), p, m, own)).collect()
}

fn cell(p: Vec3) -> IVec3 {
    (p / REACH).floor().as_ivec3()
}

fn nearest_on([a, b, c]: [Vec3; 3], p: Vec3) -> Vec3 {
    let (ab, ac) = (b - a, c - a);
    let n = ab.cross(ac);
    if n.length_squared() > 1e-20 {
        let q = p - n * ((p - a).dot(n) / n.length_squared());
        let inside = |u: Vec3, v: Vec3| (v - u).cross(q - u).dot(n) >= 0.0;
        if inside(a, b) && inside(b, c) && inside(c, a) {
            return q;
        }
    }
    let edge = |u: Vec3, v: Vec3| u + (v - u) * ((p - u).dot(v - u) / (v - u).length_squared().max(1e-20)).clamp(0.0, 1.0);
    [edge(a, b), edge(b, c), edge(c, a)].into_iter().min_by(|x, y| x.distance_squared(p).total_cmp(&y.distance_squared(p))).unwrap()
}

/// Fixed triangles in a hash of cells, to be asked for distances.
struct Solid {
    tris: Vec<Tri>,
    cells: HashMap<IVec3, Vec<u32>>,
}

impl Solid {
    fn new(tris: Vec<Tri>) -> Solid {
        let mut cells: HashMap<IVec3, Vec<u32>> = HashMap::new();
        for (i, (t, ..)) in tris.iter().enumerate() {
            let (lo, hi) = (cell(t[0].min(t[1]).min(t[2]) - REACH), cell(t[0].max(t[1]).max(t[2]) + REACH));
            let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
            for x in lo.x..=hi.x {
                for y in lo.y..=hi.y {
                    for z in lo.z..=hi.z {
                        let c = IVec3::new(x, y, z);
                        // Big flat faces: only the cells near their plane.
                        if ((c.as_vec3() + 0.5) * REACH - t[0]).dot(n).abs() < REACH * 1.9 {
                            cells.entry(c).or_default().push(i as u32);
                        }
                    }
                }
            }
        }
        Solid { tris, cells }
    }

    /// Smallest distance for every pair of materials that comes within `REACH`, and where. One of the
    /// two must be made here: how the shell's own panels pass each other is not decided in this module.
    fn close(&self, other: &[Tri], out: &mut Found) {
        for (t, part, mat, own) in other {
            let longest = t[0].distance(t[1]).max(t[1].distance(t[2])).max(t[2].distance(t[0]));
            let n = (longest / PITCH).ceil().max(1.0) as usize;
            for i in 0..=n {
                for j in 0..=n - i {
                    let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                    let p = t[0] * (1.0 - u - v) + t[1] * u + t[2] * v;
                    for &k in self.cells.get(&cell(p)).into_iter().flatten() {
                        let (corners, a, b, fixed_own) = self.tris[k as usize];
                        if !own && !fixed_own {
                            continue;
                        }
                        let d = nearest_on(corners, p).distance(p);
                        if d < REACH {
                            let e = out.entry((a, b, *part, *mat)).or_insert((f32::MAX, p));
                            if d < e.0 {
                                *e = (d, p);
                            }
                        }
                    }
                }
            }
        }
    }
}

type Found = HashMap<(P, u32, P, u32), (f32, Vec3)>;

fn list(what: &str, found: &Found, least: f32) -> Vec<String> {
    let mat = |m: u32| MaterialId::ALL[m as usize].1;
    let mut rows: Vec<_> = found.iter().filter(|f| f.1 .0 < least).collect();
    rows.sort_by(|a, b| a.1 .0.total_cmp(&b.1 .0));
    rows.iter().map(|((a, m, b, k), (d, p))| format!("{what}: {:.1} mm at {p:.3}: {} {} / {} {}", d * 1e3, a.info().0, mat(*m), b.info().0, mat(*k))).collect()
}

/// Wheels and suspension against liners, floor and paint, over the full range of steering and travel.
fn arch(steers: &[f32]) {
    const LEAST: f32 = 0.0020;
    let (body, from) = body();
    let fixed = Solid::new(soup(body, *from, |p, m| p == P::UnderbodyStatic || m == MaterialId::BodyPaint));
    let moving = groups(&[BuildGroup::Wheels, BuildGroup::Brakes, BuildGroup::Suspension]);
    let mut bad = vec![];
    for &steer in steers {
        for travel in [-0.035, 0.0, 0.035] {
            let control = ControlState { steer: [steer], ..Default::default() };
            let mut found = Found::new();
            fixed.close(&posed(&moving, &pose(&control, travel)), &mut found);
            bad.extend(list(&format!("steer {steer:+.2} travel {travel:+.3}"), &found, LEAST));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn wheels_clear_the_liners_turning_left() {
    arch(&[0.0, 0.20, 0.40, 0.55]);
}

#[test]
fn wheels_clear_the_liners_turning_right() {
    arch(&[-0.20, -0.40, -0.55]);
}

/// The door with its mirror, glass and arm against all that stays, and against its strut.
fn door(steps: &[f32]) {
    // Rubber is meant to be squeezed, and the strut meets the door at its joint.
    let hard = |m: MaterialId| m != MaterialId::RubberSeal;
    let (body, from) = body();
    let moving = soup(body, *from, |p, m| p == P::DoorL && hard(m));
    let mut stays = soup(body, *from, |p, m| ![P::DoorL, P::DoorStrutBody, P::DoorStrutRod].contains(&p) && hard(m));
    stays.extend(groups(&[BuildGroup::Monocoque, BuildGroup::Wheels]));
    let fixed = Solid::new(stays);
    let mut bad = vec![];
    for &open in steps {
        let mut found = Found::new();
        fixed.close(&posed(&moving, &pose(&ControlState { door: [open, 0.0], ..Default::default() }, 0.0)), &mut found);
        bad.extend(list(&format!("door {open:.2}"), &found, 0.0010));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn door_clears_the_body_as_it_leaves() {
    door(&[0.0, 0.03, 0.06, 0.10, 0.15, 0.20, 0.26]);
}

#[test]
fn door_clears_the_body_on_its_way_up() {
    door(&[0.33, 0.42, 0.52, 0.64, 0.76, 0.88, 1.0]);
}

/// Every letter, flag and plate must be what the eye meets there, on both sides of the car: what is let
/// into a plate or laid on paint must not sink into it between the corners of their triangles.
#[test]
fn raised_lettering_is_not_buried() {
    let (m, from) = body();
    let tris: Vec<([Vec3; 3], MaterialId, bool)> = m
        .indices
        .chunks_exact(3)
        .enumerate()
        .map(|(i, t)| {
            let v = [0, 1, 2].map(|k| &m.vertices[t[k] as usize]);
            (v.map(|v| v.pos()), MaterialId::ALL[v[0].material() as usize].0, i * 3 >= *from)
        })
        .collect();
    let near = |lo: Vec3, hi: Vec3| -> Vec<usize> { (0..tris.len()).filter(|&i| { let t = tris[i].0; (t[0].max(t[1]).max(t[2])).cmpge(lo).all() && (t[0].min(t[1]).min(t[2])).cmple(hi).all() }).collect() };
    // (what, its colours, box on the left side, the side it is read from)
    let signs: [(&str, &[MaterialId], Vec3, Vec3, bool); 4] = [
        ("rocker plate", &[MaterialId::PlaqueInk, MaterialId::StartCoverRed], Vec3::new(0.90, 0.19, -0.70), Vec3::new(1.10, 0.25, -0.43), false),
        ("sill plate", &[MaterialId::PlaqueSilver], Vec3::new(0.86, 0.26, 0.05), Vec3::new(0.98, 0.33, 0.62), true),
        ("haunch", &[MaterialId::GlossBlack, MaterialId::StartCoverRed], Vec3::new(0.70, 0.76, -1.80), Vec3::new(1.10, 0.885, -1.24), false),
        ("flag", &[MaterialId::BadgeGreenEnamel, MaterialId::CaliperLogo, MaterialId::StartCoverRed], Vec3::new(0.85, 0.40, -0.97), Vec3::new(1.15, 0.70, -0.78), false),
    ];
    for (what, colours, lo, hi, above) in signs {
        for side in [1.0f32, -1.0] {
            let (a, b) = (lo * Vec3::new(side, 1.0, 1.0), hi * Vec3::new(side, 1.0, 1.0));
            let around = near(a.min(b), a.max(b));
            let (mut seen, mut lost) = (0, vec![]);
            for &i in &around {
                let (t, mat, own) = tris[i];
                let n = (t[1] - t[0]).cross(t[2] - t[0]);
                let out = if above { Vec3::new(side * 0.3, 1.0, 0.0) } else { Vec3::X * side }.normalize();
                if !own || !colours.contains(&mat) || n.dot(out) < 0.7 * n.length() || t.iter().any(|p| p.cmplt(a.min(b)).any() || p.cmpgt(a.max(b)).any()) {
                    continue;
                }
                let size = (n.length().sqrt() / 0.002).ceil().clamp(1.0, 8.0) as usize;
                for u in 0..size {
                    for w in 0..size - u {
                        let (p, q) = ((u as f32 + 0.33) / size as f32, (w as f32 + 0.33) / size as f32);
                        let c = t[0] * (1.0 - p - q) + t[1] * p + t[2] * q;
                        seen += 1;
                        // Anything within 4 mm over the letter hides it.
                        let hidden = around.iter().any(|&j| j != i && hit(tris[j].0, c, out).is_some_and(|d| d > 2e-5 && d < 0.004 && !colours.contains(&tris[j].1)));
                        if hidden {
                            lost.push(c);
                        }
                    }
                }
            }
            assert!(seen > 40, "{what}: only {seen} points found");
            assert!(lost.len() * 500 < seen, "{what}, side {side}: {} of {seen} points are buried, first at {:.4}", lost.len(), lost[0]);
        }
    }
}

/// The letters of the name plate on the sill are pieces of their own. Without the body the step is gone, and they with it.
#[test]
fn sill_plate_leaves_with_its_step() {
    let (m, _) = body();
    let (lo, hi) = (Vec3::new(0.86, 0.26, 0.05), Vec3::new(0.98, 0.33, 0.62));
    for (side, skin) in [(1.0f32, P::FlankSkin), (-1.0, P::FlankSkin.nth(1))] {
        let on = |v: &&svj_core::SurfaceVertex| { let p = v.pos() * Vec3::new(side, 1.0, 1.0); v.material() == MaterialId::PlaqueSilver as u32 && p.cmpge(lo).all() && p.cmple(hi).all() };
        let all: Vec<_> = m.vertices.iter().filter(on).collect();
        assert!(all.len() > 500, "only {} points of the plate found", all.len());
        let left = all.iter().filter(|v| v.part() != skin).count();
        assert!(left == 0, "side {side}: {left} of {} points stay behind", all.len());
    }
}

/// What is painted belongs to a panel that leaves; a strip of paint on the bare tub looks forgotten.
#[test]
fn no_paint_stays_with_the_cabin() {
    let left: Vec<Vec3> = body().0.vertices.iter().filter(|v| v.part() == P::ShellStatic && v.material() == MaterialId::BodyPaint as u32).map(|v| v.pos()).collect();
    assert!(left.is_empty(), "{} painted points stay, from {:.3} to {:.3}", left.len(), left.iter().copied().reduce(Vec3::min).unwrap(), left.iter().copied().reduce(Vec3::max).unwrap());
}

/// Tub, cabin, engine bay and suspension lie close behind the painted wall and the floor of the side intake. Seen from
/// outside, none of them may stand in front of these.
#[test]
fn nothing_from_inside_the_car_stands_in_the_intake() {
    let cage = super::kit::Anchors::new();
    let faces = ["dr5 dRa n2 n1", "dRa dRm n2 n2", "dRm dRb n3 n2", "dRb lcR n3b n3", "lcR q1 n4 n3b"].map(|f| cage.all(f));
    let (lo, hi) = (Vec3::new(0.60, 0.26, -0.92), Vec3::new(1.10, 0.85, -0.15));
    let near = |t: &Tri| (0..3).all(|k| t.0.iter().any(|p| p[k] > lo[k]) && t.0.iter().any(|p| p[k] < hi[k]));
    let skin: Vec<Tri> = soup(&body().0, usize::MAX, |_, _| true).into_iter().filter(near).collect();
    let inside: Vec<Tri> = groups(&[BuildGroup::Monocoque, BuildGroup::Cockpit, BuildGroup::EngineBay, BuildGroup::Suspension]).into_iter().filter(near).collect();
    let mut wrong = vec![];
    for eye in [Vec3::new(3.8, 1.38, 1.1), Vec3::new(2.06, 1.35, 0.74), Vec3::new(2.4, 0.7, -0.3)] {
        for f in &faces {
            for i in 0..100 {
                let (u, v) = ((i % 10) as f32 / 10.0 + 0.05, (i / 10) as f32 / 10.0 + 0.05);
                let d = f[0].lerp(f[1], u).lerp(f[3].lerp(f[2], u), v) - eye;
                let first = |t: &[Tri]| t.iter().filter_map(|t| hit(t.0, eye, d)).filter(|&k| k > 0.0).fold(f32::MAX, f32::min);
                let (a, b) = (first(&inside), first(&skin));
                if a < b && a < 1.2 {
                    wrong.push(eye + d * a);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} lines of sight end on a part from inside the car, first at {:.3}", wrong.len(), wrong[0]);
}

/// How far along `d` a ray from `o` meets a triangle.
fn hit([a, b, c]: [Vec3; 3], o: Vec3, d: Vec3) -> Option<f32> {
    let (e, f) = (b - a, c - a);
    let p = d.cross(f);
    let det = e.dot(p);
    if det.abs() < 1e-14 {
        return None;
    }
    let s = o - a;
    let (u, q) = (s.dot(p) / det, s.cross(e));
    let v = d.dot(q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| f.dot(q) / det)
}
