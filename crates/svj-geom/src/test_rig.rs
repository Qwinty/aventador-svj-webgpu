//! G4 light rig (owner: worker-render-paint): a crowned nose section with crisp creases, real shutlines and
//! carbon inserts, standing on a carbon base, with paint, chrome and 18 % grey balls. Everything rests on the floor.
//!
//! Build-time variants, chosen with the `SVJ_RIG` environment variable:
//! `dense` is a car-sized stand-in for performance work, `materials` a sample board of every material.
//! `SVJ_RIG_DENSITY` multiplies the stand-in's triangle count; 1.0 is about 2.5 million.
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{vec2, vec3, Vec2, Vec3};
use svj_core::{hardpoints, MaterialId as M, PartId};

const PART: PartId = PartId::TestRig;

pub fn build(m: &mut MeshBuffer) {
    match option_env!("SVJ_RIG") {
        Some("dense") => dense(m),
        Some("materials") => sample_board(m),
        _ => light_rig(m),
    }
}

// ------------------------------------------------------------------ rounded polyhedra

/// A slightly bowed plane; `bow` is 1 / radius of the crown.
#[derive(Clone, Copy)]
struct Facet {
    n: Vec3,
    d: f32,
    center: Vec3,
    bow: f32,
    mat: M,
}
fn facet(n: [f32; 3], through: [f32; 3], bow: f32, mat: M) -> Facet {
    let n = Vec3::from(n).normalize();
    let p = Vec3::from(through);
    Facet { n, d: n.dot(p), center: p, bow, mat }
}
impl Facet {
    fn eval(&self, p: Vec3) -> (f32, Vec3) {
        let q = p - self.center;
        let t = q - self.n * q.dot(self.n);
        (self.n.dot(p) - self.d + 0.5 * self.bow * t.length_squared(), self.n + t * self.bow)
    }
}

/// Convex body whose edges are filleted by a smooth maximum over its facets.
struct Body {
    facets: Vec<Facet>,
    fillet: f32,
}

/// Keep the side where `n · p <= d`. `gap` leaves half a shutline.
#[derive(Clone, Copy)]
struct Cut {
    n: Vec3,
    d: f32,
    gap: f32,
}
/// Vertical cut through two plan points (x, z), keeping what lies to the right of someone walking a to b.
fn cut(a: [f32; 2], b: [f32; 2], gap: f32) -> Cut {
    let dir = vec2(b[0] - a[0], b[1] - a[1]).normalize();
    let n = vec3(dir.y, 0.0, -dir.x);
    Cut { n, d: n.dot(vec3(a[0], 0.0, a[1])) - gap * 0.5, gap }
}
fn flip(c: Cut) -> Cut {
    Cut { n: -c.n, d: -(c.d + c.gap * 0.5) - c.gap * 0.5, gap: c.gap }
}

#[derive(Clone, Copy, PartialEq)]
enum Edge {
    Crease(usize),
    Cut(usize),
}

struct Detail {
    /// Segments along each polygon edge.
    along: usize,
    /// Rings between the fillet and the centre of the face.
    inner: usize,
}
const FINE: Detail = Detail { along: 40, inner: 14 };
/// Distances from a crease, in units of the fillet size.
const FILLET_ROWS: [f32; 10] = [0.0, 1.0, 2.0, 3.2, 4.6, 6.4, 9.0, 13.0, 19.0, 28.0];

impl Body {
    /// Crowns are centred on their faces, so creases stay where the flat planes meet to within millimetres.
    fn new(facets: Vec<Facet>, fillet: f32) -> Self {
        let mut body = Body { facets, fillet };
        let centers: Vec<Option<Vec3>> = (0..body.facets.len())
            .map(|k| {
                let poly = body.polygon(k, &[]);
                (poly.len() > 2).then(|| poly.iter().map(|p| p.0).sum::<Vec3>() / poly.len() as f32)
            })
            .collect();
        for (f, c) in body.facets.iter_mut().zip(centers) {
            f.center = c.unwrap_or(f.center);
        }
        body
    }

    fn eval(&self, p: Vec3) -> (f32, Vec3) {
        let values: Vec<_> = self.facets.iter().map(|f| f.eval(p)).collect();
        let top = values.iter().fold(f32::MIN, |a, v| a.max(v.0));
        let (mut sum, mut grad) = (0.0, Vec3::ZERO);
        for (f, g) in values {
            let w = ((f - top) / self.fillet).exp();
            sum += w;
            grad += g * w;
        }
        (top + self.fillet * sum.ln(), grad / sum)
    }

    fn project(&self, mut p: Vec3) -> (Vec3, Vec3) {
        for _ in 0..5 {
            let (f, g) = self.eval(p);
            p -= g * (f / g.length_squared());
        }
        (p, self.eval(p).1.normalize())
    }

    /// Move a point onto the exact line where the two bowed facets, or a facet and a cut, meet.
    fn on_edge(&self, face: usize, edge: Edge, cuts: &[Cut], mut p: Vec3) -> Vec3 {
        for _ in 0..6 {
            let (fa, ga) = self.facets[face].eval(p);
            let (fb, gb) = match edge {
                Edge::Crease(k) => self.facets[k].eval(p),
                Edge::Cut(k) => (cuts[k].n.dot(p) - cuts[k].d, cuts[k].n),
            };
            // Minimum-norm step that zeroes both.
            let (aa, bb, ab) = (ga.dot(ga), gb.dot(gb), ga.dot(gb));
            let det = (aa * bb - ab * ab).max(1e-9);
            p -= ga * ((fa * bb - fb * ab) / det) + gb * ((fb * aa - fa * ab) / det);
        }
        p
    }

