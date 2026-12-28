# Area: path tracer, soft switch, glass, matching the two renderers

State `6138be6` (2026-12-24). How a real-time frame is built is in `render.md`. Numbers and pictures: an unpublished file (switch) and `glass/README.md` (all the rest). Levels are of 255, "a / b" is real time / path traced.

## Files (`web/src/`)
- `shaders/pathtracer.wgsl`, `denoise.wgsl`, `gpu/pathtrace.ts`: path tracer. `gpu/takeover.ts`, `SETTLED_FRAMES` in `gpu/index.ts`, `leaving` in `temporal.wgsl`: the switch.
- Glass: `glass.md`. `strips_at`, `flake_light` in `direct.wgsl`: light on paint flakes in real time.

## How it works
- **Switch:** live -> gathering -> fading -> traced. After 48 unmoved frames the real-time picture stays while the path tracer works unseen; after `CLEAN_SPP` (40) or `CLEAN_SPP_CABIN` (16) samples its picture fades in over 0.8 s, mixed before tone mapping. When something moves it leaves over 12 frames (`past.traced`). While the engine runs, real time stays.
- **Seat, laptop:** 2.0 s settling + 16 samples of about 0.39 s = 8.3 s until the fade. Right after getting in 10.9 s: the cabin lamps still fade out, and that counts as movement.
- **Lamp sampling** (`sample_lights`): `strip_of` calculates where the bright strip of a lamp lies, `aim_at` how many points go there; the best of 8 points (2 from the third surface on) gets the one shadow ray. `hit_lights` must use the same densities (`light_choice`, `light_density`), or the picture gets too bright or too dark. The floor and lamps without a strip are sampled evenly: the floor sees another picture of the lamps (`light_seen`).
- **Glass from outside:** see `glass.md`. The plane 3.4 m up, |x| and z in metres, where the panes look: windscreen from the front 0 to 1.4, -2.1 to -4.1; from above 0 to 1.7, 1.9 to 3.9; side windows from the side 1.4 to 2.3, -1.5 to 0.9; doors from front 3/4 1.6 to 2.2, -2.5 to -4; raised door 3.5 to 4.5, 3.4 to 6; rear side window in `cam_cockpit` 2.3 to 3.9, -2.7 to 1.
- Near its upper corners the windscreen bends back (|x| 0.4 to 0.6 m): a hard border of a wide field comes out there as two dark ovals.
- **Glass from the seat, path tracer:** outside is black, so 75 % of the rays follow what the windscreen mirrors (`INSIDE_RAYS`), dimmed to 15 % (`INSIDE_MIRROR`).
- **Bright strips of nose and tail** (`edge_light`): no light point stands there. Paint flakes get them from `strips_at`; everything else only as stronger wall points (`edge_share`).
- **Floor's mirror image only where it is seen** (`find_floor`, `Gathering` in `cull.wgsl`): decided on the card in the same frame. Tiles of 8 pixels without floor within 28 pixels count as covered when the image is culled. Panes have no clusters: the late step tests the box of each part in 64 pieces, and the glass pass draws by its count (`indirect-first-instance`, else all of them). If nothing passed in this frame and the last one, `plan_mirror` and `lay_mirror` do nothing; the one frame more writes the emptiness that stays, or an old image would come back. Floor alone is no measure: through the panes one sees it from the seat, but nothing of the car in it.
- There, too: on the lift nothing is left out, or the wheels' blur learns black behind the spokes (dark patches in the mirrored wheel for 30 frames).

