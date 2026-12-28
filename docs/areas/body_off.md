# Area: the mode without the body ("Mechanics")

The body goes apart (Maxim's choice, 2026-12-24), with the carbon tub left standing; a switch lets it go too. For "less motion" it fades (`dissolve`). "See inside" turns the casings of engine and gearbox to glass, in slow motion. The old X-ray view is gone.

## Files
- `web/src/departure.ts`: which part leaves with which piece, when and where to (`PIECES`), how much of it is left (`Presence`) and which samples show it (`seatsOf`). A pure function of `view.body` (`gone` 0 whole .. 1 gone, `inside` 0 .. 1), so it can turn round at any moment and a film can ask for any moment. `hallFor`: stronger lamps for the bare mechanics, gains in `bare` of each setup in `gpu/lights.ts`. The roof of the tub gets its light from the lamps above the flanks: more than on the whole car and the polished frame rails behind it glow, still more and it turns white; the sides from the walls, whose share also goes to the wheels.
- `web/src/slow.ts`: slow motion of crank and wheels, 24 times. Only the picture; the sound runs on.
- `interaction/controls.ts`: `setBodyOff`, `setInside`, `setSlowMotion`, `moveBody` (runs `gone` and `inside`; the casings close before the body comes back), `sit` (no seat without a cabin). Keys N and X, panel "Inspect". No buttons on the car while the body is missing.
- `main.ts`: `depart` after `solvePose`. Low beams and cabin light go out before their part leaves.
- `crates/svj-geom/src/body/skins.rs`: cuts the shell into the pieces that leave, last step of the stage "bay". Parts 212 to 222.
- Renderer: `gpu/scene.ts` (`writePresence`), `join.ts` (`marksOf`, `TreePiece`), `tlas.ts` (what rays meet), `realtime.ts` (`dissolve`, `casings`), `temporal.ts`; shaders `dissolve.wgsl`, `visibility.wgsl` (`dissolve_*`, `KEEP`), `casings.wgsl`, `layers.wgsl` (`casing_look`), `temporal.wgsl` (`fades`).

## How it works
- A gone part gets an empty matrix. Every pass takes that for out of view: main picture, mirror in the floor, glass, rays, path tracer. Nothing has to be told apart.
- Half there: true blending in the four samples a pixel has anyway (`dissolve.wgsl`). Each sample has a seat: a car without the parts farthest on their way, without some more, and so on to the one with only what stays. Seats are mixed by exact shares (`frame.seats`), so there is no pattern and nothing to smooth. Pipelines of their own, only while something is half there; the whole car uses the usual ones.
- Four seats allow three shares under way at a time: pieces fade in groups (`FADES`). `seatsOf` throws at a fourth, `departure.test.js` runs through both ways.
- Half-resolution texels (shadows, mirror rays) look at one sample: seats are dealt out to them irregularly, more to those that count more, none without (`first_seat`), and half-faded surfaces look two to three texels far for their light (`search`).
- A pixel shows up to four surfaces then: the lists of surfaces have room for 2.5 a pixel instead of 1.5, 33 MB at 1080p, only while the body is on its way (`lists` in `realtime.ts`, `crowded` and `roomy` in `scene.ts`). They are made ahead, one a frame: both in one frame took 6 to 8 ms.
- While something is half there reflections are "soft" as on Medium (`reflections` in `scene.ts`): -0.9 ms, 0.2 of 255 on average, no step to be seen.
- The small renderer still lets a share of its samples through by a pattern that stands still (`samples_of` in small.wgsl): nothing blinks there, close up one sees dots.
- Panes are drawn over all four samples while something is half there and find out themselves what stands before them (`shown_of` in `glass.wgsl`), for samples do not count alike then.
- Rays meet a part as long as more than half of it is there, and where it is. Every triangle in the ray trees is marked with its piece: a gone piece is passed by, a moving one is a second look into the same tree, with its own matrix and everything else hidden. No tree is there twice.
- Every node of the ray trees notes which pieces lie below it (`gpu/below.ts`, spare upper bits of its two references), so a ray turns round at the first node with nothing else below: engine view, looking inside, 34 to 27 ms. An instance says only what is hidden of its own tree (`tlas.ts`): on the whole car that is nothing, the notes are not read, and it costs nothing there.
- Roof and frames of the bare chassis (`COMES`) come before the first panel goes; the whole car has empty matrices for them. They are casings as well and turn to glass.
- Flat casings that look up mirror the lamps only faintly (`SHEET_MIRRORS`), or a white sheet lies over the gearbox.
- See inside waits until the mechanics are on the card (`awaitsInside`, `raytrees.md`): neither body nor casings give way before, the switch pulses, after 0.4 s a line says so, and no path tracing begins. Casings fade like a panel, and the nearest one is laid over the picture as thin clear glass (`lay_casings`). Rays pass casings by from half way on; the path tracer's camera sees the nearest one. The tub fades like that too but has not left (`Presence.stay`): else rays and camera lose it.
- **See inside with the small renderer** (computers only, 2026-12-28): nothing of it exists until the pointer comes to the switch or it is pressed. Then `buildInternals` (`small/geometry.ts`) builds, thins (0.6 mm) and keeps the `internals` and the air filters, 301,000 triangles; `Pieces.insides` puts them into one mesh with what stays of the car (129 MB of buffers), its light baked with and without casings and mixed by `inside` (`mix_light`). While `inside` > 0 it is drawn instead of the car; `layGlass` lays the nearest casing over the finished picture (`casing_look` of the big renderer). Vega laptop: there after 7 s the first time, 2.5 on later visits; 75 FPS from afar, 48 close to the engine (own counter, one run).
- The reference for "the body rocks" is `SuspensionStatic`, not `ShellStatic`: that one can be gone.

## Invariants
- **The body waits for the camera:** switched off from the seat, nothing comes apart until the camera is out (`moveBody`, `director.inOrbit`), or the cabin dissolves around the eye. Airflow needs the body: its switch is hidden without one, and it goes off with it (`setAirflow`).
- A new part: does it belong to the body? Then a line in `PIECES`. What is not there stays with the mechanics.
- Shares have to be written once more when the body is back (`bodyOff` in `scene.ts`), or the car has no glass.
- Where samples count unlike each other nothing may be guessed from two of them: `plan_shading` took samples 1 and 2 for the surface of 0 and 3 and dropped a whole fender for single frames (`veiled` turns that off).
- Plain sheets (`BayLiner`, `UnderbodyStatic`) fade where they are: flying they look like loose boards.
- Cabin and tub fade where they are too: the closed roof of the tub stands right over the cabin.
- What lies on the step of the sill (letters of the name plate) leaves with the flank, not with the cabin (`STEP` in `skins.rs`, test `sill_plate_leaves_with_its_step`).
- A painted piece never stays with the cabin (`skin_of(.., painted)`, test `no_paint_stays_with_the_cabin`): the green strip on the shut pillar did.
- What the old picture follows where a panel is more than half gone (`came_from`): first what stays behind it, then the panel, last the empty dark. Panel before what stays: the engine behind it blinks (2,003 blinking pixels a picture against 177). The dark before the panel: the flying roof becomes a grid of dots.
- `skins.rs` keeps every seal in one piece; the lint rule `seal-hole` finds a cut one.
- Reduced motion always takes the plain fade.

## Tried and rejected
| Tried | Result |
|---|---|
| Sheets and wheel arches fly with the cabin | grey boards in the air; the cabin goes through the bars of the tub |
| Usual blending of frames while something fades | blocks of 3x3 pixels switch on and off |
| Old picture never cut back | five to six copies of every edge behind a flying panel |
| A ray tree per part beside the joined ones | +206 MB on the card |
| Rays pass a piece by as soon as it moves | the bay is lit through a panel that is still there, and a step of the light when each one starts |

| A share of the four samples by a pattern of 16 numbers, smoothed over frames (until 2026-12-27) | grain, scales on the green, and with the guess above whole panels gone for one frame |
| Parts stay solid, fly twice as far and sink into black | black shapes before the car, and another movement than the approved one |
| The usual 20 frames of memory for what fades where it stands | the seats go out in one last step; now 5 frames (`VANISHING`) |
| Seats turning with every block of 2x2 pixels / with every pixel | bars on the panels: each seat fell just outside the blur of the shadows / a texel forgot its shadow every second frame |

## Open
- The control and the part table still say `xray` (`XrayRole`, `ControlState.xray`, `cam_xray`): later, an ABI change, to be made when nobody else has one open. Role `GlassShell` now means the same as `Opaque`.
- `FrontInputShaft` is `Opaque` until the front differential is rebuilt (svj-w10-motion takes it back to `XrayOnly`).
- The steering wheel leaves with the cabin; column, rack and wheels go on steering.
