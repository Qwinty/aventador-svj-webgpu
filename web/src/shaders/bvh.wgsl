// Two-level BVH traversal and hit reconstruction.
struct Hit { t: f32, triangle: u32, u: f32, v: f32 }
const MISS = 0xffffffffu;
/// Room for what a ray puts aside in both levels of the tree: the entries of the part it is in lie on top of those of the upper
/// tree. Along no way down are there more than 19 (`tools/tree_depth.py`). One word each, or the groups of a compute
/// shader would need more than 8 KB, and fewer of them run at once. Where they lie: stack_shared.wgsl, stack_own.wgsl.
const STACK = 24;
/// An entry of the upper tree: the node in the lower bits, above them how far its box is, rounded down (`Tlas` checks that they suffice).
const TOP_NODE_BITS = 11u;

struct Surface {
  p: vec3f, material: u32,
  /// Geometric and shading normals, both facing the viewer.
  ng: vec3f, part: u32,
  n: vec3f, footprint: f32,
  t: vec3f, back: u32,
  uv: vec2f,
  /// Metres per pixel on the surface across the view; `stretch` is the foreshortened axis ratio.
  stretch: f32,
  /// Angular spread of the shading normal inside the pixel.
  spread: f32,
  rest: vec3f, edge: f32,
  /// 1 or -1: whether `uv.y` grows along `cross(ng, t)` or against it, as on mirrored parts.
  hand: f32,
}

fn vertex_position(i: u32) -> vec3f { return vec3f(vertices[i].x, vertices[i].y, vertices[i].z); }

fn box_entry(n: u32, o: vec3f, inv: vec3f, t_max: f32) -> f32 {
  let a = (tlas[n].min - o) * inv;
  let b = (tlas[n].max - o) * inv;
  let near = min(a, b);
  let far = max(a, b);
  let t0 = max(max(near.x, near.y), max(near.z, 0.0));
  let t1 = min(min(far.x, far.y), min(far.z, t_max));
  return select(INFINITY, t0, t0 <= t1 * 1.0000004);
}

fn safe_inverse(d: vec3f) -> vec3f {
  return 1.0 / select(d, vec3f(1e-12), abs(d) < vec3f(1e-12));
}

/// Transmittance collected by the last `any` trace on its way through glass.
var<private> pass_through: vec3f;

/// Triangles that rays pass by, one bit per role.
var<private> skipped_roles: u32;
/// Casings that have turned to glass: only the camera sees them, no light is lost in them.
const CASINGS = 2u;
fn glass_casings() -> bool { return frame.inside >= 0.5; }
fn skip_casings() { skipped_roles = select(0u, CASINGS, glass_casings()); }

/// Set for a closest-hit ray that looks through glass.
var<private> through_glass: bool;

/// How much light a shadow ray keeps when it crosses this pane.
fn shadow_transmittance(tri: u32) -> vec3f {
  return materials[vertices[indices[tri * 3u]].material_part & 0xffffu].transmit * 0.9;
}

