# Area: sound (`svj-audio`)

State: clip E, approved by Maxim on 2026-12-24 and merged (`06d5628`). Clips and notes: an unpublished file. Status: `STATE-audio.md` (not in this copy).

## Files
- `crates/svj-audio/src/`: `gas.rs` (cylinders, pipes, silencer, noises, pops), `drivetrain.rs` (crank, control unit, flaps, limiter, gearbox, car), `mech.rs` (engine noise), `mix.rs` (plain microphone), `space/` (listener: head, hall, car body), `dsp.rs`, `wasm.rs`. Tools: `bin/svj-render.rs` (scenes), `bin/svj-space.rs` (probes).
- `web/src/audio/`, `tools/check_audio.py`, `tools/check_space.py`, `tools/audio_round.py` (not in this copy). Tests: `crates/svj-audio/tests/`. `new AudioContext` stops the page for 0.5 s if nothing has played for some seconds: that is a visitor's case. A probe that plays keeps the loudspeakers awake and finds nothing. What avoids it: `loudspeakersAwake` in `web/src/audio/index.ts`. `sinkId: none`, other options or only listing the devices do not. Preparing later moves the stop into the first turn of the camera. Probe: an unpublished file.
- Not this area: `svj-core` (frozen). The snapshot moves the visible parts: revs and roll belong to the picture too.

## Invariants
- Everything is computed. Recordings (`refs/audio`, an unpublished file) are for measuring only.
- Maxim's ear on headphones outranks critics and measurements. Clips for them: equal loudness in the idle, the start at its true level against it.
- `outside` (0 seat, 1 outside) parts the two models. Every change for outside is multiplied by it, so that the seat stays bit-identical. Prove it with `scene_cabin`, `scene_cabin_pull` and `scene_cabin_limiter`.
- New noise takes its own `Rng`: one more draw from a shared one changes every sound after it.
- `boxed` is 1 at a slow idle outside and 0 with fast gas. Changes for the idle go through it and leave revs alone.
- With the flaps shut (STRADA) the gas stays slow at any revs, so `GRAZED` does not silence the box: `SHUT_BOX_RPM` does. C had 5 to 6 dB too much bass in STRADA revs before that.
- `bypass` is where the flaps stand, `warm_bypass` where they would stand in a warm car. The silencer box follows the second, so its bass survives the open flaps.
- A changed start changes the course of the revs after it. Outside scenes are then no longer comparable bit by bit: compare levels over several `--draw=N`.

## Approved, do not touch
| What | State |
|---|---|
| Seat (idle, revs, pull, limiter) | "good"; keeps the older exhaust model |
| Revs, limiter | rev-tone-4; limiter-2: 7.3 cuts a second, rare deep falls outside only |
| Axle ratio | the real one, 3.546 instead of 2.867 ("real is good", 2026-12-27): only the 7 clips that drive differ from E, about a third quicker through each gear |
| Lift-off | plain noise pops, CORSA thinned by a third; pops closed |
| Walk round the car | `3c097cc`; its idle follows the idle outside, so it has changed with C (E = C within 0.5 dB) |
| Start and idle | E: "ok, E, let it calm down". The flaps close 15 to 20 s after the start and the idle calms down |

## What the start and idle rest on
- Physical: late spark and much air to heat the catalysts, unequal fuel on cold walls, noise by the sixth power of the speed at the moment.
- Fitted: silencer box (`SHELL_*`, `GROWL_*`, `NEARNESS`), ringing metal of the open pipe (`RASP_*`), what the box leaves of wave and noises (`BOXED`).
- Shortcuts: box and flaps have separate positions; metal rings only while the flaps are open beyond their warm place; first charges burn with twice their energy; banks blended below 300 Hz; fast idle sinks along a fixed curve.
- What is heard as gas hiss at idle is mostly `rough` and `late` (torn, scattered pulses), about 10 dB over jet and rush.

## Tried and rejected
In `docs/EXPERIMENTS.md` (not in this copy), rows "Sound:". Most useful: single wins do not add up; closeness to recordings does not predict the ear; no new pop mechanics.

## Checks
- `python tools/remote_check.py --only test,wasm` (not in this copy) (source only leaves this machine).
- `cargo run --release -p svj-audio --bin svj-render -- DIR`, then `python tools/check_audio.py --input DIR --out REPORT`. Scenes: `svj-render DIR --scenes [--draw=N] scene_start_idle ...`; the same with a build of main.
- `python tools/target_slot.py run -- python tools/check_space.py --out DIR` (not in this copy).
- Scratch scripts in an unpublished file: `anger.py` (start and idle against three real starts), `noise.py` (each noise alone), `stage.py` (the wave along the pipe), `approved.py`, `approved2.py` (approved scenes against main and C), `clips.py` (listening clips).

## Values that could be shown on the car (later, `docs/PRODUCT.md` (not in this copy))
The worklet copies the whole `AudioStateSnapshot` into shared memory after every 128 samples (2.7 ms); the page reads it once per frame (`shared.snapshot(name)`).
| Value | Reaches the page today? |
|---|---|
| Flap opening | yes, `exhaust_valve` (0 shut, 1 open), read by the telemetry panel. One value: both banks move together in the model. In the seat it follows the older model, so the flaps close when one gets in within 20 s of a cold start. No flap is modelled in the exhaust geometry yet |
| Firing cylinder | yes, from `crank_theta` with `crank::FIRING_ORDER`; `cylinder_pressure` (12 values, bar) shows the burn itself |
| Revs, throttle, gas temperature, bangs; load | yes, already used (`live` in `main.ts`); the internal `load()` not; `torque`, `power_kw` and `throttle_effective` do |
| Pressure in the pipes | no: only inside `gas.rs` (`arriving`, `pipe1`, `pipe2`, `tail`). Needs new snapshot fields: an ABI change in `svj-core` |

## V12 Telemetry (`web/src/telemetry/`, off by default, loaded only when switched on)
- `outputOf(audio)` gives the node that is heard, for side branches only: an analyser (spectrum) and `svj-tap`, a worklet without output that puts the snapshot and sound of every block (375 a second) on a tape for the page. Both go when the panel closes. The sound is the same to the bit with it (offline render, SHA-256).
- No field says "limiter": `EngineWatch` takes it from full revs with fuel asked for and charges that do not burn (p·V^1.3 after the top against before). A change of `FUEL_CUT_RPM`, the shift or the burn must keep `telemetry.test.js` green. No text on the page's canvases per picture: it makes the browser finish all styles first.

## Open defects
- The start is louder against the idle than in three real starts (flare 9.7 dB, real -1 to 6).
- Seat and outside use different exhaust models.
