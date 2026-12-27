// What a ray has put aside, for compute shaders whose groups have 64 threads: in the memory of the group, which is on the chip.
// Neighbours in the group lie side by side, so 32 of them reach 32 different banks at any depth. Every entry point that
// calls `trace` sets `lane` first.
var<workgroup> aside: array<u32, STACK * 64>;
/// `local_invocation_index`.
var<private> lane: u32;
fn put_aside(at: i32, entry: u32) { aside[u32(at) * 64u + lane] = entry; }
fn take_back(at: i32) -> u32 { return aside[u32(at) * 64u + lane]; }