/// Children of a wide node that the ray touches: inner ones as bits 24..31 in visiting order, the
/// triangles of leaf children as bits 0..23. `octant` flips slots so that nearer ones get higher bits.
///
/// The upper bits of the two references say what lies below the node (gpu/below.ts): bit 0 what stays with the mechanics,
/// the next 15 the pieces of the body, bit 16 whatever is no casing. Nothing is hit where the ray passes all of that by:
/// `hidden` as in `trace`.
struct WideHit { child_base: u32, triangle_base: u32, mask: u32, inner: u32 }
fn intersect_wide(node: u32, o: vec3f, inv: vec3f, octant: u32, t_max: f32, hidden: u32) -> WideHit {
  let n1 = wide_nodes[node].n1;
  if (hidden != 0u) {
    let below = (n1.x >> 22u) | ((n1.y >> 24u) << 10u);
    if ((below & 0xffffu & ~(hidden >> 4u)) == 0u || ((hidden & CASINGS) != 0u && (below >> 16u) == 0u)) { return WideHit(0u, 0u, 0u, 0u); }
  }
  let packed = wide_nodes[node];
  let n0 = packed.n0;
  let n2 = packed.n2;
  let n3 = packed.n3;
  let n4 = packed.n4;
  let scale = vec3f(bitcast<f32>((n0.w & 0xffu) << 23u), bitcast<f32>(((n0.w >> 8u) & 0xffu) << 23u), bitcast<f32>(((n0.w >> 16u) & 0xffu) << 23u)) * inv;
  let origin = (bitcast<vec3f>(n0.xyz) - o) * inv;
  let back = inv < vec3f(0.0);
  let x_near = select(n2.xy, n3.zw, back.x);
  let x_far = select(n3.zw, n2.xy, back.x);
  let y_near = select(n2.zw, n4.xy, back.y);
  let y_far = select(n4.xy, n2.zw, back.y);
  let z_near = select(n3.xy, n4.zw, back.z);
  let z_far = select(n4.zw, n3.xy, back.z);
  var mask = 0u;
  for (var half = 0u; half < 2u; half++) {
    let t0 = max(max(vec4f(unpack4xU8(x_near[half])) * scale.x + origin.x, vec4f(unpack4xU8(y_near[half])) * scale.y + origin.y),
      max(vec4f(unpack4xU8(z_near[half])) * scale.z + origin.z, vec4f(0.0)));
    let t1 = min(min(vec4f(unpack4xU8(x_far[half])) * scale.x + origin.x, vec4f(unpack4xU8(y_far[half])) * scale.y + origin.y),
      min(vec4f(unpack4xU8(z_far[half])) * scale.z + origin.z, vec4f(t_max)));
    let slots = unpack4xU8(n1[2u + half]);
    let index = slots & vec4u(31u);
    let bits = (slots >> vec4u(5u)) << select(index, index ^ vec4u(octant), index >= vec4u(24u));
    let hit = select(vec4u(0u), bits, t0 <= t1 * 1.0000004);
    mask |= hit.x | hit.y | hit.z | hit.w;
  }
  return WideHit(n1.x & 0x3fffffu, n1.y & 0xffffffu, mask, n0.w >> 24u);
}

