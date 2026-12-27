//! Shared parametric hardware: lathe/sweep primitives, bolts, fittings, hoses, springs, extruded lettering.
//! Owner: worker-wheel-brake-susp in Wave 1; read-only library afterwards.
//!
//! # Conventions
//! - Call order is always `(mesh, surface, frame or path, sizes…)`. [`Surf`] is material + part.
//! - A frame is a `Mat4` from [`frame`], [`axis`] or [`shift`]. Local **+Z is the part's axis and
//!   points out of the surface it sits on**; z = 0 is the seat.
//! - Metres and radians. Closed 2D outlines run counter-clockwise. Lathe profiles are
//!   (radius, height), drawn up the outside and back along the top.
//! - uv is in metres; the tangent follows the turning direction (lathe), the path (sweep, tube)
//!   or local X (flat faces).
//! - Mirrored frames are fine: winding and normals follow. Lettering would read backwards though,
//!   so give text its own unmirrored frame.
//! - Give corners a small radius (`fillet`, `rounded`, the `bevel` arguments). Edges that catch
//!   light are what make a part look machined.
//!
//! ```ignore
//! let s = Surf::new(MaterialId::AluminumMachined, PartId::EngineExternal);
//! let seat = axis(Vec3::new(0.1, 0.7, -1.0), Vec3::Y);
//! washer(m, s, seat, 0.004, 0.009, 0.0015);
//! hex_bolt(m, s.with(MaterialId::HardwareZinc), shift(seat, 0.0, 0.0, 0.0015), 0.013, false);
//! text(m, s, frame(p, Vec3::Y, -Vec3::Z), "V12", &TextStyle::block(0.012, 0.0006));
//! ```
pub mod density;
mod parts;
pub mod shape;
mod solid;
mod text;

pub use parts::*;
pub use shape::*;
pub use solid::*;
pub use text::*;

use crate::MeshBuffer;
use core::f32::consts::{PI, TAU};
use glam::{Mat4, Vec2, Vec3};
use svj_core::{MaterialId, PartId};

