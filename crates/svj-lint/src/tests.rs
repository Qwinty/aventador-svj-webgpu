//! Every kind of defect planted in a small mesh must be found by its rule and by no other;
//! clean shapes must give nothing.
use crate::find::{Finding, Severity};
use glam::{Mat4, Vec2, Vec3};
use svj_core::vertex::oct_encode;
use svj_core::MaterialId as M;
use svj_core::PartId;
use svj_geom::hardware::*;
use svj_geom::{pack, BuildGroup, MeshBuffer};
use svj_preview::Scene;

const AT: Vec3 = Vec3::new(0.0, 0.6, 0.0);
/// Any part that no view leaves out or makes see-through.
const FIXED: PartId = PartId::SuspensionStatic;
const STEEL: Surf = Surf::new(M::SteelPolished, FIXED);

fn all(groups: Vec<(BuildGroup, MeshBuffer)>) -> Vec<Finding> {
    let mut scene = Scene::of(groups.into_iter().map(|(g, m)| (g, pack::pack(m))).collect());
    crate::lint(&mut scene, std::time::Instant::now()).unwrap().0
}

/// Errors and warnings; notes are for the record only.
fn loud(f: Vec<Finding>) -> Vec<Finding> {
    f.into_iter().filter(|f| f.severity != Severity::Note).collect()
}

fn lint(build: impl FnOnce(&mut MeshBuffer)) -> Vec<Finding> {
    let mut m = MeshBuffer::default();
    build(&mut m);
    loud(all(vec![(BuildGroup::Monocoque, m)]))
}

#[track_caller]
fn only(found: &[Finding], rule: &str, severity: Severity) {
    assert!(!found.is_empty(), "{rule} was not found");
    for f in found {
        assert_eq!((f.rule, f.severity), (rule, severity), "{:?} {}", f.parts, f.what);
    }
}

#[track_caller]
fn clean(found: &[Finding]) {
    assert!(found.is_empty(), "{:?}", found.iter().map(|f| (f.rule, &f.what)).collect::<Vec<_>>());
}

fn at(p: Vec3) -> Mat4 {
    Mat4::from_translation(p)
}

fn block(m: &mut MeshBuffer, s: Surf, centre: Vec3, size: Vec3) {
    bevel_box(m, s, at(centre), size, 0.001);
}

/// A sheet over 0.3 × 0.3 m facing up, with texture coordinates in metres.
fn sheet(m: &mut MeshBuffer, material: M, height: impl Fn(f32, f32) -> f32) {
    m.surface(100, 100, material, FIXED, |u, v| {
        let (z, x) = (u * 0.3, v * 0.3);
        (AT + Vec3::new(x, height(x - 0.15, z - 0.15), z), Vec2::new(x, z))
    });
}

#[test]
fn clean_shapes_give_nothing() {
    let shapes: [(&str, fn(&mut MeshBuffer)); 9] = [
        ("box", |m| block(m, STEEL, AT, Vec3::splat(0.1))),
        ("sphere", |m| sphere(m, STEEL, at(AT), 0.05, 32)),
        ("ring", |m| ring(m, STEEL, at(AT), 0.03, 0.05, 0.02, 0.001, 48)),
        ("spring between plates", |m| {
            coil_spring(m, STEEL, at(AT), 0.04, 0.008, 0.2, 6.0);
            for z in [0.0, 0.2] {
                block(m, STEEL, AT + Vec3::Z * z, Vec3::new(0.12, 0.12, 0.03));
            }
        }),
        ("gear", |m| gear_wheel(m, STEEL, at(AT), 24, 0.003, 0.02, 0.01, 0.2)),
        ("bent pipe", |m| pipe(m, STEEL, &bend(&[AT, AT + Vec3::Z * 0.2, AT + Vec3::new(0.2, 0.0, 0.2)], 0.05, 12), 0.015, 0.002, 24)),
        ("plate with holes", |m| drilled_plate(m, STEEL, at(AT), &rect(0.1, 0.06, 0.005), &[(Vec2::new(0.02, 0.0), 0.006)], 0.004, 0.0005)),
        ("bolted block", |m| {
            block(m, STEEL, AT, Vec3::splat(0.1));
            hex_bolt(m, STEEL.with(M::HardwareZinc), at(AT + Vec3::Z * 0.0499), 0.013, true);
        }),
        ("bonnet curve in gloss carbon", |m| sheet(m, M::CarbonTwillGloss, |x, z| -0.4 * x * x - 0.2 * z * z)),
    ];
    for (name, build) in shapes {
        let found = lint(build);
        assert!(found.is_empty(), "{name}: {:?}", found.iter().map(|f| (f.rule, &f.what)).collect::<Vec<_>>());
    }
}

