//! Smooth panels between designed curves, from a named control cage.
//!
//! Cages are written as small text programs (see `Cage::parse`):
//!   v NAME x y z         on-surface point, metres (met exactly on curves, softly inside panels)
//!   f GROUP a b c d ...  face; the winding is fixed up automatically
//!   c R a b c ...        crease chain with fillet radius R in millimetres
//!   t R a                the fillets of all creases at a have radius R there and run evenly to their own at the next point
//!   m a ...              the crease that ends at a, inside a panel, melts into it: over its last 0.25 m it follows the panel
//!                        more and more, instead of the panel following it
//!   g W a b c ...        shutline chain, W millimetres wide
//!   s W a b c ...        glass seal chain, W millimetres wide
//!   l W GROUP a b        the shutline a b is W millimetres wider at a, on the side of GROUP, and filled with rubber
//!   k a b ...            force curve corners; `r a b ...` force smooth crease curves
//!   n a b ...            points that keep their place: corners of soft shutlines while the net around them relaxes, and
//!                        the points of a tight bend, which evening out the curve would spread
//!   w W a b ...          points inside panels pull W times as hard as usual; 0: they only divide the panel
//!   h GROUP              faces of this group are holes: they shape the surface, then vanish
//!   z W GROUP            untagged borders of this group are glass seals, W millimetres wide
//!   e GROUP ...          untagged borders of these groups are shutlines on a sharp edge
//!   j R GROUP ...        untagged borders of these groups are plain creases, no gap
//! Points may be used before they are defined. Different groups meeting on an untagged edge get a default shutline,
//! which is a clean curve that the surface flows through.
use super::edges::{key, Edges};
use super::fair::{fair, melting, regrip, Plate, Shift, HOLD};
use glam::{Vec2, Vec3, Vec4};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use svj_core::dims::PANEL_GAP;

#[derive(Default, Clone)]
pub struct Fx(u64);
impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(b as u64);
        }
    }
    fn write_u32(&mut self, i: u32) {
        self.write_u64(i as u64);
    }
    fn write_u64(&mut self, i: u64) {
        self.0 = (self.0.rotate_left(5) ^ i).wrapping_mul(0x517cc1b727220a95);
    }
}
pub type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Crease,
    Gap,
    Seal,
}
/// `size`: fillet radius or full gap width, metres.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tag {
    pub kind: Kind,
    pub size: f32,
    pub sharp: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rule {
    Smooth,
    Crease(u32, u32),
    Corner,
}

pub type Key = (u32, u32);

pub struct Cage {
    pub names: HashMap<String, u32>,
    pub label: Vec<String>,
    pub p: Vec<Vec3>,
    pub faces: Vec<(Vec<u32>, u16)>,
    pub tags: FxMap<Key, Tag>,
    pub groups: Vec<String>,
    pub holes: Vec<bool>,
    /// Holes cut out of a panel: the outline follows it instead of being a sharp edge.
    pub flush: Vec<bool>,
    lean: FxMap<u32, (u16, f32)>,
    /// Fillet radius of the creases at a point, where it differs from that of their tag.
    fillet: FxMap<u32, f32>,
    melt: Vec<u32>,
    force: FxMap<u32, bool>,
    nailed: Vec<u32>,
    weight: Vec<(u32, f64)>,
    /// The mirror image of each point; itself where it has none.
    twin: Vec<u32>,
    glass: Vec<(String, f32)>,
    joined: Vec<(String, f32)>,
    edged: Vec<String>,
}

/// Curves through a crease vertex stay smooth up to this turn, unless forced.
const MAX_SMOOTH_TURN_COS: f32 = 0.77;

impl Cage {
    /// `mirror`: also build the -X half, welded at x = 0. Mirrored groups are named `GROUP'`.
    pub fn parse(src: &[&str], mirror: bool) -> Cage {
        let mut c = Cage {
            names: HashMap::new(),
            label: vec![],
            p: vec![],
            faces: vec![],
            tags: FxMap::default(),
            groups: vec![],
            holes: vec![],
            flush: vec![],
            lean: FxMap::default(),
            fillet: FxMap::default(),
            melt: vec![],
            force: FxMap::default(),
            nailed: vec![],
            weight: vec![],
            twin: vec![],
            glass: vec![],
            joined: vec![],
            edged: vec![],
        };
        let (mut hole_names, mut flush_names) = (vec![], vec![]);
        let lines = || src.iter().flat_map(|s| s.lines()).map(|l| l.split('#').next().unwrap());
        for line in lines().filter(|l| l.starts_with("v ")) {
            let w: Vec<&str> = line.split_whitespace().collect();
            let q: Vec<f32> = w[2..5].iter().map(|s| s.parse().unwrap_or_else(|_| panic!("{line}: number"))).collect();
            let old = c.names.insert(w[1].into(), c.p.len() as u32);
            assert!(old.is_none(), "{} defined twice", w[1]);
            c.label.push(w[1].into());
            c.p.push(Vec3::from_slice(&q));
        }
        for line in lines() {
            let mut w = line.split_whitespace();
            let Some(op) = w.next() else { continue };
            let rest: Vec<&str> = w.collect();
            let ids = |c: &Cage, names: &[&str]| -> Vec<u32> {
                names.iter().map(|n| *c.names.get(*n).unwrap_or_else(|| panic!("{line}: unknown point {n}"))).collect()
            };
            match op {
                "v" => {}
                "f" => {
                    let g = c.group(rest[0]);
                    let v = ids(&c, &rest[1..]);
                    assert!(v.len() >= 3, "{line}: face needs three points");
                    c.faces.push((v, g));
                }
                "c" | "g" | "s" => {
                    let size: f32 = rest[0].parse::<f32>().unwrap() * 1e-3;
                    let v = ids(&c, &rest[1..]);
                    for e in v.windows(2) {
                        let old = c.tags.get(&key(e[0], e[1])).copied();
                        let was_sharp = old.is_some_and(|t| t.sharp);
                        let tag = match (op, old) {
                            // A crease on a shutline only sharpens it.
                            ("c", Some(o)) if o.kind != Kind::Crease => Tag { sharp: true, ..o },
                            ("c", _) => Tag { kind: Kind::Crease, size, sharp: true },
                            ("g", _) => Tag { kind: Kind::Gap, size, sharp: was_sharp },
                            _ => Tag { kind: Kind::Seal, size, sharp: true },
                        };
                        c.tags.insert(key(e[0], e[1]), tag);
                    }
                }
                "k" | "r" => {
                    for i in ids(&c, &rest) {
                        c.force.insert(i, op == "k");
                    }
                }
                "l" => {
                    let (width, group, v) = (rest[0].parse::<f32>().unwrap() * 1e-3, c.group(rest[1]), ids(&c, &rest[2..4]));
                    c.lean.extend([(v[0], (group, width)), (v[1], (group, 0.0))]);
                }
                "t" => {
                    let a = ids(&c, &rest[1..2])[0];
                    c.fillet.insert(a, rest[0].parse::<f32>().unwrap() * 1e-3);
                }
                "m" => c.melt.extend(ids(&c, &rest)),
                "n" => c.nailed.extend(ids(&c, &rest)),
                "w" => c.weight.extend(ids(&c, &rest[1..]).into_iter().map(|i| (i, rest[0].parse::<f64>().unwrap()))),
                "h" => {
                    hole_names.push(rest[0].to_string());
                    if rest.get(1) == Some(&"flush") {
                        flush_names.push(rest[0].to_string());
                    }
                }
                "z" => c.glass.push((rest[1].into(), rest[0].parse::<f32>().unwrap() * 1e-3)),
                "e" => c.edged.extend(rest.iter().map(|g| g.to_string())),
                "j" => c.joined.extend(rest[1..].iter().map(|g| (g.to_string(), rest[0].parse::<f32>().unwrap() * 1e-3))),
                _ => panic!("{line}: unknown op"),
            }
        }
        c.twin = (0..c.p.len() as u32).collect();
        if mirror {
            c.mirror();
        }
        let among = |l: &[String]| -> Vec<bool> { c.groups.iter().map(|g| l.iter().any(|h| h == g.trim_end_matches('\''))).collect() };
        (c.holes, c.flush) = (among(&hole_names), among(&flush_names));
        c.orient();
        c.default_gaps();
        c
    }

