//! Lays carbon cloth over a curved part in one piece: least-stretch flattening ("as rigid as
//! possible", Liu et al. 2008) of one open patch of a mesh. The only seam is the edge of the patch.
use crate::MeshBuffer;
use glam::{Mat2, Vec2, Vec3};
use std::collections::HashMap;
use svj_core::{vertex::oct_encode, MaterialId};

/// Share of a triangle's weight where the cloth is folded under and not seen.
const HIDDEN: f32 = 0.05;
const ROUNDS: usize = 260;

struct Tri {
    v: [usize; 3],
    /// Corners in the triangle's own plane, whose axes are `x` and `y`.
    flat: [Vec2; 3],
    x: Vec3,
    y: Vec3,
    /// Stiffness of the edges from each corner to the next.
    stiff: [f32; 3],
    area: f32,
}

/// Rewrites uv and tangent of everything in `m` made of `mat`, which must be one disc-shaped patch.
/// The first thread direction follows `along`; what looks away from `up` counts as hidden.
pub fn drape(m: &mut MeshBuffer, mat: MaterialId, along: Vec3, up: Vec3) {
    // Vertices split by shading are one point of the cloth.
    let mut ids = HashMap::new();
    let mut points: Vec<Vec3> = vec![];
    let id: Vec<usize> = m
        .vertices
        .iter()
        .map(|v| {
            *ids.entry((v.pos() / 2e-6).round().as_ivec3()).or_insert_with(|| {
                points.push(v.pos());
                points.len() - 1
            })
        })
        .collect();
    let ours = |i: u32| MaterialId::ALL[m.vertices[i as usize].material() as usize].0 == mat;
    let tris: Vec<Tri> = m
        .indices
        .chunks_exact(3)
        .filter(|t| ours(t[0]))
        .map(|t| [0, 1, 2].map(|k| id[t[k] as usize]))
        .filter_map(|v| {
            let [a, b, c] = v.map(|i| points[i]);
            let n = (b - a).cross(c - a);
            if n.length() < 1e-12 {
                return None;
            }
            let x = (b - a).normalize();
            let y = n.normalize().cross(x);
            let flat = [a, b, c].map(|p| Vec2::new((p - a).dot(x), (p - a).dot(y)));
            let seen = if n.dot(up) < 0.0 { HIDDEN } else { 1.0 };
            let stiff = [0, 1, 2].map(|i| {
                let (p, q) = (flat[i] - flat[(i + 2) % 3], flat[(i + 1) % 3] - flat[(i + 2) % 3]);
                (p.dot(q) / p.perp_dot(q).abs().max(1e-12)).max(0.05) * seen
            });
            Some(Tri { v, flat, x, y, stiff, area: n.length() * 0.5 * seen })
        })
        .collect();

    let mut uv = spread_out(&points, &tris);
    settle(&tris, &mut uv, &[], ROUNDS);

    // Turn the cloth so that its threads follow `along`, then take the tangents from it.
    let slope = |t: &Tri, uv: &[Vec2]| {
        let from = Mat2::from_cols(t.flat[1] - t.flat[0], t.flat[2] - t.flat[0]);
        let to = Mat2::from_cols(uv[t.v[1]] - uv[t.v[0]], uv[t.v[2]] - uv[t.v[0]]);
        to * from.inverse()
    };
    let lie: Vec2 = tris.iter().map(|t| slope(t, &uv) * Vec2::new(along.dot(t.x), along.dot(t.y)) * t.area).sum();
    let back = lie.normalize() * Vec2::new(1.0, -1.0);
    uv.iter_mut().for_each(|p| *p = back.rotate(*p));
    let mut thread = vec![Vec3::ZERO; points.len()];
    for t in &tris {
        let u = slope(t, &uv).inverse().x_axis;
        for v in t.v {
            thread[v] += (t.x * u.x + t.y * u.y) * t.area;
        }
    }
    let used: Vec<bool> = (0..m.vertices.len() as u32).map(ours).collect();
    for (i, v) in m.vertices.iter_mut().enumerate().filter(|(i, _)| used[*i]) {
        let n = v.n();
        let t = thread[id[i]];
        v.uv = uv[id[i]].to_array();
        v.tangent = oct_encode((t - n * t.dot(n)).normalize_or(n.any_orthonormal_vector()));
    }
}

