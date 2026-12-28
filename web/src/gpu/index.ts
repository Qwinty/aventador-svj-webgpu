// The renderer behind contracts.ts: one scene, two ways to draw it, one way to show it.
import type { BetterTree, CreateRenderer, FrameInput, GroupUpload, PickResult, Renderer } from '../contracts';
import { compileInTurns } from './turns';
import { FrameTimer, pause } from './device';
import { Effects } from './effects';
import { cameraFrame, openingOf, type CameraFrame } from './math';
import { Overlay, Picker } from './overlay';
import { PathTracer } from './pathtrace';
import { Presenter } from './present';
import { Realtime, type Mirrored, type RealtimeFrame } from './realtime';
import { Scene } from './scene';
import { Farewell, Layover, Takeover } from './takeover';
import { Bokeh, type Depths } from './bokeh';
import { NO_SHIFT, Temporal, type Shift } from './temporal';
import { Watch } from './watch';
import { WheelBlur } from './wheel_blur';
import { HIGH_QUALITY, type Quality } from '../picture/levels';
import type { Winter } from '../winter';

/** With snow in the air the path tracer adds samples up to here, seconds after its picture is clean. From then on only the snow is drawn. */
const WINTER_SPP = 256;

/** Unmoved frames after which the real-time picture is clean enough to stay on the screen while the path tracer works. */
const SETTLED_FRAMES = 48;
/** And after which it does not get any cleaner: the mean goes over so many (STILL in temporal.wgsl). */
const CLEAN_FRAMES = 128;

/** Of the picture, from 0 to 1, from the top left corner. */
type Points = readonly (readonly [x: number, y: number])[];

export interface PageRenderer extends Renderer {
  /** The nearest surface of the car at each point, seen through its panes. Only where pictures at rest are path traced. */
  look?(points: Points, input: FrameInput): Promise<(PickResult | null)[]>;
  /** How far ahead the car is at each point of the last real-time frame. Cheap enough for every frame. Needs `lensReady`. */
  depths?(points: Points): Promise<Depths>;
  /** Whether a lens in the view shows. The first question starts the compiler, which works beside the page. */
  readonly lensReady?: boolean;
  /**
   * `frame` for the page: whoever looks at it must not notice which renderer draws. The real-time picture stays until the
   * path tracer has a cleaner one and then fades into it; what moves goes on from the picture on the screen.
   * `idle`: nothing is waiting on the graphics card. Samples take long, so they are drawn only then. False: nothing was drawn.
   */
  show(input: FrameInput, idle: boolean): boolean;
  /** The last `show` drew nothing because the picture on the screen is finished: nothing moves, and it does not get any better. */
  readonly rests: boolean;
  /** The next `show` draws, finished or not. */
  stir(): void;
  /** Takes over a better ray tree, a slice per frame; the picture stays the same. */
  improve(tree: BetterTree): void;
  /** No more of them come: gives back the room that was kept for them, over some frames; the picture stays the same. Missing
   *  where none was kept. */
  settle?(): void;
  /** Takes a build group that came later, over some frames; the picture stays the same. Missing where casings do not turn to glass. */
  extend?(group: GroupUpload): Promise<void>;
  /** The small renderer builds that by itself; resolves with the number of triangles. */
  bringInside?(): Promise<number>;
  /** Gets ready what `view.winter` shows, which is not there before this resolves. */
  prepareWinter(progress?: (share: number) => void): Promise<void>;
  /** Only the snow of winter moves, over a finished picture: some 30 of them a second are enough. */
  readonly drifts?: boolean;
  /** Whether some of them are still on their way to the graphics card, or the room for them on its way back. */
  readonly improving: boolean;
  /** From the next frame on. The picture goes over without a break. */
  setQuality(quality: Quality): void;
  /** Whether the last frame was a real-time one. */
  readonly live: boolean;
  /** Whether the shade of the last frame's pose is still being worked out. */
  readonly baking: boolean;
}

/** A traced picture through a lens is gone so long after something has moved. */
const LEAVES_S = 0.2;

