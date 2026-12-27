//! Turns packed groups into solids: pieces of surface that hang together by shared edges.
//! The generators build everything as a union of overlapping solids, so the solid, not the part,
//! is the unit that can be closed, turned inside out, sunk into a neighbour or left floating.
use glam::{Vec2, Vec3};
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use svj_core::{MaterialId, PartId, SurfaceVertex};
use svj_geom::pack::build_bvh;
use svj_geom::{BuildGroup, BvhNode, PackedGroup};

/// Points closer than this are one point. Generators close their seams to about a micron.
pub const WELD: f32 = 3e-6;

pub struct Model {
    pub solids: Vec<Solid>,
}

/// Directed edges of the welded surface that are not matched the way a closed surface needs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EdgeFault {
    /// No triangle on the other side.
    Open,
    /// Two triangles run along it the same way: one of them is turned over.
    Turned,
    /// More than two triangles meet.
    Crowded,
}

pub struct Solid {
    pub group: BuildGroup,
    pub part: u16,
    /// Position in generation order within its part.
    pub nth: u32,
    pub vertices: Vec<SurfaceVertex>,
    /// Same length as `vertices`: index of the point they are welded to.
    pub weld: Vec<u32>,
    pub tris: Vec<[u32; 3]>,
    pub nodes: Vec<BvhNode>,
    pub lo: Vec3,
    pub hi: Vec3,
    pub area: f32,
    /// Signed; meaningful when `closed`.
    pub volume: f32,
    pub centroid: Vec3,
    /// (fault, a, b, triangle), `a` and `b` index `vertices`.
    pub faults: Vec<(EdgeFault, u32, u32, u32)>,
    pub closed: bool,
    /// Per triangle: bit k when edge k → k+1 is open, bit 3 + k when corner k lies on an open edge.
    rims: Vec<u8>,
    pub material: u32,
    /// Equal for copies of one shape, moved, turned or mirrored.
    pub shape: u64,
}

impl Solid {
    pub fn p(&self, i: u32) -> Vec3 {
        self.vertices[i as usize].pos()
    }
    pub fn tri(&self, t: u32) -> [Vec3; 3] {
        self.tris[t as usize].map(|i| self.p(i))
    }
    pub fn rim(&self, t: u32) -> u8 {
        self.rims.get(t as usize).copied().unwrap_or(0)
    }
    pub fn diagonal(&self) -> f32 {
        self.lo.distance(self.hi)
    }
    pub fn centre(&self) -> Vec3 {
        (self.lo + self.hi) * 0.5
    }
    pub fn material_name(&self) -> &'static str {
        MaterialId::ALL[self.material as usize].1
    }
    pub fn label(&self) -> String {
        format!("{} {}", part_name(self.part), self.material_name())
    }
}

pub fn part_name(part: u16) -> String {
    let (name, i, _) = PartId(part).info();
    let many = PartId::TABLE.iter().any(|t| t.2 == name && t.1 > 1);
    if many { format!("{name}[{i}]") } else { name.into() }
}

/// The name without its index or side: `WheelSpin[2]` and `WheelSpin[0]` are one family.
pub fn family(part: u16) -> &'static str {
    let (name, _, _) = PartId(part).info();
    let sided = |n: &str| PartId::TABLE.iter().any(|t| t.2 == n);
    match name.strip_suffix('R') {
        Some(stem) if sided(&format!("{stem}L")) => PartId::TABLE.iter().find(|t| t.2 == format!("{stem}L")).unwrap().2,
        _ => name,
    }
}

impl Model {
    pub fn new(groups: &[(BuildGroup, PackedGroup)]) -> Self {
        let jobs: Vec<_> = groups.iter().flat_map(|(g, p)| p.ranges.iter().map(move |r| (*g, p, r))).collect();
        let mut solids: Vec<Solid> = jobs
            .par_iter()
            .flat_map(|(g, p, r)| {
                let tris: Vec<[u32; 3]> =
                    p.indices[r.first_index as usize..][..r.index_count as usize].chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
                solids_of(*g, r.part as u16, &p.vertices, tris)
            })
            .collect();
        solids.sort_by_key(|s| (s.part, s.group as u32, s.nth));
        Self { solids }
    }
}

pub struct Sets(Vec<u32>);
impl Sets {
    pub fn new(n: usize) -> Self {
        Self((0..n as u32).collect())
    }
    pub fn find(&mut self, mut i: u32) -> u32 {
        while self.0[i as usize] != i {
            self.0[i as usize] = self.0[self.0[i as usize] as usize];
            i = self.0[i as usize];
        }
        i
    }
    pub fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a.max(b) as usize] = a.min(b);
    }
}

