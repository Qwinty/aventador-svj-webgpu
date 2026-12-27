//! lab GEO VARIANT[,VARIANT] [OUT] : what split trees cost to build and save per ray, without the graphics card.
//! GEO holds the prepared groups as raw files (web/scripts/raytrees.mjs). A variant is `now`, or
//! `NAME:slices:overlap:least:SMALLEST:part|set[:PIECES]`; what has under SMALLEST thousand triangles keeps today's tree.
//! With OUT the buffers of every variant are written for the page. Shadow and mirror rays like the renderer's go through
//! an exact copy of `trace` in bvh.wgsl; every variant must find what `now` finds.
use glam::{Mat4, Vec3};
use rayon::prelude::*;
use std::collections::BTreeMap;
use svj_core::{cameras, AudioStateSnapshot, ControlState, PartId, SurfaceVertex, XrayRole};
use svj_raytree::{Builder, How, Triangle, NODE_WORDS};
use svj_sim::{compute_pose, rest_pose};

const NODE: usize = NODE_WORDS;
const GROUPS: [&str; 9] = ["wheels", "brakes", "suspension", "body", "engine_bay", "monocoque", "cutaway", "cockpit", "internals"];

#[derive(Clone, Copy)]
struct Aabb(Vec3, Vec3);
impl Aabb {
    const EMPTY: Self = Self(Vec3::MAX, Vec3::MIN);
    fn join(self, o: Self) -> Self {
        Self(self.0.min(o.0), self.1.max(o.1))
    }
    fn grow(self, p: Vec3) -> Self {
        Self(self.0.min(p), self.1.max(p))
    }
    fn area(self) -> f32 {
        let d = (self.1 - self.0).max(Vec3::ZERO);
        d.x * d.y + d.y * d.z + d.z * d.x
    }
    fn mid(self) -> Vec3 {
        (self.0 + self.1) * 0.5
    }
}
type Boxed = (u32, Aabb);
fn over(v: &[Boxed]) -> Aabb {
    v.iter().fold(Aabb::EMPTY, |b, p| b.join(p.1))
}

/// A tree whose references count from its own start; `order` holds triangle numbers of the whole car.
#[derive(Clone)]
struct Tree {
    part: PartId,
    nodes: Vec<u32>,
    order: Vec<u32>,
    b: Aabb,
}
struct Car {
    vertices: Vec<SurfaceVertex>,
    corners: Vec<[u32; 3]>,
    /// Today's, one per part and group.
    trees: Vec<Tree>,
}
impl Car {
    fn at(&self, t: u32) -> [&SurfaceVertex; 3] {
        self.corners[t as usize].map(|i| &self.vertices[i as usize])
    }
    fn glass(&self, t: u32) -> bool {
        matches!(self.at(t)[0].material(), 7 | 8 | 15 | 16)
    }
}

/// Seconds this thread has been at work. The clock on the wall says little on a computer that others use too.
#[cfg(windows)]
fn busy() -> f32 {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThread() -> isize;
        fn GetThreadTimes(thread: isize, created: *mut u64, ended: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    }
    let mut t = [0u64; 4];
    let [created, ended, kernel, user] = &mut t;
    // SAFETY: four 64-bit FILETIMEs for this very thread.
    unsafe { GetThreadTimes(GetCurrentThread(), created, ended, kernel, user) };
    ((t[2] + t[3]) as f64 * 1e-7) as f32
}
#[cfg(not(windows))]
fn busy() -> f32 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32()
}

fn words(path: String) -> Vec<u32> {
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}")).chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect()
}

fn load(folder: &str) -> Car {
    let mut car = Car { vertices: vec![], corners: vec![], trees: vec![] };
    for g in GROUPS {
        let [vertices, indices, nodes, order, ranges] = ["vertices", "indices", "nodes", "order", "ranges"].map(|n| words(format!("{folder}/{g}.{n}")));
        let (base, first) = (car.vertices.len() as u32, car.corners.len() as u32);
        car.vertices.extend_from_slice(bytemuck::cast_slice(&vertices));
        car.corners.extend(indices.chunks_exact(3).map(|t| [t[0] + base, t[1] + base, t[2] + base]));
        let ranges: Vec<&[u32]> = ranges.chunks_exact(10).collect();
        for (i, r) in ranges.iter().enumerate() {
            let (root, from, count) = (r[1] as usize, r[2], r[3]);
            let end = ranges.get(i + 1).map_or(nodes.len() / NODE, |n| n[1] as usize);
            let mut own = nodes[root * NODE..end * NODE].to_vec();
            for n in own.chunks_exact_mut(NODE) {
                n[4] = n[4].wrapping_sub(root as u32);
                n[5] = n[5].wrapping_sub(from);
            }
            let order = order[from as usize..][..count as usize].iter().map(|t| t + first).collect();
            let f = |k: usize| f32::from_bits(r[k]);
            car.trees.push(Tree { part: PartId(r[0] as u16), nodes: own, order, b: Aabb(Vec3::new(f(4), f(5), f(6)), Vec3::new(f(7), f(8), f(9))) });
        }
    }
    car
}

