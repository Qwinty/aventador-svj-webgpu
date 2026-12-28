# Area: ray trees

State 2026-12-24 (branch `t3/split-ray-trees-in-the-background`). The rays themselves are in `bvh.wgsl` (`render.md`).

## What happens
1. A first visit draws with the first trees: each group's worker builds one per part (`gpu/wide.ts`), `gpu/join.ts` joins those of the parts that move together at the top. 78 of these sets matter; what shows only when one looks inside (`XRAY_ONLY`) keeps its first tree.
2. When all shaders are there and the entrance is over, `geometry/improve.ts` starts 2 workers (1 below 6 processor threads). They read the groups from the browser's store and build one better tree per set (`geometry/better.ts`, `crates/svj-raytree`): a long triangle may lie in two boxes. Large sets are a job each, all under 60,000 triangles one job together.
3. A finished job is first written to the store (`better-<part>`), then handed over. `gpu/trees.ts` uploads one slice per frame and changes the set's root when everything is there. When the last one is in, `main.ts` says so (`settle`), and the room kept for them goes back (`gpu/pack.ts`): 156 MB. All trees move close together into shorter buffers, some of them each frame, first the nodes, then the triangles; rays go on in the old ones until everything is there. The nodes pass through the page, which shifts their references; the triangles stay on the card.
4. The next visit starts with what is in the store and builds only what is missing.

## Rules
- A tree holds body, casings and solid parts together. `kind` of a triangle record is marked with its role and the piece of the body it leaves with (`marksOf` in `join.ts`), `trace` leaves out those in `skipped_roles` (this ray) or `tlas_flags` (this frame), and a tree with nothing else is not entered. Without the body rays therefore pass many hidden triangles; numbers in `body_off.md`.
- A kept tree is used only if its number of triangles is that of its set (`BetterTree.triangles`): change `treeSets` freely, old trees are then built anew.
- Better trees are handed over in the order of `treeSets`, largest first: the gap in front of the buffers is laid out for that order. In any other order there is no room, and the set waits for the next visit (a warning in the console).
- Panes are never split (`whole` in `Triangle`): the rays count them. The boxes get a margin a hair wide at a cut. An empty box, inside out, counts as a hit in `box_entry`: never write one.
- `Pace` stops the workers for 250 ms after a late frame. The first steps of the largest set are long (one took 4.7 s on a busy computer), so the rest may begin that much later.
- Read `wasm.memory.buffer` only after the call that may grow it (`svj_tree_finish`).
- Triangle records are filled on the graphics card from triangle numbers (`fill_triangles.wgsl`); the workers never send records.
- A record is 32 bytes: three corners on one grid for the whole car, 4 um apart from -4 m on in the rest pose (`WideTriangle`), number and marks. A point of a triangle moves by up to 3.3 um, rays start 60 um off (`offset_origin`). Triangles share their corners, so nothing opens between them. A part further out than 4 m would be cut off. Reading without number conversions (`trace`) halved what the unpacking costs.
- The stack of `trace` is one for both levels, a word an entry: in the group's memory (`stack_shared.wgsl`, for groups of 64 threads; the entry point sets `lane` first), in private memory for fragment shaders and other groups (`stack_own.wgsl`); `shaders.ts` says which. Over 8 KB a group it gets slow. At most 19 of its 24 entries are needed (body flying apart), 7 by 99.99 % of rays inside a part. After changes to trees or parts: `python tools/tree_depth.py` (not in this copy).
- Comparing traversals in one test shader on a rented card (Vulkan): give each loop a limit of steps. Without it three old ones in one shader hang the card too, and the jobs behind them fail.
- Captures: here the stored better trees are used, on rented cards the first ones. `?harness=1&stored&plain=1` forces the first ones, `__svj.improveTrees()` builds and swaps, `?prepare=1` builds and stores.