/// Every primitive and glyph laid out on a board in the XY plane, facing +Z, about 1.0 × 0.6 m
/// around `at`. For visual checks of the library.
pub fn sample_sheet(m: &mut MeshBuffer, part: PartId, at: Vec3) {
    use MaterialId as M;
    let s = Surf::new(M::AluminumMachined, part);
    let f = |x: f32, y: f32| Mat4::from_translation(at + Vec3::new(x, y, 0.0));
    let p = |x: f32, y: f32, z: f32| at + Vec3::new(x, y, z);
    bevel_box(m, s.with(M::TestGrey18), f(0.0, 0.0) * Mat4::from_translation(Vec3::new(0.0, 0.0, -0.006)), Vec3::new(1.04, 0.62, 0.012), 0.003);

    let ink = s.with(M::PlaqueSilver);
    let block = TextStyle::block(0.034, 0.003);
    text(m, ink, f(0.0, 0.275), "ABCDEFGHIJKLMNOPQRSTUVWXYZ", &block);
    text(m, ink, f(-0.21, 0.222), "0123456789 -+/.:'()Ö", &block);
    text(m, ink, f(0.30, 0.222), "P ZERO CORSA", &TextStyle { weight: 0.24, width: 1.3, slant: 0.2, height: 0.028, ..block });
    text(m, s.with(M::BadgeGold), f(-0.22, 0.135), "Lamborghini", &TextStyle::script(0.082, 0.003));
    text(m, ink, f(0.31, 0.150), "PIRELLI", &TextStyle { weight: 0.23, width: 1.45, height: 0.042, ..block });

    let zinc = s.with(M::HardwareZinc);
    let row = 0.035;
    hex_bolt(m, zinc, f(-0.47, row), 0.030, true);
    hex_bolt(m, zinc, f(-0.41, row), 0.030, false);
    torx_bolt(m, s.with(M::HardwareBlackOxide), f(-0.35, row), 0.018);
    socket_bolt(m, s.with(M::HardwareBlackOxide), f(-0.29, row), 0.016);
    washer(m, zinc, f(-0.23, row), 0.010, 0.020, 0.003);
    hex_nut(m, zinc, f(-0.17, row), 0.018);
    let tilt = Mat4::from_rotation_x(-0.9);
    gear_wheel(m, s, shift(f(-0.08, row), 0.0, 0.0, 0.018) * Mat4::from_rotation_x(-0.5), 28, 0.0025, 0.016, 0.012, 0.25);
    spline_shaft(m, s.with(M::SteelPolished), f(0.01, row - 0.02) * tilt, 18, 0.018, 0.045);
    bellows(m, s.with(M::HoseRubber), f(0.09, row - 0.02) * tilt, 0.016, 0.024, 0.06, 5, 0.007);
    let holes: Vec<(Vec2, f32)> = (0..10).map(|i| (Vec2::from_angle(i as f32 * TAU / 10.0) * 0.016 - v2(0.018, 0.0), 0.0032)).collect();
    drilled_plate(m, s, f(0.19, row), &hull(&[(v2(-0.022, 0.0), 0.034), (v2(0.030, 0.0), 0.018)], 40), &holes, 0.006, 0.0012);
    bevel_box(m, s.with(M::AnodizedRed), f(0.31, row) * Mat4::from_rotation_y(0.5) * Mat4::from_rotation_x(0.4), Vec3::new(0.05, 0.05, 0.04), 0.005);
    sphere(m, s.with(M::SteelPolished), f(0.39, row) * Mat4::from_translation(Vec3::Z * 0.022), 0.022, 28);
    pipe(m, s.with(M::TitaniumRaw), &bend(&[p(0.45, row - 0.03, 0.012), p(0.45, row + 0.02, 0.012), p(0.49, row + 0.02, 0.04)], 0.02, 6), 0.012, 0.0015, 24);

    let low = -0.085;
    let lying = f(-0.48, low) * Mat4::from_rotation_y(PI * 0.5) * Mat4::from_translation(Vec3::new(-0.034, 0.0, 0.0));
    coil_spring(m, s.with(M::SpringOhlinsYellow), lying, 0.030, 0.005, 0.20, 8.0);
    lathe(m, s, shift(lying, 0.0, 0.0, 0.26), &fillet(&[(v2(0.0, 0.0), 0.0), (v2(0.03, 0.0), 0.003), (v2(0.03, 0.03), 0.006), (v2(0.016, 0.04), 0.006), (v2(0.016, 0.08), 0.002), (v2(0.0, 0.08), 0.0)], 4, false), 48);
    tube(m, s.with(M::SteelDark), &bend(&[p(-0.10, low - 0.03, 0.012), p(-0.04, low + 0.04, 0.012), p(0.04, low - 0.03, 0.012), p(0.10, low + 0.04, 0.012)], 0.03, 8), 0.007, 16);
    through_bolt(m, zinc, f(0.17, low + 0.02) * Mat4::from_rotation_y(PI * 0.5) * Mat4::from_translation(Vec3::new(-0.018, 0.0, 0.03)), 0.014, 0.05);
    thread(m, zinc, f(0.24, low - 0.02) * tilt, 0.012, 0.045, 0.004);
    sweep_scaled(m, s.with(M::AluminumForged), &spline(&[p(0.29, low, 0.02), p(0.37, low + 0.03, 0.03), p(0.47, low, 0.02)], 10), &i_beam(0.030, 0.022, 0.007), Vec3::Z, |t| Vec2::splat(1.0 - 0.35 * (t * PI).sin()));

    let deep = -0.21;
    hose(m, s.with(M::HoseRubber), &spline(&[p(-0.47, deep, 0.02), p(-0.36, deep + 0.05, 0.03), p(-0.24, deep - 0.04, 0.02), p(-0.12, deep, 0.02)], 14), 0.013);
    braided_line(m, s, &spline(&[p(-0.04, deep, 0.016), p(0.08, deep + 0.04, 0.03), p(0.20, deep - 0.03, 0.02), p(0.32, deep + 0.02, 0.016)], 14), 0.008);
    an_fitting(m, s, f(0.40, deep) * tilt, 0.010);
}

