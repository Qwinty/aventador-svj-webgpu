//! Cloth on the carbon parts: the shell unwraps its whole diffuser as one sheet, which no cloth
//! can follow round the folds. Here every strip between two folds is unrolled on its own.
use super::kit::*;
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use svj_core::vertex::oct_encode;
use svj_core::{MaterialId as M, PartId as P, SurfaceVertex};

/// Strips of the diffuser between its folds, as pairs of cage points across the strip: top of the
/// lip, band that runs round the corner, floor.
const STRIPS: [&[[&str; 2]]; 3] = [
    &[["M0", "T0"], ["M1", "T1"], ["sh2", "T2"], ["shd", "T3"], ["R3", "T3"], ["cfC", "T3"]],
    &[["T0", "f0"], ["T1", "f1"], ["T2", "f2"], ["T3", "f3"], ["cfC", "s1"], ["cfA", "cfB"]],
    &[["f0", "U0"], ["f1", "U1"], ["f2", "U2"], ["s1", "U2"], ["cfB", "U2"]],
];
const LEDGE: usize = 0;
const FLOOR: usize = 2;
/// How far the smooth surface may lie from the flat cage face, and what a turned normal counts for.
const REACH: f32 = 0.035;
const TURN: f32 = 0.030;
const PASSES: usize = 120;

/// One flat triangle of the pattern.
struct Piece {
    at: [Vec3; 3],
    uv: [Vec2; 3],
    n: Vec3,
    strip: usize,
}

type Pinned = (Vec3, Vec2);

/// Third corner of a triangle in the plane, on the side of the edge a–b away from `other`.
fn hinge(a: Pinned, b: Pinned, c: Vec3, other: Vec2) -> Vec2 {
    let (d, e) = (b.0 - a.0, b.1 - a.1);
    let along = (c - a.0).dot(d) / d.length_squared();
    let high = (c - a.0 - d * along).length();
    let up = e.perp().normalize();
    a.1 + e * along + if up.dot(other - a.1) > 0.0 { -up } else { up } * high
}

fn pattern(cage: &Anchors) -> Vec<Piece> {
    let mut out = vec![];
    let piece = |strip: usize, q: [Pinned; 3]| {
        let at = q.map(|q| q.0);
        Piece { at, uv: q.map(|q| q.1), n: (at[1] - at[0]).cross(at[2] - at[0]).normalize(), strip }
    };
    for (strip, pairs) in STRIPS.iter().enumerate() {
        let [a, b] = pairs[0].map(|n| cage.at(n));
        let (mut a, mut b) = ((a, Vec2::ZERO), (b, v2(0.0, -a.distance(b))));
        let mut behind = v2(-1.0, 0.0);
        for w in pairs.windows(2) {
            let [c, d] = w[1].map(|n| cage.at(n));
            let c = (c, hinge(a, b, c, behind));
            out.push(piece(strip, [a, b, c]));
            behind = a.1;
            if w[0][1] != w[1][1] {
                let d = (d, hinge(c, b, d, a.1));
                out.push(piece(strip, [c, b, d]));
                (behind, b) = (b.1, d);
            }
            // The floor's face between f2 and s1 has f3 as a fourth corner.
            if strip == FLOOR && w[1][0] == "s1" {
                let f3 = cage.at("f3");
                out.push(piece(strip, [a, c, (f3, hinge(a, c, f3, b.1))]));
            }
            a = c;
        }
    }
    out
}

