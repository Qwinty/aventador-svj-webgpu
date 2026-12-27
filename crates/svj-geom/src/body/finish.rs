//! Turns a subdivided cage into finished panels: filleted creases, shutlines with rolled edges,
//! returning flanges, gutters behind the gaps, inner skins.
use super::edges::{key, Edges};
use super::subd::{Face, Fine, FxMap, Key, Kind, Tag};
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3, Vec3A};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use svj_core::dims::PANEL_BEVEL;
use svj_core::vertex::oct_encode;
use svj_core::{MaterialId, PartId};

/// A list of numbers for each of `0..n`, one after another in memory.
struct Lists {
    first: Vec<u32>,
    all: Vec<u32>,
}

impl Lists {
    /// `pairs`: owner and entry; the entries of an owner keep their order.
    fn new<I: Iterator<Item = (u32, u32)>>(n: usize, pairs: impl Fn() -> I) -> Lists {
        let mut first = vec![0; n + 1];
        pairs().for_each(|(i, _)| first[i as usize + 1] += 1);
        (0..n).for_each(|i| first[i + 1] += first[i]);
        let mut all = vec![0; first[n] as usize];
        let mut next = first.clone();
        for (i, x) in pairs() {
            all[next[i as usize] as usize] = x;
            next[i as usize] += 1;
        }
        Lists { first, all }
    }

    fn of(&self, i: u32) -> &[u32] {
        &self.all[self.first[i as usize] as usize..self.first[i as usize + 1] as usize]
    }
}

/// How one cage group is built.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub part: PartId,
    pub mat: MaterialId,
    /// Flange depth behind shutlines and open edges.
    pub flange: f32,
    /// Edge roll on open edges.
    pub open_bevel: f32,
    /// Edge roll along shutlines.
    pub roll: f32,
    /// Material of the deep part of the flange, and how far down the outer one reaches.
    pub deep: MaterialId,
    pub painted: f32,
    /// Inner skin at this depth.
    pub skin: Option<(f32, MaterialId)>,
    /// Moves relative to the shell, so gutters belong to its neighbour.
    pub moving: bool,
}

impl Style {
    pub fn panel(part: PartId, mat: MaterialId) -> Style {
        Style { part, mat, flange: 0.014, open_bevel: 0.002, roll: PANEL_BEVEL, deep: MaterialId::MatteBlackCavity, painted: PAINTED_FLANGE, skin: None, moving: false }
    }

    /// The skin is the underside of a plate: it closes the edges instead of hiding behind them.
    fn solid(&self) -> bool {
        self.skin.is_some_and(|(depth, _)| (depth - self.flange - self.open_bevel).abs() < 1e-4)
    }
}

/// Averaging passes over the shading normals; each reaches one face further.
const NORMAL_PASSES: usize = 12;
/// Square metres.
const TINY_FACE: f32 = 4.0e-6;
/// Segments across a crease fillet and around a rolled edge.
const FILLET_SEGS: usize = 4;
const ROLL_SEGS: usize = 4;
/// Painted part of a flange before it goes dark.
const PAINTED_FLANGE: f32 = 0.004;
/// Creases flatter than this stay plain shading.
const MIN_FILLET: f32 = 1.0e-4;
/// A solid plate gets thinner where a face at a corner looks less than this (cosine) along the normal.
const SQUARE: f32 = 0.5;
/// Pieces of a solid plate's underside that lean further than this (cosine) from the face above are left out.
const FOLDED: f32 = 0.6;
/// Rim of an inner skin from the rim of its panel.
const SKIN_INSET: f32 = 0.005;
/// How far the flange of a solid plate reaches past its underside at a gap.
const SOLID_LAP: f32 = 0.002;
/// How far, in units of the inset, edge insets are spread into the panel.
const SPREAD: f32 = 6.0;
/// Fillet setback next to a crease junction, relative to the distance from it.
const JUNCTION_FIT: f32 = 0.2;
/// Share of the strip between a crease and a line it meets at a sharp angle (radians) that the fillet may take.
const WEDGE_FIT: f32 = 0.5;
const WEDGE: f32 = 0.25;
/// Cosine of the angle under which a crease counts as running along a rim.
const IN_LINE: f32 = 0.85;
/// Cosine of the turn at which an edge counts as going round a corner.
const CORNER: f32 = 0.9;
/// Joint between two parts that sit tight against each other.
const HAIRLINE: f32 = 0.0012;
/// Flange depth where three or more cuts meet and the flanges would run into each other.
const JUNCTION_FLANGE: f32 = 0.002;
const JUNCTION_REACH: f32 = 0.05;
const TURNED_FLANGE: f32 = 0.0004;
/// Loose pieces of dark lining smaller than this are dropped.
const SCRAP: f32 = 0.010;
/// Flange of a panel that meets an opening one at a sharp edge: a full one would stand inside it.
pub const LEAN_FLANGE: f32 = 0.002;
/// Depth of the gutter behind an opening panel, short of its inner skin.
const DRAIN_DEPTH: f32 = 0.013;
/// How far a gutter reaches from the middle of the gap towards an opening panel, relative to the gap.
const GUTTER_SHARE: f32 = 0.2;
/// How far a gutter reaches under the panels beside it.
const GUTTER_LAP: f32 = 0.0025;
const SEAL_DEPTH: f32 = 0.0016;
/// How far its rubber reaches under a fixed panel beside it; a panel that opens only rests against it.
const SEAL_LAP: f32 = 0.0004;
const SEAL_TOUCH: f32 = -0.0001;
/// Cosine, either way, under which a face counts as edge-on to its normals.
const EDGE_ON: f32 = 0.2;
/// Cosine such a face gets at least. More would show: the rolled edge then mirrors a lamp as a bright line.
const LEAN_BACK: f32 = 0.05;
const NONE: u32 = u32::MAX;

struct EdgeRec {
    /// Face with the edge directed low -> high, and high -> low.
    face: [u32; 2],
    tag: Option<Tag>,
}
impl EdgeRec {
    fn open(&self) -> bool {
        self.face[0] == NONE || self.face[1] == NONE
    }
    fn sharp(&self) -> bool {
        self.open() || self.tag.is_some_and(|t| t.sharp)
    }
    fn feature(&self) -> bool {
        self.open() || self.tag.is_some()
    }
    fn cut(&self) -> bool {
        self.open() || self.tag.is_some_and(|t| t.kind != Kind::Crease)
    }
}

struct Seams {
    net: Edges,
    of: Vec<EdgeRec>,
}

impl Seams {
    fn iter(&self) -> impl Iterator<Item = (&Key, &EdgeRec)> {
        self.net.keys.iter().zip(&self.of)
    }
}

impl std::ops::Index<&Key> for Seams {
    type Output = EdgeRec;
    fn index(&self, k: &Key) -> &EdgeRec {
        &self.of[self.net.find(*k).unwrap()]
    }
}

#[derive(Clone, Copy)]
struct Node {
    p: Vec3,
    n: Vec3,
    uv: Vec2,
    group: u16,
}

/// One smooth piece of the surface around a vertex, between two feature edges.
#[derive(Clone)]
struct Sector {
    node: u32,
    first: Key,
    last: Key,
    faces: Vec<u32>,
}

