// Thin shell: loads wasm, wires the modules together, runs the frame loop.
// URL: ?scene=rig shows the G4 test rig; ?groups=wheels,brakes loads only those groups;
// ?view=engine&paint=viola&winter=1 opens it in a state (interaction/link.ts);
// ?harness=1 stops the loop so window.__svj drives every frame; with &stored it may use the geometry kept by an earlier visit,
// with &plain not its better ray trees; ?renderer=small or big instead of the one the device would get;
// ?prepare=1 only computes and stores the geometry and never touches the GPU.
import { createAudio } from './audio';
import { Brakes, WARM_K } from './brakes';
import { Cooling } from './cooling';
import { Exhaust } from './exhaust';
import { OrbitCamera } from './camera';
import type { App, FrameInput, RenderMode, ViewSettings } from './contracts';
import { depart, hallFor } from './departure';
import { setupOf } from './gpu/lights';
import { SlowMotion } from './slow';
import { ControlField, BuildGroup, PartId, SnapshotField, type BuildGroupName } from './generated/abi';
import { Pace } from './geometry/improve';
import { buildGeometry, geometryFinished, INSIDE, type BuiltScene } from './geometry/store';
import { createRenderer, type PageRenderer } from './gpu';
import { askForCard, Gpu } from './gpu/device';
import { installHarness } from './harness';
import { Inside } from './inside';
import { createInteraction } from './interaction';
import { controlsOf } from './interaction/controls';
import { Focus } from './interaction/focus';
import { askedBy, goTo } from './interaction/link';
import { Dawn } from './interaction/dawn';
import { CLOSE, fromLines, fromTheDark, playArrival, ROOMY, seenBefore, type Arriving } from './interaction/arrival';
import { rememberedLight } from './interaction/relight';
import { modeFor, Picture, type Finished } from './picture';
import { Rest, STIRRERS } from './picture/rest';
import { BIG } from './picture/levels';
import { ENTRANCE, placeOf, type Place } from './picture/place';
import { LIGHT, SMALL, SMALL_COMPUTER } from './picture/small';
import { createPoseSolver } from './pose';
import { ABSENT, looked, Losses, orNone, unlessLost } from './lost';
import { chooseRenderer, metBefore, SMALL_GROUPS } from './small/choose';
import type { SmallMesh } from './small/thin';
import { SharedState } from './shared';
import { Turning } from './turning';
import { createUi } from './ui';
import { openGate } from './ui/gate';
import { covered } from './ui/start';
import { showFailure, showLoading, showStopped } from './ui/loading';
import { Lacking, lackOf } from './needs';
import { createProgress } from './ui/progress';
import { KEPT_MS, Way } from './ui/way';

/** The path tracer starts, unseen at first, once nothing has moved for this long and the picture has settled. */
const STILL_MS = 150;
/** Smaller pose changes (10 µm) do not count: the body sways on invisibly for 20 s after the engine stops. */
const STILL_POSE = 1e-5;
/** Unfinished frames on the graphics card. More would pile up when it is slower than the screen, and everything on it,
 *  needles and hover rays included, would come that much later. */
const FRAMES_QUEUED = 2;
/** The camera counts as moving for this long after it did. */
const MOVING_MS = 100;
/** What the page says when it had to start the picture anew. */
const BACK = 'The graphics card stopped for a moment. The car is drawn anew, a step lower in picture quality.';
/** While the car is still being built its light changes so slowly that no more pictures a second are needed. */
const DARK_MS = 1000 / 31;
/** Nor where only snow moves over a finished picture. */
const DRIFTS_MS = 1000 / 31;
/** While the page sleeps, the pedal still shows how the discs cool: by 10 degrees in 10 s at the fastest. */
const GLANCES_MS = 2000;

const el = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

/** A browser that blocks storage refuses even to be asked. */
const store = (kind: () => Storage) => { try { return kind(); } catch { return null; } };

