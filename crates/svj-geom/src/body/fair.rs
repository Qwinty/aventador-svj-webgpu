//! Panel fairing: every patch between sharp edges becomes a thin plate that is pinned along its
//! creases, and pulled softly towards the authored points inside them. Shutlines without a crease float with
//! the panels, so a highlight crosses the gap unbroken. This is what keeps reflections taut; the cage alone
//! would ripple.
use super::edges::key;
use super::subd::{Fine, FxMap, Rule};
use super::two::{flat, flat_mut, twos, Two};
use bytemuck::{cast_slice, cast_slice_mut, Zeroable};
use glam::{DVec3, Vec3};

/// Pull towards the authored points per square metre of panel they stand for, against bending energy: features
/// longer than about 2π / PULL^¼ follow the points, shorter ones are smoothed away.
const PULL: f64 = 2.0e3;
/// The same for points of a shutline, which were placed with more care.
const PULL_LINE: f64 = 6.0e3;
/// How well points inside panels and on shutlines were measured, metres. One that ends up further away than
/// this is a shape the plate must not smooth away, so its pull grows.
const SLACK: f64 = 0.007;
const SLACK_LINE: f64 = 0.004;
const MAX_GRIP: f64 = 400.0;
/// Once the shape is settled, finer levels hold on to it: they only smooth what is shorter than about
/// 2π / HOLD^¼. Large panels are so soft that noise in the net would push them in otherwise.
pub const HOLD: f64 = 1.0e6;

const NONE: u32 = u32::MAX;

/// A vector of a vertex and one of its mirror image: x x, y y, z z. The processor takes two numbers at a time, and both
/// vertices have their neighbours in the same order. The result has to stay the same to the last bit: no sum in this file
/// may change its order.
type Vectors = [Two; 3];

/// Weights between the vertices of a net; the neighbours of each in the order of the net.
struct Csr {
    start: Vec<u32>,
    to: Vec<u32>,
    w: Vec<f64>,
}

impl Csr {
    fn row(&self, i: u32) -> (&[u32], &[f64]) {
        let at = self.start[i as usize] as usize..self.start[i as usize + 1] as usize;
        (&self.to[at.clone()], &self.w[at])
    }
}

/// The weights once more, two vertices at a time.
#[derive(Default)]
struct Rows {
    /// Where mirror images also have their neighbours in the same order, one list of those is enough: where they begin among
    /// all `Vectors`, and the weights for both.
    to: Vec<u32>,
    w: Vec<Two>,
    /// All others go with any vertex that has as many neighbours, each with a list of its own: where the vectors of these
    /// begin among all numbers.
    to_loose: Vec<[u32; 2]>,
    w_loose: Vec<Two>,
}

/// Some rows of `Rows`.
#[derive(Default)]
struct Pick {
    /// Pair, and where its neighbours begin and end.
    pairs: Vec<[u32; 3]>,
    /// The same for two places. A vertex left over goes with itself.
    loose: Vec<[u32; 4]>,
}

