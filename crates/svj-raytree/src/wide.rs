//! The cheapest tree with eight children per node over a binary one, packed as `packNode` in web/src/gpu/wide.ts does it.
use crate::{Binary, Bounds, Tree, MAX_LEAF};

pub const NODE_WORDS: usize = 20;
const WIDTH: usize = 8;
/// What testing a triangle costs when a node costs one.
const PER_TRIANGLE: f32 = 0.5;

const LEAF: u8 = 0;
const OWN_NODE: u8 = 1;
/// As few trees as one less would give.
const FEWER: u8 = 255;

struct Best<'a> {
    from: &'a Binary,
    /// For what is below a node as at most `k + 1` trees: LEAF, OWN_NODE, FEWER or, plus one, how many go to the left
    /// child. The last one always says how many of eight go left.
    choice: Vec<[u8; WIDTH]>,
    /// First and number of the triangles below it.
    list: Vec<(u32, u32)>,
}

impl<'a> Best<'a> {
    fn new(from: &'a Binary) -> Self {
        let n = from.nodes.len();
        let mut cost = vec![[0f32; WIDTH - 1]; n];
        let (mut choice, mut list) = (vec![[FEWER; WIDTH]; n], vec![(0, 0); n]);
        // Children always come after their parent.
        for (at, node) in from.nodes.iter().enumerate().rev() {
            let area = node.bounds().area();
            if node.count > 0 {
                list[at] = (node.left, node.count);
                cost[at] = [area * PER_TRIANGLE * node.count as f32; WIDTH - 1];
                choice[at][0] = LEAF;
                continue;
            }
            let (l, r) = (node.left as usize, node.left as usize + 1);
            let count = list[l].1 + list[r].1;
            list[at] = (list[r].0, count);
            let (cl, cr) = (cost[l], cost[r]);
            let split = |k: usize| {
                let mut best = (f32::MAX, 1);
                for i in 1..k {
                    let c = cl[i - 1] + cr[k - i - 1];
                    if c < best.0 {
                        best = (c, i);
                    }
                }
                best
            };
            // At most seven of the eight on one side.
            let (eight, left) = split(WIDTH);
            choice[at][WIDTH - 1] = left as u8;
            let own = eight + area;
            let leaf = if count as usize <= MAX_LEAF { area * PER_TRIANGLE * count as f32 } else { f32::MAX };
            cost[at][0] = own.min(leaf);
            choice[at][0] = if own < leaf { OWN_NODE } else { LEAF };
            for k in 2..WIDTH {
                let (c, i) = split(k);
                let fewer = cost[at][k - 2];
                cost[at][k - 1] = c.min(fewer);
                choice[at][k - 1] = if c < fewer { i as u8 + 1 } else { FEWER };
            }
        }
        Self { from, choice, list }
    }

    /// The children of a wide node: binary nodes, and whether each is a leaf.
    fn gather(&self, node: usize, mut k: usize, out: &mut Vec<(usize, bool)>) {
        while self.choice[node][k - 1] == FEWER {
            k -= 1;
        }
        match self.choice[node][k - 1] {
            LEAF => out.push((node, true)),
            OWN_NODE => out.push((node, false)),
            i => self.gather_both(node, i as usize - 1, k, out),
        }
    }
    fn gather_both(&self, node: usize, left: usize, k: usize, out: &mut Vec<(usize, bool)>) {
        let child = self.from.nodes[node].left as usize;
        self.gather(child, left, out);
        self.gather(child + 1, k - left, out);
    }
}

