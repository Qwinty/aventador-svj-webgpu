# What carries the car: tub, roof, frames

Code: `crates/svj-geom/src/monocoque/`. `mod.rs` lower tub, slim rails, front frame; `shell.rs` upper half of the tub;
`rear.rs` rear frame; `nose.rs` nose; `sheet.rs` curved laminate with holes, triangles by curvature.

## Parts
| Part | What | When it shows |
| --- | --- | --- |
| `Tub`, `TubTunnel` | floor, sills, bulkheads, frame round the corner glass | always |
| `MonocoqueStatic` | slim rails, tail and front frame, crash boxes, X-brace (`engine_bay/brace.rs`) | always |
| `TubShell` (253) | roof, side panels, window wall, pillars, their feet | only while the body leaves or is gone |
| `TubFrame` (254) | box rails, tall rails, struts, tower; low nose rails, carriers, tubes over the dampers | only while the body leaves or is gone |

The last two lie a finger's breadth under paint, liners and lining. They must be hidden while the body is whole: the
hole of the side window and the edge over the door would show through the glass.
The closed roof stands 25 to 45 mm over the headliner: the cabin must fade in place, not rise.

## Where the shapes come from
- Photographs: LP700-4 chassis at a motor show (`16_carbon_monocoque`, 4hs3rzsEMug 0359, 0400, 0402), an SVJ Coupe with
  the bay open (15_pushrod 0538, 13_engine_bay 0104: the box rails with their holes are on the SVJ too). No bare SVJ
  chassis is known.
- Nose: an LP700-4 Roadster from below (66SZflIvUAU 2448 to 2458) and stripped from the side (0308, 0311, 0316, 1251).
- Camera of 0402 (1920 x 1080): eye 0.9811, 1.4684, -2.9366, target 0.3240, 0.5859, -1.2664, 52.48 degrees, roll 0.24.
  Fitted to 17 points, wheels, engine, dampers, roof corners, rail ends: most within 10 px, the worst 49.
- Roof: painted roof measured on a grid, 9 mm lower. Side panel: walls of the intake, 9 to 11 mm inside.

## Guesses
- Wall thickness (5 mm), foot of the windscreen pillar and the tray over the front arch: no photograph shows them bare.
- The lower end of the side panel: solved from the room under the floor of the intake, not from a picture.
- The way of the tower round the anti-roll bar and of the last rail over the left cooler: our bay is fuller there than
  the show chassis, which has no coolers. In the photograph the tower is one straight upright.
- Nose: arrangement from the photographs, sizes from the room between trunk, ducts and wheel arches. The bends of the
  tubes over the dampers and the seat under the lamp are guesses. Front coolers: no photograph, so none are drawn.
- Holes and bolts of the rails: counted, not measured.

## Traps
- The bay is not symmetric: battery on the right, expansion tank on the left. Check both sides (strut between the rails).
- The floor of the side intake reaches inwards at y 0.26 to 0.29; above it nothing may stand further out than its inner
  wall (`nothing_from_inside_the_car_stands_in_the_intake`).
- The inside of the front mouth belongs to the front: |x| up to 0.47 ahead of z 2.20, ducts |x| 0.45 to 0.78 back to
  z 1.90, y 0.165 to 0.41. The carrier stands behind the ducts.
- The pane of the rear window lies at z -0.572 to -0.576, paint at -0.579, the bay's liner at -0.5805: the window wall
  has 4 mm. Same planes flicker (lint `z-fight`).
- Closed car: `COMES` in `web/src/departure.ts` gives both parts an empty matrix, `join.ts` a ray tree of their own (in the joined
  one rays would still meet them). The state stays null there, which keeps the fast trees.
- Seats that are meant are listed in `cutaway/clearance.rs` (`SEATED`), each with its reason.
