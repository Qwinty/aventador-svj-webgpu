//! 3D primitives: lathe, sweep, tube, extrusion, box, free grid. All are closed where a viewer
//! can see them, wind outwards and carry uv in metres.
use super::shape::*;
use crate::MeshBuffer;
use svj_core::vertex::{oct_encode, SurfaceVertex};
use core::f32::consts::{FRAC_PI_2, PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use std::collections::HashMap;
use svj_core::{MaterialId, PartId};

/// Material and part that a primitive is written with.
#[derive(Clone, Copy, Debug)]
pub struct Surf {
    pub mat: MaterialId,
    pub part: PartId,
}

impl Surf {
    /// A surface of `mat` on `part`.
    pub const fn new(mat: MaterialId, part: PartId) -> Self {
        Self { mat, part }
    }
    /// Same part, other material.
    pub const fn with(self, mat: MaterialId) -> Self {
        Self { mat, part: self.part }
    }
}

/// Frame at `origin` whose local +Z is `z` and whose local +Y leans towards `up`.
pub fn frame(origin: Vec3, z: Vec3, up: Vec3) -> Mat4 {
    let z = z.normalize();
    let x = up.cross(z).try_normalize().unwrap_or_else(|| z.any_orthonormal_vector());
    Mat4::from_cols(x.extend(0.0), z.cross(x).extend(0.0), z.extend(0.0), origin.extend(1.0))
}

/// Frame at `origin` with local +Z along `z` and an arbitrary roll. For round things.
pub fn axis(origin: Vec3, z: Vec3) -> Mat4 {
    frame(origin, z, if z.normalize().y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
}

/// Shift a frame along its own axes.
pub fn shift(at: Mat4, x: f32, y: f32, z: f32) -> Mat4 {
    at * Mat4::from_translation(Vec3::new(x, y, z))
}

/// Free-form structured surface: `nu` × `nv` points from `f(i, j) -> (position, uv)`. The outside
/// is ∂i × ∂j. `closed` wraps i: `f` is then also called with `i == nu` and must return the first
/// position again. Normals are face-weighted, so narrow bevel rows round off wide flats.
pub fn grid(m: &mut MeshBuffer, s: Surf, nu: usize, nv: usize, closed: bool, mut f: impl FnMut(usize, usize) -> (Vec3, Vec2)) {
    let w = if closed { nu + 1 } else { nu };
    let mut pts = Vec::with_capacity(w * nv);
    for j in 0..nv {
        for i in 0..w {
            pts.push(f(i, j));
        }
    }
    let at = |i: usize, j: usize| pts[j * w + i].0;
    let mut normals = vec![Vec3::ZERO; w * nv];
    for j in 0..nv - 1 {
        for i in 0..w - 1 {
            let n = (at(i + 1, j + 1) - at(i, j)).cross(at(i, j + 1) - at(i + 1, j));
            for (a, b) in [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)] {
                normals[b * w + a] += n;
            }
        }
    }
    if closed {
        for j in 0..nv {
            let sum = normals[j * w] + normals[j * w + nu];
            normals[j * w] = sum;
            normals[j * w + nu] = sum;
        }
    }
    let base = m.vertices.len() as u32;
    for j in 0..nv {
        for i in 0..w {
            let (l, r) = if closed { ((i + nu - 1) % nu, (i + 1) % nu) } else { (i.saturating_sub(1), (i + 1).min(w - 1)) };
            let n = normals[j * w + i].normalize_or(Vec3::Y);
            let t = at(r, j) - at(l, j);
            let t = (t - n * n.dot(t)).try_normalize().unwrap_or_else(|| n.any_orthonormal_vector());
            let (p, uv) = pts[j * w + i];
            m.vertex(p, n, t, uv, s.mat, s.part);
        }
    }
    for j in 0..nv - 1 {
        for i in 0..w - 1 {
            let k = |a: usize, b: usize| base + (b * w + a) as u32;
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            if a != b && b != c && a != c {
                m.tri(k(i, j), k(i + 1, j), k(i + 1, j + 1));
            }
            if a != c && c != d && a != d {
                m.tri(k(i, j), k(i + 1, j + 1), k(i, j + 1));
            }
        }
    }
}

/// Split every quad of the grids from index `first` on along its shorter diagonal. Skewed quads
/// need it: the long one cuts ripples across a hollow.
pub fn shorter_diagonals(m: &mut MeshBuffer, first: usize) {
    let at = |m: &MeshBuffer, i: u32| m.vertices[i as usize].pos();
    let mut k = first;
    while k + 6 <= m.indices.len() {
        let q: [u32; 6] = m.indices[k..k + 6].try_into().unwrap();
        if q[0] != q[3] || q[2] != q[4] {
            k += 3;
            continue;
        }
        let (a, b, c, d) = (q[0], q[1], q[2], q[5]);
        if at(m, b).distance(at(m, d)) < at(m, a).distance(at(m, c)) * 0.98 {
            m.indices[k..k + 6].copy_from_slice(&[a, b, d, b, c, d]);
        }
        k += 6;
    }
}

/// Recompute normals of everything from vertex `first` on: smooth across faces that meet at less
/// than `crease_deg`, also between separately built grids, and hard above it. Vertices on a crease
/// are split.
pub fn weld_normals(m: &mut MeshBuffer, first: usize, crease_deg: f32) {
    let key = |p: [f32; 3]| p.map(|c| (c * 2e5).round() as i32);
    let start = m.indices.iter().position(|&i| i as usize >= first).unwrap_or(m.indices.len()) / 3 * 3;
    // Unit normal and weight (area times corner angle) of every face at a position: flat faces
    // stay flat next to their small edge radii.
    let mut faces: HashMap<[i32; 3], Vec<(Vec3, f32)>> = HashMap::with_capacity(m.vertices.len() - first);
    let mut normals = Vec::with_capacity((m.indices.len() - start) / 3);
    for t in m.indices[start..].chunks_exact(3) {
        let p = [0, 1, 2].map(|k| m.vertices[t[k] as usize].pos());
        let cross = (p[1] - p[0]).cross(p[2] - p[0]);
        let n = cross.normalize_or_zero();
        normals.push(n);
        if n == Vec3::ZERO {
            continue;
        }
        for k in 0..3 {
            let (u, v) = (p[(k + 1) % 3] - p[k], p[(k + 2) % 3] - p[k]);
            faces.entry(key(m.vertices[t[k] as usize].position)).or_default().push((n, u.angle_between(v) * cross.length()));
        }
    }
    let limit = crease_deg.to_radians().cos();
    let mut split: Vec<Vec<(Vec3, u32)>> = vec![Vec::new(); m.vertices.len() - first];
    for (f, own) in normals.into_iter().enumerate() {
        if own == Vec3::ZERO {
            continue;
        }
        for c in start + f * 3..start + f * 3 + 3 {
            let i = m.indices[c] as usize;
            let list = &faces[&key(m.vertices[i].position)];
            let n = list.iter().filter(|(n, _)| n.dot(own) >= limit).map(|&(n, w)| n * w).sum::<Vec3>().normalize_or(own);
            let known = &mut split[i - first];
            let at = match known.iter().find(|(k, _)| k.dot(n) > 0.9998) {
                Some(&(_, at)) => at,
                None => {
                    let old = m.vertices[i];
                    let t = old.t();
                    let v = SurfaceVertex { normal: oct_encode(n), tangent: oct_encode((t - n * t.dot(n)).normalize_or(t)), ..old };
                    let at = if known.is_empty() {
                        m.vertices[i] = v;
                        i as u32
                    } else {
                        m.vertices.push(v);
                        m.vertices.len() as u32 - 1
                    };
                    known.push((n, at));
                    at
                }
            };
            m.indices[c] = at;
        }
    }
}

/// Revolve a profile of (radius, height) points about the local Z axis. Draw a solid
/// counter-clockwise: up the outside, back along the top. uv.x runs round the largest radius,
/// the tangent follows the turning direction.
pub fn lathe(m: &mut MeshBuffer, s: Surf, at: Mat4, profile: &[Vec2], segs: usize) {
    lathe_arc(m, s, at, profile, segs, 0.0, TAU);
}

/// `lathe` over part of a turn, from angle `a0` to `a1` (radians). The cut ends stay open.
pub fn lathe_arc(m: &mut MeshBuffer, s: Surf, at: Mat4, profile: &[Vec2], segs: usize, a0: f32, a1: f32) {
    let st = stations(profile, false);
    let r_ref = profile.iter().map(|p| p.x).fold(0.0, f32::max);
    let base = m.vertices.len() as u32;
    let nrm = at.inverse().transpose();
    let flip = at.determinant() < 0.0;
    let w = segs as u32 + 1;
    for q in &st {
        for i in 0..=segs {
            let a = a0 + (a1 - a0) * i as f32 / segs as f32;
            let (sn, cs) = if i == segs && a1 - a0 == TAU { (a0.sin(), a0.cos()) } else { a.sin_cos() };
            let r = q.p.x.max(0.0);
            m.vertex(
                at.transform_point3(Vec3::new(r * cs, r * sn, q.p.y)),
                nrm.transform_vector3(Vec3::new(q.n.x * cs, q.n.x * sn, q.n.y)).normalize_or(Vec3::Y),
                at.transform_vector3(Vec3::new(-sn, cs, 0.0)).normalize_or(Vec3::X),
                Vec2::new((a - a0) * r_ref, q.s),
                s.mat,
                s.part,
            );
        }
    }
    for j in 0..st.len() - 1 {
        let (p, q) = (st[j].p, st[j + 1].p);
        if p == q {
            continue;
        }
        for i in 0..segs as u32 {
            let (a, b) = (base + j as u32 * w + i, base + (j as u32 + 1) * w + i);
            let mut tri = |x, y, z| if flip { m.tri(x, z, y) } else { m.tri(x, y, z) };
            if p.x > 1e-7 {
                tri(a, a + 1, b + 1);
            }
            if q.x > 1e-7 {
                tri(a, b + 1, b);
            }
        }
    }
}

/// Lathe profile of a solid disc or pin, radius `r`, from height `z0` to `z1`, rims rounded by `b`.
pub fn pin_profile(r: f32, z0: f32, z1: f32, b: f32) -> Vec<Vec2> {
    fillet(&[(v2(0.0, z0), 0.0), (v2(r, z0), b), (v2(r, z1), b), (v2(0.0, z1), 0.0)], 2, false)
}

/// Lathe profile of a ring between radii `r0` and `r1`, heights `z0` to `z1`, all rims rounded
/// by `b`. Closed on itself.
pub fn ring_profile(r0: f32, r1: f32, z0: f32, z1: f32, b: f32) -> Vec<Vec2> {
    let mut p = fillet(&[(v2(r0, z0), b), (v2(r1, z0), b), (v2(r1, z1), b), (v2(r0, z1), b)], 2, true);
    p.push(p[0]);
    p
}

/// Solid pin or disc along local Z, from 0 to `h`.
pub fn pin(m: &mut MeshBuffer, s: Surf, at: Mat4, r: f32, h: f32, bevel: f32, segs: usize) {
    lathe(m, s, at, &pin_profile(r, 0.0, h, bevel), segs);
}

/// Ring (bush, bearing race, collar) along local Z, from 0 to `h`.
pub fn ring(m: &mut MeshBuffer, s: Surf, at: Mat4, r0: f32, r1: f32, h: f32, bevel: f32, segs: usize) {
    lathe(m, s, at, &ring_profile(r0, r1, 0.0, h, bevel), segs);
}

/// Sphere of radius `r` about the frame's origin, poles on local Z.
pub fn sphere(m: &mut MeshBuffer, s: Surf, at: Mat4, r: f32, segs: usize) {
    let n = segs / 2;
    let p: Vec<Vec2> = (0..=n)
        .map(|i| {
            let (sn, cs) = (PI * i as f32 / n as f32 - FRAC_PI_2).sin_cos();
            v2(if i == 0 || i == n { 0.0 } else { r * cs }, r * sn)
        })
        .collect();
    lathe(m, s, at, &p, segs);
}

/// Round the corners of a 3D polyline with bends of `radius`, `segs` segments per 90°.
pub fn bend(points: &[Vec3], radius: f32, segs: usize) -> Vec<Vec3> {
    let n = points.len();
    let mut out = vec![points[0]];
    for i in 1..n - 1 {
        let (a, b) = (points[i - 1] - points[i], points[i + 1] - points[i]);
        let (la, lb) = (a.length(), b.length());
        let (a, b) = (a / la, b / lb);
        let turn = PI - a.angle_between(b);
        if turn < 0.02 {
            out.push(points[i]);
            continue;
        }
        let tan = (turn * 0.5).tan();
        let r = radius.min(la.min(lb) * 0.499 / tan);
        let c = points[i] + (a + b).normalize() * (r / (turn * 0.5).cos());
        let (u, v) = (points[i] + a * (r * tan) - c, points[i] + b * (r * tan) - c);
        let k = ((turn / FRAC_PI_2 * segs as f32).ceil() as usize).max(2);
        for j in 0..=k {
            let t = j as f32 / k as f32;
            out.push(c + (u * ((1.0 - t) * turn).sin() + v * (t * turn).sin()) / turn.sin());
        }
    }
    out.push(points[n - 1]);
    out
}

/// Smooth curve through all `points`, `per` segments between neighbours.
pub fn spline(points: &[Vec3], per: usize) -> Vec<Vec3> {
    let n = points.len();
    let p = |i: isize| {
        if i < 0 {
            points[0] * 2.0 - points[1]
        } else if i as usize >= n {
            points[n - 1] * 2.0 - points[n - 2]
        } else {
            points[i as usize]
        }
    };
    let mut out = Vec::with_capacity((n - 1) * per + 1);
    for i in 0..n as isize - 1 {
        let (a, b, c, d) = (p(i - 1), p(i), p(i + 1), p(i + 2));
        for k in 0..per {
            let t = k as f32 / per as f32;
            out.push(0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t));
        }
    }
    out.push(points[n - 1]);
    out
}