/// For every point, the first earlier point within `WELD` of it.
pub fn weld(points: &[Vec3]) -> Vec<u32> {
    let cell = WELD * 4.0;
    let mut grid: FxHashMap<[i32; 3], Vec<u32>> = FxHashMap::with_capacity_and_hasher(points.len(), Default::default());
    let mut out = Vec::with_capacity(points.len());
    for (i, &p) in points.iter().enumerate() {
        let (lo, hi) = (((p - WELD) / cell).floor().as_ivec3(), ((p + WELD) / cell).floor().as_ivec3());
        let mut found = None;
        'search: for x in lo.x..=hi.x {
            for y in lo.y..=hi.y {
                for z in lo.z..=hi.z {
                    for &j in grid.get(&[x, y, z]).into_iter().flatten() {
                        if points[j as usize].distance_squared(p) < WELD * WELD {
                            found = Some(j);
                            break 'search;
                        }
                    }
                }
            }
        }
        out.push(found.unwrap_or(i as u32));
        if found.is_none() {
            grid.entry((p / cell).floor().as_ivec3().to_array()).or_default().push(i as u32);
        }
    }
    out
}

fn solids_of(group: BuildGroup, part: u16, all: &[SurfaceVertex], mut tris: Vec<[u32; 3]>) -> Vec<Solid> {
    // Generation order: the packer shuffled it.
    tris.sort_unstable_by_key(|t| *t.iter().min().unwrap());
    let mut used: Vec<u32> = tris.iter().flatten().copied().collect();
    used.sort_unstable();
    used.dedup();
    let local = |g: u32| used.binary_search(&g).unwrap() as u32;
    let tris: Vec<[u32; 3]> = tris.iter().map(|t| t.map(local)).collect();
    let vertices: Vec<SurfaceVertex> = used.iter().map(|&i| all[i as usize]).collect();
    let points: Vec<Vec3> = vertices.iter().map(|v| v.pos()).collect();
    let welded = weld(&points);

    let mut sets = Sets::new(vertices.len());
    for t in &tris {
        sets.join(t[0], t[1]);
        sets.join(t[0], t[2]);
    }
    // Patches meet along edges that are open in the index buffer but matched in space. Solids that
    // are already closed therefore never fuse with a neighbour they happen to touch.
    let mut edges: Vec<(u32, u32, u32)> = tris.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).map(|(a, b)| (a.min(b), a.max(b), a)).collect();
    edges.sort_unstable();
    let mut rims: Vec<(u32, u32, u32)> = Vec::new();
    for same in edges.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1)) {
        if same.len() == 1 {
            let (a, b) = (welded[same[0].0 as usize], welded[same[0].1 as usize]);
            if a != b {
                rims.push((a.min(b), a.max(b), same[0].0));
            }
        }
    }
    rims.sort_unstable();
    for same in rims.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1)) {
        for other in &same[1..] {
            sets.join(same[0].2, other.2);
        }
    }

    let mut groups: FxHashMap<u32, Vec<[u32; 3]>> = FxHashMap::default();
    let mut order = Vec::new();
    for t in &tris {
        let root = sets.find(t[0]);
        groups.entry(root).or_insert_with(|| {
            order.push(root);
            Vec::new()
        });
        groups.get_mut(&root).unwrap().push(*t);
    }
    order
        .par_iter()
        .enumerate()
        .map(|(nth, root)| Solid::new(group, part, nth as u32, &vertices, &welded, &groups[root]))
        .collect()
}

