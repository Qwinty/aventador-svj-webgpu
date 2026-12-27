# Lamborghini Aventador SVJ (LP 770-4, 2019–2021) — Verified Engineering Fact Sheet

All dimensions, drivetrain geometry, aerodynamics, and acoustic numbers below are factory-verified ground truth for the **2019–2021 Lamborghini Aventador SVJ Coupe (LP 770-4)**. Use this document together with `refs/engineering/` (orthographic blueprint, real SVJ photos, L539 V12 standalone photos, and Eurospares OEM exploded diagrams) as the absolute geometric authority.

---

## 1. Exterior Dimensions & Proportions (SVJ Coupe vs LP 700-4 Base)

> **Blueprint Note:** `refs/engineering/blueprint_aventador_1.gif` (not in this copy) shows the base LP 700-4 monocoque & greenhouse proportions (`4,780 × 2,030 × 1,136 mm`, wheelbase `2,700 mm`). The **SVJ** shares the exact same `2,700 mm` wheelbase, `1,136 mm` roof height, cabin glasshouse, and scissor door shell, while adding the wider front/rear fenders (`+68 mm` total width) and extended ALA 2.0 front splitter & rear diffuser/wing (`+163 mm` total length).

| Dimension | Value | Coordinate Spec (`svj-core`) |
| --- | ---: | --- |
| Overall Length (SVJ) | **4,943 mm** | `Z = +2.503 m` (splitter) to `-2.440 m` (diffuser/wing) |
| Wheelbase | **2,700 mm** | Front axle `Z = +1.350 m`, Rear axle `Z = -1.350 m` |
| Front Overhang (SVJ) | **1,153 mm** | `Z = +1.350 m` → `+2.503 m` |
| Rear Overhang (SVJ) | **1,090 mm** | `Z = -1.350 m` → `-2.440 m` |
| Overall Width (excl. mirrors) | **2,098 mm** | `X = ±1.049 m` |
| Overall Width (incl. mirrors) | **2,273 mm** | `X = ±1.1365 m` |
| Overall Height | **1,136 mm** | `Y = 0.000 m` → `1.136 m` |
| Front Track | **1,720 mm** | Hub centers `X = ±0.860 m` |
| Rear Track | **1,680 mm** | Hub centers `X = ±0.840 m` |
| Ground Clearance (Splitter) | **115 mm** | `Y = 0.115 m` (nose-lift mode `+40 mm` → `0.155 m`) |
| Dry Weight / EU Kerb Weight | **1,525 kg / ~1,708 kg** | Weight distribution `43% F / 57% R` |
| CFRP Monocoque Tub Mass | **147.5 kg** | Single-piece RTM/prepreg carbon cell (`35,000 Nm/deg` torsional rigidity) |

---

## 2. Wheels, Tires & Carbon-Ceramic Brakes

- **Wheels (SVJ Leirion Forged Center-Lock):**
  - Sculpted **Y-spoke forged aluminum** (7 split Y-spokes / 14 outer rim landings) with **single anodized black/gold-accented center-lock nut** bearing the Lamborghini bull crest.
  - Hero finish: **Satin Metallic Bronze** (`roughness ~0.26–0.32`, warm champagne-bronze metallic specular).
  - Front rim: **9.0J × 20"** (`ET +32.2 mm`); Rear rim: **13.0J × 21"** (`ET +66.7 mm`, visibly deep concave dish!).
- **Tires (Pirelli P Zero Corsa):**
  - Front: **255/30 ZR20** — outer diameter `661 mm`, unloaded radius `0.3305 m`, loaded hub height `Y = 0.322 m`, section width `255 mm`.
  - Rear: **355/25 ZR21** — outer diameter `711 mm`, unloaded radius `0.3555 m`, loaded hub height `Y = 0.346 m`, massive `355 mm` tread width!
  - Distinct Pirelli semi-slick asymmetric Corsa tread grooves + raised sidewall lettering (`PIRELLI`, `P ZERO CORSA`, size markings).
