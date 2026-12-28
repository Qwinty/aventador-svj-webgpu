//! Scene loading and CPU ray casting shared by the preview and the check tools.
pub mod bend;
pub mod spare;

use glam::{Mat4, Vec2, Vec3};
use rayon::prelude::*;
use svj_geom::{build_group, pack, BuildGroup, PackedGroup, PartRange};
use svj_core::{gearbox, AudioStateSnapshot, ControlState};
use svj_sim::{powertrain::show_shift, Pose};

/// Reads `key=value,…`: the `--pose` option, shared with `svj-lint` so that its reports can be replayed.
pub fn set_pose_keys(keys: &str, control: &mut ControlState, snap: &mut AudioStateSnapshot) {
    for kv in keys.split(',').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').expect("key=value");
        let v: f32 = v.parse().unwrap();
        let mut add = |by: [f32; 4]| (0..4).for_each(|i| snap.suspension_travel[i] += by[i] * v);
        match k {
            "door" => control.door = [v; 2],
            "deck" => control.engine_deck = [v],
            "hood" => control.front_hood = [v],
            "xray" => control.xray = [v],
            "steer" => control.steer = [v],
            "cover" => control.start_cover = [v],
            "button" => control.start_button = [v],
            // The pedal; the plates in the intake follow `plates`.
            "throttle" => control.throttle = [v],
            "plates" => snap.throttle_effective = [v],
            "flaps" => snap.exhaust_valve = [v],
            "brake" => control.brake = [v],
            "input" => snap.input_theta = [v],
            "clutch" => snap.clutch = [v],
            "intake" => control.side_intake = [v],
            "lift" => control.nose_lift = [v],
            "raise" => control.lift = [v],
            "ala" => control.ala = [v; 4],
            "theta" => snap.crank_theta = [v],
            "wheel" => snap.wheel_angle = [v; 4],
            "roll" => snap.engine_roll = [v],
            "speed" => snap.road_speed_kmh = [v],
            // Fully engaged; with two more keys, on the way from there to another gear: `gear=2,to=3,shift=0.3`.
            "gear" => show_shift(snap, 0, v as i32, 1.0),
            "to" => snap.gear = [v as i32],
            "shift" => (snap.shift_progress, snap.shift_rods) = ([v], gearbox::rods(snap.shift_rods, snap.gear[0], v)),
            // Bump on all wheels; bump left with droop right; bump front with droop rear.
            "travel" => add([1.0; 4]),
            "lean" => add([1.0, -1.0, 1.0, -1.0]),
            "dive" => add([1.0, 1.0, -1.0, -1.0]),
            _ => panic!("unknown pose key {k}"),
        }
    }
}

pub struct Scene {
    pub groups: Vec<(BuildGroup, PackedGroup)>,
    instances: Vec<Instance>,
}

struct Instance {
    group: usize,
    range: PartRange,
    to_world: Mat4,
    to_local: Mat4,
    /// World-space box, for the linear top level.
    lo: Vec3,
    hi: Vec3,
}

#[derive(Clone, Copy)]
pub struct Hit {
    pub t: f32,
    pub position: Vec3,
    pub normal: Vec3,
    pub geometric_normal: Vec3,
    pub tangent: Vec3,
    pub uv: Vec2,
    pub material: u32,
    pub part: u32,
    /// Barycentrics, for wireframes.
    pub bary: Vec3,
}

impl Scene {
    pub fn build(groups: &[BuildGroup]) -> Self {
        Self::of(groups.par_iter().map(|&g| (g, pack::pack(build_group(g)))).collect())
    }

    /// From geometry that is already packed.
    pub fn of(groups: Vec<(BuildGroup, PackedGroup)>) -> Self {
        Self { groups, instances: Vec::new() }
    }

    /// Instantiate visible parts. `visible` receives the part id.
    pub fn set_pose(&mut self, pose: &Pose, visible: impl Fn(u32) -> bool) {
        self.instances.clear();
        for (gi, (_, g)) in self.groups.iter().enumerate() {
            for r in g.ranges.iter().filter(|r| visible(r.part)) {
                let to_world = pose[r.part as usize];
                let (a, b) = (Vec3::from(r.aabb_min), Vec3::from(r.aabb_max));
                let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
                for k in 0..8 {
                    let pick = |bit: usize, axis: usize| if k >> bit & 1 == 0 { a[axis] } else { b[axis] };
                    let p = to_world.transform_point3(Vec3::new(pick(0, 0), pick(1, 1), pick(2, 2)));
                    (lo, hi) = (lo.min(p), hi.max(p));
                }
                self.instances.push(Instance { group: gi, range: *r, to_world, to_local: to_world.inverse(), lo, hi });
            }
        }
    }