    fn group(&mut self, name: &str) -> u16 {
        let i = self.groups.iter().position(|g| g == name).unwrap_or_else(|| {
            self.groups.push(name.into());
            self.groups.len() - 1
        });
        i as u16
    }

    fn mirror(&mut self) {
        let n = self.p.len();
        let map: Vec<u32> = (0..n)
            .map(|i| {
                if self.p[i].x.abs() < 1e-6 {
                    return i as u32;
                }
                self.p.push(self.p[i] * Vec3::new(-1.0, 1.0, 1.0));
                self.label.push(format!("{}'", self.label[i]));
                self.p.len() as u32 - 1
            })
            .collect();
        let gmap: Vec<u16> = (0..self.groups.len())
            .map(|g| {
                // Panels that cross the centreline stay one group.
                let central = self.faces.iter().any(|f| f.1 == g as u16 && f.0.iter().filter(|&&v| map[v as usize] == v).count() >= 2);
                if central {
                    g as u16
                } else {
                    let name = format!("{}'", self.groups[g]);
                    self.group(&name)
                }
            })
            .collect();
        for i in 0..self.faces.len() {
            let (f, g) = self.faces[i].clone();
            self.faces.push((f.iter().rev().map(|&v| map[v as usize]).collect(), gmap[g as usize]));
        }
        self.twin = map.clone();
        self.twin.resize(self.p.len(), 0);
        (0..n).for_each(|i| self.twin[map[i] as usize] = i as u32);
        for (k, t) in self.tags.clone() {
            self.tags.insert(key(map[k.0 as usize], map[k.1 as usize]), t);
        }
        for list in [&mut self.nailed, &mut self.melt] {
            list.extend(list.clone().iter().map(|&i| map[i as usize]));
        }
        self.weight.extend(self.weight.clone().iter().map(|&(i, w)| (map[i as usize], w)));
        for (k, r) in self.fillet.clone() {
            self.fillet.insert(map[k as usize], r);
        }
        for (k, (g, w)) in self.lean.clone() {
            self.lean.insert(map[k as usize], (gmap[g as usize], w));
        }
        for (k, t) in self.force.clone() {
            self.force.insert(map[k as usize], t);
        }
    }

    fn edges(&self) -> FxMap<Key, Vec<(usize, bool)>> {
        let mut m: FxMap<Key, Vec<(usize, bool)>> = FxMap::default();
        for (fi, (f, _)) in self.faces.iter().enumerate() {
            for i in 0..f.len() {
                let (a, b) = (f[i], f[(i + 1) % f.len()]);
                m.entry(key(a, b)).or_default().push((fi, a < b));
            }
        }
        for (k, v) in &m {
            let names = || v.iter().map(|f| format!("[{}]", self.faces[f.0].0.iter().map(|&i| self.label[i as usize].as_str()).collect::<Vec<_>>().join(" "))).collect::<String>();
            assert!(v.len() <= 2, "edge {}-{} is shared by {} faces: {}", self.label[k.0 as usize], self.label[k.1 as usize], v.len(), names());
        }
        m
    }