/// Which parts share a tree: those that move together and, as on the page, have one x-ray role. With MERGE=1 the roles
/// that exist without x-ray are one.
fn key(part: PartId) -> (u16, u8) {
    static MERGE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("MERGE").is_ok());
    let role = part.info().2;
    (part.moves_with().0, if *MERGE && role != XrayRole::XrayOnly { 0 } else { role as u8 })
}

struct Variant {
    name: String,
    how: How,
    smallest: usize,
    by_set: bool,
    pieces: usize,
}
fn variant(text: &str) -> Variant {
    let f: Vec<&str> = text.split(':').collect();
    if f.len() < 6 {
        return Variant { name: text.into(), how: How { slices: 16, overlap: 0.0, least: 0 }, smallest: usize::MAX, by_set: false, pieces: 128 };
    }
    Variant {
        name: f[0].into(),
        how: How { slices: f[1].parse().unwrap(), overlap: f[2].parse().unwrap(), least: f[3].parse().unwrap() },
        smallest: (f[4].parse::<f32>().unwrap() * 1000.0) as usize,
        by_set: f[5] == "set",
        pieces: f.get(6).map_or(128, |p| p.parse().unwrap()),
    }
}

/// The trees of a variant, and seconds for each one it built.
fn trees(car: &Car, v: &Variant) -> (Vec<Tree>, Vec<(f32, usize, PartId)>) {
    let mut lists: BTreeMap<(u16, u8, usize), (PartId, Vec<u32>)> = BTreeMap::new();
    let mut out = vec![];
    let mut in_set: BTreeMap<(u16, u8), usize> = BTreeMap::new();
    car.trees.iter().for_each(|t| *in_set.entry(key(t.part)).or_default() += t.order.len());
    for (i, t) in car.trees.iter().enumerate() {
        let size = if v.by_set { in_set[&key(t.part)] } else { t.order.len() };
        if t.part.info().2 == XrayRole::XrayOnly || size < v.smallest {
            out.push(t.clone());
            continue;
        }
        let k = key(t.part);
        let list = lists.entry((k.0, k.1, if v.by_set { 0 } else { i })).or_insert((t.part, vec![]));
        // As the page has them: in the order of its triangles, not of its tree.
        let mut ids = t.order.clone();
        ids.sort_unstable();
        list.1.extend(ids);
    }
    let mut jobs: Vec<_> = lists.into_values().collect();
    jobs.sort_by_key(|j| std::cmp::Reverse(j.1.len()));
    let made: Vec<_> = jobs
        .into_par_iter()
        .with_max_len(1)
        .map(|(part, ids)| {
            let triangles: Vec<_> = ids.iter().map(|&t| Triangle { corners: car.at(t).map(|v| v.pos().to_array()), whole: car.glass(t).into() }).collect();
            let b = triangles.iter().flat_map(|t| t.corners).fold(Aabb::EMPTY, |b, p| b.grow(p.into()));
            let begun = busy();
            let tree = Builder::new(triangles, v.how).finish();
            let seconds = busy() - begun;
            assert!(tree.levels <= 20, "{} levels", tree.levels);
            (Tree { part, nodes: tree.nodes, order: tree.order.iter().map(|&k| ids[k as usize]).collect(), b }, (seconds, ids.len(), part))
        })
        .collect();
    let mut times = vec![];
    for (t, time) in made {
        out.push(t);
        times.push(time);
    }
    (out, times)
}

/// What the page has on the graphics card, before it is posed.
struct World<'a> {
    car: &'a Car,
    nodes: Vec<u32>,
    records: Vec<[f32; 12]>,
    roots: Vec<(PartId, u32, Aabb)>,
}

fn child_boxes(nodes: &[u32], n: u32) -> Option<Vec<Boxed>> {
    let w = &nodes[n as usize * NODE..][..NODE];
    let bytes: &[u8] = bytemuck::cast_slice(w);
    let edge = |from: usize, s: usize| Vec3::from_array(std::array::from_fn(|a| f32::from_bits(w[a]) + bytes[from + a * 8 + s] as f32 * 2f32.powi(bytes[12 + a] as i32 - 127)));
    let mut out = vec![];
    for s in (0..8).filter(|s| bytes[24 + s] != 0) {
        if bytes[15] >> s & 1 == 0 {
            return None;
        }
        out.push((w[4] + out.len() as u32, Aabb(edge(32, s), edge(56, s))));
    }
    Some(out)
}

