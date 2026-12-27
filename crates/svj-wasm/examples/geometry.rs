//! Prints how long every build group takes natively, and a hash of what comes out. For changes that must not alter
//! the car: `cargo run --release -p svj-wasm --example geometry` before and after, then compare the last column.
//! `web/scripts/geometry.mjs` does the same for the wasm module.
use std::time::Instant;
use svj_geom::{build_group, pack, BuildGroup};

fn fnv(bytes: &[u8], h: u64) -> u64 {
    bytes.iter().fold(h, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

fn main() {
    let only: Vec<String> = std::env::args().skip(1).collect();
    for (g, name) in BuildGroup::ALL.into_iter().filter(|g| only.is_empty() || only.iter().any(|o| o == g.1)) {
        let start = Instant::now();
        let mesh = build_group(g);
        let built = start.elapsed();
        let p = pack::pack(mesh);
        let packed = start.elapsed() - built;
        let parts: [&[u8]; 4] = [bytemuck::cast_slice(&p.vertices), bytemuck::cast_slice(&p.indices), bytemuck::cast_slice(&p.nodes), bytemuck::cast_slice(&p.ranges)];
        let hash = parts.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| fnv(b, h));
        println!("{name:<11} build {:>6} ms  pack {:>5} ms  {:>8} triangles  {hash:016x}", built.as_millis(), packed.as_millis(), p.indices.len() / 3);
    }
}