#[derive(PartialEq)]
struct Item(f32, u32, u32);
impl Eq for Item {}
impl PartialOrd for Item {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Item {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

pub fn finish(levels: &[Fine], holes: &[bool], styles: &[Style], out: &mut MeshBuffer) {
    let fine = levels.last().unwrap();
    let pos = &fine.p;
    let faces: Vec<_> = fine.faces.iter().filter(|f| !holes[f.group as usize]).collect();
    let nv = pos.len();

    let quads: Vec<[u32; 4]> = faces.iter().map(|f| f.v.quad()).collect();

    let mut tagged = vec![false; nv];
    fine.tags.keys().flat_map(|k| [k.0, k.1]).for_each(|v| tagged[v as usize] = true);
    let tag = |k: Key| if tagged[k.0 as usize] { fine.tags.get(&k).copied() } else { None };
    let net = Edges::new(nv, quads.iter().map(|q| &q[..]));
    let of = net.keys.iter().map(|k| EdgeRec { face: [NONE; 2], tag: tag(*k) }).collect();
    let mut edges = Seams { net, of };
    for (side, &e) in edges.net.sides.iter().enumerate() {
        let q = &quads[side / 4];
        edges.of[e as usize].face[(q[side % 4] > q[(side + 1) % 4]) as usize] = side as u32 / 4;
    }
    let spokes = Lists::new(nv, || quads.iter().enumerate().flat_map(|(fi, q)| q.map(|v| (v, fi as u32))));
    let around = |v: u32| spokes.of(v);
    // Parts never share a triangle, so a crease between two of them is a hairline cut.
    for e in edges.of.iter_mut().filter(|e| !e.open()) {
        let [a, b] = e.face.map(|f| styles[faces[f as usize].group as usize].part);
        if let Some(t) = e.tag.as_mut().filter(|t| t.kind == Kind::Crease && a != b) {
            *t = Tag { kind: Kind::Gap, size: HAIRLINE, sharp: true };
        }
    }
    let corner = |f: u32, v: u32| quads[f as usize].iter().position(|&x| x == v).unwrap();
    let next = |f: u32, v: u32| quads[f as usize][(corner(f, v) + 1) % 4];
    let prev = |f: u32, v: u32| quads[f as usize][(corner(f, v) + 3) % 4];
    let face_normal = |f: u32| {
        let v = &quads[f as usize];
        (pos[v[2] as usize] - pos[v[0] as usize]).cross(pos[v[3] as usize] - pos[v[1] as usize])
    };
    // Normal contribution of a face at one of its corners, weighted by sin / (length * length): exact on a sphere
    // whatever the spacing (Max 1999), so reflections do not kink where the mesh density changes.
    let corner_normals: Vec<[Vec3; 4]> = quads
        .iter()
        .map(|q| {
            let p = q.map(|v| pos[v as usize]);
            let whole = (p[2] - p[0]).cross(p[3] - p[1]);
            [0, 1, 2, 3].map(|i| {
                let (da, db) = (p[(i + 1) % 4] - p[i], p[(i + 3) % 4] - p[i]);
                let c = da.cross(db);
                // The cross product is noise at a straight corner and backwards at a reflex one.
                if c.dot(whole) <= 0.0 {
                    return Vec3::ZERO;
                }
                c / (da.length_squared() * db.length_squared()).max(1e-20)
            })
        })
        .collect();
    let corner_normal = |f: u32, v: u32| corner_normals[f as usize][corner(f, v)];

    let mut nodes: Vec<Node> = vec![];
    let mut inset: Vec<Vec3> = vec![];
    // Node of each face corner.
    let mut fnode: Vec<[u32; 4]> = vec![[NONE; 4]; faces.len()];
    // Sectors of feature vertices, counter-clockwise; `true` if the ring is closed.
    let mut rings: FxMap<u32, (Vec<Sector>, bool)> = FxMap::default();
    let mut has_feature = vec![false; nv];
    for (k, _) in edges.iter().filter(|e| e.1.feature()) {
        has_feature[k.0 as usize] = true;
        has_feature[k.1 as usize] = true;
    }

    let mut sums = vec![Vec3::ZERO; nv];
    for (q, c) in quads.iter().zip(&corner_normals) {
        (0..4).for_each(|i| sums[q[i] as usize] += c[i]);
    }
    for v in 0..nv as u32 {
        let ring = around(v);
        if ring.is_empty() {
            continue;
        }
        let edge_of = |a: u32, b: u32| &edges[&key(a, b)];
        let node = |own: &[u32], sum: Vec3| {
            let f = own[0];
            let n = sum.try_normalize().unwrap_or_else(|| own.iter().map(|&f| face_normal(f)).sum::<Vec3>().normalize_or(Vec3::Y));
            Node { p: pos[v as usize], n, uv: faces[f as usize].uv[corner(f, v)], group: faces[f as usize].group }
        };
        if !has_feature[v as usize] {
            for &f in ring {
                fnode[f as usize][corner(f, v)] = nodes.len() as u32;
            }
            nodes.push(node(ring, sums[v as usize]));
            inset.push(Vec3::ZERO);
            continue;
        }
        let mut sectors: Vec<Sector> = vec![];
        let mut closed = true;
        {
            // Holes can leave several fans at one vertex; walk each.
            let mut left: Vec<u32> = ring.to_vec();
            let mut fans = 0;
            while !left.is_empty() {
                fans += 1;
                let start = *left
                    .iter()
                    .find(|&&f| edge_of(v, next(f, v)).open())
                    .or_else(|| left.iter().find(|&&f| edge_of(v, next(f, v)).feature()))
                    .unwrap_or(&left[0]);
                if edge_of(v, next(start, v)).open() {
                    closed = false;
                }
                let mut f = start;
                let mut cur = Sector { node: 0, first: key(v, next(f, v)), last: (0, 0), faces: vec![] };
                loop {
                    cur.faces.push(f);
                    left.retain(|&x| x != f);
                    let pv = prev(f, v);
                    let e = edge_of(v, pv);
                    let g = e.face[(v > pv) as usize];
                    if e.feature() || g == NONE || g == start {
                        cur.last = key(v, pv);
                        sectors.push(cur);
                        if g == NONE || g == start {
                            break;
                        }
                        cur = Sector { node: 0, first: key(v, pv), last: (0, 0), faces: vec![] };
                    }
                    f = g;
                }
            }
            if fans > 1 {
                closed = false;
            }
        }
        // Shading normals ignore cuts through a smooth surface.
        let k = sectors.len();
        let raw: Vec<Vec3> = sectors.iter().map(|s| s.faces.iter().map(|&f| corner_normal(f, v)).sum::<Vec3>()).collect();
        let mut sum = raw.clone();
        if k > 1 {
            for i in 0..k {
                let mut j = i;
                for _ in 0..k - 1 {
                    let e = sectors[j].last;
                    let nx = (j + 1) % k;
                    if edges[&e].sharp() || sectors[nx].first != e || nx == i {
                        break;
                    }
                    sum[i] += raw[nx];
                    j = nx;
                }
                j = i;
                for _ in 0..k - 1 {
                    let e = sectors[j].first;
                    let pv = (j + k - 1) % k;
                    if edges[&e].sharp() || sectors[pv].last != e || pv == i {
                        break;
                    }
                    sum[i] += raw[pv];
                    j = pv;
                }
            }
        }
        for (i, s) in sectors.iter_mut().enumerate() {
            s.node = nodes.len() as u32;
            nodes.push(node(&s.faces, sum[i]));
            for &f in &s.faces {
                fnode[f as usize][corner(f, v)] = s.node;
            }
            inset.push(Vec3::ZERO);
        }
        rings.insert(v, (sectors, closed));
    }

    // The faired surface has slope errors of a few tenths of a degree where rows of faces change width, enough to
    // break a reflection. Averaging hides them; sharp edges keep their normals.
    let mut flat = vec![true; nv];
    for (k, _) in edges.iter().filter(|e| e.1.sharp()) {
        flat[k.0 as usize] = false;
        flat[k.1 as usize] = false;
    }
    let mut under_node = vec![0; nodes.len()];
    for (q, c) in quads.iter().zip(&fnode) {
        (0..4).for_each(|i| under_node[c[i] as usize] = q[i]);
    }
    let mut n: Vec<Vec3A> = nodes.iter().map(|n| n.n.into()).collect();
    let mut sum = vec![Vec3A::ZERO; nv];
    for _ in 0..NORMAL_PASSES {
        sum.fill(Vec3A::ZERO);
        for (q, c) in quads.iter().zip(&fnode) {
            let mean = c.iter().map(|&i| n[i as usize]).sum::<Vec3A>();
            q.iter().for_each(|&v| sum[v as usize] += mean);
        }
        for (n, &v) in n.iter_mut().zip(&under_node).filter(|(_, v)| flat[**v as usize]) {
            *n = Vec3::from(sum[v as usize]).normalize_or((*n).into()).into();
        }
    }
    nodes.iter_mut().zip(n).for_each(|(node, n)| node.n = n.into());

    // Where creases meet each other or a cut at an odd angle, fillets shrink to fit in between.
    let mut cap: FxMap<u32, f32> = FxMap::default();
    {
        let features = |v: u32| -> Vec<u32> {
            let ends = around(v).iter().flat_map(|&f| [next(f, v), prev(f, v)]);
            let mut e: Vec<u32> = ends.filter(|&u| edges[&key(u, v)].feature()).collect();
            e.sort_unstable();
            e.dedup();
            e
        };
        let mut heap = BinaryHeap::new();
        for &v in rings.keys() {
            let at = pos[v as usize];
            let f = features(v);
            let creases: Vec<Vec3> = f.iter().filter(|&&u| !edges[&key(u, v)].cut()).map(|&u| (pos[u as usize] - at).normalize_or_zero()).collect();
            let fits = match (creases.len(), f.len()) {
                (0, _) => true,
                (1, n) => n == 3,
                (2, n) => n <= 4 && creases[0].dot(creases[1]) < -0.8,
                _ => false,
            };
            if !fits {
                let min = f.iter().map(|&u| pos[u as usize].distance(at)).fold(f32::MAX, f32::min);
                heap.push(Item(min * JUNCTION_FIT, v, v));
            }
        }
        while let Some(Item(c, v, _)) = heap.pop() {
            if c > 0.02 || cap.get(&v).is_some_and(|&o| o <= c) {
                continue;
            }
            cap.insert(v, c);
            for u in features(v) {
                heap.push(Item(c + JUNCTION_FIT * pos[u as usize].distance(pos[v as usize]), u, u));
            }
        }
        for &v in rings.keys() {
            let f = features(v);
            let along = |a: u32, b: u32| (pos[b as usize] - pos[a as usize]).normalize_or_zero();
            for &u in f.iter().filter(|&&u| !edges[&key(u, v)].cut()) {
                let angle = f.iter().filter(|&&w| w != u).map(|&w| along(v, u).angle_between(along(v, w))).fold(WEDGE, f32::min);
                if angle >= WEDGE {
                    continue;
                }
                let (mut a, mut b, mut dist) = (v, u, 0.0);
                loop {
                    dist += pos[a as usize].distance(pos[b as usize]);
                    let c = WEDGE_FIT * angle.tan() * dist;
                    if c > 0.02 {
                        break;
                    }
                    cap.entry(b).and_modify(|o| *o = o.min(c)).or_insert(c);
                    let ahead = features(b).into_iter().find(|&w| w != a && !edges[&key(w, b)].cut() && along(a, b).dot(along(b, w)) > 0.8);
                    let Some(w) = ahead else { break };
                    (a, b) = (b, w);
                }
            }
        }
    }

    // Fillet setback on a crease follows from the angle between its two sides.
    let node_at = |f: u32, v: u32| fnode[f as usize][corner(f, v)];
    // Rubber shows between the panels here.
    let filled = |k: &Key| edges[k].tag.is_some_and(|t| t.kind == Kind::Seal || [k.0, k.1].iter().all(|v| fine.lean.contains_key(v))) && !edges[k].open();
    let lean = |v: u32, group: u16| fine.lean.get(&v).map_or(0.0, |l| if l.0 == group { l.1 } else { 0.0 });
    let setback = |e: Key, v: u32, group: u16| -> f32 {
        let r = &edges[&e];
        // A gap wider than usual is meant, also where a hole lies across it.
        let wide = r.tag.is_some_and(|t| t.kind == Kind::Gap && t.size > svj_core::dims::PANEL_GAP);
        if r.open() && !wide {
            return styles[group as usize].open_bevel;
        }
        let t = r.tag.unwrap();
        match t.kind {
            Kind::Gap => t.size * 0.5 + if filled(&e) { PANEL_BEVEL * 0.5 } else { styles[group as usize].roll } + lean(v, group),
            Kind::Seal => t.size * 0.5 + PANEL_BEVEL * 0.5,
            Kind::Crease => {
                let (a, b) = (nodes[node_at(r.face[0], v) as usize].n, nodes[node_at(r.face[1], v) as usize].n);
                let half = a.dot(b).clamp(-1.0, 1.0).acos() * 0.5;
                (fine.fillet.get(&v).copied().unwrap_or(t.size) * half.min(1.2).tan()).min(cap.get(&v).copied().unwrap_or(0.02))
            }
        }
    };
    let other = |e: Key, v: u32| if e.0 == v { e.1 } else { e.0 };
    // x with x·m1 = d1 and x·m2 = d2, in the plane of m1 and m2.
    let solve = |m1: Vec3, m2: Vec3, d1: f32, d2: f32| -> Vec3 {
        let c = m1.dot(m2);
        let s = 1.0 - c * c;
        let x = if s < 0.02 && c > 0.0 { (m1 * d1 + m2 * d2) * 0.5 } else { ((m1 * (d1 - c * d2)) + m2 * (d2 - c * d1)) / s.max(0.02) };
        x.clamp_length_max(3.0 * d1.abs().max(d2.abs()))
    };
    // Outward (towards the gap) mitre direction of nodes on cut edges.
    let mut outward: FxMap<u32, Vec3> = FxMap::default();
    for (&v, (sectors, _)) in &rings {
        for s in sectors {
            if s.first == s.last && !edges[&s.first].cut() {
                continue; // a crease fading out
            }
            let n = nodes[s.node as usize].n;
            let g = nodes[s.node as usize].group;
            let dir = |e: Key| {
                let d = pos[other(e, v) as usize] - pos[v as usize];
                (d - n * d.dot(n)).normalize_or_zero()
            };
            let (m1, m2) = (n.cross(dir(s.first)), -n.cross(dir(s.last)));
            let (c1, c2) = (edges[&s.first].cut(), edges[&s.last].cut());
            let (d1, d2) = (setback(s.first, v, g), setback(s.last, v, g));
            inset[s.node as usize] = solve(m1, m2, d1, d2);
            // Around the outside of a sharp junction the mitre would run far ahead of the neighbours.
            let turn: f32 = s.faces.iter().map(|&f| (pos[next(f, v) as usize] - pos[v as usize]).angle_between(pos[prev(f, v) as usize] - pos[v as usize])).sum();
            if turn > 1.1 * std::f32::consts::PI {
                inset[s.node as usize] = inset[s.node as usize].clamp_length_max(d1.max(d2));
            }
            if c1 || c2 {
                outward.insert(s.node, -solve(m1, m2, c1 as u8 as f32, c2 as u8 as f32));
            }
        }
        // A crease that reaches a rim almost in line with it leaves nothing to mitre against: both sides then
        // take the mitre of the rim itself.
        if let [a, b] = &sectors[..] {
            let rim = |s: &Sector| {
                let n = nodes[s.node as usize].n;
                let side = |e: Key, turn: f32| n.cross(pos[other(e, v) as usize] - pos[v as usize]).normalize_or_zero() * turn;
                let (first, last) = (side(s.first, 1.0), side(s.last, -1.0));
                match (edges[&s.first].cut(), edges[&s.last].cut()) {
                    (true, false) => Some((first, first.dot(last), s.first)),
                    (false, true) => Some((last, first.dot(last), s.last)),
                    _ => None,
                }
            };
            if let (Some((m1, c1, e1)), Some((m2, c2, e2))) = (rim(a), rim(b)) {
                if c1.abs().max(c2.abs()) > IN_LINE {
                    let shared = -solve(m1, m2, 1.0, 1.0);
                    for (s, m, c, e) in [(a, m1, c1, e1), (b, m2, c2, e2)] {
                        let n = nodes[s.node as usize].n;
                        outward.insert(s.node, shared - n * shared.dot(n));
                        if c.abs() > IN_LINE {
                            inset[s.node as usize] = m * setback(e, v, nodes[s.node as usize].group);
                        }
                    }
                }
            }
        }
        // Slivers between two creases that touch a cut only at this vertex.
        let k = sectors.len();
        for i in 0..k {
            if outward.contains_key(&sectors[i].node) || k < 3 {
                continue;
            }
            let near: Vec3 = [(i + 1) % k, (i + k - 1) % k].iter().filter_map(|&j| outward.get(&sectors[j].node)).sum();
            if near.length() > 0.1 {
                outward.insert(sectors[i].node, near.normalize());
            }
        }
    }

    // A mitred corner also moves along its edges; the points next to it slide along with it.
    let mut slide = vec![Vec3::ZERO; nodes.len()];
    for (&v, (sectors, _)) in &rings {
        for s in sectors {
            for forward in [true, false] {
                let (mut e, mut at, mut dist) = (if forward { s.first } else { s.last }, v, 0.0);
                let toward = |e: Key, at: u32| (pos[other(e, at) as usize] - pos[at as usize]).normalize_or_zero();
                let mut dir = toward(e, at);
                let push = inset[s.node as usize].dot(dir);
                let mut path = vec![];
                while push > 1.0e-4 && dist < push * SPREAD {
                    let u = other(e, at);
                    dist += pos[u as usize].distance(pos[at as usize]);
                    let Some(t) = rings.get(&u).and_then(|r| r.0.iter().find(|t| if forward { t.last == e } else { t.first == e })) else { break };
                    let ahead = if forward { t.first } else { t.last };
                    if ahead == e || toward(ahead, u).dot(dir) < CORNER {
                        break;
                    }
                    path.push((t.node, dir, dist));
                    (e, at) = (ahead, u);
                    dir = toward(e, at);
                }
                // It fades out before the next corner, or the points would crowd together there.
                for (node, dir, way) in path {
                    slide[node as usize] += dir * push * (1.0 - way / dist.min(push * SPREAD)).max(0.0);
                }
            }
        }
    }
    for (a, s) in inset.iter_mut().zip(slide) {
        *a += s;
    }

    // Tangents come from the uv gradient.
    let mut tangent = vec![Vec3::ZERO; nodes.len()];
    let mut across = vec![Vec3::ZERO; nodes.len()];
    for ((f, v), c) in faces.iter().zip(&quads).zip(&fnode) {
        let q = |i: usize| pos[v[i] as usize];
        let (e1, e2) = (q(2) - q(0), q(3) - q(1));
        let (w1, w2) = (f.uv[2] - f.uv[0], f.uv[3] - f.uv[1]);
        let det = w1.perp_dot(w2);
        if det.abs() > 1e-14 {
            let (t, b) = ((e1 * w2.y - e2 * w1.y) / det, (e2 * w1.x - e1 * w2.x) / det);
            for &i in c {
                tangent[i as usize] += t;
                across[i as usize] += b;
            }
        }
    }

    // Spread the insets into the panels so no face near an edge folds over.
    {
        let nb = Lists::new(nodes.len(), || fnode.iter().flat_map(|f| [(0, 1), (1, 0), (1, 2), (2, 1), (2, 3), (3, 2), (3, 0), (0, 3)].map(|(i, j)| (f[i], f[j]))));
        let mut best: Vec<(f32, u32)> = vec![(f32::MAX, NONE); nodes.len()];
        let mut heap = BinaryHeap::new();
        for (i, a) in inset.iter().enumerate() {
            if a.length_squared() > 0.0 {
                best[i] = (0.0, i as u32);
                heap.push(Item(0.0, i as u32, i as u32));
            }
        }
        let mut on_feature = vec![false; nodes.len()];
        rings.values().flat_map(|r| &r.0).for_each(|s| on_feature[s.node as usize] = true);
        while let Some(Item(d, i, src)) = heap.pop() {
            if best[i as usize].0 < d {
                continue;
            }
            let reach = inset[src as usize].length() * SPREAD;
            for &j in nb.of(i) {
                let dj = d + nodes[i as usize].p.distance(nodes[j as usize].p);
                if dj < reach && dj < best[j as usize].0 && !on_feature[j as usize] {
                    best[j as usize] = (dj, src);
                    heap.push(Item(dj, j, src));
                }
            }
        }
        let shift: Vec<Vec3> = best
            .iter()
            .enumerate()
            .map(|(i, &(d, src))| {
                if src == NONE || src == i as u32 {
                    return inset[i];
                }
                let a = inset[src as usize];
                let a = a - nodes[i].n * a.dot(nodes[i].n);
                a * (1.0 - d / (a.length() * SPREAD).max(1e-9)).max(0.0)
            })
            .collect();
        for (i, (n, s)) in nodes.iter_mut().zip(shift).enumerate() {
            n.p += s;
            // The weave stays where it was: otherwise fillets would repeat one line of it across their width.
            n.uv += Vec2::new(s.dot(tangent[i].normalize_or_zero()), s.dot(across[i].normalize_or_zero()));
        }
    }

    // A crease that crosses a cut turns at the edge of the panel, not in the middle of the gap.
    let mut apex: FxMap<(u32, u32, u32), Vec3> = FxMap::default();
    for (&v, (sectors, _)) in rings.iter().filter(|r| r.1 .0.iter().any(|s| edges[&s.first].cut() || edges[&s.last].cut())) {
        for (i, s) in sectors.iter().enumerate() {
            let t = &sectors[(i + 1) % sectors.len()];
            if edges[&s.last].cut() || t.first != s.last {
                continue;
            }
            let at = pos[v as usize];
            let along = (pos[other(s.last, v) as usize] - at).normalize_or_zero();
            let back = [s, t].map(|s| (nodes[s.node as usize].p - at).dot(along)).iter().sum::<f32>() * 0.5;
            let p = at + along * back.max(0.0);
            apex.insert((v, s.node, t.node), p);
            apex.insert((v, t.node, s.node), p);
        }
    }

    let start = out.indices.len();
    let base = out.vertices.len() as u32;
    for (n, t) in nodes.iter().zip(&tangent) {
        let s = &styles[n.group as usize];
        let t = (*t - n.n * t.dot(n.n)).normalize_or(Vec3::X);
        out.vertex(n.p, n.n, t, n.uv, s.mat, s.part);
    }
    for c in &fnode {
        let q = |i: usize| nodes[c[i] as usize].p;
        let id = |i: usize| base + c[i];
        let flat = q(0).distance_squared(q(2)) <= q(1).distance_squared(q(3));
        let halves = if flat { [[0, 1, 2], [0, 2, 3]] } else { [[1, 2, 3], [1, 3, 0]] };
        for t in halves.map(|t| t.map(id)) {
            // Edge insets can turn over a face of a few square millimetres in a sharp corner, under the seal.
            if (q(2) - q(0)).cross(q(3) - q(1)).length() < 2.0 * TINY_FACE {
                tri_facing(out, t);
            } else {
                tri(out, t[0], t[1], t[2]);
            }
        }
    }

    // Fillet arcs at feature vertices, shared by the strips on both sides of the vertex.
    let mut runs: FxMap<u32, Vec<u32>> = FxMap::default();
    for (k, e) in edges.iter() {
        if e.cut() && !e.open() {
            runs.entry(k.0).or_default().push(k.1);
            runs.entry(k.1).or_default().push(k.0);
        }
    }
    let room = Room::new(pos, &quads);
    let mut rims: FxMap<u32, Vec<u32>> = FxMap::default();
    for (k, _) in edges.iter().filter(|e| e.1.open()) {
        rims.entry(k.0).or_default().push(k.1);
        rims.entry(k.1).or_default().push(k.0);
    }
    let creased = |v: &u32| rings[v].0.iter().any(|s| [s.first, s.last].iter().any(|e| !edges[e].cut()));
    // Where the cut between an opening panel and a lean one runs out, the corner of the first would catch on the second.
    let style = |face: u32| &styles[faces[face as usize].group as usize];
    let catches = |e: &EdgeRec| e.cut() && !e.open() && style(e.face[0]).moving != style(e.face[1]).moving && e.face.iter().any(|i| style(*i).flange <= LEAN_FLANGE);
    let mut tips: Vec<u32> = edges.iter().filter(|e| catches(e.1)).flat_map(|(k, _)| [k.0, k.1]).filter(|v| runs[v].len() == 1).collect();
    tips.sort_unstable();
    let tip = |v: &u32| tips.binary_search(v).is_ok();
    let mut depths = shallow(&runs, pos, |v| runs[v].len() > 2 || tip(v));
    depths.extend(shallow(&rims, pos, |v| rims[v].len() == 2 && (creased(v) || tip(v))));
    // Between two creases that end on a cut lies a face turned away from it: a full flange behind that one comes out
    // through its neighbours.
    let turned = |v: &u32| rings[v].0.iter().any(|s| !edges[&s.first].cut() && !edges[&s.last].cut());
    for v in runs.keys().filter(|v| turned(v)) {
        let depth = depths.entry(*v).or_insert(f32::MAX);
        *depth = depth.min(TURNED_FLANGE);
    }
    let ends = edges.net.keys.iter().filter(|k| filled(k)).flat_map(|k| [k.0, k.1]);
    let lines = ends.map(|v| (v, rings[&v].0.iter().map(|s| nodes[s.node as usize].n).sum::<Vec3>().normalize_or(Vec3::Y))).collect();
    // Inner skins use the faces of a coarser level; vertices keep their index from level to level. A solid plate needs the
    // finest, its underside meets the open edges there; a lid lies on its frame, one level less does.
    let last = levels.len() - 1;
    let mut under = MeshBuffer::default();
    let mut floor = FxMap::default();
    for (coarser, solid, lid) in [(2, false, None), (1, true, Some(true)), (0, true, Some(false))] {
        let pick: Vec<bool> = styles.iter().map(|s| s.solid() == solid && lid.is_none_or(|l| l == s.moving)).collect();
        floor.extend(skin(&levels[last.saturating_sub(coarser).max(coarser.min(1))], &levels[last].p, &room, &depths, holes, styles, &pick, solid, &mut under));
    }
    let mut w = Finisher { lines, floor, room: &room, shallow: depths, runs, out, base, nodes, tangent, across, styles, arcs: FxMap::default(), profiles: FxMap::default(), outward, pos, apex };
    let mut feature: Vec<(Key, &EdgeRec)> = edges.iter().filter(|e| e.1.feature()).map(|(k, e)| (*k, e)).collect();
    feature.sort_unstable_by_key(|e| e.0);
    for (k, e) in &feature {
        if e.cut() {
            for (fi, (a, b)) in [(e.face[0], (k.0, k.1)), (e.face[1], (k.1, k.0))] {
                if fi != NONE {
                    let (na, nb) = (fnode[fi as usize][corner(fi, a)], fnode[fi as usize][corner(fi, b)]);
                    w.edge_strip((a, na), (b, nb), e.open(), filled(k), false);
                }
            }
            if filled(k) {
                w.rubber(*k, [1, 0].map(|i| [k.0, k.1].map(|v| fnode[e.face[i] as usize][corner(e.face[i], v)])));
            } else if !e.open() {
                w.gutter(*k, [fnode[e.face[0] as usize][corner(e.face[0], k.0)], fnode[e.face[1] as usize][corner(e.face[1], k.0)]], e.tag.unwrap(), {
                    // Behind an opening panel the gutter follows that panel's flange, else it splits the angle.
                    let moving = e.face.map(|f| styles[faces[f as usize].group as usize].moving);
                    let used = |i: usize| moving[0] == moving[1] || moving[i];
                    let m = |v: u32| (0..2).filter(|&i| used(i)).map(|i| nodes_n(&w.nodes, fnode[e.face[i] as usize][corner(e.face[i], v)])).sum::<Vec3>().normalize_or(Vec3::Y);
                    [m(k.0), m(k.1)]
                });
            }
        } else {
            let at = |fi: u32, v: u32| fnode[fi as usize][corner(fi, v)];
            // The first corner of a triangle gives its material: go around so that it is always the same side's.
            let (mut l, mut r, mut from, mut to) = (e.face[0], e.face[1], k.0, k.1);
            if faces[l as usize].group < faces[r as usize].group {
                (l, r, from, to) = (r, l, to, from);
            }
            let (a0, a1) = (w.arc(from, at(r, from), at(l, from)), w.arc(to, at(r, to), at(l, to)));
            for i in 0..FILLET_SEGS {
                w.quad(a0[i], a1[i], a1[i + 1], a0[i + 1]);
            }
        }
    }
    let mut ring_list: Vec<_> = rings.iter().collect();
    ring_list.sort_unstable_by_key(|r| *r.0);
    for (&v, (sectors, closed)) in ring_list {
        let k = sectors.len();
        if k > 2 && sectors.iter().any(|s| filled(&s.last) || filled(&s.first)) {
            for (i, s) in sectors.iter().enumerate().filter(|(_, s)| !filled(&s.last) && !edges[&s.last].open()) {
                w.rubber_corner(v, s.node, sectors[(i + 1) % k].node);
            }
        }
        let creased: Vec<bool> = sectors.iter().map(|s| !edges[&s.last].cut()).collect();
        if *closed && creased.iter().all(|c| *c) {
            if k >= 3 {
                let mut lp = vec![];
                for i in 0..k {
                    let a = w.arc(v, sectors[i].node, sectors[(i + 1) % k].node);
                    lp.extend_from_slice(&a[..FILLET_SEGS]);
                }
                w.fan(&lp);
            }
            continue;
        }
        // Along a cut, step across each crease that runs into it.
        for i in 0..k {
            let j = (i + 1) % k;
            if k < 2 || !creased[i] || sectors[j].first != sectors[i].last {
                continue;
            }
            let any_cut = |s: &Sector| edges[&s.first].cut() || edges[&s.last].cut();
            if !(any_cut(&sectors[i]) || any_cut(&sectors[j])) && k < 3 {
                continue;
            }
            let open = sectors.iter().any(|s| edges[&s.first].open() || edges[&s.last].open());
            let seal = sectors.iter().any(|s| filled(&s.first) || filled(&s.last));
            let a = w.arc(v, sectors[j].node, sectors[i].node);
            let ends = (w.outward.get(&sectors[j].node).copied(), w.outward.get(&sectors[i].node).copied());
            let (Some(o0), Some(o1)) = ends else { continue };
            for (q, &id) in a.iter().enumerate() {
                let t = q as f32 / FILLET_SEGS as f32;
                w.outward.entry(id).or_insert(o0.lerp(o1, t));
            }
            for q in 0..FILLET_SEGS {
                w.edge_strip((v, a[q]), (v, a[q + 1]), open, seal, true);
            }
        }
    }

    drop_scraps(out, start);
    out.append(&under, Mat4::IDENTITY);
}

/// Where the dark lining behind a gap has no room, its neighbours end early and a piece of a few millimetres
/// may be left hanging by itself. Takes those out of the triangles from index `start` on.
fn drop_scraps(out: &mut MeshBuffer, start: usize) {
    // Only lining is looked at, and what touches it. Points are the same if they lie in the same place.
    let dark = |i: u32| out.vertices[i as usize].material_part & 0xffff == MaterialId::MatteBlackCavity as u32;
    let place = |i: u32| out.vertices[i as usize].position.map(f32::to_bits);
    let mut at: FxMap<[u32; 3], u32> = FxMap::default();
    let mut root: Vec<u32> = vec![];
    fn find(root: &mut [u32], mut i: u32) -> u32 {
        while root[i as usize] != i {
            root[i as usize] = root[root[i as usize] as usize];
            i = root[i as usize];
        }
        i
    }
    // Most points can be told apart from all lining by a few bits.
    let mut seen = vec![0u64; 1 << 12];
    let bit = |p: [u32; 3]| {
        let h = (p[0].wrapping_mul(0x9e37_79b1) ^ p[1].wrapping_mul(0x85eb_ca77) ^ p[2].wrapping_mul(0xc2b2_ae3d)).wrapping_mul(0x27d4_eb2f) >> 14;
        (h as usize >> 6, 1u64 << (h & 63))
    };
    // Per piece: its box, and whether nothing but lining touches it.
    let mut piece: Vec<(Vec3, Vec3, bool)> = vec![];
    let triangles = || out.indices[start..].chunks_exact(3).enumerate();
    let mut lining: Vec<(usize, u32)> = vec![];
    for (k, t) in triangles().filter(|(_, t)| t.iter().all(|&i| dark(i))) {
        let ids = [t[0], t[1], t[2]].map(|i| {
            let p = place(i);
            let next = root.len() as u32;
            let id = *at.entry(p).or_insert(next);
            if id == next {
                root.push(next);
                let q = Vec3::from(out.vertices[i as usize].position);
                piece.push((q, q, true));
                let (word, mask) = bit(p);
                seen[word] |= mask;
            }
            id
        });
        for i in 1..3 {
            let (a, b) = (find(&mut root, ids[0]), find(&mut root, ids[i]));
            root[a as usize] = b;
        }
        lining.push((k, ids[0]));
    }
    for i in triangles().filter(|(_, t)| !t.iter().all(|&i| dark(i))).flat_map(|(_, t)| t) {
        let p = place(*i);
        let (word, mask) = bit(p);
        if seen[word] & mask != 0 {
            if let Some(&id) = at.get(&p) {
                piece[id as usize].2 = false;
            }
        }
    }
    for i in 0..root.len() as u32 {
        let (lo, hi, alone) = piece[i as usize];
        let e = &mut piece[find(&mut root, i) as usize];
        *e = (e.0.min(lo), e.1.max(hi), e.2 && alone);
    }
    let scraps = lining.iter().filter(|l| {
        let (lo, hi, alone) = piece[find(&mut root, l.1) as usize];
        alone && lo.distance(hi) < SCRAP
    });
    let gone: Vec<usize> = scraps.map(|l| l.0).collect();
    let mut kept = start;
    let mut gone = gone.into_iter().peekable();
    for k in 0..(out.indices.len() - start) / 3 {
        if gone.next_if_eq(&k).is_none() {
            out.indices.copy_within(start + k * 3..start + k * 3 + 3, kept);
            kept += 3;
        }
    }
    out.indices.truncate(kept);
}

fn nodes_n(nodes: &[Node], i: u32) -> Vec3 {
    nodes[i as usize].n
}

fn tri(out: &mut MeshBuffer, a: u32, b: u32, c: u32) {
    let p = |i: u32| out.vertices[i as usize].pos();
    if (p(b) - p(a)).cross(p(c) - p(a)).length_squared() > 1e-20 {
        out.tri(a, b, c);
    }
}

/// Leaves out slivers that turned over where flanges and skins are pushed into a tight corner.
fn tri_facing(out: &mut MeshBuffer, t: [u32; 3]) {
    let [a, b, c] = t.map(|v| &out.vertices[v as usize]);
    if (b.pos() - a.pos()).cross(c.pos() - a.pos()).dot(a.n() + b.n() + c.n()) > 0.0 {
        tri(out, t[0], t[1], t[2]);
    }
}

/// The skin faces in a grid, to keep what hangs behind the skin from coming out through it.
struct Room<'a> {
    pos: &'a [Vec3],
    quads: &'a [[u32; 4]],
    /// Lowest cell, and how many there are each way.
    low: [i32; 3],
    size: [i32; 3],
    /// The first entry of each cell; an entry is a triangle (two for each face) and the next entry.
    cells: Vec<u32>,
    entries: Vec<(u32, u32)>,
}

const CELL: f32 = 0.025;
/// Share of the free depth behind a panel that its flange may use.
const ROOM_SHARE: f32 = 0.7;

impl<'a> Room<'a> {
    fn new(pos: &'a [Vec3], quads: &'a [[u32; 4]]) -> Room<'a> {
        let used = || quads.iter().flatten().map(|&v| pos[v as usize]);
        let low = Self::cell(used().fold(Vec3::MAX, Vec3::min));
        let high = Self::cell(used().fold(Vec3::MIN, Vec3::max));
        let size = [0, 1, 2].map(|c| (high[c] - low[c] + 1).max(0));
        let mut r = Room { pos, quads, low, size, cells: vec![NONE; size.iter().product::<i32>() as usize], entries: Vec::with_capacity(quads.len() * 4) };
        for (i, q) in quads.iter().enumerate() {
            let p = q.map(|v| pos[v as usize] / CELL);
            // Both triangles have the diagonal from the first corner to the third.
            let (lo, hi) = (p[0].min(p[2]), p[0].max(p[2]));
            for (half, p) in [p[1], p[3]].into_iter().enumerate() {
                let (a, b) = (r.from_low(lo.min(p)), r.from_low(hi.max(p)));
                for x in a[0]..=b[0] {
                    for y in a[1]..=b[1] {
                        for z in a[2]..=b[2] {
                            let at = &mut r.cells[((x * size[1] + y) * size[2] + z) as usize];
                            r.entries.push(((i * 2 + half) as u32, std::mem::replace(at, r.entries.len() as u32)));
                        }
                    }
                }
            }
        }
        r
    }