/// Sweep a closed counter-clockwise profile along a path. Profile +Y starts out leaning towards
/// `up` and is carried along without twist. Ends are capped flat. The tangent follows the path.
pub fn sweep(m: &mut MeshBuffer, s: Surf, path: &[Vec3], profile: &[Vec2], up: Vec3) {
    sweep_scaled(m, s, path, profile, up, |_| Vec2::ONE);
}

/// `sweep` with the profile scaled by `scale(t)`, t = 0..1 along the path length. For forgings
/// that taper.
pub fn sweep_scaled(m: &mut MeshBuffer, s: Surf, path: &[Vec3], profile: &[Vec2], up: Vec3, scale: impl Fn(f32) -> Vec2) {
    let n = path.len();
    let st = stations(profile, true);
    let total: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let base = m.vertices.len() as u32;
    let w = st.len() as u32;
    let mut up = up;
    let mut dist = 0.0;
    let mut ends = Vec::new();
    for i in 0..n {
        let t = (path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)]).normalize();
        let b = (up - t * up.dot(t)).try_normalize().unwrap_or_else(|| t.any_orthonormal_vector());
        let x = b.cross(t);
        up = b;
        if i > 0 {
            dist += path[i].distance(path[i - 1]);
        }
        let k = scale(dist / total);
        for q in &st {
            let p = path[i] + x * q.p.x * k.x + b * q.p.y * k.y;
            let nn = (x * q.n.x * k.y + b * q.n.y * k.x).normalize_or(b);
            m.vertex(p, nn, t, Vec2::new(dist, q.s), s.mat, s.part);
        }
        if i == 0 || i == n - 1 {
            ends.push((path[i], x, b, t, k));
        }
    }
    for i in 0..n as u32 - 1 {
        for j in 0..w - 1 {
            if st[j as usize].p == st[j as usize + 1].p {
                continue;
            }
            let (a, c) = (base + i * w + j, base + (i + 1) * w + j);
            m.quad(a, a + 1, c + 1, c);
        }
    }
    let (pts, tris) = triangulate(profile, &[]);
    for (e, (o, x, b, t, k)) in ends.into_iter().enumerate() {
        let base = m.vertices.len() as u32;
        let out = if e == 0 { -t } else { t };
        for p in &pts {
            m.vertex(o + x * p.x * k.x + b * p.y * k.y, out, x, *p, s.mat, s.part);
        }
        for t in &tris {
            if e == 0 { m.tri(base + t[0], base + t[2], base + t[1]) } else { m.tri(base + t[0], base + t[1], base + t[2]) }
        }
    }
}

