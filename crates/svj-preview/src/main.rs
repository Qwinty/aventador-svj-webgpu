//! CPU preview: see procedural geometry without the GPU, and measure it.
//!
//!   cargo run --release -p svj-preview -- render --groups wheels,brakes --cam cam_wheel --mode studio --out a.png
//!   cargo run --release -p svj-preview -- check
//!
//! render options:
//!   --groups a,b | all      build groups (default: all but test_rig)
//!   --cam NAME              one of the 12 Gauntlet cameras, or
//!   --eye x,y,z --target x,y,z --fov DEG
//!   --views FILE            several pictures of one build, OUT.png becoming OUT_NAME.png: lines of NAME EYE TARGET FOV [WxH]
//!   --lens 13 numbers       with --eye: the camera of a photograph in `tools/shape/solved.json`, its rotation row by row, then
//!                           focal length, k1, and width and height of the photograph in pixels
//!   --ortho side|front|rear|top [--span METRES] [--center x,y,z]   nose points image-left in side and top
//!   --mode studio|clay|normal|zebra|tubes|wire|material|part|uv|silhouette
//!                           tubes: black lines are mirror images of tubes along the car, one every 6 degrees round it; red
//!                           ones those of the look Blades. On a fair panel neighbours bend alike and none forks or hooks
//!   --size WxH (1280x720)   --out FILE.png
//!   --light studio|bench|fast   fast: bench light without ray-traced bounces. No noise and the quickest; no real
//!                           reflections, so use it for shape and fit, not for paint, glass or mirrors.
//!                           studio: the final look, black void. bench: bright even light on grey, no floor, for finding defects
//!   --exposure EV (0)       +1 doubles the brightness      --bg 0..1   background grey      --floor mirror|none
//!   --noise N (0.08)        each pixel is sampled until its relative error is below N, or --max-spp (64) is reached.
//!                           For a clean close-up: --noise 0.03 --max-spp 256. --spp N (16) is the minimum per pixel.
//!   --pose door=1,deck=1,hood=1,xray=1,theta=RAD,steer=RAD,cover=1,ala=1,raise=1,travel=METRES
//!                           also wheel=RAD,lean=METRES,dive=METRES,lift=1,speed=KMH,roll=RAD,gear=N and more, see `set_pose_keys`
//!   --only PART,PART        by part name (e.g. Piston,Crankshaft); --hide PART,PART
use glam::{Vec2, Vec3};
use rayon::prelude::*;
use std::collections::HashMap;
use svj_core::{cameras, dims, AudioStateSnapshot, ControlState, MaterialId, PartId, XrayRole};
use svj_geom::BuildGroup;
use svj_preview::{set_pose_keys, Hit, Scene};
use svj_sim::{compute_pose, rest_pose};

fn main() {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let rest: Vec<String> = args.collect();
    assert!(rest.len() % 2 == 0, "options come in `--name value` pairs");
    let opts: HashMap<String, String> =
        rest.chunks(2).map(|p| (p[0].trim_start_matches("--").to_string(), p[1].clone())).collect();
    match command.as_str() {
        "render" => render(&opts),
        "check" => check(),
        _ => {
            eprintln!("usage: svj-preview render|check [--name value]...  (see src/main.rs)");
            std::process::exit(2);
        }
    }
}

fn vec3(s: &str) -> Vec3 {
    let v: Vec<f32> = s.split(',').map(|x| x.trim().parse().expect("x,y,z")).collect();
    Vec3::from_slice(&v)
}