    pub fn trace(&self, o: Vec3, d: Vec3, t_max: f32) -> Option<Hit> {
        let mut best = t_max;
        let mut found: Option<(usize, u32, Vec2)> = None;
        for (ii, inst) in self.instances.iter().enumerate() {
            if !hits_box(o, d.recip(), inst.lo, inst.hi, best) {
                continue;
            }
            // Rigid (or uniformly parametrised) transform: t is preserved because d is not renormalised.
            let (lo, ld) = (inst.to_local.transform_point3(o), inst.to_local.transform_vector3(d));
            let g = &self.groups[inst.group].1;
            let r = &inst.range;
            let nodes = &g.nodes[r.first_node as usize..][..r.node_count as usize];
            let inv = ld.recip();
            let mut stack = [0u32; pack::MAX_DEPTH + 2];
            let mut sp = 1;
            while sp > 0 {
                sp -= 1;
                let n = &nodes[stack[sp] as usize];
                if !hits_box(lo, inv, n.min.into(), n.max.into(), best) {
                    continue;
                }
                if n.count == 0 {
                    stack[sp] = n.left_first;
                    stack[sp + 1] = n.left_first + 1;
                    sp += 2;
                    continue;
                }
                for tri in n.left_first..n.left_first + n.count {
                    let p = triangle(g, r, tri).map(|v| g.vertices[v as usize].pos());
                    if let Some((t, uv)) = hits_triangle(lo, ld, p, best) {
                        best = t;
                        found = Some((ii, tri, uv));
                    }
                }
            }
        }
        let (ii, tri, b) = found?;
        let inst = &self.instances[ii];
        let g = &self.groups[inst.group].1;
        let v = triangle(g, &inst.range, tri).map(|i| g.vertices[i as usize]);
        let w = Vec3::new(1.0 - b.x - b.y, b.x, b.y);
        let mix = |f: fn(&svj_core::SurfaceVertex) -> Vec3| f(&v[0]) * w.x + f(&v[1]) * w.y + f(&v[2]) * w.z;
        let normal_xf = inst.to_local.transpose();
        let gn = (v[1].pos() - v[0].pos()).cross(v[2].pos() - v[0].pos());
        let uv = |k: usize| Vec2::from(v[k].uv);
        Some(Hit {
            t: best,
            position: o + d * best,
            normal: normal_xf.transform_vector3(mix(|v| v.n())).normalize_or(Vec3::Y),
            geometric_normal: normal_xf.transform_vector3(gn).normalize_or(Vec3::Y),
            tangent: inst.to_world.transform_vector3(mix(|v| v.t())).normalize_or(Vec3::X),
            uv: uv(0) * w.x + uv(1) * w.y + uv(2) * w.z,
            material: v[0].material(),
            part: inst.range.part,
            bary: w,
        })
    }

    /// World-space bounds of the parts `keep` accepts, over actual vertices.
    pub fn bounds(&self, pose: &Pose, keep: impl Fn(u32) -> bool) -> (Vec3, Vec3) {
        let mut b = (Vec3::MAX, Vec3::MIN);
        for (_, g) in &self.groups {
            for r in g.ranges.iter().filter(|r| keep(r.part)) {
                for &i in &g.indices[r.first_index as usize..][..r.index_count as usize] {
                    let p = pose[r.part as usize].transform_point3(g.vertices[i as usize].pos());
                    b = (b.0.min(p), b.1.max(p));
                }
            }
        }
        b
    }
}

fn triangle(g: &PackedGroup, r: &PartRange, tri: u32) -> [u32; 3] {
    let i = (r.first_index + tri * 3) as usize;
    [g.indices[i], g.indices[i + 1], g.indices[i + 2]]
}

fn hits_box(o: Vec3, inv: Vec3, lo: Vec3, hi: Vec3, t_max: f32) -> bool {
    let (a, b) = ((lo - o) * inv, (hi - o) * inv);
    a.min(b).max_element().max(0.0) <= a.max(b).min_element().min(t_max)
}

fn hits_triangle(o: Vec3, d: Vec3, p: [Vec3; 3], t_max: f32) -> Option<(f32, Vec2)> {
    let (e1, e2) = (p[1] - p[0], p[2] - p[0]);
    let q = d.cross(e2);
    let det = e1.dot(q);
    if det.abs() < 1e-14 {
        return None;
    }
    let s = o - p[0];
    let u = s.dot(q) / det;
    let r = s.cross(e1);
    let v = d.dot(r) / det;
    let t = e2.dot(r) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 1e-5 && t < t_max).then_some((t, Vec2::new(u, v)))
}