impl Rows {
    /// The rows with one of `wanted`, and what each of these picks. `order`: which vertex is kept at each place, `NONE` for none.
    fn new(c: &Csr, order: &[u32], place: &[u32], wanted: [&[bool]; 2]) -> (Rows, [Pick; 2]) {
        let (mut rows, mut picks) = (Rows::default(), <[Pick; 2]>::default());
        // By what is wanted of them and the number of neighbours: a vertex that still needs another.
        let mut waiting: FxMap<([bool; 2], u32), u32> = FxMap::default();
        let mut two_loose = |rows: &mut Rows, mine: [bool; 2], k: [u32; 2]| {
            let ([(a, v), (b, w)], first) = (k.map(|k| c.row(order[k as usize])), rows.to_loose.len() as u32);
            rows.to_loose.extend(a.iter().zip(b).map(|(&a, &b)| [begin(place[a as usize]), begin(place[b as usize])]));
            rows.w_loose.extend(v.iter().zip(w).map(|(v, w)| Two::new(*v, *w)));
            let row = [k[0], k[1], first, rows.to_loose.len() as u32];
            picks.iter_mut().zip(mine).filter(|p| p.1).for_each(|(p, _)| p.loose.push(row));
        };
        let mut pairs = vec![];
        for i in 0..order.len() / 2 {
            let mine = [0, 1].map(|k| wanted.map(|w| w[i * 2 + k]));
            if mine[0] == mine[1] && mine[0] != [false; 2] {
                let ((a, v), (b, w)) = (c.row(order[i * 2]), c.row(order[i * 2 + 1]));
                let mirrored = |(a, b): (&u32, &u32)| place[*a as usize] % 2 == 0 && place[*b as usize] == place[*a as usize] + 1;
                if a.len() == b.len() && a.iter().zip(b).all(mirrored) {
                    let first = rows.to.len() as u32;
                    rows.to.extend(a.iter().map(|&j| place[j as usize] / 2 * 3));
                    rows.w.extend(v.iter().zip(w).map(|(v, w)| Two::new(*v, *w)));
                    pairs.push((mine[0], [i as u32, first, rows.to.len() as u32]));
                    continue;
                }
            }
            for (k, mine) in mine.into_iter().enumerate().filter(|m| m.1 != [false; 2]) {
                let k = (i * 2 + k) as u32;
                let kind = (mine, c.row(order[k as usize]).0.len() as u32);
                match waiting.remove(&kind) {
                    Some(other) => two_loose(&mut rows, mine, [other, k]),
                    None => _ = waiting.insert(kind, k),
                }
            }
        }
        waiting.into_iter().for_each(|((mine, _), k)| two_loose(&mut rows, mine, [k, k]));
        for (mine, row) in pairs {
            picks.iter_mut().zip(mine).filter(|p| p.1).for_each(|(p, _)| p.pairs.push(row));
        }
        (rows, picks)
    }

    /// `sum w (x_j - x_i)` over the neighbours of `i`, for every pair `i` of `pick`.
    #[inline(always)]
    fn laplace(&self, pick: &Pick, x: &[Vectors], mut each: impl FnMut(usize, Vectors)) {
        let numbers: &[Two] = cast_slice(x);
        for &[i, from, to] in &pick.pairs {
            let (at, own) = (from as usize..to as usize, x[i as usize]);
            let next = |j: u32| {
                let next = &numbers[j as usize..][..3];
                [next[0], next[1], next[2]]
            };
            each(i as usize, laplace(own, &self.to[at.clone()], &self.w[at], next));
        }
    }

    /// The same for every two places of `pick`.
    #[inline(always)]
    fn laplace_loose(&self, pick: &Pick, x: &[Vectors], mut each: impl FnMut([usize; 2], Vectors)) {
        let x: &[f64] = cast_slice(x);
        for &[a, b, from, to] in &pick.loose {
            let at = from as usize..to as usize;
            each([a as usize, b as usize], laplace(vectors(x, [begin(a), begin(b)]), &self.to_loose[at.clone()], &self.w_loose[at], |j| vectors(x, j)));
        }
    }
}

#[inline(always)]
fn laplace<J: Copy>(own: Vectors, to: &[J], w: &[Two], next: impl Fn(J) -> Vectors) -> Vectors {
    let add = |sum: Vectors, j: J, w: Two| {
        let next = next(j);
        [0, 1, 2].map(|c| sum[c] + (next[c] - own[c]) * w)
    };
    let zero = [Two::zeroed(); 3];
    // Nearly all have eight: with that known, the processor has no loop to count.
    match (<&[J; 8]>::try_from(to), <&[Two; 8]>::try_from(w)) {
        (Ok(to), Ok(w)) => (0..8).fold(zero, |sum, k| add(sum, to[k], w[k])),
        _ => to.iter().zip(w).fold(zero, |sum, (&j, &w)| add(sum, j, w)),
    }
}

/// Where the vector of place `k` begins among the numbers of all `Vectors`; its three are two apart.
fn begin(k: u32) -> u32 {
    k / 2 * 6 + k % 2
}

/// The vectors that begin at `a` and `b`.
#[inline(always)]
fn vectors(x: &[f64], [a, b]: [u32; 2]) -> Vectors {
    let (a, b) = (&x[a as usize..][..5], &x[b as usize..][..5]);
    [0, 2, 4].map(|c| Two::new(a[c], b[c]))
}

fn put(x: &mut [f64], k: [usize; 2], v: Vectors) {
    for (side, k) in k.into_iter().enumerate() {
        let x = &mut x[begin(k as u32) as usize..][..5];
        [0, 2, 4].into_iter().zip(v).for_each(|(c, v)| x[c] = flat(&[v])[side]);
    }
}

