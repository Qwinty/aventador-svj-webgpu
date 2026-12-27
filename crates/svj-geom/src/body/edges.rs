//! The edges of a net, found through their lower end instead of a hash table.
use super::subd::Key;

pub fn key(a: u32, b: u32) -> Key {
    if a < b { (a, b) } else { (b, a) }
}

pub struct Edges {
    /// Both ends of each edge, numbered as the faces meet them.
    pub keys: Vec<Key>,
    /// The edge behind each corner of each face, one face after the other.
    pub sides: Vec<u32>,
    /// For each vertex the edges to higher ones, higher end and number: `count` of them from `first` on.
    higher: Vec<(u32, u32)>,
    first: Vec<u32>,
    count: Vec<u32>,
}

impl Edges {
    /// `n`: number of vertices.
    pub fn new<'a>(n: usize, faces: impl Iterator<Item = &'a [u32]> + Clone) -> Edges {
        let sides = || faces.clone().flat_map(|f| (0..f.len()).map(move |i| key(f[i], f[if i + 1 < f.len() { i + 1 } else { 0 }])));
        let mut first = vec![0; n + 1];
        sides().for_each(|k| first[k.0 as usize + 1] += 1);
        (0..n).for_each(|i| first[i + 1] += first[i]);
        let mut e = Edges { keys: vec![], sides: Vec::with_capacity(first[n] as usize), higher: vec![(0, 0); first[n] as usize], count: vec![0; n], first };
        for k in sides() {
            let id = e.find(k).unwrap_or_else(|| {
                let count = &mut e.count[k.0 as usize];
                e.higher[(e.first[k.0 as usize] + *count) as usize] = (k.1, e.keys.len() as u32);
                *count += 1;
                e.keys.push(k);
                e.keys.len() - 1
            });
            e.sides.push(id as u32);
        }
        e
    }

    fn from(&self, v: u32) -> std::ops::Range<usize> {
        let first = self.first[v as usize] as usize;
        first..first + self.count[v as usize] as usize
    }

    pub fn find(&self, k: Key) -> Option<usize> {
        self.higher[self.from(k.0)].iter().find(|e| e.0 == k.1).map(|e| e.1 as usize)
    }

    /// Their numbers in the order of `keys`.
    pub fn sorted(mut self) -> (Edges, Vec<u32>) {
        let mut all = Vec::with_capacity(self.keys.len());
        for v in 0..self.count.len() as u32 {
            let own = self.from(v);
            self.higher[own.clone()].sort_unstable();
            all.extend(self.higher[own].iter().map(|e| e.1));
        }
        (self, all)
    }
}
