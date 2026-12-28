//! Procedural geometry. Each build group is generated independently (one Web Worker each).
//! Module ownership: docs/ORCHESTRATION.md §2. This file, `mesh.rs` and `pack.rs` are the
//! coordinator's; owners fill in their own module's `build`.
pub mod body;
mod brake_lines;
pub mod brakes;
pub mod buried;
pub mod cockpit;
pub mod cutaway;
pub mod door_opening;
pub mod engine_bay;
pub mod hardware;
mod lift;
pub mod mesh;
pub mod monocoque;
pub mod pack;
#[cfg(test)]
mod connected;
mod steering;
pub mod suspension;
pub mod test_rig;
pub mod wheels;

pub use mesh::MeshBuffer;
pub use pack::{BvhNode, PackedGroup, PartRange};

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildGroup {
    TestRig = 0,
    Wheels = 1,
    Brakes = 2,
    Suspension = 3,
    Body = 4,
    EngineBay = 5,
    Monocoque = 6,
    Cutaway = 7,
    Cockpit = 8,
    /// What shows only when one looks inside (`XrayOnly`). It goes on to the graphics card when somebody wants to.
    Internals = 9,
}

impl BuildGroup {
    pub const ALL: [(BuildGroup, &'static str); 10] = [
        (Self::TestRig, "test_rig"),
        (Self::Wheels, "wheels"),
        (Self::Brakes, "brakes"),
        (Self::Suspension, "suspension"),
        (Self::Body, "body"),
        (Self::EngineBay, "engine_bay"),
        (Self::Monocoque, "monocoque"),
        (Self::Cutaway, "cutaway"),
        (Self::Cockpit, "cockpit"),
        (Self::Internals, "internals"),
    ];
    pub fn from_id(id: u32) -> Option<Self> {
        Self::ALL.get(id as usize).map(|g| g.0)
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|g| g.1 == name).map(|g| g.0)
    }
}

pub fn build_group(group: BuildGroup) -> MeshBuffer {
    let mut m = MeshBuffer::default();
    match group {
        BuildGroup::TestRig => test_rig::build(&mut m),
        BuildGroup::Wheels => wheels::build(&mut m),
        BuildGroup::Brakes => brakes::build(&mut m),
        BuildGroup::Suspension => {
            suspension::build(&mut m);
            lift::build(&mut m);
        }
        BuildGroup::Body => body::build(&mut m),
        BuildGroup::EngineBay => engine_bay::build(&mut m),
        BuildGroup::Monocoque => monocoque::build(&mut m),
        BuildGroup::Cutaway => cutaway::build(&mut m),
        BuildGroup::Cockpit => cockpit::build(&mut m),
        BuildGroup::Internals => cutaway::internals(&mut m),
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use svj_core::XrayRole;

    /// Every group must stay structurally valid whoever edits it.
    #[test]
    fn all_groups_are_well_formed() {
        for (g, name) in BuildGroup::ALL {
            let m = build_group(g);
            m.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
            let packed = pack::pack(m);
            let tris: u32 = packed.ranges.iter().map(|r| r.index_count / 3).sum();
            assert_eq!(tris as usize * 3, packed.indices.len(), "{name}");
        }
    }

    /// The page draws the car without `Internals` until somebody looks inside.
    #[test]
    fn what_shows_only_inside_is_a_group_of_its_own() {
        for (g, name) in &BuildGroup::ALL[1..] {
            let m = build_group(*g);
            let inside = m.vertices.iter().filter(|v| v.part().info().2 == XrayRole::XrayOnly).count();
            match g {
                BuildGroup::Internals => assert_eq!(inside, m.vertices.len()),
                // The air filters: next to nothing.
                BuildGroup::EngineBay => assert!(inside < 3000, "{inside}"),
                _ => assert_eq!(inside, 0, "{name}"),
            }
        }
    }

    /// A hole that crosses the outline of its plate is filled or torn without a word (`triangulate`).
    #[test]
    fn no_plate_loses_a_hole() {
        for (g, _) in BuildGroup::ALL {
            build_group(g);
        }
        let spoilt = hardware::SPOILT.lock().unwrap().clone();
        // `shape.rs` spoils one on purpose in its own test.
        let new: Vec<_> = spoilt.iter().filter(|f| !f.contains("hardware/shape.rs")).collect();
        assert!(new.is_empty(), "a hole crosses its outline in {new:?}: make the plate wider or cut it around the hole");
    }
}
