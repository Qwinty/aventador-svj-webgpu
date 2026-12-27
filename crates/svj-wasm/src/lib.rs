//! C ABI for the page: geometry generation (one instance per Web Worker) and pose evaluation
//! (main thread). No wasm-bindgen; TypeScript reads linear memory directly. Coordinator-owned.
use std::cell::RefCell;
use svj_core::state::{SHARED_BYTES, SNAPSHOT_OFFSET};
use svj_core::{AudioStateSnapshot, ControlState, SurfaceVertex};
use svj_geom::{body, build_group, pack, BuildGroup, MeshBuffer, PackedGroup};
use svj_raytree::{Builder, How, Tree, Triangle};
use svj_sim::{compute_pose, powertrain::show_shift, rest_pose, Pose};

#[repr(C, align(16))]
struct Shared([u32; SHARED_BYTES / 4]);

struct State {
    body: body::Stages,
    /// Triangles of the latest stage.
    added: Vec<u32>,
    mesh: MeshBuffer,
    group: PackedGroup,
    triangles: Vec<Triangle>,
    builder: Option<Builder>,
    tree: Tree,
    header: [u32; 8],
    shared: Shared,
    pose: Pose,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        body: body::Stages::default(),
        added: vec![],
        mesh: MeshBuffer::default(),
        group: PackedGroup::default(),
        triangles: vec![],
        builder: None,
        tree: Tree::default(),
        header: [0; 8],
        shared: Shared([0; SHARED_BYTES / 4]),
        pose: rest_pose(),
    });
}

#[no_mangle]
pub extern "C" fn svj_abi_version() -> u32 {
    svj_core::ABI_VERSION
}

/// Vertices and indices as pointer and count each, at the start of the header.
fn list(header: &mut [u32; 8], vertices: &[SurfaceVertex], indices: &[u32]) {
    header[..4].copy_from_slice(&[vertices.as_ptr() as usize as u32, vertices.len() as u32, indices.as_ptr() as usize as u32, indices.len() as u32]);
}

fn show(s: &mut State) -> *const u32 {
    let g = &s.group;
    list(&mut s.header, &g.vertices, &g.indices);
    s.header[4..].copy_from_slice(&[g.nodes.as_ptr() as usize as u32, g.nodes.len() as u32, g.ranges.as_ptr() as usize as u32, g.ranges.len() as u32]);
    s.header.as_ptr()
}

/// Builds a group and returns a pointer to eight u32: vertex ptr/count, index ptr/count,
/// node ptr/count, range ptr/count. Valid until the next call. Returns 0 for an unknown id.
#[no_mangle]
pub extern "C" fn svj_build_group(id: u32) -> *const u32 {
    let Some(g) = BuildGroup::from_id(id) else { return std::ptr::null() };
    let packed = pack::pack(build_group(g));
    STATE.with_borrow_mut(|s| {
        s.group = packed;
        show(s)
    })
}

/// Builds a group for a renderer without rays: vertex ptr/count, index ptr/count, valid until the next call. The corners and
/// triangles of `svj_build_group`, but the triangles in the order they were made, not sorted by part and tree. Returns 0
/// for an unknown id.
#[no_mangle]
pub extern "C" fn svj_group_mesh(id: u32) -> *const u32 {
    let Some(g) = BuildGroup::from_id(id) else { return std::ptr::null() };
    let mesh = build_group(g);
    STATE.with_borrow_mut(|s| {
        s.mesh = mesh;
        list(&mut s.header, &s.mesh.vertices, &s.mesh.indices);
        s.header.as_ptr()
    })
}

// The body in steps, for the workers of the page that share it (web/src/geometry/body.ts). All pointers are
// valid until the next call.

/// Builds stage `k` of the body and returns what it added: vertex ptr/count, index ptr/count, name ptr/length.
/// The indices start at 0. Returns 0 when there is no such stage.
#[no_mangle]
pub extern "C" fn svj_body_stage(k: usize) -> *const u32 {
    let Some(name) = body::Stages::NAMES.get(k) else { return std::ptr::null() };
    STATE.with_borrow_mut(|s| {
        let body::Added { vertices, indices } = s.body.run(k);
        s.added = indices;
        list(&mut s.header, vertices, &s.added);
        s.header[4..6].copy_from_slice(&[name.as_ptr() as usize as u32, name.len() as u32]);
        s.header.as_ptr()
    })
}

/// `body::sketch`, its skin cut as by `svj_body_skins`: vertex ptr/count, index ptr/count. For a worker that does nothing else.
#[no_mangle]
pub extern "C" fn svj_body_sketch(k: usize) -> *const u32 {
    STATE.with_borrow_mut(|s| s.body.sides = body::sketch(k, &mut s.body.mesh));
    svj_body_skins()
}

/// The body as far as it is: vertex ptr/count, index ptr/count.
#[no_mangle]
pub extern "C" fn svj_body_mesh() -> *const u32 {
    STATE.with_borrow_mut(|s| {
        list(&mut s.header, &s.body.mesh.vertices, &s.body.mesh.indices);
        s.header.as_ptr()
    })
}