## Numbers (RTX 3060 laptop, 1920x1080)
| | first trees | better, x-ray roles apart (81, until `d92c1d0`) | better, roles together (78, now) |
|---|---|---|---|
| GPU ms per frame, front 3/4 | 15.3 | 14.2 | 13.6 |
| GPU ms per frame, cockpit | 17.1 | 16.6 | 15.9 |
| GPU ms per frame, `cam_xray` (the old X-ray view) | not measured | 16.5 | 19.7 |
| nodes + triangle records on the card, first visit with its gap | | 100 + 463 MB | 119 + 560 MB |
| the same, later visits | | 69 + 401 MB | 69 + 404 MB |
| memory of a worker for the largest set, with the meshes it reads | | 368 + 168 MB | 753 + 222 MB |

The columns come from several runs; the last two were measured against each other in turns: 0.60 ms (front), 0.76 ms (cockpit).
- Two tabs in one browser: whichever was opened second spends 0.2 ms more in `culling`. Measure in both orders. Between tabs in both orders the mean is right.
- Building: 8 to 12 s on 2 threads in WebAssembly. The swap takes about 290 frames. The store grows by about 85 MB.
- 2.5 million shadow and mirror rays, six cameras, doors open, wheels straight and steered: no other hit (roles apart); 0.8 million with roles together, none either.

## Tools
- `bun web/scripts/raytrees.mjs web/dist/wasm/svj_wasm.wasm FOLDER`, then the example `lab` of `svj-raytree` on it: seconds to build, steps per ray, other hits, for any setting.
- `python tools/visitor.py DIST NAME trees` (not in this copy): waits at the first visit until the better trees are built.

## Mechanics only on demand (2026-12-27)
What shows only in See inside (role `XRAY_ONLY`, 1.14 million triangles, 99 MB) is a build group of its own, `internals`, last of all: no other triangle's number depends on it. (The air filters stay in the engine bay.)
- The worker of its casings (`cutaway`) computes it on a first visit, gives the page only its mesh, for the drawing of the loading screen, and writes it into the browser's store (`along` in `geometry/worker.ts`).
- `Inside.load()` (`web/src/inside.ts`) brings it from there on to the card when the pointer comes to the switch or See inside is pressed. Casings and body wait for `ready`. A browser that keeps nothing computes it again: about 1.3 s.
- `Scene.extend`: one buffer after the other is made longer (new one, copy, old one freed), each in a frame of its own. After every step the picture is the same; trees, clusters and draws join the lists in the last one. The new part always goes to the end, also when the gap of the better trees has room.
- The baker of the level Low goes on reading the old corners; they are given back when it is done (`Shares.letGo`). Never wait for it: 2 s.
- For that moment the old and the new buffer lie side by side: at most 0.45 GB more (0.6 GB at a first visit, whose buffers have the gap).
- What stores a place in the buffers of the trees has to be shifted in `pack.ts` too (`repoint`, `movedNode`); `pack.test.js` walks every tree after every frame. `Trees.blocks` goes by tree, not by part: a part that shows only inside can have one tree in the engine bay and one in `internals`. `extend` stops a move, which begins anew afterwards. Whoever holds a buffer of the scene in a bind group renews it in `rebind()` or, like `cull.ts`, when the buffer is another one.

## Tried
| Setting | Result |
|---|---|
| Only shell and casing together, solid parts apart (`treeSets`: key `Math.max(1, role)`) | x-ray view as fast as before, but only 0.26 ms (front) and 0.35 ms (cockpit) saved |
| Only the 3 largest sets | 6.5 s of work, 1.0 ms instead of 1.2 |
| Overlap 1e-5 or 12 slices | 14 to 19 s for hardly fewer steps |
| No splitting, only the better builder | 5 s, 0.5 ms |
| Start right after the last shader | frames up to 57 ms instead of 41 in the entrance: now after it |
| Bounds of a node by the bit trick of the triangles | 0.25 to 0.5 ms slower in all six views (`docs/EXPERIMENTS.md` (not in this copy)): bytes are not like the 21-bit corners, leave `unpack4xU8` |
