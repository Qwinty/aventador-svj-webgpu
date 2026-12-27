//! A split tree must hand every ray the triangles it could meet, and panes only once.
use svj_raytree::{Builder, How, Triangle, NODE_WORDS};

/// Long thin triangles across each other, every ninth one a pane, and some without any extent.
fn tangle(count: usize) -> Vec<Triangle> {
    let mut seed = 5u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    let mut point = || [random() * 4.0 - 2.0, random(), random() * 2.0 - 1.0];
    (0..count)
        .map(|i| {
            let (a, b) = (point(), point());
            let c = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * 0.4 + if k == i % 3 { 0.02 } else { 0.0 });
            Triangle { corners: if i % 50 == 0 { [a; 3] } else { [a, b, c] }, whole: u32::from(i % 9 == 0) }
        })
        .collect()
}

/// Triangles of all leaves whose boxes, and those above them, hold `p`.
fn at(nodes: &[u32], order: &[u32], p: [f32; 3], out: &mut Vec<u32>) {
    let mut open = vec![0usize];
    while let Some(n) = open.pop() {
        let w = &nodes[n * NODE_WORDS..][..NODE_WORDS];
        let byte = |k: usize| w[k / 4] >> (k % 4 * 8) & 255;
        let mut inner = 0;
        for s in (0..8).filter(|s| byte(24 + s) != 0) {
            let kind = byte(24 + s);
            let child = w[4] as usize + inner;
            let is_inner = byte(15) >> s & 1 == 1;
            inner += usize::from(is_inner);
            let inside = (0..3).all(|a| {
                let edge = |from: usize| f32::from_bits(w[a]) + byte(from + a * 8 + s) as f32 * 2f32.powi(byte(12 + a) as i32 - 127);
                // The point itself is only as exact as the arithmetic.
                p[a] >= edge(32) - 1e-6 && p[a] <= edge(56) + 1e-6
            });
            if inside && is_inner {
                open.push(child);
            } else if inside {
                out.extend((0..(kind >> 5).count_ones()).map(|k| order[(w[5] + (kind & 31) + k) as usize]));
            }
        }
    }
}

#[test]
fn every_point_of_every_triangle_lies_in_a_leaf_that_holds_it() {
    let triangles = tangle(1200);
    let tree = Builder::new(triangles.clone(), How::PAGE).finish();
    assert!(tree.order.len() > triangles.len(), "nothing was split");
    assert!(tree.levels < 20);
    let mut found = vec![];
    for (i, t) in triangles.iter().enumerate() {
        for k in 0..16 {
            let (u, v) = ((k % 4) as f32 / 3.0, (k / 4) as f32 / 3.0);
            let (u, v) = if u + v > 1.0 { (1.0 - u, 1.0 - v) } else { (u, v) };
            let p = std::array::from_fn(|a| t.corners[0][a] * (1.0 - u - v) + t.corners[1][a] * u + t.corners[2][a] * v);
            found.clear();
            at(&tree.nodes, &tree.order, p, &mut found);
            assert!(found.contains(&(i as u32)), "triangle {i} is missing at {p:?}");
        }
    }
}

#[test]
fn panes_are_never_split_and_nothing_is_lost() {
    let triangles = tangle(4000);
    let tree = Builder::new(triangles.clone(), How::PAGE).finish();
    let mut times = vec![0; triangles.len()];
    tree.order.iter().for_each(|&i| times[i as usize] += 1);
    assert!(times.iter().zip(&triangles).all(|(&n, t)| if t.whole != 0 { n == 1 } else { n > 0 }));
}

#[test]
fn steps_and_rests_change_nothing() {
    let whole = Builder::new(tangle(3000), How::PAGE).finish();
    let mut builder = Builder::new(tangle(3000), How::PAGE);
    while !builder.step(500) {}
    let tree = builder.finish();
    assert_eq!((whole.nodes, whole.order), (tree.nodes, tree.order));
    let one = Builder::new(tangle(2)[1..].to_vec(), How::PAGE).finish();
    assert_eq!((one.nodes.len(), &one.order[..]), (NODE_WORDS, &[0][..]));
}
