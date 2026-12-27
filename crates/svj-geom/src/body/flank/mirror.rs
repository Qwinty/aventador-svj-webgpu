//! Door mirror: carbon cap over a black shell, glass in a recess, two-piece slanted arm on a gasket.
//! Corners solved from four film frames (an unpublished file): one arched panel from the
//! top edge down to a straight front crease, a three-cornered facet at each end, a shell below.
//! None of the photographed cars has an indicator here.
use super::super::finish::Style;
use super::super::solid::{inset, prism};
use super::kit::{Field, Net};
use super::{facing, FINE};
use crate::engine_bay::loft::{solid, Facets};
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Vec2, Vec3};
use svj_core::{dims, MaterialId as M, PartId as P};

/// Foot of the arm on the door's shoulder, seen from above.
const FOOT: Vec2 = Vec2::new(0.9205, 0.742);
/// The outer end of the glass trails the inner one, and its top overhangs.
const SWEEP: f32 = -0.46;
const TILT: f32 = -0.30;

/// Corners of the rear rim from the inner top one round the bottom to the outer top one, as distances
/// outwards and upwards from the foot. How far back they lie follows from `SWEEP` and `TILT`.
const REAR: [(&str, [f32; 2]); 9] = [
    ("A", [0.0215, 0.2100]),
    ("G", [-0.0075, 0.1800]),
    ("B", [-0.0215, 0.1395]),
    ("C", [0.0025, 0.1100]),
    ("D", [0.1880, 0.1140]),
    ("E", [0.2150, 0.1560]),
    ("H", [0.2010, 0.1850]),
    ("F", [0.1780, 0.2040]),
    ("T", [0.0998, 0.2085]),
];
/// The other corners, from the foot: middle of the cap's two edges and between them, front crease, front of the belly.
const FRONT: [(&str, [f32; 3]); 9] = [
    ("Mi", [0.0320, 0.1950, 0.0880]),
    ("Mo", [0.1830, 0.1890, 0.0230]),
    ("Mm", [0.1080, 0.1960, 0.0580]),
    ("Pi", [0.0420, 0.1400, 0.1480]),
    ("Pm", [0.1145, 0.1470, 0.1090]),
    ("Po", [0.1870, 0.1535, 0.0670]),
    ("Qi", [0.0470, 0.0870, 0.0740]),
    ("Qm", [0.1120, 0.0940, 0.0480]),
    ("Qo", [0.1800, 0.1050, 0.0160]),
];
const RIM: f32 = 0.0065;
/// Straight in between the two end facets, which run towards each other.
const RECESS: f32 = 0.0085;

