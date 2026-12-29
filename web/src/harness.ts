// window.__svj, driven by tools/capture.py. Every frame is explicit and deterministic.
import { presetCamera } from './camera';
import type { App, CameraState, FrameInput, RenderMode, ViewSettings } from './contracts';
import { IN_STILLS } from './cooling';
import { CAMERAS } from './generated/abi';
import { Pace } from './geometry/improve';
import { geometryFinished, type BuiltScene } from './geometry/store';
import type { PageRenderer } from './gpu';
import { HIGH_QUALITY, type Quality } from './picture/levels';

interface Context {
  app: App;
  renderer: PageRenderer;
  improve: BuiltScene['improve'];
  geometry: { triangleCount: number; vertexCount: number; parts: number };
  buildInput(mode: RenderMode, dt: number, timeS: number): FrameInput;
  fit(): void;
}

export interface CaptureRequest {
  /** Preset name, or an explicit camera. */
  camera: string | CameraState;
  mode: RenderMode;
  /** Path-traced samples to accumulate. */
  spp?: number;
  /** Real-time frames before the picture is taken, 8 unless said. */
  settle?: number;
  view?: Partial<ViewSettings>;
  /** Raw ControlState fields, e.g. { door: [1, 1], engine_deck: 1 }. */
  control?: Record<string, number | number[]>;
  /** How hot the brake discs are, front and rear; cold unless said. */
  discsK?: [number, number];
  /** How hot the walls of the exhaust are, as `Exhaust.kelvin`; cold unless said. */
  exhaustK?: [number, number, number];
  /** How warm water and oil are, C; `IN_STILLS` unless said. */
  warmC?: [number, number];
  /** What differs from `HIGH_QUALITY`. */
  quality?: Partial<Quality>;
}

/** One frame of a visit as the page had it: what `buildInput` needs to make the same frame again. */
export interface RecordedFrame {
  camera: CameraState;
  view: ViewSettings;
  /** The control and the snapshot half of the shared state, as 32-bit words. */
  control: number[];
  snapshot: number[];
  mode: RenderMode;
  timeS: number;
}