/// `joinTrees` of web/src/gpu/join.ts.
fn join(nodes: &mut Vec<u32>, roots: Vec<Boxed>, pieces: usize) -> u32 {
    if let [(root, _)] = roots[..] {
        return root;
    }
    let (mut table, mut closed) = (roots, vec![]);
    while !table.is_empty() && table.len() + closed.len() < pieces {
        let k = (0..table.len()).max_by(|&a, &b| table[a].1.area().total_cmp(&table[b].1.area())).unwrap();
        let widest = table.swap_remove(k);
        match child_boxes(nodes, widest.0) {
            Some(children) => table.extend(children),
            None => closed.push(widest),
        }
    }
    table.extend(closed);
    let root = (nodes.len() / NODE) as u32;
    nodes.resize(nodes.len() + NODE, 0);
    upper(nodes, root, table);
    root
}
fn upper(nodes: &mut Vec<u32>, at: u32, pieces: Vec<Boxed>) {
    let mut below = vec![pieces];
    while below.len() < 8 {
        let Some(k) = (0..below.len()).filter(|&k| below[k].len() > 1).max_by(|&a, &b| over(&below[a]).area().total_cmp(&over(&below[b]).area())) else { break };
        let list = below.swap_remove(k);
        let mut best = (f32::INFINITY, vec![], 0);
        for a in 0..3 {
            let mut o = list.clone();
            o.sort_by(|p, q| p.1.mid()[a].total_cmp(&q.1.mid()[a]));
            let sweep = |v: &mut dyn Iterator<Item = &Boxed>| {
                v.scan(Aabb::EMPTY, |b, p| {
                    *b = b.join(p.1);
                    Some(b.area())
                })
                .collect::<Vec<_>>()
            };
            let (l, r) = (sweep(&mut o.iter()), sweep(&mut o.iter().rev()));
            for c in 1..o.len() {
                let cost = l[c - 1] * c as f32 + r[o.len() - c - 1] * (o.len() - c) as f32;
                if cost < best.0 {
                    best = (cost, o.clone(), c);
                }
            }
        }
        let right = best.1.split_off(best.2);
        below.extend([best.1, right]);
    }
    let all = over(&below.iter().map(|p| (0, over(p))).collect::<Vec<_>>());
    let mut slots: [Option<usize>; 8] = [None; 8];
    let mut open: Vec<usize> = (0..below.len()).collect();
    while !open.is_empty() {
        let mut best = (f32::INFINITY, 0, 0);
        for (i, &k) in open.iter().enumerate() {
            let b = over(&below[k]);
            let d = b.0 + b.1 - all.0 - all.1;
            for s in (0..8).filter(|&s| slots[s].is_none()) {
                let turn = |bit: usize, x: f32| if s & bit != 0 { -x } else { x };
                let cost = turn(4, d.x) + turn(2, d.y) + turn(1, d.z);
                if cost < best.0 {
                    best = (cost, i, s);
                }
            }
        }
        slots[best.2] = Some(open.swap_remove(best.1));
    }
    let first = (nodes.len() / NODE) as u32;
    nodes.resize(nodes.len() + below.len() * NODE, 0);
    let mut bytes = [0u8; NODE * 4];
    bytes[16..20].copy_from_slice(&first.to_le_bytes());
    for a in 0..3 {
        let e = ((all.1[a] - all.0[a]) * 1.0001 / 255.0).max(1e-14).log2().ceil() as i32;
        bytes[a * 4..][..4].copy_from_slice(&all.0[a].to_le_bytes());
        bytes[12 + a] = (e + 127) as u8;
        for (s, k) in slots.iter().enumerate().filter_map(|(s, k)| k.map(|k| (s, k))) {
            let b = over(&below[k]);
            bytes[32 + a * 8 + s] = ((b.0[a] - all.0[a]) / 2f32.powi(e) - 1e-3) as u8;
            bytes[56 + a * 8 + s] = ((b.1[a] - all.0[a]) / 2f32.powi(e) + 1e-3).ceil() as u8;
        }
    }
    let mut next = first;
    for (s, k) in slots.iter().enumerate().filter_map(|(s, k)| k.map(|k| (s, k))) {
        bytes[15] |= 1 << s;
        bytes[24 + s] = 1 << 5 | (24 + s as u8);
        if let [(one, _)] = below[k][..] {
            nodes.copy_within(one as usize * NODE..(one as usize + 1) * NODE, next as usize * NODE);
        } else {
            upper(nodes, next, std::mem::take(&mut below[k]));
        }
        next += 1;
    }
    nodes[at as usize * NODE..][..NODE].copy_from_slice(&bytemuck::pod_read_unaligned::<[u32; NODE]>(&bytes));
}

