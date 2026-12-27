//! Finds modelling errors in the generated geometry by computation. What each rule means, how it is
//! tuned and what it cannot see: `docs/LINT.md`.
//!
//!   cargo run --release -p svj-lint -- --groups wheels,engine --out DIR
//!
//!   --groups a,b | all   build groups (default: all but test_rig); `engine` stands for engine_bay,
//!                        cutaway and internals, `exhaust` for engine_bay
//!   --out DIR            writes findings.json and summary.md (default: artifacts/lint)
//!   --shots N            also renders the first N findings with svj-preview, which must be built
//!   --rules a,b          keep only these rules
//!   --threads N          default: half of the cores
//!
//! Exit code: 0 no errors, 1 errors found, 2 could not run.
mod contact;
mod find;
mod geo;
mod model;
mod motion;
mod place;
mod report;
mod seal;
mod smooth;
mod surface;
#[cfg(test)]
mod tests;
mod view;

use find::{Finding, Hit, Severity, Spot};
use std::collections::BTreeMap;
use svj_geom::BuildGroup;
use svj_preview::Scene;
use svj_sim::rest_pose;

pub struct Run {
    pub groups: Vec<&'static str>,
    pub solids: usize,
    pub triangles: usize,
    pub poses: usize,
    /// (stage, seconds since the start)
    pub laps: Vec<(&'static str, f32)>,
}

struct Options {
    groups: Vec<BuildGroup>,
    out: String,
    shots: usize,
    rules: Vec<String>,
    threads: usize,
}

fn options() -> Result<Options, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() % 2 != 0 {
        return Err("options come in `--name value` pairs".into());
    }
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut o = Options { groups: BuildGroup::ALL[1..].iter().map(|g| g.0).collect(), out: "artifacts/lint".into(), shots: 0, rules: Vec::new(), threads: (cores / 2).max(1) };
    for pair in args.chunks(2) {
        let v = &pair[1];
        let number = || v.parse::<usize>().map_err(|_| format!("{} takes a number", pair[0]));
        match pair[0].as_str() {
            "--groups" if v == "all" => {}
            "--groups" => {
                o.groups.clear();
                for name in v.split(',') {
                    let names: &[&str] = match name {
                        "engine" => &["engine_bay", "cutaway", "internals"],
                        "exhaust" => &["engine_bay"],
                        n => &[n],
                    };
                    for n in names {
                        let g = BuildGroup::from_name(n).ok_or(format!("no build group {n}"))?;
                        if !o.groups.contains(&g) {
                            o.groups.push(g);
                        }
                    }
                }
            }
            "--out" => o.out = v.clone(),
            "--shots" => o.shots = number()?,
            "--rules" => o.rules = v.split(',').map(String::from).collect(),
            "--threads" => o.threads = number()?.max(1),
            n => return Err(format!("unknown option {n}")),
        }
    }
    Ok(o)
}

fn main() {
    std::process::exit(match options().and_then(|o| run(&o)) {
        Ok(errors) => i32::from(errors > 0),
        Err(e) => {
            eprintln!("svj-lint: {e}");
            2
        }
    });
}

fn run(o: &Options) -> Result<usize, String> {
    rayon::ThreadPoolBuilder::new().num_threads(o.threads).build_global().map_err(|e| e.to_string())?;
    let start = std::time::Instant::now();
    let mut scene = Scene::build(&o.groups);
    let (mut found, run) = lint(&mut scene, start)?;
    if !o.rules.is_empty() {
        found.retain(|f| o.rules.iter().any(|r| r == f.rule));
    }
    std::fs::create_dir_all(&o.out).map_err(|e| format!("{}: {e}", o.out))?;
    report::shoot(&mut found, o.shots, &o.out)?;
    report::write(&found, &run, &o.out)
}

fn lint(scene: &mut Scene, start: std::time::Instant) -> Result<(Vec<Finding>, Run), String> {
    let mut laps = Vec::new();
    let mut lap = |what| laps.push((what, start.elapsed().as_secs_f32()));
    let m = model::Model::new(&scene.groups);
    if m.solids.is_empty() {
        return Err("these groups have no triangles".into());
    }
    lap("solids");
    let first = contact::originals(&m);
    let contacts = contact::at_rest(&m, &first);
    lap("contacts");
    let mut hits = surface::run(&m);
    hits.extend(contacts.iter().filter(|c| !c.patches.is_empty()).filter_map(|c| {
        let mut h = surface::fight(&c.patches, vec![c.a, c.b])?;
        h.allowed = motion::allowed(&m.solids[c.a as usize], &m.solids[c.b as usize], 0.0);
        if h.allowed.is_some() {
            h.severity = Severity::Note;
        }
        Some(h)
    }));
    hits.extend(smooth::run(&m));
    hits.extend(seal::run(&m));
    lap("surfaces");
    let cases = motion::cases();
    hits.extend(motion::run(&m, &contacts, &cases));
    lap("motion");
    hits.extend(place::floating(&m, &contacts));
    hits.extend(place::loose_ends(&m, &contacts, &first));
    hits.extend(place::floor(&m, &cases));
    hits.extend(place::symmetry(&m));
    lap("placement");

    // Visibility is judged in the pose where the defect was found.
    let mut by_pose: BTreeMap<String, Vec<Hit>> = BTreeMap::new();
    for mut h in hits {
        // Nobody needs to look at what was let through.
        if h.allowed.is_some() {
            h.spots.clear();
        }
        by_pose.entry(h.pose.clone()).or_default().push(h);
    }
    let (mut hits, mut looks) = (Vec::new(), Vec::new());
    for (keys, own) in by_pose {
        let spots: Vec<(Spot, u16)> = own.iter().flat_map(|h| h.spots.iter().map(|s| (*s, m.solids[h.solids[0] as usize].part))).collect();
        let pose = cases.iter().find(|c| c.keys == keys).map_or_else(rest_pose, |c| c.pose);
        looks.extend(view::exposures(scene, &pose, &spots));
        hits.extend(own);
    }
    let found = find::merge(&m, hits, &looks);
    lap("visibility");
    let run = Run {
        groups: scene.groups.iter().map(|g| BuildGroup::ALL[g.0 as usize].1).collect(),
        solids: m.solids.len(),
        triangles: m.solids.iter().map(|s| s.tris.len()).sum(),
        poses: cases.len(),
        laps,
    };
    Ok((found, run))
}