/// Room for what another worker built, to be written by the caller. 0: a mesh to go on from, for sides and rear the shell.
/// 1: the sides. 2: `body::Stages::rear`. These two join the mesh in the last stage.
#[no_mangle]
pub extern "C" fn svj_body_room(what: u32, vertices: usize, indices: usize) -> *const u32 {
    STATE.with_borrow_mut(|s| {
        let room = MeshBuffer { vertices: vec![SurfaceVertex::default(); vertices], indices: vec![0; indices] };
        let mesh = match what {
            0 => {
                s.body = body::Stages::on(room);
                &mut s.body.mesh
            }
            1 => {
                s.body.sides = room;
                &mut s.body.sides
            }
            _ => {
                s.body.rear = room;
                &mut s.body.rear
            }
        };
        list(&mut s.header, &mesh.vertices, &mesh.indices);
        s.header.as_ptr()
    })
}

/// Cuts the fixed skin of the mesh in the room for the sides into the pieces in which it leaves, as the last stage does
/// with the whole body: vertex ptr/count, index ptr/count. For a page that takes the stages one by one.
#[no_mangle]
pub extern "C" fn svj_body_skins() -> *const u32 {
    STATE.with_borrow_mut(|s| {
        body::skins::split(&mut s.body.sides);
        list(&mut s.header, &s.body.sides.vertices, &s.body.sides.indices);
        s.header.as_ptr()
    })
}

/// The part with which share `k` of `of` begins when several workers pack the body.
#[no_mangle]
pub extern "C" fn svj_body_share(k: usize, of: usize) -> usize {
    STATE.with_borrow(|s| pack::share(&s.body.mesh, k, of))
}

/// Packs the parts `from..to` of the body as it is; returns what `svj_build_group` does.
#[no_mangle]
pub extern "C" fn svj_body_pack(from: usize, to: usize) -> *const u32 {
    STATE.with_borrow_mut(|s| {
        s.group = pack::pack_parts(std::mem::take(&mut s.body).mesh, from..to);
        show(s)
    })
}

// Better ray trees (web/src/geometry/better.ts), in steps, so that the worker can rest in between.

/// Room for the triangles of the next tree, to be written by the caller.
#[no_mangle]
pub extern "C" fn svj_tree_room(triangles: usize) -> *mut Triangle {
    STATE.with_borrow_mut(|s| {
        (s.builder, s.tree) = (None, Tree::default());
        s.triangles = vec![Triangle::default(); triangles];
        s.triangles.as_mut_ptr()
    })
}

/// Works through about this many pieces of triangles. Not zero: only `svj_tree_finish` is left to do.
#[no_mangle]
pub extern "C" fn svj_tree_step(pieces: usize) -> u32 {
    STATE.with_borrow_mut(|s| {
        let triangles = &mut s.triangles;
        s.builder.get_or_insert_with(|| Builder::new(std::mem::take(triangles), How::PAGE)).step(pieces).into()
    })
}

/// Node words, places in the leaves, as pointer and count each, and the number of levels.
#[no_mangle]
pub extern "C" fn svj_tree_finish() -> *const u32 {
    STATE.with_borrow_mut(|s| {
        s.tree = s.builder.take().map(Builder::finish).unwrap_or_default();
        let Tree { nodes, order, levels } = &s.tree;
        s.header[..5].copy_from_slice(&[nodes.as_ptr() as usize as u32, nodes.len() as u32, order.as_ptr() as usize as u32, order.len() as u32, *levels as u32]);
        s.header.as_ptr()
    })
}

/// Scratch copy of the SharedArrayBuffer (wasm cannot read a foreign SAB directly).
#[no_mangle]
pub extern "C" fn svj_shared_ptr() -> *mut u32 {
    STATE.with_borrow_mut(|s| s.shared.0.as_mut_ptr())
}

/// Puts a moment of a shift that is shown, not driven, into the scratch copy; see `powertrain::show_shift`.
#[no_mangle]
pub extern "C" fn svj_show_shift(from: i32, to: i32, progress: f32) {
    STATE.with_borrow_mut(|s| {
        let bytes: &mut [u8] = bytemuck::cast_slice_mut(&mut s.shared.0);
        show_shift(bytemuck::from_bytes_mut(&mut bytes[SNAPSHOT_OFFSET..][..size_of::<AudioStateSnapshot>()]), from, to, progress);
    })
}

/// Evaluates the pose from the scratch copy; returns PART_COUNT column-major mat4x4<f32>.
#[no_mangle]
pub extern "C" fn svj_pose() -> *const f32 {
    STATE.with_borrow_mut(|s| {
        let bytes: &[u8] = bytemuck::cast_slice(&s.shared.0);
        let control: ControlState = *bytemuck::from_bytes(&bytes[..size_of::<ControlState>()]);
        let snapshot: AudioStateSnapshot =
            *bytemuck::from_bytes(&bytes[SNAPSHOT_OFFSET..][..size_of::<AudioStateSnapshot>()]);
        compute_pose(&control, &snapshot, &mut s.pose);
        s.pose.as_ptr() as *const f32
    })
}