impl Solid {
    fn new(group: BuildGroup, part: u16, nth: u32, all: &[SurfaceVertex], welded: &[u32], tris: &[[u32; 3]]) -> Self {
        let mut used: Vec<u32> = tris.iter().flatten().copied().collect();
        used.sort_unstable();
        used.dedup();
        let local = |g: u32| used.binary_search(&g).unwrap() as u32;
        let vertices: Vec<SurfaceVertex> = used.iter().map(|&i| all[i as usize]).collect();
        // The point a vertex is welded to may belong to another solid, so name it by its first user here.
        let mut first: FxHashMap<u32, u32> = FxHashMap::default();
        let weld: Vec<u32> = used.iter().enumerate().map(|(i, &g)| *first.entry(welded[g as usize]).or_insert(i as u32)).collect();
        let tris: Vec<[u32; 3]> = tris.iter().map(|t| t.map(local)).collect();
        let (nodes, order) = build_bvh(&vertices, &tris);
        let tris: Vec<[u32; 3]> = order.iter().map(|&i| tris[i as usize]).collect();

        let faults = edge_faults(&tris, &weld);
        let open = faults.iter().any(|f| f.0 == EdgeFault::Open);
        let (mut area, mut volume, mut centroid, mut lengths) = (0.0f64, 0.0f64, glam::DVec3::ZERO, 0.0f64);
        let origin = vertices[0].pos().as_dvec3();
        let mut by_material: FxHashMap<u32, f64> = FxHashMap::default();
        for t in &tris {
            let [a, b, c] = t.map(|i| vertices[i as usize].pos().as_dvec3() - origin);
            let n = (b - a).cross(c - a);
            let s = n.length() * 0.5;
            area += s;
            volume += a.dot(b.cross(c)) / 6.0;
            centroid += (a + b + c) / 3.0 * s;
            lengths += a.distance(b) + b.distance(c) + c.distance(a);
            *by_material.entry(vertices[t[0] as usize].material()).or_default() += s;
        }
        let mut materials: Vec<_> = by_material.into_iter().collect();
        materials.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let step = |x: f64| (x.abs().max(1e-15).ln() * 400.0).round() as i64 as u64;
        let mut shape = tris.len() as u64;
        for word in [step(area), step(lengths), if open { 0 } else { step(volume) }, materials[0].0 as u64] {
            shape = (shape.rotate_left(17) ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        }
        let (lo, hi) = (Vec3::from(nodes[0].min), Vec3::from(nodes[0].max));
        let rims = if open { rims(&tris, &weld, &faults) } else { Vec::new() };
        Self {
            group,
            part,
            nth,
            rims,
            lo,
            hi,
            area: area as f32,
            volume: volume as f32,
            centroid: (origin + if area > 0.0 { centroid / area } else { centroid }).as_vec3(),
            closed: !open,
            material: materials[0].0,
            shape,
            faults,
            vertices,
            weld,
            tris,
            nodes,
        }
    }
}

fn rims(tris: &[[u32; 3]], weld: &[u32], faults: &[(EdgeFault, u32, u32, u32)]) -> Vec<u8> {
    let mut open: rustc_hash::FxHashSet<(u32, u32)> = Default::default();
    let mut corner = vec![false; weld.len()];
    for &(_, a, b, _) in faults.iter().filter(|f| f.0 == EdgeFault::Open) {
        let (a, b) = (weld[a as usize], weld[b as usize]);
        open.insert((a.min(b), a.max(b)));
        (corner[a as usize], corner[b as usize]) = (true, true);
    }
    tris.iter()
        .map(|t| {
            let w = t.map(|v| weld[v as usize]);
            (0..3).fold(0, |bits, k| {
                let (a, b) = (w[k], w[(k + 1) % 3]);
                bits | (open.contains(&(a.min(b), a.max(b))) as u8) << k | (corner[a as usize] as u8) << (3 + k)
            })
        })
        .collect()
}

fn edge_faults(tris: &[[u32; 3]], weld: &[u32]) -> Vec<(EdgeFault, u32, u32, u32)> {
    let mut edges: Vec<(u32, u32, bool, u32, u32, u32)> = Vec::with_capacity(tris.len() * 3);
    for (i, t) in tris.iter().enumerate() {
        let w = t.map(|v| weld[v as usize]);
        // Collapsed triangles at poles have no width and connect nothing.
        if w[0] == w[1] || w[1] == w[2] || w[2] == w[0] {
            continue;
        }
        for k in 0..3 {
            let (a, b) = (w[k], w[(k + 1) % 3]);
            edges.push((a.min(b), a.max(b), a < b, t[k], t[(k + 1) % 3], i as u32));
        }
    }
    edges.sort_unstable();
    let mut out = Vec::new();
    for same in edges.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1)) {
        let forward = same.iter().filter(|e| e.2).count();
        let fault = match (same.len(), forward) {
            (2, 1) => continue,
            (1, _) => EdgeFault::Open,
            (2, _) => EdgeFault::Turned,
            _ => EdgeFault::Crowded,
        };
        let e = same[0];
        out.push((fault, e.3, e.4, e.5));
    }
    out
}

pub fn uv(v: &SurfaceVertex) -> Vec2 {
    Vec2::from(v.uv)
}
