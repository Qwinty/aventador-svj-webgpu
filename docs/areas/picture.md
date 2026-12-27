# Area: picture quality (levels, Auto, frame limit, panel "Picture")

State 2026-12-24, branch `t3/picture-quality-auto-simple-advanced`. Every knob with its cost: an unpublished file.

## Files
- `web/src/picture/levels.ts`: data only. `Quality` (numbers for the renderer), `HIGH_QUALITY`, the six `KNOBS`, `LEVELS`, `COST`; `Tables` holds levels, sizes and costs, `BIG` the desktop's, `small.ts` those of the small renderer (`phone.md`).
- `auto.ts` (which level, the ladder), `follow.ts` (`Follow`, Auto at work), `place.ts` (where the visitor is), `pacing.ts` (frame limit): pure, times in, decisions out. `settings.ts`: the one place that checks what comes from address, store and panel. `index.ts`: `Picture`, joins them. Tests: `picture.test.js`, `follow.test.js`. `rest.ts`: when the page's loop stops.
- `web/src/ui/picture.ts`: the panel. `main.ts`: `account` (what a frame cost), the loop asks `pacer.refresh`.
- Renderer: `setQuality` in `gpu/index.ts`; the numbers sit at the end of `Frame` (`q_*` in `common.wgsl`), so no level needs a pipeline of its own. Passes of rays that are off are left out one by one (`Realtime.frame`).

## Rules
- **High is the picture of captures, benches and critics.** `harness.ts` sets it before every picture; `Picture` does not exist there. A look at another level: `capture.py --quality '{"scale":0.67}'`, or a `quality` key in a shots file.
- A change here must leave High as it was: `ident.py MAIN MINE` in an unpublished file (one browser, main twice). In real time main differs from itself in up to 160 pixels by one level. Path traced, the second build differs from the first in 187 pixels even if it is a copy: only the first one gets the better ray trees.
- Real-time frames have `quality.scale` times the pixels of the screen; `temporal.wgsl` keeps its history at screen size and takes them in with `coarse()`. So a new scale never flashes. Everything the page draws itself, and the path tracer, always has the screen's pixels. With a scale of 1 `coarse()` is not used.
- `coarse()`: a narrow kernel shows single coarse samples as a grid in bright gradients; the box to cut back to is weighted around the pixel of the screen for the same reason.
- Another quality is treated like movement for 20 frames (`restyle`), so the old picture is gone within a third of a second; a still or a traced picture goes back to real time first.

## Auto
- First a guess from the kind of card, then 24 frames of the entrance, median of the card's own clock (without `timestamp-query`: from sending to done, and only after all shaders are there). One number is kept, how slow the machine is against the laptop (`slowness`), with card and build; pixels are in the formula, so another window needs no new measurement.
- Until the better ray trees are there frames take 1.18 times as long (`PLAIN_TREES`): taken out of the measurement. Every visit measures its entrance, always the same view; a stored number is replaced only by one 15 % better (the machine was busy then), for the next visit. A second measurement later in the same visit is wrong: it met a cheaper view, took High and lost resolution in front of the visitor.
- Highest level that holds 60 in its dearest view with 14 % to spare, for which it may give up 13 % of its resolution (`GIVES`); if not even Low does, Low as fine as 30 allows. With a frame limit it aims for that instead: at 24 the laptop gets Ultra.
- **A level for each place** (`Follow`, 2026-12-27): seat; car shut, deck open, body off or see inside, each far or near. Going there takes the level it had; what is found is kept for the next visit (`svj.picture.places`: card, build, pixels, rate). It moves on a ladder of levels and sizes (small renderer: sizes only); Low stands alone, its shade has to be baked.
- Down after 1.5 s too slow (0.7 s under 30), up after 8 s with room; a step up that is taken back within 30 s doubles the wait. Finer only while the camera moves, coarser at once with another view; while it stands only downwards, 10 s apart. The least rate is aimed at with a tenth to spare: right at its edge every second frame is late.
- `load`, how slow the machine is against what a place showed, goes along to the others and is not kept; up to 1.12 it is ignored, two views of one place lie as far apart. A place counts from where a glide or walk leads. Frames while the page moves the camera, takes the body off or changes the light do not count (`passing`): the body on its way takes 1.6 times as long.
- **Before you change it, replay**: `web/scripts/auto_replay.mjs` plays recorded frames (`recorded.json`, new ones with `tools/auto_record.py` (not in this copy)) to two Autos, 9 machines, 9 scenes. No scene may be under 30 more often. Machines but the laptop are scaled, the phone is made from its medians.
- The laptop gets **Medium** at 73 to 65 % (measured slowness 0.95 to 1.16; with 15 % given up it got High on some visits): High takes 17.3 ms in the cabin and at the engine, 60 frames leave 16.7.
- **Lost graphics card** (`lost.ts`, `drawOn` in `main.ts`): once per visit the page draws on with a new renderer, Auto one step lower (`stepBelow`, `Tables.most`; what the visitor has set stays stored); before the entrance is over it reloads itself instead. The second time: a message with "Reload", and Auto begins at that step on later visits (`svj.picture.step`) until the visitor chooses or the build changes. A test takes the card away with `device.destroy()`: the page itself never does.
- A card 4.67 times slower than the laptop gets Low at 50 %: 28 ms, 36 FPS (`weak.py`); with shadow rays it was 40 ms. Below that comes the level Basic (svj-w13, `offers` of the renderer). Steady? `steady.py` in an unpublished file: doors, lids, body off, See inside while the camera turns.

