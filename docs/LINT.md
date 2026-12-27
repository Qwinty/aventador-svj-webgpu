# Geometry linter (`crates/svj-lint`)

Finds modelling errors in the generated geometry by computation: broken meshes, z-fighting, parts that run into each
other at rest or in motion, floating pieces, dents. Run it before rendering anything.

```
cargo build --release -p svj-lint -p svj-preview
cargo run --release -p svj-lint -- --groups wheels,engine --out artifacts/out --shots 10
```

| Option | Meaning |
| --- | --- |
| `--groups a,b` or `all` | Build groups. `engine` = `engine_bay,cutaway,internals`, `exhaust` = `engine_bay` |
| `--out DIR` | `summary.md` for reading, `findings.json` for tools (default `artifacts/lint`) |
| `--shots N` | Renders the first N findings with the `svj-preview` next to the linter |
| `--rules a,b` | Report only these rules |
| `--threads N` | Default: half of the cores |

Exit code: 0 no errors, 1 errors, 2 could not run. The full car takes under a minute, one group about 10 s.

Parts are only checked against parts that are loaded, and what another group holds looks like it is floating (the
footprint bulge in `brakes` without `wheels`, the driveline without the engine bay). Load the neighbours too: `body,wheels,brakes,suspension` for the
arches, `engine` for the engine bay, `all` before a handoff.

## Reading a finding

- **Error**: fix it. **Warning**: look at it. **Note**: hidden, or a contact let through on purpose (JSON only).
- Every finding carries a `svj-preview` command that puts the spot in the middle of the picture, in the pose where it is worst.
- `seen`: `outside` (also with doors, deck and bonnet open), `xray` (only in the x-ray view), `hidden`. Hidden findings are notes.
- `×N` is the number of places with the same cause. Identical solids are compared once.
- The unit is the *solid*: a piece of surface connected by shared edges. Generators build parts as unions of overlapping
  solids, so overlap inside one part is normal and is not reported.

## Rules

| Rule | Severity | Fires when |
| --- | --- | --- |
| `bad-value`, `out-of-range` | error | not a number; more than 20 mm outside the car's outline |
| `inside-out` | error | closed solid with negative volume |
| `winding`, `inverted-normal` | warning, glass: error | neighbours wound against each other; face against its normals. The renderer turns normals to the viewer, so only glass shows it |
| `skewed-normal` | warning | shading normal over 75° off the face |
| `non-manifold`, `self-crossing` | warning | three or more faces on an edge; a surface cuts through itself |
| `hollow` | warning | the inside of an open shell can be seen (open tube, cup without a bottom). Flat sheets do not count |
| `crack` | warning | two rims that should be one edge are 50–200 µm apart |
| `bad-tangent`, `collapsed-uv`, `stretched-uv` | warning | only for materials whose shader uses them; carbon weave off by more than 3.3× |
| `shading-seam` | warning | normals jump where the faces do not bend |
| `dent` | warning | on paint, glass, gloss carbon and gloss black the normal turns over 2° one way and back within 30 mm |
| `seal-hole` | error | the rubber round a window pane ends in the open for over 10 mm instead of under the panel beside it |
| `z-fight` | two materials over 50 mm²: error, else warning | surfaces closer than 30 µm in one plane, over 4 mm² |
| `penetration` | moving parts: error, fixed parts: warning | parts share space at rest |
| `collision` | error | parts share space only in some pose; the worst pose is reported |
| `pokes-out` | warning | something from another group comes through paint, glass or gloss carbon of the body |
| `floating` | error; warning when the gap is small for its size | a connected piece touches nothing within 0.25 mm |
| `loose-end` | error; only in the x-ray view: warning | a pipe, hose or cable (round, 5–60 mm thick, longer than four times that) ends in the open: its end face is in or on nothing, in no sleeve, and does not just come through a wall. A clamp round it does not count. `KNOWN` in `place.rs` lists old ones as warnings |
| `floor` | error; warning under 60 mm | below the ground in any pose |
| `asymmetry` | warning; a missing side: error | left and right parts, twin solids or spanning panels do not mirror |

**The z-fighting gap** comes from the renderer: `depth32float` with reversed Z resolves under 1 µm at 16 m; the vertex
transform rounds to about 8 µm; the rasteriser snaps vertices to 1/256 pixel, which on slanted faces is up to 23 µm at the
farthest camera. Together 30 µm. Keep surfaces that should lie on each other at least 0.1 mm apart, or sink one in.

**Poses** (152, seven of them in the middle of a shift): steering ±0.55 rad × wheel travel ±35 mm, roll and dive, lift, doors, deck, bonnet, ALA flaps, intakes,
throttle, starter cover, two crank turns in 48 steps with gears and wheels turning, engine roll −0.03…+0.015 rad.

## Deliberate contact

Told apart by rule, in `motion.rs`:

- **Seat**: parts that never move against each other may overlap up to 10 mm, measured where the surfaces cross.
- **Joint**: the shared place shifts less than 2 mm through all poses (bearings, ball joints, splines).
- **Graze**: under 0.15 mm is tessellation.

Everything else that is meant to be there goes on the `ALLOWED` list with a depth limit and a reason. It now holds the tyre
bulge over the footprint, rubber boots and hoses pressed in by up to 1.5 mm, shut panels dipping up to 6 mm into the black liner behind their gaps, and shut panels pressing up
to 6 mm into rubber seals. The summary counts what each reason let through.

## What it cannot see

- Wrong shape, size or place, as long as nothing collides. Compare the body with photographs: `tools/check_shape.py` (not in this copy) for points, `tools/shape/outline.py` (not in this copy) for edges.
- Overlap between solids of one part, and seats that are too deep between fixed parts when the surfaces cross in one plane.
- A hose that ends on the wrong thing, or joins the engine to the body: the engine rocks by up to 19 mm against the frame at
  the height of the plenums (that shows up as `penetration` of moving parts). Let a line begin and end on the same side.
- Two solids that already meet at rest and collide somewhere else while moving.
- Collisions between the sampled poses, and combinations that are not in the list (door open while steering).
- One part entirely inside another without touching its surface.
- Tight but free clearance: it reports contact, not distance.
- Z-fighting that appears only in motion.
- Waves wider than 60 mm (a rule was tried and taken out: `docs/EXPERIMENTS.md` (not in this copy), "Surface check of the body"), dents on satin metal, and anything on flat-shaded facets that are meant to be smooth.
- How a material looks: weave direction, scale within 3.3×, seams of the pattern.

## Census: where the triangles are

`cargo run --release -p svj-lint --example census -- OUT [SAMPLES_PER_PART] [group,group | all] [RAYS]` (whole car with 1500:
minutes, one group about one). The whole car always hides, the groups say what is counted. `parts.csv`, `shapes.csv` (copies of one
piece counted together), `solids.csv`, `vertices.csv` (stored twice, unused, triangles without area).

- `closed, open, seat, no_body, inside, flying, never`: share of the triangles by the first of these in which rays get out from
  them. A `never` is a suspicion: narrow slits are missed, reflections and light are not asked. Prove it with pictures.
- `needed_for_50um`: triangles left after taking points away while the surface stays within 0.05 mm and 1.5 degrees, seams and
  hard edges kept (`svj_preview::spare`). `bend`: how far the round surface is from the flat triangle, by its corner normals.
- Tried and left out: roundings up to 0.5 mm as one strip instead of two (211 k triangles, 0.05 mm off). Clean in real time at all 13 cameras;
  close up the narrower highlight leaves thin lines along gears, cam caps and washers (commits 1d26a681, d61514da, 0fe9f599).