/// Closest hit, or with `any` the first opaque hit found.
///
/// One loop for both levels of the tree. The graphics card runs many rays in step: with a loop per level all of them
/// wait at every part for the one that has most to do there. Here each takes its own next step: into a part, into a
/// wide node, or one triangle. A ray visits everything in the same order as with two loops.
fn trace(o: vec3f, d: vec3f, t_max: f32, any: bool) -> Hit {
  var hit = Hit(t_max, MISS, 0.0, 0.0);
  pass_through = vec3f(1.0);
  if ((frame.tlas_flags & 1u) == 1u) { return hit; }
  var hidden = skipped_roles;
  let inv = safe_inverse(d);
  var top_sp = 0;
  var sp = 0;
  // The top node to visit next, or MISS when the stack has to say.
  var node = 0u;
  // The ray inside the part it is in.
  var lo = o;
  var ld = d;
  var linv = inv;
  var octant = 0u;
  // A group is a base address, the children still to visit in the top byte, and the inner mask below.
  var group = vec2u(0u);
  // The node whose children these are. An entry put aside is its number and which children are left; the rest is read there again.
  var parent = 0u;
  // Triangles still to test: a base address and one bit each.
  var leaves = vec2u(0u);
  loop {
    if (leaves.y == 0u && group.y <= 0x00ffffffu) {
      if (sp > 0) {
        sp--;
        let entry = take_back(top_sp + sp);
        parent = entry & 0x3fffffu;
        group = vec2u(wide_nodes[parent].n1.x & 0x3fffffu, ((entry << 2u) & 0xff000000u) | (wide_nodes[parent].n0.w >> 24u));
      } else {
        if (node == MISS) {
          if (top_sp == 0) { return hit; }
          top_sp--;
          // The far child may lie behind something found since it was put aside.
          let far = take_back(top_sp);
          if (bitcast<f32>((far >> TOP_NODE_BITS) << (TOP_NODE_BITS - 1u)) >= hit.t) { continue; }
          node = far & ((1u << TOP_NODE_BITS) - 1u);
        }
        let top = tlas[node];
        node = MISS;
        if (top.count == 0u) {
          let left = top.left_first;
          let tl = box_entry(left, o, inv, hit.t);
          let tr = box_entry(left + 1u, o, inv, hit.t);
          if (min(tl, tr) < INFINITY) {
            let near_left = tl <= tr;
            node = select(left + 1u, left, near_left);
            if (max(tl, tr) < INFINITY) {
              put_aside(top_sp, select(left, left + 1u, near_left) | ((bitcast<u32>(max(tl, tr)) >> (TOP_NODE_BITS - 1u)) << TOP_NODE_BITS));
              top_sp++;
            }
          }
        } else if ((instances[top.left_first].roles & ~skipped_roles) != 0u) {
          let inst = &instances[top.left_first];
          hidden = skipped_roles | (*inst).hidden;
          lo = vec4f(o, 1.0) * (*inst).inverse;
          ld = vec4f(d, 0.0) * (*inst).inverse;
          linv = safe_inverse(ld);
          octant = select(0u, 4u, ld.x >= 0.0) | select(0u, 2u, ld.y >= 0.0) | select(0u, 1u, ld.z >= 0.0);
          group = vec2u((*inst).root, 0x80000000u);
        }
      }
    }
    if (leaves.y == 0u && group.y > 0x00ffffffu) {
      let bit = firstLeadingBit(group.y);
      let mask = group.y;
      group.y &= ~(1u << bit);
      let slot = (bit - 24u) ^ octant;
      let below = group.x + countOneBits(mask & ~(0xffffffffu << slot) & 0xffu);
      let w = intersect_wide(below, lo, linv, octant, hit.t, hidden);
      // Its siblings wait only if there is something to visit below it; most nodes at the bottom have nothing but triangles.
      if (w.mask > 0x00ffffffu) {
        if (group.y > 0x00ffffffu) { put_aside(top_sp + sp, parent | ((group.y & 0xff000000u) >> 2u)); sp++; }
        parent = below;
        group = vec2u(w.child_base, (w.mask & 0xff000000u) | w.inner);
      }
      leaves = vec2u(w.triangle_base, w.mask & 0x00ffffffu);
    }
    while (leaves.y != 0u) {
      let bit = firstTrailingBit(leaves.y);
      leaves.y &= leaves.y - 1u;
      let corner = wide_triangles[leaves.x + bit];
      // In steps of the grid. Below the exponent of 2^23 a whole number is that much more as a float, without a conversion,
      // which is slow; all differences here are exact.
      let gx = bitcast<vec3f>((corner.lower & vec3u(0x1fffffu)) | vec3u(0x4b000000u));
      let gy = bitcast<vec3f>((corner.upper & vec3u(0x1fffffu)) | vec3u(0x4b000000u));
      let gz = bitcast<vec3f>((corner.lower >> vec3u(21u)) | ((corner.upper >> vec3u(10u)) & vec3u(0x1ff800u)) | vec3u(0x4b000000u));
      let first = vec3f(gx.x, gy.x, gz.x);
      let e1 = vec3f(gx.y, gy.y, gz.y) - first;
      let e2 = vec3f(gx.z, gy.z, gz.z) - first;
      let pv = cross(ld, e2);
      let det = dot(e1, pv);
      let id = 1.0 / det;
      let tv = lo * TRIANGLE_STEPS - (first - (8388608.0 + TRIANGLE_REACH * TRIANGLE_STEPS));
      let u = dot(tv, pv) * id;
      let qv = cross(tv, e1);
      let v = dot(ld, qv) * id;
      let t = dot(e2, qv) * id / TRIANGLE_STEPS;
      if (abs(det) > 1e-9 && u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 && t < hit.t && (corner.kind & (hidden << 4u)) == 0u) {
        let tri = corner.id;
        if (any) {
          // Nearly everything is opaque: its triangle says so itself, without three more reads.
          if ((corner.kind & 1u) == 0u) { pass_through = vec3f(0.0); } else { pass_through *= shadow_transmittance(tri); }
          if (max(pass_through.x, max(pass_through.y, pass_through.z)) <= 0.02) {
            pass_through = vec3f(0.0);
            return Hit(t, tri, u, v);
          }
        } else if (!through_glass || (corner.kind & 1u) == 0u) {
          hit = Hit(t, tri, u, v);
        }
      }
      if (any) { break; }
    }
  }
}

fn transform_normal(m: mat4x4f, n: vec3f) -> vec3f {
  return cross(m[1].xyz, m[2].xyz) * n.x + cross(m[2].xyz, m[0].xyz) * n.y + cross(m[0].xyz, m[1].xyz) * n.z;
}
fn to_world(part: u32, p: vec3f) -> vec3f { return (pose[part] * vec4f(p, 1.0)).xyz; }