fn render(o: &HashMap<String, String>) {
    let get = |k: &str, d: &str| o.get(k).cloned().unwrap_or(d.into());
    let groups: Vec<BuildGroup> = match get("groups", "all").as_str() {
        "all" => BuildGroup::ALL[1..].iter().map(|g| g.0).collect(),
        list => list.split(',').map(|n| BuildGroup::from_name(n).unwrap_or_else(|| panic!("no group {n}"))).collect(),
    };

    let mut control = ControlState::default();
    let mut snap = AudioStateSnapshot::default();
    let camera = o.get("cam").map(|n| cameras::by_name(n).unwrap_or_else(|| panic!("no camera {n}")));
    if let Some(c) = camera {
        control.door = [c.doors; 2];
        control.engine_deck = [c.deck];
        control.xray = [c.xray];
    }
    set_pose_keys(&get("pose", ""), &mut control, &mut snap);
    let list = |k: &str| get(k, "").split(',').filter(|s| !s.is_empty()).map(String::from).collect::<Vec<_>>();
    let (only, hide) = (list("only"), list("hide"));
    let xray = control.xray[0] > 0.0;
    let visible = |part: u32| {
        let (name, _, role) = PartId(part as u16).info();
        let role_ok = match role {
            XrayRole::XrayOnly => xray || !only.is_empty(),
            XrayRole::GlassShell | XrayRole::GlassCasing => !xray || !only.is_empty(),
            XrayRole::Opaque => true,
        };
        role_ok && (only.is_empty() || only.iter().any(|n| n == name)) && !hide.iter().any(|n| n == name)
    };

    let start = std::time::Instant::now();
    let mut scene = Scene::build(&groups);
    let mut pose = rest_pose();
    compute_pose(&control, &snap, &mut pose);
    scene.set_pose(&pose, visible);
    for (g, p) in &scene.groups {
        println!("{:<11} {:>8} tris {:>8} verts {:>3} parts", format!("{g:?}"), p.indices.len() / 3, p.vertices.len(), p.ranges.len());
    }
    println!("built in {:.2} s", start.elapsed().as_secs_f32());

    if let Some(file) = o.get("views") {
        let views = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
        for line in views.lines() {
            let w: Vec<&str> = line.split_whitespace().collect();
            if let [name, eye, target, fov, ..] = w[..] {
                let mut one = o.clone();
                let out = get("out", "preview.png").replace(".png", &format!("_{name}.png"));
                let size = w.get(4).map_or(get("size", "1280x720"), |s| s.to_string());
                one.extend([("eye", eye), ("target", target), ("fov", fov), ("size", size.as_str()), ("out", &out)].map(|(k, v)| (k.to_string(), v.to_string())));
                picture(&one, &scene);
            }
        }
        return;
    }
    picture(o, &scene);
}