    /// The point where the face and both edges of a corner meet.
    fn corner(&self, face: usize, edges: [Edge; 2], cuts: &[Cut], start: Vec3) -> Vec3 {
        let mut p = start;
        for _ in 0..8 {
            let (f0, g0) = self.facets[face].eval(p);
            let [(f1, g1), (f2, g2)] = edges.map(|e| match e {
                Edge::Crease(k) => self.facets[k].eval(p),
                Edge::Cut(k) => (cuts[k].n.dot(p) - cuts[k].d, cuts[k].n),
            });
            // Solve grad · step = value by Cramer's rule.
            let det = g0.dot(g1.cross(g2));
            if det.abs() < 1e-4 {
                return start;
            }
            p -= (g1.cross(g2) * f0 + g2.cross(g0) * f1 + g0.cross(g1) * f2) / det;
        }
        if p.distance(start) < 0.08 { p } else { start }
    }

    fn polygon(&self, face: usize, cuts: &[Cut]) -> Vec<(Vec3, Edge)> {
        let f = &self.facets[face];
        let t = f.n.any_orthonormal_vector();
        let b = f.n.cross(t);
        let none = Edge::Crease(face);
        // Each entry is a corner and the edge that leaves it.
        let mut poly: Vec<(Vec3, Edge)> = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
            .iter()
            .map(|&(x, y)| (f.n * f.d + (t * x + b * y) * 20.0, none))
            .collect();
        let mut clip = |n: Vec3, d: f32, tag: Edge| {
            let mut out = Vec::with_capacity(poly.len() + 1);
            for i in 0..poly.len() {
                let (a, edge) = poly[i];
                let (c, _) = poly[(i + 1) % poly.len()];
                let (da, dc) = (n.dot(a) - d, n.dot(c) - d);
                let cross = a + (c - a) * (da / (da - dc));
                if da <= 0.0 {
                    out.push((a, edge));
                    if dc > 0.0 {
                        out.push((cross, tag));
                    }
                } else if dc <= 0.0 {
                    out.push((cross, edge));
                }
            }
            poly = out;
        };
        for (k, g) in self.facets.iter().enumerate().filter(|(k, _)| *k != face) {
            clip(g.n, g.d, Edge::Crease(k));
        }
        for (k, c) in cuts.iter().enumerate() {
            clip(c.n, c.d, Edge::Cut(k));
        }
        poly.dedup_by(|a, b| a.0.distance(b.0) < 1e-4);
        let count = poly.len();
        (0..count).map(|i| (self.corner(face, [poly[(i + count - 1) % count].1, poly[i].1], cuts, poly[i].0), poly[i].1)).collect()
    }

    /// Mesh the chosen facets inside `cuts`. `mat` replaces the facet material when given.
    fn panel(&self, m: &mut MeshBuffer, faces: &[usize], cuts: &[Cut], mat: Option<M>, part: PartId, detail: &Detail) {
        for &face in faces {
            let poly = self.polygon(face, cuts);
            if poly.len() < 3 {
                continue;
            }
            let f = &self.facets[face];
            let mat = mat.unwrap_or(f.mat);
            let axis = if f.n.x.abs() > 0.85 { Vec3::Z } else { Vec3::X };
            let warp = (axis - f.n * axis.dot(f.n)).normalize();
            let weft = f.n.cross(warp);
            let put = |m: &mut MeshBuffer, p: Vec3, n: Vec3| {
                m.vertex(p, n, warp - n * warp.dot(n), vec2(p.dot(warp), p.dot(weft)), mat, part)
            };

            // Outline with the exact edge curves.
            let n = detail.along;
            let count = poly.len();
            let mut outline: Vec<Vec3> = Vec::with_capacity(count * n);
            for i in 0..count {
                let (a, edge) = poly[i];
                let b = poly[(i + 1) % count].0;
                for k in 0..n {
                    let s = k as f32 / n as f32;
                    // Corners get denser spacing: that is where fillets meet.
                    let s = s * s * (3.0 - 2.0 * s) * 0.6 + s * 0.4;
                    outline.push(self.on_edge(face, edge, cuts, a.lerp(b, s)));
                }
            }
            let centroid = poly.iter().map(|p| p.0).sum::<Vec3>() / count as f32;
            let total = outline.len();
            // Inward direction and mitre length at every outline point.
            let inward: Vec<Vec3> = (0..total)
                .map(|i| {
                    let side = |a: Vec3, b: Vec3| f.n.cross(b - a).normalize_or_zero();
                    let (prev, here, next) = (outline[(i + total - 1) % total], outline[i], outline[(i + 1) % total]);
                    let (a, b) = (side(prev, here), side(here, next));
                    let mid = (a + b).normalize_or(a);
                    mid / mid.dot(a).max(0.35)
                })
                .collect();
            let reach = outline.iter().map(|p| p.distance(centroid)).fold(f32::MAX, f32::min);
            let fillet = self.fillet.min(reach * 0.25 / FILLET_ROWS[FILLET_ROWS.len() - 1]);
            let mut rings: Vec<Vec<u32>> = Vec::new();
            for row in FILLET_ROWS {
                rings.push((0..total).map(|i| {
                    let (p, n) = self.project(outline[i] + inward[i] * row * fillet);
                    put(m, p, n)
                }).collect());
            }
            let last = FILLET_ROWS[FILLET_ROWS.len() - 1] * fillet;
            for r in 1..detail.inner {
                let s = r as f32 / detail.inner as f32;
                rings.push((0..total).map(|i| {
                    let (p, n) = self.project((outline[i] + inward[i] * last).lerp(centroid, s));
                    put(m, p, n)
                }).collect());
            }
            for w in rings.windows(2) {
                for i in 0..total {
                    let j = (i + 1) % total;
                    m.quad(w[0][i], w[0][j], w[1][j], w[1][i]);
                }
            }
            let (p, nc) = self.project(centroid);
            let hub = put(m, p, nc);
            let inner = rings.last().unwrap().clone();
            for i in 0..total {
                m.tri(inner[i], inner[(i + 1) % total], hub);
            }

        }
    }
}

