// The panel "V12 Telemetry": what the engine model computes, while it computes it. Loaded only when it is switched on (switch.ts). It has
// its own canvases and its own clock, and never asks for a picture of the car: that may rest while this runs, and the other way round.
import './telemetry.css';
import { outputOf } from '../audio';
import type { App } from '../contracts';
import type { Controls } from '../interaction/controls';
import { ENGINE } from '../interaction/driver';
import { h, latch, reword } from '../ui/dom';
import { LOW, NARROW } from '../ui/layout';
import { EngineWatch } from './engine';
import { layoutOf } from './layout';
import { Painter, type Reading } from './paint';
import { FFT, Scope } from './signal';
import type { TapOptions } from './tap-worklet';
import tapUrl from './tap-worklet?worker&url';
import { createTape, TapeReader } from './tape';

/** At most this many pictures a second, however fast the screen is: 60, and 48 on one of 144 Hz. */
const PICTURE_MS = 1000 / 72;
/** Where a picture costs more than this on average, ms, there are only 30 a second. */
const [DEAR_MS, SLOW_PICTURE_MS] = [0.9, 1000 / 32];
/** Everything has faded this long after the engine and its sound have gone. */
const REST_S = 1.2;
/** Quieter than this is silence. */
const SILENCE = 1e-4;
/** No new states for this long: the audio thread stands still. */
const STUCK_S = 0.3;
const RATIO_CAP = 2;

export interface Telemetry {
  /** Something about the page has changed. */
  changed(): void;
  close(): void;
}

/** What hangs on the sound, for as long as the panel is there. */
class Tap {
  readonly analyser: AnalyserNode;
  private readonly recorder: AudioWorkletNode;
  readonly tape: TapeReader;

  constructor(readonly context: AudioContext, private readonly source: AudioNode, shared: SharedArrayBuffer, onStart: () => void) {
    this.analyser = new AnalyserNode(context, { fftSize: FFT, smoothingTimeConstant: 0.45, minDecibels: -100, maxDecibels: 0 });
    const tape = createTape();
    const processorOptions: TapOptions = { shared, tape };
    this.recorder = new AudioWorkletNode(context, 'svj-tap', { numberOfInputs: 1, numberOfOutputs: 0, processorOptions });
    this.recorder.port.onmessage = onStart;
    this.tape = new TapeReader(tape);
    source.connect(this.analyser);
    source.connect(this.recorder);
  }

  close(): void {
    this.source.disconnect(this.analyser);
    this.source.disconnect(this.recorder);
    this.recorder.port.onmessage = null;
    this.recorder.port.postMessage('end');
  }
}

const loaded = new WeakSet<AudioContext>();

