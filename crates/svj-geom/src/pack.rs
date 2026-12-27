//! Reorders a mesh into per-part index ranges with one BLAS each, ready for GPU upload.
//! All node and triangle references are relative to their part range, so groups concatenate
//! by adding `first_index` / `first_node` offsets only (index VALUES need the vertex base added).
use crate::MeshBuffer;
use bytemuck::{Pod, Zeroable};
use glam::Vec3A;
use std::ops::Range;
use svj_core::{SurfaceVertex, PART_COUNT};

/// 32 bytes. `count == 0`: interior, children at `left_first` and `left_first + 1`.
/// `count > 0`: leaf over triangles `left_first .. left_first + count` of the part range.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct BvhNode {
    pub min: [f32; 3],
    pub left_first: u32,
    pub max: [f32; 3],
    pub count: u32,
}

/// 48 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct PartRange {
    pub aabb_min: [f32; 3],
    pub part: u32,
    pub aabb_max: [f32; 3],
    pub first_index: u32,
    pub index_count: u32,
    pub first_node: u32,
    pub node_count: u32,
    pub _pad: u32,
}

#[derive(Default)]
pub struct PackedGroup {
    pub vertices: Vec<SurfaceVertex>,
    pub indices: Vec<u32>,
    pub nodes: Vec<BvhNode>,
    pub ranges: Vec<PartRange>,
}

pub const MAX_LEAF: usize = 4;
/// Traversal stacks can rely on this bound.
pub const MAX_DEPTH: usize = 48;
const BINS: usize = 16;

pub fn pack(mesh: MeshBuffer) -> PackedGroup {
    pack_parts(mesh, 0..PART_COUNT)
}

/// Only these parts, with all vertices. Two such halves, one after the other, are the whole.
pub fn pack_parts(mesh: MeshBuffer, parts: Range<usize>) -> PackedGroup {
    let mut by_part: Vec<Vec<[u32; 3]>> = vec![Vec::new(); PART_COUNT];
    for t in mesh.indices.chunks_exact(3) {
        let part = mesh.vertices[t[0] as usize].part().0 as usize;
        if parts.contains(&part) {
            by_part[part].push([t[0], t[1], t[2]]);
        }
    }
    let mut out = PackedGroup::default();
    for (part, tris) in by_part.iter().enumerate().filter(|(_, t)| !t.is_empty()) {
        let (nodes, order) = build_bvh(&mesh.vertices, tris);
        out.ranges.push(PartRange {
            aabb_min: nodes[0].min,
            aabb_max: nodes[0].max,
            part: part as u32,
            first_index: out.indices.len() as u32,
            index_count: tris.len() as u32 * 3,
            first_node: out.nodes.len() as u32,
            node_count: nodes.len() as u32,
            _pad: 0,
        });
        out.indices.extend(order.iter().flat_map(|&i| tris[i as usize]));
        out.nodes.extend(nodes);
    }
    out.vertices = mesh.vertices;
    out
}

/// The part with which share `k` of `of` begins, all with as equal numbers of triangles as possible. Not for the first share.
pub fn share(mesh: &MeshBuffer, k: usize, of: usize) -> usize {
    let mut count = [0i64; PART_COUNT];
    mesh.indices.chunks_exact(3).for_each(|t| count[mesh.vertices[t[0] as usize].part().0 as usize] += 1);
    let before = count.iter().sum::<i64>() * k as i64;
    (1..PART_COUNT).min_by_key(|&p| (count[..p].iter().sum::<i64>() * of as i64 - before).abs()).unwrap()
}

#[derive(Clone, Copy)]
struct Bounds(Vec3A, Vec3A);
impl Bounds {
    const EMPTY: Self = Self(Vec3A::MAX, Vec3A::MIN);
    fn join(self, o: Self) -> Self {
        Self(self.0.min(o.0), self.1.max(o.1))
    }
    fn over(boxes: &[Self]) -> Self {
        boxes.iter().fold(Self::EMPTY, |b, &x| b.join(x))
    }
    fn half_area(self) -> f32 {
        let d = (self.1 - self.0).max(Vec3A::ZERO);
        d.x * d.y + d.y * d.z + d.z * d.x
    }
    fn centroid(self) -> Vec3A {
        (self.0 + self.1) * 0.5
    }
    fn of_centroids(boxes: &[Self]) -> Self {
        boxes.iter().map(|x| x.centroid()).fold(Self::EMPTY, |b, c| b.join(Self(c, c)))
    }
}