fn world<'a>(car: &'a Car, trees: &[Tree], pieces: usize) -> World<'a> {
    let mut w = World { car, nodes: vec![], records: vec![], roots: vec![] };
    let mut sets: BTreeMap<(u16, u8), (PartId, Vec<Boxed>)> = BTreeMap::new();
    for t in trees {
        let (node, record) = ((w.nodes.len() / NODE) as u32, w.records.len() as u32);
        w.nodes.extend_from_slice(&t.nodes);
        for n in w.nodes[node as usize * NODE..].chunks_exact_mut(NODE) {
            n[4] = n[4].wrapping_add(node);
            n[5] = n[5].wrapping_add(record);
        }
        w.records.extend(t.order.iter().map(|&id| {
            let [a, b, c] = car.at(id).map(|v| v.pos());
            let (e, f) = (b - a, c - a);
            [a.x, a.y, a.z, f32::from_bits(id), e.x, e.y, e.z, f32::from_bits(u32::from(car.glass(id))), f.x, f.y, f.z, 0.0]
        }));
        sets.entry(key(t.part)).or_insert((t.part, vec![])).1.push((node, t.b));
    }
    for (part, roots) in sets.into_values() {
        let b = over(&roots);
        let root = join(&mut w.nodes, roots, pieces);
        w.roots.push((part, root, b));
    }
    w
}

struct Instance {
    root: u32,
    part: PartId,
    inverse: Mat4,
    b: Aabb,
}
struct Top {
    b: Aabb,
    first: u32,
    leaf: bool,
}
/// The car in a pose.
struct Posed<'a> {
    w: &'a World<'a>,
    instances: Vec<Instance>,
    top: Vec<Top>,
}

#[derive(Default, Clone, Copy)]
struct Steps {
    turns: u32,
    nodes: u32,
    triangles: u32,
    tops: u32,
}
#[derive(Clone, Copy)]
struct Hit {
    t: f32,
    id: u32,
    u: f32,
    v: f32,
}

fn safe_inverse(d: Vec3) -> Vec3 {
    Vec3::from(d.to_array().map(|x| 1.0 / if x.abs() < 1e-12 { 1e-12 } else { x }))
}
fn entry(b: &Aabb, o: Vec3, inv: Vec3, t: f32) -> f32 {
    let (p, q) = ((b.0 - o) * inv, (b.1 - o) * inv);
    let (n, f) = (p.min(q).max_element().max(0.0), p.max(q).min_element().min(t));
    if n <= f * 1.000_000_4 { n } else { f32::INFINITY }
}

impl<'a> Posed<'a> {
    fn new(w: &'a World<'a>, pose: &[Mat4]) -> Self {
        let instances = w.roots.iter().filter(|r| r.0.info().2 != XrayRole::XrayOnly).map(|&(part, root, b)| {
            let m = pose[part.0 as usize];
            let corners = (0..8).map(|k| m.transform_point3(Vec3::from_array(std::array::from_fn(|a| if k >> a & 1 == 0 { b.0[a] } else { b.1[a] }))));
            let around = corners.fold(Aabb::EMPTY, Aabb::grow);
            Instance { root, part, inverse: m.inverse(), b: Aabb(around.0 - 1e-5, around.1 + 1e-5) }
        });
        let mut p = Self { w, instances: instances.collect(), top: vec![Top { b: Aabb::EMPTY, first: 0, leaf: false }] };
        p.split(0, (0..p.instances.len() as u32).collect());
        p
    }
    fn split(&mut self, at: usize, ids: Vec<u32>) {
        let list: Vec<Boxed> = ids.iter().map(|&i| (i, self.instances[i as usize].b)).collect();
        self.top[at].b = over(&list);
        if let [(one, _)] = list[..] {
            (self.top[at].first, self.top[at].leaf) = (one, true);
            return;
        }
        let mut best = (f32::INFINITY, vec![], 0);
        for a in 0..3 {
            let mut o = list.clone();
            o.sort_by(|p, q| p.1.mid()[a].total_cmp(&q.1.mid()[a]));
            for c in 1..o.len() {
                let cost = over(&o[..c]).area() * c as f32 + over(&o[c..]).area() * (o.len() - c) as f32;
                if cost < best.0 {
                    best = (cost, o.iter().map(|p| p.0).collect(), c);
                }
            }
        }
        let left = self.top.len();
        self.top[at].first = left as u32;
        self.top.extend([0, 1].map(|_| Top { b: Aabb::EMPTY, first: 0, leaf: false }));
        let right = best.1.split_off(best.2);
        self.split(left, best.1);
        self.split(left + 1, right);
    }