export const createRenderer = async (...[canvas, geometry, card]: Parameters<CreateRenderer>): Promise<PageRenderer> => {
  const gpu = await card;
  const { device, adapter } = gpu;
  const compileRest = compileInTurns(device, (label) => gpu.onCompiled(label));
  const scene = await Scene.create(gpu, geometry);
  // Not in one breath: Chrome's graphics process reads all these shaders before it brings the next picture to the screen.
  const first = Realtime.create(gpu, scene);
  await pause();
  const rest = [Temporal.create(gpu, scene), Presenter.create(gpu, scene, canvas), Effects.create(gpu, scene)] as const;
  await pause();
  const pathTracer = PathTracer.create(gpu, scene);
  await pause();
  const [overlay, picker, layover] = [Overlay.create(gpu, scene), Picker.create(gpu, scene), Layover.create(gpu, scene)];
  const [realtime, temporal, presenter, effects] = await Promise.all([first, ...rest]);
  compileRest();
  const complete = Promise.all([pathTracer.pipelines, layover.pipelines, overlay.pipelines, picker.pipeline, realtime.casings, realtime.whole, realtime.dissolve].map((p) => p.ready)).then(() => undefined);
  complete.catch((error: unknown) => console.error(error));
  await scene.loaded;
  const timer = new FrameTimer(gpu);
  const takeover = new Takeover();
  // For benchmark and check scripts; the contract's stats() stays minimal.
  Object.assign(globalThis, {
    __svjTimer: { reset: () => timer.reset(), averages: () => timer.averages(), memory: () => gpu.bufferBytes, pick: async (x: number, y: number) => (await picker.pick([[x, y]]))[0], look: (points: [number, number][]) => picker.pick(points, true),
      cull: (on: boolean) => { realtime.culls = on; }, stage: () => takeover.stage, settle: () => scene.trees.settle(), pixels: () => presenter.readPixels() },
  });

  /** The frame as far as its pipelines are there yet: real time until the path tracer is. */
  const possible = (input: FrameInput): FrameInput => ({
    ...input,
    mode: pathTracer.pipelines.value && quality.stills ? input.mode : 'realtime',
  });

  let size = { width: 0, height: 0 };
  let quality = HIGH_QUALITY;
  /** Of the real-time frames, which `temporal` brings to the size of the screen. */
  const inner = () => ({ width: Math.ceil(size.width * quality.scale), height: Math.ceil(size.height * quality.scale) });
  let drawn = inner();
  /** The next frame is the first one of another quality. */
  let restyled = false;
  const fitInner = () => {
    const wanted = inner();
    if (wanted.width === drawn.width && wanted.height === drawn.height) return;
    drawn = wanted;
    realtime.resize(drawn.width, drawn.height);
  };
  const coarser = (camera: CameraFrame): CameraFrame => ({ ...camera, pixelAngle: camera.pixelAngle * (size.height / drawn.height) });
  const bokeh = new Bokeh(gpu);
  const wheelBlur = new WheelBlur(gpu);
  const turnsBelow = (encoder: GPUCommandEncoder, input: FrameInput, camera: CameraFrame): Mirrored => (picture, depth, width, height) =>
    wheelBlur.draw('floor', encoder, timer, picture, depth, camera, input, width, height);
  const accumulated = new Watch();
  const shown = new Watch();
  /** What lies over the picture and changes without it. */
  let marks = '';
  let [rests, drifts] = [false, false];
  let stirred = false;
  /** The real-time picture on the screen while the path tracer takes over. */
  let held: { now: RealtimeFrame; blended: GPUTextureView; camera: CameraFrame; size: typeof drawn; jitter: Shift['jitter'] } | null = null;
  /** The camera of a traced picture seen through a lens, and how much of that still shows after something moved. It cannot go
   * into the history, which is sharp: it would be blurred once more. */
  let soft: { camera: CameraFrame; share: number } | null = null;
  /** What the path tracer has been working on. */
  let tracing: { camera: CameraFrame; lens: boolean } | null = null;
  const farewell = new Farewell();
  /** Floor of the last frame, and where everything stood in it. New paint comes over the body by itself. */
  let look = '';
  let place = '';
  let { shadows } = scene;

  let lastTime = 0;
  const sinceLast = (timeS: number) => {
    const dt = Math.min(0.1, Math.max(0, timeS - lastTime));
    lastTime = timeS;
    return dt;
  };
  const submit = (encoder: GPUCommandEncoder) => {
    const readBack = timer.resolve(encoder);
    device.queue.submit([encoder.finish()]);
    readBack();
  };

  /** The picture as the lens of the view shows it: the same one when there is none. */
  const throughLens = (encoder: GPUCommandEncoder, input: FrameInput, camera: CameraFrame, now: RealtimeFrame, sharp: GPUTextureView): GPUTextureView => {
    if ((input.view.lens || soft) && bokeh.ready) return bokeh.draw(encoder, timer, sharp, now, camera, openingOf(input.view.lens, camera), soft && { ...soft, picture: pathTracer.output });
    bokeh.forget();
    return sharp;
  };

  let winter: Winter | null = null;
  let winterComes: Promise<void> | undefined;
  /** What `view.winter` adds, over everything that frames remember. `under`: size and shift of `now`. */
  const wintry = (encoder: GPUCommandEncoder, input: FrameInput, camera: CameraFrame, now: RealtimeFrame, under: typeof drawn, jitter: Shift['jitter'], hdr: GPUTextureView): GPUTextureView =>
    (winter && input.view.winter ? winter.draw(encoder, timer, input, input.view.winter, camera, { pictures: [now.ids, now.depth, now.mirrorDistance], ...under, jitter, coarse: quality.scale < 1 }, hdr, size.width, size.height) : hdr);
  let flurry = '';
  /** The finished picture once more, with the snow of this moment. */
  const drawOver = (input: FrameInput, camera: CameraFrame) => {
    const { now, blended, size: under, jitter } = held!;
    const traced = takeover.stage === 'traced';
    timer.begin();
    const encoder = device.createCommandEncoder();
    const hdr = wintry(encoder, input, camera, now, under, jitter, traced ? pathTracer.output : blended);
    presenter.draw(encoder, timer, { hdr, glass: null }, overlay.draw(encoder, timer, input.view), effects.draw(encoder, timer, input, camera, traced ? null : now, traced ? 1 : 0, now.depth));
    submit(encoder);
  };

  /** A real-time frame blended with the ones before it. */
  const drawLive = (asked: FrameInput, camera: CameraFrame, leaving: number, prepare: (encoder: GPUCommandEncoder) => void) => {
    const input = wheelBlur.placed(asked);
    scene.flames = effects.update(input);
    effects.resize(drawn.width, drawn.height);
    const shift = temporal.begin(input, camera, quality.scale < 1);
    scene.update(input, coarser(camera), drawn.width, drawn.height, false, shift);
    timer.begin();
    scene.screens.draw(timer, input.live, camera);
    const encoder = device.createCommandEncoder();
    prepare(encoder);
    const now = realtime.frame(encoder, timer, input.view.body?.inside ?? 0, temporal.steady, turnsBelow(encoder, input, camera));
    const picture = temporal.blend(encoder, timer, now, size.width, size.height);
    wheelBlur.draw('screen', encoder, timer, picture.hdr, now.depth, camera, input, size.width, size.height);
    const hdr = throughLens(encoder, input, camera, now, picture.hdr);
    layover.leave(encoder, timer, hdr, leaving);
    presenter.draw(encoder, timer, { ...picture, hdr: wintry(encoder, input, camera, now, drawn, shift.jitter, hdr) }, overlay.draw(encoder, timer, input.view), effects.draw(encoder, timer, input, camera, now));
    submit(encoder);
    held = { now, blended: hdr, camera, size: drawn, jitter: shift.jitter };
  };

  /** A frame in which nothing moved: the held picture, the traced one, or something between. */
  const drawStill = (input: FrameInput, camera: CameraFrame, sample: boolean) => {
    const before = takeover.stage;
    takeover.advance(input.timeS, pathTracer.spp, input.camera.eye);
    const { stage, share } = takeover;
    scene.flames = effects.update(input);
    effects.resize(size.width, size.height);
    scene.update(input, camera, size.width, size.height, true);
    timer.begin();
    scene.screens.draw(timer, input.live, camera);
    const encoder = device.createCommandEncoder();
    // While snow falls over it, a piece of a sample at a time: a whole one takes as long as several pictures.
    const sampled = sample && stage !== 'fading' && pathTracer.trace(timer, openingOf(input.view.lens, camera), input.view.winter !== undefined);
    // Nobody sees the samples of the gathering one by one.
    if (stage !== 'gathering' && (sampled || before !== stage)) pathTracer.denoise(encoder, timer, true);
    const hdr = stage === 'traced' ? pathTracer.output
      : share > 0 ? layover.mix(encoder, timer, held!.blended, pathTracer.output, share, size.width, size.height) : held!.blended;
    presenter.draw(encoder, timer, { hdr: held ? wintry(encoder, input, camera, held.now, held.size, held.jitter, hdr) : hdr, glass: null }, overlay.draw(encoder, timer, input.view), effects.draw(encoder, timer, input, camera, stage === 'traced' ? null : held!.now, share, held!.now.depth));
    submit(encoder);
  };

  const rays = (points: Points, solid: boolean, input: FrameInput): Promise<(PickResult | null)[]> => {
    if (size.width === 0) return Promise.resolve(points.map(() => null));
    scene.update(input, cameraFrame(input.camera, size.width, size.height), size.width, size.height, true);
    return picker.pick(points, solid);
  };

  const renderer: PageRenderer = {
    adapterDescription: `${adapter.info.vendor} ${adapter.info.architecture} ${adapter.info.description}`.trim(),
    resize(width, height) {
      size = { width, height };
      pathTracer.resize(width, height);
      fitInner();
      temporal.resize();
      bokeh.resize(width, height);
      winter?.resize();
      layover.resize();
      takeover.interrupt();
      soft = null;
      held = null;
      overlay.resize(width, height);
      presenter.resize(width, height);
    },
    show(asked, idle) {
      const input = possible(asked);
      const changed = shown.changed(input) || restyled;
      restyled = false;
      const beauty = input.view.aov === 'beauty' || input.view.aov === 'clay';
      if (!beauty) {
        takeover.interrupt();
        if (input.mode === 'pathtrace' && !idle) return false;
        renderer.frame(input);
        return true;
      }
      const dt = sinceLast(input.timeS);
      if (scene.shares.update(input.pose, input.view, dt)) temporal.restyle();
      const lastMarks = marks;
      marks = JSON.stringify([input.view.airflow, input.view.highlightParts]);
      const lastFlurry = flurry;
      flurry = JSON.stringify(input.view.winter);
      const isFinished = takeover.stage === 'traced' ? pathTracer.isDone || (input.view.winter !== undefined && pathTracer.spp >= WINTER_SPP) : takeover.stage === 'live' && !quality.stills && temporal.still >= CLEAN_FRAMES;
      const isStill = isFinished && !changed && !stirred && marks === lastMarks && !input.view.airflow && !effects.stirring && !scene.shares.busy && !scene.trees.improving;
      drifts = isStill && flurry !== lastFlurry && held !== null;
      rests = isStill && !drifts;
      if (rests) return false;
      stirred = false;
      const camera = cameraFrame(input.camera, size.width, size.height);
      if (drifts) {
        drawOver(input, camera);
        return true;
      }
      if (takeover.stage === 'live' && held && !changed && input.mode === 'pathtrace' && layover.pipelines.value && temporal.still >= SETTLED_FRAMES && !effects.stirring) {
        takeover.gather();
        accumulated.changed(input);
        pathTracer.reset();
        tracing = { camera, lens: input.view.lens !== undefined };
      }
      if (takeover.stage === 'live' || changed) {
        const { share } = takeover;
        takeover.interrupt();
        const { history } = temporal;
        const [lastLook, lastPlace, lastShadows] = [look, place, shadows];
        look = JSON.stringify([input.view.floor, input.view.lamps]);
        place = JSON.stringify(input.camera);
        ({ shadows } = scene);
        // The other way round parts are on the move.
        const settles = lastShadows === 'rays' && shadows === 'baked';
        if (place !== lastPlace) farewell.end();
        const begins = layover.pipelines.value !== null && held !== null && (look !== lastLook || settles) && place === lastPlace;
        const before = held?.blended;
        if (begins) soft = null;
        else if (share > 0 && tracing?.lens) soft = { camera: tracing.camera, share };
        else if (soft) soft = soft.share > dt / LEAVES_S ? { ...soft, share: soft.share - dt / LEAVES_S } : null;
        const remembers = share > 0 && !begins && !soft;
        if (remembers) temporal.handOver(share);
        drawLive(input, camera, farewell.share(input.timeS, begins), (encoder) => {
          if (begins && before) layover.mix(encoder, timer, before, pathTracer.output, share, size.width, size.height);
          else if (remembers && history) layover.remember(encoder, timer, history, pathTracer.output, share);
        });
        return true;
      }
      const sample = input.mode === 'pathtrace' && takeover.stage !== 'fading';
      if (sample && !idle) return false;
      drawStill(input, camera, sample);
      return true;
    },
    frame(asked) {
      const wanted = possible(asked);
      const camera = cameraFrame(wanted.camera, size.width, size.height);
      const beauty = wanted.view.aov === 'beauty' || wanted.view.aov === 'clay';
      const blended = wanted.mode === 'realtime' && beauty;
      const input = blended ? wheelBlur.placed(wanted) : wanted;
      if (!blended) temporal.forget();
      if (input.mode === 'realtime') scene.shares.update(input.pose, input.view, 1 / 60);
      scene.flames = effects.update(input);
      // Winter lies over a traced picture too, and asks a real-time one what it shows.
      let under: RealtimeFrame | null = null;
      if (winter && input.view.winter && input.mode === 'pathtrace' && beauty) {
        scene.update(input, coarser(camera), drawn.width, drawn.height, false, NO_SHIFT);
        const before = device.createCommandEncoder();
        under = realtime.frame(before, timer, input.view.body?.inside ?? 0, null);
        device.queue.submit([before.finish()]);
      }
      const shift = blended ? temporal.begin(input, camera, quality.scale < 1) : NO_SHIFT;
      if (input.mode === 'pathtrace') scene.update(input, camera, size.width, size.height, true);
      else scene.update(input, coarser(camera), drawn.width, drawn.height, false, shift);
      if (input.mode === 'pathtrace') effects.resize(size.width, size.height); else effects.resize(drawn.width, drawn.height);
      timer.begin();
      scene.screens.draw(timer, input.live, camera);
      const encoder = device.createCommandEncoder();
      if (input.mode === 'pathtrace') {
        if (accumulated.changed(input)) pathTracer.reset();
        pathTracer.frame(encoder, timer, beauty, openingOf(input.view.lens, camera));
        presenter.draw(encoder, timer, { hdr: under ? wintry(encoder, input, camera, under, drawn, NO_SHIFT.jitter, pathTracer.output) : pathTracer.output, glass: null }, overlay.draw(encoder, timer, input.view), effects.draw(encoder, timer, input, camera, null));
      } else {
        const now = realtime.frame(encoder, timer, input.view.body?.inside ?? 0, blended ? temporal.steady : null, blended ? turnsBelow(encoder, input, camera) : null);
        let picture = blended ? temporal.blend(encoder, timer, now, size.width, size.height) : now;
        if (blended) wheelBlur.draw('screen', encoder, timer, picture.hdr, now.depth, camera, input, size.width, size.height);
        if (blended) picture = { ...picture, hdr: wintry(encoder, input, camera, now, drawn, shift.jitter, throughLens(encoder, input, camera, now, picture.hdr)) };
        presenter.draw(encoder, timer, picture, overlay.draw(encoder, timer, input.view), effects.draw(encoder, timer, input, camera, now));
      }
      submit(encoder);
    },
    complete,
    setQuality(next) {
      if (JSON.stringify(next) === JSON.stringify(quality)) return;
      quality = scene.quality = next;
      scene.shares.want(next.shadows === 'baked');
      realtime.setQuality(next);
      fitInner();
      temporal.restyle();
      restyled = true;
    },
    get rests() { return rests; },
    get drifts() { return drifts; },
    stir() { stirred = true; },
    get baking() { return scene.shares.busy; },
    get live() { return takeover.stage === 'live'; },
    improve: (tree) => scene.trees.improve(tree),
    settle: () => scene.trees.settle(),
    extend: (group) => scene.extend(group),
    prepareWinter: (progress = () => {}) => winterComes ??= import('../winter').then(async (module) => { winter = await module.Winter.create(gpu, { code: module.winterCode, format: 'rgba16float', scene, pictures: ['textureUintMs', 'depthMs', 'textureUnfilterable'], corners: { entry: 'scan', count: scene.vertexCount } }, progress); })
      .catch((error: unknown) => { winterComes = undefined; throw error; }),
    get improving() { return scene.trees.improving; },
    restart: () => temporal.forget(),
    finished: () => device.queue.onSubmittedWorkDone().then(() => undefined),
    readPixels: () => presenter.readPixels(),
    pick: async (x, y, input) => (await rays([[x, y]], false, input))[0],
    look: (points, input) => rays(points, true, input),
    async depths(points) {
      // Another resolution throws the last frame away.
      if (held?.size !== drawn || !bokeh.ready) return { aheads: points.map(() => 0), camera: null };
      const { camera, now } = held;
      return { aheads: await bokeh.sound(now.depth, camera, points), camera };
    },
    get lensReady() { return pathTracer.pipelines.value !== null && bokeh.ready && pathTracer.lensReady; },
    stats: () => ({ gpuMs: timer.gpuMs, passes: timer.passes, allocatedBytes: gpu.allocatedBytes, spp: pathTracer.spp }),
  };
  return renderer;
};