- **Brakes (Brembo Carbon-Ceramic CCB):**
  - Front rotor: **400 mm diameter × 38 mm thick**, cross-drilled carbon-ceramic composite disc with mottled matte grey/charcoal fiber-crystal surface (`roughness ~0.48`, subtle speckled anisotropy) and bolted dark-anodized aluminum floating hat.
  - Rear rotor: **380 mm diameter × 38 mm thick**, cross-drilled carbon-ceramic.
  - Calipers: **6-piston monobloc front** (mounted trailing/inward side of front hub), **4-piston monobloc rear** + separate compact rear parking-brake caliper; dark bronze/gunmetal or gloss black with crisp white/gold `Lamborghini` script.

---

## 3. Powertrain: L539 6.5L Naturally Aspirated 60° V12

| Specification | Verified Value |
| --- | --- |
| Engine Code & Architecture | **Lamborghini L539** — 60° V12, naturally aspirated, dry-sump, aluminum alloy block & heads |
| Displacement | **6,498 cc** (`6.498 L`) |
| Bore × Stroke | **95.0 mm × 76.4 mm** (oversquare `1.243:1` for rapid revving) |
| Compression Ratio | **11.8 : 1** |
| Valvetrain | DOHC 4 valves/cylinder (48 valves total), **titanium intake valves** (SVJ-specific), chain-driven cams, VVT (intake + exhaust) + Variable Intake System (VIS) |
| Firing Order | **`1 – 12 – 4 – 9 – 2 – 11 – 6 – 7 – 3 – 10 – 5 – 8`** (even 60° crank firing intervals!) |
| Peak Power | **770 PS (566 kW / 759 hp) @ 8,500 rpm** |
| Peak Torque | **720 Nm (531 lb-ft) @ 6,750 rpm** |
| Idle / Redline / Fuel Cutoff | **~850 rpm idle** / **8,500 rpm redline** / **8,700 rpm hard fuel cut** |
| Engine Dry Mass | **235 kg** |
| Exhaust Architecture | Dual equal-length **6-into-1 tubular stainless/Inconel manifolds** (one per 6-cylinder bank), high-flow cats + valved rear titanium silencer feeding **2 high-mounted circular titanium exhaust outlets** exiting through the upper rear hexagonal mesh grille (above the diffuser, between the taillights). |
| Visible Engine Bay Styling | Wrinkle-finish bronze intake plenums on the SVJ (several real cars on video; charcoal/black on other Aventadors) with machined silver `Lamborghini` ribs, central **gloss 2×2 carbon spine** with silver plaque (`V12 ORDINE DI ACCENSIONE 1 12 4 9 2 11 6 7 3 10 5 8`), removable matte/gloss **carbon-fiber structural X-brace** spanning the bay, bronze/gold SVJ cylinder-head accent covers, and **exposed horizontal inboard Öhlins pushrod dampers** transversely mounted ahead of the engine (`refs/engineering/real_l539_engine_4.jpg` (not in this copy) & `real_l539_engine_standalone2.jpg`). |

---

## 4. Transmission, AWD & Suspension Kinematics

- **7-Speed ISR (Independent Shifting Rods) Automated Manual Transaxle:**
  - Mounted **longitudinally FORWARD of the V12**, tucked inside the central carbon monocoque tunnel between driver and passenger seats (`refs/engineering/real_l539_engine_3.jpg` (not in this copy)).
  - Dual simultaneous shift forks engage the next gear while disengaging the previous one → brutal **50 ms** mechanical shift time in `CORSA` mode (distinctive sharp torque-cut + ignition-relight bark!).
  - Exact Gear Ratios:
    - **1st:** `3.909` | **2nd:** `2.438` | **3rd:** `1.810` | **4th:** `1.458` | **5th:** `1.185` | **6th:** `0.967` | **7th:** `0.844` | **Rev:** `2.929`
    - **Rear Final Drive:** `2.867 : 1` | **Front Haldex Gen-IV AWD Final Drive:** `3.273 : 1`. To the rear wheels it is `3.546` in all, with a gear step of about 47/38 that the factory sheet leaves out (derived, see `REAR_STEP` in `crates/svj-core/src/dims.rs`)
    - **Torque Split:** Electronically controlled Haldex IV coupling (up to `60%` front on low grip; `10% F / 90% R` in `CORSA`).
