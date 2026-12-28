# Area: moving mechanics (chassis links, front drive, flaps, clutch)

State 2026-12-28 (parts 223 to 283, ABI 18; lift and gears: `lift.md`). Everything here follows the simulation: no canned animation.

## Files
- `crates/svj-sim/src/`: `linkage.rs` (corner: rocker, drop link, half of the anti-roll bar), `steering.rs` (column, two universal joints, pinion), `drives.rs` (front drive, rear final drive, belt, chains), `powertrain.rs` (crank to gearbox), `flaps.rs` (throttle plates, exhaust flaps, their rods).
- `crates/svj-geom/src/`: `suspension.rs`, `steering.rs`, `cutaway/driveline.rs` (propeller shaft, coupling), `cutaway/rear_axle.rs` (open shaft, step, final drive and its case), `cutaway/clutch.rs` (clutch, bell, starter and cable), `cutaway/gearbox.rs`, `cutaway/skin.rs` (castings round several shafts), `cutaway/flaps.rs` (also valve body and vacuum can).
- `crates/svj-core/src/gearbox.rs`: which gears hang on which shift rod and how the rods move through a shift. Sound, picture and clearances read it.
- Pivots both sides build to: `ROLL_BAR`, `STEERING_JOINTS`, `PINION_AXIS`, `HALDEX`, `ROTOR_PLANE`, `PAD_AIR`, `THROTTLE_SPINDLE`, `EXHAUST_VALVE` in `svj-core/src/hardpoints.rs`.
- Tests: `svj-geom/src/connected.rs` (does every link end at another part, also while the car moves and with the x-ray parts hidden), `cutaway/clearance.rs` (nothing touches), `svj-sim/src/tests.rs`, `svj-audio/tests/engine.rs` (engaged gear, clutch).

