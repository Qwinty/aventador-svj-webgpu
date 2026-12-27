//! Exterior shell, doors, aero, lamps, glass. Owner: worker-body-shell.
mod bay;
mod cabin;
mod edges;
mod fair;
mod finish;
mod flank;
mod front;
mod lamp;
mod mouth;
mod rear;
mod sheet;
mod shell;
mod side;
pub mod skins;
mod solid;
mod subd;
mod tail;
mod trace;
mod trunk;
mod two;
mod unseen;

use crate::MeshBuffer;
use finish::{finish, Style};
use subd::Cage;
use svj_core::{MaterialId, PartId, SurfaceVertex};

/// Subdivision levels of the master surface: 2^n segments along a cage edge.
pub const SHELL_LEVEL: usize = 4;

/// Edges of the panels around the headlamp are round enough to catch a line of light.
const NOSE_ROLL: f32 = 0.0024;

fn shell_style(group: &str) -> Style {
    let right = group.ends_with('\'');
    let side = |l, r| if right { r } else { l };
    let door = side(PartId::DoorL, PartId::DoorR);
    let paint = |part| Style::panel(part, MaterialId::BodyPaint);
    let lean = |part, mat| Style { flange: finish::LEAN_FLANGE, ..Style::panel(part, mat) };
    let glass = |part, mat| Style { flange: 0.004, skin: Some((0.004, mat)), ..Style::panel(part, mat) };
    match group.trim_end_matches('\'') {
        "hood" => Style { moving: true, roll: NOSE_ROLL, skin: Some((0.012, MaterialId::BodyPaint)), ..paint(PartId::FrontHood) },
        "nose" | "fender" | "strip" => Style { roll: NOSE_ROLL, ..paint(PartId::ShellStatic) },
        "door" => Style { moving: true, roll: NOSE_ROLL, flange: 0.0070, deep: MaterialId::BodyPaint, skin: Some((0.0095, MaterialId::BodyPaint)), ..paint(door) },
        // one closed plate, 9 mm thick: its underside ends on the flanges
        "deck" => Style { moving: true, flange: 0.0070, skin: Some((0.0090, MaterialId::CarbonTwillSatin)), ..paint(PartId::EngineDeck) },
        "frame" => Style { moving: true, skin: Some((0.012, MaterialId::CarbonTwillSatin)), ..Style::panel(PartId::EngineDeck, MaterialId::CarbonTwillGloss) },
        "dkglass" => Style { moving: true, ..glass(PartId::EngineDeck, MaterialId::EngineGlass) },
        "dglass" => Style { moving: true, deep: MaterialId::GlassEdge, painted: 0.0002, ..glass(door, MaterialId::DoorGlass) },
        "ws" | "qlight" => glass(PartId::GlazingStatic, MaterialId::WindowGlass),
        "qglass" => glass(PartId::GlazingStatic, MaterialId::WindowGlassTinted),
        "lens" => Style { flange: 0.004, ..Style::panel(PartId::LampStatic, MaterialId::LampLensClear) },
        "tlamp" => Style { flange: 0.004, ..Style::panel(PartId::LampStatic, MaterialId::LampLensClear) },
        "scoop" => Style { moving: true, ..lean(side(PartId::SideIntakeL, PartId::SideIntakeR), MaterialId::CarbonTwillGloss) },
        // its steep inner wall turns every flange straight at the engine cover
        "sfloor" => Style { flange: 0.0004, ..lean(PartId::ShellStatic, MaterialId::CarbonTwillGloss) },
        "mouth" => lean(PartId::ShellStatic, MaterialId::BodyPaint),
        "cquart" | "diff" => Style::panel(PartId::ShellStatic, MaterialId::CarbonTwillGloss),
        "blade" | "tblack" => Style::panel(PartId::ShellStatic, MaterialId::GlossBlack),
        "cowl" | "duct" => lean(PartId::ShellStatic, MaterialId::SatinBlackPlastic),
        // The door stands close behind its upper edge.
        "rocker" => Style { flange: 0.004, ..paint(PartId::ShellStatic) },
        "corner" => lean(PartId::ShellStatic, MaterialId::SatinBlackPlastic),
        "rvent" => Style::panel(PartId::ShellStatic, MaterialId::SatinBlackPlastic),
        "butt" => Style { flange: 0.025, ..paint(PartId::ShellStatic) },
        _ => paint(PartId::ShellStatic),
    }
}

