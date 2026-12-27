//! Aircraft-style switch rack: under a gloss barrel, toggles with a bright U round a dished face, a sloping key under each,
//! and gloss ribs between them that bow outwards.
use super::glyph::glyph;
use super::kit::*;
use crate::hardware::*;
use crate::MeshBuffer;
use glam::{Mat4, Vec2, Vec3};
use svj_core::MaterialId as M;

/// Place and size of a rack: local x runs along the row, y up it, z out of it.
pub struct Rack {
    pub at: Mat4,
    /// Distance between two toggles.
    pub pitch: f32,
    pub height: f32,
    /// How far the ribs stand proud.
    pub bow: f32,
    /// Extra width of the housing at its foot, either side.
    pub flare: f32,
    /// Legends from left to right, with the colour of each.
    pub keys: &'static [(&'static str, M)],
}

/// Axes to draw a section across the rack: along y, then outwards; it is extruded along x.
fn section(f: Mat4, x: f32) -> Mat4 {
    shift(f, x, 0.0, 0.0) * Mat4::from_cols(Vec3::Y.extend(0.0), Vec3::Z.extend(0.0), Vec3::X.extend(0.0), glam::Vec4::W)
}

pub fn rack(m: &mut MeshBuffer, r: &Rack) {
    let (f, h, n) = (r.at, r.height, r.keys.len());
    let l = n as f32 * r.pitch * 0.5;
    let gloss = surf(M::SwitchGloss);
    // Housing: a tray with a rail along the top and a chin along the foot.
    let edge = 0.0046;
    let base = [v2(-l - edge - r.flare, -h * 0.40), v2(-l - edge - r.flare * 0.7, -h * 0.5), v2(l + edge + r.flare * 0.7, -h * 0.5), v2(l + edge + r.flare, -h * 0.40), v2(l + edge, h * 0.5), v2(-l - edge, h * 0.5)];
    extrude(m, gloss, shift(f, 0.0, 0.0, -0.0120), &rounded(&base, 0.0022, 3), &[], 0.0132, 0.0012);
    let rail = [v2(h * 0.40, 0.0), v2(h * 0.40, 0.0052), v2(h * 0.455, 0.0060), v2(h * 0.498, 0.0030), v2(h * 0.498, 0.0)];
    extrude(m, gloss, section(f, -l - edge), &rounded(&rail, 0.0010, 3), &[], 2.0 * (l + edge), 0.0010);
    let chin = [v2(-h * 0.498, 0.0), v2(-h * 0.498, 0.0024), v2(-h * 0.440, 0.0050), v2(-h * 0.415, 0.0046), v2(-h * 0.405, 0.0)];
    extrude(m, gloss, section(f, -l - edge), &rounded(&chin, 0.0010, 3), &[], 2.0 * (l + edge), 0.0010);

    // Ribs, thicker at both ends.
    let b = r.bow;
    let rib = [
        v2(h * 0.485, 0.0), v2(h * 0.470, b * 0.42), v2(h * 0.36, b * 0.66), v2(h * 0.16, b * 0.90), v2(-h * 0.06, b), v2(-h * 0.14, b * 0.95), v2(-h * 0.40, b * 0.42), v2(-h * 0.485, b * 0.20), v2(-h * 0.485, 0.0),
    ];
    let rib = fillet(&rib.iter().enumerate().map(|(i, &p)| (p, if i == 0 || i == 8 { 0.0 } else { 0.0050 })).collect::<Vec<_>>(), 5, true);
    for i in 0..=n {
        let end = i == 0 || i == n;
        let w = if end { 0.0042 } else { 0.0030 };
        let x = i as f32 * r.pitch - l + if i == 0 { -0.0012 } else if i == n { 0.0012 } else { 0.0 };
        extrude(m, gloss, section(f, x - w * 0.5), &rib, &[], w, 0.0010);
    }
    for (i, (name, mat)) in r.keys.iter().enumerate() {
        let g = shift(f, (i as f32 + 0.5) * r.pitch - l, 0.0, 0.0);
        toggle(m, g, r.pitch - 0.0052, h, b);
        key(m, g, r.pitch - 0.0052, h, b, name, *mat);
    }
}