    /// Make windings consistent, facing away from the inside: the car's axis for open shells,
    /// the enclosed volume for closed solids.
    fn orient(&mut self) {
        let edges = self.edges();
        for k in self.tags.keys() {
            assert!(edges.contains_key(k), "tagged edge {}-{} does not exist", self.label[k.0 as usize], self.label[k.1 as usize]);
        }
        let mut nb = vec![vec![]; self.faces.len()];
        for v in edges.values().filter(|v| v.len() == 2) {
            let same = v[0].1 == v[1].1;
            nb[v[0].0].push((v[1].0, same));
            nb[v[1].0].push((v[0].0, same));
        }
        let closed = edges.values().all(|v| v.len() == 2);
        let mut flip = vec![None; self.faces.len()];
        for seed in 0..self.faces.len() {
            if flip[seed].is_some() {
                continue;
            }
            flip[seed] = Some(false);
            let (mut stack, mut comp) = (vec![seed], vec![]);
            while let Some(f) = stack.pop() {
                comp.push(f);
                for &(g, same) in &nb[f] {
                    let want = flip[f].unwrap() ^ same;
                    match flip[g] {
                        None => {
                            flip[g] = Some(want);
                            stack.push(g);
                        }
                        Some(x) => assert_eq!(x, want, "cage is not orientable"),
                    }
                }
            }
            let mut score = 0.0;
            for &f in &comp {
                let v = &self.faces[f].0;
                let q = |i: usize| self.p[v[i] as usize];
                let n: Vec3 = (1..v.len() - 1).map(|i| (q(i) - q(0)).cross(q(i + 1) - q(0))).sum();
                let c = v.iter().map(|&i| self.p[i as usize]).sum::<Vec3>() / v.len() as f32;
                let out = if closed { c } else { c - Vec3::new(0.0, 0.45, c.z.clamp(-1.2, 1.2)) };
                score += if flip[f].unwrap() { -n.dot(out) } else { n.dot(out) };
            }
            if score < 0.0 {
                for &f in &comp {
                    flip[f] = Some(!flip[f].unwrap());
                }
            }
        }
        for (f, fl) in self.faces.iter_mut().zip(flip) {
            if fl.unwrap() {
                f.0.reverse();
            }
        }
    }

    fn default_gaps(&mut self) {
        let edges = self.edges();
        for (k, v) in edges {
            if v.len() == 2 && self.faces[v[0].0].1 != self.faces[v[1].0].1 && !self.tags.contains_key(&k) {
                let of = |f: usize| self.groups[self.faces[f].1 as usize].trim_end_matches('\'');
                let (a, b) = (of(v[0].0), of(v[1].0));
                let find = |l: &[(String, f32)]| l.iter().find(|g| g.0 == a || g.0 == b).map(|g| g.1);
                let hole = v.iter().any(|f| self.holes[self.faces[f.0].1 as usize]);
                let edge = v.iter().any(|f| self.holes[self.faces[f.0].1 as usize] && !self.flush[self.faces[f.0].1 as usize]);
                let tag = if let (Some(size), false) = (find(&self.glass), hole) {
                    Tag { kind: Kind::Seal, size, sharp: true }
                } else if let (Some(size), false) = (find(&self.joined), hole) {
                    Tag { kind: Kind::Crease, size, sharp: true }
                } else {
                    Tag { kind: Kind::Gap, size: PANEL_GAP, sharp: edge || self.edged.iter().any(|g| g == a || g == b) }
                };
                self.tags.insert(k, tag);
            }
        }
    }

    /// Every tagged edge is a designed curve, sharp or not. Where several meet, sharp ones decide.
    fn rules(&self) -> Vec<Rule> {
        let mut nb: Vec<Vec<(u32, bool)>> = vec![vec![]; self.p.len()];
        for (k, v) in self.edges() {
            let tag = self.tags.get(&k);
            if v.len() == 1 || tag.is_some() {
                let sharp = v.len() == 1 || tag.unwrap().sharp;
                nb[k.0 as usize].push((k.1, sharp));
                nb[k.1 as usize].push((k.0, sharp));
            }
        }
        (0..self.p.len())
            .map(|i| {
                let only_sharp = nb[i].iter().filter(|e| e.1).count() >= 2;
                let n: Vec<u32> = nb[i].iter().filter(|e| e.1 || !only_sharp).map(|e| e.0).collect();
                if n.len() < 2 {
                    return Rule::Smooth;
                }
                let dir = |j: u32| (self.p[j as usize] - self.p[i]).normalize_or_zero();
                let mut best = (f32::MAX, 0, 0);
                for a in 0..n.len() {
                    for b in a + 1..n.len() {
                        let d = dir(n[a]).dot(dir(n[b]));
                        if d < best.0 {
                            best = (d, n[a], n[b]);
                        }
                    }
                }
                let smooth = match self.force.get(&(i as u32)) {
                    Some(corner) => !corner,
                    None => -best.0 > MAX_SMOOTH_TURN_COS,
                };
                if smooth { Rule::Crease(best.1, best.2) } else { Rule::Corner }
            })
            .collect()
    }