## Low: baked shade (`web/src/gpu/shares.ts`, knob Shadows "Soft")
- 8 bytes per corner, 48 MB, worked out by `Baker` (`baked.ts`) with a last stage of its own, `baked_shares.wgsl`: which share of the lamps' light arrives, and a bit for each of 30 fields of the sky (`sky_bits.wgsl`). Lamps and materials stay those of the other levels: `realtime.wgsl` asks `share_at` where the others ask a ray (`q_shadows` 2), and `free_towards` for a mirrored lamp. An average openness instead of the bits let the thin tubes of Blades shine where they are hidden (white patch on the diffuser). About 2.3 ms less than rays. While it bakes 137 MB more for a moment. No noise, but no sharp shadow edges either.
- Starts once doors, lids, body and front wheels have stood for 0.1 s, or the lamps are others (`view.light`); one side of the car per piece, fades over 0.4 s. Until the first bake is done (or if it fails) Low has its rays. Frames meanwhile do not count for Auto. The harness waits for it (`baked`).
- **Body off and See inside**: baked too. The shares hold for the set of parts that is there (`Shares.fits`): gone parts and glass casings have an empty matrix in the bake (`throwing`), the lamps those of the bare mechanics. On the way, and until the new shares are there, Low has rays: the old shade would keep the engine as dark as under the closed body. The switch from rays to the new shade fades over 0.35 s while the camera stands (`Farewell`, `settles` in `gpu/index.ts`); without it the lip of the splitter jumped by 30 levels.
- A matt floor keeps rays for the car's shadow on it. Lamps in the cabin are taken for seen from everywhere they reach. Corners that see nothing are mostly stuck in a joint and count 1/25 beside others. Bare metal looks at a cone of the sky, not at one direction, or half of a damper is black.
- **Modelled inside out** (`node unpublished-file FILE.wasm body,engine_bay,wheels`): corners look inwards, the shader gives them a middling share. Turn round when you work there:
  - `BayLiner`, gloss black: both lugs of the engine brace, two sleeves each (`lug` in `engine_bay/brace.rs`). Certain.
  - `TailSkin`, paint, x 0.35, y 0.86, z -1.82: a pair on the tail. Look first.
  - `DoorL`, `DoorR`, satin black, y 0.55, z 0.56: a small piece at the front of each door. Look first.
  - Named by the script too, but seen from inside, so probably right: carpet of the front trunk, front wheel arch liners. The rims are not closed, it cannot tell.

## For whoever goes on
- **Cutaway on demand**, agreed with svj-w10-body-off: an unpublished file. The group also builds `PropShaft`, `FrontInputShaft` and `HaldexCasing`, which always show; a piece of the inside, `EngineInternalStatic`, is built in `engine_bay/airbox.rs`. Hook on `Controls.setInside`, fetch when the pointer reaches the button. `Shares` takes its corners in `Scene.load`: with more of them it needs a new bake and a larger buffer.

## Frame limit and rest
Every n-th refresh, the same n each time, never faster than the limit by more than 6 %: 24 on 120 or 144 Hz, but 20 on 60 Hz (24 there would stay for two and three refreshes in turns). The panel says so. Pictures at rest are not held back. **At rest** (2026-12-26): a finished picture is not drawn again (`rests` in `PageRenderer`): path traced after `MAX_SPP`, without path tracing after 128 calm frames, small renderer after 64. 12 s later the loop stops too; input, window, `setView` and the controls wake it (`STIRRERS`). Something new that changes by itself without any of these must call `rest.wake()`, and count in `rests`. `?rest=off` keeps drawing, for scripts that time pictures at rest.

## Tried and rejected
| Tried | Result |
|---|---|
| Floor image at 1/3 or 1/4 | saves 0.2 to 1.1 ms, stripes along slanted edges |
| Lamps in twice as many turns | saves 0.4 to 0.8 ms, a weave over moving paint and leather |
| Floor image at full size | overflows the ray lists (`half_width`): 150 ms a frame |
| Twice the shadow rays for Ultra | +0.7 to 1.8 ms, no difference found; 150 % resolution shows in the cabin |
| Half of the coarse mirror rays, no shadow rays where they hit (Medium until 2026-12-24) | saves 0.9 to 2.2 ms; clouds, hatching, 25 % more flicker at the engine: 73 % resolution costs less and looks better |
| Low with mirror rays or four surfaces a pixel | +0.9 to 3.6 ms, hardly calmer; 75 instead of 67 % resolution takes more gaps out of lines for 0.5 to 1 ms |
| Fewer shadow rays, 13 looks at the floor, mirror rays of 3 m, no vapour, no glow | save 0 to 0.3 ms |

## Open
- 1x instead of 4x raster: 0.6 ms and about 60 MB, needs pipelines of its own.
- Phones (measured by svj-w13 on an Adreno 730 with a stand-in, not our shader): four samples kept in an `array` and read with a changing index in a loop took 30 ms, written out by hand 3.5. `realtime.wgsl` does so where it finds the surfaces of a pixel (`surfaces`, `share`, `owner`) and in `shows`/`seen`. On NVIDIA it does not matter; write it out before Low goes to phones.