/// Box around triangles, and the one around their centres.
type Half = (Bounds, Bounds);
/// A node cut in two: triangles in the left half, then each half.
type Split = (usize, Half, Half);

/// Also used by `svj-lint`, which builds trees over other pieces than parts.
pub fn build_bvh(verts: &[SurfaceVertex], tris: &[[u32; 3]]) -> (Vec<BvhNode>, Vec<u32>) {
    // Moved together with `order`, so a node reads its boxes from one run of memory.
    let mut boxes: Vec<Bounds> = tris
        .iter()
        .map(|t| {
            let p = t.map(|i| Vec3A::from(verts[i as usize].pos()));
            Bounds(p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]))
        })
        .collect();
    let mut order: Vec<u32> = (0..tris.len() as u32).collect();
    let mut nodes = vec![BvhNode::default()];
    let mut bins = Bins::new();
    let mut stack = vec![(0usize, 0usize, tris.len(), 0usize, (Bounds::over(&boxes), Bounds::of_centroids(&boxes)))];
    while let Some((node, first, count, depth, (bounds, centres))) = stack.pop() {
        nodes[node].min = bounds.0.to_array();
        nodes[node].max = bounds.1.to_array();
        if count <= MAX_LEAF {
            nodes[node].left_first = first as u32;
            nodes[node].count = count as u32;
            continue;
        }
        let (ids, own) = (&mut order[first..first + count], &mut boxes[first..first + count]);
        // SAH while the depth budget allows; median splits below guarantee MAX_DEPTH.
        let median_levels = (count as f32 / MAX_LEAF as f32).log2().ceil() as usize + 1;
        let split = if depth + median_levels + 1 < MAX_DEPTH { bins.split(ids, own, centres) } else { None };
        let (mid, a, b) = split.unwrap_or_else(|| median_split(ids, own));
        let left = nodes.len();
        nodes.extend([BvhNode::default(); 2]);
        nodes[node].left_first = left as u32;
        nodes[node].count = 0;
        stack.push((left + 1, first + mid, count - mid, depth + 1, b));
        stack.push((left, first, mid, depth + 1, a));
    }
    (nodes, order)
}

/// Halves the triangles along the widest axis of their centres.
fn median_split(ids: &mut [u32], boxes: &mut [Bounds]) -> Split {
    let c = Bounds::of_centroids(boxes);
    let e = c.1 - c.0;
    let axis = if e.x >= e.y && e.x >= e.z { 0 } else if e.y >= e.z { 1 } else { 2 };
    let mid = ids.len() / 2;
    let key = |i: u32| boxes[i as usize].centroid()[axis];
    let mut by: Vec<u32> = (0..ids.len() as u32).collect();
    by.select_nth_unstable_by(mid, |&a, &b| key(a).total_cmp(&key(b)));
    let sorted: Vec<_> = by.iter().map(|&i| (ids[i as usize], boxes[i as usize])).collect();
    for (k, (id, x)) in sorted.into_iter().enumerate() {
        ids[k] = id;
        boxes[k] = x;
    }
    let half = |boxes: &[Bounds]| (Bounds::over(boxes), Bounds::of_centroids(boxes));
    (mid, half(&boxes[..mid]), half(&boxes[mid..]))
}

/// Work space of the surface area heuristic: triangles sorted into `BINS` slices along each axis.
struct Bins {
    bounds: [[Bounds; BINS]; 3],
    count: [[u32; BINS]; 3],
}

impl Bins {
    fn new() -> Self {
        Self { bounds: [[Bounds::EMPTY; BINS]; 3], count: [[0; BINS]; 3] }
    }