    /// Measured points carry a few millimetres of error, enough to make a highlight along a curve swing. This
    /// moves them so that curvature changes as slowly as it can along each curve, up to about `CURVE_SLACK`. Nailed points stay.
    fn fair_curves(&self, rules: &[Rule]) -> Vec<Vec3> {
        let n = self.p.len();
        let dist = |a: usize, b: u32| self.p[a].distance(self.p[b as usize]).max(1e-4);
        // Curvature at a vertex as a weighted sum of itself and its neighbours along the curve.
        let bend = |i: usize| match rules[i] {
            Rule::Crease(a, b) => {
                let (ha, hb) = (dist(i, a), dist(i, b));
                let k = 2.0 / (ha + hb);
                Some(([a, i as u32, b], [k / ha, -k / ha - k / hb, k / hb]))
            }
            _ => None,
        };
        // One row per curve edge: the change of curvature along it.
        let mut rows: Vec<[(u32, f32); 6]> = vec![];
        for i in 0..n {
            let Some((at, k)) = bend(i) else { continue };
            for j in [at[0], at[2]].into_iter().filter(|&j| j as usize > i) {
                let Some((bt, l)) = bend(j as usize).filter(|b| b.0.contains(&(i as u32))) else { continue };
                let w = 1.0 / dist(i, j).sqrt();
                rows.push([(at[0], k[0] * w), (at[1], k[1] * w), (at[2], k[2] * w), (bt[0], -l[0] * w), (bt[1], -l[1] * w), (bt[2], -l[2] * w)]);
            }
        }
        // Only points on such edges move. They keep their order, and with it every sum its last bit.
        let mut own: Vec<u32> = rows.iter().flatten().map(|r| r.0).collect();
        own.sort_unstable();
        own.dedup();
        rows.iter_mut().flatten().for_each(|r| r.0 = own.binary_search(&r.0).unwrap() as u32);
        let half_way = |i: usize| if let Rule::Crease(a, b) = rules[i] { CURVE_PULL * 0.5 * (dist(i, a) + dist(i, b)) } else { 0.0 };
        let free: Vec<bool> = own.iter().map(|&i| matches!(rules[i as usize], Rule::Crease(..)) && !self.nailed.contains(&i)).collect();
        let mut pull: Vec<f32> = own.iter().map(|&i| half_way(i as usize)).collect();
        // The fourth number is idle: it lets the processor take the others at once.
        type Row = [f32; 4];
        let bent = |x: &[Row], y: &mut Vec<Row>| {
            y.clear();
            y.resize(x.len(), [0.0; 4]);
            for r in &rows {
                let mut e = [0.0; 4];
                for &(v, w) in r {
                    let x = &x[v as usize];
                    (0..4).for_each(|c| e[c] += x[c] * w);
                }
                for &(v, w) in r {
                    let y = &mut y[v as usize];
                    (0..4).for_each(|c| y[c] += e[c] * w);
                }
            }
            y.iter_mut().zip(&free).filter(|f| !f.1).for_each(|(y, _)| *y = [0.0; 4]);
        };
        let dot = |a: &[Row], b: &[Row]| -> f64 { a.iter().zip(b).map(|(a, b)| a[0] as f64 * b[0] as f64 + a[1] as f64 * b[1] as f64 + a[2] as f64 * b[2] as f64).sum() };
        let mut diag = vec![1e-9f32; own.len()];
        rows.iter().flatten().for_each(|&(v, w)| diag[v as usize] += w * w);
        let start: Vec<Row> = own.iter().map(|&i| self.p[i as usize].extend(0.0).to_array()).collect();
        let mut x: Vec<Row> = vec![[0.0; 4]; own.len()];
        let mut q = vec![];
        for _ in 0..CURVE_ROUNDS {
            // Conjugate gradients on the displacement.
            x.fill([0.0; 4]);
            bent(&start, &mut q);
            let mut r: Vec<Row> = q.iter().map(|f| f.map(|f| -f)).collect();
            let weight: Vec<f32> = diag.iter().zip(&pull).map(|(d, p)| d + p).collect();
            let mut z: Vec<Row> = r.iter().zip(&weight).map(|(r, g)| r.map(|r| r / g)).collect();
            let mut d = z.clone();
            let mut rz = dot(&r, &d);
            for _ in 0..CURVE_STEPS {
                // Nothing left to correct: further steps would change nothing.
                if rz == 0.0 {
                    break;
                }
                bent(&d, &mut q);
                for ((q, d), p) in q.iter_mut().zip(&d).zip(&pull) {
                    (0..4).for_each(|c| q[c] += d[c] * p);
                }
                let step = (rz / dot(&d, &q).max(1e-30)) as f32;
                for (((x, r), d), q) in x.iter_mut().zip(&mut r).zip(&d).zip(&q) {
                    (0..4).for_each(|c| x[c] += d[c] * step);
                    (0..4).for_each(|c| r[c] -= q[c] * step);
                }
                for ((z, r), g) in z.iter_mut().zip(&r).zip(&weight) {
                    (0..4).for_each(|c| z[c] = r[c] / g);
                }
                let next = dot(&r, &z);
                let keep = (next / rz.max(1e-30)) as f32;
                rz = next;
                for (d, z) in d.iter_mut().zip(&z) {
                    (0..4).for_each(|c| d[c] = z[c] + d[c] * keep);
                }
            }
            for (p, &[x, y, z, _]) in pull.iter_mut().zip(&x) {
                *p *= (Vec3::new(x, y, z).length() / CURVE_SLACK).powi(2).max(1.0);
            }
        }
        let mut moved: Vec<Vec3> = self.p.iter().map(|p| *p + Vec3::ZERO).collect();
        for (&i, &[x, y, z, _]) in own.iter().zip(&x) {
            moved[i as usize] = self.p[i as usize] + Vec3::new(x, y, z);
        }
        moved
    }

    /// Designed curves are solved to pass through their authored points; fairing then places the
    /// panels between them.
    pub fn refine(&self, levels: usize) -> Vec<Fine> {
        let rules = self.rules();
        let aim = self.fair_curves(&rules);
        let mut p = aim.clone();
        let (faces, mirrored) = (self.faces.len(), self.twin.iter().enumerate().any(|(i, t)| i as u32 != *t));
        let topo = |p: &[Vec3]| Fine {
            p: p.to_vec(),
            rule: rules.clone(),
            faces: self.faces.iter().map(|(v, g)| Face { v: v[..].into(), group: *g, uv: [Vec2::ZERO; 4] }).collect(),
            tags: self.tags.clone(),
            lean: self.lean.clone(),
            fillet: self.fillet.clone(),
            melt: self.melt.clone(),
            sharp: vec![],
            parents: vec![],
            first_parent: vec![0],
            twin: self.twin.clone(),
            twin_face: (0..faces).map(|i| if mirrored { (i + faces / 2) % faces } else { i } as u32).collect(),
        };
        for _ in 0..FIT_STEPS {
            let lim = topo(&p).curve_limits();
            for i in (0..p.len()).filter(|&i| rules[i] != Rule::Smooth) {
                p[i] += (aim[i] - lim[i]) * FIT_GAIN;
            }
        }
        let mut out = vec![topo(&p)];
        let mut grip = vec![1.0; self.p.len()];
        self.weight.iter().for_each(|&(i, w)| grip[i as usize] = w);
        let mut flat = vec![];
        for l in 0..levels {
            let mut next = out[l].split(l > 0);
            if l + 1 > UV_LEVEL {
                next.average(&self.nailed);
            }
            if l + 1 == UV_LEVEL.min(levels) {
                let mut plates = stack(&out[1..], &next, &grip, 0.0);
                let mut shift = Shift::default();
                for round in 0.. {
                    let mut trial = next.clone();
                    fair(&mut trial, &aim, &plates, &mut shift);
                    if round == GRIP_ROUNDS || !regrip(&trial, &aim, &plates[l], &mut grip) {
                        next = trial;
                        break;
                    }
                    for (k, plate) in plates.iter_mut().enumerate() {
                        plate.set_grip(if k == l { &next } else { &out[k + 1] }, &grip, k + 1);
                    }
                }
            } else if l >= UV_LEVEL && l < FAIR_LEVEL {
                let plates = stack(&out[1..], &next, &grip, HOLD);
                fair(&mut next, &aim, &plates, &mut Shift::default());
            }
            if l + 1 == UV_LEVEL.min(levels) {
                flat = next.assign_uv();
            }
            out.push(next);
        }
        // Points drift within a flat panel on the finer levels; its texture is laid on the finished one.
        let (last, below) = (&mut out[levels], 2 * levels.saturating_sub(UV_LEVEL));
        for (i, f) in last.faces.iter_mut().enumerate() {
            if let Some(Some((u, v))) = flat.get(i >> below) {
                f.uv = f.v.quad().map(|i| last.p[i as usize]).map(|p| Vec2::new(p.dot(*u), p.dot(*v)));
            }
        }
        out
    }
}