    /// `trace` of bvh.wgsl turn by turn. With `any` the first opaque obstacle ends it, and `u` counts the panes before it.
    fn trace(&self, o: Vec3, d: Vec3, t_max: f32, any: bool, s: &mut Steps) -> Option<Hit> {
        const NONE: u32 = u32::MAX;
        let mut hit = Hit { t: t_max, id: NONE, u: 0.0, v: 0.0 };
        let inv = safe_inverse(d);
        let (mut top_stack, mut stack) = (Vec::<(u32, f32)>::with_capacity(24), Vec::<(u32, u32)>::with_capacity(24));
        let mut node = 0u32;
        let (mut lo, mut ld, mut linv, mut octant) = (o, d, inv, 0u32);
        let (mut group, mut leaves) = ((0u32, 0u32), (0u32, 0u32));
        loop {
            s.turns += 1;
            if leaves.1 == 0 && group.1 <= 0x00ff_ffff {
                if let Some(g) = stack.pop() {
                    group = g;
                } else {
                    if node == NONE {
                        let Some((n, t)) = top_stack.pop() else { break };
                        if t >= hit.t {
                            continue;
                        }
                        node = n;
                    }
                    s.tops += 1;
                    let top = &self.top[node as usize];
                    node = NONE;
                    if top.leaf {
                        let i = &self.instances[top.first as usize];
                        lo = i.inverse.transform_point3(o);
                        ld = i.inverse.transform_vector3(d);
                        linv = safe_inverse(ld);
                        octant = u32::from(ld.x >= 0.0) << 2 | u32::from(ld.y >= 0.0) << 1 | u32::from(ld.z >= 0.0);
                        group = (i.root, 0x8000_0000);
                    } else {
                        let far = |k: u32| entry(&self.top[(top.first + k) as usize].b, o, inv, hit.t);
                        let (tl, tr) = (far(0), far(1));
                        if tl.min(tr) < f32::INFINITY {
                            let near = u32::from(tl > tr);
                            node = top.first + near;
                            if tl.max(tr) < f32::INFINITY {
                                top_stack.push((top.first + 1 - near, tl.max(tr)));
                            }
                        }
                    }
                }
            }
            if leaves.1 == 0 && group.1 > 0x00ff_ffff {
                let bit = 31 - group.1.leading_zeros();
                let mask = group.1;
                group.1 &= !(1 << bit);
                if group.1 > 0x00ff_ffff {
                    stack.push(group);
                    assert!(stack.len() < 24, "the stack is full");
                }
                let slot = (bit - 24) ^ octant;
                s.nodes += 1;
                let at = group.0 + (mask & !(u32::MAX << slot) & 0xff).count_ones();
                let w = &self.w.nodes[at as usize * NODE..][..NODE];
                let bytes: &[u8] = bytemuck::cast_slice(w);
                let scale = Vec3::from_array(std::array::from_fn(|a| f32::from_bits((bytes[12 + a] as u32) << 23))) * linv;
                let origin = (Vec3::new(f32::from_bits(w[0]), f32::from_bits(w[1]), f32::from_bits(w[2])) - lo) * linv;
                let mut met = 0u32;
                for k in 0..8 {
                    let side = |high: bool| Vec3::from_array(std::array::from_fn(|a| bytes[if high { 56 } else { 32 } + a * 8 + k] as f32)) * scale + origin;
                    let (p, q) = (side(false), side(true));
                    let back = linv.cmplt(Vec3::ZERO);
                    let (n, f) = (Vec3::select(back, q, p).max_element().max(0.0), Vec3::select(back, p, q).min_element().min(hit.t));
                    if n <= f * 1.000_000_4 {
                        let (index, bits) = (bytes[24 + k] as u32 & 31, bytes[24 + k] as u32 >> 5);
                        met |= bits << if index >= 24 { index ^ octant } else { index };
                    }
                }
                group = (w[4], met & 0xff00_0000 | bytes[15] as u32);
                leaves = (w[5], met & 0x00ff_ffff);
            }
            while leaves.1 != 0 {
                let bit = leaves.1.trailing_zeros();
                leaves.1 &= leaves.1 - 1;
                s.triangles += 1;
                let r = &self.w.records[(leaves.0 + bit) as usize];
                let (a, e1, e2) = (Vec3::new(r[0], r[1], r[2]), Vec3::new(r[4], r[5], r[6]), Vec3::new(r[8], r[9], r[10]));
                let pv = ld.cross(e2);
                let det = e1.dot(pv);
                let id = 1.0 / det;
                let tv = lo - a;
                let u = tv.dot(pv) * id;
                let qv = tv.cross(e1);
                let v = ld.dot(qv) * id;
                let t = e2.dot(qv) * id;
                if det.abs() > 1e-20 && u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 && t < hit.t {
                    if !any {
                        hit = Hit { t, id: r[3].to_bits(), u, v };
                    } else if r[7].to_bits() == 0 {
                        return Some(Hit { t, id: r[3].to_bits(), u: 0.0, v: 0.0 });
                    } else {
                        hit.u += 1.0;
                    }
                }
                if any {
                    break;
                }
            }
        }
        (hit.id != NONE || hit.u > 0.0).then_some(hit)
    }