export function installHarness({ app, renderer, geometry, improve, buildInput, fit }: Context) {
  type ControlName = Parameters<App['shared']['setControl']>[0];
  // For recorded frames, which do not say it.
  app.cooling.show(IN_STILLS);

  const apply = (r: CaptureRequest) => {
    renderer.setQuality({ ...HIGH_QUALITY, ...r.quality });
    const preset = typeof r.camera === 'string' ? CAMERAS.find((c) => c.name === r.camera) : null;
    if (preset === undefined) throw new Error(`unknown camera ${String(r.camera)}`);
    const openings = { door: [preset?.doors ?? 0, preset?.doors ?? 0], engine_deck: preset?.deck ?? 0 };
    for (const [name, value] of Object.entries({ ...openings, brake: 0, ...r.control })) {
      [value].flat().forEach((v, i) => app.shared.setControl(name as ControlName, v, i));
    }
    app.brakes.kelvin = r.discsK ?? [293, 293];
    app.exhaust.kelvin = r.exhaustK ?? [293, 293, 293];
    app.cooling.show(r.warmC ?? IN_STILLS);
    // As on the page, where the interaction layer fades it.
    if (r.control?.cabin_light === undefined) app.shared.setControl('cabin_light', Math.max(...[0, 1].map((i) => app.shared.getControl('door', i))) > 0 ? 1 : 0);
    app.setView({ headlights: 0, aov: 'beauty', body: preset?.xray ? { way: 'apart', gone: 1, tub: true, inside: 1 } : undefined, lens: undefined, winter: undefined, ...r.view });
    app.camera.setFixed(preset ? presetCamera(preset) : (r.camera as CameraState));
    fit();
  };

  /** What a view shows only inside comes when the first one asks for it, as on the page. */
  const uncovered = async ({ camera, view }: Pick<CaptureRequest, 'camera' | 'view'>) => {
    const preset = typeof camera === 'string' ? CAMERAS.find((c) => c.name === camera) : null;
    const { inside } = view && 'body' in view ? view.body ?? { inside: 0 } : { inside: preset?.xray ?? 0 };
    if (inside > 0) await app.inside.load();
    if (view?.winter) await renderer.prepareWinter();
  };

  /** The shade that Low works out over many frames. */
  const baked = async (r: CaptureRequest) => { if (r.quality?.shadows === 'baked') await bake(); };
  const bake = async () => {
    const start = performance.now();
    // The first frame tells the renderer what there is to work out.
    do {
      renderer.frame(buildInput('realtime', 1 / 60, 0));
      await renderer.finished();
      await new Promise((resolve) => { setTimeout(resolve); });
      if (performance.now() - start > 20_000) throw new Error('the baked shade does not get ready');
    } while (renderer.baking);
  };

  const picture = async (type: 'image/png' | 'image/jpeg', quality?: number) => {
    const image = await renderer.readPixels();
    const canvas = new OffscreenCanvas(image.width, image.height);
    canvas.getContext('2d')!.putImageData(new ImageData(image.data, image.width, image.height), 0, 0);
    const bytes = new Uint8Array(await (await canvas.convertToBlob({ type, quality })).arrayBuffer());
    let text = '';
    for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return btoa(text);
  };
  const png = () => picture('image/png');

  const orbit = (base: CameraState, radians: number): CameraState => {
    const [x, y, z] = base.eye.map((v, i) => v - base.target[i]);
    const [s, c] = [Math.sin(radians), Math.cos(radians)];
    return { ...base, eye: [base.target[0] + x * c + z * s, base.target[1] + y, base.target[2] - x * s + z * c] };
  };

  const api = {
    /** `capture` knows `settle`: `tools/capture.py` asks, because it also takes older builds. */
    settles: true,

    info: () => ({
      adapter: renderer.adapterDescription,
      width: app.canvas.width,
      height: app.canvas.height,
      devicePixelRatio,
      triangles: geometry.triangleCount,
      vertices: geometry.vertexCount,
      parts: geometry.parts,
      allocatedBytes: renderer.stats().allocatedBytes,
    }),

    /** Where each build group came from, once nothing is being written to the browser's store any more. */
    geometryFinished,

    /** Builds the better ray trees now and draws until they are in use; milliseconds for each half. Needs `stored`. */
    async improveTrees(): Promise<{ trees: number; buildMs: number; swapMs: number; frames: number }> {
      const start = performance.now();
      let trees = 0;
      await improve(new Pace().late, (tree) => { trees++; renderer.improve(tree); });
      const built = performance.now();
      let frames = 0;
      for (; renderer.improving; frames++) {
        renderer.frame(buildInput('realtime', 1 / 60, frames / 60));
        await renderer.finished();
      }
      return { trees, buildMs: built - start, swapMs: performance.now() - built, frames };
    },

    /** Render one still and return base64 PNG. */
    async capture(r: CaptureRequest): Promise<string> {
      await uncovered(r);
      apply(r);
      await baked(r);
      renderer.restart();
      if (r.mode === 'realtime') {
        for (let i = 0; i < (r.settle ?? 8); i++) {
          renderer.frame(buildInput('realtime', 1 / 60, i / 60));
          // Keep the queue short, as below.
          if (i % 8 === 7) await renderer.finished();
        }
        await renderer.finished();
        // The small renderer sees only in a frame that it needs the light of other lamps.
        if (renderer.baking) {
          await bake();
          renderer.restart();
          renderer.frame(buildInput('realtime', 1 / 60, 8 / 60));
          await renderer.finished();
        }
      } else {
        const start = performance.now();
        renderer.frame(buildInput('pathtrace', 0, 0));
        while (renderer.stats().spp < (r.spp ?? 256)) {
          renderer.frame(buildInput('pathtrace', 0, 0));
          // Keep the queue short so a slow frame cannot trip the Windows GPU watchdog.
          await renderer.finished();
          if (performance.now() - start > 240_000) throw new Error(`path tracer reached only ${renderer.stats().spp} spp`);
        }
      }
      return png();
    },

    /** `frames` stills on a slow orbit for the shimmer metric. */
    async orbitFrame(r: CaptureRequest, index: number, stepDeg: number): Promise<string> {
      await uncovered(r);
      apply(r);
      await baked(r);
      const base = app.camera.update(0);
      app.camera.setFixed(orbit(base, (index * stepDeg * Math.PI) / 180));
      renderer.frame(buildInput('realtime', 1 / 60, index / 60));
      await renderer.finished();
      return png();
    },

    /** One real-time frame of a played engine at `index` / 60 s; a PNG only if `keep`. Call with rising indices. */
    async playFrame(r: CaptureRequest, snapshot: number[], index: number, keep: boolean): Promise<string | null> {
      await uncovered(r);
      apply(r);
      app.shared.setSnapshot(snapshot);
      renderer.frame(buildInput('realtime', 1 / 60, index / 60));
      await renderer.finished();
      return keep ? png() : null;
    },

    /** Frames of a recorded visit, one after the other, drawn as the page does it. A JPEG of each one from `from` on. With
     * `settle`: each of them that many times, from nothing, while everything stands still. */
    async replay(frames: RecordedFrame[], quality: Partial<Quality>, from = 0, settle = 0): Promise<string[]> {
      renderer.setQuality({ ...HIGH_QUALITY, ...quality });
      const pictures: string[] = [];
      for (const [i, r] of frames.entries()) {
        await uncovered(r);
        app.shared.setWords(r.control, r.snapshot);
        app.view.body = app.view.repaint = app.view.hall = app.view.winter = undefined;
        app.setView(r.view);
        app.camera.setFixed(r.camera);
        const input = buildInput(settle ? 'realtime' : r.mode, 1 / 60, r.timeS);
        if (settle) {
          renderer.restart();
          for (let k = 0; k < settle; k++) renderer.frame(input);
        } else renderer.show(input, true);
        await renderer.finished();
        if (i >= from) pictures.push(await picture('image/jpeg', 0.97));
      }
      return pictures;
    },

    /** How restless the picture is while the engine runs, from frame `from` on, in levels of 255 per block of 4x4
     * pixels: the mean change from frame to frame, and the mean distance of a frame from the middle of its two
     * neighbours, which leaves out steady movement. */
    async flicker(r: CaptureRequest, snapshots: number[][], from: number): Promise<{ width: number; change: number[]; flicker: number[] }> {
      renderer.restart();
      const [w, h] = [app.canvas.width >> 2, app.canvas.height >> 2];
      const sums = [new Float32Array(w * h), new Float32Array(w * h)];
      const recent: Float32Array[] = [];
      for (const [i, words] of snapshots.entries()) {
        await api.playFrame(r, words, i, false);
        if (i < from) continue;
        const { data, width } = await renderer.readPixels();
        const light = new Float32Array(data.length >> 2);
        for (let k = 0; k < light.length; k++) light[k] = 0.2126 * data[k * 4] + 0.7152 * data[k * 4 + 1] + 0.0722 * data[k * 4 + 2];
        recent.push(light);
        const [a, b, c] = recent;
        if (!c) continue;
        for (let y = 0; y < h * 4; y++) {
          for (let x = 0; x < w * 4; x++) {
            const k = y * width + x;
            const block = (y >> 2) * w + (x >> 2);
            sums[0][block] += Math.abs(c[k] - b[k]);
            sums[1][block] += Math.abs(b[k] - (a[k] + c[k]) / 2);
          }
        }
        recent.shift();
      }
      const [change, flicker] = sums.map((s) => Array.from(s, (x) => Math.round((x * 1000) / (16 * (snapshots.length - from - 2))) / 1000));
      return { width: w, change, flicker };
    },

    /** Frame times over a full orbit, without vsync. With one frame in flight each frame waits for the GPU; with two
     * the next one is prepared meanwhile, as on the page itself. */
    async bench(r: CaptureRequest, frames: number, inFlight = 1): Promise<{ frameMs: number[]; gpuMs: (number | null)[] }> {
      await uncovered(r);
      apply({ ...r, mode: 'realtime' });
      await baked(r);
      const base = app.camera.update(0);
      const frameMs: number[] = [];
      const gpuMs: (number | null)[] = [];
      const warmup = 30;
      const running: Promise<number>[] = [];
      let last = performance.now();
      for (let i = 0; i < frames + warmup; i++) {
        app.camera.setFixed(orbit(base, (i / frames) * 2 * Math.PI));
        renderer.frame(buildInput('realtime', 1 / 60, i / 60));
        running.push(renderer.finished().then(() => performance.now()));
        if (running.length < inFlight) continue;
        const now = await running.shift()!;
        if (i >= warmup) {
          frameMs.push(now - last);
          gpuMs.push(renderer.stats().gpuMs);
        }
        last = now;
      }
      await Promise.all(running);
      return { frameMs, gpuMs };
    },
  };
  (window as unknown as { __svj: typeof api }).__svj = api;
}
