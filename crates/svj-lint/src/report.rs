//! findings.json, summary.md and pictures.
use crate::find::{Finding, Severity};
use crate::Run;
use serde_json::json;
use std::collections::BTreeMap;
use std::fmt::Write;

/// Findings per severity that the summary spells out; the JSON has them all.
const SHOWN: usize = 40;

/// Renders the first `n` findings with the `svj-preview` that was built next to this program.
pub fn shoot(found: &mut [Finding], n: usize, out: &str) -> Result<(), String> {
    if n == 0 {
        return Ok(());
    }
    let tool = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name(format!("svj-preview{}", std::env::consts::EXE_SUFFIX));
    if !tool.exists() {
        return Err(format!("{} is missing: cargo build --release -p svj-preview", tool.display()));
    }
    for (i, f) in found.iter_mut().enumerate().take(n) {
        let name = format!("{:03}_{}.png", i + 1, f.rule);
        let args = f.command.split(' ').skip(1);
        let done = std::process::Command::new(&tool).args(args).args(["--size", "960x640", "--out", &format!("{out}/{name}")]).output().map_err(|e| e.to_string())?;
        if !done.status.success() {
            return Err(format!("{}\n{}", f.command, String::from_utf8_lossy(&done.stderr)));
        }
        f.image = Some(name);
    }
    Ok(())
}

/// Returns the number of errors.
pub fn write(found: &[Finding], run: &Run, out: &str) -> Result<usize, String> {
    let of = |s: Severity| found.iter().filter(move |f| f.severity == s);
    let (errors, warnings) = (of(Severity::Error).count(), of(Severity::Warning).count());
    let seconds = run.laps.last().map_or(0.0, |l| l.1);
    let data = json!({
        "groups": run.groups, "solids": run.solids, "triangles": run.triangles, "poses": run.poses, "seconds": seconds,
        "stages": run.laps.iter().map(|l| json!({"stage": l.0, "done_at": l.1})).collect::<Vec<_>>(),
        "errors": errors, "warnings": warnings, "notes": of(Severity::Note).count(),
        "findings": found,
    });
    let save = |name: &str, text: String| std::fs::write(format!("{out}/{name}"), text).map_err(|e| format!("{out}/{name}: {e}"));
    save("findings.json", serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?)?;

    let mut t = String::new();
    let _ = writeln!(t, "# Geometry lint: {}\n", run.groups.join(", "));
    let _ = writeln!(t, "{errors} errors, {warnings} warnings. {} triangles in {} solids, {} poses, {seconds:.0} s.\n", run.triangles, run.solids, run.poses);
    if run.groups.len() < svj_geom::BuildGroup::ALL.len() - 1 {
        let _ = writeln!(t, "Only some groups were loaded: what another group holds is reported as floating here.\n");
    }
    let mut rules: BTreeMap<&str, [usize; 3]> = BTreeMap::new();
    for f in found {
        rules.entry(f.rule).or_default()[f.severity as usize] += 1;
    }
    let _ = writeln!(t, "| Rule | Errors | Warnings | Notes (hidden or deliberate) |\n| --- | --- | --- | --- |");
    for (rule, [e, w, n]) in rules {
        let _ = writeln!(t, "| {rule} | {e} | {w} | {n} |");
    }
    for (title, severity) in [("Errors", Severity::Error), ("Warnings", Severity::Warning)] {
        let _ = writeln!(t, "\n## {title}\n");
        for (i, f) in of(severity).take(SHOWN).enumerate() {
            let [x, y, z] = f.position;
            let times = if f.count > 1 { format!(" (×{})", f.count) } else { String::new() };
            let pose = if f.pose.is_empty() { String::new() } else { format!(", pose `{}`", f.pose) };
            let image = f.image.as_ref().map_or(String::new(), |n| format!(", [picture]({n})"));
            let _ = writeln!(t, "{}. **{}**{times} {}: {}. At ({x}, {y}, {z}), {} mm{pose}, seen: {}, owner `{}`{image}", i + 1, f.rule, f.parts.join(" × "), f.what, f.size_mm, f.seen, f.owner);
            let _ = writeln!(t, "   `{}`", f.command);
        }
        let more = of(severity).count().saturating_sub(SHOWN);
        if more > 0 {
            let _ = writeln!(t, "\n{more} more in findings.json.");
        }
    }
    let mut reasons: BTreeMap<&str, usize> = BTreeMap::new();
    for f in found {
        if let Some(why) = f.allowed {
            *reasons.entry(why).or_default() += f.count;
        }
    }
    if !reasons.is_empty() {
        let _ = writeln!(t, "\n## Contacts let through\n");
        for (why, n) in reasons {
            let _ = writeln!(t, "- {n} × {why}");
        }
    }
    save("summary.md", t)?;
    println!("{errors} errors, {warnings} warnings in {seconds:.1} s: {out}/summary.md");
    Ok(errors)
}