#[test]
fn a_position_that_is_not_a_number() {
    let found = lint(|m| {
        block(m, STEEL, AT, Vec3::splat(0.1));
        m.vertices[5].position[1] = f32::NAN;
    });
    assert!(found.iter().any(|f| f.rule == "bad-value" && f.severity == Severity::Error));
}

#[test]
fn a_solid_turned_inside_out_and_its_copies() {
    let mut m = MeshBuffer::default();
    for i in 0..3 {
        sphere(&mut m, Surf::new(M::SteelPolished, PartId::Piston.nth(i)), at(AT + Vec3::X * 0.1 * i as f32), 0.03, 24);
    }
    m.indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
    let found = loud(all(vec![(BuildGroup::Internals, m)]));
    let turned: Vec<_> = found.iter().filter(|f| f.rule == "inside-out").collect();
    assert_eq!((turned.len(), turned[0].count, turned[0].severity), (1, 3, Severity::Error));
}

#[test]
fn neighbours_wound_against_each_other() {
    let found = lint(|m| {
        block(m, STEEL, AT, Vec3::splat(0.1));
        m.indices[..6].chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
    });
    assert!(found.iter().any(|f| f.rule == "winding"));
}

#[test]
fn normals_against_or_across_the_face() {
    let bent = |turn: fn(Vec3) -> Vec3| {
        lint(|m| {
            sphere(m, STEEL, at(AT), 0.05, 32);
            m.vertices.iter_mut().for_each(|v| v.normal = oct_encode(turn(v.n())));
        })
    };
    only(&bent(|n| -n), "inverted-normal", Severity::Warning);
    only(&bent(|n| n.any_orthonormal_vector()), "skewed-normal", Severity::Warning);
}

#[test]
fn coincident_faces_fight_only_where_they_show() {
    let stacked = |up: f32| {
        lint(|m| {
            block(m, STEEL, AT, Vec3::splat(0.1));
            bevel_box(m, STEEL.with(M::GlossBlack), at(AT + Vec3::new(0.0, 0.03 + up, 0.0)), Vec3::new(0.06, 0.04, 0.06), 0.001);
        })
    };
    // Tops in one plane.
    only(&stacked(0.0), "z-fight", Severity::Error);
    // A tenth of a millimetre proud.
    clean(&stacked(1e-4));
    // Standing on it: the shared faces are inside the assembly.
    clean(&stacked(0.04));
    let one_material = lint(|m| {
        block(m, STEEL, AT, Vec3::splat(0.1));
        block(m, STEEL, AT + Vec3::new(0.0, 0.03, 0.0), Vec3::new(0.06, 0.04, 0.06));
    });
    only(&one_material, "z-fight", Severity::Warning);
}

#[test]
fn a_tube_through_itself() {
    let loop_ = [Vec3::ZERO, Vec3::new(0.2, 0.0, 0.0), Vec3::new(0.2, 0.0, 0.1), Vec3::new(0.1, 0.0, 0.1), Vec3::new(0.1, 0.0, -0.1)].map(|p| p + AT);
    let found = lint(|m| {
        tube(m, STEEL, &bend(&loop_, 0.03, 10), 0.008, 20);
        for end in [loop_[0], loop_[4]] {
            block(m, STEEL, end, Vec3::splat(0.03));
        }
    });
    only(&found, "self-crossing", Severity::Warning);
}

#[test]
fn a_piece_that_touches_nothing() {
    let above = |gap: f32| {
        lint(|m| {
            block(m, STEEL, AT, Vec3::splat(0.1));
            block(m, STEEL, AT + Vec3::Y * (0.06 + gap), Vec3::splat(0.02));
        })
    };
    only(&above(0.005), "floating", Severity::Error);
    only(&above(0.0006), "floating", Severity::Warning);
    clean(&above(0.0));
}

#[test]
fn hose_that_ends_in_the_open() {
    // From a block out to `end`; what else is there is up to `more`.
    let hose_to = |end: Vec3, more: fn(&mut MeshBuffer)| {
        lint(|m| {
            block(m, STEEL, AT, Vec3::splat(0.1));
            hose(m, STEEL.with(M::HoseRubber), &spline(&[AT + Vec3::X * 0.04, AT + Vec3::X * 0.12, end], 8), 0.01);
            more(m);
        })
    };
    let end = AT + Vec3::new(0.2, 0.05, 0.0);
    let second = |m: &mut MeshBuffer| block(m, STEEL, AT + Vec3::new(0.24, 0.05, 0.0), Vec3::new(0.1, 0.1, 0.1));
    // Its clamp does not count as something it is plugged into.
    only(&hose_to(end, |_| {}), "loose-end", Severity::Error);
    clean(&hose_to(end, second));
    // On a stub that sticks out of a wall.
    clean(&hose_to(end, |m| {
        block(m, STEEL, AT + Vec3::new(0.27, 0.05, 0.0), Vec3::splat(0.1));
        pin(m, STEEL, axis(AT + Vec3::new(0.18, 0.045, 0.0), Vec3::X), 0.008, 0.06, 0.001, 20);
    }));
    // Through a thin sheet.
    clean(&hose_to(end, |m| block(m, STEEL, AT + Vec3::new(0.19, 0.05, 0.0), Vec3::new(0.004, 0.1, 0.1))));
}

