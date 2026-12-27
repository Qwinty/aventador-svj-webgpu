//! Ray trees in which a long triangle may sit in two boxes (split trees, Stich et al. 2009), in the page's format of
//! eight children per node (web/src/gpu/wide.ts, after Ylitie, Karras and Laine 2017). Rays visit fewer boxes than in
//! the trees of `svj_geom::pack`, but building takes longer: the page does it after the first picture.
mod wide;
use glam::{Vec4, Vec4Swizzles};

pub use wide::NODE_WORDS;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Triangle {
    pub corners: [[f32; 3]; 3],
    /// Not zero: must not be split. Panes: a shadow ray that finds one twice is dimmed twice.
    pub whole: u32,
}
impl Triangle {
    fn corners(&self) -> [Vec4; 3] {
        self.corners.map(|[x, y, z]| Vec4::new(x, y, z, 0.0))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct How {
    /// Slices along each axis in which cuts through space are tried, at most 32.
    pub slices: usize,
    /// They are tried where the best two halves overlap by more than this share of the whole tree's surface...
    pub overlap: f32,
    /// ...and hold at least this many triangles.
    pub least: usize,
}

#[derive(Default)]
pub struct Tree {
    /// `NODE_WORDS` each, the root first. Word 4, the first inner child, and word 5, the first triangle, count from the
    /// start of this tree.
    pub nodes: Vec<u32>,
    /// The triangles in the order of the leaves; split ones come up more than once.
    pub order: Vec<u32>,
    /// Nodes on the longest way down.
    pub levels: usize,
}

impl How {
    /// 12 s of one thread for the car's 5.8 million triangles. Finer slices and more splits save another tenth of a
    /// millisecond per frame for half as much again.
    pub const PAGE: Self = Self { slices: 8, overlap: 1e-4, least: 4 };
}

/// `w` holds anything: nobody reads it.
#[derive(Clone, Copy)]
pub(crate) struct Bounds {
    pub lo: Vec4,
    pub hi: Vec4,
}
impl Bounds {
    pub const EMPTY: Self = Self { lo: Vec4::MAX, hi: Vec4::MIN };
    pub fn join(self, o: Self) -> Self {
        Self { lo: self.lo.min(o.lo), hi: self.hi.max(o.hi) }
    }
    fn meet(self, o: Self) -> Self {
        Self { lo: self.lo.max(o.lo), hi: self.hi.min(o.hi) }
    }
    fn grow(&mut self, p: Vec4) {
        self.lo = self.lo.min(p);
        self.hi = self.hi.max(p);
    }
    fn is_empty(self) -> bool {
        self.lo.cmpgt(self.hi).bitmask() & 7 != 0
    }
    /// Half of its surface.
    pub fn area(self) -> f32 {
        let d = (self.hi - self.lo).max(Vec4::ZERO);
        let e = d * d.yzxw();
        e.x + e.y + e.z
    }
}

/// A triangle, or the part of it in this box. Its number sits in the unused `w`, so that this stays 32 bytes.
#[derive(Clone, Copy)]
struct Piece {
    lo: Vec4,
    hi: Vec4,
}
impl Piece {
    fn new(b: Bounds, id: u32, whole: bool) -> Self {
        Self { lo: b.lo.with_w(f32::from_bits(id)), hi: b.hi.with_w(if whole { 1.0 } else { 0.0 }) }
    }
    fn with(self, b: Bounds) -> Self {
        Self { lo: b.lo.with_w(self.lo.w), hi: b.hi.with_w(self.hi.w) }
    }
    fn bounds(self) -> Bounds {
        Bounds { lo: self.lo, hi: self.hi }
    }
    fn id(self) -> u32 {
        self.lo.w.to_bits()
    }
    fn whole(self) -> bool {
        self.hi.w != 0.0
    }
    /// Twice its middle.
    fn middle(self) -> Vec4 {
        self.lo + self.hi
    }
}
fn around(pieces: &[Piece]) -> Bounds {
    pieces.iter().fold(Bounds::EMPTY, |b, p| b.join(p.bounds()))
}

/// `count == 0`: children `left` and `left + 1`. Otherwise a leaf over `order[left..left + count]`.
#[derive(Clone, Copy)]
pub(crate) struct Node {
    lo: [f32; 3],
    pub left: u32,
    hi: [f32; 3],
    pub count: u32,
}
impl Node {
    fn over(b: Bounds) -> Self {
        Self { lo: b.lo.truncate().to_array(), left: 0, hi: b.hi.truncate().to_array(), count: 0 }
    }
    pub fn bounds(&self) -> Bounds {
        let wide = |[x, y, z]: [f32; 3]| Vec4::new(x, y, z, 0.0);
        Bounds { lo: wide(self.lo), hi: wide(self.hi) }
    }
}
pub(crate) struct Binary {
    pub nodes: Vec<Node>,
    /// Of two children the right one's triangles come first.
    pub order: Vec<u32>,
}

const BINS: usize = 16;
pub(crate) const MAX_LEAF: usize = 3;
/// Cuts through space stop at this depth: they need not make the lists shorter.
const DEEPEST_CUT: usize = 40;

struct ObjectSplit {
    cost: f32,
    axis: usize,
    bin: u32,
    halves: [Bounds; 2],
}
struct Cut {
    cost: f32,
    axis: usize,
    at: f32,
    halves: [(Bounds, u32); 2],
}

/// A tree in the making. It can be left alone between two steps, for as long as others need the processor.
pub struct Builder {
    triangles: Vec<Triangle>,
    how: How,
    least_overlap: f32,
    /// What is still to be done; the pieces of the node at work are the last ones.
    pieces: Vec<Piece>,
    /// Node, pieces and depth. The right half lies last in `pieces`, so it is done first.
    open: Vec<(usize, usize, usize)>,
    out: Binary,
    /// Room for both sides of a cut.
    sides: [Vec<Piece>; 2],
    bins: [[(Bounds, u32); BINS]; 3],
    /// Box, pieces that begin and pieces that end in a slice.
    slices: [Vec<(Bounds, u32, u32)>; 3],
}

impl Builder {
    pub fn new(triangles: Vec<Triangle>, how: How) -> Self {
        let mut pieces = Vec::with_capacity(triangles.len() * 5 / 4);
        pieces.extend(triangles.iter().enumerate().map(|(i, t)| {
            let [a, b, c] = t.corners();
            Piece::new(Bounds { lo: a.min(b).min(c), hi: a.max(b).max(c) }, i as u32, t.whole != 0)
        }));
        let all = around(&pieces);
        Self {
            how,
            least_overlap: all.area() * how.overlap,
            open: vec![(0, pieces.len(), 0)],
            out: Binary { nodes: vec![Node::over(all)], order: Vec::with_capacity(pieces.capacity()) },
            pieces,
            triangles,
            sides: [vec![], vec![]],
            bins: [[(Bounds::EMPTY, 0); BINS]; 3],
            slices: std::array::from_fn(|_| vec![(Bounds::EMPTY, 0, 0); how.slices]),
        }
    }

    /// Works through about this many pieces. True: nothing is left to do but `finish`.
    pub fn step(&mut self, pieces: usize) -> bool {
        let mut done = 0;
        while done < pieces {
            let Some((node, count, depth)) = self.open.pop() else { return true };
            done += count;
            let first = self.pieces.len() - count;
            if count <= MAX_LEAF {
                self.leaf(first, node);
                continue;
            }
            let (left, right) = self.halve(first, self.out.nodes[node].bounds(), depth);
            let child = self.out.nodes.len();
            self.out.nodes[node].left = child as u32;
            let (a, b) = self.pieces[first..].split_at(left);
            self.out.nodes.extend([a, b].map(|side| Node::over(around(side))));
            self.open.push((child, left, depth + 1));
            self.open.push((child + 1, right, depth + 1));
        }
        self.open.is_empty()
    }

    pub fn finish(mut self) -> Tree {
        while !self.step(usize::MAX) {}
        // Everything else goes first: the rest needs memory too.
        let Self { out, .. } = self;
        wide::collapse(&out)
    }

    fn leaf(&mut self, first: usize, node: usize) {
        let out = &mut self.out;
        let begin = out.order.len();
        for p in self.pieces.drain(first..) {
            // Two pieces of one triangle need one test.
            if !out.order[begin..].contains(&p.id()) {
                out.order.push(p.id());
            }
        }
        out.nodes[node].left = begin as u32;
        out.nodes[node].count = (out.order.len() - begin) as u32;
    }

    /// Cuts the pieces from `first` on in two; returns how many there are now on each side.
    fn halve(&mut self, first: usize, b: Bounds, depth: usize) -> (usize, usize) {
        let own = &self.pieces[first..];
        let count = own.len();
        let middles = own.iter().fold(Bounds::EMPTY, |mut b, p| {
            b.grow(p.middle());
            b
        });
        let to_bin = Vec4::splat(BINS as f32) / (middles.hi - middles.lo).max(Vec4::splat(1e-30));
        let object = self.object_split(first, middles, to_bin);
        if depth < DEEPEST_CUT && count >= self.how.least {
            let (limit, overlap) = object.as_ref().map_or((f32::MAX, f32::MAX), |s| {
                let common = s.halves[0].meet(s.halves[1]);
                (s.cost, if common.is_empty() { 0.0 } else { common.area() })
            });
            if overlap > self.least_overlap {
                if let Some(sizes) = self.best_cut(first, b, limit).and_then(|cut| self.cut(first, &cut)) {
                    return sizes;
                }
            }
        }
        let Some(ObjectSplit { axis, bin, .. }) = object else {
            return (count / 2, count - count / 2);
        };
        let own = &mut self.pieces[first..];
        let mut left = 0;
        for i in 0..count {
            let at = ((own[i].middle() - middles.lo) * to_bin)[axis];
            if (at as u32).min(BINS as u32 - 1) < bin {
                own.swap(i, left);
                left += 1;
            }
        }
        (left, count - left)
    }

    /// The best of the usual splits, which leave every piece whole.
    fn object_split(&mut self, first: usize, middles: Bounds, to_bin: Vec4) -> Option<ObjectSplit> {
        let own = &self.pieces[first..];
        // One bit per bin in use; the others keep what an earlier node left there. Most nodes are small.
        let mut used = [0u32; 3];
        for p in own {
            let at = ((p.middle() - middles.lo) * to_bin).to_array();
            for axis in 0..3 {
                let k = (at[axis] as u32).min(BINS as u32 - 1) as usize;
                let bin = &mut self.bins[axis][k];
                if used[axis] & (1 << k) == 0 {
                    used[axis] |= 1 << k;
                    *bin = (p.bounds(), 1);
                } else {
                    *bin = (bin.0.join(p.bounds()), bin.1 + 1);
                }
            }
        }
        let mut best: Option<ObjectSplit> = None;
        for axis in 0..3 {
            let mut filled = [0; BINS];
            let (mut n, mut rest) = (0, used[axis]);
            while rest != 0 {
                filled[n] = rest.trailing_zeros() as usize;
                rest &= rest - 1;
                n += 1;
            }
            let mut right = [Bounds::EMPTY; BINS + 1];
            for i in (1..n).rev() {
                right[i] = right[i + 1].join(self.bins[axis][filled[i]].0);
            }
            let (mut left, mut count) = (Bounds::EMPTY, 0);
            for i in 1..n {
                let bin = &self.bins[axis][filled[i - 1]];
                left = left.join(bin.0);
                count += bin.1 as usize;
                let cost = left.area() * count as f32 + right[i].area() * (own.len() - count) as f32;
                if best.as_ref().is_none_or(|b| cost < b.cost) {
                    best = Some(ObjectSplit { cost, axis, bin: filled[i] as u32, halves: [left, right[i]] });
                }
            }
        }
        best
    }

    /// The best cut through space, if it beats `limit`.
    fn best_cut(&mut self, first: usize, b: Bounds, limit: f32) -> Option<Cut> {
        let n = self.how.slices;
        let extent = b.hi - b.lo;
        let step = extent / n as f32;
        let to_slice = Vec4::splat(n as f32) / extent.max(Vec4::splat(1e-30));
        for s in &mut self.slices {
            s.fill((Bounds::EMPTY, 0, 0));
        }
        for p in &self.pieces[first..] {
            let (from, to) = (((p.lo - b.lo) * to_slice).to_array(), ((p.hi - b.lo) * to_slice).to_array());
            for axis in 0..3 {
                let slices = &mut self.slices[axis];
                let from = (from[axis] as usize).min(n - 1);
                let to = if p.whole() { from } else { (to[axis] as usize).clamp(from, n - 1) };
                slices[from].1 += 1;
                slices[to].2 += 1;
                let mut rest = p.bounds();
                for (k, slice) in slices.iter_mut().enumerate().take(to).skip(from) {
                    let [here, beyond] = chop(self.triangles[p.id() as usize].corners(), rest, axis, b.lo[axis] + step[axis] * (k + 1) as f32);
                    if !here.is_empty() {
                        slice.0 = slice.0.join(here);
                    }
                    rest = beyond;
                }
                if !rest.is_empty() {
                    slices[to].0 = slices[to].0.join(rest);
                }
            }
        }
        let mut best: Option<Cut> = None;
        for (axis, slices) in self.slices.iter().enumerate().filter(|(a, _)| extent[*a] > 1e-6) {
            let mut right = [(Bounds::EMPTY, 0u32); 33];
            for k in (1..n).rev() {
                right[k] = (right[k + 1].0.join(slices[k].0), right[k + 1].1 + slices[k].2);
            }
            let mut left = (Bounds::EMPTY, 0u32);
            for k in 1..n {
                left = (left.0.join(slices[k - 1].0), left.1 + slices[k - 1].1);
                if left.1 == 0 || right[k].1 == 0 {
                    continue;
                }
                let cost = left.0.area() * left.1 as f32 + right[k].0.area() * right[k].1 as f32;
                if cost < best.as_ref().map_or(limit, |c| c.cost) {
                    best = Some(Cut { cost, axis, at: b.lo[axis] + step[axis] * k as f32, halves: [left, right[k]] });
                }
            }
        }
        best
    }

    /// Carries a cut out. What lies across it is split or, if that is cheaper, kept whole on one side. None, and nothing
    /// changed, if one side would get everything.
    fn cut(&mut self, first: usize, cut: &Cut) -> Option<(usize, usize)> {
        let &Cut { cost, axis, at, halves: [(left, on_left), (right, on_right)] } = cut;
        let (on_left, on_right) = (on_left as f32, on_right as f32);
        let count = self.pieces.len() - first;
        self.sides.iter_mut().for_each(Vec::clear);
        for p in &self.pieces[first..] {
            if p.hi[axis] <= at || p.lo[axis] >= at {
                self.sides[usize::from(p.hi[axis] > at)].push(*p);
                continue;
            }
            let all_left = left.join(p.bounds()).area() * on_left + right.area() * (on_right - 1.0);
            let all_right = left.area() * (on_left - 1.0) + right.join(p.bounds()).area() * on_right;
            if p.whole() || all_left.min(all_right) < cost {
                self.sides[usize::from(all_right < all_left)].push(*p);
                continue;
            }
            for (side, part) in self.sides.iter_mut().zip(chop(self.triangles[p.id() as usize].corners(), p.bounds(), axis, at)) {
                if !part.is_empty() {
                    side.push(p.with(part));
                }
            }
        }
        let sizes = (self.sides[0].len(), self.sides[1].len());
        if [0, count].contains(&sizes.0) || [0, count].contains(&sizes.1) {
            return None;
        }
        self.pieces.truncate(first);
        self.sides.iter().for_each(|side| self.pieces.extend_from_slice(side));
        Some(sizes)
    }
}

/// The boxes of a triangle before and behind a plane across `axis`, as far as they lie in `within`.
fn chop(t: [Vec4; 3], within: Bounds, axis: usize, at: f32) -> [Bounds; 2] {
    let (mut here, mut beyond) = (Bounds::EMPTY, Bounds::EMPTY);
    let d = [t[0][axis] - at, t[1][axis] - at, t[2][axis] - at];
    for i in 0..3 {
        let j = (i + 1) % 3;
        if d[i] <= 0.0 {
            here.grow(t[i]);
        }
        if d[i] >= 0.0 {
            beyond.grow(t[i]);
        }
        if (d[i] < 0.0) != (d[j] < 0.0) {
            let p = t[i] + (t[j] - t[i]) * (d[i] / (d[i] - d[j]));
            here.grow(p);
            beyond.grow(p);
        }
    }
    // A little wider than the arithmetic is wrong, or rays slip through between the two halves.
    let wider = |b: Bounds| {
        let e = b.lo.abs().max(b.hi.abs()) * 5e-7;
        Bounds { lo: b.lo - e, hi: b.hi + e }.meet(within)
    };
    let (mut here, mut beyond) = (wider(here), wider(beyond));
    here.hi[axis] = here.hi[axis].min(at);
    beyond.lo[axis] = beyond.lo[axis].max(at);
    [here, beyond]
}