/// One picture of the finished scene.
fn picture(o: &HashMap<String, String>, scene: &Scene) {
    let start = std::time::Instant::now();
    let get = |k: &str, d: &str| o.get(k).cloned().unwrap_or(d.into());
    let size = get("size", "1280x720");
    let (w, h) = size.split_once('x').map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap())).unwrap();
    let number = |k: &str, d: f32| o.get(k).map_or(d, |v| v.parse::<f32>().unwrap_or_else(|_| panic!("--{k} takes a number")));
    let mode = get("mode", "studio");
    let noise = number("noise", 0.08);
    let (bench, fast) = match get("light", "studio").as_str() {
        "studio" => (false, false),
        "bench" => (true, false),
        "fast" => (true, true),
        v => panic!("no light {v}"),
    };
    let floor = match get("floor", if bench { "none" } else { "mirror" }).as_str() {
        "mirror" => true,
        "none" => false,
        v => panic!("no floor {v}"),
    };
    let spp = number("spp", if fast { 4.0 } else { 16.0 }).max(1.0) as u32;
    let max_spp = if fast { spp } else { (number("max-spp", 64.0) as u32).max(spp) };
    let exposure = 2f32.powf(number("exposure", 0.0));
    let camera = o.get("cam").map(|n| cameras::by_name(n).unwrap_or_else(|| panic!("no camera {n}")));
    // Ray generator: pixel (0..w, 0..h) -> origin, direction.
    let aspect = w as f32 / h as f32;
    let ortho = o.get("ortho").map(|view| {
        // (towards the viewer, image right, image up)
        let (back, right, up) = match view.as_str() {
            "side" => (Vec3::X, -Vec3::Z, Vec3::Y),
            "front" => (Vec3::Z, Vec3::X, Vec3::Y),
            "rear" => (-Vec3::Z, -Vec3::X, Vec3::Y),
            "top" => (Vec3::Y, -Vec3::Z, -Vec3::X),
            v => panic!("no ortho view {v}"),
        };
        let centre = o.get("center").map_or(Vec3::new(0.0, 0.55, 0.03), |s| vec3(s));
        (back, right, up, centre, get("span", "5.2").parse::<f32>().unwrap())
    });
    let (eye, target, fov) = match camera {
        Some(c) => (c.eye, c.target, c.fov_y_deg),
        None => (vec3(&get("eye", "5.6,1.45,6.1")), vec3(&get("target", "0,0.4,0")), get("fov", "22").parse().unwrap()),
    };
    let lens: Option<Vec<f32>> = o.get("lens").map(|l| l.split(',').map(|v| v.parse().expect("--lens takes numbers")).collect());
    let fwd = (target - eye).normalize();
    let hint = if fwd.y.abs() > 0.999 { -Vec3::X } else { Vec3::Y };
    let right = fwd.cross(hint).normalize();
    let up = right.cross(fwd);
    let tan = (fov.to_radians() * 0.5).tan();
    let ray = |px: f32, py: f32| {
        let (x, y) = (px / w as f32 * 2.0 - 1.0, 1.0 - py / h as f32 * 2.0);
        match ortho {
            Some((b, r, u, c, span)) => (c + b * 20.0 + r * x * span * 0.5 + u * y * span * 0.5 / aspect, -b),
            None if lens.is_some() => {
                let l = lens.as_ref().unwrap();
                let (focal, k1, size) = (l[9], l[10], Vec2::new(l[11], l[12]));
                let wanted = Vec2::new(x, y) * size * 0.5 / focal;
                let at = (0..8).fold(wanted, |at, _| wanted / (1.0 + k1 * at.length_squared()));
                (eye, (Vec3::from_slice(l) * at.x + Vec3::from_slice(&l[3..]) * at.y - Vec3::from_slice(&l[6..])).normalize())
            }
            None => (eye, (fwd + right * x * tan * aspect + up * y * tan).normalize()),
        }
    };

    let lit = matches!(mode.as_str(), "studio" | "clay");
    let view = View {
        mode: &mode,
        bench,
        fast,
        floor,
        background: number("bg", if bench { 0.30 } else { 0.0 }).powf(2.2),
        // From above the camera's shoulder, so every shot is lit.
        key: match ortho {
            Some((b, r, u, ..)) => b + u * 0.8 + r * 0.6,
            None => -fwd + up * 0.8 + right * 0.6,
        }
        .normalize(),
    };
    let taken = std::sync::atomic::AtomicU64::new(0);
    let unfinished = std::sync::atomic::AtomicU64::new(0);
    let mut image = vec![0u8; w * h * 3];
    image.par_chunks_mut(w * 3).enumerate().for_each(|(y, row)| {
        for x in 0..w {
            let (mut sum, mut lum, mut lum2, mut n) = (Vec3::ZERO, 0.0f32, 0.0f32, 0);
            loop {
                let mut rng = Rng::new(x as u32, y as u32, n);
                let (ro, rd) = ray(x as f32 + rng.next(), y as f32 + rng.next());
                let c = shade(scene, ro, rd, &view, &mut rng).min(Vec3::splat(12.0));
                sum += c;
                let l = c.element_sum() / 3.0;
                lum += l;
                lum2 += l * l;
                n += 1;
                if n < spp || (lit && n < max_spp && n % 16 != 0) {
                    continue;
                }
                let mean = lum / n as f32;
                let error = ((lum2 / n as f32 - mean * mean).max(0.0) / n as f32).sqrt();
                let clean = error < noise * (mean + 0.02 / exposure);
                if !lit || clean || n >= max_spp {
                    unfinished.fetch_add((lit && !fast && !clean) as u64, std::sync::atomic::Ordering::Relaxed);
                    break;
                }
            }
            taken.fetch_add(n as u64, std::sync::atomic::Ordering::Relaxed);
            let c = sum / n as f32;
            let c = if lit && c != view.miss() { tonemap(c * exposure) } else { c };
            for k in 0..3 {
                row[x * 3 + k] = (c[k].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8;
            }
        }
    });
    let out = get("out", "preview.png");
    let file = std::fs::File::create(&out).unwrap_or_else(|e| panic!("{out}: {e}"));
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&image).unwrap();
    let pixels = (w * h) as f32;
    println!("{out} in {:.2} s, {:.0} samples per pixel", start.elapsed().as_secs_f32(), taken.into_inner() as f32 / pixels);
    let noisy = unfinished.into_inner() as f32 / pixels;
    if noisy > 0.02 {
        println!("{:.0}% of pixels are still noisy: raise --max-spp, or use --light fast", noisy * 100.0);
    }
}