/// Round bar or pipe of radius `r` along a path, ends capped. Use `bend` or `spline` for the path.
pub fn tube(m: &mut MeshBuffer, s: Surf, path: &[Vec3], r: f32, segs: usize) {
    let d = path[1] - path[0];
    sweep(m, s, path, &circle(Vec2::ZERO, r, segs), d.any_orthogonal_vector());
}

/// Open-ended pipe with a visible wall: outer radius `r`, wall thickness `wall`.
pub fn pipe(m: &mut MeshBuffer, s: Surf, path: &[Vec3], r: f32, wall: f32, segs: usize) {
    let d = path[1] - path[0];
    let up = d.any_orthogonal_vector();
    let first = m.indices.len();
    let caps = segs - 2;
    for (radius, inner) in [(r, false), (r - wall, true)] {
        let from = m.indices.len();
        sweep(m, s, path, &circle(Vec2::ZERO, radius, segs), up);
        m.indices.truncate(m.indices.len() - caps * 6);
        if inner {
            m.indices[from..].chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
            let lo = *m.indices[from..].iter().min().unwrap() as usize;
            for v in &mut m.vertices[lo..] {
                v.normal = svj_core::vertex::oct_encode(-v.n());
            }
        }
    }
    debug_assert!(m.indices.len() > first);
    let n = path.len();
    for (o, t) in [(path[0], path[0] - path[1]), (path[n - 1], path[n - 1] - path[n - 2])] {
        lathe(m, s, axis(o, t), &[v2(r, 0.0), v2(r - wall, 0.0)], segs);
    }
}

