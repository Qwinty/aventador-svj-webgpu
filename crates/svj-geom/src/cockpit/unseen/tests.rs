use crate::{build_group, BuildGroup, MeshBuffer};
use glam::Vec3;
use std::cell::Cell;
use svj_core::PartId;

thread_local! {
    /// Build with everything that is left out otherwise.
    pub static WHOLE: Cell<bool> = const { Cell::new(false) };
}

type Tri = [Vec3; 3];

fn corners(m: &MeshBuffer) -> impl Iterator<Item = Tri> + '_ {
    m.indices.chunks_exact(3).map(|t| [0, 1, 2].map(|k| m.vertices[t[k] as usize].pos()))
}

/// Boxes in boxes round the triangles, halved along their longest side.
enum Tree {
    Leaf(Vec3, Vec3, Vec<Tri>),
    Fork(Vec3, Vec3, Box<[Tree; 2]>),
}

impl Tree {
    fn new(mut t: Vec<Tri>) -> Tree {
        let (lo, hi) = t.iter().flatten().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        if t.len() <= 4 {
            return Tree::Leaf(lo, hi, t);
        }
        let axis = (hi - lo).max_position();
        let half = t.len() / 2;
        t.select_nth_unstable_by(half, |p, q| (p[0] + p[1] + p[2])[axis].total_cmp(&(q[0] + q[1] + q[2])[axis]));
        let rest = t.split_off(half);
        Tree::Fork(lo, hi, Box::new([Tree::new(t), Tree::new(rest)]))
    }

    /// How far a ray gets before it meets a triangle, at most `far`.
    fn reach(&self, o: Vec3, d: Vec3, far: f32) -> f32 {
        let (Tree::Leaf(lo, hi, _) | Tree::Fork(lo, hi, _)) = self;
        if through(*lo, *hi, o, d).is_none_or(|(near, _)| near > far) {
            return far;
        }
        match self {
            Tree::Leaf(_, _, t) => t.iter().filter_map(|t| hit(t, o, d)).fold(far, f32::min),
            Tree::Fork(_, _, two) => two.iter().fold(far, |far, t| t.reach(o, d, far)),
        }
    }
}

/// Where a ray enters and leaves a box.
fn through(lo: Vec3, hi: Vec3, o: Vec3, d: Vec3) -> Option<(f32, f32)> {
    let (a, b) = ((lo - o) / d, (hi - o) / d);
    let (near, away) = (a.min(b).max_element().max(0.0), a.max(b).min_element());
    (near <= away).then_some((near, away))
}

fn hit([a, b, c]: &Tri, o: Vec3, d: Vec3) -> Option<f32> {
    let (e, f, s) = (*b - *a, *c - *a, o - *a);
    let p = d.cross(f);
    let det = e.dot(p);
    let (u, q) = (s.dot(p) / det, s.cross(e));
    let (v, t) = (d.dot(q) / det, f.dot(q) / det);
    (det.abs() > 1e-14 && u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0).then_some(t)
}

/// Rays from the faces that are left out against what stays: none gets out of the car (doors, roof and glass away)
/// and none gets to where the driver's or the passenger's head may be. What moves hides nothing.
#[test]
fn nobody_sees_what_is_left_out() {
    let lean = build_group(BuildGroup::Cockpit);
    WHOLE.set(true);
    let whole = build_group(BuildGroup::Cockpit);
    WHOLE.set(false);
    // Both lists run in the same order.
    let mut stays = corners(&lean).peekable();
    let gone: Vec<Tri> = corners(&whole).filter(|t| stays.next_if_eq(t).is_none()).collect();
    let moved = stays.next();
    assert!(moved.is_none(), "the lean cabin has a triangle at {moved:.4?} that the whole one has not: something was laid on a piece after it was cut");

    let mut stays = Vec::new();
    for g in [BuildGroup::Cockpit, BuildGroup::Monocoque, BuildGroup::Body] {
        let m = if g == BuildGroup::Cockpit { &lean } else { &build_group(g) };
        let first = m.indices.chunks_exact(3).map(|t| m.vertices[t[0] as usize]);
        let hides = |part: PartId| match g {
            BuildGroup::Cockpit => matches!(part, PartId::InteriorStatic | PartId::TunnelTrim),
            BuildGroup::Body => part == PartId::ShellStatic,
            _ => !matches!(part, PartId::TubShell | PartId::TubFrame),
        };
        // Glass and lenses.
        let clear = |material: u32| matches!(material, 7 | 8 | 10 | 15 | 74 | 78..=81);
        stays.extend(corners(m).zip(first).filter(|(_, v)| hides(v.part()) && !clear(v.material() as u32)).map(|(t, _)| t));
    }
    let tree = Tree::new(stays);
    let heads = (Vec3::new(-0.65, 0.75, -0.25), Vec3::new(0.65, 1.05, 0.25));
    let (mut tried, mut seen) = (0, Vec::new());
    for (i, t) in gone.iter().enumerate().step_by(23) {
        let c = (t[0] + t[1] + t[2]) / 3.0;
        let out = (t[1] - t[0]).cross(t[2] - t[0]);
        tried += 1;
        for k in 0..128 {
            // Evenly over the ball, turned a little for every triangle.
            let y = 1.0 - (k as f32 + 0.5) / 64.0;
            let (sin, cos) = (k as f32 * 2.399_96 + i as f32).sin_cos();
            let r = (1.0 - y * y).sqrt();
            let d = Vec3::new(r * cos, y, r * sin);
            if d.dot(out) < 0.0 {
                continue;
            }
            let free = tree.reach(c + d * 2e-5, d, f32::MAX);
            if free == f32::MAX || through(heads.0, heads.1, c, d).is_some_and(|h| h.0 < free) {
                seen.push(c);
                break;
            }
        }
    }
    println!("{} left out, {tried} tried, {} seen", gone.len(), seen.len());
    // A ray may slip through a slit as thin as a hair between two cushions.
    assert!(seen.len() * 250 <= tried, "{} of {tried} are seen, such as {:.3?}", seen.len(), &seen[..seen.len().min(12)]);
}