/// Weights of the point's foot on the triangle's plane, and its distance from the triangle.
fn foot(t: &Piece, q: Vec3) -> (Vec3, f32) {
    let (e1, e2, d) = (t.at[1] - t.at[0], t.at[2] - t.at[0], q - t.at[0]);
    let (a, b, c, x, y) = (e1.dot(e1), e1.dot(e2), e2.dot(e2), d.dot(e1), d.dot(e2));
    let det = a * c - b * b;
    let (v, w) = ((c * x - b * y) / det, (a * y - b * x) / det);
    let k = p(1.0 - v - w, v, w);
    let edge = |a: Vec3, b: Vec3| q.distance(a.lerp(b, ((q - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0)));
    let far = if k.min_element() >= 0.0 { d.dot(t.n).abs() } else { (0..3).map(|i| edge(t.at[i], t.at[(i + 1) % 3])).fold(f32::MAX, f32::min) };
    (k, far)
}

/// Gives triangles their own copies of the vertices, one per sheet, with new texture coordinates.
#[derive(Default)]
struct Sheets {
    ids: HashMap<(u32, usize), u32>,
    tris: HashMap<usize, Vec<[u32; 3]>>,
}

impl Sheets {
    fn put(&mut self, m: &mut MeshBuffer, t: usize, sheet: usize, uv: impl Fn(Vec3) -> Vec2) {
        let new = [0, 1, 2].map(|k| m.indices[t * 3 + k]).map(|i| {
            *self.ids.entry((i, sheet)).or_insert_with(|| {
                let v = m.vertices[i as usize];
                m.vertices.push(SurfaceVertex { uv: uv(v.pos()).to_array(), ..v });
                m.vertices.len() as u32 - 1
            })
        });
        m.indices[t * 3..t * 3 + 3].copy_from_slice(&new);
        self.tris.entry(sheet).or_default().push(new);
    }
}

/// Lay fresh cloth on the shell's diffuser. Runs before anything is cut out of it.
pub fn lay(m: &mut MeshBuffer, cage: &Anchors) {
    let pattern = pattern(cage);
    let left = |q: Vec3| q * p(q.x.signum(), 1.0, 1.0);
    let own = |v: &SurfaceVertex| v.material() == M::CarbonTwillGloss as u32 && v.part() == P::ShellStatic && v.pos().z < -1.65;
    let mut sheets = Sheets::default();
    for t in 0..m.indices.len() / 3 {
        let v = [0, 1, 2].map(|k| m.vertices[m.indices[t * 3 + k] as usize]);
        if !v.iter().all(own) {
            continue;
        }
        let q = v.map(|v| v.pos());
        let c = (q[0] + q[1] + q[2]) / 3.0;
        let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or(Vec3::Y) * p(c.x.signum(), 1.0, 1.0);
        let far = |t: &Piece| foot(t, left(c)).1 + TURN * (1.0 - t.n.dot(n).abs());
        let best = pattern.iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
        if foot(best, left(c)).1 > REACH {
            continue;
        }
        sheets.put(m, t, best.strip, |q| {
            let at = left(q);
            let near = |t: &&Piece| foot(t, at).1;
            let home = pattern.iter().filter(|t| t.strip == best.strip).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap();
            let k = foot(home, at).0;
            (home.uv[0] * k.x + home.uv[1] * k.y + home.uv[2] * k.z) * v2(q.x.signum(), 1.0)
        });
    }
    // The real surface is rounded where the pattern has a kink: let the cloth settle.
    for (sheet, tris) in &sheets.tris {
        settle(m, tris);
        // On the ledge under the exhausts the lines run fore and aft (`r1/diffuser/svj_red_fins_close`).
        if *sheet == LEDGE {
            bias(m, tris, |uv| v2(uv.x - uv.y, uv.x + uv.y));
        }
        follow(m, tris);
    }
}

/// Turns the cloth of a sheet by 45 degrees; `turn` gives the new axes, still too long by the root of two.
fn bias(m: &mut MeshBuffer, tris: &[[u32; 3]], turn: impl Fn(Vec2) -> Vec2) {
    let mut all: Vec<u32> = tris.iter().flatten().copied().collect();
    all.sort_unstable();
    all.dedup();
    for i in all {
        let v = &mut m.vertices[i as usize];
        v.uv = (turn(Vec2::from(v.uv)) * std::f32::consts::FRAC_1_SQRT_2).to_array();
    }
}

/// Cloth cut on the bias for a part unrolled along its span (v), from index `first` on: its lines run along the chord,
/// as on the blade of `photos/wing_end_close_orange` and `r1/diffuser/svj_wing_endplate`.
pub fn chordwise(m: &mut MeshBuffer, first: usize) {
    let tris: Vec<[u32; 3]> = m.indices[first..].chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    bias(m, &tris, |uv| v2(uv.y - uv.x, uv.y + uv.x));
    follow(m, &tris);
}

fn settle(m: &mut MeshBuffer, tris: &[[u32; 3]]) {
    let mut edges: Vec<(u32, u32)> = tris.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).map(|(a, b)| (a.min(b), a.max(b))).collect();
    edges.sort_unstable();
    edges.dedup();
    let springs: Vec<(usize, usize, f32)> = edges.iter().map(|&(a, b)| (a as usize, b as usize)).map(|(a, b)| (a, b, m.vertices[a].pos().distance(m.vertices[b].pos()))).collect();
    for _ in 0..PASSES {
        for &(a, b, len) in &springs {
            let (ua, ub) = (Vec2::from(m.vertices[a].uv), Vec2::from(m.vertices[b].uv));
            let l = ub.distance(ua);
            if l > 1e-6 {
                let c = (ub - ua) * (0.3 * (l - len) / l);
                m.vertices[a].uv = (ua + c).to_array();
                m.vertices[b].uv = (ub - c).to_array();
            }
        }
    }
}

