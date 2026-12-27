//! Pictograms and legends of the switches, drawn with a pen of even width.
use super::kit::*;
use crate::hardware::*;
use crate::MeshBuffer;
use core::f32::consts::TAU;
use glam::{Mat4, Vec2};
use svj_core::MaterialId as M;

/// How far a legend stands proud of its key.
const DEEP: f32 = 0.00035;

/// Outline of an open line drawn with a pen of width `w`.
fn ribbon(p: &[Vec2], w: f32) -> Vec<Vec2> {
    let n = p.len();
    let side = |i: usize| {
        let a = if i > 0 { p[i] - p[i - 1] } else { p[1] - p[0] }.normalize_or_zero();
        let b = if i + 1 < n { p[i + 1] - p[i] } else { p[n - 1] - p[n - 2] }.normalize_or_zero();
        let t = (a + b).normalize_or(a);
        v2(t.y, -t.x) * (w * 0.5 / t.dot(a).max(0.5))
    };
    (0..n).map(|i| p[i] + side(i)).chain((0..n).rev().map(|i| p[i] - side(i))).collect()
}

struct Pen<'a> {
    m: &'a mut MeshBuffer,
    f: Mat4,
    h: f32,
    s: Surf,
}

impl Pen<'_> {
    fn open(&mut self, p: &[[f32; 2]]) {
        let p: Vec<Vec2> = p.iter().map(|q| v2(q[0], q[1]) * self.h).collect();
        extrude(self.m, self.s, self.f, &ribbon(&p, 0.085 * self.h), &[], DEEP, 0.0);
    }

    fn shut(&mut self, p: &[[f32; 2]]) {
        let mut p: Vec<Vec2> = p.iter().map(|q| v2(q[0], q[1]) * self.h).collect();
        if area(&p) < 0.0 {
            p.reverse();
        }
        let w = 0.0425 * self.h;
        extrude(self.m, self.s, self.f, &offset(&p, w), &[offset(&p, -w)], DEEP, 0.0);
    }

    fn oval(&mut self, c: [f32; 2], r: [f32; 2], turn: f32) {
        let p: Vec<[f32; 2]> = (0..18)
            .map(|i| {
                let q = Vec2::from_angle(turn).rotate(Vec2::from_angle(i as f32 / 18.0 * TAU) * v2(r[0], r[1]));
                [c[0] + q.x, c[1] + q.y]
            })
            .collect();
        self.shut(&p);
    }

    fn wave(&mut self, x: f32, y: f32, l: f32) {
        let p: Vec<[f32; 2]> = (0..=8).map(|i| { let t = i as f32 / 8.0; [x + 0.05 * (t * TAU).sin(), y + l * t] }).collect();
        self.open(&p);
    }

    /// Bulb with its cap on top and seven rays.
    fn bulb(&mut self, c: [f32; 2], k: f32) {
        self.oval([c[0], c[1]], [0.19 * k, 0.19 * k], 0.0);
        let at = |x: f32, y: f32| [c[0] + x * k, c[1] + y * k];
        self.open(&[at(-0.10, 0.20), at(-0.10, 0.36), at(0.10, 0.36), at(0.10, 0.20)]);
        for i in (0..8).filter(|i| *i != 2) {
            let d = Vec2::from_angle(i as f32 / 8.0 * TAU);
            self.open(&[at(d.x * 0.33, d.y * 0.33), at(d.x * 0.52, d.y * 0.52)]);
        }
    }

    /// The car from the side.
    fn car(&mut self, y: f32) {
        self.shut(&[[-0.72, y - 0.10], [-0.66, y + 0.02], [-0.34, y + 0.08], [-0.02, y + 0.22], [0.34, y + 0.22], [0.72, y + 0.06], [0.70, y - 0.10]]);
    }

    fn seat(&mut self) {
        self.shut(&[[-0.30, 0.42], [-0.18, -0.06], [0.26, -0.06], [0.30, -0.20], [-0.30, -0.20], [-0.42, 0.40]]);
    }

    fn words(&mut self, rows: &[&str], y: f32) {
        for (i, t) in rows.iter().enumerate() {
            let st = TextStyle { width: 0.95, tracking: 0.10, ..TextStyle::block(self.h * 0.38, DEEP) };
            text(self.m, self.s, shift(self.f, 0.0, (y - 0.50 * i as f32) * self.h, 0.0), t, &st);
        }
    }
}