/// Plate frame between two points of a section: y runs from `lo` to `hi`, z outwards.
fn slope(f: Mat4, lo: Vec2, hi: Vec2) -> (Mat4, f32) {
    let (c, d) = ((lo + hi) * 0.5, hi - lo);
    (shift(f, 0.0, c.x, c.y) * Mat4::from_rotation_x(d.y.atan2(d.x)), d.length())
}

fn toggle(m: &mut MeshBuffer, f: Mat4, w: f32, h: f32, bow: f32) {
    let a = w * 0.5;
    // Fixed barrel over the toggle: it catches the light along its whole length.
    let barrel = [v2(h * 0.405, 0.0), v2(h * 0.405, bow * 0.28), v2(h * 0.385, bow * 0.44), v2(h * 0.350, bow * 0.575), v2(h * 0.305, bow * 0.665), v2(h * 0.255, bow * 0.715), v2(h * 0.232, bow * 0.700), v2(h * 0.232, 0.0)];
    extrude(m, surf(M::SwitchGloss), section(f, -a - 0.0006), &barrel, &[], w + 0.0012, 0.0);
    let (lo, hi) = (v2(-h * 0.010, bow * 0.94), v2(h * 0.215, bow * 0.735));
    let body = [v2(h * 0.215, 0.0), hi, lo, v2(-h * 0.045, bow * 0.80), v2(-h * 0.045, 0.0)];
    extrude(m, surf(M::SatinBlackPlastic), section(f, -a), &rounded(&body, 0.0010, 3), &[], w, 0.0008);
    let (g, l) = slope(f, lo, hi);
    let l = l * 0.5;
    // Bright U: both sides and the lip that the finger pulls.
    let (t, c) = (w * 0.075, w * 0.16);
    let u = [
        v2(-a, l * 0.96), v2(-a, -l + c), v2(-a + c, -l), v2(a - c, -l), v2(a, -l + c), v2(a, l * 0.96), v2(a - t, l * 0.96), v2(a - t * 1.5, -l + c * 1.15), v2(a - c * 1.20, -l + t * 1.15), v2(-a + c * 1.20, -l + t * 1.15), v2(-a + t * 1.5, -l + c * 1.15), v2(-a + t, l * 0.96),
    ];
    extrude(m, surf(M::AluminumMachined), shift(g, 0.0, 0.0, -0.0010), &rounded(&u, 0.0006, 2), &[], 0.0028, 0.0005);
    // Dished gloss face inside it.
    let face = [v2(-a + t * 1.5 + 0.0003, -l + c * 1.2), v2(-a + c * 1.25, -l + t * 1.15 + 0.0003), v2(a - c * 1.25, -l + t * 1.15 + 0.0003), v2(a - t * 1.5 - 0.0003, -l + c * 1.2), v2(a - t - 0.0003, l * 0.90), v2(-a + t + 0.0003, l * 0.90)];
    extrude(m, surf(M::SwitchGloss), shift(g, 0.0, 0.0, -0.0006), &rounded(&face, 0.0005, 2), &[], 0.0014, 0.0003);
}

fn key(m: &mut MeshBuffer, f: Mat4, w: f32, h: f32, bow: f32, name: &str, mat: M) {
    let a = w * 0.5;
    let (g, l) = slope(f, v2(-h * 0.400, bow * 0.22), v2(-h * 0.070, bow * 0.54));
    let l = l * 0.5;
    let c = w * 0.20;
    let o = [v2(-a, l), v2(-a, -l + c), v2(-a + c, -l), v2(a - c, -l), v2(a, -l + c), v2(a, l)];
    cap(m, shift(g, 0.0, 0.0, -0.0050), &o.map(|p| (p, 0.0010)), 0.0050, 0.0015, 0.0011);
    if !name.is_empty() {
        // On the lower half of the key. The light symbols are measured: how high, in widths of the key.
        let high = match name {
            "lamp" => 0.44,
            "auto" | "fog" => 0.40,
            "beam" => 0.42,
            "dim" => 0.41,
            _ => 0.30,
        };
        glyph(m, shift(g, -w * 0.07, -l * 0.20, -0.0001), name, (l * 0.95).min(w * high), mat);
    }
}