## Lens (sheets: an unpublished file; page and real time: `focus32`, choice of focus in `interaction.md`)
- Tools set `view.lens = { fNumber, focus }`, the page does the same every frame: sensor 36 mm wide, focal length from the field of view, focus in metres or on a point of the car. `openingOf` (`math.ts`) makes radius and distance of it, `path` starts its rays on nine blades. Its random numbers are its own, so without a lens all 13 cameras are the same to the last bit; check that after every change here (`capture.py --draft --spp 16`, hashes in the manifests).
- Panes, mirrors and the floor need nothing: only the first ray changes. Outline and labels stay sharp.
- Denoiser: the guides carry the width of the blur. Closer than half of it, normal, depth and colour of the first hit no longer keep pixels apart, brightness only beyond a tenth, and where the blur is wide the surroundings say how bright a pixel is, not its one bright sample (error at 40 samples: rear focus 1.81 to 1.43, headlamp 1.72 to 1.59 of 255). There the unfiltered picture is not handed back either, or edges are still grainy at 96 samples; price: blurred details a little softer than at 512 samples (worst 1 % at 40: 12.9 to 17.1). A pipeline of its own (`BLURRED`), compiled after everything else (`lensReady`): the same code with a width of 0 changed 1 to 5 pixels by one level.
- Not blurred: flames, vapour and lamp flare, which `present.wgsl` lays over the picture.
- Softness belongs before `film` (it is light that spreads), grain after it, before the 8 bits. Script: `scripts/film.py` there.
- **Real time** (`gpu/bokeh.ts`, `bokeh.wgsl`): after the frames are blended, so the history stays sharp. Half size, what lies behind the focus and what lies before it gathered apart, each only from its own pixels: no halo round sharp edges. How blurred a pixel is (alpha of the result) is steadied over 8 frames in motion and 24 at rest. Without a lens the pass does not run. Cost at 1920x1080: 0.58 to 0.77 ms, 1.13 ms at the low headlamp view with the widest blur. The floor writes a depth like the car: both the focus and the blur of what it mirrors must tell it apart by its height, or the whole car gets a lens. Flicker in a slow orbit is half that of the sharp picture (`scripts/motion.py`).
- **Page:** the path tracer starts with the lens that real time shows; there is no sharp picture between. A traced picture through a lens must not go into the history (it would be blurred twice): `compose` lays it over the first 0.2 s of movement (`soft` in `gpu/index.ts`).

## Tried and dropped
| Tried | Result |
|---|---|
| 96 or 28 samples from the seat | 33 s, 11.3 s; 16 aimed ones are about as clean as 28 were |
| Lamp sampling for real-time shadows | nothing to gain: `sampled_visibility` already weighs all points by brightness and surface (read, not measured) |
| Spokes: all lamp points weighed on satin metal | side faces as bright as before |
| Spokes: no wide shadow filter, or none | a little darker, blotchy grain |
| Even bright field on the panes | white sheet or fog |

## Known error: panes and shadow rays
`shadow_transmittance` in `bvh.wgsl` takes the same share at every angle (`transmit * 0.9`). A path through a pane loses more the flatter it is (`layer_look`). So aimed rays bring too much light through a pane at a flat angle: painted edge of the raised door from the seat 10.4, old sampling 9.4, without aiming 8.0. Fix: the angle is known in `trace` (`e1`, `e2`, `ld`), no extra read; but it changes the light through all windows in both renderers and adds code to every pipeline with rays.

## Remaining differences (map: `python tools/brightness_map.py CAPTURE OUT.jpg`)
On average real time is 0.5 to 1.4 levels darker outside, 2.1 from the seat. Causes are guesses unless marked tested.

| Place (camera, pixel) | Levels | Cause |
|---|---|---|
| Lamps in the roof console (driver 1452,84 and 1596,84) | 69 / 121, 52 / 90 | lit lens and dish: the path tracer adds what it sees of the lamp itself |
| Windscreen from the seat (driver 852,180) | 3 / 36 | real-time panes mirror lamps only, not dash and helper panel |
| Dash before the passenger | real time brighter, not measured singly | shade from the half-size shadows, or light through the side window (see above) |
| Nose lip (front 3/4 300,636; front 924,708) | 37 / 58, 34 / 49 | not the strips (tested: no change); perhaps too few points on the front fill |
| Door scoop (side 1140,516) | 30 / 16 | direct light, not bounces (tested: 14.5 with direct light only); blocked lamps got too few shadow rays (`response`), not `flank_light`; better since, see `render.md` |
| Nose in the floor (side 204,804) | 68 / 31 | hard outline of the mirrored car: in `shade_floor` the probes beside it meet nothing, the blur collapses. Idea: take the nearest `mirror_distance` |
| Rear fenders from behind (rear 1428,612) | 94 / 105 | was 73; the rest unknown |
| Side faces of the spokes (front 3/4) | 45 / 36, 23 / 10 | shadow filter in part (tested). Wheels flicker most, so try again only with the longer memory |

## Checks and traps
- To separate direct from bounced light, let the path tracer stop after the first surface: `variant3.py`. To judge the lamp sampling, count only lamps that rays hit by chance: `variant6.py`. Both edit the shader text in a copy of a build. All scripts: an unpublished file.
- Before believing such a variant, check that pixels changed. A pass without a texture gets an empty one (`bind` in `realtime.ts`): `ids` is 0 in `blur_shadows`, and two spoke trials tested nothing.
- `stops.py` films the real page, on the laptop only: on rented cards the copy of the canvas is black.
- Shader store: `render.md`, Invariants. Compile times are only comparable for one pipeline alone (`ctime.py`).
- Not measured: frame rate in motion with the new strips on paint; the fade with the cabin lamps on.