fn tonemap(c: Vec3) -> Vec3 {
    let c = c * 1.1;
    (c * (c * 2.51 + 0.03)) / (c * (c * 2.43 + 0.59) + 0.14)
}

struct View<'a> {
    mode: &'a str,
    bench: bool,
    fast: bool,
    floor: bool,
    background: f32,
    key: Vec3,
}

impl View<'_> {
    fn miss(&self) -> Vec3 {
        Vec3::splat(self.background)
    }
    fn light(&self, o: Vec3, d: Vec3) -> Vec3 {
        if self.bench {
            Vec3::splat(0.55 + 0.35 * d.y + 2.2 * d.dot(self.key).max(0.0).powi(8))
        } else if d.y > 0.0 || d.x.abs() > 0.05 {
            studio_light(o, d)
        } else {
            Vec3::ZERO
        }
    }
}

/// Owen-scrambled Sobol pairs (Burley 2020): far less noise than plain random numbers at the same cost.
struct Rng {
    seed: u32,
    sample: u32,
    dim: u32,
}

fn mix(mut x: u32) -> u32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}

fn scramble(x: u32, seed: u32) -> u32 {
    let mut x = x.reverse_bits().wrapping_add(seed);
    for k in [0x6c50b47c, 0xb82f1e52, 0xc7afe638, 0x8d22f6e6u32] {
        x ^= x.wrapping_mul(k);
    }
    x.reverse_bits()
}

impl Rng {
    fn new(x: u32, y: u32, sample: u32) -> Self {
        Self { seed: mix(x.wrapping_mul(1973) ^ mix(y.wrapping_add(9277))), sample, dim: 0 }
    }
    fn next(&mut self) -> f32 {
        let pair = mix(self.seed ^ mix(self.dim / 2 + 1));
        let mut i = scramble(self.sample, pair);
        let mut v = 0;
        if self.dim % 2 == 0 {
            v = i.reverse_bits();
        } else {
            let mut direction = 1u32 << 31;
            while i != 0 {
                v ^= direction * (i & 1);
                i >>= 1;
                direction ^= direction >> 1;
            }
        }
        self.dim += 1;
        (scramble(v, mix(pair ^ self.dim)) >> 8) as f32 / (1u32 << 24) as f32
    }
    fn hemisphere(&mut self, n: Vec3) -> Vec3 {
        let (a, z) = (self.next() * std::f32::consts::TAU, self.next() * 2.0 - 1.0);
        let r = (1.0 - z * z).sqrt();
        (n + Vec3::new(r * a.cos(), r * a.sin(), z) * 0.999).normalize()
    }
}

/// Overhead gradient softbox, two low side strips, black elsewhere.
fn studio_light(o: Vec3, d: Vec3) -> Vec3 {
    let mut l = 0.0;
    if d.y > 1e-4 {
        let p = o + d * ((3.4 - o.y) / d.y);
        let edge = |x: f32, half: f32| ((half - x.abs()) / 0.35).clamp(0.0, 1.0);
        l += edge(p.x, 1.1) * edge(p.z, 3.2) * (2.6 - 0.45 * p.z).max(0.4);
    }
    for side in [-1.0f32, 1.0] {
        if d.x * side > 1e-4 {
            let p = o + d * ((side * 5.0 - o.x) / d.x);
            let band = (1.0 - ((p.y - 1.5) / 0.55).abs()).clamp(0.0, 1.0);
            l += band * ((3.0 - p.z.abs()) / 0.6).clamp(0.0, 1.0) * 1.6;
        }
    }
    Vec3::splat(l)
}