    /// tlas and instances as tlas.ts writes them.
    fn words(&self) -> [Vec<u32>; 2] {
        let top = self.top.iter().flat_map(|t| {
            let (a, b) = (t.b.0.to_array().map(f32::to_bits), t.b.1.to_array().map(f32::to_bits));
            [a[0], a[1], a[2], t.first, b[0], b[1], b[2], u32::from(t.leaf)]
        });
        let instances = self.instances.iter().flat_map(|i| {
            let rows = i.inverse.transpose();
            let mut w = [0u32; 16];
            for (k, row) in [rows.x_axis, rows.y_axis, rows.z_axis].into_iter().enumerate() {
                w[k * 4..][..4].copy_from_slice(&row.to_array().map(f32::to_bits));
            }
            (w[12], w[13], w[14]) = (i.root, i.part.0 as u32, i.part.info().2 as u32);
            w
        });
        [top.collect(), instances.collect()]
    }
}

type Ray = (Vec3, Vec3, f32);
/// Middle, half sizes of the bright core, direction and strength of the studio lamps, after RIG in lights.ts.
fn lamps() -> Vec<(Vec3, Vec3, Vec3, Vec3, f32)> {
    let v = Vec3::new;
    [
        (v(0.0, 3.4, 0.0), v(0.0, -1.0, 0.0), v(0.0, 0.0, 1.0), [4.8, 8.4], [0.11, 0.38, 0.03], 3.4),
        (v(3.75, 3.0, -0.3), v(-0.74, -0.67, 0.0), v(0.0, -1.0, 0.0), [9.6, 2.4], [0.80, 0.23, 0.34], 3.8),
        (v(-3.75, 3.0, -0.5), v(0.74, -0.67, 0.0), v(0.0, -1.0, 0.0), [9.6, 2.4], [0.80, 0.23, 0.34], 2.6),
        (v(5.4, 1.35, 0.0), v(-1.0, 0.0, 0.0), v(0.0, 1.0, 0.0), [15.0, 2.6], [0.8, 0.8, 0.0], 0.25),
        (v(-5.4, 1.35, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0), [15.0, 2.6], [0.8, 0.8, 0.0], 0.22),
        (v(-0.2, 1.8, 5.7), v(0.0, -0.22, -0.975), v(0.0, 1.0, 0.0), [7.6, 3.1], [0.55, 0.22, 0.48], 4.0),
        (v(0.2, 1.95, -5.4), v(0.0, -0.36, 0.93), v(0.0, 1.0, 0.0), [7.2, 3.1], [0.60, 0.34, 0.42], 4.6),
    ]
    .into_iter()
    .map(|(c, aim, bright, size, core, radiance)| {
        let n = aim.normalize();
        let up = (bright - n * bright.dot(n)).normalize();
        let side = up.cross(n);
        let (hu, hv) = (size[0] * 0.5 * core[0], size[1] * 0.5 * core[1]);
        (c + up * (core[2] * size[1] * 0.5), side * hu, up * hv, n, radiance * hu * hv)
    })
    .collect()
}
fn hash(mut x: u32) -> f32 {
    x = (x ^ 61) ^ (x >> 16);
    x = x.wrapping_mul(9);
    x ^= x >> 4;
    x = x.wrapping_mul(0x27d4_eb2d);
    (x ^ (x >> 15)) as f32 / u32::MAX as f32
}