    fn cell(p: Vec3) -> [i32; 3] {
        (p / CELL).floor().as_ivec3().to_array()
    }

    /// Cell of `p`, which is in units of a cell, counted from the lowest.
    fn from_low(&self, p: Vec3) -> [i32; 3] {
        let c = p.floor().as_ivec3().to_array();
        [0, 1, 2].map(|i| c[i] - self.low[i])
    }

    /// The triangles in a cell.
    fn within(&self, [x, y, z]: [i32; 3]) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        let mut next = self.cells[((x * self.size[1] + y) * self.size[2] + z) as usize];
        std::iter::from_fn(move || {
            let (id, after) = *self.entries.get(next as usize)?;
            next = after;
            let q = self.quads[id as usize / 2];
            let at = |i: usize| self.pos[q[i] as usize];
            Some(if id % 2 == 0 { [at(0), at(1), at(2)] } else { [at(0), at(2), at(3)] })
        })
    }

    /// How far to go from `p` along `d`, at most `depth`.
    fn depth(&self, p: Vec3, d: Vec3, depth: f32) -> f32 {
        self.first(p, d, depth / ROOM_SHARE, |_| true) * ROOM_SHARE
    }

    /// How far above the skin `p` lies, measured along `d`; 0 if it is not above it within `reach`.
    fn above(&self, p: Vec3, d: Vec3, reach: f32) -> f32 {
        let t = self.first(p, d, reach, |det| det > 0.0);
        if t < reach { t } else { 0.0 }
    }

    /// Way from `p` along `d` to the first face that `counts`, at most `best`. It is given a number above 0 for a face
    /// met from outside.
    fn first(&self, p: Vec3, d: Vec3, mut best: f32, counts: impl Fn(f32) -> bool) -> f32 {
        let depth = best * ROOM_SHARE;
        let (a, b) = (Self::cell(p.min(p + d * depth)), Self::cell(p.max(p + d * depth)));
        let a = [0, 1, 2].map(|i| (a[i] - self.low[i]).max(0));
        let b = [0, 1, 2].map(|i| (b[i] - self.low[i]).min(self.size[i] - 1));
        for x in a[0]..=b[0] {
            for y in a[1]..=b[1] {
                for z in a[2]..=b[2] {
                    for [q, u, v] in self.within([x, y, z]) {
                        let (e1, e2) = (u - q, v - q);
                        let h = d.cross(e2);
                        let det = e1.dot(h);
                        if det.abs() < 1e-12 || !counts(det) {
                            continue;
                        }
                        let s = (p - q) / det;
                        let k = s.cross(e1);
                        let (bu, bv, t) = (s.dot(h), d.dot(k), e2.dot(k));
                        if bu >= 0.0 && bv >= 0.0 && bu + bv <= 1.0 && t > 5.0e-4 && t < best {
                            best = t;
                        }
                    }
                }
            }
        }
        best
    }
}