/// (albedo or F0, roughness-ish gloss 0..1, metal)
fn look(m: u32) -> (Vec3, f32, bool) {
    let name = MaterialId::ALL[m as usize].1;
    let c = |r, g, b| Vec3::new(r, g, b);
    match name {
        "body_paint" => (c(0.035, 0.145, 0.075), 1.0, false),
        "leather_accent" => (c(0.30, 0.13, 0.065), 0.3, false),
        "seatbelt_webbing" => (c(0.015, 0.015, 0.016), 0.2, false),
        n if n.starts_with("carbon_twill") => (c(0.03, 0.03, 0.032), 1.0, false),
        "magnesium_wrinkle_bronze" => (c(0.27, 0.155, 0.07), 0.2, false),
        n if n.contains("bronze") => (c(0.55, 0.36, 0.20), 0.5, true),
        n if n.contains("gold") => (c(0.85, 0.62, 0.25), 0.6, true),
        n if n.contains("yellow") => (c(0.75, 0.50, 0.03), 0.4, false),
        n if n.contains("drl") => (c(3.0, 3.0, 3.2), 0.0, false),
        n if n.contains("red") => (c(0.55, 0.02, 0.02), 0.6, false),
        n if n.contains("green") => (c(0.01, 0.15, 0.04), 1.0, false),
        n if n.contains("amber") => (c(0.8, 0.3, 0.02), 0.5, false),
        n if n.contains("blue") => (c(0.25, 0.32, 0.65), 0.6, true),
        n if n.contains("chrome") || n.contains("mirror") => (Vec3::splat(0.9), 1.0, true),
        n if n.contains("aluminum") || n.contains("titanium") || n.contains("steel") || n.contains("silver") || n.contains("zinc") => {
            (Vec3::splat(0.55), 0.5, true)
        }
        n if n.contains("glass") || n.contains("lens") => (Vec3::splat(0.02), 1.0, false),
        n if n.contains("lettering") || n.contains("logo") || n.contains("legend") => (Vec3::splat(0.6), 0.2, false),
        n if n.contains("tire") || n.contains("rubber") => (Vec3::splat(0.022), 0.15, false),
        "test_white" => (Vec3::splat(0.8), 0.0, false),
        "test_grey18" => (Vec3::splat(0.18), 0.0, false),
        _ => (Vec3::splat(0.04), 0.3, false),
    }
}

fn hash_color(i: u32) -> Vec3 {
    let mut r = Rng::new(i + 7, 3, 11);
    Vec3::new(0.15 + 0.8 * r.next(), 0.15 + 0.8 * r.next(), 0.15 + 0.8 * r.next())
}

fn shade(scene: &Scene, o: Vec3, d: Vec3, view: &View, rng: &mut Rng) -> Vec3 {
    let hit = scene.trace(o, d, 1e4);
    match view.mode {
        "silhouette" => return if hit.is_some() { Vec3::ZERO } else { Vec3::ONE },
        "studio" | "clay" => {}
        _ => {
            let Some(h) = hit else { return view.miss().max(Vec3::splat(0.01)) };
            let facing = 0.35 + 0.65 * h.normal.dot(-d).abs();
            return match view.mode {
                // Red where the shading normal opposes the winding: a real defect, not a style.
                "normal" if h.normal.dot(h.geometric_normal) < 0.0 => Vec3::new(1.0, 0.0, 0.0),
                "normal" => h.normal * 0.5 + 0.5,
                "zebra" => {
                    let r = d - h.normal * 2.0 * d.dot(h.normal);
                    let k = (r.y.asin() * 18.0).sin();
                    Vec3::splat(if k > 0.0 { 0.9 } else { 0.03 })
                }
                "tubes" => tubes(scene, h.position + h.normal * 1e-3, d - h.normal * 2.0 * d.dot(h.normal), facing),
                "wire" => {
                    let e = h.bary.min_element();
                    if e < 0.04 { Vec3::splat(0.02) } else { Vec3::splat(0.75) * facing }
                }
                "material" => hash_color(h.material) * facing,
                "part" => hash_color(h.part + 1000) * facing,
                "uv" => {
                    // 1 cm checks.
                    let c = ((h.uv.x * 100.0).floor() + (h.uv.y * 100.0).floor()).rem_euclid(2.0);
                    Vec3::splat(0.15 + 0.7 * c) * facing
                }
                m => panic!("unknown mode {m}"),
            };
        }
    }
    let clay = view.mode == "clay";
    let floor_t = if view.floor && d.y < -1e-5 { -o.y / d.y } else { f32::MAX };
    match hit {
        Some(h) if h.t < floor_t => surface(scene, d, &h, view, rng, 0),
        _ if floor_t < 60.0 => {
            let p = o + d * floor_t;
            let fade = (1.0 - (Vec3::new(p.x, 0.0, p.z).length() / 8.5)).clamp(0.0, 1.0);
            let r = Vec3::new(d.x, -d.y, d.z);
            let f = 0.05 + 0.95 * (1.0 + d.y).powi(5);
            let refl = match scene.trace(p + Vec3::Y * 1e-4, r, 100.0) {
                Some(h) => surface(scene, r, &h, view, rng, 1),
                None => Vec3::ZERO,
            };
            refl * f * fade * if clay { 0.4 } else { 1.6 } + view.miss()
        }
        _ => view.miss(),
    }
}