/// Shadow rays from one colour of a checkerboard at half resolution, mirror rays from the other, every `sparse`th tile.
fn rays(w: &Posed, pose: &[Mat4], cam: &cameras::Camera, sparse: u32) -> [Vec<Ray>; 2] {
    let (eye, target) = (Vec3::from(cam.eye), Vec3::from(cam.target));
    let f = (target - eye).normalize();
    let r = f.cross(Vec3::Y).normalize();
    let u = r.cross(f);
    let tan = (cam.fov_y_deg.to_radians() * 0.5).tan();
    let lamps = lamps();
    let tiles: Vec<(u32, u32)> = (0..67).flat_map(|y| (0..120).map(move |x| (x, y))).filter(|(x, y)| (x + y * 3) % sparse == 0).collect();
    let ray = |x: u32, y: u32, out: &mut [Vec<Ray>; 2]| {
        let q = [((x as f32 + 0.5) / 960.0 * 2.0 - 1.0) * tan * 16.0 / 9.0, (1.0 - (y as f32 + 0.5) / 540.0 * 2.0) * tan];
        let d = (f + r * q[0] + u * q[1]).normalize();
        let Some(h) = w.trace(eye, d, 1e9, false, &mut Steps::default()) else { return };
        let p = eye + d * h.t;
        if p.y <= 0.0 {
            return;
        }
        let t = w.w.car.at(h.id);
        let normals = pose[t[0].part().0 as usize].inverse().transpose();
        let mut ng = normals.transform_vector3((t[1].pos() - t[0].pos()).cross(t[2].pos() - t[0].pos())).normalize_or(Vec3::Y);
        let mut n = normals.transform_vector3(t[0].n() * (1.0 - h.u - h.v) + t[1].n() * h.u + t[2].n() * h.v).normalize_or(Vec3::Y);
        if ng.dot(d) > 0.0 {
            ng = -ng;
        }
        if n.dot(d) > 0.0 {
            n = -n;
        }
        let from = p + ng * 6e-5;
        if (x + y) % 2 == 1 {
            let m = d - n * (2.0 * n.dot(d));
            if m.dot(ng) > 0.0 {
                out[1].push((from, m, 12.0));
            }
            return;
        }
        let seed = x + y * 960;
        let (mut left, mut total, mut pick) = (hash(seed), 0.0, None);
        for lamp in &lamps {
            let to = lamp.0 - p;
            let to_lamp = to.normalize();
            let weight = lamp.4 * (-to_lamp.dot(lamp.3)).max(0.0) * n.dot(to_lamp).max(0.0) / to.length_squared();
            if weight <= 0.0 {
                continue;
            }
            total += weight;
            let share = weight / total;
            if left < share {
                pick = Some(lamp);
                left /= share;
            } else {
                left = (left - share) / (1.0 - share).max(1e-6);
            }
        }
        let Some((c, su, sv, ..)) = pick else { return };
        let to = *c + *su * (hash(seed + 7_000_003) * 2.0 - 1.0) + *sv * (hash(seed + 15_000_017) * 2.0 - 1.0) - p;
        if to.dot(ng) > 0.0 {
            out[0].push((from, to.normalize(), to.length()));
        }
    };
    let parts: Vec<[Vec<Ray>; 2]> = tiles
        .par_iter()
        .map(|&(tx, ty)| {
            let mut out = [vec![], vec![]];
            (0..64).for_each(|k| ray(tx * 8 + k % 8, ty * 8 + k / 8, &mut out));
            out
        })
        .collect();
    let mut all = [vec![], vec![]];
    for [a, b] in parts {
        all[0].extend(a);
        all[1].extend(b);
    }
    all
}

/// Turns, nodes, triangles and top nodes per ray, turns of groups of 32 in lockstep, and the hits.
fn count(w: &Posed, rays: &[Ray], any: bool) -> ([f32; 5], Vec<Option<Hit>>) {
    let parts: Vec<_> = rays
        .par_chunks(32)
        .map(|group| {
            let (mut sum, mut most) = ([0u32; 4], 0);
            let hits: Vec<_> = group
                .iter()
                .map(|&(o, d, t)| {
                    let mut s = Steps::default();
                    let hit = w.trace(o, d, t, any, &mut s);
                    sum.iter_mut().zip([s.turns, s.nodes, s.triangles, s.tops]).for_each(|(a, b)| *a += b);
                    most = most.max(s.turns);
                    hit
                })
                .collect();
            (sum, most, hits)
        })
        .collect();
    let mut mean = [0.0; 5];
    let mut hits = Vec::with_capacity(rays.len());
    let groups = parts.len() as f32;
    for (s, m, h) in parts {
        (0..4).for_each(|k| mean[k] += s[k] as f32 / rays.len() as f32);
        mean[4] += m as f32 / groups;
        hits.extend(h);
    }
    (mean, hits)
}