#[test]
fn below_the_floor() {
    let found = lint(|m| block(m, STEEL, Vec3::new(0.0, 0.04, 0.0), Vec3::splat(0.1)));
    only(&found, "floor", Severity::Error);
    only(&lint(|m| block(m, STEEL, Vec3::new(0.0, 0.09, 0.0), Vec3::splat(0.1))), "floor", Severity::Warning);
}

#[test]
fn left_and_right_that_do_not_mirror() {
    let pair = |off: f32| {
        lint(|m| {
            block(m, Surf::new(M::SteelPolished, PartId::Upright.nth(0)), Vec3::new(0.7, 0.4, 1.35), Vec3::splat(0.1));
            block(m, Surf::new(M::SteelPolished, PartId::Upright.nth(1)), Vec3::new(-0.7, 0.4 + off, 1.35), Vec3::splat(0.1));
        })
    };
    clean(&pair(0.0));
    only(&pair(0.003), "asymmetry", Severity::Warning);
    let alone = lint(|m| block(m, Surf::new(M::SteelPolished, PartId::Upright.nth(0)), Vec3::new(0.7, 0.4, 1.35), Vec3::splat(0.1)));
    only(&alone, "asymmetry", Severity::Error);
}

/// Hub of the front left wheel, which spins about X and steers about Y.
const HUB: Vec3 = Vec3::new(0.86, 0.322, 1.35);

#[test]
fn moving_parts_that_share_space() {
    let wheel = Surf::new(M::SteelPolished, PartId::WheelSpin.nth(0));
    let upright = Surf::new(M::SteelPolished, PartId::Upright.nth(0));
    // The other side, so that nothing is missing there.
    let right = Surf::new(M::SteelPolished, PartId::Upright.nth(1));
    let flip = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
    let shaft = |m: &mut MeshBuffer| pin(m, wheel, frame(HUB - Vec3::X * 0.05, Vec3::X, Vec3::Y), 0.03, 0.1, 0.001, 48);
    // A bearing around the axis is a joint.
    clean(&lint(|m| {
        shaft(m);
        sphere(m, upright, at(HUB - Vec3::X * 0.05), 0.02, 32);
        sphere(m, right, at(flip(HUB - Vec3::X * 0.05)), 0.02, 32);
    }));
    // A bracket cutting into the wheel off the axis is not.
    let found = lint(|m| {
        pin(m, wheel, frame(HUB - Vec3::X * 0.05, Vec3::X, Vec3::Y), 0.3, 0.1, 0.001, 96);
        block(m, upright, HUB + Vec3::new(-0.055, 0.2, 0.0), Vec3::splat(0.03));
        block(m, right, flip(HUB + Vec3::new(-0.055, 0.2, 0.0)), Vec3::splat(0.03));
    });
    only(&found, "penetration", Severity::Error);
}

#[test]
fn a_collision_that_only_steering_brings_about() {
    let disc = |m: &mut MeshBuffer| pin(m, Surf::new(M::SteelPolished, PartId::WheelSpin.nth(0)), frame(HUB - Vec3::X * 0.1, Vec3::X, Vec3::Y), 0.3, 0.2, 0.001, 96);
    let found = lint(|m| {
        disc(m);
        block(m, STEEL, HUB + Vec3::new(-0.14, 0.0, 0.26), Vec3::splat(0.04));
    });
    only(&found, "collision", Severity::Error);
    assert!(found.len() == 1 && found[0].pose.contains("steer=") && !found[0].pose.contains("steer=0,"));
    clean(&lint(|m| {
        disc(m);
        block(m, STEEL, HUB + Vec3::new(-0.40, 0.0, 0.26), Vec3::splat(0.04));
    }));
}

#[test]
fn something_through_the_outer_skin() {
    let through = |depth: f32| {
        let (mut body, mut inner) = (MeshBuffer::default(), MeshBuffer::default());
        block(&mut body, Surf::new(M::BodyPaint, PartId::ShellStatic), AT, Vec3::new(0.4, 0.01, 0.4));
        block(&mut inner, STEEL, AT + Vec3::Y * (depth - 0.045), Vec3::splat(0.1));
        loud(all(vec![(BuildGroup::Body, body), (BuildGroup::Monocoque, inner)]))
    };
    only(&through(0.004), "pokes-out", Severity::Warning);
}