/// One plate for each level, the coarsest first.
fn stack(coarse: &[Fine], last: &Fine, grip: &[f64], hold: f64) -> Vec<Plate> {
    let mut plates: Vec<Plate> = vec![];
    for (i, f) in coarse.iter().chain([last]).enumerate() {
        plates.push(Plate::new(f, grip, i + 1, hold, plates.last()));
    }
    plates
}

/// Lets the curves keep features longer than about 0.8 m; shorter ones are smoothed.
const CURVE_PULL: f32 = 2.0e5;
/// Metres.
const CURVE_SLACK: f32 = 0.004;
const CURVE_ROUNDS: usize = 5;
const CURVE_STEPS: usize = 200;
const FIT_STEPS: usize = 14;
const FIT_GAIN: f32 = 0.9;
const GRIP_ROUNDS: usize = 4;
/// Evens out the drift of shutlines over some √DRIFT_ROUNDS points.
const DRIFT_ROUNDS: usize = 60;
/// Fairing starts on this level. UVs are laid out here and interpolated linearly below it.
const UV_LEVEL: usize = 2;
/// Fairing stops here: the faces are small enough for plain Catmull-Clark subdivision to finish the job.
const FAIR_LEVEL: usize = 3;
/// A panel whose faces all turn less than this (cosine) from its mean plane is flat for the texture: 3.5 % of stretch at most.
const CHART_FLAT: f32 = 0.965;
/// Cosine of the fold where the texture is cut instead of being bent round.
const CHART_FOLD: f32 = 0.65;

/// The corners of a face: four in all nets but the cage.
#[derive(Clone)]
pub struct Corners {
    four: [u32; 4],
    other: Option<Box<[u32]>>,
}

impl From<&[u32]> for Corners {
    fn from(v: &[u32]) -> Corners {
        match <[u32; 4]>::try_from(v) {
            Ok(four) => Corners { four, other: None },
            _ => Corners { four: [0; 4], other: Some(v.into()) },
        }
    }
}

impl std::ops::Deref for Corners {
    type Target = [u32];
    #[inline(always)]
    fn deref(&self) -> &[u32] {
        self.other.as_deref().unwrap_or(&self.four)
    }
}

impl Corners {
    /// Of a face that has four.
    #[inline(always)]
    pub fn quad(&self) -> [u32; 4] {
        self.four
    }
}

#[derive(Clone)]
pub struct Face {
    pub v: Corners,
    pub group: u16,
    /// Zero as long as the texture is not laid.
    pub uv: [Vec2; 4],
}

#[derive(Clone)]
pub struct Fine {
    pub p: Vec<Vec3>,
    pub rule: Vec<Rule>,
    pub faces: Vec<Face>,
    pub tags: FxMap<Key, Tag>,
    /// How much wider the shutline through a vertex is, and on the side of which group.
    pub lean: FxMap<u32, (u16, f32)>,
    /// Fillet radius of the creases at a point, where it differs from that of their tag.
    pub fillet: FxMap<u32, f32>,
    /// Ends of the creases that melt into their panel.
    pub melt: Vec<u32>,
    /// Sharp edges and rims at each vertex; unknown in the cage.
    pub sharp: Vec<u8>,
    /// The vertices of the coarser level each vertex is the average of, one list behind the other, and where each begins.
    parents: Vec<u32>,
    first_parent: Vec<u32>,
    /// The mirror image of each vertex and of each face; itself where it has none.
    pub twin: Vec<u32>,
    pub twin_face: Vec<u32>,
}

impl Fine {
    /// The vertices of the coarser level that `v` is the average of.
    pub fn parents(&self, v: u32) -> &[u32] {
        &self.parents[self.first_parent[v as usize] as usize..self.first_parent[v as usize + 1] as usize]
    }

