// What a ray has put aside, for fragment shaders, which have no memory of a group, and for groups of another size than 64.
var<private> aside: array<u32, STACK>;
fn put_aside(at: i32, entry: u32) { aside[at] = entry; }
fn take_back(at: i32) -> u32 { return aside[at]; }