async function main() {
  const query = new URLSearchParams(location.search);
  const prepare = query.has('prepare');
  const lack = prepare ? null : lackOf(globalThis);
  if (lack) throw new Lacking(lack);
  const harness = query.has('harness');
  const shared = new SharedState();
  const audio = createAudio(shared.buffer);
  // Meanwhile, for both renderers need it.
  const response = fetch('/wasm/svj_wasm.wasm');
  const kept = harness || prepare ? null : store(() => localStorage);
  const touched = !matchMedia('(any-pointer: fine)').matches;
  // Nobody is asked to tap and then turned away: on the first visit of a phone its graphics card answers before the start screen comes.
  const met = !harness && !prepare && touched && !metBefore(kept) ? await askForCard() : undefined;
  if (met === null) throw new Lacking('card');
  // Before anything that takes time: it may be tapped at once.
  const returning = seenBefore();
  const { gate = null, isDark = false } = (harness || prepare ? null : openGate(audio, el('ui'))) ?? {};
  /** The light of the start screen, behind which the car stands from its first pieces on. */
  const dawn = isDark ? new Dawn() : null;
  const bytes = response.then((r) => r.clone().arrayBuffer());
  const module = WebAssembly.compileStreaming(response);
  /** With a card of its own: one gives only one device. */
  const test = async () => {
    const [{ probe }, card] = await Promise.all([import('./small/probe'), askForCard()]);
    return probe(card!);
  };
  const chosen = prepare ? null : await chooseRenderer(query, {
    ask: met ? () => Promise.resolve(met) : askForCard, test: harness ? null : test, store: kept, touched, mode: modeFor(query), build: import.meta.url, restart: () => location.reload(),
  });
  const isSmall = chosen !== null && chosen.small;
  const allGroups = isSmall ? SMALL_GROUPS : Object.keys(BuildGroup) as BuildGroupName[];
  const groups = query.get('scene') === 'rig'
    ? (['test_rig'] as BuildGroupName[])
    : query.has('groups')
      ? (query.get('groups')!.split(',') as BuildGroupName[])
      : allGroups.filter((g) => g !== 'test_rig' && g !== INSIDE);

  const keptMs = isSmall ? KEPT_MS.small : KEPT_MS.big;
  const framing = gate ? CLOSE : ROOMY;
  // Who is asked in gets the line from the gate.
  const progress = harness || prepare || gate ? null : createProgress(null);
  const loading = harness || prepare || dawn ? null : showLoading(el('ui'), {
    progress, framing, small: isSmall, returning: returning ? keptMs : null, lines: true,
  });
  let arriving: Arriving | null = null;
  const way = harness || prepare ? null : new Way(isSmall ? (dawn ? 'dark' : 'small') : groups, returning, (at) => {
    (gate ?? progress)!.loaded(at);
    dawn?.reached(at);
  });
  setTimeout(() => way?.late(), keptMs);
  if (!loading) document.getElementById('first')?.remove();
  /** That of the start screen is; at once where there is none. */
  const lightIsUp = dawn ? dawn.up : Promise.resolve();
  /** The closed car is there, all of it: what the start screen waits for. */
  const whole = Promise.withResolvers<void>();
  const solver = module.then(createPoseSolver);
  const canvas = el<HTMLCanvasElement>('view');
  const light = harness ? 'blades' : rememberedLight();
  let missing = groups.length;
  const heard = way && {
    pieces: (count: number) => way.pieces(count),
    came: (name: string) => way.came(name),
    piece: ({ places, indices }: SmallMesh) => loading?.pieceBuilt({ vertices: places, indices }),
    early: dawn !== null,
    lit: (which: 'few' | 'all') => {
      dawn?.lit(which);
      way.came('first light');
    },
    // Nor do the mechanics hold up the light, or whoever is waiting for it.
    quiet: async () => {
      await lightIsUp;
      await arriving?.quiet();
    },
  };
  const smallOne = isSmall ? import('./small') : null;
  const poses = smallOne && Promise.all([smallOne, solver]).then(([{ restAndOpen }, solve]) => restAndOpen(solve, shared.refresh()));
  const small = smallOne?.then(({ createSmall }) => createSmall(canvas, gpu!, module, !harness || query.has('stored') ? bytes : null, poses!, light, harness, heard, whole.resolve)) ?? null;
  // Captures compute unless tools/capture.py asks for the stored geometry.
  const whole3d = small ? null : buildGeometry(module, bytes, groups, {
    cached: !harness || query.has('stored'),
    plainTrees: query.has('plain'),
    onGroupBuilt: (name, group, along) => {
      loading?.groupBuilt(name, group, along, --missing);
      way?.came(name);
    },
    onStage: way ? (stage) => { loading?.stageBuilt(stage); way.came(stage.stage); } : undefined,
  });
  const geometry = small ? small.then((s) => s.scene) : whole3d!;

  // Now that the workers are on their way.
  const gpu = chosen && Gpu.create(chosen.card(), !isSmall);
  // Early, while there is nothing to click yet. A failure shows when the sound is asked for, which also tries again.
  // It may stop the page for a moment, so on a first visit the lines begin before; on a repeat visit the car is there too soon.
  // Not before the graphics card has answered: until then the browser stops the page for 0.1 s to load any sound.
  if (!harness && !prepare) void (returning ? gpu : loading?.seen ?? whole.promise)?.then(() => audio.prepare()).catch(() => {});
  void gpu?.then((card) => { card.onCompiled = (label) => way?.came(label); }, () => { /* told where it is awaited */ });
  const losses = new Losses(store(() => sessionStorage));
  /** The graphics card has stopped for good, or once too often. */
  let isOver = false;
  let atEnd = () => {};
  const giveUp = () => {
    isOver = true;
    atEnd();
    void audio.pause();
    el('view').classList.add('away');
    showStopped(el('fatal'), el('ui'));
  };
  /** Once the page stands: draws on with another renderer. Before that there is nothing to be kept, and it starts from the beginning. */
  let drawOn: (() => Promise<void>) | null = null;
  const mind = (card: Promise<Gpu>): void => {
    void card.then(({ lost }) => lost).then(async () => {
      await looked(document);
      if (!losses.another()) giveUp();
      else if (drawOn) await drawOn();
      else if (!losses.reload(location)) giveUp();
    }).catch((error: unknown) => {
      // The first time it is told where it is awaited.
      if (!drawOn) return;
      console.error(error);
      giveUp();
    });
  };
  if (gpu && !harness) mind(gpu);

  if (prepare) {
    await (await whole3d!).improve(new Pace().late, () => {});
    Object.assign(globalThis, { __svjPrepared: await geometryFinished() });
    return;
  }

  const [built, first, solvePose] = await unlessLost(Promise.all([geometry, small ? small.then((s) => s.renderer) : createRenderer(canvas, geometry as Promise<BuiltScene>, gpu!), solver]), gpu!);
  const { ranges, vertexCount, triangleCount, improvable, improve } = built;
  let renderer: PageRenderer = first;
  const view: ViewSettings = { paint: 'verde_ermes', floor: 'gloss_black_epoxy', light, aov: 'beauty', headlights: 0, dust: 0.375, airflow: false, highlightParts: [] };
  const frameCallbacks: ((dt: number) => void)[] = [];
  const readyCallbacks: ((frame: FrameInput) => void)[] = [];
  let viewChanged = 0;
  let [last, lastTick] = [0, 0];
  /** The loop stops when there is nothing left to draw. Everything that may change something wakes it. */
  const rest = new Rest(() => {
    // As if one frame ago: without any time in it the first picture would be the old one.
    last = lastTick = performance.now() - 1000 / 60;
    requestAnimationFrame(loop);
  });
  // Captures, benches and critics see one quality whatever this browser or machine is set to: the harness hands it over.
  const picture = harness || !chosen ? undefined
    : new Picture({ card: renderer.adapterDescription, pixels: 1920 * 1080, build: `${import.meta.url} ${isSmall ? 'small' : 'big'}` }, improvable, (quality) => renderer.setQuality(quality), query,
      !isSmall ? BIG : touched ? SMALL : chosen.light ? LIGHT : SMALL_COMPUTER, isSmall ? null : await chosen.tested());
  let mode = picture?.settings.mode;
  picture?.onChange(() => {
    if (picture.settings.mode === mode) return;
    mode = picture.settings.mode;
    // An address that asks for a level would win over the one that was just chosen.
    const next = new URL(location.href);
    next.searchParams.delete('picture');
    if (modeFor(next.searchParams) !== mode || !chosen!.leaves(mode)) return;
    history.replaceState(null, '', next);
    location.reload();
  });
  if (losses.count > 0) picture?.lower();

  const fit = () => {
    const width = Math.max(1, Math.round(canvas.clientWidth * devicePixelRatio));
    const height = Math.max(1, Math.round(canvas.clientHeight * devicePixelRatio));
    if (canvas.width === width && canvas.height === height) return;
    canvas.width = width;
    canvas.height = height;
    picture?.resized(width * height);
    renderer.resize(width, height);
  };

  const slowMotion = new SlowMotion();
  const brakes = new Brakes();
  const cooling = new Cooling();
  const exhaust = new Exhaust();
  const wheels = new Turning();
  const inside = new Inside(groups.includes('cutaway') ? whole3d : null, () => renderer);
  const buildInput = (mode: RenderMode, dt: number, timeS: number): FrameInput => {
    const cam = app.camera.update(dt);
    cam.eye.forEach((v, i) => shared.setControl('listener_pos', v, i));
    const d = cam.target.map((v, i) => v - cam.eye[i]);
    const len = Math.hypot(...d);
    d.forEach((v, i) => shared.setControl('listener_forward', v / len, i));
    shared.setControl('xray', view.body?.inside ?? 0);
    const state = shared.refresh();
    // Captures say themselves how warm brakes, engine and exhaust are.
    if (!harness) {
      brakes.update(shared, timeS);
      cooling.update(shared, timeS);
      exhaust.update(shared, timeS);
    }
    slowMotion.apply(state, dt);
    const turning = wheels.read([...new Float32Array(state.buffer, SnapshotField.wheel_angle.at * 4, SnapshotField.wheel_angle.n)], dt);
    // While a hot engine gets less than the foot asks for, the pedal in the car still stands where the foot is.
    if (cooling.power < 1) new Float32Array(state.buffer)[ControlField.throttle.at] = controlsOf(app).driver.throttle;
    const pose = solvePose(state, slowMotion.shift);
    const presence = depart(pose, view.body);
    // A lamp goes out before it leaves.
    const lit = (part: number) => (presence ? Math.max(0, presence.parts[part] * 2 - 1) : 1);
    return {
      mode,
      camera: cam,
      pose,
      turning,
      view: presence ? { ...view, hall: hallFor(view.hall, view.body, setupOf(view).bare), headlights: view.headlights * lit(PartId.LampStatic) } : view,
      presence,
      live: {
        rpm: shared.snapshot('rpm'),
        throttle: shared.snapshot('throttle_effective'),
        gear: shared.snapshot('gear'),
        speedKmh: shared.snapshot('road_speed_kmh'),
        exhaustTempK: shared.snapshot('exhaust_temp'),
        overrunFlash: shared.snapshot('overrun_flash'),
        driveMode: shared.getControl('drive_mode'),
        engineRunning: shared.snapshot('engine_state') > 0,
        cabinLight: shared.getControl('cabin_light') * lit(PartId.InteriorStatic),
        discsK: brakes.kelvin,
        exhaustK: exhaust.kelvin,
        brake: shared.getControl('brake'),
        heat: cooling.heat,
      },
      timeS,
    };
  };

  const focus = first.look && first.depths && picture ? new Focus({
    look: (points) => renderer.complete.then(() => orNone(renderer.look!(points, buildInput('realtime', 0, performance.now() / 1000)), points.map(() => null))),
    depths: (points) => orNone(renderer.depths!(points), { aheads: points.map(() => 0), camera: null }),
  }) : undefined;

  const app: App = {
    canvas,
    shared,
    audio,
    picture,
    focus,
    camera: new OrbitCamera(canvas),
    view,
    setView(patch) {
      Object.assign(view, patch);
      viewChanged = performance.now();
      rest.wake();
    },
    inspect: false,
    pick: (x, y) => orNone(renderer.pick(x, y, buildInput('realtime', 0, performance.now() / 1000)), null),
    ranges,
    slowMotion,
    brakes,
    cooling,
    exhaust,
    isBig: !isSmall,
    seesInside: !isSmall || !touched,
    // Of the small car there may be more later.
    get triangles() { return { car: built.triangleCount, inside: inside.triangles }; },
    inside,
    prepareWinter: (progress) => renderer.prepareWinter(progress),
    onFrame: (callback) => frameCallbacks.push(callback),
    onFrameReady: (callback) => readyCallbacks.push(callback),
  };
  createInteraction(app);
  const ui = createUi(app, el('ui'));
  atEnd = () => {
    picture?.rememberStep();
    controlsOf(app).ended = true;
  };
  fit();

  if (harness) {
    await renderer.complete;
    ui.setVisible(false);
    installHarness({ app, renderer, geometry: { vertexCount, triangleCount, parts: ranges.length }, improve, buildInput, fit });
    return;
  }

  const plain = matchMedia('(prefers-reduced-motion: reduce)');
  if (gate) {
    // Should the rest of the car never come, the page goes on with what is there.
    if (isSmall) renderer.complete.then(whole.resolve, whole.resolve);
    else whole.resolve();
    gate.onClosed = () => controlsOf(app).letGo();
    void whole.promise.then(() => {
      loading?.whole();
      dawn?.lit('all');
      dawn?.whole();
      if (!dawn) gate.ready();
    });
    if (dawn) {
      const asked = lightIsUp.then(() => {
        // For check scripts.
        performance.mark('open');
        gate.ready();
        return gate.opened();
      }).then(() => (plain.matches ? covered() : undefined));
      arriving = playArrival(app, el('ui'), { finish() {} }, fromTheDark(dawn), asked);
    } else await gate.opened();
  }
  progress?.ready();
  // The visitor is in: whatever greets them begins here, and only here.
  if (loading) arriving = playArrival(app, el('ui'), loading, fromLines(returning, framing));

  // The workers for this get going once nobody waits for a shader or a file any more and the entrance is over.
  const pace = new Pace();
  let isImproving = true;
  const arrived = new Promise<void>((resolve) => { app.onFrame(() => { if (!view.hall) resolve(); }); });
  Promise.all([renderer.complete, arrived]).then(() => improve(pace.late, (tree) => renderer.improve(tree))).then(() => {
    isImproving = false;
    renderer.settle?.();
    picture!.improved();
  }).catch((error: unknown) => console.error(error));

  last = lastTick = performance.now();
  const asked = askedBy(query);
  void arrived.then(() => goTo(controlsOf(app), asked, renderer.complete));
  if (asked.winter) void Promise.all([arrived, renderer.complete]).then(() => controlsOf(app).setWinter(true, true));
  let previousPose = new Float32Array(0);
  let poseMoved = 0;
  let queued = 0;
  /** When the graphics card was done with the last frame, and whether that was a real-time one. */
  let finished = { at: 0, live: false };
  let complete = false;
  /** For check scripts that time pictures at rest. */
  const isRestless = query.get('rest') === 'off';
  // For check scripts.
  Object.assign(globalThis, { __svjPicture: picture, __svjFocus: focus });
  const awaitComplete = (one: PageRenderer) => one.complete.then(() => { complete = renderer === one; }, () => { /* reported by the renderer */ });
  void awaitComplete(renderer);
  /** Nothing has been drawn yet since the graphics card has stopped. */
  let isAway = false;
  void arrived.then(() => {
    if (losses.count > 0) controlsOf(app).say(BACK);
    drawOn = async () => {
      // The old one goes first, or the card would have to hold both.
      renderer = ABSENT;
      [queued, complete, isAway] = [0, false, true];
      rest.wake();
      canvas.classList.add('away');
      controlsOf(app).say(BACK, Infinity);
      const next = Gpu.create(askForCard(), !isSmall);
      mind(next);
      const anew = smallOne ? null : buildGeometry(module, bytes, groups, { cached: true, plainTrees: query.has('plain') });
      const drawnAnew = await unlessLost(smallOne
        ? smallOne.then(({ createSmall }) => createSmall(canvas, next, module, bytes, poses!, view.light, true, null, () => {})).then((s) => s.renderer)
        : createRenderer(canvas, anew!, next), next);
      // Somebody may be looking inside.
      await unlessLost(inside.restart(anew, drawnAnew), next);
      if (view.winter) await unlessLost(drawnAnew.prepareWinter(), next);
      else controlsOf(app).forgetWinter();
      renderer = drawnAnew;
      if (!isImproving) renderer.settle?.();
      picture!.lower();
      renderer.resize(canvas.width, canvas.height);
      void awaitComplete(renderer);
      controlsOf(app).say(BACK);
    };
  });
  /** What the card spent on a frame, by its own clock if it has one. */
  const account = (sent: number, live: boolean, seen: Pick<Finished, 'place' | 'moving' | 'led' | 'passing'>) => {
    const at = performance.now();
    const { gpuMs, passes } = renderer.stats();
    // The clock of a frame is read a little after its end: the first one after a rest would tell of the path tracer.
    if (live && finished.live) {
      picture!.finished({
        ms: gpuMs ?? at - Math.max(sent, finished.at),
        passes,
        between: at - finished.at,
        // Without that clock everything else the computer does is in it. On the start screen hardly anything is drawn yet.
        counts: !(dawn && gate!.closed) && !renderer.improving && !renderer.baking && (gpuMs !== null || complete),
        ...seen,
      }, at);
    }
    finished = { at, live };
  };
  let place: Place = ENTRANCE;
  /** What Auto is to know of the frame that is being drawn. */
  const seenBy = ({ camera }: FrameInput, now: number) => {
    const { gliding, lastMoved, destination } = app.camera;
    const { director, openings } = controlsOf(app);
    const walks = !director.inOrbit && !director.inside;
    // Whoever is on a way of the page is already where it ends: what lies between is over too soon.
    const at = view.hall || (walks && !director.seated) ? null : director.seated ? 'seat' : placeOf(place, gliding ? destination : camera, view.body, openings.isOpen('deck'));
    place = at ?? place;
    const led = gliding || walks;
    return { place: at, moving: now - lastMoved < MOVING_MS, led, passing: led || view.relight !== undefined || at === null };
  };
  const loop = (now: number) => {
    if (isOver) return;
    // Under the start screen nothing is drawn.
    if (gate?.closed && !gate.live) {
      void gate.opened().then(() => {
        last = lastTick = performance.now();
        requestAnimationFrame(loop);
      });
      return;
    }
    // Nor behind one that lets the car through, once that is as clean as it gets.
    if (arriving?.rests) {
      last = lastTick = now;
      requestAnimationFrame(loop);
      return;
    }
    pace.frame(now - lastTick);
    lastTick = now;
    if (dawn && gate!.closed && now - last < DARK_MS) {
      requestAnimationFrame(loop);
      return;
    }
    if (renderer.drifts && now - last < DRIFTS_MS) {
      requestAnimationFrame(loop);
      return;
    }
    const due = picture!.pacer.refresh(now);
    // Pictures at rest are not held back: they only get cleaner.
    if (queued >= FRAMES_QUEUED || (!due && renderer.live)) {
      requestAnimationFrame(loop);
      return;
    }
    const dt = Math.min(0.1, (now - last) / 1000);
    last = now;
    fit();
    for (const callback of frameCallbacks) callback(dt);
    const input = buildInput('realtime', dt, now / 1000);
    if (previousPose.length !== input.pose.length || input.pose.some((v, i) => Math.abs(v - previousPose[i]) > STILL_POSE)) {
      previousPose = input.pose.slice();
      poseMoved = now;
    }
    // The path tracer restarts on any changed bit, so it gets the held pose.
    input.pose = previousPose;
    // Nor does it begin while somebody waits for the inside of the engine: its long samples would hold up what is on its way.
    if (now - Math.max(app.camera.lastMoved, viewChanged, poseMoved) > STILL_MS && !controlsOf(app).awaitsInside) input.mode = 'pathtrace';
    for (const callback of readyCallbacks) callback(input);
    if (focus) {
      const on = picture!.stills && picture!.settings.lensBlur && view.hall === undefined && complete && renderer.lensReady === true;
      focus.update({ on, camera: input.camera, aspect: canvas.width / canvas.height, dt, moved: Math.max(app.camera.lastMoved, poseMoved), plain: plain.matches, hold: controlsOf(app).shiftLens });
      input.view = { ...input.view, lens: focus.lens };
    }
    // One sample at a time: hover and click rays wait behind queued ones, and a sample takes 80 to 360 ms.
    if (isRestless) renderer.stir();
    if (renderer.show(input, queued === 0)) {
      queued++;
      picture!.pacer.done(now);
      const drew = renderer;
      const { live } = drew;
      if (isAway) canvas.classList.remove('away');
      isAway = false;
      const sent = performance.now();
      const seen = seenBy(input, now);
      void orNone(drew.finished(), undefined).then(() => {
        // The one before was never done with its last ones.
        if (drew !== renderer) return;
        queued--;
        account(sent, live, seen);
      });
    }
    // While better ray trees are on their way it goes on: they come between two pictures.
    if (!rest.after(now, renderer.rests && complete && !isImproving)) requestAnimationFrame(loop);
    else if (controlsOf(app).lift.up && brakes.hottest > WARM_K) setTimeout(() => rest.glance(), GLANCES_MS);
  };
  for (const type of STIRRERS) addEventListener(type, () => rest.stir(), { capture: true, passive: true });
  document.addEventListener('visibilitychange', () => {
    // What a hidden page has shown may be gone.
    renderer.stir();
    rest.stir();
  });
  controlsOf(app).onChange(() => rest.wake());
  picture!.onChange(() => rest.wake());
  // The controls are drawn for the first time (loading.css) before the car is: one right after the other would stop the lines.
  if (loading) requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(loop)));
  else requestAnimationFrame(loop);
}

main().catch(async (error: unknown) => {
  console.error(error);
  for (const screen of document.querySelectorAll('.start-screen, .enter-screen, .progress-status')) screen.remove();
  if (!(error instanceof Lacking)) return showFailure(el('fatal'), el('ui'), error);
  const { showFallback } = await import('./ui/fallback');
  showFallback(el('fatal'), el('ui'), error.what);
});