const SHELL: [&str; 11] = [
    shell::HOOD, shell::NOSE, shell::FENDER, side::DOOR, side::ROCKER, side::HAUNCH, side::BUTTRESS, cabin::ROOF, cabin::GLASS, tail::DECK, tail::TAIL,
];

fn panels(level: usize, m: &mut MeshBuffer) {
    let cage = Cage::parse(&SHELL, true);
    let styles: Vec<Style> = cage.groups.iter().map(|g| shell_style(g)).collect();
    finish(&cage.refine(level), &cage.holes, &styles, m);
}

fn outer_shell(m: &mut MeshBuffer) {
    panels(SHELL_LEVEL, m);
    rear::crown(m);
}

/// The first level whose surface is faired: the shape is right, with a quarter of the points along each edge.
const SKETCH_LEVEL: usize = 2;

/// The car as one sees it from the front, long before its stages are done, for a loading screen: 0 the panels, coarse, 1 the lamps
/// on them, 2 whatever else the front stage makes. One after the other on the same `m`; what is returned is new. No stage needs it.
pub fn sketch(k: usize, m: &mut MeshBuffer) -> MeshBuffer {
    let (vertex, index) = (m.vertices.len(), m.indices.len());
    match k {
        0 => panels(SKETCH_LEVEL, m),
        1 => front::lamps_alone(m),
        _ => front::without_lamps(m),
    }
    MeshBuffer { vertices: m.vertices[vertex..].to_vec(), indices: m.indices[index..].iter().map(|i| i - vertex as u32).collect() }
}

/// The body on its way. Sides and rear are built on the shell alone, whatever else is there, so the browser builds them in
/// workers of their own while front and trunk follow the shell in the first. Only the rear cuts into the shell.
#[derive(Default)]
pub struct Stages {
    pub mesh: MeshBuffer,
    /// Numbered from their own first vertex; they join the mesh after the rear.
    pub sides: MeshBuffer,
    /// What the rear has added to the vertices of the shell, and all triangles of both. Joins the mesh as soon as it can.
    pub rear: MeshBuffer,
    /// Vertices and indices of the finished master surface, the first in `mesh`.
    shell: [usize; 2],
    /// Vertices up to the end of the front.
    front: usize,
}

/// What a stage added, numbered from its own first vertex.
pub struct Added<'a> {
    pub vertices: &'a [SurfaceVertex],
    pub indices: Vec<u32>,
}

/// The triangles over the vertices from `first` on, counted from there.
fn own(m: &MeshBuffer, first: usize) -> Vec<u32> {
    m.indices.chunks_exact(3).filter(|t| t.iter().all(|&i| i as usize >= first)).flatten().map(|i| i - first as u32).collect()
}

/// Drops the vertices that no triangle uses.
fn compact(m: &mut MeshBuffer) {
    let mut to = vec![0; m.vertices.len()];
    m.indices.iter().for_each(|&i| to[i as usize] = 1);
    let mut n = 0;
    for (i, to) in to.iter_mut().enumerate().filter(|(_, to)| **to == 1) {
        m.vertices[n] = m.vertices[i];
        *to = n as u32;
        n += 1;
    }
    m.vertices.truncate(n);
    m.indices.iter_mut().for_each(|i| *i = to[*i as usize]);
}