/// I-section for forged links: overall width and height, web thickness. All corners rounded.
pub fn i_beam(w: f32, h: f32, web: f32) -> Vec<Vec2> {
    let (x, y, t) = (w * 0.5, h * 0.5, web * 0.5);
    let f = (h * 0.30).min(x * 0.6);
    let (a, b) = (web * 0.25, web * 0.45);
    // Flanges stand at ±x, the web is thin in y.
    let c = [
        (v2(-x, -y), a), (v2(-x + f, -y), a), (v2(-x + f * 1.5, -t), b), (v2(x - f * 1.5, -t), b), (v2(x - f, -y), a), (v2(x, -y), a),
        (v2(x, y), a), (v2(x - f, y), a), (v2(x - f * 1.5, t), b), (v2(-x + f * 1.5, t), b), (v2(-x + f, y), a), (v2(-x, y), a),
    ];
    fillet(&c, 2, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every directed edge must be matched by its reverse, by position: closed and consistently wound.
    fn open_edges(m: &MeshBuffer) -> usize {
        let key = |i: u32| m.vertices[i as usize].position.map(|c| (c * 1e6).round() as i64);
        let mut n: std::collections::HashMap<_, i32> = Default::default();
        for t in m.indices.chunks_exact(3) {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let (a, b) = (key(t[a]), key(t[b]));
                if a != b {
                    *n.entry((a, b)).or_default() += 1;
                    *n.entry((b, a)).or_default() -= 1;
                }
            }
        }
        n.values().filter(|&&v| v > 0).count()
    }

    fn volume(m: &MeshBuffer) -> f32 {
        let p = |i: u32| m.vertices[i as usize].pos();
        m.indices.chunks_exact(3).map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2])))).sum::<f32>() / 6.0
    }

    #[test]
    fn solids_are_closed_and_wound_outwards() {
        let s = Surf::new(MaterialId::AluminumMachined, PartId::TestRig);
        let at = axis(Vec3::new(0.1, 0.2, 0.3), Vec3::new(1.0, 2.0, -0.5));
        let mirror = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)) * at;
        let path = bend(&[Vec3::ZERO, Vec3::X * 0.1, Vec3::new(0.1, 0.1, 0.05)], 0.03, 4);
        type Make<'a> = Box<dyn Fn(&mut MeshBuffer) + 'a>;
        let solids: Vec<(&str, Make, f32)> = vec![
            ("pin", Box::new(|m| pin(m, s, at, 0.02, 0.05, 0.001, 48)), 6.2e-5),
            ("mirrored pin", Box::new(|m| pin(m, s, mirror, 0.02, 0.05, 0.001, 48)), 6.2e-5),
            ("ring", Box::new(|m| ring(m, s, at, 0.01, 0.02, 0.05, 0.001, 48)), 4.7e-5),
            ("box", Box::new(|m| bevel_box(m, s, at, Vec3::new(0.04, 0.05, 0.06), 0.002)), 1.19e-4),
            ("plate", Box::new(|m| drilled_plate(m, s, at, &rect(0.1, 0.06, 0.01), &[(Vec2::ZERO, 0.01), (v2(0.03, 0.0), 0.008)], 0.01, 0.001)), 5.4e-5),
            ("tube", Box::new(|m| tube(m, s, &path, 0.01, 24)), 6.0e-5),
            ("i-beam", Box::new(|m| sweep(m, s, &path, &i_beam(0.03, 0.02, 0.006), Vec3::Z)), area(&i_beam(0.03, 0.02, 0.006)) * path.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>()),
            ("gear", Box::new(|m| gear_wheel(m, s, at, 20, 0.002, 0.01, 0.01, 0.3)), 9.0e-6),
            ("letter O", Box::new(|m| text(m, s, at, "O", &TextStyle::block(0.03, 0.003))), 0.0),
        ];
        for (name, make, want) in solids {
            let mut m = MeshBuffer::default();
            make(&mut m);
            m.validate().unwrap();
            let v = volume(&m);
            if want > 0.0 {
                assert_eq!(open_edges(&m), 0, "{name} has open edges");
                assert!((v / want - 1.0).abs() < 0.12, "{name}: volume {v:e}, expected {want:e}");
            }
            let flipped = m.indices.chunks_exact(3).filter(|t| {
                let q = [0, 1, 2].map(|k| m.vertices[t[k] as usize]);
                let g = (q[1].pos() - q[0].pos()).cross(q[2].pos() - q[0].pos());
                g.length() > 1e-12 && q.iter().map(|v| v.n()).sum::<Vec3>().dot(g) < 0.0
            });
            assert_eq!(flipped.count(), 0, "{name} has inverted normals");
        }
    }

    #[test]
    fn sample_sheet_is_valid() {
        let mut m = MeshBuffer::default();
        sample_sheet(&mut m, PartId::TestRig, Vec3::ZERO);
        m.validate().unwrap();
        assert!(m.indices.len() / 3 < 80_000, "{}", m.indices.len() / 3);
    }
}