/// The tubes of Blades (`BLADES` in `web/src/gpu/lights.ts`), which all run along the car: across, up and half their width.
const BLADES: [[f32; 3]; 4] = [[1.1, 2.9, 0.035], [-1.1, 2.9, 0.035], [3.9, 2.4, 0.042], [-3.9, 2.4, 0.042]];

fn tubes(scene: &Scene, p: Vec3, r: Vec3, facing: f32) -> Vec3 {
    let (at, way) = (Vec2::new(p.x, p.y), Vec2::new(r.x, r.y));
    for [x, y, half] in BLADES {
        let to = Vec2::new(x, y) - at;
        let t = to.dot(way) / way.length_squared();
        if t > 0.0 && (to - way * t).length() < half * 1.5 && (p.z + r.z * t).abs() < 4.0 && scene.trace(p, r, t).is_none() {
            return Vec3::new(0.9, 0.0, 0.0);
        }
    }
    let round = Vec2::new(at.x, at.y - 0.5);
    let (a, b, c) = (way.length_squared(), round.dot(way), round.length_squared() - 3.5 * 3.5);
    let far = round + way * ((-b + (b * b - a * c).sqrt()) / a);
    let line = far.y.atan2(far.x).to_degrees() / 6.0;
    Vec3::splat(if (line - line.round()).abs() < 0.22 { 0.02 } else { 0.8 * facing })
}

fn surface(scene: &Scene, d: Vec3, h: &Hit, view: &View, rng: &mut Rng, depth: u32) -> Vec3 {
    let clay = view.mode == "clay";
    let n = if h.normal.dot(d) > 0.0 { -h.normal } else { h.normal };
    let (albedo, gloss, metal) = if clay { (Vec3::splat(0.6), 0.0, false) } else { look(h.material) };
    if albedo.x > 1.0 {
        return albedo;
    }
    let p = h.position + n * 2e-4;
    if view.fast {
        return fast_surface(scene, d, p, n, albedo, gloss, metal, view, rng.sample);
    }
    let sky = |dir: Vec3, rng: &mut Rng, bounce: bool| match scene.trace(p, dir, 50.0) {
        None => view.light(p, dir),
        Some(b) if bounce && depth < 2 => surface(scene, dir, &b, view, rng, depth + 1),
        // Light that would have bounced around: keeps recesses readable on the bench.
        Some(_) => Vec3::splat(if view.bench { 0.12 } else { 0.0 }),
    };
    let mut c = if metal { Vec3::ZERO } else { albedo * (sky(rng.hemisphere(n), rng, false) + if clay { 0.10 } else { 0.01 }) };
    if gloss > 0.0 {
        let jitter = (1.0 - gloss) * 0.45;
        let m = (n + rng.hemisphere(n) * jitter).normalize();
        let r = d - m * 2.0 * d.dot(m);
        let f0 = if metal { albedo } else { Vec3::splat(0.04) };
        let f = f0 + (Vec3::ONE - f0) * (1.0 - n.dot(-d).clamp(0.0, 1.0)).powi(5);
        c += f * sky(r, rng, true);
    }
    c
}