    /// Turns the split of an already fair surface into a Catmull-Clark step. Shutlines that the surface flows
    /// through drift with it, evenly along their length, or they would jog where the faces beside them change
    /// width. Creases stay, but where such a shutline crosses one, the crossing slides along the crease.
    fn average(&mut self, nailed: &[u32]) {
        let mut sum = vec![(Vec3::ZERO, 0.0); self.p.len()];
        let mut normal = vec![Vec3::ZERO; self.p.len()];
        for f in &self.faces {
            let p = |i: usize| self.p[f.v[i] as usize];
            let (mean, n) = ((p(0) + p(1) + p(2) + p(3)) / 4.0, (p(2) - p(0)).cross(p(3) - p(1)));
            for v in f.v.quad() {
                sum[v as usize].0 += mean;
                sum[v as usize].1 += 1.0;
                normal[v as usize] += n;
            }
        }
        let sharp = &self.sharp;
        let mut step: Vec<Vec3> = (0..self.p.len()).map(|i| if sharp[i] < 2 { sum[i].0 / sum[i].1 - self.p[i] } else { Vec3::ZERO }).collect();
        for (i, share) in melting(self, sharp) {
            let i = i as usize;
            step[i] = (sum[i].0 / sum[i].1 - self.p[i]) * share as f32;
        }
        // Points inside a panel next to a corner of its edge keep their spacing: where that is wider than a straight
        // angle, the average would pull them through it.
        let corner = |i: u32| sharp[i as usize] > 2 || sharp[i as usize] == 2 && self.rule[i as usize] == Rule::Corner;
        let beside = self.faces.iter().flat_map(|f| (0..4).filter(|&i| corner(f.v[i])).flat_map(|i| [f.v[(i + 1) % 4], f.v[(i + 3) % 4]]));
        let beside = beside.filter(|&i| self.rule[i as usize] == Rule::Smooth);
        for i in beside.chain(nailed.iter().copied()) {
            step[i as usize] = step[i as usize].project_onto(normal[i as usize]);
        }

        let mut lines: FxMap<u32, [Vec<u32>; 2]> = FxMap::default();
        for (k, t) in &self.tags {
            for (v, to) in [(k.0, k.1), (k.1, k.0)] {
                lines.entry(v).or_default()[t.sharp as usize].push(to);
            }
        }
        // Direction in which each point of a shutline may still give way, and whether it does so across the
        // line, in the surface, or along the crease it crosses.
        let mut slides: Vec<(usize, [usize; 2], Vec3)> = vec![];
        for (&v, [soft, crease]) in &lines {
            let (i, &[a, b]) = (v as usize, &soft[..]) else { continue };
            let ends = [a as usize, b as usize];
            let along = |a: u32, b: u32| self.p[b as usize] - self.p[a as usize];
            match crease[..] {
                [] if !nailed.contains(&v) => slides.push((i, ends, normal[i].cross(along(a, b)).normalize_or_zero())),
                [a, b] => slides.push((i, ends, along(a, b).normalize_or_zero())),
                _ => {}
            }
        }
        for _ in 0..DRIFT_ROUNDS {
            let last = step.clone();
            for &(i, [a, b], side) in &slides {
                step[i] += side * ((last[a] + last[b]) * 0.5 - last[i]).dot(side);
            }
        }
        self.p.iter_mut().zip(step).for_each(|(p, d)| *p += d);
    }

    /// Curves subdivide as cubic B-splines; panels only get denser, which cannot fold however uneven
    /// the cage is. Fairing then gives them their shape.
    /// With `fade`, creases that end inside a panel, not at a shutline or a rim, draw back, unless they melt into it anyway.
    fn split(&self, fade: bool) -> Fine {
        let nv = self.p.len();
        let mut lines = vec![0; nv];
        for k in self.tags.keys() {
            lines[k.0 as usize] += 1;
            lines[k.1 as usize] += 1;
        }
        let mut p = self.p.clone();
        let mut parents: Vec<u32> = (0..nv as u32).collect();
        let mut first_parent: Vec<u32> = (0..=nv as u32).collect();
        let centre: Vec<Vec3> = self.faces.iter().map(|f| f.v.iter().map(|&i| self.p[i as usize]).sum::<Vec3>() / f.v.len() as f32).collect();
        let (edges, order) = Edges::new(nv, self.faces.iter().map(|f| &f.v[..])).sorted();
        let mut faces_at = vec![0; edges.keys.len()];
        edges.sides.iter().for_each(|&e| faces_at[e as usize] += 1);
        for (k, _) in edges.keys.iter().zip(&faces_at).filter(|e| *e.1 == 1 && !self.tags.contains_key(e.0)) {
            lines[k.0 as usize] += 1;
            lines[k.1 as usize] += 1;
        }
        let mut rule = self.rule.clone();
        let mut tags = FxMap::default();
        let mut lean = self.lean.clone();
        let mut fillet = self.fillet.clone();
        // The new vertex on each edge.
        let mut eid = vec![0; edges.keys.len()];
        let on = |eid: &[u32], a: u32, b: u32| eid[edges.find(key(a, b)).unwrap()];
        let mut sharps = vec![0; nv + edges.keys.len() + self.faces.len()];
        // An edge that meets a curve from the side ends on the curve itself, not on its control point.
        let limit = self.curve_limits();
        let end = |v: u32, other: u32| match self.rule[v as usize] {
            Rule::Crease(a, b) if a != other && b != other => limit[v as usize],
            _ => self.p[v as usize],
        };
        for e in order {
            let (k, n) = (edges.keys[e as usize], faces_at[e as usize]);
            let (a, b) = (end(k.0, k.1), end(k.1, k.0));
            let mid = (a + b) * 0.5;
            let tag = self.tags.get(&k);
            let sharp = n == 1 || tag.is_some();
            let id = p.len() as u32;
            p.push(mid);
            parents.extend([k.0, k.1]);
            first_parent.push(parents.len() as u32);
            rule.push(if sharp { Rule::Crease(k.0, k.1) } else { Rule::Smooth });
            eid[e as usize] = id;
            if let (Some(Tag { kind: Kind::Gap, .. }), Some(a), Some(b)) = (tag, self.lean.get(&k.0), self.lean.get(&k.1)) {
                lean.insert(id, (a.0, (a.1 + b.1) * 0.5));
            }
            if let Some(t) = tag.filter(|t| t.kind == Kind::Crease && [k.0, k.1].iter().any(|v| self.fillet.contains_key(v))) {
                let at = |v: u32| self.fillet.get(&v).copied().unwrap_or(t.size);
                fillet.insert(id, (at(k.0) + at(k.1)) * 0.5);
            }
            for v in [k.0, k.1] {
                let tag = tag.filter(|t| !(fade && t.kind == Kind::Crease && lines[v as usize] == 1 && !self.melt.contains(&v)));
                if let Some(t) = tag {
                    tags.insert(key(v, id), *t);
                }
                if n == 1 || tag.is_some_and(|t| t.sharp) {
                    sharps[v as usize] += 1;
                    sharps[id as usize] += 1;
                }
            }
        }
        let fbase = p.len() as u32;
        p.extend(&centre);
        for f in &self.faces {
            parents.extend(&f.v[..]);
            first_parent.push(parents.len() as u32);
        }
        rule.resize(p.len(), Rule::Smooth);
        for i in 0..nv {
            let q = self.p[i];
            if let Rule::Crease(a, b) = self.rule[i] {
                p[i] = q * 0.75 + (self.p[a as usize] + self.p[b as usize]) * 0.125;
                rule[i] = Rule::Crease(on(&eid, i as u32, a), on(&eid, i as u32, b));
            }
        }
        let mut faces = Vec::with_capacity(self.faces.len() * 4);
        let mut sides = &edges.sides[..];
        for (fi, f) in self.faces.iter().enumerate() {
            let n = f.v.len();
            let (own, rest) = sides.split_at(n);
            sides = rest;
            let e = |i: usize| eid[own[i % n] as usize];
            for i in 0..n {
                let uv = if n == 4 {
                    let (a, b, d) = (f.uv[i], f.uv[(i + 1) % n], f.uv[(i + n - 1) % n]);
                    [a, (a + b) * 0.5, f.uv.iter().sum::<Vec2>() / n as f32, (a + d) * 0.5]
                } else {
                    [Vec2::ZERO; 4]
                };
                faces.push(Face { v: [f.v[i], e(i), fbase + fi as u32, e(i + n - 1)][..].into(), group: f.group, uv });
            }
        }
        let mut first: Vec<u32> = vec![0];
        first.extend(self.faces.iter().scan(0, |at, f| {
            *at += f.v.len() as u32;
            Some(*at)
        }));
        let mut twin = self.twin.clone();
        twin.resize(p.len(), 0);
        for (k, &id) in edges.keys.iter().zip(&eid) {
            twin[id as usize] = on(&eid, self.twin[k.0 as usize], self.twin[k.1 as usize]);
        }
        let mut twin_face = Vec::with_capacity(faces.len());
        for (fi, f) in self.faces.iter().enumerate() {
            let other = self.twin_face[fi];
            twin[fbase as usize + fi] = fbase + other;
            let corner = |v: u32| self.faces[other as usize].v.iter().position(|&x| x == self.twin[v as usize]).unwrap() as u32;
            twin_face.extend(f.v.iter().map(|&v| first[other as usize] + corner(v)));
        }
        // New crease vertices refer to the two halves of their own edge, already in the new numbering.
        Fine { p, rule, faces, tags, lean, fillet, melt: self.melt.clone(), sharp: sharps, parents, first_parent, twin, twin_face }
    }