/// Flanges would run into each other where three or more cuts meet, or where a crease reaches a rim, so they
/// start shallow there and deepen with the distance along the cut.
fn shallow(runs: &FxMap<u32, Vec<u32>>, pos: &[Vec3], start: impl Fn(&u32) -> bool) -> FxMap<u32, f32> {
    let mut out: FxMap<u32, f32> = FxMap::default();
    for &start in runs.keys().filter(|v| start(v)) {
        out.insert(start, JUNCTION_FLANGE);
        for &first in &runs[&start] {
            let (mut last, mut v, mut way) = (start, first, pos[start as usize].distance(pos[first as usize]));
            while way < JUNCTION_REACH && runs[&v].len() == 2 {
                let depth = out.entry(v).or_insert(f32::MAX);
                *depth = depth.min(JUNCTION_FLANGE + 0.25 * way);
                let next = runs[&v][0] + runs[&v][1] - last;
                way += pos[v as usize].distance(pos[next as usize]);
                (last, v) = (v, next);
            }
        }
    }
    out
}

struct Finisher<'a> {
    /// Normals along the seals, by vertex.
    lines: FxMap<u32, Vec3>,
    /// Underside of solid plates below each vertex: their edges end on it.
    floor: FxMap<(u32, u16), Vec3>,
    room: &'a Room<'a>,
    /// Greatest flange depth near corners where cuts meet.
    shallow: FxMap<u32, f32>,
    out: &'a mut MeshBuffer,
    base: u32,
    nodes: Vec<Node>,
    tangent: Vec<Vec3>,
    styles: &'a [Style],
    /// Directions in which v grows, as `tangent` for u.
    across: Vec<Vec3>,
    arcs: FxMap<(u32, u32, u32), Vec<u32>>,
    profiles: FxMap<(u32, bool, bool), Vec<u32>>,
    outward: FxMap<u32, Vec3>,
    pos: &'a [Vec3],
    /// Where fillets turn at cuts, by vertex and the nodes on both sides.
    apex: FxMap<(u32, u32, u32), Vec3>,
    /// Neighbours along closed cuts, to mitre the strips behind them.
    runs: FxMap<u32, Vec<u32>>,
}