/// Even square cells over whole faces, like the lofted panels of the real car. `panel` fans out from
/// its centre, and long thin triangles make rays far more expensive than their number suggests.
fn grid_panel(body: &Body, m: &mut MeshBuffer, faces: &[usize], cuts: &[Cut], part: PartId, cell: f32) {
    for &face in faces {
        let poly = body.polygon(face, cuts);
        if poly.len() < 3 {
            continue;
        }
        let f = &body.facets[face];
        let n = poly.len();
        let axis = if f.n.x.abs() > 0.85 { Vec3::Z } else { Vec3::X };
        let warp = (axis - f.n * axis.dot(f.n)).normalize();
        let weft = f.n.cross(warp);
        let centroid = poly.iter().map(|p| p.0).sum::<Vec3>() / n as f32;
        for i in 0..n {
            let corner = poly[i].0;
            let next = corner.lerp(poly[(i + 1) % n].0, 0.5);
            let prev = corner.lerp(poly[(i + n - 1) % n].0, 0.5);
            let count = |a: Vec3, b: Vec3| ((a.distance(b) / cell).ceil() as usize).clamp(2, 1200);
            m.surface(count(corner, next), count(corner, prev), f.mat, part, |u, v| {
                let p = corner.lerp(next, u).lerp(prev.lerp(centroid, u), v);
                (body.project(p).0, vec2(p.dot(warp), p.dot(weft)))
            });
        }
    }
}

// ------------------------------------------------------------------ simple solids

fn ball(m: &mut MeshBuffer, c: Vec3, r: f32, mat: M, part: PartId, n: usize) {
    let grid: Vec<Vec<u32>> = (0..=n)
        .map(|j| {
            let (st, ct) = (j as f32 / n as f32 * PI).sin_cos();
            (0..=n * 2)
                .map(|i| {
                    let a = i as f32 / (n * 2) as f32 * TAU;
                    let (sp, cp) = a.sin_cos();
                    let out = vec3(sp * st, -ct, cp * st);
                    m.vertex(c + out * r, out, vec3(cp, 0.0, -sp), vec2(a * r, j as f32 / n as f32 * PI * r), mat, part)
                })
                .collect()
        })
        .collect();
    for w in grid.windows(2) {
        for i in 0..n * 2 {
            m.quad(w[0][i], w[0][i + 1], w[1][i + 1], w[1][i]);
        }
    }
}

/// Surface of revolution about +X through `c`; `profile` gives (axial, radius) with the outside on its left.
fn turned(m: &mut MeshBuffer, c: Vec3, mat: M, part: PartId, n: usize, profile: &[Vec2]) {
    let mut from = 0.0;
    for w in profile.windows(2) {
        let (a, b) = (w[0], w[1]);
        let span = a.distance(b);
        m.surface(n, 1, mat, part, |u, v| {
            let (s, co) = (u * TAU).sin_cos();
            let q = a.lerp(b, v);
            (c + vec3(q.x, s * q.y, co * q.y), vec2(u * TAU * a.y.max(b.y), from + v * span))
        });
        from += span;
    }
}

fn cuboid(m: &mut MeshBuffer, lo: Vec3, hi: Vec3, fillet: f32, mat: M, part: PartId, detail: &Detail) {
    let c = (lo + hi) * 0.5;
    let planes = [
        ([1.0, 0.0, 0.0], [hi.x, c.y, c.z]), ([-1.0, 0.0, 0.0], [lo.x, c.y, c.z]),
        ([0.0, 1.0, 0.0], [c.x, hi.y, c.z]), ([0.0, -1.0, 0.0], [c.x, lo.y, c.z]),
        ([0.0, 0.0, 1.0], [c.x, c.y, hi.z]), ([0.0, 0.0, -1.0], [c.x, c.y, lo.z]),
    ];
    let body = Body::new(planes.iter().map(|&(n, p)| facet(n, p, 0.0, mat)).collect(), fillet);
    body.panel(m, &[0, 1, 2, 3, 4, 5], &[], None, part, detail);
}

// ------------------------------------------------------------------ the light rig

/// Half cross-section of the nose from the middle of the bonnet to the sill: corner points, and how far
/// the metal bows out between each and the one before.
const SECTION: [(f32, f32, f32); 5] =
    [(0.360, 0.680, 0.020), (0.500, 0.645, 0.004), (0.765, 0.500, 0.016), (0.800, 0.310, 0.006), (0.785, 0.095, -0.006)];
/// Distance over which each corner is rounded. All but the first and last are creases.
const ROUND: [f32; 4] = [0.0025, 0.0014, 0.0045, 0.0030];
const TOP: f32 = 0.700;
/// Half a shutline.
const GAP: f32 = 0.0019;
/// Radius of a rolled panel edge.
const ROLL: f32 = 0.0018;
/// Radius where the nose turns into the front face.
const RIM: f32 = 0.007;

/// A crowned nose section, lofted along Z. Its skin is addressed by `s`, metres around the cross-section
/// from the middle, positive on the car's left, and by `z`. Creases, shutlines and openings are lines in
/// these coordinates, so everything built from them fits exactly.
struct Nose {
    /// `s` at each section corner.
    corners: [f32; 5],
}

impl Nose {
    fn new() -> Self {
        let mut corners = [0.0; 5];
        let mut from = vec2(0.0, SECTION[0].1);
        let mut s = 0.0;
        for (k, &(x, y, _)) in SECTION.iter().enumerate() {
            s += from.distance(vec2(x, y));
            corners[k] = s;
            from = vec2(x, y);
        }
        Nose { corners }
    }
    fn sill(&self) -> f32 {
        self.corners[4]
    }