fn numbers(x: &[Two], [a, b]: [usize; 2]) -> Two {
    let x = flat(x);
    Two::new(x[a], x[b])
}

fn put_numbers(x: &mut [Two], k: [usize; 2], v: Two) {
    let x = flat_mut(x);
    k.into_iter().zip(flat(&[v])).for_each(|(k, v)| x[k] = *v);
}

/// What `cycle` works with on one level. Fixed vertices keep their zeros in all of it.
struct Room {
    /// Displacements in space, and their curvature.
    x: Vec<Vectors>,
    l: Vec<Vectors>,
    /// What is left to do, the last step, and all steps together.
    r: Vec<Two>,
    d: Vec<Two>,
    h: Vec<Two>,
}

/// The plate problem on one subdivision level. The unknown is how far each vertex moves along its normal, so the
/// net keeps its layout and cannot fold.
///
/// Everything in it is kept in the order in which the faces meet the vertices, where neighbours lie close together in
/// memory, a vertex beside its mirror image. Sums over the whole net still run in the order of the net.
pub struct Plate {
    /// Where each vertex of the net is kept.
    place: Vec<u32>,
    area: Vec<f64>,
    /// How stiff the plate is at each vertex, over its area. Stiff is 1 inside panels and on soft shutlines, so those stay
    /// invisible, 0 on real breaks, and in between where a crease fades out.
    bend: Vec<Two>,
    free: Vec<bool>,
    /// The rows of vertices with `bend`, and of those that are `free`.
    rows: Rows,
    bent: Pick,
    moved: Pick,
    /// Places of the free vertices in the order of the net.
    net: Vec<u32>,
    pull: Vec<f64>,
    /// Pull towards the starting position, per vertex.
    hold: Vec<f64>,
    /// `pull + hold`.
    tie: Vec<Two>,
    normal: Vec<Vectors>,
    /// What bending adds to `diag`.
    own: Vec<f64>,
    diag: Vec<Two>,
    /// Largest eigenvalue of the operator after division by `diag`.
    top: f64,
    /// The coarser vertices each vertex is the average of, one list behind the other, and where each begins.
    parents: Vec<u32>,
    first: Vec<u32>,
    quads: Vec<[u32; 4]>,
    /// Quads around each vertex.
    fan: Vec<f64>,
}

