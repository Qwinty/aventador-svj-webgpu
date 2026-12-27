//! Forged Leirion rim. The face is split along the spoke centre lines into 14 cells, one per
//! window: 7 hexagonal ones between neighbouring stems and 7 inside the Y forks. Each cell is a set
//! of rings running from the centre lines to the window edge, down the wall and across the back,
//! so ledges, ridges, pockets and edge radii are rows of the mesh.
use super::Spec;
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::{MaterialId as M, PartId};

/// Half the angle between the two landings of one Y.
const FORK_HALF: f32 = 18.0 * PI / 180.0;
/// Half angles of the slots milled into the hub and lip lands of a hex window.
const HUB_SLOT: f32 = STEM * 0.60;
const LIP_SLOT: f32 = (STEM - FORK_HALF) * 0.82;
const STEM: f32 = PI / 7.0;
const ARM_HALF: f32 = 0.0087;
/// Width of the raised edge between a hex window and the groove of the stem.
const RIDGE: f32 = 0.0072;
/// Land between the bore bead and the round end of a groove.
const NOSE_GAP: f32 = 0.0030;
/// Greatest depth of the groove in a stem.
const CHANNEL: f32 = 0.0092;
/// `uv.x` of the cells tells the shader how deep in a hollow a point lies, from 0 to 1, on top of this number: bronze
/// walls light each other there (`HOLLOW_UV` in `bsdf_materials.wgsl`). The material has no other use for it.
const HOLLOW_UV: f32 = 10.0;

/// Everything here is in the wheel frame: +Z outboard, +Y up, origin at the tyre centre.
pub struct Rim {
    /// Radius where the face runs under the lip.
    face_r: f32,
    /// Outer radius of the hub bore bead.
    pub hub_r: f32,
    fork_r: f32,
    /// Axial position of the face at the lip.
    face_z: f32,
    drop: f32,
    /// Size relative to the rear rim.
    k: f32,
}

fn dir(a: f32) -> Vec2 {
    v2(a.sin(), a.cos())
}

/// Intersection of two lines given as point and direction.
fn meet(p: Vec2, d: Vec2, q: Vec2, e: Vec2) -> Vec2 {
    p + d * ((q - p).perp_dot(e) / d.perp_dot(e))
}

/// Where a ray from `c` leaves the outline.
fn ray_hit(poly: &[Vec2], c: Vec2, d: Vec2) -> Vec2 {
    let n = poly.len();
    let mut best = 0.0f32;
    for i in 0..n {
        let (a, b) = (poly[i] - c, poly[(i + 1) % n] - c);
        let (sa, sb) = (d.perp_dot(a), d.perp_dot(b));
        if (sa <= 0.0) != (sb <= 0.0) || sa == 0.0 {
            let t = if sa == sb { 0.0 } else { sa / (sa - sb) };
            best = best.max(a.lerp(b, t).dot(d));
        }
    }
    c + d * best
}

/// Arc about the origin between two angles from +Y, end points excluded.
fn arc(r: f32, from: f32, to: f32, n: usize) -> impl Iterator<Item = Vec2> {
    (1..=n).map(move |i| dir(from + (to - from) * i as f32 / (n + 1) as f32) * r)
}

/// One row of a cell: which outline it follows, how far outside it, and its depth.
#[derive(Clone, Copy)]
enum Row {
    /// Between the centre line (1) and the ridge edge (0), hollowed by the spoke channel.
    Channel(f32),
    /// `d` outside the first window outline at height `h`.
    Edge(f32, f32),
    /// The same for the second (through) outline of a fork window.
    Through(f32, f32),
    /// `d` outside the through outline, `up` above the back face.
    Back(f32, f32),
    BackCentre,
}

impl Rim {
    pub fn new(s: &Spec) -> Self {
        let flange = s.flange_r();
        let k = flange / 0.284;
        Self { face_r: flange - 0.003, hub_r: 0.0535 * k, fork_r: 0.615 * (flange - 0.003), face_z: s.lip_z() - 0.0013, drop: s.dish, k }
    }