/// Shifts the points of a layout until every triangle keeps its shape as well as it can. `held` points stay (none if empty).
fn settle(tris: &[Tri], uv: &mut [Vec2], held: &[bool], rounds: usize) {
    // For every point: neighbour, triangle, edge, and whether the edge starts here.
    let mut star: Vec<Vec<(usize, usize, usize, f32)>> = vec![vec![]; uv.len()];
    for (k, t) in tris.iter().enumerate() {
        for i in 0..3 {
            let (a, b) = (t.v[i], t.v[(i + 1) % 3]);
            star[a].push((b, k, i, 1.0));
            star[b].push((a, k, i, -1.0));
        }
    }
    for _ in 0..rounds {
        // The best turn of each flat triangle, then the points that fit all of them best.
        let want: Vec<[Vec2; 3]> = tris
            .iter()
            .map(|t| {
                let edge = |i: usize| t.flat[(i + 1) % 3] - t.flat[i];
                let (mut cos, mut sin) = (0.0, 0.0);
                for i in 0..3 {
                    let d = uv[t.v[(i + 1) % 3]] - uv[t.v[i]];
                    cos += t.stiff[i] * edge(i).dot(d);
                    sin += t.stiff[i] * edge(i).perp_dot(d);
                }
                let turn = Vec2::new(cos, sin).normalize_or(Vec2::X);
                [0, 1, 2].map(|i| turn.rotate(edge(i)))
            })
            .collect();
        for _ in 0..6 {
            for (p, near) in star.iter().enumerate().filter(|s| !s.1.is_empty() && !held.get(s.0).is_some_and(|h| *h)) {
                let (mut sum, mut weight) = (Vec2::ZERO, 0.0);
                for &(q, k, i, way) in near {
                    let w = tris[k].stiff[i];
                    sum += w * (uv[q] - way * want[k][i]);
                    weight += w;
                }
                uv[p] = uv[p].lerp(sum / weight, 1.6);
            }
        }
    }
}