impl Finisher<'_> {
    fn add(&mut self, n: Node, mat: MaterialId, t: Vec3) -> u32 {
        let part = self.styles[n.group as usize].part;
        let t = (t - n.n * t.dot(n.n)).normalize_or(n.n.any_orthonormal_vector());
        self.out.vertex(n.p, n.n, t, n.uv, mat, part) - self.base
    }
    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        for t in [[a, b, c], [a, c, d]] {
            tri_facing(self.out, t.map(|i| self.base + i));
        }
    }
    fn vert(&self, i: u32) -> Node {
        let v = &self.out.vertices[(self.base + i) as usize];
        let group = if (i as usize) < self.nodes.len() { self.nodes[i as usize].group } else { NONE as u16 };
        Node { p: v.pos(), n: v.n(), uv: Vec2::from(v.uv), group }
    }

    /// Fillet across vertex `v` from node `a` to node `b`, both ends included.
    fn arc(&mut self, v: u32, a: u32, mut b: u32) -> Vec<u32> {
        let far = b;
        if let Some(x) = self.arcs.get(&(v, a, b)) {
            return x.clone();
        }
        let (na, nb) = (self.nodes[a as usize], self.nodes[b as usize]);
        let mut ids = vec![a];
        if a == b || na.p.distance(nb.p) < MIN_FILLET {
            // Too flat for a strip: meet at the near end of whichever side the caller joins.
            for i in 1..FILLET_SEGS {
                ids.push(if i * 2 <= FILLET_SEGS { a } else { b });
            }
        } else {
            let apex = self.apex.get(&(v, a, b)).copied().unwrap_or(self.pos[v as usize]);
            let ta = self.tangent[a as usize].normalize_or_zero();
            let (mat, group) = (self.styles[na.group as usize].mat, na.group);
            // Where the texture is cut along the crease, side `a` runs on over the fillet and the seam lies at `b`.
            let (d, width) = (apex - na.p, (apex - na.p).length() + (nb.p - apex).length());
            let away = Vec2::new(d.dot(ta), d.dot(self.across[a as usize].normalize_or_zero())).normalize_or(Vec2::X);
            let on = na.uv + away * width;
            let cut = on.distance(nb.uv) > 0.6 * width;
            let end = if cut { on } else { nb.uv };
            for i in 1..FILLET_SEGS {
                let t = i as f32 / FILLET_SEGS as f32;
                let p = na.p * (1.0 - t) * (1.0 - t) + apex * 2.0 * t * (1.0 - t) + nb.p * t * t;
                let n = na.n.lerp(nb.n, t).normalize_or(na.n);
                ids.push(self.add(Node { p, n, uv: na.uv.lerp(end, t), group }, mat, ta));
            }
            if cut {
                b = self.add(Node { uv: end, group, ..nb }, mat, ta);
            }
        }
        ids.push(b);
        let rev: Vec<u32> = ids.iter().rev().copied().collect();
        self.arcs.insert((v, far, a), rev);
        self.arcs.insert((v, a, far), ids.clone());
        ids
    }

    fn fan(&mut self, lp: &[u32]) {
        let n = lp.len() as f32;
        let mut c = self.vert(lp[0]);
        c.group = self.nodes[lp[0] as usize].group;
        c.p = lp.iter().map(|&i| self.vert(i).p).sum::<Vec3>() / n;
        c.n = lp.iter().map(|&i| self.vert(i).n).sum::<Vec3>().normalize_or(c.n);
        c.uv = lp.iter().map(|&i| self.vert(i).uv).sum::<Vec2>() / n;
        let mat = self.styles[c.group as usize].mat;
        let t = self.tangent[lp[0] as usize];
        let id = self.add(c, mat, t);
        for i in 0..lp.len() {
            tri(self.out, self.base + id, self.base + lp[i], self.base + lp[(i + 1) % lp.len()]);
        }
    }

    /// Three or more cuts meet here.
    fn junction(&self, v: u32) -> bool {
        self.runs.get(&v).is_some_and(|r| r.len() > 2)
    }

    /// Rolled edge and flange below a node; row 0 is the node itself.
    fn profile(&mut self, id: u32, open: bool, seal: bool, group: u16, v0: u32) -> Vec<u32> {
        if let Some(p) = self.profiles.get(&(id, open, seal)) {
            return p.clone();
        }
        let mut v = self.vert(id);
        v.group = group;
        let s = self.styles[group as usize];
        let o = self.outward.get(&id).copied().unwrap_or(Vec3::ZERO);
        let on = (o - v.n * o.dot(v.n)).normalize_or(v.n.any_orthonormal_vector());
        let r = if open { s.open_bevel } else if seal { PANEL_BEVEL * 0.5 } else { s.roll };
        let t = v.n.cross(on);
        // The pattern runs on over the edge.
        let away = match self.tangent.get(id as usize) {
            Some(u) => Vec2::new(on.dot(u.normalize_or_zero()), on.dot(self.across[id as usize].normalize_or_zero())),
            None => Vec2::ONE,
        }
        .normalize_or(Vec2::X);
        let mut ids = vec![id];
        let mut p = v.p;
        for i in 1..=ROLL_SEGS {
            let turn = std::f32::consts::FRAC_PI_2 * i as f32 / ROLL_SEGS as f32;
            let (sin, cos) = turn.sin_cos();
            p = v.p + o * r * sin - v.n * r * (1.0 - cos);
            ids.push(self.add(Node { p, n: v.n * cos + on * sin, uv: v.uv + away * r * turn, group }, s.mat, t));
        }
        let end = self.floor.get(&(v0, group)).filter(|_| open).copied().unwrap_or_else(|| {
            p - v.n * self.room.depth(p, -v.n, (s.flange + if s.solid() { SOLID_LAP } else { 0.0 }).min(self.shallow.get(&v0).copied().unwrap_or(f32::MAX)))
        });
        let flange = p.distance(end);
        let painted = s.painted.min(flange);
        let q = p.lerp(end, painted / flange.max(1e-9));
        ids.push(self.add(Node { p: q, n: on, uv: v.uv + away * (painted + r * std::f32::consts::FRAC_PI_2), group }, s.mat, t));
        if flange > painted {
            ids.push(self.add(Node { p: q, n: on, uv: v.uv, group }, s.deep, t));
            ids.push(self.add(Node { p: end, n: on, uv: v.uv + away * flange, group }, s.deep, t));
        }
        self.profiles.insert((id, open, seal), ids.clone());
        ids
    }

    /// A triangle of the step across a crease that ends on a cut. The mitre there runs along the crease, so the step may lie
    /// edge-on to its own normals and the sign means nothing: only what clearly looks the other way is left out, and the
    /// normals of the rest lean just to the side the face looks to, or rounding would decide how it is lit.
    fn step_tri(&mut self, t: [u32; 3]) {
        let v = t.map(|i| self.out.vertices[(self.base + i) as usize]);
        let face = (v[1].pos() - v[0].pos()).cross(v[2].pos() - v[0].pos()).normalize_or_zero();
        let cos = face.dot(v.iter().map(|v| v.n()).sum::<Vec3>().normalize_or_zero());
        if cos <= -EDGE_ON {
            return;
        }
        let mut ids = t.map(|i| self.base + i);
        if cos < LEAN_BACK {
            for (id, mut v) in ids.iter_mut().zip(v) {
                let n = (v.n() + face * (LEAN_BACK - cos)).normalize();
                v.normal = oct_encode(n);
                v.tangent = oct_encode((v.t() - n * v.t().dot(n)).normalize_or(n.any_orthonormal_vector()));
                *id = self.out.vertices.len() as u32;
                self.out.vertices.push(v);
            }
        }
        tri(self.out, ids[0], ids[1], ids[2]);
    }

    /// Edge treatment along a -> b with the panel on the left.
    fn edge_strip(&mut self, a: (u32, u32), b: (u32, u32), open: bool, seal: bool, step: bool) {
        let group_of = |s: &Self, i: u32, j: u32| {
            [i, j].iter().filter(|&&x| (x as usize) < s.nodes.len()).map(|&x| s.nodes[x as usize].group).next()
        };
        let g = group_of(self, a.1, b.1).or_else(|| {
            let part = self.out.vertices[(self.base + a.1) as usize].material_part;
            self.styles.iter().position(|s| (s.mat as u32) | ((s.part.0 as u32) << 16) == part).map(|x| x as u16)
        });
        let Some(g) = g else { return };
        let (pa, pb) = (self.profile(a.1, open, seal, g, a.0), self.profile(b.1, open, seal, g, b.0));
        for i in 0..pa.len().min(pb.len()) - 1 {
            // The painted and dark parts of the flange share positions, not vertices.
            if i == ROLL_SEGS + 1 {
                continue;
            }
            let (a, b, c, d) = (pa[i + 1], pb[i + 1], pb[i], pa[i]);
            if step {
                for t in [[a, b, c], [a, c, d]] {
                    self.step_tri(t);
                }
            } else {
                self.quad(a, b, c, d);
            }
        }
    }

    /// Rubber stays with the panel that does not open, and all along a strip with the same one.
    fn carrier(&self, a: u32, b: u32) -> u16 {
        let of = |i: u32| self.nodes[i as usize].group;
        [of(a), of(b)].into_iter().min_by_key(|g| (self.styles[*g as usize].moving, *g)).unwrap()
    }

    /// Where the rubber of a seal passes under the rolled edge of the panel at `node`.
    fn rubber_edge(&self, node: u32) -> (Vec3, Vec3) {
        let v = self.nodes[node as usize];
        let o = self.outward.get(&node).copied().unwrap_or(Vec3::ZERO);
        let lap = if self.styles[v.group as usize].moving { SEAL_TOUCH } else { SEAL_LAP };
        (v.p + o * (PANEL_BEVEL * 0.5 - lap) - v.n * SEAL_DEPTH, v.n)
    }

    /// The middle of the rubber lies on the line itself, so strips that meet there close by themselves.
    fn rubber_middle(&self, v: u32) -> (Vec3, Vec3) {
        let n = self.lines[&v];
        (self.pos[v as usize] - n * SEAL_DEPTH, n)
    }

    /// Visible rubber of a glass seal along `k`; `sides` are its nodes at both ends on the right, then on the left.
    fn rubber(&mut self, k: Key, sides: [[u32; 2]; 2]) {
        let along = (self.pos[k.1 as usize] - self.pos[k.0 as usize]).normalize_or(Vec3::X);
        let group = self.carrier(sides[1][0], sides[0][0]);
        let rows = [0, 1].map(|end| {
            let at = [self.rubber_edge(sides[0][end]), self.rubber_middle([k.0, k.1][end]), self.rubber_edge(sides[1][end])];
            let u = (at[1].0 - self.pos[k.0 as usize]).dot(along);
            at.map(|(p, n)| self.add(Node { p, n, uv: Vec2::new(u, p.distance(at[0].0)), group }, MaterialId::RubberSeal, along))
        });
        for i in 0..2 {
            for t in [[rows[0][i], rows[1][i], rows[1][i + 1]], [rows[0][i], rows[1][i + 1], rows[0][i + 1]]] {
                let [a, b, c] = t.map(|i| self.base + i);
                tri(self.out, a, b, c);
            }
        }
    }

    /// Closes the rubber at `v` where a crease or another cut leaves it, between the nodes on both sides of that.
    fn rubber_corner(&mut self, v: u32, a: u32, b: u32) {
        let group = self.carrier(a, b);
        let at = [self.rubber_middle(v), self.rubber_edge(a), self.rubber_edge(b)];
        let ids = at.map(|(p, n)| self.add(Node { p, n, uv: Vec2::new(p.x - at[0].0.x, p.z - at[0].0.z), group }, MaterialId::RubberSeal, Vec3::X));
        tri(self.out, self.base + ids[0], self.base + ids[1], self.base + ids[2]);
    }

    /// Dark floor behind a shutline.
    fn gutter(&mut self, k: Key, sides: [u32; 2], tag: Tag, n: [Vec3; 2]) {
        let st = sides.map(|s| self.styles[self.nodes[s as usize].group as usize]);
        let owner = if st[0].moving && !st[1].moving { 1 } else { 0 };
        let group = self.nodes[sides[owner] as usize].group;
        let (p0, p1) = (self.pos[k.0 as usize], self.pos[k.1 as usize]);
        let along = (p1 - p0).normalize_or(Vec3::X);
        let depth = if st[0].moving == st[1].moving { st[0].flange.max(st[1].flange) + 0.0005 } else { DRAIN_DEPTH };
        let half = tag.size * 0.5 + GUTTER_LAP;
        // Two parts that open on their own have nothing between them to carry a gutter.
        if st[0].moving && st[1].moving && st[0].part != st[1].part {
            return;
        }
        // A lean panel turns straight in behind the gap and closes it by itself.
        if st[0].moving != st[1].moving && st.iter().any(|s| s.flange <= LEAN_FLANGE) {
            return;
        }
        let mut ids = [0; 4];
        for (i, (p, n, v, far)) in [(p0, n[0], k.0, k.1), (p1, n[1], k.1, k.0)].into_iter().enumerate() {
            // Points to the left face, along the mitre where the cut bends.
            let mut side = n.cross(along).normalize_or(Vec3::X);
            if let [a, b] = self.runs[&v][..] {
                let next = (self.pos[(a + b - far) as usize] - p).normalize_or_zero();
                let turn = (if i == 0 { along - next } else { along + next }).normalize_or(along);
                let m = n.cross(turn).normalize_or(side);
                side = m / m.dot(side).max(0.4);
            }
            // Where three or more cuts meet there is no room to reach under the panels.
            let half = if self.junction(v) { half - GUTTER_LAP } else { half };
            let depth = depth.min(self.shallow.get(&v).copied().unwrap_or(f32::MAX));
            for (j, s) in [-1.0, 1.0].into_iter().enumerate() {
                let clear = st[1 - j].moving && !st[j].moving;
                let half = if clear { tag.size * GUTTER_SHARE } else { half };
                let uv = Vec2::new((p - p0).length(), s * half);
                let to = side * half * s - n * depth;
                let q = p + to.normalize() * self.room.depth(p, to.normalize(), to.length());
                ids[i * 2 + j] = self.add(Node { p: q, n, uv, group }, MaterialId::MatteBlackCavity, along);
            }
        }
        self.quad(ids[0], ids[2], ids[3], ids[1]);
    }
}