    fn section(&self, s: f32) -> Vec2 {
        let a = s.abs();
        let sharp = |a: f32| {
            let k = self.corners.iter().position(|&c| a <= c).unwrap_or(4);
            let (x, y, bow) = SECTION[k];
            let to = vec2(x, y);
            if k == 0 {
                // One arch from corner to corner, so the middle of the bonnet has no seam.
                let t = a / self.corners[0];
                return vec2(x * t, y + (TOP - y) * (1.0 - t * t));
            }
            let from = vec2(SECTION[k - 1].0, SECTION[k - 1].1);
            let t = (a - self.corners[k - 1]) / (self.corners[k] - self.corners[k - 1]);
            let out = (to - from).perp().normalize();
            from.lerp(to, t) + out * (4.0 * bow * t * (1.0 - t))
        };
        let near = (0..4).find(|&k| (a - self.corners[k]).abs() < ROUND[k]);
        let p = near.map_or_else(|| sharp(a), |k| {
            let (c, r) = (self.corners[k], ROUND[k]);
            let t = (a - c + r) / (2.0 * r);
            let (p0, p1, p2) = (sharp(c - r), sharp(c), sharp(c + r));
            p0.lerp(p1, t).lerp(p1.lerp(p2, t), t)
        });
        vec2(p.x * s.signum(), p.y)
    }

    fn skin(&self, s: f32, z: f32) -> Vec3 {
        let q = self.section(s);
        let (w, rise) = ((z + 0.12) / 0.75, (q.y - 0.095) / 0.605);
        let ahead = (z + 0.25).max(0.0);
        vec3(q.x * (1.0 - 0.085 * w * w), q.y - rise * (0.02 + 0.03 * z + 0.24 * ahead * ahead), z)
    }

    /// The front face as a height over the XY plane: leaning back above a crease, tucked in below it.
    fn front(x: f32, y: f32) -> f32 {
        let d = y - 0.30;
        0.690 - 0.36 * x * x - 0.22 * d * d - 0.15 * d - 0.250 * (d * d + 0.000016).sqrt()
    }
    /// Where the skin meets the front face.
    fn rim(&self, s: f32) -> f32 {
        let mut z = 0.55;
        for _ in 0..12 {
            let p = self.skin(s, z);
            z = Self::front(p.x, p.y);
        }
        z
    }

    fn normal(&self, s: f32, z: f32) -> Vec3 {
        let h = 3e-4;
        let ds = self.skin(s + h, z) - self.skin(s - h, z);
        let dz = self.skin(s, z + h) - self.skin(s, z - h);
        dz.cross(ds).normalize()
    }

    /// Columns between two values of `s`, even except where a crease or a rounded corner needs more.
    fn columns(&self, a: f32, b: f32, extra: &[f32]) -> Vec<f32> {
        let count = ((b - a) / 0.006).ceil().max(1.0) as usize;
        let mut out: Vec<f32> = (0..=count).map(|i| a + (b - a) * i as f32 / count as f32).collect();
        for (k, r) in ROUND.iter().enumerate() {
            for side in [1.0, -1.0] {
                out.extend((-4..=4).map(|i| side * (self.corners[k] + r * i as f32 / 4.0)));
            }
        }
        out.extend_from_slice(extra);
        out.retain(|s| *s >= a && *s <= b);
        out.sort_by(f32::total_cmp);
        out.dedup_by(|x, y| (*x - *y).abs() < 5e-5);
        out
    }

    /// Skin over `columns`, each running from `back(s)` to `front(s)`, sunk by `drop`.
    fn sheet(&self, m: &mut MeshBuffer, columns: &[f32], back: impl Fn(f32) -> f32, front: impl Fn(f32) -> f32, drop: f32, mat: M) {
        let rows = 110;
        let grid: Vec<Vec<u32>> = columns
            .iter()
            .map(|&s| {
                let (a, b) = (back(s), front(s));
                (0..=rows)
                    .map(|j| {
                        let z = a + (b - a) * j as f32 / rows as f32;
                        let n = self.normal(s, z);
                        let along = (self.skin(s + 1e-3, z) - self.skin(s - 1e-3, z)).normalize();
                        m.vertex(self.skin(s, z) - n * drop, n, along, vec2(s, z), mat, PART)
                    })
                    .collect()
            })
            .collect();
        for w in grid.windows(2) {
            for j in 0..rows {
                m.quad(w[0][j], w[0][j + 1], w[1][j + 1], w[1][j]);
            }
        }
    }

    /// Rolls a panel edge over and sends it down into the gap. The panel lies to the left of the path
    /// for someone walking along it on the outside.
    fn edge(&self, m: &mut MeshBuffer, path: &[(f32, f32)], drop: f32, mat: M) {
        let points: Vec<(Vec3, Vec3)> = path.iter().map(|&(s, z)| {
            let n = self.normal(s, z);
            (self.skin(s, z) - n * drop, n)
        }).collect();
        let last = points.len() - 1;
        let grid: Vec<Vec<u32>> = points
            .iter()
            .enumerate()
            .map(|(i, &(p, up))| {
                let walk = (points[(i + 1).min(last)].0 - points[i.max(1) - 1].0).normalize();
                let out = walk.cross(up).normalize();
                (0..=9)
                    .map(|step| {
                        let (s, c) = (step.min(8) as f32 / 8.0 * PI * 0.5).sin_cos();
                        let deep = if step == 9 { 0.018 } else { 0.0 };
                        let at = p + out * ROLL * s - up * (ROLL * (1.0 - c) + deep);
                        m.vertex(at, (up * c + out * s).normalize(), walk, vec2(path[i].0, path[i].1), mat, PART)
                    })
                    .collect()
            })
            .collect();
        for w in grid.windows(2) {
            for k in 0..9 {
                m.quad(w[0][k], w[0][k + 1], w[1][k + 1], w[1][k]);
            }
        }
    }