impl Plate {
    /// `level` is the number of splits since the cage, which owns the first `authored` vertices.
    /// `grip` multiplies the pull of each of them, `hold` ties every vertex to where it starts. `below` is the
    /// plate of the coarser level, unless this is the coarsest one.
    pub fn new(f: &Fine, grip: &[f64], level: usize, hold: f64, below: Option<&Plate>) -> Plate {
        let n = f.p.len();
        let mut place = vec![NONE; n];
        let mut order: Vec<u32> = Vec::with_capacity(n + n / 8);
        let mut spare = None;
        for v in f.faces.iter().flat_map(|q| q.v.iter().copied()).chain(0..n as u32) {
            if place[v as usize] != NONE {
                continue;
            }
            let twin = f.twin[v as usize];
            if twin != v && place[twin as usize] == NONE {
                (place[v as usize], place[twin as usize]) = (order.len() as u32, order.len() as u32 + 1);
                order.extend([v, twin]);
            } else if let Some(k) = spare.take() {
                (place[v as usize], order[k as usize]) = (k, v);
            } else {
                place[v as usize] = order.len() as u32;
                spare = Some(order.len() as u32 + 1);
                order.extend([v, NONE]);
            }
        }
        let at = |v: u32| place[v as usize];
        let sharp = &f.sharp;
        let (c, area) = cotan(f);
        let stiff = stiffness(f, sharp);
        let melts = melting(f, sharp);
        // What bending adds to the diagonal.
        let own = |v: u32| {
            let (to, w) = c.row(v);
            let sum: f64 = w.iter().sum();
            let own = stiff[v as usize] * sum * sum / area[v as usize];
            let side: f64 = to.iter().zip(w).map(|(&j, w)| stiff[j as usize] * w * w / area[j as usize]).sum();
            own + side
        };
        let kept = |x: &dyn Fn(u32) -> f64| -> Vec<f64> { order.iter().map(|&v| if v == NONE { 0.0 } else { x(v) }).collect() };
        let own = kept(&own);
        let bend = twos(&kept(&|v| stiff[v as usize] / area[v as usize]));
        let area = kept(&|v| area[v as usize]);
        let free: Vec<bool> = order.iter().map(|&v| v != NONE && (f.rule[v as usize] == Rule::Smooth || sharp[v as usize] == 0 || melts.contains_key(&v))).collect();
        let (rows, [bent, moved]) = Rows::new(&c, &order, &place, [&flat(&bend).iter().map(|b| *b != 0.0).collect::<Vec<_>>(), &free]);
        let net = place.iter().copied().filter(|&k| free[k as usize]).collect();
        let hold: Vec<f64> = area.iter().map(|a| hold * a).collect();
        let quads: Vec<[u32; 4]> = f.faces.iter().map(|q| [at(q.v[0]), at(q.v[1]), at(q.v[2]), at(q.v[3])]).collect();
        let mut fan = vec![0.0; order.len()];
        quads.iter().flatten().for_each(|&v| fan[v as usize] += 1.0);
        let above = |v: u32| if v == NONE { &[][..] } else { f.parents(v) };
        let mut first = vec![0];
        first.extend(order.iter().scan(0, |at, &v| {
            *at += above(v).len() as u32;
            Some(*at)
        }));
        let parents = order.iter().flat_map(|&v| above(v)).map(|&v| below.map_or(v, |b| b.place[v as usize])).collect();
        let normals = normals(f);
        let mut normal = vec![[Two::zeroed(); 3]; order.len() / 2];
        normals.iter().zip(&place).for_each(|(n, &k)| put(cast_slice_mut(&mut normal), [k as usize; 2], n.to_array().map(Two::both)));
        let mut plate = Plate { place, area, bend, free, rows, bent, moved, net, pull: vec![], tie: vec![], hold, normal, own, diag: vec![], top: 0.0, parents, first, quads, fan };
        plate.set_grip(f, grip, level);
        plate
    }

    pub fn set_grip(&mut self, f: &Fine, grip: &[f64], level: usize) {
        let m = self.free.len();
        let cage_area = 4f64.powi(level as i32);
        self.pull = vec![0.0; m];
        for (i, grip) in grip.iter().enumerate() {
            let k = self.place[i] as usize;
            self.pull[k] = if f.rule[i] == Rule::Smooth { PULL } else { PULL_LINE } * grip * self.area[k] * cage_area;
        }
        self.tie = twos(&self.pull.iter().zip(&self.hold).map(|(p, h)| p + h).collect::<Vec<_>>());
        self.diag = twos(&(0..m).map(|i| (self.own[i] + self.pull[i] + self.hold[i]).max(1e-9)).collect::<Vec<_>>());
        let mut both = vec![Two::zeroed(); m / 2];
        let v = flat_mut(&mut both);
        self.place.iter().enumerate().for_each(|(i, &k)| v[k as usize] = ((i * 7919) % 101) as f64 - 50.0);
        // The first step counts the fixed vertices too, which do not move.
        let mut before = self.place.iter().map(|&k| v[k as usize] * v[k as usize]).sum::<f64>().sqrt();
        v.iter_mut().zip(&self.free).filter(|f| !f.1).for_each(|(v, _)| *v = 0.0);
        let (mut room, mut q) = (self.room(), vec![Two::zeroed(); m / 2]);
        for _ in 0..POWER_STEPS {
            self.apply(&both, &mut room, &mut q);
            q.iter_mut().zip(&self.diag).for_each(|(q, d)| *q = *q / *d);
            let size = self.dot(&q, &q).sqrt();
            self.top = 1.1 * size / before;
            both.iter_mut().zip(&q).for_each(|(v, q)| *v = *q / Two::both(size));
            before = self.dot(&both, &both).sqrt();
        }
    }

    fn room(&self) -> Room {
        let m = self.free.len();
        let (vectors, numbers) = (vec![[Two::zeroed(); 3]; m / 2], vec![Two::zeroed(); m / 2]);
        Room { x: vectors.clone(), l: vectors, r: numbers.clone(), d: numbers.clone(), h: numbers }
    }

    fn normal_at(&self, k: usize) -> DVec3 {
        DVec3::from(self.normal[k / 2].map(|n| flat(&[n])[k % 2]))
    }