    /// Axial position of the spoke face at radius `r`: a flat band at the lip, then the dish.
    pub fn face(&self, r: f32) -> f32 {
        let outer = self.face_r - 0.014 * self.k;
        let t = ((outer - r) / (outer - self.hub_r)).clamp(0.0, 1.0);
        self.face_z - self.drop * t.powf(1.22)
    }

    /// Axial position of the back of the spokes.
    pub fn back(&self, r: f32) -> f32 {
        let t = ((r - self.hub_r) / (self.face_r - self.hub_r)).clamp(0.0, 1.0);
        self.face(r) - (0.050 - 0.024 * t.powf(0.6)) * self.k.sqrt()
    }

    /// Depth of the channel milled into the stems, at a point of a centre line.
    fn channel(&self, p: Vec2) -> f32 {
        let r = p.length();
        let smooth = |a: f32, b: f32| {
            let t = ((r - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let k = self.k;
        let run = ((r - self.hub_r - 0.02 * k) / (self.fork_r - self.hub_r - 0.02 * k)).max(0.0);
        let depth = CHANNEL - 0.0062 * run.min(1.0);
        depth * k * (1.0 - smooth(self.fork_r - 0.004 * k, self.fork_r + 0.020 * k))
    }

    /// Where a point of a hex cell lies in the groove of the stem beside it: 0 on the centre line,
    /// 1 on the edge. Towards the hub the groove closes in a half round.
    fn groove(&self, p: Vec2) -> f32 {
        let k = self.k;
        let q = v2(p.x.abs(), p.y);
        let (along, across) = (q.dot(dir(STEM)), q.perp_dot(dir(STEM)).abs());
        let half = |r: f32| (0.0208 + (0.0158 - 0.0208) * (r - 0.080 * k) / (self.fork_r - 0.080 * k)) * k - RIDGE;
        let centre = self.hub_r + NOSE_GAP * k + half(self.hub_r + 0.018 * k);
        if along > centre { across / half(along) } else { v2(centre - along, across).length() / half(centre) }
    }

    /// Hexagonal window between two stems, `d` outside its edge. Axis +Y, stems at ±π/7.
    fn hex_window(&self, d: f32) -> Vec<Vec2> {
        let k = self.k;
        let (s, n) = (dir(STEM), -dir(STEM).perp() * -1.0);
        let fork = s * self.fork_r;
        let land = dir(STEM - FORK_HALF) * self.face_r;
        let a = (land - fork).normalize();
        // Stem flank, tapering from hub to fork.
        let (p0, p1) = (s * 0.080 * k + n * (0.0208 * k - d), fork + n * (0.0158 * k - d));
        let f = p1 - p0;
        let arm = fork + a.perp() * (ARM_HALF - d);
        let hub_y = 0.0800 * k - d;
        let rim = self.face_r - 0.0165 * k + d;
        let hub_corner = meet(p0, f, v2(0.0, hub_y), Vec2::X);
        let fork_corner = meet(p0, f, arm, a);
        let b = arm.dot(a);
        let rim_corner = arm + a * (-b + (b * b + rim * rim - arm.length_squared()).sqrt());
        let end = rim_corner.x.atan2(rim_corner.y);
        let mut c = vec![(hub_corner, 0.0075 * k + d), (fork_corner, 0.012 * k + d), (rim_corner, 0.0060 * k + d)];
        c.extend(arc(rim, end, -end, 3).map(|p| (p, 0.0)));
        let left: Vec<_> = c[..3].iter().rev().map(|&(p, r)| (v2(-p.x, p.y), r)).collect();
        c.extend(left);
        fillet(&c, density::SPOKE_FILLET, true)
    }

    fn hex_cell(&self) -> Vec<Vec2> {
        let half = [dir(STEM) * self.hub_r, dir(STEM) * self.fork_r, dir(STEM - FORK_HALF) * self.face_r];
        let mut c = half.to_vec();
        c.extend(arc(self.face_r, STEM - FORK_HALF, FORK_HALF - STEM, 11));
        c.extend(half.iter().rev().map(|p| v2(-p.x, p.y)));
        c.extend(arc(self.hub_r, -STEM, STEM, 13));
        c
    }

    /// Window inside a fork, `d` outside its edge. `rim` is the width of the outer land.
    fn fork_window(&self, d: f32, arm_half: f32, rim: f32) -> Vec<Vec2> {
        let k = self.k;
        let fork = v2(0.0, self.fork_r);
        let a = (dir(FORK_HALF) * self.face_r - fork).normalize();
        let edge = fork + a.perp() * (arm_half - d);
        let crotch = v2(0.0, edge.y - edge.x * a.y / a.x);
        let r = self.face_r - rim + d;
        let b = edge.dot(a);
        let corner = edge + a * (-b + (b * b + r * r - edge.length_squared()).sqrt());
        let end = corner.x.atan2(corner.y);
        let mut c = vec![(crotch, 0.0065 * k + d), (corner, 0.0075 * k + d)];
        c.extend(arc(r, end, -end, 8).map(|p| (p, 0.0)));
        c.push((v2(-corner.x, corner.y), 0.0075 * k + d));
        fillet(&c, density::SPOKE_FILLET, true)
    }

    fn fork_cell(&self) -> Vec<Vec2> {
        let mut c = vec![v2(0.0, self.fork_r), dir(FORK_HALF) * self.face_r];
        c.extend(arc(self.face_r, FORK_HALF, -FORK_HALF, 23));
        c.push(dir(-FORK_HALF) * self.face_r);
        c
    }

    /// Outline of a cell and the point its rays start from.
    fn cell_outline(&self, hex: bool) -> (Vec<Vec2>, Vec2) {
        if hex { (self.hex_cell(), v2(0.0, 0.178 * self.k)) } else { (self.fork_cell(), v2(0.0, 0.240 * self.k)) }
    }

    /// The first outline of a cell's window and the one that goes through, `d` outside the edge.
    fn windows(&self, hex: bool, d: f32) -> [Vec<Vec2>; 2] {
        let k = self.k;
        if hex { [self.hex_window(d), self.hex_window(d)] } else { [self.fork_window(d, ARM_HALF, 0.0050 * k), self.fork_window(d, ARM_HALF + 0.0013, 0.0225 * k)] }
    }

    /// Ray angles that catch the shape of one cell: every outline point, with straight runs divided.
    fn samples(&self, hex: bool) -> Vec<f32> {
        let k = self.k;
        let centre = self.cell_outline(hex).1;
        let mut angles: Vec<f32> = Vec::new();
        let [first, through] = self.windows(hex, 0.0);
        for (outline, longest) in [(through, density::SPOKE_STEP), (first, 1.0)] {
            let n = outline.len();
            for i in 0..n {
                let (a, b) = (outline[i], outline[(i + 1) % n]);
                // The hub end of a hex window needs enough samples to carry the milled slot.
                let longest = if a.y.max(b.y) < 0.09 * k { longest.min(0.0035) } else { longest };
                let c = (a.distance(b) / longest).ceil().max(1.0) as usize;
                for q in (0..c).map(|j| a.lerp(b, j as f32 / c as f32) - centre) {
                    let q = q.to_angle();
                    if angles.iter().all(|o| (o - q).abs() > 0.008) {
                        angles.push(q);
                    }
                }
            }
        }
        if hex {
            // The nose of the groove reaches past the end of the stem's centre line.
            for a in [0.0011, 0.0022, 0.0033, 0.0046].map(|d| STEM - d * k / self.hub_r) {
                angles.extend([dir(a), dir(-a)].map(|p| (p * self.hub_r - centre).to_angle()));
            }
            // Both ends of a milled slot: full depth is reached 1.4 mm in.
            for (a, r) in [(HUB_SLOT, self.hub_r), (LIP_SLOT, self.face_r)] {
                for p in [dir(a) * r, dir(a - 0.0014 / r) * r].into_iter().flat_map(|p| [p, v2(-p.x, p.y)]) {
                    let q = (p - centre).to_angle();
                    // Replace the nearest sample instead of squeezing in a sliver.
                    let near = (0..angles.len()).min_by(|&i, &j| (angles[i] - q).abs().total_cmp(&(angles[j] - q).abs())).unwrap();
                    if (angles[near] - q).abs() < 0.006 { angles[near] = q } else { angles.push(q) }
                }
            }
        }
        angles
    }

    /// Spoke centre lines, where cells meet: the right-hand stem and arm as (start, direction,
    /// length) in the frame of a hex cell, or only the arm in the frame of a fork cell.
    fn centre_lines(&self, hex: bool) -> Vec<(Vec2, Vec2, f32)> {
        let line = |a: Vec2, b: Vec2| (a, (b - a).normalize(), a.distance(b));
        if hex {
            let fork = dir(STEM) * self.fork_r;
            vec![line(fork, dir(STEM - FORK_HALF) * self.face_r), line(dir(STEM) * self.hub_r, fork)]
        } else {
            vec![line(v2(0.0, self.fork_r), dir(FORK_HALF) * self.face_r)]
        }
    }

    /// Positions of the vertices along the arm and the stem. Both neighbours use the same ones, so
    /// their edges match exactly.
    fn seams(&self) -> [Vec<f32>; 2] {
        let k = self.k;
        let length = |i: usize| self.centre_lines(true)[i].2;
        // The groove ends in a round nose at the hub and fades at the fork: sample both closely.
        let mut stem: Vec<f32> = [0.0, 0.0010, 0.0020, 0.0030, 0.0041, 0.0053, 0.0066, 0.0080, 0.0095, 0.0112, 0.0130, 0.0150, 0.0175, 0.0205, 0.024, 0.029].map(|d| d * k).to_vec();
        stem.extend([-0.010 * k, -0.004 * k, 0.0].map(|d| length(1) + d));
        // Where the arm leaves the flat band at the lip, the face has a slight kink.
        let (o, d, _) = self.centre_lines(true)[0];
        let (b, band) = (o.dot(d), self.face_r - 0.014 * k);
        let kink = -b + (b * b + band * band - o.length_squared()).sqrt();
        let mut out = [vec![0.0, kink, length(0)], stem];
        for hex in [true, false] {
            let (cell, centre) = self.cell_outline(hex);
            for a in self.samples(hex) {
                let p = ray_hit(&cell, centre, Vec2::from_angle(a));
                for (i, (o, d, len)) in self.centre_lines(hex).into_iter().enumerate() {
                    let q = v2(p.x.abs(), p.y) - o;
                    let t = q.dot(d);
                    if q.perp_dot(d).abs() < 2e-5 && t > 0.0 && t < len && out[i].iter().all(|o| (o - t).abs() > 0.0018) {
                        out[i].push(t);
                    }
                }
            }
        }
        out
    }

    fn cell(&self, m: &mut MeshBuffer, s: Surf, hex: bool, turn: f32, seams: &[Vec<f32>; 2]) {
        let k = self.k;
        let (cell, centre) = self.cell_outline(hex);
        let first = |d: f32| self.windows(hex, d)[0].clone();
        let through = |d: f32| self.windows(hex, d)[1].clone();

        let lines = self.centre_lines(hex);
        let mut shared: Vec<f32> = Vec::new();
        for (i, &(o, d, len)) in lines.iter().enumerate() {
            // The fork point ends the stem and starts the arm: count it once.
            for &t in seams[i].iter().filter(|&&t| !(hex && i == 0 && t == 0.0) && (hex || t > 0.0)) {
                let p = o + d * t.min(len);
                shared.extend([p, v2(-p.x, p.y)].map(|p| (p - centre).to_angle()));
            }
        }
        if !hex {
            shared.push((lines[0].0 - centre).to_angle());
        }
        let mut angles = self.samples(hex);
        angles.retain(|&a| {
            let p = ray_hit(&cell, centre, Vec2::from_angle(a));
            let on_line = lines.iter().any(|&(o, d, len)| {
                let q = v2(p.x.abs(), p.y) - o;
                q.perp_dot(d).abs() < 2e-5 && (-1e-5..len + 1e-5).contains(&q.dot(d))
            });
            !on_line && shared.iter().all(|s| (s - a).abs() > 0.004)
        });
        angles.extend(shared);
        angles.sort_by(f32::total_cmp);
        let rays: Vec<Vec2> = angles.iter().map(|&a| Vec2::from_angle(a)).collect();
        let hit = |poly: Vec<Vec2>| -> Vec<Vec2> { rays.iter().map(|&d| ray_hit(&poly, centre, d)).collect() };
        let outer = hit(cell);

        use Row::*;
        let ridge = if hex { RIDGE } else { 0.0018 };
        let rows: Vec<Row> = if hex {
            vec![
                Channel(1.0), Channel(0.80), Channel(0.61), Channel(0.43), Channel(0.26), Channel(0.13), Channel(0.05), Edge(ridge, -0.0001),
                // The step down to the ledge is a slope 1.5 mm wide: steeper, it would be thinner
                // than a pixel from most cameras and break into dashes.
                Edge(0.0054, 0.0), Edge(0.0049, -0.00012), Edge(0.0045, -0.0005), Edge(0.0033, -0.0018), Edge(0.0028, -0.0021),
                Edge(0.0014, -0.0022), Edge(0.0005, -0.0026), Edge(0.0, -0.0036),
                Back(-0.0016, 0.0012), Back(-0.0008, 0.0), BackCentre,
            ]
        } else {
            vec![
                Channel(1.0), Channel(0.60), Channel(0.25), Edge(ridge, 0.0), Edge(0.0007, -0.0004), Edge(0.0, -0.0018),
                Edge(-0.0002, -0.0060), Edge(-0.0005, -0.0068), Through(0.0007, -0.0076), Through(0.0002, -0.0079), Through(0.0, -0.0086),
                Back(-0.0016, 0.0012), Back(-0.0008, 0.0), BackCentre,
            ]
        };

        let ridge_loop = hit(first(ridge));
        // Slots milled into the lands at the lip and round the hub, between the hex windows' corners.
        // Returns the six rows across the land and whether this ray is inside the slot.
        let slot = |i: usize| -> Option<([f32; 6], bool)> {
            if !hex {
                return None;
            }
            let p = outer[i];
            let a = p.x.atan2(p.y).abs();
            if p.length() > self.face_r * 0.985 && a < STEM - FORK_HALF - 1e-3 {
                Some(([0.0136, 0.0124, 0.0107, 0.0090, 0.0078, 0.0075].map(|d| d * k), a < LIP_SLOT - 0.0007 / self.face_r))
            } else if p.length() < self.hub_r * 1.001 {
                // As fractions: the land narrows towards the stems.
                let land = outer[i].distance(ridge_loop[i]);
                Some(([0.70, 0.63, 0.49, 0.35, 0.28, 0.14].map(|f| ridge + land * f), a < HUB_SLOT - 0.0007 / self.hub_r))
            } else {
                None
            }
        };
        // Where each ray enters the groove and where it leaves it again, as fractions of the way
        // from the ridge to the outline. Rows follow both, so the round nose has a clean edge.
        let chord: Vec<Option<(f32, f32)>> = (0..rays.len())
            .map(|i| {
                let (a, b) = (ridge_loop[i], outer[i]);
                if !hex || b.length() > self.hub_r + 0.055 * k || b.y > 0.12 * k {
                    return None;
                }
                let inside = |f: f32| self.groove(a.lerp(b, f)) < 1.0;
                let edge = |mut out: f32, mut within: f32| {
                    for _ in 0..16 {
                        let c = (out + within) * 0.5;
                        if inside(c) { within = c } else { out = c }
                    }
                    within
                };
                let n = 96;
                let at = |j: usize| j as f32 / n as f32;
                let first = (0..=n).find(|&j| inside(at(j)))?;
                let last = (0..=n).rev().find(|&j| inside(at(j)))?;
                Some((if first == 0 { 0.0 } else { edge(at(first - 1), at(first)) }, if last == n { 1.0 } else { edge(at(last + 1), at(last)) }))
            })
            .collect();
        let mut pts: Vec<Vec<Vec3>> = Vec::new();
        for (j, row) in rows.iter().enumerate() {
            let line: Vec<Vec2> = match *row {
                Edge(d, _) => hit(first(d)),
                Through(d, _) | Back(d, _) => hit(through(d)),
                _ => outer.clone(),
            };
            pts.push(
                (0..rays.len())
                    .map(|i| {
                        let q = line[i];
                        match *row {
                            Channel(f) => {
                                let mut p = ridge_loop[i].lerp(outer[i], f);
                                let r = outer[i].length();
                                let mut h = if r < self.hub_r * 1.001 { 0.0 } else { -self.channel(outer[i]) * (1.0 - (1.0 - f) * (1.0 - f)) };
                                if let Some((enter, leave)) = chord[i] {
                                    // Beside a land the outermost row lies on the edge itself.
                                    let land = (enter * ridge_loop[i].distance(outer[i]) / 0.002).min(1.0);
                                    let f = match j {
                                        0 => 1.0,
                                        _ if leave < 1.0 => (6 - j) as f32 / 5.0,
                                        6 => f * (1.0 - land),
                                        _ => f,
                                    };
                                    p = if j == 0 { outer[i] } else { ridge_loop[i].lerp(outer[i], enter + (leave - enter) * f) };
                                    let nose = -self.channel(p) * (1.0 - self.groove(p).powi(2)).max(0.0);
                                    h = nose + (h - nose) * ((r - self.hub_r - 0.030 * k) / (0.025 * k)).clamp(0.0, 1.0);
                                } else if let (Some((d, milled)), 1..=6) = (slot(i), j) {
                                    p = outer[i].lerp(ridge_loop[i], 1.0);
                                    let out = (outer[i] - p).normalize();
                                    p += out * (d[j - 1] - ridge);
                                    h = if milled && (2..=4).contains(&j) { -0.0022 } else { 0.0 };
                                }
                                p.extend(self.face(p.length()) + h)
                            }
                            Edge(_, h) | Through(_, h) => q.extend(self.face(q.length()) + h),
                            Back(_, up) => q.extend(self.back(q.length()) + up),
                            BackCentre => q.extend(self.back(q.length())),
                        }
                    })
                    .collect(),
            );
        }
        let rot = Vec2::from_angle(-turn);
        let count = rays.len();
        let mut depth = vec![0.0; count];
        let mut last = pts[0].clone();
        let first_index = m.indices.len();
        grid(m, s, count, rows.len(), true, |i, j| {
            let p = pts[j][i % count];
            if i < count {
                depth[i] += p.distance(last[i]);
                last[i] = p;
            }
            let q = rot.rotate(p.truncate());
            // The channel rows come first. Everything below the ridge looks into the open.
            let deepest = self.channel(outer[i % count]);
            let hollow = if matches!(rows[j], Channel(_)) && deepest > 1e-4 && (chord[i % count].is_some() || slot(i % count).is_none()) {
                let low = ((self.face(p.truncate().length()) - p.z) / deepest).clamp(0.0, 1.0);
                // The steep sides see most of the other side, the bottom looks out.
                deepest / (CHANNEL * k) * (low * 6.0).min(1.0) * (0.35 + 0.65 * (1.0 - low).sqrt())
            } else {
                0.0
            };
            (q.extend(p.z), v2(HOLLOW_UV + hollow.min(1.0), depth[i % count]))
        });
        shorter_diagonals(m, first_index);
    }
}

/// The complete rim in the wheel frame.
pub fn build(m: &mut MeshBuffer, spec: &Spec, part: PartId) {
    let rim = Rim::new(spec);
    let bronze = Surf::new(M::WheelBronzeSatin, part);
    let dark = bronze.with(M::WheelBarrelDark);
    let first = m.vertices.len();
    let seams = rim.seams();
    for i in 0..7 {
        let a = i as f32 * TAU / 7.0;
        rim.cell(m, bronze, false, a, &seams);
        rim.cell(m, bronze, true, a + STEM, &seams);
    }
    weld_normals(m, first, 34.0);

    let (rb, rf, zl, w) = (spec.rim_r, spec.flange_r(), spec.lip_z(), spec.rim_half);
    let o = Mat4::IDENTITY;
    // Lip bead: hides the outer edge of the face cells.
    let lip = [
        (v2(rf - 0.0035, w - 0.001), 0.0), (v2(rf, w + 0.002), 0.002), (v2(rf, zl), 0.0011), (v2(rf - 0.0032, zl), 0.0005),
        (v2(rf - 0.0052, zl - 0.0018), 0.0), (v2(rf - 0.0054, zl - 0.004), 0.0),
    ];
    lathe(m, bronze, o, &fillet(&lip, 3, false), density::RIM_LIP);
    // Barrel, inner side, from behind the face to the inner flange, then back along the tyre side.
    let well = spec.well;
    let front = rim.face(rf) - 0.016;
    let zb = w - 0.050;
    lathe(m, bronze, o, &fillet(&[(v2(rb + 0.006, front), 0.0), (v2(rb - 0.0055, front), 0.0015), (v2(rb - 0.0065, zb + 0.014), 0.006), (v2(rb - well, zb), 0.006), (v2(rb - well, zb - 0.004), 0.0)], 3, false), density::RIM_BARREL);
    let inner = [
        (v2(rb - well, zb - 0.004), 0.0), (v2(rb - well, zb - 0.034), 0.010), (v2(rb - 0.0085, zb - 0.062), 0.012), (v2(rb - 0.0070, -w + 0.004), 0.004),
        (v2(rb + 0.004, -w - 0.006), 0.004), (v2(rf, -w - 0.010), 0.002), (v2(rf, -w - 0.0005), 0.001), (v2(rb, -w), 0.003), (v2(rb, w), 0.0),
    ];
    lathe(m, dark, o, &fillet(&inner, 3, false), density::RIM_BARREL);

    valve(m, dark, rb, zb, STEM * 7.0);
    // Adhesive balance weights on the flat of the barrel.
    let steel = dark.with(M::HardwareZinc);
    for i in 0..6 {
        let a = 0.55 + i as f32 * 0.056;
        let d = dir(a);
        let r = rb - 0.0100;
        let at = frame((d * r).extend(zb - 0.080), -d.extend(0.0), Vec3::Z);
        bevel_box(m, steel, at, Vec3::new(0.0125, 0.018, 0.0045), 0.0008);
    }
    hub(m, bronze, &rim);
}

/// Metal valve stem standing out of the barrel inside a hex window, `a` from the top.
fn valve(m: &mut MeshBuffer, s: Surf, rb: f32, zb: f32, a: f32) {
    let d = dir(a);
    let steel = s.with(M::HardwareZinc);
    let axis_dir = (Vec3::Z * 0.93 - d.extend(0.0) * 0.36).normalize();
    let at = axis((d * (rb - 0.0095)).extend(zb + 0.022), axis_dir);
    ring(m, s.with(M::RubberSeal), at, 0.002, 0.0062, 0.003, 0.0006, 20);
    hex_bolt(m, steel, shift(at, 0.0, 0.0, 0.003), 0.0100, false);
    let p = [
        (v2(0.0030, 0.006), 0.0), (v2(0.0030, 0.016), 0.0004), (v2(0.0042, 0.0162), 0.0004), (v2(0.0042, 0.0255), 0.0010), (v2(0.0026, 0.0270), 0.0006),
        (v2(0.0, 0.0270), 0.0),
    ];
    lathe(m, steel, at, &fillet(&p, 2, false), 18);
    for i in 0..3 {
        ring(m, steel, shift(at, 0.0, 0.0, 0.0174 + i as f32 * 0.0025), 0.003, 0.0046, 0.0014, 0.0004, 18);
    }
}

/// Bronze bead round the bore and the seat of the centre lock.
fn hub(m: &mut MeshBuffer, s: Surf, rim: &Rim) {
    let (r, z, k) = (rim.hub_r, rim.face(rim.hub_r), rim.k);
    let p = [
        (v2(r + 0.0012, z - 0.004), 0.0), (v2(r + 0.0012, z + 0.0012), 0.0008), (v2(r - 0.0020 * k, z + 0.0012), 0.0008), (v2(r - 0.0032 * k, z - 0.0090), 0.001),
        (v2(0.030, z - 0.0090), 0.0),
    ];
    lathe(m, s, Mat4::IDENTITY, &fillet(&p, 3, false), 96);
    // Back pad that bolts up to the disc hat, with the drive pin bores suggested.
    let b = rim.back(rim.hub_r);
    let pad = [(v2(0.0, b - 0.004), 0.0), (v2(r + 0.020, b - 0.004), 0.002), (v2(r + 0.024, b + 0.006), 0.0)];
    lathe(m, s, Mat4::IDENTITY, &fillet(&pad, 2, false), 72);
}