    /// The painted front face with a rounded rim all the way round.
    fn face(&self, m: &mut MeshBuffer) {
        let normal = |x: f32, y: f32| {
            let h = 3e-4;
            vec3(Self::front(x - h, y) - Self::front(x + h, y), Self::front(x, y - h) - Self::front(x, y + h), 2.0 * h).normalize()
        };
        let columns = self.columns(-self.sill(), self.sill(), &[]);
        // Outline of the flat part, pulled in by the rim radius.
        let outline: Vec<Vec2> = columns.iter().map(|&s| {
            let p = self.skin(s, self.rim(s));
            let n = self.normal(s, self.rim(s));
            p.truncate() - vec2(n.x, n.y).normalize() * RIM
        }).collect();
        let last = outline.len() - 1;
        let strip: Vec<Vec<u32>> = columns.iter().zip(&outline).map(|(&s, q)| {
            let (corner, from) = (self.skin(s, self.rim(s)), self.skin(s, self.rim(s) - RIM));
            let to = q.extend(Self::front(q.x, q.y));
            let (na, nb) = (self.normal(s, self.rim(s) - RIM), normal(q.x, q.y));
            (0..=10).map(|k| {
                let t = k as f32 / 10.0;
                let p = from.lerp(corner, t).lerp(corner.lerp(to, t), t);
                m.vertex(p, na.lerp(nb, t).normalize(), Vec3::X, vec2(s, t * RIM), M::BodyPaint, PART)
            }).collect()
        }).collect();
        for w in strip.windows(2) {
            for k in 0..10 {
                m.quad(w[0][k], w[0][k + 1], w[1][k + 1], w[1][k]);
            }
        }
        // Fill in rings that close in on a point of the crease; the lower edge runs straight from sill to sill.
        let (a, b) = (outline[last], outline[0]);
        let ring: Vec<Vec2> = outline.iter().copied().chain((1..200).map(|i| a.lerp(b, i as f32 / 200.0))).collect();
        let rings = 110;
        let grid: Vec<Vec<u32>> = (0..=rings).map(|j| {
            let t = j as f32 / rings as f32;
            ring.iter().map(|q| {
                let q = q.lerp(vec2(0.0, 0.30), t);
                m.vertex(q.extend(Self::front(q.x, q.y)), normal(q.x, q.y), Vec3::X, q, M::BodyPaint, PART)
            }).collect()
        }).collect();
        for w in grid.windows(2) {
            for i in 0..ring.len() {
                let k = (i + 1) % ring.len();
                m.quad(w[0][i], w[0][k], w[1][k], w[1][i]);
            }
        }
    }
}