export function createTelemetry(app: App, controls: Controls, root: HTMLElement): Telemetry {
  const { shared } = app;
  const gone = new AbortController();
  const { signal } = gone;
  const canvas = () => h('canvas', { 'aria-hidden': 'true' });
  const painter = new Painter({ ground: canvas(), glow: canvas(), live: canvas() });
  const fold = h('button', { type: 'button', class: 'telemetry-fold' });
  const note = h('p', { class: 'telemetry-note', role: 'status' });
  const node = h('section', { class: 'telemetry', 'aria-label': 'V12 telemetry' }, ...Object.values(painter.canvases), note, fold);
  // Under everything else of the page.
  root.prepend(node);

  let tap: Tap | null = null;
  const [watch, scope] = [new EngineWatch(), new Scope()];
  const levels = new Float32Array(FFT / 2).fill(-200);
  const now: Reading = { rpm: 0, pedal: 0, throttle: 0, valve: 0, torque: 0, roll: 0, gear: 0, mode: '', pop: 0, load: 0, rate: 48_000 };
  let engineState: number = ENGINE.off;
  let silent = true;

  // ---------------------------------------------------------------- its size

  const [low, narrow] = [LOW, NARROW].map((query) => matchMedia(query));
  const fit = () => {
    const style = getComputedStyle(node);
    const room = { width: innerWidth - parseFloat(style.left) - parseFloat(style.right), height: parseFloat(style.maxHeight) };
    const layout = layoutOf(room, controls.telemetryFolded);
    node.style.width = `${layout.width}px`;
    node.style.height = `${layout.height}px`;
    note.style.top = `${layout.crank.y + layout.crank.h / 2 - 9}px`;
    painter.resize(layout, Math.min(RATIO_CAP, devicePixelRatio), tap?.context.sampleRate ?? now.rate);
    wake();
  };
  addEventListener('resize', fit, { signal });
  for (const query of [low, narrow]) query.addEventListener('change', fit, { signal });

  fold.onclick = () => controls.setTelemetry(true, !controls.telemetryFolded);
  const showFold = latch((folded: boolean) => {
    fold.setAttribute('aria-expanded', String(!folded));
    fold.setAttribute('aria-label', folded ? 'Unfold telemetry' : 'Fold telemetry');
    node.classList.toggle('folded', folded);
    fit();
  });

  // ---------------------------------------------------------------- pictures

  let frame = 0;
  let last = 0;
  let [every, cost] = [PICTURE_MS, 0];
  /** Since when nothing has moved, and since when no state has come, seconds. */
  let [still, stuck] = [0, 0];
  const wake = () => {
    still = 0;
    if (frame || signal.aborted || !controls.visible) return;
    last = performance.now() - PICTURE_MS;
    frame = requestAnimationFrame(picture);
  };

  const picture = (at: number) => {
    frame = 0;
    if (signal.aborted || !controls.visible) return;
    if (at - last < every) {
      frame = requestAnimationFrame(picture);
      return;
    }
    const began = performance.now();
    const dt = Math.min(0.1, (at - last) / 1000);
    last = at;
    const { folded } = painter.layout;
    // The foot, not what a hot engine is allowed of it.
    now.pedal = controls.driver.throttle;
    now.pop *= Math.exp(-dt / 0.1);
    if (!folded) painter.fade(dt);
    let states = 0;
    let peak = 0;
    const isNew = painter.wantsSpectrum();
    if (tap) {
      const { tape } = tap;
      while (tape.next()) {
        states++;
        watch.take(tape, now.pedal);
        now.pop = Math.max(now.pop, tape.value('overrun_flash'));
        if (folded) continue;
        painter.state(tape, watch);
        scope.take(tape);
        peak = Math.max(peak, scope.peak);
      }
      if (states > 0) {
        now.rpm = tape.value('rpm');
        now.throttle = tape.value('throttle_effective');
        now.valve = tape.value('exhaust_valve');
        now.torque = tape.value('torque');
        now.roll = (tape.value('engine_roll') * 180) / Math.PI;
        now.load = tape.value('dsp_load');
        now.gear = tape.gear;
        engineState = tape.engineState;
      }
      if (isNew) tap.analyser.getFloatFrequencyData(levels);
    }
    painter.picture(dt, now, watch, scope, isNew ? levels : null);
    tell();
    stuck = states > 0 ? 0 : stuck + dt;
    still = stuck > STUCK_S || (engineState === ENGINE.off && peak < SILENCE && now.pedal === 0) ? still + dt : 0;
    cost += (performance.now() - began - cost) * 0.02;
    if (cost > DEAR_MS) every = SLOW_PICTURE_MS;
    if (still < REST_S) frame = requestAnimationFrame(picture);
  };

  const tell = () => {
    reword(note, painter.layout.folded ? '' : silent ? 'Waiting for sound. Click or tap anywhere' : engineState === ENGINE.off ? 'Engine is off' : '');
  };

  // ---------------------------------------------------------------- the sound

  const connect = async () => {
    const { context, node: source } = await outputOf(app.audio);
    if (!loaded.has(context)) {
      await context.audioWorklet.addModule(tapUrl);
      loaded.add(context);
    }
    if (signal.aborted) return;
    tap = new Tap(context, source, shared.buffer, wake);
    const heard = () => {
      silent = context.state !== 'running';
      wake();
    };
    context.addEventListener('statechange', heard, { signal });
    heard();
  };
  connect().catch((error: unknown) => {
    if (signal.aborted) return;
    console.error(error);
  });

  // With the engine off only a hand on the pedal or the page moves something here.
  for (const type of ['pointerdown', 'keydown'] as const) addEventListener(type, wake, { signal, capture: true, passive: true });

  // The page has them long since, but the panel measures its figures.
  void Promise.all(['500 12px Saira', '9px Michroma'].map((font) => document.fonts.load(font))).then(() => { if (!signal.aborted) fit(); });

  const changed = () => {
    now.mode = controls.driveMode.toUpperCase();
    showFold(controls.telemetryFolded);
    wake();
  };
  changed();

  return {
    changed,
    close() {
      gone.abort();
      cancelAnimationFrame(frame);
      tap?.close();
      node.classList.add('gone');
      node.inert = true;
      setTimeout(() => node.remove(), 200);
    },
  };
}