- **F1-Derived Horizontal Inboard Pushrod Suspension (Front & Rear):**
  - Upper & lower forged aluminum double wishbones at all 4 corners.
  - Diagonal pushrod links drive forged aluminum **bellcrank rockers** that compress **horizontally mounted magnetorheological BWI coilover dampers (light grey barrel, gloss black springs; seen in video of real SVJs, not Öhlins)** sitting transversely across the front bulkhead and ahead of the V12 rear bulkhead (`oem_diagrams/06_front_pushrod_suspension.*` & `07_rear_pushrod_suspension.*`).
  - **LRS (Lamborghini Rear-Wheel Steering):** Up to `±3°` rear-axle steering (counter-phase at low speed, in-phase at high speed).

---

## 5. ALA 2.0 (Aerodinamica Lamborghini Attiva) Active Aero

- **Front ALA 2.0 Flaps:** Twin motorized electric flaps tucked behind the front carbon splitter intake ducts (open in <500 ms to stall the splitter for low drag on straights; closed for max front downforce).
- **Rear ALA 2.0 Wing & Internal Aero-Vectoring:**
  - Tall hollow-core carbon wing supported by a **central hollow vertical dorsal air-scoop pylon** + twin sculpted side struts.
  - Twin independent left/right electric flaps inside the engine-bay dorsal scoop split airflow to either the **left half** or **right half** of the rear wing's underside slots:
    - Both flaps CLOSED → max rear downforce (`+40%` over SV, `~490 kg @ 250 km/h`).
    - Both flaps OPEN → stalls underside of wing for low-drag top speed (`350+ km/h`).
    - Asymmetric (LEFT or RIGHT flap open during cornering) → **active aero-vectoring** loads the inner rear wheel!
- **Active Side Air Intakes:** Two hinged polygon air scoops above the rear fenders that automatically pop outward at high engine temperature / track mode.

---

## 6. Signature Exterior, Scissor Doors & Fighter-Jet Cockpit Details

- **Scissor Doors:** Forward-hinged upward-rotating doors (`~62°` upward swing with slight outward cant to clear the front fender; exposed twin gas struts + visible carbon sill threshold).
- **Lighting Signature:**
  - Front: Sharp polygonal crystal housings with bright crisp white **Y-shaped LED DRLs** + dark projector lenses + subtle orange/clear side reflector.
  - Rear: Recessed dark hexagonal housing with **three overlapping red Y-shaped LED light blades** per side (`refs/engineering/real_svj_set_1.jpg` (not in this copy)).
- **Fighter-Jet Cockpit (`refs/lookdev/lookdev_11_cockpit_fighter_jet.jpg` (not in this copy)):**
  - Exposed matte/gloss **carbon-fiber central spine & door sills** + dark **Alcantara** dashboard, steering wheel rim, and bucket seats with thin **emerald-green / bronze contrast stitching** and subtle `SVJ` embroidery.
  - **Iconic Center Console Start Button:** Red flip-up anodized **fighter-jet missile-safety cover** concealing the illuminated `START ENGINE / STOP` button, flanked by toggle switches (`STRADA / SPORT / CORSA / EGO`, reverse pull lever, nose-lift switch).
  - **Digital TFT Instrument Cluster:** Central glowing yellow/amber-accented angular tachometer sweeping to `8,500–9,000 rpm`, large gear indicator (`N`, `1–7`), live ALA aero-vectoring indicator, and digital speed readout.
- **Hero Paint & Material Palette:**
  - **Verde Ermes Metallic (Hero Default):** Deep jewel emerald green (`base RGB ~[0.035, 0.145, 0.075]` linear) shifting toward warm olive-gold metallic highlights (`flake tint ~[0.42, 0.58, 0.24]`) under studio softboxes and dropping to near-black deep bottle green in grazing shadow.
  - **Exposed 2×2 Gloss Twill Carbon:** Crisp woven carbon-fiber diagonal herringbone/twill anisotropy (`45° / -45°` alternating weft/warp tangent micro-highlights) under glossy clearcoat.
  - **Floor #2 (Gloss Black Mirror Epoxy):** Deep obsidian wet-mirror epoxy (`albedo ~[0.008, 0.009, 0.010]`, subtle micro-trowel roughness `0.07–0.14`) fading radially to pure `#000000` Pitch-Black Void with zero walls or columns.