/// Rectangle with rounded corners on the skin.
#[derive(Clone, Copy)]
struct Opening {
    s: [f32; 2],
    z: [f32; 2],
    r: f32,
}
impl Opening {
    fn shrunk(self, by: f32) -> Self {
        Opening { s: [self.s[0] + by, self.s[1] - by], z: [self.z[0] + by, self.z[1] - by], r: self.r - by }
    }
    /// How far the corner rounding pulls the ends of the column at `s` in.
    fn inset(&self, s: f32) -> f32 {
        let d = (self.r - (s - self.s[0]).min(self.s[1] - s)).clamp(0.0, self.r);
        self.r - (self.r * self.r - d * d).max(0.0).sqrt()
    }
    /// Columns that follow the rounding.
    fn steps(&self) -> Vec<f32> {
        (0..=10).flat_map(|i| {
            let d = self.r * (1.0 - (i as f32 / 10.0 * PI * 0.5).cos());
            [self.s[0] + d, self.s[1] - d]
        }).collect()
    }
    /// Counter-clockwise seen from outside, closed.
    fn outline(&self) -> Vec<(f32, f32)> {
        let ([s0, s1], [z0, z1], r) = (self.s, self.z, self.r);
        let centers = [(s1 - r, z1 - r), (s0 + r, z1 - r), (s0 + r, z0 + r), (s1 - r, z0 + r)];
        let mut path = Vec::new();
        for (k, &(cs, cz)) in centers.iter().enumerate() {
            for i in 0..=10 {
                let a = (k as f32 + i as f32 / 10.0) * PI * 0.5;
                path.push((cs + r * a.cos(), cz + r * a.sin()));
            }
            // The straight part, so that long edges follow the crown.
            let from = *path.last().unwrap();
            let a = (k as f32 + 1.0) * PI * 0.5;
            let (ns, nz) = centers[(k + 1) % 4];
            let to = (ns + r * a.cos(), nz + r * a.sin());
            path.extend((1..40).map(|i| {
                let t = i as f32 / 40.0;
                (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
            }));
        }
        path.push(path[0]);
        path
    }
}

fn light_rig(m: &mut MeshBuffer) {
    let nose = Nose::new();
    let (paint, sill) = (M::BodyPaint, nose.sill());
    let cut = GAP + ROLL;
    let back = |_: f32| -0.62;
    let front = |s: f32| nose.rim(s) - 0.105;
    let end = |s: f32| nose.rim(s) - RIM;
    let line = |a: f32, b: f32, z: &dyn Fn(f32) -> f32| nose.columns(a, b, &[]).into_iter().map(|s| (s, z(s))).collect::<Vec<_>>();
    let side = |s: f32, a: f32, b: f32| (0..=90).map(|i| (s, a + (b - a) * i as f32 / 90.0)).collect::<Vec<_>>();
    let reversed = |mut path: Vec<(f32, f32)>| { path.reverse(); path };

    // Bonnet, nose band and front face.
    let seam = 0.386;
    let wide = seam - cut;
    let bonnet_front = |s: f32| front(s) - cut;
    let band_back = |s: f32| front(s) + cut;
    nose.sheet(m, &nose.columns(-wide, wide, &[]), back, bonnet_front, 0.0, paint);
    nose.edge(m, &reversed(line(-wide, wide, &bonnet_front)), 0.0, paint);
    nose.edge(m, &side(wide, back(0.0), bonnet_front(wide)), 0.0, paint);
    nose.edge(m, &reversed(side(-wide, back(0.0), bonnet_front(-wide))), 0.0, paint);
    nose.sheet(m, &nose.columns(-sill, sill, &[]), band_back, end, 0.0, paint);
    nose.edge(m, &line(-sill, sill, &band_back), 0.0, paint);
    nose.face(m);

    // Wings, each with a carbon insert whose cloth runs over the crease in one piece.
    for flank in [1.0f32, -1.0] {
        let span = |a: f32, b: f32| if flank > 0.0 { [a, b] } else { [-b, -a] };
        let wing = span(seam + cut, sill);
        let hole = Opening { s: span(0.430, 0.655), z: [0.060, 0.300], r: 0.022 };
        let mid = nose.columns(hole.s[0], hole.s[1], &hole.steps());
        nose.sheet(m, &nose.columns(wing[0], hole.s[0], &[]), back, bonnet_front, 0.0, paint);
        nose.sheet(m, &nose.columns(hole.s[1], wing[1], &[]), back, bonnet_front, 0.0, paint);
        nose.sheet(m, &mid, back, |s| hole.z[0] + hole.inset(s), 0.0, paint);
        nose.sheet(m, &mid, |s| hole.z[1] - hole.inset(s), bonnet_front, 0.0, paint);
        nose.edge(m, &reversed(line(wing[0], wing[1], &bonnet_front)), 0.0, paint);
        let seam_side = side(flank * (seam + cut), back(0.0), bonnet_front(seam));
        nose.edge(m, &if flank > 0.0 { reversed(seam_side) } else { seam_side }, 0.0, paint);
        nose.edge(m, &reversed(hole.outline()), 0.0, paint);
        let insert = hole.shrunk(0.0085 + ROLL);
        let columns = nose.columns(insert.s[0], insert.s[1], &insert.steps());
        nose.sheet(m, &columns, |s| insert.z[0] + insert.inset(s), |s| insert.z[1] - insert.inset(s), 0.0010, M::CarbonTwillGloss);
        nose.edge(m, &insert.outline(), 0.0010, M::CarbonTwillGloss);
        seal(m, &nose, hole.shrunk(0.0043 + ROLL * 0.5), 0.0036);
    }
    // Seen only from behind and through the gaps.
    let middle = m.vertex(vec3(0.0, 0.35, -0.62), Vec3::NEG_Z, Vec3::X, vec2(0.0, 0.35), M::SatinBlackPlastic, PART);
    let rear: Vec<u32> = nose.columns(-sill, sill, &[]).iter().map(|&s| {
        let p = nose.skin(s, -0.62);
        m.vertex(p, Vec3::NEG_Z, Vec3::X, p.truncate(), M::SatinBlackPlastic, PART)
    }).collect();
    for w in rear.windows(2) {
        m.tri(middle, w[0], w[1]);
    }
    nose.sheet(m, &nose.columns(-sill, sill, &[]), back, end, 0.016, M::MatteBlackCavity);

    base(m);
    ball(m, vec3(-1.10, 0.15, 0.80), 0.15, M::BodyPaint, PART, 128);
    ball(m, vec3(1.30, 0.16, 0.52), 0.16, M::TestChrome, PART, 128);
    ball(m, vec3(1.02, 0.12, 0.98), 0.12, M::TestGrey18, PART, 96);
}

/// Rubber bead of radius `r` that fills the seat around an insert.
fn seal(m: &mut MeshBuffer, nose: &Nose, path: Opening, r: f32) {
    let points: Vec<(Vec3, Vec3)> = path.outline().iter().map(|&(s, z)| (nose.skin(s, z), nose.normal(s, z))).collect();
    let last = points.len() - 1;
    let mut run = 0.0;
    let grid: Vec<Vec<u32>> = points.iter().enumerate().map(|(i, &(p, up))| {
        let walk = (points[if i == last { 1 } else { i + 1 }].0 - points[if i == 0 { last - 1 } else { i - 1 }].0).normalize();
        let out = walk.cross(up).normalize();
        run += if i > 0 { p.distance(points[i - 1].0) } else { 0.0 };
        (0..=14).map(|k| {
            let (s, c) = ((k as f32 / 14.0 - 0.5) * PI * 1.25).sin_cos();
            let n = (out * s + up * c).normalize();
            m.vertex(p - up * (r + 0.0012) + n * r, n, walk, vec2(run, k as f32 * r * 0.28), M::RubberSeal, PART)
        }).collect()
    }).collect();
    for w in grid.windows(2) {
        for k in 0..14 {
            m.quad(w[0][k], w[0][k + 1], w[1][k + 1], w[1][k]);
        }
    }
}

/// Carbon plate that lies on the floor under the nose, and the dark plinth between them.
fn base(m: &mut MeshBuffer) {
    let c = M::CarbonTwillGloss;
    let mut facets = vec![
        facet([0.0, 1.0, 0.0], [0.0, 0.034, 0.1], 0.012, c),
        facet([0.0, 0.9, 1.0], [0.0, 0.026, 0.850], 0.0, c),
        facet([0.0, -0.1, 1.0], [0.0, 0.010, 0.858], 0.0, c),
        facet([0.0, 0.0, -1.0], [0.0, 0.01, -0.68], 0.0, c),
        facet([0.0, -1.0, 0.0], [0.0, 0.0005, 0.0], 0.0, M::MatteBlackCavity),
    ];
    for side in [1.0, -1.0] {
        facets.push(facet([0.80 * side, 0.0, 1.0], [0.60 * side, 0.01, 0.80], 0.0, c));
        facets.push(facet([side, 0.0, 0.05], [0.90 * side, 0.01, 0.1], 0.0, c));
        facets.push(facet([side, 0.9, 0.05], [0.892 * side, 0.026, 0.1], 0.0, c));
    }
    let count = facets.len();
    Body::new(facets, 0.0008).panel(m, &(0..count).collect::<Vec<_>>(), &[], None, PART, &FINE);
    cuboid(m, vec3(-0.71, 0.030, -0.615), vec3(0.71, 0.110, 0.44), 0.004, M::GlossBlack, PART, &Detail { along: 12, inner: 4 });
}

// ------------------------------------------------------------------ every material on a board

fn sample_board(m: &mut MeshBuffer) {
    let columns = 12;
    for (i, &(mat, _)) in M::ALL.iter().enumerate() {
        let (col, row) = (i % columns, i / columns);
        let c = vec3((col as f32 - 5.5) * -0.235, 0.105 + row as f32 * 0.125, 0.70 - row as f32 * 0.265);
        let (screen, r) = (matches!(mat, M::TftScreen | M::CenterScreen), 0.095);
        if screen {
            m.surface(4, 4, mat, PART, |u, v| (c + vec3((u - 0.5) * 0.2, (v - 0.5) * 0.12, 0.0), vec2(u, v)));
            continue;
        }
        if row > 0 && col % 3 == 0 {
            // A post keeps the upper rows from floating.
            cuboid(m, vec3(c.x - 0.006, 0.0, c.z - 0.05), vec3(c.x + 0.006, c.y - r, c.z - 0.03), 0.001, M::SatinBlackPlastic, PART, &Detail { along: 2, inner: 1 });
        }
        ball(m, c, r, mat, PART, 48);
    }
}

// ------------------------------------------------------------------ performance stand-in

/// A car-sized scene in about 120 parts with the car's mix of materials, for frame-time work.
fn dense(m: &mut MeshBuffer) {
    let density: f32 = option_env!("SVJ_RIG_DENSITY").map_or(1.0, |d| d.parse().expect("SVJ_RIG_DENSITY is a number"));
    let k = |n: usize| ((n as f32 * (density * 0.55).sqrt()).round() as usize).max(3);
    let paint = M::BodyPaint;
    let fine = Detail { along: k(60), inner: k(12) };
    let cell = 0.0072 / density.sqrt();
    let shell = Body::new(
        vec![
            facet([0.0, 1.0, 0.05], [0.0, 1.13, -0.2], 0.10, paint),
            facet([0.0, 0.82, 1.0], [0.0, 0.92, 0.55], 0.10, M::WindowGlass),
            facet([0.0, 1.0, -0.22], [0.0, 0.94, -1.4], 0.10, paint),
            facet([0.75, 1.0, 0.0], [0.70, 0.95, -0.2], 0.12, M::WindowGlassTinted),
            facet([-0.75, 1.0, 0.0], [-0.70, 0.95, -0.2], 0.12, M::WindowGlassTinted),
            facet([1.0, 0.10, 0.0], [1.02, 0.45, 0.0], 0.04, paint),
            facet([-1.0, 0.10, 0.0], [-1.02, 0.45, 0.0], 0.04, paint),
            facet([0.0, 0.10, -1.0], [0.0, 0.50, -2.35], 0.10, M::CarbonTwillGloss),
            facet([0.0, -1.0, 0.0], [0.0, 0.13, 0.0], 0.0, M::SatinBlackPlastic),
        ],
        0.003,
    );
    let gap = 0.0038;
    let door_front = cut([-2.0, 0.55], [2.0, 0.55], gap);
    let door_back = cut([2.0, -0.75], [-2.0, -0.75], gap);
    // The bonnet meets the windscreen in a concave line, so the nose is a body of its own.
    let nose = Body::new(
        vec![
            facet([0.0, 1.0, 0.16], [0.0, 0.66, 1.45], 0.10, paint),
            facet([0.0, 0.30, 1.0], [0.0, 0.40, 2.38], 0.12, paint),
            facet([0.45, 1.0, 0.10], [0.72, 0.62, 1.3], 0.20, paint),
            facet([-0.45, 1.0, 0.10], [-0.72, 0.62, 1.3], 0.20, paint),
            facet([1.0, 0.10, 0.18], [0.78, 0.45, 1.6], 0.04, paint),
            facet([-1.0, 0.10, 0.18], [-0.78, 0.45, 1.6], 0.04, paint),
            facet([0.0, -1.0, 0.0], [0.0, 0.13, 0.0], 0.0, M::SatinBlackPlastic),
            facet([0.0, 0.0, -1.0], [0.0, 0.4, 0.5], 0.0, M::MatteBlackCavity),
        ],
        0.002,
    );
    grid_panel(&nose, m, &[0, 1, 2, 3, 4, 5, 6], &[door_front], PartId::FrontHood, cell);
    grid_panel(&shell, m, &[1, 3, 4, 5, 6], &[door_front], PartId::ShellStatic, cell);
    grid_panel(&shell, m, &[2, 7], &[door_back], PartId::EngineDeck, cell);
    grid_panel(&shell, m, &[3, 4, 5, 6], &[door_back], PartId::SideIntakeL, cell);
    let middle = [flip(door_front), flip(door_back)];
    grid_panel(&shell, m, &[3, 5], &middle, PartId::DoorL, cell);
    grid_panel(&shell, m, &[4, 6], &middle, PartId::DoorR, cell);
    grid_panel(&shell, m, &[0, 1, 2, 8], &middle, PartId::ShellStatic, cell);

    for i in 0..4 {
        let hub = hardpoints::corner(i).hub;
        let r = hub.y;
        let part = PartId::WheelSpin.nth(i);
        let tyre = |u: f32, v: f32| {
            let (s, c) = (u * TAU).sin_cos();
            let (t, k) = (v * TAU).sin_cos();
            let ripple = 0.0015 * (u * TAU * 90.0).sin() * k.max(0.0);
            let rad = r - 0.055 + (0.055 + ripple) * k;
            (hub + vec3(0.13 * t, s * rad, c * rad), vec2(u * TAU * r, v * 0.5))
        };
        m.surface(k(720), k(40), M::TireSidewall, part, tyre);
        for spoke in 0..10 {
            let a = spoke as f32 * TAU / 10.0;
            m.surface(k(24), k(90), M::WheelBronzeSatin, part, |u, v| {
                let (s, c) = (u * TAU).sin_cos();
                let radial = 0.04 + v * (r - 0.09);
                let (sa, ca) = (a + 0.10 * (v * 9.0).sin()).sin_cos();
                let side = 0.013 * s;
                (hub + vec3(0.10 * hub.x.signum() + 0.012 * c, sa * radial + ca * side, ca * radial - sa * side), vec2(v * r, u * 0.08))
            });
        }
        turned(m, hub, M::CarbonCeramicRotor, part, k(220), &[vec2(-0.02, 0.10), vec2(-0.02, 0.20), vec2(0.02, 0.20), vec2(0.02, 0.10)]);
        for (first, mat) in [(PartId::Upright, M::AluminumCast), (PartId::LowerWishbone, M::SteelDark), (PartId::UpperWishbone, M::SteelDark), (PartId::Pushrod, M::AluminumMachined), (PartId::Rocker, M::AluminumMachined), (PartId::DamperBody, M::AnodizedGold), (PartId::DamperRod, M::SteelPolished), (PartId::Spring, M::SpringOhlinsYellow), (PartId::Halfshaft, M::SteelDark), (PartId::TieRod, M::HardwareZinc)] {
            let slot = (first.0 - PartId::Upright.0) as f32 / 4.0;
            let c = hub + vec3(-hub.x.signum() * (0.14 + 0.055 * slot), 0.02 * slot, 0.03 * (slot - 5.0));
            coil(m, c, 0.035 + 0.004 * slot, 0.16, 7.0, mat, first.nth(i), k(220), k(14));
        }
    }
    let bay = [
        (PartId::EngineExternal, M::MagnesiumWrinkleBlack, 0.70f32), (PartId::EngineCasing, M::AluminumCast, 0.46),
        (PartId::EngineInternalStatic, M::SteelDark, 0.50), (PartId::GearboxCasing, M::AluminumCast, 0.40),
        (PartId::ExhaustStatic, M::InconelHeader, 0.38), (PartId::SuspensionStatic, M::AluminumForged, 0.52),
        (PartId::EngineBayTrim, M::CarbonTwillGloss, 0.62), (PartId::MonocoqueStatic, M::MonocoqueCarbonMatte, 0.34),
        (PartId::InteriorStatic, M::AlcantaraBlack, 0.55), (PartId::DrivelineStatic, M::AluminumCast, 0.30),
    ];
    for (slot, &(part, mat, y)) in bay.iter().enumerate() {
        let z = if matches!(part, PartId::MonocoqueStatic | PartId::InteriorStatic) { 0.0 } else { -1.05 };
        for j in 0..6 {
            let a = j as f32 * 1.05 + slot as f32;
            coil(m, vec3(0.30 * a.sin(), y, z + 0.32 * a.cos()), 0.055, 0.30, 9.0, mat, part, k(420), k(16));
        }
    }
    for id in PartId::Crankshaft.0..PartId::TunnelTrim.0 {
        let slot = (id - PartId::Crankshaft.0) as f32;
        let c = vec3(0.14 * (slot * 2.4).sin(), 0.42 + 0.10 * (slot * 1.7).cos(), -0.55 - 0.013 * slot);
        coil(m, c, 0.022, 0.06, 4.0, M::SteelPolished, PartId(id), k(90), k(12));
    }
    // Hardware on the outside: wing, lamps, sills.
    cuboid(m, vec3(-0.85, 1.04, -2.42), vec3(0.85, 1.065, -2.10), 0.004, M::CarbonTwillGloss, PartId::RearWingStatic, &fine);
    for side in [1.0f32, -1.0] {
        ball(m, vec3(0.72 * side, 0.60, 1.98), 0.09, M::LampLensClear, PartId::LampStatic, k(60));
        ball(m, vec3(0.72 * side, 0.60, 1.98), 0.05, M::DrlEmitterWhite, PartId::LampStatic, k(40));
        cuboid(m, vec3(0.9 * side - 0.12, 0.09, -0.9), vec3(0.9 * side + 0.12, 0.13, 0.9), 0.002, M::CarbonTwillGloss, PartId::UnderbodyStatic, &fine);
    }
}

/// Helical tube along X: plenty of small curved triangles, like springs, hoses and runners.
#[allow(clippy::too_many_arguments)]
fn coil(m: &mut MeshBuffer, c: Vec3, radius: f32, length: f32, turns: f32, mat: M, part: PartId, nu: usize, nv: usize) {
    let wire = (length / turns * 0.36).min(radius * 0.4);
    m.surface(nu, nv, mat, part, |u, v| {
        let (s, k) = (u * TAU * turns).sin_cos();
        let axis = c + vec3((u - 0.5) * length, s * radius, k * radius);
        let out = vec3(0.0, s, k);
        let (t, w) = (-v * TAU).sin_cos();
        (axis + out * wire * w + Vec3::X * wire * t, vec2(u * TAU * turns * radius, v * TAU * wire))
    });
}