/// Extrude an outline with holes from local z = 0 to `depth`. All rims get a rounded edge of
/// radius `bevel`. uv is planar on the faces, tangent along local X.
#[track_caller]
pub fn extrude(m: &mut MeshBuffer, s: Surf, at: Mat4, outer: &[Vec2], holes: &[Vec<Vec2>], depth: f32, bevel: f32) {
    extrude_warped(m, s, outer, holes, depth, bevel, 1, |p| at.transform_point3(p));
}

/// `extrude` with every point passed through `warp` (twist, wrap, taper). The walls are divided
/// into `layers` along the depth. `warp` must keep handedness.
#[track_caller]
#[allow(clippy::too_many_arguments)]
pub fn extrude_warped(
    m: &mut MeshBuffer,
    s: Surf,
    outer: &[Vec2],
    holes: &[Vec<Vec2>],
    depth: f32,
    bevel: f32,
    layers: usize,
    warp: impl Fn(Vec3) -> Vec3,
) {
    let vertex = |m: &mut MeshBuffer, p: Vec3, n: Vec3, t: Vec3, uv: Vec2| {
        let h = 1e-4;
        let q = warp(p);
        let col = |d: Vec3| (warp(p + d * h) - warp(p - d * h)) / (2.0 * h);
        let (x, y, z) = (col(Vec3::X), col(Vec3::Y), col(Vec3::Z));
        let nn = (y.cross(z) * n.x + z.cross(x) * n.y + x.cross(y) * n.z).normalize_or(Vec3::Y);
        let tt = (x * t.x + y * t.y + z * t.z).normalize_or(Vec3::X);
        m.vertex(q, nn, tt, uv, s.mat, s.part)
    };
    let ccw = |p: &[Vec2], want: bool| {
        let mut p = p.to_vec();
        if (area(&p) > 0.0) != want {
            p.reverse();
        }
        p
    };
    let loops: Vec<Vec<Vec2>> = std::iter::once(ccw(outer, true)).chain(holes.iter().map(|h| ccw(h, false))).collect();
    // (inset, height, lean of the normal towards +Z)
    let mut rows: Vec<(f32, f32, f32)> = Vec::new();
    let c = core::f32::consts::FRAC_1_SQRT_2;
    if bevel > 0.0 {
        rows.extend([(bevel, 0.0, -1.0), (bevel * (1.0 - c), bevel * (1.0 - c), -c)]);
    }
    rows.extend((0..=layers).map(|i| (0.0, bevel + (depth - 2.0 * bevel) * i as f32 / layers as f32, 0.0)));
    if bevel > 0.0 {
        rows.extend([(bevel * (1.0 - c), depth - bevel * (1.0 - c), c), (bevel, depth, 1.0)]);
    }
    for l in &loops {
        let st = stations(l, true);
        // Bevel corners must mitre together, so inset the points, not the split stations.
        let insets: Vec<Vec<Vec2>> = rows.iter().map(|r| offset(l, -r.0)).collect();
        let index: Vec<usize> = {
            let mut k = 0;
            st.iter()
                .map(|q| {
                    while l[k % l.len()] != q.p {
                        k += 1;
                    }
                    k % l.len()
                })
                .collect()
        };
        let base = m.vertices.len() as u32;
        let w = st.len() as u32;
        for (row, inset) in rows.iter().zip(&insets) {
            let flat = (1.0 - row.2 * row.2).max(0.0).sqrt();
            for (q, &i) in st.iter().zip(&index) {
                let p = inset[i];
                vertex(m, p.extend(row.1), Vec3::new(q.n.x * flat, q.n.y * flat, row.2), Vec3::new(-q.n.y, q.n.x, 0.0), Vec2::new(q.s, row.1));
            }
        }
        for j in 0..rows.len() as u32 - 1 {
            for i in 0..w - 1 {
                if st[i as usize].p == st[i as usize + 1].p {
                    continue;
                }
                let a = base + j * w + i;
                m.quad(a, a + 1, a + w + 1, a + w);
            }
        }
    }
    let inner: Vec<Vec<Vec2>> = loops.iter().map(|l| offset(l, -bevel)).collect();
    let (pts, tris) = triangulate(&inner[0], &inner[1..]);
    for top in [false, true] {
        let base = m.vertices.len() as u32;
        for p in &pts {
            let (z, n) = if top { (depth, Vec3::Z) } else { (0.0, -Vec3::Z) };
            vertex(m, p.extend(z), n, Vec3::X, *p);
        }
        for t in &tris {
            if top { m.tri(base + t[0], base + t[1], base + t[2]) } else { m.tri(base + t[0], base + t[2], base + t[1]) }
        }
    }
}

/// Box of the given size centred on the frame, edges rounded by `bevel`.
pub fn bevel_box(m: &mut MeshBuffer, s: Surf, at: Mat4, size: Vec3, bevel: f32) {
    let c = rect(size.x, size.y, 0.0);
    let outline = fillet(&c.iter().map(|&p| (p, bevel)).collect::<Vec<_>>(), 2, true);
    extrude(m, s, shift(at, 0.0, 0.0, -size.z * 0.5), &outline, &[], size.z, bevel);
}

/// Plate of `thickness` with round holes given as (centre, radius).
#[track_caller]
pub fn drilled_plate(m: &mut MeshBuffer, s: Surf, at: Mat4, outline: &[Vec2], holes: &[(Vec2, f32)], thickness: f32, bevel: f32) {
    let h: Vec<Vec<Vec2>> = holes.iter().map(|&(c, r)| circle(c, r, 16)).collect();
    extrude(m, s, at, outline, &h, thickness, bevel);
}