    /// Where the curves end up in the limit.
    fn curve_limits(&self) -> Vec<Vec3> {
        let p = |i: u32| self.p[i as usize];
        (0..self.p.len())
            .map(|i| match self.rule[i] {
                Rule::Crease(a, b) => (self.p[i] * 4.0 + p(a) + p(b)) / 6.0,
                _ => self.p[i],
            })
            .collect()
    }

    /// Pieces that unfold on their own: groups, cut again along creases too sharp to flatten.
    fn charts(&self) -> Vec<Vec<usize>> {
        let normal = |f: usize| {
            let q = |i: usize| self.p[self.faces[f].v[i] as usize];
            (q(2) - q(0)).cross(q(3) - q(1)).normalize_or_zero()
        };
        let edges = Edges::new(self.p.len(), self.faces.iter().map(|f| &f.v[..]));
        let mut beside = vec![[u32::MAX; 2]; edges.keys.len()];
        for (side, &e) in edges.sides.iter().enumerate() {
            let two = &mut beside[e as usize];
            two[(two[0] != u32::MAX) as usize] = side as u32 / 4;
        }
        let mut done = vec![false; self.faces.len()];
        let mut charts = vec![];
        for seed in 0..self.faces.len() {
            if std::mem::replace(&mut done[seed], true) {
                continue;
            }
            let (mut chart, mut next) = (vec![seed], 0);
            while next < chart.len() {
                let f = chart[next];
                next += 1;
                for i in 0..4 {
                    let e = edges.sides[f * 4 + i] as usize;
                    for g in beside[e].into_iter().filter(|&g| g != u32::MAX).map(|g| g as usize) {
                        if done[g] || self.faces[g].group != self.faces[f].group {
                            continue;
                        }
                        let sharp = self.tags.get(&edges.keys[e]).is_some_and(|t| t.sharp);
                        if !(sharp && normal(f).dot(normal(g)) < CHART_FOLD) {
                            done[g] = true;
                            chart.push(g);
                        }
                    }
                }
            }
            charts.push(chart);
        }
        charts
    }