    /// The normal of a vertex of the net if it may move, and where it is kept.
    fn mover(&self, i: usize) -> Option<(usize, DVec3)> {
        let k = self.place[i] as usize;
        self.free[k].then(|| (k, self.normal_at(k)))
    }

    fn dot(&self, a: &[Two], b: &[Two]) -> f64 {
        let (a, b) = (flat(a), flat(b));
        self.net.iter().map(|&k| a[k as usize] * b[k as usize]).sum()
    }

    // The browser starts every function in slow code and changes to fast code only from one call to the next. So the loops
    // that take the time are functions of their own, called often: `curve`, `apply`, `step`.

    /// Curvature `M⁻¹ C x` of the displacement field `x`, that of breaks left out.
    #[inline(never)]
    fn curve(&self, x: &[Vectors], l: &mut [Vectors]) {
        self.rows.laplace(&self.bent, x, |i, v| l[i] = v.map(|v| v * self.bend[i]));
        let l = cast_slice_mut(l);
        self.rows.laplace_loose(&self.bent, x, |k, v| {
            let bend = numbers(&self.bend, k);
            put(l, k, v.map(|v| v * bend));
        });
    }

    /// Displacements along the normals.
    fn spread(&self, h: &[Two], x: &mut [Vectors]) {
        for ((x, n), h) in x.iter_mut().zip(&self.normal).zip(h) {
            *x = n.map(|n| n * *h);
        }
    }

    /// Force along the normals for the curvature `l`, for every free pair.
    #[inline(always)]
    fn force(&self, l: &[Vectors], mut each: impl FnMut(usize, Two)) {
        self.rows.laplace(&self.moved, l, |i, f| {
            let n = &self.normal[i];
            each(i, f[0] * n[0] + f[1] * n[1] + f[2] * n[2]);
        });
    }

    /// The same for the other free vertices, two places at a time.
    #[inline(always)]
    fn force_loose(&self, l: &[Vectors], mut each: impl FnMut([usize; 2], Two)) {
        self.rows.laplace_loose(&self.moved, l, |k, f| {
            let n = self.normals_at(k);
            each(k, f[0] * n[0] + f[1] * n[1] + f[2] * n[2]);
        });
    }

    #[inline(always)]
    fn normals_at(&self, k: [usize; 2]) -> Vectors {
        vectors(cast_slice(&self.normal), k.map(|k| begin(k as u32)))
    }

    /// The force at every free vertex when all move by `h`.
    #[inline(never)]
    fn apply(&self, h: &[Two], Room { x, l, .. }: &mut Room, out: &mut [Two]) {
        self.spread(h, x);
        self.curve(x, l);
        self.force(l, |i, f| out[i] = f + self.tie[i] * h[i]);
        self.force_loose(l, |k, f| put_numbers(out, k, f + numbers(&self.tie, k) * numbers(h, k)));
    }

    /// The coarser vertices that `i` is the average of.
    fn above(&self, i: usize) -> &[u32] {
        &self.parents[self.first[i] as usize..self.first[i + 1] as usize]
    }

    /// Correction from the coarser level: linear, then one averaging pass, which together are Catmull-Clark
    /// subdivision. Linear alone leaves kinks that cost more bending energy than they save.
    fn from_coarse(&self, e: &[f64]) -> Vec<Two> {
        let x: Vec<f64> = (0..self.free.len()).map(|i| self.above(i)).map(|p| p.iter().map(|&j| e[j as usize]).sum::<f64>() / p.len() as f64).collect();
        let mut y = vec![0.0; x.len()];
        for q in &self.quads {
            let mean = q.iter().map(|&v| x[v as usize]).sum::<f64>() / 4.0;
            q.iter().for_each(|&v| y[v as usize] += mean);
        }
        let share = |i: usize| if self.free[i] { y[i] / self.fan[i] } else { 0.0 };
        (0..y.len() / 2).map(|i| Two::new(share(i * 2), share(i * 2 + 1))).collect()
    }