/// Takes the stretch out of a layout that is right in some places: `held` ones stay, the rest settles beside them. For the
/// faces of `m` from index `first` on, a sheet of one material; its hidden back keeps its own layout.
pub fn relax(m: &mut MeshBuffer, first: usize, held: impl Fn(Vec3) -> bool, out: Vec3) {
    let mut ids = HashMap::new();
    let (mut points, mut uv, mut id): (Vec<Vec3>, Vec<Vec2>, HashMap<u32, usize>) = (vec![], vec![], HashMap::new());
    // The layout is seen from its back where u runs against the thread; solved as its mirror image, turned back at the end.
    let corners = |t: &[u32]| [0, 1, 2].map(|k| (m.vertices[t[k] as usize].pos(), Vec2::from(m.vertices[t[k] as usize].uv)));
    let turn = |t: &[u32]| {
        let [a, b, c] = corners(t);
        ((b.1 - a.1).perp_dot(c.1 - a.1), (b.0 - a.0).cross(c.0 - a.0))
    };
    let way: f32 = m.indices[first..].chunks_exact(3).map(turn).filter(|(_, n)| n.dot(out) > 0.0).map(|(d, _)| d).sum::<f32>().signum();
    let mut tris = vec![];
    for t in m.indices[first..].chunks_exact(3) {
        let (d, n) = turn(t);
        if d * way <= 0.0 || n.length() < 1e-12 {
            continue;
        }
        let v = [0, 1, 2].map(|k| {
            let q = &m.vertices[t[k] as usize];
            let i = *ids.entry((q.pos() / 2e-6).round().as_ivec3()).or_insert_with(|| {
                points.push(q.pos());
                uv.push(Vec2::new(q.uv[0] * way, q.uv[1]));
                points.len() - 1
            });
            id.insert(t[k], i);
            i
        });
        let [a, b, c] = v.map(|i| points[i]);
        if v[0] == v[1] || v[1] == v[2] || v[2] == v[0] {
            continue;
        }
        let x = (b - a).normalize();
        let y = n.normalize().cross(x);
        let flat = [a, b, c].map(|p| Vec2::new((p - a).dot(x), (p - a).dot(y)));
        let stiff = [0, 1, 2].map(|i| {
            let (p, q) = (flat[i] - flat[(i + 2) % 3], flat[(i + 1) % 3] - flat[(i + 2) % 3]);
            (p.dot(q) / p.perp_dot(q).abs().max(1e-12)).max(0.05)
        });
        tris.push(Tri { v, flat, x, y, stiff, area: n.length() * 0.5 });
    }
    let still: Vec<bool> = points.iter().map(|p| held(*p)).collect();
    // What lies among held points only cannot move.
    tris.retain(|t| t.v.iter().any(|&i| !still[i]));
    settle(&tris, &mut uv, &still, ROUNDS);
    let mut thread = vec![Vec3::ZERO; points.len()];
    for t in &tris {
        let from = Mat2::from_cols(t.flat[1] - t.flat[0], t.flat[2] - t.flat[0]);
        let to = Mat2::from_cols(uv[t.v[1]] - uv[t.v[0]], uv[t.v[2]] - uv[t.v[0]]);
        let u = (to * from.inverse()).inverse().x_axis * way;
        for v in t.v {
            thread[v] += (t.x * u.x + t.y * u.y) * t.area;
        }
    }
    for (k, i) in id {
        if still[i] {
            continue;
        }
        let v = &mut m.vertices[k as usize];
        let n = v.n();
        v.uv = [uv[i].x * way, uv[i].y];
        v.tangent = oct_encode((thread[i] - n * thread[i].dot(n)).normalize_or(n.any_orthonormal_vector()));
    }
}

/// A first layout without folds: the edge on a circle, every other point amid its neighbours.
fn spread_out(points: &[Vec3], tris: &[Tri]) -> Vec<Vec2> {
    let edges: Vec<(usize, usize)> = tris.iter().flat_map(|t| [0, 1, 2].map(|i| (t.v[i], t.v[(i + 1) % 3]))).collect();
    let all: std::collections::HashSet<_> = edges.iter().copied().collect();
    let next: HashMap<usize, usize> = edges.iter().copied().filter(|&(a, b)| !all.contains(&(b, a))).collect();
    let start = *next.keys().min().expect("the patch has an edge");
    let mut rim = vec![start];
    while next[&rim[rim.len() - 1]] != start {
        rim.push(next[&rim[rim.len() - 1]]);
    }
    assert_eq!(rim.len(), next.len(), "the cloth covers one patch with one edge");
    let step = |i: usize| points[rim[i]].distance(points[rim[(i + 1) % rim.len()]]);
    let round: f32 = (0..rim.len()).map(step).sum();
    let radius = (tris.iter().map(|t| t.area).sum::<f32>() / std::f32::consts::PI).sqrt();
    let mut uv = vec![Vec2::ZERO; points.len()];
    let mut run = 0.0;
    for (i, &p) in rim.iter().enumerate() {
        uv[p] = Vec2::from_angle(run / round * std::f32::consts::TAU) * radius;
        run += step(i);
    }
    let mut near: Vec<Vec<usize>> = vec![vec![]; points.len()];
    for &(a, b) in &edges {
        near[a].push(b);
    }
    for _ in 0..400 {
        for (p, q) in near.iter().enumerate().filter(|(p, q)| !q.is_empty() && !next.contains_key(p)) {
            uv[p] = q.iter().map(|&k| uv[k]).sum::<Vec2>() / q.len() as f32;
        }
    }
    uv
}