    /// Unfold each chart into metres: project on its mean plane with u along the panel, then relax
    /// edge lengths and diagonals. Returns the plane's axes for each face of a flat chart.
    fn assign_uv(&mut self) -> Vec<Option<(Vec3, Vec3)>> {
        let mut flat = vec![None; self.faces.len()];
        let mut springs = Springs::default();
        let charts = self.charts();
        // Where each vertex lies in the chart at hand, and which chart that was.
        let mut local = vec![(0, usize::MAX); self.p.len()];
        let mut laid: Vec<[u32; 4]> = vec![[0; 4]; self.faces.len()];
        for (chart, faces) in charts.iter().enumerate() {
            let begin = springs.uv.len();
            let mut verts = vec![];
            let mut n = Vec3::ZERO;
            for &fi in faces {
                let v = self.faces[fi].v.quad();
                let q = |i: usize| self.p[v[i] as usize];
                n += (q(2) - q(0)).cross(q(3) - q(1));
                laid[fi] = v.map(|i| {
                    let at = &mut local[i as usize];
                    if at.1 != chart {
                        *at = ((begin + verts.len()) as u32, chart);
                        verts.push(i);
                    }
                    at.0
                });
            }
            let n = n.normalize_or(Vec3::Y);
            // u runs nose-to-tail on flanks and tops, across the car on front and rear faces.
            let along = if n.z.abs() > 0.75 { Vec3::X } else { -Vec3::Z };
            let u = (along - n * along.dot(n)).normalize_or(Vec3::X);
            let v = n.cross(u);
            let turn = |fi: &usize| {
                let q = |i: usize| self.p[self.faces[*fi].v[i] as usize];
                (q(2) - q(0)).cross(q(3) - q(1)).normalize_or(n).dot(n)
            };
            if faces.iter().all(|fi| turn(fi) > CHART_FLAT) {
                faces.iter().for_each(|&fi| flat[fi] = Some((u, v)));
            }
            springs.uv.extend(verts.iter().map(|&i| Vec2::new(self.p[i as usize].dot(u), self.p[i as usize].dot(v))));
            for &fi in faces {
                let f = self.faces[fi].v.quad();
                for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 0), (0, 2), (1, 3)] {
                    let len = self.p[f[a] as usize].distance(self.p[f[b] as usize]);
                    springs.all.push((laid[fi][a], laid[fi][b], len));
                }
            }
        }
        let uv = springs.relax();
        for faces in &charts {
            faces.iter().for_each(|&fi| self.faces[fi].uv = laid[fi].map(|i| uv[i as usize]));
        }
        flat
    }
}

/// Springs between points of the plane, each with its length at rest.
#[derive(Default)]
struct Springs {
    uv: Vec<Vec2>,
    all: Vec<(u32, u32, f32)>,
}

const SPRING_ROUNDS: usize = 150;

impl Springs {
    /// Lets one spring after the other give way, `SPRING_ROUNDS` times over. Four that have no point in common work at once: that
    /// changes nothing, as every point still meets its springs in the same order.
    fn relax(mut self) -> Vec<Vec2> {
        // How many springs have to go before each one.
        let mut busy = vec![0u32; self.uv.len()];
        let mut turns: Vec<Vec<u32>> = vec![];
        for (i, &(a, b, _)) in self.all.iter().enumerate() {
            let turn = busy[a as usize].max(busy[b as usize]);
            (busy[a as usize], busy[b as usize]) = (turn + 1, turn + 1);
            if turns.len() == turn as usize {
                turns.push(vec![]);
            }
            turns[turn as usize].push(i as u32);
        }
        // Where fewer than four are left, springs without length between idle points fill up.
        let idle = self.uv.len() as u32;
        self.uv.extend([Vec2::ZERO; 8]);
        let fours: Vec<Four> = turns
            .iter()
            .flat_map(|t| t.chunks(4))
            .map(|t| {
                let get = |k: usize| t.get(k).map_or((idle + 2 * k as u32, idle + 2 * k as u32 + 1, 0.0), |&i| self.all[i as usize]);
                let s = [get(0), get(1), get(2), get(3)];
                Four { a: s.map(|s| s.0), b: s.map(|s| s.1), len: Vec4::from_array(s.map(|s| s.2)) }
            })
            .collect();
        for _ in 0..SPRING_ROUNDS {
            pull(&fours, &mut self.uv);
        }
        self.uv
    }
}

struct Four {
    a: [u32; 4],
    b: [u32; 4],
    len: Vec4,
}

/// One round. A function of its own for the reason given in `fair.rs`.
#[inline(never)]
fn pull(springs: &[Four], uv: &mut [Vec2]) {
    for s in springs {
        let (a, b) = (s.a.map(|i| uv[i as usize]), s.b.map(|i| uv[i as usize]));
        let x = |p: &[Vec2; 4]| Vec4::new(p[0].x, p[1].x, p[2].x, p[3].x);
        let y = |p: &[Vec2; 4]| Vec4::new(p[0].y, p[1].y, p[2].y, p[3].y);
        let (ax, ay, bx, by) = (x(&a), y(&a), x(&b), y(&b));
        let (dx, dy) = (bx - ax, by - ay);
        let l = root(dx * dx + dy * dy);
        let c = (l - s.len) * 0.35 / l;
        let moves = l.cmpgt(Vec4::splat(1e-9));
        let (cx, cy) = (dx * c, dy * c);
        let to = |p: Vec4, q: Vec4| Vec4::select(moves, q, p).to_array();
        let (ax, ay, bx, by) = (to(ax, ax + cx), to(ay, ay + cy), to(bx, bx - cx), to(by, by - cy));
        for k in 0..4 {
            uv[s.a[k] as usize] = Vec2::new(ax[k], ay[k]);
            uv[s.b[k] as usize] = Vec2::new(bx[k], by[k]);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn root(x: Vec4) -> Vec4 {
    core::arch::wasm32::f32x4_sqrt(x.into()).into()
}

#[cfg(not(target_arch = "wasm32"))]
fn root(x: Vec4) -> Vec4 {
    Vec4::from_array(x.to_array().map(f32::sqrt))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUBE: &str = "v a 1 -1 -1\nv b 1 1 -1\nv c 1 1 1\nv d 1 -1 1\nv e -1 -1 -1\nv f -1 1 -1\nv g -1 1 1\nv h -1 -1 1
f s a b c d\nf s e f g h\nf s a b f e\nf s b c g f\nf s c d h g\nf s d a e h\nc 1 a b c d a\nk a b c d";

    #[test]
    fn designed_corners_stay_put() {
        let c = Cage::parse(&[CUBE], false);
        let f = c.refine(3);
        let lim = &f[3].p;
        for i in 0..4 {
            assert!(lim[i].distance(c.p[i]) < 2e-3, "{} vs {}", lim[i], c.p[i]);
        }
    }

    #[test]
    fn solids_face_outwards() {
        let c = Cage::parse(&[CUBE], false);
        for (f, _) in &c.faces {
            let q = |i: usize| c.p[f[i] as usize];
            assert!((q(1) - q(0)).cross(q(2) - q(0)).dot(q(0)) > 0.0);
        }
    }
}