#[test]
fn an_open_shell_that_shows_its_inside() {
    let cup = lint(|m| lathe(m, STEEL, at(AT), &[Vec2::new(0.0, 0.0), Vec2::new(0.05, 0.0), Vec2::new(0.05, 0.1)], 48));
    only(&cup, "hollow", Severity::Warning);
    clean(&lint(|m| sheet(m, M::GoldHeatFoil, |_, _| 0.0)));
}

#[test]
fn texture_coordinates_that_the_weave_cannot_use() {
    let scaled = |k: f32| {
        lint(|m| {
            sheet(m, M::CarbonTwillGloss, |_, _| 0.0);
            m.vertices.iter_mut().for_each(|v| v.uv = v.uv.map(|x| x * k));
        })
    };
    only(&scaled(8.0), "stretched-uv", Severity::Warning);
    only(&scaled(0.0), "collapsed-uv", Severity::Warning);
    let upright = lint(|m| {
        sheet(m, M::CarbonTwillGloss, |_, _| 0.0);
        m.vertices.iter_mut().for_each(|v| v.tangent = v.normal);
    });
    only(&upright, "bad-tangent", Severity::Warning);
}

#[test]
fn a_dent_in_a_glossy_panel() {
    let dent = |deep: f32| lint(|m| sheet(m, M::CarbonTwillGloss, |x, z| -0.4 * x * x - deep * (-(x * x + z * z) / (2.0 * 0.01 * 0.01)).exp()));
    only(&dent(1e-3), "dent", Severity::Warning);
    clean(&dent(1e-4));
    // A sharp fold is a modelled edge, whichever way it goes.
    clean(&lint(|m| sheet(m, M::CarbonTwillGloss, |x, _| -0.6 * x.abs())));
}

#[test]
fn a_jump_in_shading_without_an_edge() {
    let halves = |tilt: f32| {
        lint(|m| {
            for (z0, side) in [(0.0, -1.0), (0.1, 1.0)] {
                m.surface(10, 10, M::GlossBlack, FIXED, |u, v| (AT + Vec3::new(v * 0.1, 0.0, z0 + u * 0.1), Vec2::new(v, u)));
                let n = m.vertices.len();
                m.vertices[n - 121..].iter_mut().for_each(|v| v.normal = oct_encode(Vec3::new(0.0, 1.0, side * tilt).normalize()));
            }
        })
    };
    only(&halves(0.05), "shading-seam", Severity::Warning);
    clean(&halves(0.0));
}

#[test]
fn a_hairline_crack() {
    let halves = |gap: f32| {
        lint(|m| {
            for z0 in [0.0, 0.1 + gap] {
                m.surface(10, 10, M::GlossBlack, FIXED, |u, v| (AT + Vec3::new(v * 0.1, 0.0, z0 + u * 0.1), Vec2::new(v, u)));
            }
        })
    };
    only(&halves(1e-4), "crack", Severity::Warning);
    clean(&halves(0.0));
}

#[test]
fn a_hole_in_a_window_seal() {
    // A round pane in a painted panel, rubber between them a little deeper; `short` draws its rim back over 15 mm.
    let found = |short: f32| {
        let mut m = MeshBuffer::default();
        let mut disc = |material: M, y: f32, rim: &dyn Fn(f32) -> (f32, f32)| {
            m.surface(180, 4, material, PartId::ShellStatic, |u, v| {
                let (a, (r0, r1)) = (u * std::f32::consts::TAU, rim(u));
                let (r, a) = (r0 + (r1 - r0) * v, if u == 1.0 { 0.0 } else { a });
                (AT + Vec3::new(r * a.sin(), y, r * a.cos()), Vec2::new(u, v))
            });
        };
        disc(M::WindowGlass, 0.0, &|_| (0.01, 0.1));
        disc(M::BodyPaint, 0.0, &|_| (0.112, 0.2));
        disc(M::RubberSeal, -0.0016, &|u| (if (0.5..0.525).contains(&u) { 0.0996 + short } else { 0.0996 }, 0.1124));
        m.vertices.iter_mut().for_each(|v| v.normal = oct_encode(Vec3::Y));
        crate::seal::run(&crate::model::Model::new(&[(BuildGroup::Body, pack::pack(m))]))
    };
    assert!(found(0.0).is_empty());
    let holes = found(0.004);
    assert_eq!(holes.len(), 1);
    assert!(holes[0].rule == "seal-hole" && (0.010..0.022).contains(&holes[0].size), "{} mm", holes[0].size * 1e3);
}