## How it works
- **Anti-roll bar**: each half turns with its own arm. The bar is round, so the twist between the halves shows only at the arms. 35 mm of bump turn an arm by about 5 degrees.
- **Steering**: true kinematics of two crosses. The joints bend by 33 and 16 degrees, so the pinion runs up to 5 degrees ahead or behind.
- **Front drive**: coupling and differential are one unit, as in parts diagrams 409 01, 409 02, 521 01 and OEM 14. The ribbed drum of OEM 14 is the clutch basket: it stands INSIDE the assembled case. The two halves of the clutch pack follow their own axle.
- **Ratios behind the gearbox**: rear three equal wheels, then 21 to 26, 13 to 21 and 22 to 39 (`STEP_TEETH`, `CROWN_TEETH`, `DROP_TEETH`: 3.545 = 2.867 x 47/38, `dims::REAR_STEP`, where the derivation is), front 11 to 36 (`FRONT_BEVEL_TEETH`: 3.273). Straight on the propeller shaft leads the front half of the coupling by 0.7 % (without the step it would trail by 19 %). New teeth: `WHEEL_WRAP_TURNS` in the sound must stay a multiple of what they need (tested), and run `svj-abi`. The output shaft lies at y 0.2105: the flat floor below is closed there on the real car, the casing keeps 5.3 mm off it at a roll of 0.03. The crown wheel (`CROWN_R`) is as large as the conrods' big ends leave room for: they sweep to 0.0743 round the crank, further than its counterweights.
- **Clutch**: `input_theta` and `clutch` come from the sound's drivetrain. Discs, input shaft, all gears and the third gear of reverse follow the input; flywheel, cover and pressure plate follow the crank. In neutral the clutch is open and the input runs down. The release bearing slides 3 mm on its cylinder and presses the fingers, which turn with the cover. Discs have the real 235 mm; the ring gear (275 mm) is about 1 cm small, or the open shaft would not pass between it and the tunnel. The bell's top is flat in front (`BELL_TOP`): the cabin's rear wall arches over it at y 0.430.
- **Shifts**: the snapshot carries all four rods (`shift_rods`, -1 back to 1 forward). Neighbouring gears hang on different rods: the new sleeve already waits at its ring while the old one leaves, but takes the dogs only after it has let go. On one rod (3 to 1) one move follows the other. `powertrain::show_shift(snapshot, from, to, progress)` sets any moment of a shift, for films and the button in See inside.
- **Slow motion** (`web/src/slow.ts`): crank, wheels and gearbox input are slowed alike. In gear the input's step comes from the wheels and the teeth (`INPUT_TURNS`, generated), so an engaged gear never slides on its shaft. The snapshot's input angle starts anew every two turns: the teeth fit then, the holes in the gears do not, so the slowed angle runs on.
- **Shift 2 to 3 in See inside** (`web/src/interaction/shift.ts`, words in `web/src/ui/shift.ts`): the car stands in neutral, so 2nd goes in while the camera comes, the shift takes 3 s (60 times CORSA's 50 ms), 3rd goes out while it leaves. The wheels roll slowly meanwhile, or nothing in the gearbox would turn. Only the copy of the state that is drawn knows of it: no sound, no instruments. The lens holds the sleeves at f/8 (`Frame.hold` in `focus.ts`): wider open the gears blur, without a lens the coarse mirror rays on turning steel show more. Offered in neutral only, and a gear that goes in for real ends it.
- **Sleeves** (`GearSleeve`) turn with the output shaft and slide, rod and fork only slide, blocker rings go along by 0.5 mm. Their splines end just above the dogs: where gear and shaft meet is left to chance, so meshing teeth would cut through each other.
- **Steering rack** (471422061E, hydraulic): valve and pinion on the left, cylinder on the right, its pipes along the tail side. Feed and return go through the tunnel to the engine; where they pass from body to engine they end in a loose boot, because the engine rocks by 7 mm there.
- **Throttle plates**: `throttle_effective` is the free share of the bore; the plate turns until that share is free (`flaps::turn`).
- **Exhaust valves**: `exhaust_valve` is the free share of the pipe (Corsa: always open; Strada: shut under load). A vacuum can pulls a rod, the rod turns the lever on the flap's spindle. The flap sits behind a bend: not visible through the tips, on the real car neither. The can stands on `ExhaustStatic`.
- **Rear final drive**: an open shaft along the engine's right side (diagram 521 02, `real_l539_engine_3`), a step in the snout of the case, bevel gears under the crank, a pair of drop gears in each flank (`rd_eurospares.jpg`). The case is one: a trough under the sump joins the flanks. The drop gears are ours, the crank leaves no room for a crown wheel on the driveshafts' axis. The driveshafts' inner ends follow the rolling engine (`linkage::solve`). Room agreed with the engine bay: |x| to 0.150, y 0.185 to 0.415, z -1.14 to -1.38.
- **Wind-up**: `shaft_twist` is the angle between rear wheels and differential under torque. Without it an engaged gear seemed to creep 0.7 rad on its shaft. The snapshot has it 4 ms late: up to 0.06 rad at this shaft, not in slow motion.
- **Pads** close 0.38 mm on each side, as real ones do: nobody can see it. The pedal pad moves 12 mm. Brake hydraulics (`svj-geom/src/brake_lines.rs`, plates 611 02, 611 03, 612 01, 615 01, 615 02): a hose is cut on the steering axis (cup on the upper ball joint, shared with the sensor lead) and on the pivot axis of the upper wishbone (union on the chassis), so its pieces stay together in every pose; a test holds that. Guesses: places of servo, reservoir and ABS unit, all pipe routes, and the servo's size (164 mm; a real one of about 220 mm does not fit beside our steering joint).
- **Wrap of silencer and side pipes** (`GoldHeatFoil`): embossed foil is the weave surface (`KIND_TWILL`) with brown bare metal and 2 mm cells (dimples 4 mm apart), no shader of its own. Crumpled noise looked like torn gold leaf.

## Invariants
- Tests share the groups through `cutaway::clearance::built`: never build a group in a test of your own. All Rust tests take about 52 s on the check machine.
- The zero state is the rest pose. Therefore the pressure plate is modelled lifted (clutch open) and the throttle plates shut.
- Angles that both geometry and picture use wrap after whole turns of everything geared to them. Input and wheel angles are summed in double precision: in single precision a gear would creep on the shaft it is locked to.
- Sound: these values are only passed on. Check: `svj-render free_rev_blips corsa_isr_shifts` before and after, `cmp`.
- `svj-lint` takes arrays of 2 or 4 parts for mirrored pairs. Parts that are no mirror images need names of their own.
- A shaft leaves a joint housing at an angle that grows in dive: keep the housing 6 mm shorter than the start of the boot.
- Hidden faces are left out by `cutaway/lean.rs` and, for parts whose solids run into each other, `drop_buried`. A casing hides nothing (it turns to glass), and a missing rounded edge at the mouth of a bore shows. Rejected, visible on polished metal: fewer sides, piston skirts with fewer rows, piston crowns with fewer rows, gear teeth in 2 or 4 steps instead of 6.
- Never seen without x-ray (clutch, plates, gears) means `XrayOnly` and belongs into `cutaway::internals`, the group `internals` (a test says so): the graphics card gets it only when somebody looks inside. Its steel comes from three roles in `cutaway/steel.rs` (tooth flanks, ground, body), never `SteelPolished`: nearly chrome on small faces is specks in motion. `AluminumForged` and `AluminumCast` look galvanised up close.

## Faces nobody sees (2026-12-25)
- `svj-geom/src/buried.rs`: `drop_buried` takes out triangles inside another closed solid of the same part, `without` those a neighbour covers (bore under a bolt's head). Suspension 534 k to 457 k, brakes 298 k to 262 k triangles; all others are unchanged.
- Looks hidden, is not: vanes (through the drilled holes), balls (slit under the boot), drive pins (slit between hat and wheel), hub beside the encoder ring, damper bore (the rod leaves it at 30 mm of droop). Test such a cut with views from all sides against the old mesh, not with the census alone.
- Never cut pieces `svj-lint` measures at (tubes that end in others, front axle flange): false "loose end" and "penetration".

## Guesses, no photograph
- Feed and return of the steering rack: the way with the most room, found by a path search (21 mm of air at the tightest place, beside the gearbox). At the tail the feed goes to the pump behind the belt, the return to the reservoir (`engine_bay/ancillaries.rs`).
- All four sleeves sit on the output shaft; the cutaway photograph shows some on the input shaft.
- Starter: size of motor and solenoid (that the solenoid hangs outboard and below is from plate 911 01; there is no photograph of it fitted), and its cable from the clip on the tub's rear wall on. Teeth of the step and of the side wheels. Speed of the coolant pump. Oil pump: order of the ports and which side scavenges where.
- Route of the steering shaft: the straight way through the free room between the tub's upper tube and the driveshaft.

## Tried and rejected
| Tried | Result |
|---|---|
| Steering shaft over the tub's stay tube | hits the tube at (0.225, 0.432) and the driveshaft joint |
| Sleeves with 48 fine teeth and bevels on hidden edges | 40,800 triangles instead of 18,100, no difference to see |
| Drum of the coupling as a visible part between propeller shaft and differential | does not exist on the car: it is the basket inside the case |

## References
- an unpublished file: parts diagrams of front drive, propeller shaft and rear differential, `rd_eurospares.jpg` (rear differential).
- an unpublished file: the original SVJ silencer 470251051R with flaps and vacuum cans.
