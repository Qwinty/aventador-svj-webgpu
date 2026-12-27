// The entrance: from the last picture of the loading screen to the car in the lit hall. The camera travels and the
// softboxes come on one after another; it ends in exactly the view and light of the page. `arrivalAt` knows no DOM.
import { centred } from '../camera';
import type { App, CameraState } from '../contracts';
import { bezier } from '../curve';
import type { Loading } from '../ui/loading';
import { DARK_S, noseCamera, outOfTheDark } from './dark';
import type { Dawn } from './dawn';
import type { View } from './entry';
import { between, type Moment } from './path';

/** Seconds on a first visit, and on later ones. */
export const ARRIVAL_S = 4.4;
export const RETURN_S = 1.5;
const SEEN = 'svj.entrance-seen';
/** After it is ended by hand the rest of the light comes up this fast. */
const LIGHTS_UP_S = 0.3;
/** The controls come in this long before the end, so that they are there before the picture changes to path tracing. */
const CONTROLS_S = 0.5;
/** Two pictures are queued at a time, so the third is asked for when the first is finished. The slow ones that may follow are not
 *  seen: the entrance begins in the dark, and the loading screen fades without them. */
const FIRST_FINISHED = 3;
const SOFTBOXES = 8;
/** So many pictures make one that stands still as clean as it gets; then none is drawn until something happens. */
const SETTLED = 90;

/** A camera sets off with decision and takes long to settle. */
const glide = bezier(0.45, 0, 0.1, 1);
const swell = bezier(0.4, 0, 0.2, 1);

interface Score {
  /** The first picture, for a window of 16:9. */
  start: View;
  /** When the camera sets off, as a share of the whole. */
  leaves: number;
  /** When each softbox begins and has finished to come on, as shares of the whole. In the order of `LightSetup` in gpu/lights.ts:
   *  overhead, above the left and the right flank, left and right wall, front fill, rear fill, glow from the floor. */
  lights: readonly (readonly [number, number])[];
}

/** The whole car, a little lower and closer than where the page stands: the drawing fills with light, then the camera steps back. */
const SCORE: Score = {
  start: centred({ eye: [4.75, 0.86, 6.35], target: [0.0, 0.42, 0.1], fovYDeg: 21 }),
  leaves: 0.26,
  lights: [[0.26, 0.78], [0.10, 0.56], [0.18, 0.62], [0.14, 0.64], [0.18, 0.66], [0.44, 0.92], [0.0, 0.28], [0.12, 0.6]],
};

/** How large the first picture is. It keeps its height in a wide window and its width in a narrow one. */
export interface Framing {
  /** The height of `SCORE.start` as a share of the window's height, and at most this share of its width. */
  high: number;
  wide: number;
  /** The camera looks this far below, metres, which lifts the car. */
  below: number;
}
/** The car fills three quarters of a window of 16:9. */
export const ROOMY: Framing = { high: 1, wide: 1 / 1.5, below: 0 };
/** On a phone or tablet held lying: 70 % of the height or 90 % of the width, over the words at the lower edge. */
export const CLOSE: Framing = { high: 1.49, wide: 0.65, below: 0.15 };
export function startCamera(aspect: number, { high, wide, below }: Framing = ROOMY): CameraState {
  const { eye, target: [x, y, z], fovYDeg } = SCORE.start;
  const half = Math.atan(Math.tan((fovYDeg * Math.PI) / 360) / Math.min(high, wide * aspect));
  return { eye, target: [x, y - below, z], up: [0, 1, 0], fovYDeg: (half * 360) / Math.PI };
}

/** The picture at `part` (0..1) of the entrance. */
export function arrivalAt(part: number, start: CameraState, end: CameraState): Moment {
  const { leaves, lights } = SCORE;
  const t = glide((part - leaves) / (1 - leaves));
  const hall = lights.map(([from, to]) => swell((part - from) / (to - from)) ** 2);
  if (t >= 1) return { camera: end, hall };
  return { camera: between(start, end, t), hall };
}

/** Whether this browser has shown the entrance before. */
export function seenBefore(): boolean {
  try { return localStorage.getItem(SEEN) !== null; } catch { return false; }
}
function remember(): void {
  try { localStorage.setItem(SEEN, '1'); } catch { /* then the next visit is a first one again */ }
}

/** What is played. */
export interface Entrance {
  seconds: number;
  /** The first picture, for a window of these proportions. */
  start(aspect: number): CameraState;
  /** Its light, once asked for each picture until it begins. */
  hall(dt: number): readonly number[];
  /** That light will not change any more. While a lamp still waits for its shader it only looks as if. */
  lit(): boolean;
  /** `t` seconds after it has begun. */
  at(t: number, start: CameraState, end: CameraState): Moment;
}
/** From the drawing on the loading screen. */
export function fromLines(returning: boolean, framing: Framing): Entrance {
  const seconds = returning ? RETURN_S : ARRIVAL_S;
  return { seconds, start: (aspect) => startCamera(aspect, framing), hall: () => Array<number>(SOFTBOXES).fill(0), lit: () => true, at: (t, start, end) => arrivalAt(t / seconds, start, end) };
}
/** From the start screen of the upright phone, on every visit. `dawn`: how far its light is. */
export const fromTheDark = (dawn: Dawn): Entrance => ({ seconds: DARK_S, start: noseCamera, hall: (dt) => dawn.hall(dt), lit: () => dawn.isUp, at: outOfTheDark });