/// Pictogram as printed on the switches of the car, about `h` high; an unknown name is written out.
pub fn glyph(m: &mut MeshBuffer, f: Mat4, name: &str, h: f32, mat: M) {
    let mut p = Pen { m, f, h, s: surf(mat) };
    match name {
        "auto" => {
            p.car(0.26);
            for k in [1.0f32, -1.0] {
                p.open(&[[0.80 * k, 0.34], [0.94 * k, 0.42]]);
                p.open(&[[0.80 * k, 0.24], [0.94 * k, 0.20]]);
            }
            let st = TextStyle { width: 0.66, tracking: 0.08, ..TextStyle::block(h * 0.47, DEEP) };
            text(p.m, p.s, shift(p.f, 0.04 * h, -0.28 * h, 0.0), "AUTO", &st);
        }
        // The five of the light switches stand as in photographs of two cars.
        "lamp" => p.bulb([0.0, -0.03], 1.0),
        "beam" => {
            p.bulb([-0.50, -0.02], 0.84);
            p.shut(&[[0.38, 0.37], [0.38, -0.37], [0.62, -0.31], [0.80, -0.14], [0.85, 0.0], [0.80, 0.14], [0.62, 0.31]]);
            for y in [0.30f32, 0.15, 0.0, -0.15, -0.30] {
                p.open(&[[0.03, y - 0.09], [0.30, y]]);
            }
        }
        "fog" => {
            p.shut(&[[-0.06, 0.42], [-0.06, -0.42], [-0.28, -0.34], [-0.42, -0.15], [-0.45, 0.0], [-0.42, 0.15], [-0.28, 0.34]]);
            for y in [0.25f32, 0.0, -0.25] {
                p.open(&[[0.07, y], [0.44, y]]);
            }
            p.wave(0.25, -0.44, 0.88);
        }
        "headlamp" => {
            p.shut(&[[0.10, 0.34], [0.10, -0.34], [0.34, -0.30], [0.52, -0.14], [0.56, 0.0], [0.52, 0.14], [0.34, 0.30]]);
            for y in [0.26f32, 0.09, -0.09, -0.26] {
                p.open(&[[-0.40, y - 0.06], [-0.04, y]]);
            }
        }
        "glow" => {
            p.bulb([0.0, 0.0], 1.0);
            p.open(&[[-0.62, -0.62], [0.62, -0.62]]);
        }
        "dim" => {
            // Rheostat: a ring open at the top, a small lamp in the gap, less on the left and more on the right.
            let ring: Vec<[f32; 2]> = (0..=16).map(|i| { let a = (125.0 + 285.0 * i as f32 / 16.0).to_radians(); [0.32 * a.cos(), -0.12 + 0.32 * a.sin()] }).collect();
            p.open(&ring);
            p.open(&[[-0.10, -0.26], [0.02, -0.02], [0.02, 0.10]]);
            p.bulb([0.04, 0.32], 0.42);
            p.open(&[[-0.74, -0.14], [-0.48, -0.14]]);
            p.open(&[[0.48, -0.14], [0.74, -0.14]]);
            p.open(&[[0.61, -0.27], [0.61, -0.01]]);
        }
        "belt" => {
            p.oval([0.0, 0.34], [0.12, 0.12], 0.0);
            p.shut(&[[-0.30, -0.42], [0.30, -0.42], [0.22, 0.10], [-0.22, 0.10]]);
            p.open(&[[-0.16, 0.02], [0.22, -0.34]]);
        }
        "window" => {
            p.shut(&[[-0.52, -0.38], [0.44, -0.38], [0.50, 0.38], [0.02, 0.38], [-0.46, 0.02]]);
            p.open(&[[-0.42, -0.04], [0.42, -0.04]]);
        }
        "lift" => {
            p.car(0.16);
            p.open(&[[-0.46, -0.46], [-0.46, -0.10]]);
            p.open(&[[-0.60, -0.26], [-0.46, -0.10], [-0.32, -0.26]]);
        }
        "esc" => p.words(&["ESC", "OFF"], 0.25),
        "stop" => {
            p.oval([0.0, 0.22], [0.27, 0.27], 0.0);
            p.open(&[[-0.12, 0.10], [0.0, 0.38], [0.12, 0.10]]);
            p.words(&["OFF"], -0.30);
        }
        "hazard" => {
            p.shut(&[[-0.56, -0.42], [0.56, -0.42], [0.0, 0.52]]);
            p.shut(&[[-0.26, -0.25], [0.26, -0.25], [0.0, 0.18]]);
        }
        "fan" => {
            for i in 0..4 {
                let a = i as f32 / 4.0 * TAU + 0.4;
                let c = Vec2::from_angle(a) * 0.30;
                p.oval([c.x, c.y], [0.24, 0.13], a + 0.5);
            }
        }
        "air" => {
            p.seat();
            for (x, y) in [(0.02, 0.32), (0.32, 0.16)] {
                p.open(&[[x - 0.12, y], [x + 0.06, y]]);
                p.open(&[[x, y + 0.10], [x + 0.10, y], [x, y - 0.10]]);
            }
        }
        // Someone sitting, and three waves through the cushion.
        "heat" | "heat_mirrored" => {
            let k = if name == "heat" { 1.0 } else { -1.0 };
            p.oval([-0.26 * k, 0.43], [0.06, 0.06], 0.0);
            p.open(&[[-0.30 * k, 0.26], [-0.24 * k, -0.06], [-0.12 * k, -0.20], [0.36 * k, -0.12]]);
            for x in [0.0, 0.15, 0.30] {
                p.wave(x * k, -0.42, 0.50);
            }
        }
        "glass" => {
            p.shut(&[[-0.34, -0.36], [0.34, -0.36], [0.52, 0.34], [0.0, 0.42], [-0.52, 0.34]]);
            for x in [-0.18, 0.0, 0.18] {
                p.wave(x, -0.24, 0.46);
            }
        }
        "recirc" => {
            p.open(&[[-0.38, -0.20], [0.24, -0.20], [0.42, -0.04], [0.42, 0.12], [0.24, 0.28], [-0.14, 0.28]]);
            p.open(&[[-0.22, 0.0], [-0.42, -0.20], [-0.22, -0.40]]);
        }
        "back" | "forth" => {
            let k = if name == "back" { 1.0 } else { -1.0 };
            p.open(&[[0.24 * k, 0.40], [-0.20 * k, 0.40], [-0.20 * k, -0.20], [0.20 * k, -0.20]]);
            p.open(&[[0.04 * k, -0.04], [0.24 * k, -0.20], [0.04 * k, -0.36]]);
        }
        "volume" => {
            p.shut(&[[-0.10, -0.42], [0.70, -0.42], [0.70, 0.06]]);
            p.oval([-0.40, 0.18], [0.24, 0.24], 0.0);
        }
        "rise" => p.shut(&[[-0.40, -0.32], [0.40, -0.32], [0.0, 0.36]]),
        "fall" => p.shut(&[[-0.40, 0.32], [0.40, 0.32], [0.0, -0.36]]),
        "louder" | "softer" => {
            p.shut(&[[-0.34, -0.36], [0.62, -0.36], [0.62, 0.22]]);
            p.open(&[[-0.66, 0.30], [-0.26, 0.30]]);
            if name == "louder" {
                p.open(&[[-0.46, 0.10], [-0.46, 0.50]]);
            }
        }
        "speak" => {
            p.open(&[[-0.10, 0.46], [-0.40, 0.44], [-0.54, 0.22], [-0.44, 0.0], [-0.30, -0.06], [-0.32, -0.26], [-0.12, -0.24], [-0.08, -0.42]]);
            for (i, x) in [0.12f32, 0.30, 0.48].iter().enumerate() {
                let h = 0.10 + 0.09 * i as f32;
                p.open(&[[*x, -0.10 - h], [x + 0.07, -0.10], [*x, -0.10 + h]]);
            }
        }
        "horns" => p.open(&[[-0.50, 0.30], [-0.44, 0.02], [-0.24, 0.0], [-0.14, -0.26], [0.14, -0.26], [0.24, 0.0], [0.44, 0.02], [0.50, 0.30]]),
        "less" => p.open(&[[0.14, 0.28], [-0.16, 0.0], [0.14, -0.28]]),
        "more" => p.open(&[[-0.14, 0.28], [0.16, 0.0], [-0.14, -0.28]]),
        _ => p.words(&[name], 0.0),
    }
}
