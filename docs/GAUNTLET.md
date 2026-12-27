# Gauntlet Loop & Anti-Plateau Protocol (Hardened Post-Retrospective — Aventador SVJ)

Designed from real post-mortem data of a 31-round / 17-hour procedural WebGPU Gauntlet run to prevent score plateaus, critic parroting, parameter oscillation, silent regressions, and silent performance decay.

---

## 1. Integer-Only 1–10 Visual Scale (Strictly No Decimals)
Fractional scores (`6.5`, `7.5`, `8.2`) are **strictly forbidden** (programmatically rejected by JSON verdict validation).

| Score | Anchor Definition |
| --- | --- |
| **1–3** | Broken geometry, missing components, unreadable silhouette, or severe shader failure |
| **4** | Recognizable as a Lamborghini Aventador, but wrong SVJ proportions, missing aero, or toy-like blobby surfaces |
| **5** | Correct overall proportions, but unmistakably CG at first glance |
| **6** | Decent hobby 3D render; multiple material, lighting, crease, or reflection flaws visible without zooming |
| **7** | Strong AAA game-engine quality; reads as CG within 2–3 seconds of looking |
| **8** | **Target bar.** Passes as a real studio photograph at first glance; flaws require deliberate close inspection |
| **9** | Photorealistic even under close inspection; only a domain expert spots subtle tells |
| **10** | Indistinguishable from a reference photograph even side-by-side at native 1:1 resolution |

---

## 2. Explicit Severity Definitions & Programmatic Score Ceilings
Every critic MUST output structured JSON (`gauntlet/round_NN/critic_{1,2,3}.json`) listing **defects first, score second**. Each defect requires: `camera`, `crop_bbox` (native 1:1 pixel coords), `ref_match`, `severity`, `layer` (`geometry | material | light | renderer`), and `description`.

- **`critical` (caps score at 5):** Wrong Aventador SVJ silhouette/proportions, broken/missing signature part (e.g., missing ALA 2.0 wing/moustache slots, low LP700 exhaust instead of high twin titanium tips, floating wheel/panel, misplaced V12 in cutaway), severe shader/alpha/depth artifact, or visibly plastic/toy surface across a full panel.
- **`major` (caps score at 6):** Clearly visible CG tell without zooming — soft/blobby stealth-fighter creases, wavy/broken panel reflection, missing shutline continuity, flat green paint lacking Verde Ermes depth/emerald-gold flake transition, fake checkerboard carbon instead of 2×2 gloss twill, broken Floor #2 mirror reflection, or obviously fake interior/engine detail.
- **`minor` (3+ caps score at 7; ≤ 2 required for 8):** Subtle flaw requiring close inspection at 1:1 — slight micro-aliasing on a trim edge, minor roughness mismatch on Pirelli Corsa rubber, slight flake density variance, or subtle seam shading quirk.

**Programmatic enforcement (`tools/check_verdict.py`):**
- Rejects any non-integer score.
- Verifies `capture_manifest_sha` matches the current round and rejects duplicate MD5 verdicts (prevents stale log overwrite bugs).
- **Recomputes the severity ceiling in code** (`min(raw_score, ceiling)`) so a critic cannot forget its own cap.

---

## 3. Blind Critic Independence & Control-Image Calibration
1. **Model policy:** Every image pack goes to **two blind critics in parallel, from different model families**: **Opus 5.6 High** (`claudeAgent`, `claude-opus-5-6`, `{effort: "high"}`) and **Gemini 4 Neon High** (`antigravity`, `gemini-4-neon`, `{thought_level: "high"}`). Each runs in a **fresh, zero-history context** outside this repository and never sees the other's verdict. When a round first appears to pass, a second fresh pair on a reshuffled pack must confirm it.
2. **HARD BAN on prior defect lists & metadata:** NEVER pass previous defect lists, previous round scores, round numbers, builder notes, or the target score (`8/10`) to the scoring critics — not even with "score first, read later" instructions (which historically caused 61% verbatim coordinate parroting). Defect-closure tracking happens in a separate post-scoring step after both blind JSON verdicts are hashed to disk.
3. **Aggregation:** Each critic gives integers, and severity ceilings apply to each critic separately. A camera's score is the **average of the two models, rounded down** (7 and 8 make 7), then the **minimum** across cameras within a tier (never average cameras). A gap of 2 or more marks the camera as disputed: the coordinator compares both defect lists with the image before dispatching a fix.
   - **One critic only, or an unchanged camera** (Maxim, 2026-12-24): a fault that only one of the two critics names, or on a camera whose picture did not change since the last round (`pre_gauntlet.py`), is first compared with photographs of the real SVJ by the coordinator. Only a confirmed fault gets a worker; a refuted one is logged as a false alarm with the photograph's name.
   - **Locked decisions** (`docs/PRODUCT.md` (not in this copy), "Locked") are no faults, whatever a critic says.
   - **Captions for intended states:** `pack.json` tells for a camera what was opened or taken off on purpose (`STATES` in `tools/make_critic_pack.py` (not in this copy)). Neutral words only: no hint of rounds, faults, targets or which picture is ours.