    /// The transpose of `from_coarse`.
    fn to_coarse(&self, r: &[f64], n: usize) -> Vec<f64> {
        let y: Vec<f64> = (0..r.len()).map(|i| if self.free[i] { r[i] / self.fan[i] } else { 0.0 }).collect();
        let mut x = vec![0.0; y.len()];
        for q in &self.quads {
            let mean = q.iter().map(|&v| y[v as usize]).sum::<f64>() / 4.0;
            q.iter().for_each(|&v| x[v as usize] += mean);
        }
        let mut e = vec![0.0; n];
        for (x, p) in self.place.iter().map(|&k| (x[k as usize], self.above(k as usize))) {
            p.iter().for_each(|&j| e[j as usize] += x / p.len() as f64);
        }
        e
    }

    /// Takes what the step `d` does out of the rest `r` and makes the next one: `keep` of the last and `push` of the rest.
    #[inline(never)]
    fn step(&self, Room { x, l, r, d, h }: &mut Room, keep: f64, push: f64) {
        self.curve(x, l);
        let (keep, push) = (Two::both(keep), Two::both(push));
        self.force(l, |i, f| {
            r[i] = r[i] - (f + self.tie[i] * d[i]);
            d[i] = keep * d[i] + push * r[i] / self.diag[i];
            h[i] = h[i] + d[i];
            x[i] = self.normal[i].map(|n| n * d[i]);
        });
        let x = cast_slice_mut(x);
        self.force_loose(l, |k, f| {
            let step = numbers(d, k);
            let left = numbers(r, k) - (f + numbers(&self.tie, k) * step);
            let next = keep * step + push * left / numbers(&self.diag, k);
            put_numbers(r, k, left);
            put_numbers(d, k, next);
            let height = numbers(h, k) + next;
            put_numbers(h, k, height);
            put(x, k, self.normals_at(k).map(|n| n * next));
        });
    }

    /// Chebyshev iteration over the top `range` of the spectrum: what this level resolves and the next coarser
    /// one does not. From `r` to `h`; `r` is used up.
    fn smooth(&self, room: &mut Room, steps: usize, range: f64) {
        let (mid, half) = (0.5 * self.top * (1.0 + 1.0 / range), 0.5 * self.top * (1.0 - 1.0 / range));
        for ((d, r), g) in room.d.iter_mut().zip(&room.r).zip(&self.diag) {
            *d = *r / *g / Two::both(mid);
        }
        room.h.copy_from_slice(&room.d);
        self.spread(&room.d, &mut room.x);
        let mut k = half / mid;
        for _ in 1..steps {
            let next = 1.0 / (2.0 * mid / half - k);
            self.step(room, next * k, 2.0 * next / half);
            k = next;
        }
    }
}

const POWER_STEPS: usize = 12;
const SMOOTH_STEPS: usize = 4;
const SMOOTH_RANGE: f64 = 20.0;
const COARSE_STEPS: usize = 60;
const COARSE_RANGE: f64 = 3000.0;
const TOLERANCE: f64 = 1e-7;
const MAX_CYCLES: usize = 40;

/// One multigrid cycle: an approximate inverse, symmetric, so conjugate gradients may use it. Leaves its result in `h` of the
/// last room.
fn cycle(plates: &[Plate], r: &[Two], rooms: &mut [Room]) {
    let ((fine, coarse), (room, rooms)) = (plates.split_last().unwrap(), rooms.split_last_mut().unwrap());
    room.r.copy_from_slice(r);
    let Some(below) = coarse.last() else {
        return fine.smooth(room, COARSE_STEPS, COARSE_RANGE);
    };
    let left = |h: &[Two], room: &mut Room| {
        let mut q = vec![Two::zeroed(); r.len()];
        fine.apply(h, room, &mut q);
        q.iter_mut().zip(r).for_each(|(q, r)| *q = *r - *q);
        q
    };
    fine.smooth(room, SMOOTH_STEPS, SMOOTH_RANGE);
    let mut h = room.h.clone();
    let mut rc = fine.to_coarse(flat(&left(&h, room)), below.free.len());
    for i in (0..rc.len()).filter(|&i| !below.free[i]) {
        rc[i] = 0.0;
    }
    cycle(coarse, &twos(&rc), rooms);
    let up = fine.from_coarse(flat(&rooms.last().unwrap().h));
    h.iter_mut().zip(up).for_each(|(h, d)| *h = *h + d);
    room.r = left(&h, room);
    fine.smooth(room, SMOOTH_STEPS, SMOOTH_RANGE);
    room.h.iter_mut().zip(h).for_each(|(after, h)| *after = h + *after);
}

