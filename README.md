# Lamborghini Aventador SVJ, made of code

A Lamborghini Aventador SVJ that your browser computes when you open the page. The body, the cabin, the engine and its sound come out of Rust, WGSL and TypeScript. The page downloads no 3D model, no texture, no HDRI and no sound sample. All of it together is under 2 MB compressed. Two font files are the only ready-made assets the running page uses.

[![Green Aventador SVJ with bronze wheels on a black mirror floor](web/public/og-preview.jpg)](https://lambo.qwinty.my)

**Live: https://lambo.qwinty.my** · [What you can do](#what-you-can-do) · [How it works](#how-it-works) · [Run it](#run-it) · [Browsers](#browsers) · [Limits](#what-it-does-not-reach) · [How it was made](#how-it-was-made)

## What you can do

Walk round the car, open doors and lids, sit in it and start the V12. Take the body off and watch the engine and gearbox work in slow motion. Raise the car on its lift and go through the gears.

| ![The car with both doors raised](docs/images/doors.jpg) | ![View through the open door onto the steering wheel, the console and a seat](docs/images/cockpit.jpg) |
|---|---|
| ![The open engine bay seen from behind](docs/images/engine-bay.jpg) | ![The car without its body: suspension, tub, engine and gearbox](docs/images/inside.jpg) |
| ![The V12 without the body, under its carbon cross brace](docs/images/engine.jpg) | ![The gearbox and the shaft to the front wheels](docs/images/gearbox.jpg) |

The first four pictures are path traced, the last two are real time.

The engine is computed too. The panel at the top left shows what the sound comes from: pressure in all twelve cylinders, torque, the exhaust valve and the spectrum. Here the V12 has just hit its limiter.

![The page with the engine running: telemetry panel, rev counter and throttle](docs/images/page.jpg)

## How it works

![Over 4,800 parts of the car laid out round it on a black floor](docs/images/all-parts.jpg)

*The parts the code builds, laid out round the car. The tool that made this picture is not in the repository.*

1. `crates/svj-geom` builds the car as triangles: over 4,800 parts, from the body panels to the gears in the gearbox. It is compiled to WebAssembly and runs in worker threads.
2. `crates/svj-sim` moves what moves: crank, gears, steering, suspension.
3. `crates/svj-audio` computes the V12: pressure in the cylinders, waves in the exhaust pipes, the silencer, the hall and the listener's head. It runs in an AudioWorklet and drives the crank you see.
4. `crates/svj-core` holds what all of them share: dimensions, part numbers, materials, cameras, memory layout. Its TypeScript and WGSL side is generated.
5. `web/src/gpu` and `web/src/shaders` draw the car with WebGPU. In real time, triangles are rasterised, and compute shaders trace rays for shadows and reflections.
6. When the camera rests and the engine is off, a path tracer takes over and refines the picture.
7. The rays run through trees built in workers. Better trees are built in the background and kept for the next visit.
8. Phones and graphics cards that cannot hold the ray trees, or are too slow for them, get a smaller renderer (`web/src/small`). Auto measures the card, never asks for its name, and sets every picture setting by itself for about 40 frames a second (`web/src/picture`).
9. Paint, carbon weave, leather and screens are formulas in the shaders. There are no image files behind them.

## Run it

You need [Rust](https://rustup.rs) with the WebAssembly target, [Bun](https://bun.sh) and [Node.js](https://nodejs.org).

```sh
rustup target add wasm32-unknown-unknown
cd web
bun install
bun run dev        # compiles the wasm, then http://127.0.0.1:5173
```

```sh
bun run build      # web/dist, ready for a static host
bun test           # needs the wasm, so build first
cd .. && cargo test
```

A host has to send `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp`, because the page shares memory with its audio thread. The dev server does it. For Cloudflare Pages the headers are in `web/public/_headers`.

To look at the geometry without a graphics card:

```sh
cargo run --release -p svj-preview -- render --groups wheels --cam cam_wheel --mode studio --out wheel.png
```

Other modes show the shape instead of the paint. The stripes of `zebra` bend where the surface does.

| `clay` | `part` | `zebra` |
|---|---|---|
| ![The car in plain grey clay](docs/images/preview-clay.jpg) | ![The car with its parts in different colours](docs/images/preview-part.jpg) | ![The car covered in black and white reflected stripes](docs/images/preview-zebra.jpg) |

## Where to read on

| File | What it holds |
|---|---|
| [Fact sheet](docs/AVENTADOR_SVJ_FACT_SHEET.md) | Dimensions and layout of the real car |
| [Gauntlet](docs/GAUNTLET.md) | How blind critics judge the pictures |
| [Linter](docs/LINT.md) | The checks the geometry has to pass |
| [Deploy](docs/DEPLOY.md) | What a host has to send |
| [Working notes](docs/areas) | What the agents learned about paint, light, glass, sound and ray trees |

## Browsers

- Computer: Chrome or Edge with WebGPU. The full renderer needs about 400 MB in one GPU buffer and the `primitive-index` feature. Other cards get the small one.
- Android: version 12 and Chrome 121, or later. Tested on one phone, a OnePlus Ace 2.
- iPhone and iPad: iOS or iPadOS 26, or later. Not tested on a real one yet.

On a laptop with an RTX 3060 (6 GB) the full renderer runs at 38 to 46 FPS at 1920x1080, depending on the view.

## What it does not reach

Blind critics judged the pictures, mixed with photographs of the real car, on a scale of whole numbers from 1 to 10 ([rules](docs/GAUNTLET.md)). The critics were two AI models, not people. The goals were 8 for path-traced pictures and 7 in real time.

- In the last round, number 12, every view got 6 in both renderers, except the path-traced wheel with 7. **Both goals were missed.**
- The page has changed since then, and the final build was not judged.
- The shape was fitted to photographs, not to factory data. The model is 4.898 m long; the factory gives 4.943 m.
- In real time, thin lines and reflections still flicker a little in some views.
- You cannot drive the car. The throttle and the steering work, and on the lift the gears do too, but it stays where it is.

## How it was made

Maxim Esipov ([@QwintyM](https://x.com/QwintyM)) directed the work and decided on look and sound. AI agents wrote the code, mostly Claude Opus 5.6. The workflow is described in [rea-car](https://github.com/Qwinty/rea-car).

The files in `docs/areas` are the agents' working notes, published with little editing. They name branches, tools and reference photographs that are not in this repository. "Maxim" in them and in comments is the author.

This repository starts with a single commit. The reference photographs and recordings used for comparison belong to other people, so they and the history that contains them are not published.

## Licence

The code is under the [MIT licence](LICENSE). Three things in it come from others and keep their own licences:

- [meshoptimizer](web/src/small/meshoptimizer/LICENSE.md) by Arseny Kapoulkine, MIT
- [Michroma](web/src/ui/fonts/OFL-michroma.txt), SIL Open Font License 1.1
- [Saira](web/src/ui/fonts/OFL-saira.txt), SIL Open Font License 1.1

Fan project, not affiliated with Lamborghini.
