# Area: windscreen, side glass, engine glass

State: branch `t3/glass-windscreen-doors-tint-borders` (2026-12-24). Pictures and numbers: an unpublished file. Tools: an unpublished file (`panes.py` brightness of each pane, `sim.py` what a pane mirrors without rendering, `film/run.sh` flicker in the slow turn). Photographs lie in the main checkout and in an unpublished file.

## Files
- `web/src/shaders/`: glass cases of `bsdf_materials.wgsl` (tint), glass branch of `layer_look` in `layers.wgsl` (how much a face mirrors), `pane_field.wgsl` (what only panes mirror), `glass_sight.wgsl` (what the car hides of it).
- `crates/svj-geom/src/body/`: `mod.rs`, `bay.rs`, `cockpit/trim.rs` give each pane its material; `flank/frit.rs` prints borders, dots, stamps and plaque.
- A new glass material must also go into the lists of `svj-lint` (`motion.rs`, `smooth.rs`, `seal.rs`), `prepare.ts`, `drawing.ts` and `fill_triangles.wgsl`.

## How it works
- **Every pane has two faces, and each counts alone:** a face mirrors `f` and passes half of the tint. Until glass 3 each face mirrored as much as a whole pane (`2f / (1 + f)`), so reflections were twice too strong. Only the lamp covers still do that: they have one face.
- **Tints**, whole pane without the mirrored part (R, G, B in %): windscreen 75, 82, 75; door 70, 81, 74; fixed pane behind the door 38, 46, 42; engine glass 82, 88, 86. Only the door's is measured (raised door before a pale wall, `roof_glass_pillars_t8H2iQAirOs_0028`, 223 places). The others are estimates. The fixed pane looks dark in photographs because of its wide black border, not its tint.
- **`pane_field`:** all that panes mirror; they see none of the lamps. Hair-thin light tubes in a plane 3.4 m up, each with two edges, as thin as the lines that Blades draws on the paint. A wide field reads as fog or paper, however dim. Two tubes across for the windscreen (z -3.05 seen from the front, 2.62 from above), brighter on the passenger's side. The windscreen bends them, as in `aventador_lp700_light_bars_crop.jpg`. Strength: `panes` of the setup.
- **Doors (`door_field`, chosen by Maxim on 2026-12-25 out of three):** no tube but a soft light with one crisp edge, bright at the edge and fading out towards the roof, or towards the free edge of the raised pane. As one tube it was a thick white S that viewers took for a pipe in the cabin. The edge is a curve in the plane of the tubes: each view sees another stretch of it (numbers in the shader), so one view can be changed without the others. From ahead the pane spreads what it mirrors two to three times wider; there the light fades sooner, or it is a grey veil. Offline: an unpublished file (matches the renderers).
- `p.z > 1.6` stays out of `pane_field`: those are the headlamps.
- The edge of a tube is never sharper than half a pixel of the mirrored plane, or it flickers in the slow turn.
- Polariser (`GLAZING_STATIC` 0.35): the windscreen mirrors at 35 %. What it was made for, the main bank as a grey sheet, is gone; it now dims the tubes and the room.
- From the seat both renderers dim the windscreen's mirror image alike: `INSIDE_MIRROR` 0.15 in `pathtracer.wgsl`.

## Borders and marks (`frit.rs`)
- **Windscreen**, from a photograph of an Ultimae flattened onto our glass (`roof_glass_pillars_TD4-hkDuAoI_0012`): 46 mm along the pillars, 57 under the roof, a tab 135 mm long for mirror foot and sensors, one row of dots. The foot (90 mm) is an estimate.
- **Fixed pane** (`..._0014`): clear window with five corners, two rows of dots. **Corner pane** (`mirror_M-Bvors61aE_0723`): the border's width is an estimate; on the left the plaque "AVENTADOR SVJ, 1 DI 900".
- **Door glass:** stamp in the lower rear corner (`10_roof_bulkhead_p_is7qzLuFM_0251`), ground edge in dark bottle green (`GlassEdge`): seen along the pane it is black before a bright wall (`door_t8H2iQAirOs_0027`). In pale green it was a white line in the air at `cam_driver`.
- `GlassPrint` has no mirror of its own: print is fused to the pane. With the usual matte black it is greyer than the dark cabin.
- Print lies 0.5 mm behind the inner face (`DEPTH`), dots 0.1 mm (at 0.2 some hang 1 mm off the coarser inner face of the rear side pane): that face strays by 0.2 mm between its corners and rises to the rim, so nearer print crosses it. At 1 mm it touched the sensor box.
- On the rounded rim and under the rubber the pane falls away, and print that follows it folds over. `Sheet::print` runs it straight on from the next place 12 mm off the edge.
- The print ends at the line between the pane's corners. 3 mm more and the door scrapes it (test `door_clears_the_body_as_it_leaves`).

## Tried and dropped
| Tried | Result |
|---|---|
| Wide fields without edge (until glass 3) | grey fog, paper stripe on the doors |
| Tint alone, reflections unchanged | the fog stays: it is mirrored light, not a pale tint |
| Doors: the old tube dimmer and fading; a thin line under the roof edge | shown to Maxim as A and C, not chosen |
| Door light at front 3/4 narrower still (fade 0.012 instead of 0.016) | reads as a thick tube once more |
| Tube of the doors carried on over the rear panes | a blob on the small corner pane, and the rear pane no longer differs from the door |

## Not on this car, or not found
A dark stamp on the engine glass is only on the Ultimae's other cover. No darker band along the top of the windscreen, no heating or antenna wires in any photograph.

## Open
- Real time: the free edge of the raised door glass, thinner than a pixel, breaks into fine dashes (about 35 of 255, also before the green edge).
- Frame time is not measured.