/// Tangents along u for vertices whose texture coordinates have changed.
fn follow(m: &mut MeshBuffer, tris: &[[u32; 3]]) {
    let mut sum: HashMap<u32, Vec3> = HashMap::new();
    for t in tris {
        let v = t.map(|i| m.vertices[i as usize]);
        let (e1, e2) = (v[1].pos() - v[0].pos(), v[2].pos() - v[0].pos());
        let uv = v.map(|v| Vec2::from(v.uv));
        let (w1, w2) = (uv[1] - uv[0], uv[2] - uv[0]);
        // Weighted by area, as the sign alone matters in the quotient.
        let along = (e1 * w2.y - e2 * w1.y) * w1.perp_dot(w2).signum();
        t.iter().for_each(|i| *sum.entry(*i).or_insert(Vec3::ZERO) += along);
    }
    for (i, t) in sum {
        let n = m.vertices[i as usize].n();
        m.vertices[i as usize].tangent = oct_encode((t - n * t.dot(n)).normalize_or(n.any_orthonormal_vector()));
    }
}

/// Flat sheets on a faceted part: every triangle from index `first` on joins the direction of `faces`
/// it looks towards most, and the cloth lies in that plane without stretch.
pub fn facets(m: &mut MeshBuffer, first: usize, faces: &[Vec3]) {
    facets_along(m, first, faces, |f| if f.x.abs() > 0.7 { Vec3::Z } else { Vec3::X });
}

/// `facets` with the direction of the warp chosen for each face.
pub fn facets_along(m: &mut MeshBuffer, first: usize, faces: &[Vec3], warp: impl Fn(Vec3) -> Vec3) {
    let mut sheets = Sheets::default();
    for t in first / 3..m.indices.len() / 3 {
        let q = [0, 1, 2].map(|k| m.vertices[m.indices[t * 3 + k] as usize].pos());
        let n = (q[1] - q[0]).cross(q[2] - q[0]);
        let k = (0..faces.len()).max_by(|&a, &b| n.dot(faces[a].normalize()).total_cmp(&n.dot(faces[b].normalize()))).unwrap();
        let f = faces[k].normalize();
        let along = warp(f);
        let u = (along - f * along.dot(f)).normalize();
        sheets.put(m, t, k, |q| v2(q.dot(u), q.dot(f.cross(u))));
    }
    sheets.tris.values().for_each(|t| follow(m, t));
}

/// Rise of the scoop's large face over its straight edges, and how soon it is reached from the inner,
/// the outer and the two end edges.
const CROWN: f32 = 0.0042;
const CROWN_REACH: [f32; 4] = [0.028, 0.045, 0.030, 0.030];

/// The large face of the haunch scoop, beside the open engine bay, is flat in the cage and mirrors one
/// even patch of light. The real one is a laminate that rolls over along the bay and is slightly full
/// in between, so the light runs out towards its edges and the cloth shows there.
pub fn crown(m: &mut MeshBuffer, cage: &Anchors) {
    let [a, b, c, d] = cage.all(["scT", "dkA", "dkB", "scK"]);
    let n = (b - a).cross(d - a).normalize();
    let n = n * n.y.signum();
    let middle = (a + b + c + d) * 0.25;
    let inward = |p: Vec3, q: Vec3| {
        let k = n.cross(q - p).normalize();
        (p, k * k.dot(middle - p).signum())
    };
    let edges = [inward(a, b), inward(d, c), inward(a, d), inward(b, c)];
    let rise = |q: Vec3| edges.iter().zip(CROWN_REACH).map(|(&(p, k), reach)| 1.0 - (-(q - p).dot(k).max(0.0) / reach).exp()).product::<f32>() * CROWN;
    let (u, v) = (edges[0].1, edges[0].1.cross(n));
    for x in &mut m.vertices {
        if x.material() != M::CarbonTwillGloss as u32 || !(x.part() == P::SideIntakeL || x.part() == P::SideIntakeR) {
            continue;
        }
        let side = p(x.pos().x.signum(), 1.0, 1.0);
        let (q, own) = (x.pos() * side, x.n() * side);
        if (q - a).dot(n).abs() > 0.0015 || own.dot(n) < 0.97 {
            continue;
        }
        let slope = |k: Vec3| (rise(q + k * 5e-4) - rise(q - k * 5e-4)) * 1e3;
        let turned = (own - u * slope(u) - v * slope(v)).normalize() * side;
        let t = x.t();
        x.position = ((q + n * rise(q)) * side).to_array();
        x.normal = oct_encode(turned);
        x.tangent = oct_encode((t - turned * t.dot(turned)).normalize());
    }
}