/// The skins of the groups in `pick`, all of them solid plates or none. Returns the points where solid plates close their open edges.
fn skin(f: &Fine, pos: &[Vec3], room: &Room, shallow: &FxMap<u32, f32>, holes: &[bool], styles: &[Style], pick: &[bool], solid: bool, out: &mut MeshBuffer) -> FxMap<(u32, u16), Vec3> {
    let mut floor = FxMap::default();
    if f.faces.iter().any(|q| q.v.len() != 4) {
        return floor;
    }
    let skinned = |q: &&Face| !holes[q.group as usize] && styles[q.group as usize].skin.is_some() && pick[q.group as usize];
    let mut used: FxMap<(u32, u16), (Vec3, Vec2)> = FxMap::default();
    let mut rim: FxMap<Key, (u32, u16, u16)> = FxMap::default();
    for q in f.faces.iter().filter(skinned) {
        let p = |i: usize| pos[q.v[i] as usize];
        let n = (p(2) - p(0)).cross(p(3) - p(1));
        for i in 0..4 {
            let uv = q.uv[i];
            let e = used.entry((q.v[i], q.group)).or_insert((Vec3::ZERO, uv));
            e.0 += n;
            let r = rim.entry(key(q.v[i], q.v[(i + 1) % 4])).or_insert((0, q.group, q.group));
            r.0 += 1;
            r.2 = q.group;
        }
    }
    // A solid plate closes itself only at open edges: at a gap, whether a panel or a hole lies beyond it, it stays
    // back like any other skin.
    let mut around: FxMap<Key, u32> = FxMap::default();
    if solid {
        for q in f.faces.iter().filter(|q| !holes[q.group as usize]) {
            for i in 0..4 {
                *around.entry(key(q.v[i], q.v[(i + 1) % 4])).or_default() += 1;
            }
        }
    }
    // Away from the rim, into the panel: the sum of the unit directions of the rim edges at a point, and their number.
    let mut inward: FxMap<(u32, u16), (Vec3, f32)> = FxMap::default();
    for q in f.faces.iter().filter(skinned) {
        let p = |i: usize| pos[q.v[i % 4] as usize];
        let n = (p(2) - p(0)).cross(p(3) - p(1));
        for i in 0..4 {
            let k = key(q.v[i], q.v[(i + 1) % 4]);
            let r = rim[&k];
            if (r.0 == 1 || r.1 != r.2) && !(solid && around[&k] == 1 && f.tags.get(&k).is_none_or(|t| t.kind != Kind::Gap)) {
                let d = n.cross(p(i + 1) - p(i)).normalize_or_zero();
                for v in [q.v[i], q.v[(i + 1) % 4]] {
                    let e = inward.entry((v, q.group)).or_default();
                    *e = (e.0 + d, e.1 + 1.0);
                }
            }
        }
    }
    // How squarely the steepest face at a point of a solid plate looks along the normal there: 1 on a smooth
    // face, near 0 where a corner is so sharp that the full depth would come out through that face.
    let mut square: FxMap<(u32, u16), f32> = FxMap::default();
    if solid {
        for q in f.faces.iter().filter(skinned) {
            let p = |i: usize| pos[q.v[i] as usize];
            let n = (p(2) - p(0)).cross(p(3) - p(1)).normalize_or_zero();
            for v in q.v.quad() {
                let e = square.entry((v, q.group)).or_insert(1.0);
                *e = e.min(n.dot(used[&(v, q.group)].0.normalize_or_zero()));
            }
        }
    }
    let mut low: FxMap<(u32, u16), Vec3> = FxMap::default();
    let mut id: FxMap<(u32, u16), u32> = FxMap::default();
    let mut keys: Vec<_> = used.keys().copied().collect();
    keys.sort_unstable();
    for k in keys {
        let (n, uv) = used[&k];
        let s = &styles[k.1 as usize];
        let (depth, mat) = s.skin.unwrap();
        let n = n.normalize_or(Vec3::Y);
        let mut p = pos[k.0 as usize];
        // Skins sit just inside the flange.
        let back = inward.get(&k);
        if let Some(&(d, edges)) = back {
            // The same distance from every edge that meets here, so inner corners are cleared too.
            let to = (d * edges / d.length_squared().max(0.1) * SKIN_INSET).clamp_length_max(2.0 * SKIN_INSET);
            // At the end of a slit two edges face each other: hardly any way in, and none of it up through the paint.
            p += if s.solid() { (to - n * to.dot(n)) * (2.0 * d.length() / edges).min(1.0) } else { to };
        }
        if back.is_some() && !s.solid() {
            // Beside a fold the way in leads out over the paint. The depth counts from there, or the skin would stay outside.
            p -= n * room.above(p, -n, 2.0 * SKIN_INSET);
        }
        let mut depth = room.depth(p, -n, depth) * square.get(&k).map_or(1.0, |c| (c / SQUARE).clamp(0.05, 1.0));
        if s.solid() {
            // Shallow at the ends of an open edge, like any flange there.
            depth = shallow.get(&k.0).map_or(depth, |d| depth.min(*d));
            low.insert(k, p - n * depth);
            if back.is_none() {
                floor.insert(k, p - n * depth);
            }
        }
        id.insert(k, out.vertex(p - n * depth, -n, n.any_orthonormal_vector(), uv, mat, s.part));
    }
    for q in f.faces.iter().filter(skinned) {
        let i = |k: usize| id[&(q.v[k], q.group)];
        for (t, c) in [([0, 3, 2], [0, 2, 3]), ([0, 2, 1], [0, 1, 2])] {
            // In a corner tighter than the plate is thick the underside folds over, or comes out through the next face.
            let p = |k: usize| pos[q.v[c[k]] as usize];
            let u = |k: usize| low.get(&(q.v[c[k]], q.group)).copied().unwrap_or_default();
            let over = (p(1) - p(0)).cross(p(2) - p(0)).normalize_or_zero();
            if solid && over.dot((u(1) - u(0)).cross(u(2) - u(0)).normalize_or_zero()) <= FOLDED {
                continue;
            }
            tri_facing(out, t.map(i));
        }
    }
    floor
}