pub fn build(m: &mut MeshBuffer, door: &Field) {
    let foot = door.on(Vec3::new(FOOT.x, 0.0, FOOT.y)).p;
    let half = dims::WIDTH_MIRRORS * 0.5;
    let place = |[out, up]: [f32; 2]| foot + Vec3::new(out, up, -0.0620 + SWEEP * (out - 0.2150) + TILT * (up - 0.1500));

    let mut net = Net::default();
    let names = REAR.map(|r| r.0);
    for (n, q) in REAR {
        net.point(format!("{n}0"), place(q));
    }
    for (n, q) in FRONT {
        net.point(n, foot + Vec3::from(q));
    }
    // The glass faces the driver's side of the tail; its plane contains all rear corners.
    let rear: Vec<Vec3> = REAR.iter().map(|r| place(r.1)).collect();
    let rear = facing(rear, -Vec3::Z);
    let inner = inset(&rear, RIM);
    let across = Vec3::new(1.0, 0.0, SWEEP).normalize();
    let ahead = facing_ahead(&rear);
    // `facing` may have reversed the order, so look the rim corners up by position.
    let own = |p: Vec3| rear.iter().position(|q| q.distance(p) < 1e-6).unwrap();
    for (n, q) in REAR {
        let k = own(place(q));
        net.point(format!("r{n}"), inner[k]);
        net.point(format!("g{n}"), inner[k] + Vec3::new(0.20, -0.10, 1.0) * RECESS);
    }
    for i in 0..names.len() {
        let (a, b) = (names[i], names[(i + 1) % names.len()]);
        net.ops(&format!("f rim {a}0 {b}0 r{b} r{a}\nf rec r{a} r{b} g{b} g{a}"));
    }
    net.ops("f rec gA gG gB gC gD gE gH gF gT");
    net.ops("f cap A0 Mi Mm T0\nf cap T0 Mm Mo F0\nf cap Mi Pi Pm Mm\nf cap Mm Pm Po Mo\nf cap A0 G0 Mi\nf cap G0 B0 Pi Mi\nf cap F0 Mo H0\nf cap H0 Mo Po E0");
    net.ops("f low E0 Po Qo D0\nf low Po Pm Qm Qo\nf low Pm Pi Qi Qm\nf low Pi B0 C0 Qi\nf low C0 D0 Qo Qm Qi");
    net.ops("c 2.2 A0 G0 B0 C0 D0 E0 H0 F0 T0 A0\nc 1.0 rA rG rB rC rD rE rH rF rT rA\nc 1.0 gA gG gB gC gD gE gH gF gT gA");
    net.ops("c 5 A0 Mi Pi\nc 5 F0 Mo Po\nc 1.6 E0 Po Pm Pi B0\nc 6 D0 Qo");
    net.ops("k A0 G0 B0 C0 D0 E0 H0 F0 rA rG rB rC rD rE rH rF gA gG gB gC gD gE gH gF Pi Po");
    let part = P::DoorL;
    let mut housing = MeshBuffer::default();
    net.build(&mut housing, false, 3, |g| {
        let mat = match g {
            "cap" => M::CarbonTwillGloss,
            "low" => M::GlossBlack,
            _ => M::SatinBlackPlastic,
        };
        Style { flange: 0.005, ..Style::panel(part, mat) }
    });
    // Subdivision pulls the tip in a little; put it back on the overall width.
    let tip = housing.aabb().1.x;
    super::cloth::drape(&mut housing, M::CarbonTwillGloss, across, Vec3::Y);
    let out = Vec3::X * (half - tip);
    m.append(&housing, glam::Mat4::from_translation(out));

    let glass: Vec<Vec3> = inset(&inner, 0.0030).iter().map(|p| *p + ahead * 0.0045 + out).collect();
    prism(m, &glass, 0.0045, 0.0009, M::MirrorGlass, part);
    stalk(m, door, foot);
}

/// Forwards, square to the plane of the rear corners.
fn facing_ahead(rear: &[Vec3]) -> Vec3 {
    -super::area_normal(rear).normalize()
}

fn stalk(m: &mut MeshBuffer, door: &Field, foot: Vec3) {
    let part = P::DoorL;
    let top = foot + Vec3::new(0.0300, 0.118, 0.0740);
    // Flat-sided blade with chamfered ends. Half widths across and along the car.
    let ring = |t: f32, grow: f32| -> Vec<Vec3> {
        let c = foot.lerp(top, t);
        // Above the joint the neck tapers, so that it passes ahead of the mirror glass.
        let (w, l) = (0.0200 + 0.0030 * t * t + grow, 0.0400 - 0.0040 * t * t - 0.0550 * (t - 0.80).max(0.0) + grow);
        [(-0.30, 1.0), (0.42, 0.96), (1.0, 0.42), (0.96, -0.55), (0.45, -1.0), (-0.38, -1.0), (-0.90, -0.60), (-1.0, 0.35)].map(|(x, z)| c + Vec3::new(x * w, 0.0, z * l)).to_vec()
    };
    let slope = (top - foot) / (top.y - foot.y);
    // Slides a ring along the stalk onto the door, `lift` above it.
    let land = |r: Vec<Vec3>, lift: f32| -> Vec<Vec3> {
        r.iter()
            .map(|&p| {
                let mut q = p;
                for _ in 0..6 {
                    q = p + slope * (door.on(q).p.y - p.y);
                }
                q + slope * lift
            })
            .collect()
    };
    let f = Facets { ru: 0.0070, rv: 0.004, step: FINE };
    let s = Surf::new(M::GlossBlack, part);
    solid(m, s.with(M::RubberSeal), &[land(ring(0.0, 0.0018), -0.004), land(ring(0.0, 0.0018), 0.0016), land(ring(0.0, 0.0002), 0.0024)], Facets { rv: 0.0006, ..f });
    solid(m, s, &[land(ring(0.0, 0.0), 0.0010), ring(0.34, 0.0), ring(0.678, 0.0), ring(0.686, -0.0012)], Facets { rv: 0.0010, ..f });
    solid(m, s.with(M::MatteBlackCavity), &[ring(0.675, -0.0035), ring(0.705, -0.0035)], f);
    solid(m, s, &[ring(0.694, -0.0012), ring(0.702, 0.0), ring(0.80, 0.0005), ring(0.92, -0.0010), ring(1.12, -0.0045)], Facets { rv: 0.0010, ..f });
}