/// Rays whose answer differs. Shadow rays: blocked or not, and how many panes if not. Others: the distance.
fn differ(a: &[Option<Hit>], b: &[Option<Hit>], any: bool) -> usize {
    let same = |a: &Option<Hit>, b: &Option<Hit>| match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) if any => (a.id == u32::MAX) == (b.id == u32::MAX) && (a.id != u32::MAX || a.u == b.u),
        (Some(a), Some(b)) => a.id == b.id || a.t == b.t,
        _ => false,
    };
    a.iter().zip(b).filter(|(a, b)| !same(a, b)).count()
}

fn save(path: String, w: &[u32]) {
    std::fs::write(path, bytemuck::cast_slice(w)).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = |name: &str, usual: &str| std::env::var(name).unwrap_or(usual.into());
    rayon::ThreadPoolBuilder::new().num_threads(env("THREADS", "3").parse().unwrap()).build_global().unwrap();
    let car = load(&args[0]);
    let sparse = env("SPARSE", "4").parse().unwrap();
    let views: Vec<_> = env("CAMS", "cam_front_34,cam_cockpit")
        .split(',')
        .map(|name| {
            let cam = cameras::by_name(name).unwrap();
            let steer = env("STEER", "0").parse().unwrap();
            let control = ControlState { door: [cam.doors; 2], engine_deck: [cam.deck], steer: [steer], ..Default::default() };
            let mut pose = rest_pose();
            compute_pose(&control, &AudioStateSnapshot::default(), &mut pose);
            (cam, pose)
        })
        .collect();
    let now = world(&car, &car.trees, 128);
    let mut base: Vec<([Vec<Ray>; 2], [[f32; 5]; 2], [Vec<Option<Hit>>; 2])> = vec![];
    for (cam, pose) in &views {
        let w = Posed::new(&now, &pose[..]);
        let bundle = rays(&w, &pose[..], cam, sparse);
        let [(a, x), (b, y)] = [0, 1].map(|k| count(&w, &bundle[k], k == 0));
        println!("{} today: turns, boxes, triangles, tops per ray, turns of 32 | shadow {:.1?} of {} rays | mirror {:.1?} of {}", cam.name, a, bundle[0].len(), b, bundle[1].len());
        base.push((bundle, [a, b], [x, y]));
    }
    println!("today: {} nodes, {} records", now.nodes.len() / NODE, now.records.len());
    for text in args[1].split(',') {
        let v = variant(text);
        let (list, times) = trees(&car, &v);
        let w = world(&car, &list, v.pieces);
        let seconds: f32 = times.iter().map(|t| t.0).sum();
        let done: usize = times.iter().map(|t| t.1).sum();
        println!(
            "{:<14} {seconds:>5.1} s for {:>2} trees of {:.2} M triangles, longest {:.1} s; {:.0} MB of nodes, {:.0} MB of records",
            v.name, times.len(), done as f32 / 1e6, times.iter().map(|t| t.0).fold(0.0, f32::max), w.nodes.len() as f32 * 4e-6, w.records.len() as f32 * 48e-6
        );
        if env("EACH", "") != "" {
            times.iter().for_each(|t| println!("      {:>8} {:>5.2} s  {}", t.1, t.0, t.2.info().0));
        }
        for ((cam, pose), (bundle, before, hits)) in views.iter().zip(&base) {
            let p = Posed::new(&w, &pose[..]);
            let line = [0, 1].map(|k| {
                let (m, h) = count(&p, &bundle[k], k == 0);
                let share = |i: usize| (m[i] / before[k][i] - 1.0) * 100.0;
                format!("turns {:>5.1} % boxes {:>5.1} % triangles {:>5.1} % of 32: {:>5.1} % other hits {}", share(0), share(1), share(2), share(4), differ(&hits[k], &h, k == 0))
            });
            println!("    {:<13} shadow {} | mirror {}", cam.name, line[0], line[1]);
            if let Some(out) = args.get(2) {
                let [top, instances] = p.words();
                save(format!("{out}/{}__{}_tlas.bin", cam.name, v.name), &top);
                save(format!("{out}/{}__{}_instances.bin", cam.name, v.name), &instances);
            }
        }
        if let Some(out) = args.get(2) {
            save(format!("{out}/{}_nodes.bin", v.name), &w.nodes);
            save(format!("{out}/{}_triangles.bin", v.name), bytemuck::cast_slice(&w.records));
        }
    }
}
