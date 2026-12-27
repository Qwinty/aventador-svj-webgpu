# Area: light

State with **Blades**, the main light since 2026-12-24 (Maxim's choice out of four), and **Dusk** as the second look. What the setups are and how they came about: `light-setups.md`. Lines marked (old) were seen in an earlier pass and not checked again.

## Files (`web/src/`)
- `gpu/lights.ts`: the setups (`SETUPS`: `BLADES`, `DUSK`; `CABIN` in both), eleven lights with place, size, colour and gradient, and the shares of what is not a lamp. `shaders/lights.wgsl`: who gets how much of which light (`reach`), what a mirror sees of them (`light_seen`, `lights_blurred`), sampling.
- `shaders/glass.wgsl`, `present.wgsl`, `glare.wgsl`, `headlamps.wgsl`, `flame_light.wgsl`, and the glass branch of `layer_look` in `layers.wgsl`.
- Hooks in other people's files: `direct.wgsl` (`points_at`, `next_point`, lamp weight in `wide_light` and `sampled_visibility`), `pathtracer.wgsl` (`unmirrored`), `scene.ts` (`LIGHT_POINTS`, frame word 55), `temporal.ts` (`cabinLight` in the `lights` key), `contracts.ts`, `main.ts`.
- Not this area: `realtime.wgsl`, `temporal.wgsl`, `veils.wgsl`, `direct.wgsl` (renderer), `bsdf_materials.wgsl` (materials).

## The lights
- 0 over the car (Blades: two tubes along it); 1, 2 above the left and right flank (one tube each); 3, 4 side walls, dim; 5, 6 front and rear fill; 7 glow from below the floor; 8 helper panel under the headliner; 9, 10 the two lamps in the roof console. The driver's end of the dash turns away from the panel and lies behind the instrument hood; it gets its light from the left tube through the open door, up to 18 times as strong in that spot (`DASH_END` in `reach`), only while `cabin_light` is on.
- 54 light points in real time: 48 studio, 4 panel, 2 lamps. The grids in `LIGHT_GRIDS`, `STUDIO_POINTS`, `LAMP_POINTS` and `LIGHT_POINTS` (also in `scene.ts`) must add up. After them come those of the 16 hidden lamps of the wheels, taken instead of a tube and a wall beyond the car (`lamp_for`, `point_for`): `wheels.md`. **Bronze and tyre never get the gain of the hall for the bare mechanics** (`frame.rims`).
- Flanks (`flank_light` in `lights.wgsl`): the door leans over and mirrors the floor beside the car, wall height -0.4 to -2 m, where no lamp can stand. It gets the side wall's upside-down image in the floor: a band from 0 to `FLANK_EDGE` that only points in `flank` see. The walls themselves (3, 4) give the flank less between sill and shoulder (`FLANK` in `reach`), or door and sill get brighter towards the floor; the foot of the sill keeps its line of light. No light point stands for the band: `lights_blurred` adds it for narrow lobes, the end of `wide_light` for the flake, `hit_lights` in the path tracer.
- Engine bay: inside `BAY` lamps 0 to 4 are 1 + 10 x `share.bay` times as strong (Blades 6, Dusk 7). For the walls this ends at z -1.45 to -1.60: behind it they carry the strips for the tail's outline (`edge_light`, not scaled by `view.hall`), and ten times those lit the panel behind the rear brake disc, which blinked between the spokes.
- Cabin lamps: `frame.cabin_light` (0 to 1) comes from the control `cabin_light`; the light goes with its square. Only the `interaction` module writes it (`docs/UX_CONTRACT.md` (not in this copy)).
- Glow without a lamp, in `cabin_glow` (`bsdf_materials.wgsl`), no points and no rays: the front trunk (`trunk_glow`, on while the lid is open, read from its pose; `TRUNK_LAMP` follows `lamp` in `body/trunk/mod.rs` by hand; it ends at the tub's seal, because nothing shades it) the roof lining (`lining_glow`, `LINING_SEAT` and `LINING_DASH` follow seats and dash roughly), and the footwells (`foot_glow`, with the cabin lamps; its place follows `footwell_lamps` in `cockpit/roof.rs` by hand).

## Invariants
- Cost of the lamps: 0.4 to 0.5 ms in `cam_cockpit` while they burn (main 16.2, now 16.6 to 16.7 ms), accepted by the coordinator. The wish was 0.3.
- Lamps on, the shimmer number rises: `cam_cockpit` 8.3 to 11.8, driver view 26 to 40. Nearly all of it is lit sill letters and bright carbon moving past; measured against the fine detail in the picture it is -12 % and +7 %. Compare lamps-on only with lamps-on.
- Exposure (1.5) and the overall contrast are approved and fixed. Views from outside with everything shut stay as they are.
- WGSL copies a function into every place that calls it, and `lights_blurred` is the largest one: ask once per direction and share the answer (`shade_surface`).
- Both renderers use the same `reach`. Shares inside a box (`CABIN`, `BAY`, `DASH_END`, `FLANK`) go through one `fenced` call at its end: a box more costs a few numbers, a function more 0.04 MB in the store. Change a light there, never in one renderer only.
- Real time: every pixel takes both cabin lamps, never a share of them. With two lamps, taking turns makes a checkerboard.
- The lamps stay inside `in_lamp_room`. They have no shadow ray to stop them at the roof, so a wider room lights the outside of the car.
- The inside mirror hangs almost level with the lamps, 16 cm ahead: `hidden` in `lamp_pool` keeps 85 % off it, or rim and pod turn pale grey (black in photographs). `LAMP_SPARK` limits how bright a mirrored lamp gets. Without it single white dots stay in the path tracer. Glow and ghost of the roof lamps end behind whatever stands 12 to 30 cm or more before the lamp (`behind_solid` in `flare.wgsl`, 12 taps of the real-time depth). A still picture uses the depth of the held real-time one; a path-traced capture has none, there only the rays of `look_for_lamps` count.
- If the console moves (`LAMP_X`, `face` in `cockpit/roof.rs`), four places follow by hand: both lamps in `lights.ts`, `LAMP_LENS`, `LAMP_LENS_LOOK`, `LAMP_AIM`. The lit dish and diode behind each lens (`lamp_dish`: the view is bent at the lens, so the diode shows even from the seat) and the sill plates are drawn by `cabin_glow` in `bsdf_materials.wgsl`. Their glow, fine rays and one pale ghost each are `cabin_flare` in `flare.wgsl`, the pass of the low beams, for both renderers: `CABIN_GLOW` 0.20, `CABIN_STAR` 0.10, `CABIN_GHOST` 0.003. Rays from the lens to the eye (`look_for_lamps`, second group) take it away when something hides the lamp. Rays at 0.55 looked like a film effect. The plates are fed from the front end; at 1.5 all over they were white stickers.
- The lamps overhead are shaded off the instrument hood as well, but along its own outline (`off_hood`). With the panel's box (`hood`, no upper end) they left a black rectangle over dash, wheel and the roof's edge from above; without any shade their lines are pure white on the hood's lacquer. Its side towards the driver's door (x over 0.45 to 0.52) is let out up to the cord: shaded, that carbon was 0,0,0 from `cam_cockpit` and the screen seemed to end in the middle. The slanted cut itself is right, the near side of the hood stands there in photographs from the open door too. If hood or pad move, `off_hood` follows by hand. The helper panel is held off the whole instrument hood (`hood` in `reach`, to z 1.1), and sharp lacquer mirrors only 12 % of it. Otherwise a white arc on its crest and a pale patch on its leather flank show behind the windscreen (seen edge-on, the flank mirrors the panel exactly), and the screen and the door sill go white.
- Lamp 0 has 2 x 10 light points, the others 4 or fewer; a tube takes part in them softened (`woven`), or it slips through between the points and paint is black in real time. `CORE_EDGE` (0.015) is how crisp the bright core of lights 5 and 6 ends in the lacquer.
- Panes mirror none of the lamps, only `pane_field` (`glass.md`). Real time, table of light points and path tracer agree on that.

## Tried and rejected (more in `docs/EXPERIMENTS.md` (not in this copy): "Light", "Light 2", "Light 3", "Cabin lamps")
| Tried | Result |
|---|---|
| Evenly lit softboxes; any glowing ceiling, also a dim one only ahead and behind; one large box over the car (light A+, "Reference") | paint milky, roofs grey; Maxim: the windshield turns gray. Closed for good |
| Even glow under the floor for the lower body | the car seemed to float |
| Walls 3 to 4 times brighter for nose and tail | hazed the paint instead of drawing the outline |
| End fills four times stronger on the floor | a grey pool in the three-quarter views |
| Band on the flanks with a crisp edge towards the front as well | rear 3/4: grey islands on the door |
| The same band at 40 % straight from the side | flattened the raised door, dark blob at the handle |
| Lower nose: less floor light for the splitter's underside, or twice as much on the thin edge above the lower intakes | the lip's front face lost a third; the edge gained 20 to 25 % that nobody sees at full view, and it frays in real time |
| 64 to 72 light points | too slow |
| Low wide light behind the car for the lower rear (0.08, 0.4, 1.0) | diffuser shelf not one level brighter: it mirrors the floor under the car, 55° below the horizon |

## Checks
- `python tools/capture.py --shots views.json --out DIR` (not in this copy); the cabin with `--control '{"cabin_light":1}'`. `views.json` for the cabin off, half and on: an unpublished file.
- Shut views before and after: mean brightness may move by about 2 %. Speed, flicker and shimmer: AGENTS.md. Compiled shaders: at most 5.3 MB of keys plus data (`python tools/visitor.py DIST NAME` (not in this copy), "store afterwards"); the browser's limit is 6.29 MB, and `pipes.py` shows about 1.2 MB too little. Blinking: `python tools/jumps.py OLD NEW` on two films or `--orbit` captures; `pre_gauntlet.py` asks it too. The mean shimmer hides a small part that blinks.
- Look at front, rear, front 3/4 and top in both renderers after any change to `reach`: one light usually shows in all of them.

## Open
- With the lamps off, the cabin seen from the seat is about half as bright as before (helper panel 14 to 6.2, darker materials). Readable, but Maxim has not judged it yet. The panel in `lights.ts` is the control for it. The belt corner beside the driver's seat stays dark: the bolster blocks the panel. Look again when the seats have moved.
- Real time: the windscreen seen from inside is lighter than in the path tracer.
- Leather beside the console is brighter than in the look target when the lamps are on.
- The splitter's lit underside is a bright band in the floor: only a rule by the direction of the mirrored ray could soften it without taking the lip's light. Closed, no further attempt.
- Side: no light on the floor beside the car (old). Rear 3/4: the small warm glow on the floor under the diffuser is not traced (old).

## References
- `refs/lookdev/`, `refs/lookdev/generated/`, an unpublished file with `target_1.jpg`, `target_2.jpg`. Light and materials only, never shapes. Never open `refs/holdout/`.
- Before and after: an unpublished file, `light-2`, `light-3`, `materials-2`, `paint-2` (door, sill, end of the dash).