/// Tightens the grip on authored points that the faired surface misses. Says whether any was.
pub fn regrip(f: &Fine, targets: &[Vec3], plate: &Plate, grip: &mut [f64]) -> bool {
    let mut changed = false;
    for i in 0..targets.len() {
        let Some((_, normal)) = plate.mover(i) else { continue };
        let off = (targets[i] - f.p[i]).as_dvec3().dot(normal).abs();
        let slack = if f.rule[i] == Rule::Smooth { SLACK } else { SLACK_LINE };
        let tighter = (grip[i] * (off / slack).powi(2).max(1.0)).min(MAX_GRIP);
        changed |= tighter != grip[i];
        grip[i] = tighter;
    }
    changed
}

/// How far a solve moved each vertex along its normal, so that a similar one can start from there.
#[derive(Default)]
pub struct Shift {
    h: Vec<Two>,
    scale: f64,
}

/// Fair `f`, the level of the last plate. `targets[i]` is the wanted position of vertex `i` for the leading
/// (cage) vertices; the coarser plates are there for speed.
pub fn fair(f: &mut Fine, targets: &[Vec3], plates: &[Plate], shift: &mut Shift) {
    let plate = plates.last().unwrap();
    let start: Vec<DVec3> = f.p.iter().map(|p| p.as_dvec3()).collect();
    let mut rooms: Vec<Room> = plates.iter().map(Plate::room).collect();
    let mut field = plate.room();
    start.iter().zip(&plate.place).for_each(|(p, &k)| put(cast_slice_mut(&mut field.x), [k as usize; 2], p.to_array().map(Two::both)));
    plate.curve(&field.x, &mut field.l);
    let mut rest = vec![Two::zeroed(); plate.tie.len()];
    let mut q = rest.clone();
    plate.force(&field.l, |i, f| rest[i] = Two::zeroed() - f);
    plate.force_loose(&field.l, |k, f| put_numbers(&mut rest, k, Two::zeroed() - f));
    let r = flat_mut(&mut rest);
    for i in 0..targets.len() {
        let Some((k, normal)) = plate.mover(i) else { continue };
        r[k] += plate.pull[k] * (targets[i].as_dvec3() - start[i]).dot(normal);
    }
    let (r, h) = (&mut rest, &mut shift.h);
    if h.is_empty() {
        h.resize(r.len(), Two::zeroed());
    } else {
        plate.apply(h, &mut field, &mut q);
        r.iter_mut().zip(&q).for_each(|(r, q)| *r = *r - *q);
    }
    cycle(plates, r, &mut rooms);
    let mut d = rooms[plates.len() - 1].h.clone();
    let mut rz = plate.dot(r, &d);
    shift.scale = shift.scale.max(rz);
    for _ in 0..MAX_CYCLES {
        if rz <= shift.scale * TOLERANCE {
            break;
        }
        plate.apply(&d, &mut field, &mut q);
        let step = Two::both(rz / plate.dot(&d, &q));
        for (((h, r), d), q) in h.iter_mut().zip(&mut *r).zip(&d).zip(&q) {
            *h = *h + *d * step;
            *r = *r - *q * step;
        }
        cycle(plates, r, &mut rooms);
        let z = &rooms[plates.len() - 1].h;
        let next = plate.dot(r, z);
        let keep = Two::both(next / rz);
        rz = next;
        d.iter_mut().zip(z).for_each(|(d, z)| *d = *z + *d * keep);
    }
    let h = flat(h);
    let moved = |(p, &k): (&DVec3, &u32)| {
        (*p + plate.normal_at(k as usize) * h[k as usize]).as_vec3()
    };
    f.p = start.iter().zip(&plate.place).map(moved).collect();
}

/// A crease that ends inside a panel would collect all bending in its last point. It gets stiffer towards the
/// end instead, so the fold opens up over `FADE` and vanishes.
const FADE: f32 = 0.45;

fn stiffness(f: &Fine, sharp: &[u8]) -> Vec<f64> {
    let mut stiff: Vec<f64> = sharp.iter().map(|&n| (n == 0) as u8 as f64).collect();
    let ends = (0..sharp.len() as u32).filter(|&i| sharp[i as usize] == 1);
    fades(f, sharp, ends).for_each(|(i, s)| stiff[i as usize] = stiff[i as usize].max(s));
    stiff
}