export interface Arriving {
  /** The first picture stands still and is finished: it need not be drawn again. */
  readonly rests: boolean;
  /** Resolves when the camera is not on its way: at once, or when it has arrived. */
  quiet(): Promise<void>;
}

/** Plays it once, over a page that is otherwise ready. Anything the visitor does ends it. `asked`: resolves when it may begin;
 *  until then its first picture stands there. */
export function playArrival(app: App, root: HTMLElement, loading: Pick<Loading, 'finish'>, { seconds, start: startFor, hall: light, lit, at }: Entrance, asked?: Promise<void>): Arriving {
  // Where the page stands without an entrance.
  let end = app.camera.update(100);
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  let frames = 0;
  let t = 0;
  let isAsked = !asked;
  void asked?.then(() => { isAsked = true; });
  let phase: 'under' | 'playing' | 'ended' | 'over' = 'under';
  let hall = light(0);
  let start = startFor(innerWidth / innerHeight);
  /** A phone may still be turning when it begins. The controls have set the orbit to the new size by the next frame. */
  let resized = false;
  const resize = () => {
    resized = true;
    frames = Math.min(frames, FIRST_FINISHED);
  };
  const refit = () => {
    if (!resized) return;
    resized = false;
    start = startFor(innerWidth / innerHeight);
    app.camera.setFixed(null);
    end = app.camera.update(100);
  };
  const arrived = Promise.withResolvers<void>();
  const arriving: Arriving = {
    get rests() { return phase === 'under' && !isAsked && lit() && frames > SETTLED; },
    quiet: () => (isAsked && phase !== 'over' ? arrived.promise : Promise.resolve()),
  };

  root.classList.add('arriving');
  /** `ended`: by hand; then whatever is left of the loading screen goes at once. */
  const showControls = (how: 'arrived' | 'ended') => {
    if (root.classList.contains(how)) return;
    root.classList.remove('arriving', 'arrived');
    root.classList.add(how);
    setTimeout(() => root.classList.remove(how), 1000);
  };
  const unhook = () => {
    removeEventListener('pointerdown', stop, true);
    removeEventListener('wheel', stop, true);
    removeEventListener('keydown', stop, true);
    removeEventListener('resize', resize);
    removeEventListener('pointermove', ignore, true);
  };
  /** The orbit takes over where the camera is and goes on to the final view by itself. */
  const stop = () => {
    if (phase !== 'playing') return;
    app.camera.flyTo(app.camera.update(0));
    app.camera.update(100);
    app.camera.flyTo(end);
    phase = 'ended';
    showControls('ended');
    unhook();
  };
  // Nothing lights up under a cursor that only happens to lie there.
  const ignore = (e: PointerEvent) => { if (!e.buttons) e.stopImmediatePropagation(); };

  /** The first picture, once more: its light may still be coming up, and then it is not finished. */
  const stands = (dt: number) => {
    app.camera.setFixed(start);
    const now = light(dt);
    if (now.some((gain, k) => gain !== hall[k])) frames = Math.min(frames, FIRST_FINISHED);
    // Named as changed, or the resting picture would go over to path tracing and leave the real-time one cold.
    app.setView({ hall: hall = now });
    frames++;
  };
  if (still) {
    // The light may come up; the camera does not travel, whoever asks covers the picture meanwhile.
    app.camera.setFixed(start);
    app.onFrame((dt) => {
      if (phase === 'over') return;
      stands(dt);
      if (frames < FIRST_FINISHED || !isAsked) return;
      app.camera.setFixed(null);
      app.camera.update(100);
      app.setView({ hall: undefined });
      phase = 'over';
      arrived.resolve();
      remember();
      loading.finish(seconds);
      showControls('ended');
    });
    return arriving;
  }
  addEventListener('pointerdown', stop, true);
  addEventListener('wheel', stop, true);
  addEventListener('keydown', stop, true);
  addEventListener('resize', resize);
  addEventListener('pointermove', ignore, true);
  app.camera.setFixed(start);
  app.setView({ hall });
  app.onFrame((dt) => {
    if (phase === 'over') {
      arrived.resolve();
      return;
    }
    refit();
    if (phase === 'under') {
      stands(dt);
      if (frames < FIRST_FINISHED || !isAsked) return;
      phase = 'playing';
      remember();
      loading.finish(seconds);
    } else if (phase === 'playing') {
      t += dt;
      const now = at(t, start, end);
      hall = now.hall;
      if (seconds - t < CONTROLS_S) showControls('arrived');
      if (t < seconds) {
        app.camera.setFixed(now.camera);
        app.setView({ hall });
        return;
      }
      app.camera.flyTo(end);
      app.camera.update(100);
      phase = 'over';
      app.setView({ hall: undefined });
      unhook();
    } else {
      hall = hall.map((gain) => Math.min(1, gain + dt / LIGHTS_UP_S));
      const up = hall.every((gain) => gain === 1);
      if (up) phase = 'over';
      app.setView({ hall: up ? undefined : hall });
    }
  });
  return arriving;
}