/// Rasteriser-style shading: every pixel uses the same few directions, so the result has no noise.
#[allow(clippy::too_many_arguments)]
fn fast_surface(scene: &Scene, d: Vec3, p: Vec3, n: Vec3, albedo: Vec3, gloss: f32, metal: bool, view: &View, sample: u32) -> Vec3 {
    let (t, b) = n.any_orthonormal_pair();
    let open = (0..2)
        .filter(|k| {
            let (s, c) = ((sample % 4 * 2 + k) as f32 * 2.399963).sin_cos();
            let tilt = if k % 2 == 0 { 0.5f32 } else { 0.85 };
            scene.trace(p, (t * c + b * s) * tilt + n * (1.0 - tilt * tilt).sqrt(), 0.25).is_none()
        })
        .count() as f32
        * 0.5;
    let ambient = 0.25 + 0.75 * open;
    let facing = n.dot(view.key).max(0.0);
    let key = if facing > 0.0 && scene.trace(p, view.key, 20.0).is_none() { facing } else { 0.0 };
    let diffuse = if metal { Vec3::ZERO } else { albedo * ((0.55 + 0.23 * n.y) * ambient + 0.49 * key) };
    let f0 = if metal { albedo } else { Vec3::splat(0.04) };
    let f = f0 + (Vec3::ONE - f0) * (1.0 - n.dot(-d).clamp(0.0, 1.0)).powi(5) * gloss;
    let r = d - n * 2.0 * d.dot(n);
    // Rougher surfaces see a wider, dimmer highlight.
    let power = 2.0 + 6.0 * gloss;
    let glow = 0.55 + 0.35 * r.y + 2.2 * (power / 8.0) * r.dot(view.key).max(0.0).powf(power);
    diffuse + if gloss > 0.0 { f * glow * ambient } else { Vec3::ZERO }
}

/// G1 dimensions as JSON, from vertices in the rest pose. Exit code 1 on any failure.
fn check() {
    let scene = Scene::build(&[BuildGroup::Body, BuildGroup::Wheels]);
    let pose = rest_pose();
    let has_body = scene.groups[0].1.ranges.iter().any(|r| r.part == PartId::ShellStatic.0 as u32);
    if !has_body {
        println!("{{\"pass\": false, \"error\": \"body group is empty\"}}");
        std::process::exit(1);
    }
    let is_wheel = |p: u32| (40..44).contains(&p);
    let (lo, hi) = scene.bounds(&pose, |p| !is_wheel(p));
    // The rear wing stands above the roof, so height is measured on the shell ahead of the deck.
    let roof = scene.groups[0].1.vertices.iter().filter(|v| v.position[2] > -0.9 && v.position[2] < 0.6).map(|v| v.position[1]).fold(0.0, f32::max);
    let rows = [
        ("length", hi.z - lo.z, dims::LENGTH, 0.005),
        ("nose_z", hi.z, dims::NOSE_Z, 0.005),
        ("tail_z", lo.z, dims::TAIL_Z, 0.005),
        ("width_mirrors", hi.x - lo.x, dims::WIDTH_MIRRORS, 0.005),
        ("roof_height", roof, dims::HEIGHT, 0.005),
        ("clearance", lo.y, dims::SPLITTER_CLEARANCE, 0.010),
    ];
    let mut pass = true;
    let body: Vec<String> = rows
        .iter()
        .map(|(name, got, want, tol)| {
            let ok = (got - want).abs() <= *tol;
            pass &= ok;
            format!("  \"{name}\": {{\"got\": {got:.4}, \"want\": {want:.4}, \"tol\": {tol}, \"ok\": {ok}}}")
        })
        .collect();
    println!("{{\n  \"pass\": {pass},\n{}\n}}", body.join(",\n"));
    std::process::exit(i32::from(!pass));
}