impl Stages {
    pub const NAMES: [&'static str; 6] = ["shell", "front", "sides", "trunk", "rear", "bay"];

    /// To build sides or rear on a finished shell.
    pub fn on(shell: MeshBuffer) -> Stages {
        Stages { shell: [shell.vertices.len(), shell.indices.len()], mesh: shell, ..Stages::default() }
    }

    /// Builds stage `k`: the shell first, the trunk after the front, the bay when all others are there.
    pub fn run(&mut self, k: usize) -> Added<'_> {
        let mut first = self.mesh.vertices.len();
        match Self::NAMES[k] {
            "shell" => {
                outer_shell(&mut self.mesh);
                self.shell = [self.mesh.vertices.len(), self.mesh.indices.len()];
            }
            "front" => {
                front::build(&mut self.mesh);
                self.front = self.mesh.vertices.len();
                #[cfg(test)]
                flank::OWN_FROM.store(self.mesh.indices.len(), std::sync::atomic::Ordering::SeqCst);
            }
            "sides" => {
                let [vertices, indices] = self.shell;
                let mut m = self.only_shell();
                flank::build(&mut m);
                let own = m.indices[indices..].iter().map(|i| i - vertices as u32).collect();
                self.sides = MeshBuffer { vertices: m.vertices.split_off(vertices), indices: own };
                return Added { vertices: &self.sides.vertices, indices: self.sides.indices.clone() };
            }
            "trunk" => trunk::build(&mut self.mesh),
            "rear" => {
                let mut m = self.only_shell();
                rear::build(&mut m);
                self.rear = MeshBuffer { vertices: m.vertices.split_off(self.shell[0]), indices: m.indices };
                self.join_rear();
            }
            _ => {
                self.join_rear();
                let m = &mut self.mesh;
                let sides = std::mem::take(&mut self.sides);
                let base = m.vertices.len() as u32;
                m.indices.extend(sides.indices.iter().map(|i| i + base));
                m.vertices.extend(sides.vertices);
                first = m.vertices.len();
                flank::liners(m, self.front);
                bay::build(m, self.shell[1]);
                skins::split(m);
                // What the stage added, before the numbers change.
                self.sides = MeshBuffer { vertices: m.vertices[first..].to_vec(), indices: own(m, first) };
                unseen::leave_out(m);
                compact(m);
                return Added { vertices: &self.sides.vertices, indices: self.sides.indices.clone() };
            }
        }
        Added { vertices: &self.mesh.vertices[first..], indices: own(&self.mesh, first) }
    }

    /// As the shell stage has left it, because of all stages only the rear changes it.
    fn only_shell(&self) -> MeshBuffer {
        let [vertices, indices] = self.shell;
        MeshBuffer { vertices: self.mesh.vertices[..vertices].to_vec(), indices: self.mesh.indices[..indices].to_vec() }
    }

    /// Puts the cut shell in the place of the whole one and the rear itself at the end, as if it had been built there.
    fn join_rear(&mut self) {
        let rear = std::mem::take(&mut self.rear);
        if rear.vertices.is_empty() {
            return;
        }
        let ([vertices, indices], base) = (self.shell, self.mesh.vertices.len());
        let after_shell = self.mesh.indices.split_off(indices);
        let last = &self.mesh.indices[indices - 3..];
        let cut = rear.indices.chunks_exact(3).position(|t| t == last).expect("the rear leaves the shell's last triangle alone") * 3 + 3;
        let moved = |i: &u32| if (*i as usize) < vertices { *i } else { *i + (base - vertices) as u32 };
        self.mesh.indices = rear.indices[..cut].iter().map(moved).chain(after_shell).chain(rear.indices[cut..].iter().map(moved)).collect();
        self.mesh.vertices.extend(rear.vertices);
    }
}

pub fn build(m: &mut MeshBuffer) {
    let mut stages = Stages::default();
    for k in 0..Stages::NAMES.len() {
        stages.run(k);
    }
    *m = stages.mesh;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Not a check: prints where the named cage points end up, for `tools/check_shape.py`.
    #[test]
    #[ignore]
    fn named_points() {
        let cage = Cage::parse(&SHELL, true);
        let fine = cage.refine(SHELL_LEVEL).pop().unwrap();
        for (name, &i) in cage.names.iter().filter(|(n, _)| !n.ends_with('\'')) {
            let p = fine.p[i as usize];
            println!("point {name} {:.5} {:.5} {:.5}", p.x, p.y, p.z);
        }
    }

    /// Not a check: triangles per area, for the report.
    #[test]
    #[ignore]
    fn triangles_per_area() {
        let mut m = MeshBuffer::default();
        build(&mut m);
        let total = m.indices.len() / 3;
        let mut shell = MeshBuffer::default();
        let cage = Cage::parse(&SHELL, true);
        let styles: Vec<Style> = cage.groups.iter().map(|g| shell_style(g)).collect();
        finish(&cage.refine(SHELL_LEVEL), &cage.holes, &styles, &mut shell);
        let outer = shell.indices.len() / 3;
        front::build(&mut shell);
        println!("shell {outer}, front {}, rear and sides {}", shell.indices.len() / 3 - outer, total - shell.indices.len() / 3);
    }
}