4. **Control-Image Calibration (Mandatory):**
   - Pre-seed `refs/holdout/control_mediocre.jpg` (not in this copy) from an early Wave 1/2 basic-shader/clay render (`5/10` anchor).
   - Mix real SVJ holdout photographs from `refs/holdout/` AND `control_mediocre.jpg` blindly into the critic image pack.
   - **Auto-void rule:** If either model scores a real holdout photo `< 9`, OR `control_mediocre.jpg` `> 6`, **void the critic round** and recalibrate crops/prompt before trusting any score.

---

## 4. `best-g6` Tag, Randomized A/B Pairwise Gate & Auto-Revert
- In Wave 3, **never commit speculative Gauntlet fixes directly to `main`**.
- Pin tag `best-g6` at the best verified build (initialized at Wave 2 integration).
- Every Wave 3 fixer branches from `best-g6` in an isolated worktree.
- Before calling full scoring critics, run `tools/pre_gauntlet.py` (not in this copy):
  1. **5× amplified pixel-diff heatmap** (`|candidate - best-g6|`) across all 12 cameras — verifies the fix actually changed rendered pixels and flags unintended side-effects on untouched cameras.
  2. **Quantitative color/exposure telemetry** (lit Verde Ermes RGB, shadow emerald RGB, Floor #2 mirror contrast & radial fade, pitch-black void corners `RGB < 3`) — kills phantom lighting false positives.
  3. **G1–G3 re-check** automatically if any file under `crates/svj-geom/` changed.
- **Four-camera guard before a merge into main** (Maxim, 2026-12-24): a branch that changes light, paint or glass for the whole car, or anything on 4 and more cameras, shows `cam_front_34`, `cam_front`, `cam_side` and `cam_doors_open`, path traced and real time, beside the pictures of `best-g6`. The coordinator looks at all eight pairs at full size. One new serious fault: back to the worker, however many old ones are gone (blue shade in Round 4, white tube in Round 6).
- **Randomized A/B blind pairwise check** (`best-g6` vs `candidate`, randomly swapping A/B labels per camera):
  - Advance `best-g6` and merge ONLY IF: wins pairwise on targeted camera(s), **zero regressions** on non-targeted cameras, AND passes locked perf/shimmer gates.
  - Otherwise: log findings in `docs/EXPERIMENTS.md` (not in this copy), **discard/archive the branch (NEVER compound fixes on a regression)**, and branch the next attempt cleanly from `best-g6`.

---

## 5. Uncheatable 4-Tier Escalation Ladder (Anti-Plateau)
Who fixes: `docs/ORCHESTRATION.md` (not in this copy) §1 *Resume or fresh*, on a new branch cut from `best-g6`. Always a fresh worker when a defect has survived two attempts by the same one.

Tracked per fault in `docs/EXPERIMENTS.md` (not in this copy), table "Repeat faults": one row for a fault through all rounds, whatever its number in a round, with attempts, tier, what was tried and what comes next. An attempt is a merged repair that the next round still names. The coordinator updates the row at every merge and round, and a brief for such a fault states its tier and what is forbidden. Soft prose rules fail — enforce mechanically:
- **Attempt 1 (Targeted Fix):** Single-layer fix (max 1 layer, max 2 defects from one root cause — **no "fix everything at once" shotgun passes**).
- **Attempt 2 (Mandatory Diagnosis + Isolated Macro Bench):** If the defect survives Attempt 1, the worker MUST:
  1. Strip overlying layers / inspect bare substrate (`clay`, `wireframe`, `normal-only`, `albedo-only` AOVs).
  2. Measure quantitative pixel/geometry deltas vs `refs/engineering/` or `refs/lookdev/` (RGB ratios in lit & shadow, mm silhouette error, crease sharpness). If no crisp close-up look-dev target exists for that specific sub-feature, generate one on demand in `refs/lookdev/generated/` using **Nano Banana 3** (`--nano3 --resolution 2K`, see `AGENTS.md` (not in this copy)).
  3. Prove the fix on an isolated 1:1 macro test rig before full-car capture.
- **Attempt 3 (Hard Representation Switch):** If the defect survives Attempt 2, **scalar/shader parameter tweaks are forbidden**. The worker must declare a structural representation change in `docs/EXPERIMENTS.md` (not in this copy) (e.g., new SubD crease/fillet topology, anisotropic 2×2 twill carbon micro-facet model, Deliot–Belcour stochastic glint upgrade, or explicit geometric detail replacing a shader hack), verified via `git diff` by the Coordinator.
- **Attempt 4 (Hard Stop-Loss):** If the same defect survives **4 rounds** (including a structural switch) without advancing `best-g6`, mark it `PLATEAU-CAPPED` with root-cause evidence and move to the next bottleneck.
- **Overnight Budget Cap:** Wave 3 is capped at **max 15 Gauntlet rounds total** — deliver the pinned `best-g6` build with full telemetry rather than looping indefinitely.

---

## 6. Locked Performance, VRAM & Temporal Shimmer Gates
- **Before every round:** a valid `tools/quiet_bench.py` (not in this copy) of the candidate against `best-g6` (Rounds 3 to 6 went without one), and the shader store under 5.3 MB (`tools/visitor.py` (not in this copy)).
- **Locked Resolution:** `tools/capture.py` (not in this copy) asserts exact `1920×1080` at `internal_scale = 1.0` (never silently downscale internal resolution to fake FPS).
- **Dual Real-Time FPS Gate (RTX 3060 Laptop GPU):**
  - **Above 30 FPS, `p95 ≤ 33 ms`** at quality High (Maxim, 2026-12-24; was avg ≥ 40).
  - Check `nvidia-smi` before captures: require `< 15%` foreign GPU load and **`< 4.5 GB` VRAM**. **Serialize all GPU captures/bakes** on this 6 GB VRAM card — never run 2 headless WebGPU browsers concurrently.
- **Automated Temporal Shimmer Metric (60-Frame Orbit):**
  - Compute high-frequency frame-to-frame luminance delta variance across consecutive orbit frames in Python; reject builds whose flake/carbon-weave shimmer index regresses `> 15%` vs `best-g6`.

---

## 7. Gate Cascade (Never Skip Ahead)

| Gate | Scope | Automated vs Critic | Exit Condition |
| --- | --- | --- | --- |
| **G1 Proportion** | Orthographic overlays (side, front, rear, top) | Automated script | Key dims ±5 mm (`4943×2098×1136`, WB `2700`); side contour ±10 mm; other views ±15 mm |
| **G2 Surface** | Zebra stripes + crease continuity + chrome ball | Automated + visual | Crisp intentional hexagonal creases; smooth continuous zebra flow across flat/crowned panels |
| **G3 Panels (Clay)** | Bare clay render of full body & scissor-door/hood clearances | Automated + critic | Consistent 3–4 mm shutlines, crisp 1.2–1.8 mm edge bevels, zero open/close collisions |
| **G4 Light Rig** | Chrome ball, 18% grey ball, faceted Verde Ermes + 2×2 twill carbon test panel on Floor #2 mirror | Opus + Neon blind critics | Path-traced test panel **8/10**; real-time **≥ 7/10** @ `≥ 40 FPS`, `p95 ≤ 33 ms` |
| **G5 Materials Macro** | Verde Ermes + carbon macro (`lookdev_08`), Leirion bronze wheel + CCB + Pirelli (`lookdev_09`) | Opus + Neon blind critics | Each close-up scores **8/10** |
| **G6 Full Car** | 12 fixed cameras + 1 random anti-overfit camera + 60-frame orbit | Pre-check + Opus + Neon blind critics | Path-traced stills **≥ 8/10** (min across T0 cameras); real-time **≥ 7/10** at `≥ 40 FPS` & `p95 ≤ 33 ms`; shimmer passes |

---

## 8. Fixed Camera Rig (13 Standard + 1 Random — Mapped 1:1 to `refs/lookdev/INDEX.md` (not in this copy))
1. `cam_front_34` — Hero front 3/4 (`lookdev_01`, Floor #2 mirror reflection, Verde Ermes, bronze Leirion rims, Y-DRL, ALA 2.0 front splitter)
2. `cam_rear_34` — Hero rear 3/4 (`lookdev_02`, ALA 2.0 carbon wing, high twin titanium exhausts, multi-strake diffuser, Y-blade taillights)
3. `cam_side` — Long-lens side profile (`lookdev_03`, 135 mm equiv, checked against `blueprint_aventador_1.gif` + SVJ aero delta)
4. `cam_front` — Low straight-on front (`lookdev_04`, 85 mm, SVJ moustache slots, symmetrical Y-DRLs, mirror reflection)
5. `cam_rear` — Straight rear (`lookdev_05`, hexagonal mesh, high twin titanium exhausts, dorsal wing pylon)
6. `cam_top` — Overhead plan view (`lookdev_06`, stealth hexagonal hood/roof/engine deck louvers)
7. `cam_doors_open` — Front 3/4 with both scissor doors raised `62°` (`lookdev_07`, gas struts, carbon sills, cockpit peek)
8. `cam_macro_paint` — 1:1 close-up on fender crease, Verde Ermes emerald-gold flakes & 2×2 gloss twill carbon splitter (`lookdev_08`)
9. `cam_wheel` — Bronze center-lock forged Leirion Y-spoke wheel, Pirelli Corsa 355/25 ZR21, 380/400 mm cross-drilled CCB & caliper (`lookdev_09`)
10. `cam_engine` — Open rear deck onto L539 V12, carbon X-brace, firing-order plaque & horizontal pushrod-dampers (`lookdev_10` + `real_l539_engine_2..4`)
11. `cam_cockpit` — Open driver door into fighter-jet cockpit: red flip-up start cover, Alcantara/carbon console, TFT tach (`lookdev_11`)
12. `cam_xray` — Emerald-glass X-ray cutaway showing 147.5 kg carbon monocoque, true rear-mid L539 V12, forward 7-speed ISR transaxle, and horizontal front/rear pushrods (`lookdev_12` visual mood + `real_l539_engine_3` & `oem_diagrams/` geometry)
13. `cam_driver` — From the driver's eye, door open, cabin lamps on: wheel, instruments, console (since round 2, no lookdev picture; in the same change `cam_cockpit` moved so that the seat shows. Both builds of a round are pictured with the same list, so A/B stays fair; scores of `cam_cockpit` before and after round 2 are not comparable)
14. `cam_random_N` — Newly sampled unobstructed orbit pose every round (anti-overfit)

---

## 9. Acoustic Critic Protocol (Wave 1 & Wave 3 — L539 6.5L NA V12)
- Render 5 standardized native 48 kHz WAVs from `svj-audio`:
  1. `idle_850rpm.wav` (velvety 6th-order 85 Hz rumble + organic cycle-to-cycle variance)
  2. `cold_start_bark.wav` (starter crank → flare to ~2,400 rpm → settle to idle)
  3. `free_rev_blips.wav` (instant NA throttle blips to 7,500–8,500 rpm + CORSA overrun crackles/pops)
  4. `dyno_pull_3rd_to_8500.wav` (full-load WOT sweep 2,500 → 8,500 rpm — unmistakable F1 6th/12th/18th-order scream!)
  5. `corsa_isr_shifts.wav` (WOT 2→3→4 upshifts with brutal 50 ms ISR torque-cut gunshot bark + rev-matched downshift)
- Automated checks (`tools/check_audio.py` against `refs/audio/`): zero NaNs/clipping, RPM-aligned 60° V12 order spectrum (`6×`, `12×`, `18×`, `3×`), spectral tilt matching `ref_svj_dyno_pull_nm2255.wav` & `ref_svj_dyno_300kmh_nm2255.wav`, clear `STRADA` vs `CORSA` bypass-valve high-frequency lift, autocorrelation loop detector `< 0.98`, plus exported Mel/STFT spectrograms.
- Final beauty check: Maxim's ears in blind A/B after overnight delivery.