pub(crate) fn collapse(from: &Binary) -> Tree {
    let best = Best::new(from);
    let mut out = Tree { nodes: Vec::with_capacity(from.order.len() / 4 * NODE_WORDS), order: Vec::with_capacity(from.order.len()), levels: 0 };
    // Siblings lie side by side, in the order of their slots; every node comes after its parent.
    let mut made = vec![(0usize, 1usize)];
    let mut children = Vec::with_capacity(WIDTH);
    let mut at = 0;
    while at < made.len() {
        let (node, level) = made[at];
        at += 1;
        out.levels = out.levels.max(level);
        children.clear();
        if from.nodes[node].count > 0 {
            children.push((node, true));
        } else {
            best.gather_both(node, best.choice[node][WIDTH - 1] as usize, WIDTH, &mut children);
        }
        let mut boxes = [Bounds::EMPTY; WIDTH];
        for (b, (k, _)) in boxes.iter_mut().zip(&children) {
            *b = from.nodes[*k].bounds();
        }
        let boxes = &boxes[..children.len()];
        let all = boxes.iter().fold(Bounds::EMPTY, |a, b| a.join(*b));
        let slots = slots(boxes, all);
        let mut bytes = pack(boxes, all, &slots);
        bytes[16..20].copy_from_slice(&(made.len() as u32).to_le_bytes());
        bytes[20..24].copy_from_slice(&(out.order.len() as u32).to_le_bytes());
        let mut local = 0;
        for (slot, &k) in slots.iter().enumerate().filter(|(_, &k)| k != EMPTY) {
            let (child, leaf) = children[k];
            if !leaf {
                bytes[15] |= 1 << slot;
                bytes[24 + slot] = 1 << 5 | (24 + slot as u8);
                made.push((child, level + 1));
                continue;
            }
            let (first, count) = best.list[child];
            bytes[24 + slot] = ((1 << count) - 1) << 5 | local;
            local += count as u8;
            out.order.extend_from_slice(&from.order[first as usize..(first + count) as usize]);
        }
        out.nodes.extend(bytes.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])));
    }
    out
}

const EMPTY: usize = usize::MAX;
/// Children sit in the slot that faces their corner, so a ray's octant alone gives the visiting order.
fn slots(boxes: &[Bounds], all: Bounds) -> [usize; WIDTH] {
    let mut slots = [EMPTY; WIDTH];
    let mut cost = [[0f32; WIDTH]; WIDTH];
    for (b, cost) in boxes.iter().zip(&mut cost) {
        let d = b.lo + b.hi - all.lo - all.hi;
        for (s, cost) in cost.iter_mut().enumerate() {
            let turn = |bit: usize, x: f32| if s & bit != 0 { -x } else { x };
            *cost = turn(4, d.x) + turn(2, d.y) + turn(1, d.z);
        }
    }
    let mut open = (1u32 << boxes.len()) - 1;
    while open != 0 {
        let mut best = (f32::INFINITY, 0, 0);
        for (k, cost) in cost.iter().enumerate().filter(|(k, _)| open >> k & 1 == 1) {
            for s in (0..WIDTH).filter(|&s| slots[s] == EMPTY) {
                if cost[s] < best.0 {
                    best = (cost[s], k, s);
                }
            }
        }
        slots[best.2] = best.1;
        open &= !(1 << best.1);
    }
    slots
}

/// Origin, scale and the children's boxes, rounded outwards.
fn pack(boxes: &[Bounds], all: Bounds, slots: &[usize; WIDTH]) -> [u8; NODE_WORDS * 4] {
    let mut bytes = [0u8; NODE_WORDS * 4];
    for a in 0..3 {
        let (least, most) = (all.lo[a], all.hi[a]);
        bytes[a * 4..][..4].copy_from_slice(&least.to_le_bytes());
        let wanted = ((most as f64 - least as f64) * 1.0001).max(1e-12) / 255.0;
        // The power of two at or above it, from the bits of the number.
        let exponent = ((wanted.to_bits() >> 52) as i32 - 1023 + i32::from(wanted.to_bits() << 12 != 0)).max(-100);
        bytes[12 + a] = (exponent + 127) as u8;
        let per_step = f64::from_bits(((1023 - exponent) as u64) << 52);
        for (s, &k) in slots.iter().enumerate().filter(|(_, &k)| k != EMPTY) {
            let on_grid = |x: f32| (x as f64 - least as f64) * per_step;
            // Casts to u8 stay within 0..=255.
            bytes[32 + a * 8 + s] = (on_grid(boxes[k].lo[a]) - 1e-3) as u8;
            bytes[56 + a * 8 + s] = (on_grid(boxes[k].hi[a]) + 1e-3).ceil() as u8;
        }
    }
    bytes
}