    /// Parts the triangles at the cheapest slice border. `cb`: the box around their centres.
    fn split(&mut self, ids: &mut [u32], boxes: &mut [Bounds], cb: Bounds) -> Option<Split> {
        let extent = cb.1 - cb.0;
        let bin_of = |x: &Bounds| {
            let at = (x.centroid() - cb.0) / extent * BINS as f32;
            at.to_array().map(|v| (v as u32).min(BINS as u32 - 1) as usize)
        };
        // One bit per bin that holds triangles; the others keep what an earlier node left there.
        // Most nodes are small and fill few bins.
        let mut used = [0u32; 3];
        for x in boxes.iter() {
            for (axis, k) in bin_of(x).into_iter().enumerate() {
                let (bounds, count) = (&mut self.bounds[axis][k], &mut self.count[axis][k]);
                if used[axis] & (1 << k) == 0 {
                    used[axis] |= 1 << k;
                    (*bounds, *count) = (*x, 1);
                } else {
                    (*bounds, *count) = (bounds.join(*x), *count + 1);
                }
            }
        }
        let mut best_cost = f32::MAX;
        let mut best = None;
        for axis in (0..3).filter(|&a| extent[a] >= 1e-7) {
            // Only bins with triangles matter: a border after an empty bin parts them like the one before it.
            let mut filled = [0; BINS];
            let (mut n, mut left_over) = (0, used[axis]);
            while left_over != 0 {
                filled[n] = left_over.trailing_zeros() as usize;
                left_over &= left_over - 1;
                n += 1;
            }
            // `right[i]`: everything from the `i`th of them up.
            let mut right = [Bounds::EMPTY; BINS + 1];
            for i in (1..n).rev() {
                right[i] = right[i + 1].join(self.bounds[axis][filled[i]]);
            }
            let (mut left, mut count) = (Bounds::EMPTY, 0);
            for i in 1..n {
                let k = filled[i - 1];
                left = left.join(self.bounds[axis][k]);
                count += self.count[axis][k] as usize;
                let cost = left.half_area() * count as f32 + right[i].half_area() * (ids.len() - count) as f32;
                if cost < best_cost {
                    best_cost = cost;
                    best = Some((axis, k + 1, (count, left, right[i])));
                }
            }
        }
        let (axis, k, (count, left, right)) = best?;
        let mut mid = 0;
        let mut centres = [Bounds::EMPTY; 2];
        for i in 0..ids.len() {
            let c = boxes[i].centroid();
            let bin = ((c[axis] - cb.0[axis]) / extent[axis] * BINS as f32) as u32;
            let on_right = bin.min(BINS as u32 - 1) as usize >= k;
            let side = &mut centres[on_right as usize];
            *side = side.join(Bounds(c, c));
            if !on_right {
                ids.swap(i, mid);
                boxes.swap(i, mid);
                mid += 1;
            }
        }
        debug_assert_eq!(mid, count);
        Some((mid, (left, centres[0]), (right, centres[1])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec2, Vec3};
    use svj_core::{MaterialId, PartId};

    #[test]
    fn bvh_covers_every_triangle_once_and_bounds_it() {
        let mut m = MeshBuffer::default();
        for (k, part) in [PartId::ShellStatic, PartId::DoorL].into_iter().enumerate() {
            m.surface(60, 40, MaterialId::TestWhite, part, |u, v| {
                let p = Vec3::new(u * 2.0, (u * 9.0).sin() * 0.2 + k as f32, v);
                (p, Vec2::new(u, v))
            });
        }
        // Coincident triangles must not break the splitter.
        for _ in 0..100 {
            m.tri(0, 1, 62);
        }
        let g = pack(m);
        assert_eq!(g.ranges.len(), 2);
        for r in &g.ranges {
            let nodes = &g.nodes[r.first_node as usize..(r.first_node + r.node_count) as usize];
            let mut seen = vec![0; r.index_count as usize / 3];
            let mut stack = vec![(0u32, 1usize)];
            while let Some((n, depth)) = stack.pop() {
                assert!(depth <= MAX_DEPTH);
                let node = nodes[n as usize];
                if node.count == 0 {
                    stack.extend([(node.left_first, depth + 1), (node.left_first + 1, depth + 1)]);
                    continue;
                }
                assert!(node.count as usize <= MAX_LEAF);
                for t in node.left_first..node.left_first + node.count {
                    seen[t as usize] += 1;
                    for k in 0..3 {
                        let p = g.vertices[g.indices[(r.first_index + t * 3 + k) as usize] as usize].position;
                        assert!((0..3).all(|a| p[a] >= node.min[a] && p[a] <= node.max[a]));
                    }
                }
            }
            assert!(seen.iter().all(|&s| s == 1));
        }
    }
}