/// Everything a shader needs about a point on triangle `tri`. `d` is the ray direction, `cone` the
/// pixel's angular size times the distance travelled.
fn surface_at(tri: u32, u: f32, v: f32, d: vec3f, cone: f32) -> Surface {
  let a = vertices[indices[tri * 3u]];
  let b = vertices[indices[tri * 3u + 1u]];
  let c = vertices[indices[tri * 3u + 2u]];
  let w = 1.0 - u - v;
  let part = a.material_part >> 16u;
  let m = pose[part];
  let pa = vec3f(a.x, a.y, a.z);
  let pb = vec3f(b.x, b.y, b.z);
  let pc = vec3f(c.x, c.y, c.z);
  let rest = pa * w + pb * u + pc * v;
  let e1 = (m * vec4f(pb - pa, 0.0)).xyz;
  let e2 = (m * vec4f(pc - pa, 0.0)).xyz;
  var s: Surface;
  s.rest = rest;
  s.p = (m * vec4f(rest, 1.0)).xyz;
  let area = cross(e1, e2);
  let na = oct_decode(a.normal);
  let nb = oct_decode(b.normal);
  let nc = oct_decode(c.normal);
  s.n = normalize(transform_normal(m, na * w + nb * u + nc * v));
  // Slivers without an area have no side of their own. Their normal was no number, and a shadow ray made with it, whose direction then
  // was none either, passed every box and walked through the whole car: one frame of 4.5 seconds.
  s.ng = select(s.n, normalize(area), dot(area, area) > 1e-36);
  if (dot(s.ng, s.n) < 0.0) { s.ng = -s.ng; }
  s.back = 0u;
  if (dot(s.ng, d) > 0.0) {
    s.ng = -s.ng;
    s.n = -s.n;
    s.back = 1u;
  }
  // Interpolated normals can tip past the horizon on silhouettes.
  let facing = dot(s.n, d);
  if (facing > -0.01) { s.n = normalize(s.n - d * (facing + 0.01)); }
  let t = (m * vec4f(oct_decode(a.tangent) * w + oct_decode(b.tangent) * u + oct_decode(c.tangent) * v, 0.0)).xyz;
  let flat_t = t - s.n * dot(t, s.n);
  s.t = select(any_tangent(s.n), normalize(flat_t), dot(flat_t, flat_t) > 1e-8);
  s.uv = vec2f(a.u, a.v) * w + vec2f(b.u, b.v) * u + vec2f(c.u, c.v) * v;
  s.hand = select(-1.0, 1.0, ((b.u - a.u) * (c.v - a.v) - (b.v - a.v) * (c.u - a.u)) * dot(area, s.ng) >= 0.0);
  s.material = a.material_part & 0xffffu;
  s.part = part;
  s.footprint = cone;
  s.stretch = 1.0 / max(abs(dot(s.ng, d)), 0.08);
  // Normal change per metre over the triangle, times the footprint.
  let size = sqrt(max(length(area), 1e-16));
  s.spread = cone * (length(na - nb) + length(nb - nc) + length(nc - na)) / (3.0 * size);
  // At a flat angle the pixel reaches far along the view, and thin lines of light on a crest would break into teeth.
  let way = d - s.ng * dot(d, s.ng);
  let along = way * (cone * s.stretch / max(length(way), 1e-4)) / max(dot(area, area), 1e-20);
  let turn = (nb - na) * dot(cross(along, e2), area) + (nc - na) * dot(cross(e1, along), area);
  s.spread = max(s.spread, min(length(turn), 0.25));
  // But no further than its own corners do: a strip narrower than a pixel would else mirror lamps it does not face, and
  // every crease of the body had a pale line beside it.
  s.spread = min(s.spread, max(length(na - nb), max(length(nb - nc), length(nc - na))));
  let border = min(min(w * length(area) / length(e2 - e1), u * length(area) / length(e2)), v * length(area) / length(e1));
  s.edge = border / max(cone, 1e-7);
  return s;
}

fn offset_origin(s_p: vec3f, ng: vec3f, dir: vec3f) -> vec3f {
  return s_p + ng * select(-6e-5, 6e-5, dot(ng, dir) > 0.0);
}