/// The plate has to be this stiff, which is 0.25 m from the end: before that the curve keeps its measured place.
const MELT: f64 = 0.05;

/// Points of the creases that melt into their panel, and how far each belongs to the panel, 0 to 1. Pinned to their curve
/// up to its last point they would leave a bend there, however stiff the plate: they move with the panel instead.
pub fn melting(f: &Fine, sharp: &[u8]) -> FxMap<u32, f64> {
    fades(f, sharp, f.melt.iter().copied()).filter(|p| p.1 > MELT).collect()
}

/// Points of the creases that end at `ends`, and how stiff the plate is there.
fn fades<'a>(f: &'a Fine, sharp: &'a [u8], ends: impl Iterator<Item = u32> + 'a) -> impl Iterator<Item = (u32, f64)> + 'a {
    let mut next: FxMap<u32, Vec<u32>> = FxMap::default();
    for (k, _) in f.tags.iter().filter(|t| t.1.sharp) {
        next.entry(k.0).or_default().push(k.1);
        next.entry(k.1).or_default().push(k.0);
    }
    ends.flat_map(move |end| {
        let mut line = vec![(end, 0.0)];
        let (mut from, mut at) = (u32::MAX, end);
        while let Some(&to) = next.get(&at).and_then(|n| n.iter().find(|&&j| j != from)) {
            let far = line[line.len() - 1].1 + f.p[at as usize].distance(f.p[to as usize]);
            if sharp[to as usize] != 2 {
                line.push((to, far));
                break;
            }
            line.push((to, far));
            (from, at) = (at, to);
            if far > FADE {
                break;
            }
        }
        let reach = line[line.len() - 1].1.min(FADE) * 0.9;
        line.into_iter().map(move |(i, d)| (i, ((1.0 - d / reach.max(1e-6)).max(0.0) as f64).powi(3)))
    })
}

fn normals(f: &Fine) -> Vec<DVec3> {
    let mut n = vec![DVec3::ZERO; f.p.len()];
    for q in &f.faces {
        let v = q.v.quad();
        let p = |i: usize| f.p[v[i] as usize].as_dvec3();
        let c = (p(2) - p(0)).cross(p(3) - p(1));
        for v in v {
            n[v as usize] += c;
        }
    }
    n.into_iter().map(|n| n.normalize_or(DVec3::Y)).collect()
}

/// Cotangent weights of the quads, averaged over both ways to split them, and vertex areas.
fn cotan(f: &Fine) -> (Csr, Vec<f64>) {
    let n = f.p.len();
    let mut w: FxMap<(u32, u32), f64> = FxMap::default();
    let mut area = vec![1e-9f64; n];
    for q in &f.faces {
        for t in [[0, 1, 2], [0, 2, 3], [1, 2, 3], [1, 3, 0]] {
            let v: [u32; 3] = t.map(|i: usize| q.v[i]);
            let p = v.map(|i| f.p[i as usize].as_dvec3());
            let twice = (p[1] - p[0]).cross(p[2] - p[0]).length();
            for k in 0..3 {
                let (a, b, o) = (v[(k + 1) % 3], v[(k + 2) % 3], p[k]);
                let (da, db) = (p[(k + 1) % 3] - o, p[(k + 2) % 3] - o);
                let cot = da.dot(db) / twice.max(1e-9);
                *w.entry(key(a, b)).or_default() += 0.25 * cot.clamp(-100.0, 100.0);
                area[v[k] as usize] += twice / 12.0;
            }
        }
    }
    let mut start = vec![0u32; n + 1];
    for &(a, b) in w.keys() {
        start[a as usize + 1] += 1;
        start[b as usize + 1] += 1;
    }
    for i in 0..n {
        start[i + 1] += start[i];
    }
    let mut fill = start.clone();
    let mut to = vec![0u32; start[n] as usize];
    let mut weight = vec![0f64; start[n] as usize];
    let mut items: Vec<_> = w.into_iter().collect();
    items.sort_unstable_by_key(|e| e.0);
    for ((a, b), cot) in items {
        for (i, j) in [(a, b), (b, a)] {
            let k = fill[i as usize] as usize;
            to[k] = j;
            weight[k] = cot;
            fill[i as usize] += 1;
        }
    }
    (Csr { start, to, w: weight }, area)
}
