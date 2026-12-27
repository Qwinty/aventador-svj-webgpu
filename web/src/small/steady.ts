// What the small renderer keeps from frame to frame, so that a line thinner than a pixel is whole and not a row of dots. Four
// samples a pixel miss it in every second place; each frame is therefore shifted by another part of a pixel. In motion the last
// picture is taken along (`follow` in small.wgsl), at rest the frames add up on the pixels of the screen (`add_up`, `settled`).
import { shifted, type CameraFrame } from '../gpu/math';

/** Bytes of `Past` in small.wgsl. */
export const PAST_BYTES = 80;
/** Evenly spread over the pixel, whichever stretch of frames one takes. */
const STEP = [0.7548777, 0.5698403];
/** What stays of the last picture while something moves. */
const KEEPS = 0.85;
/** `cut` of `Past`: how far it may be from what the frame shows around. */
const CUT = 1.5;
/** Both where only light grows and nothing moves: the edges of bright lamps would tremble with every shift. */
const CALM = { keeps: 0.93, cut: 8 };
/** Frames in which the moving picture gives way to the resting one. */
const GIVES_WAY = 12;
/** More frames than this change nothing any more. */
const ENOUGH = 64;

export class Steady {
  private camera: CameraFrame | null = null;
  private seen: readonly Float32Array[] = [];
  private index = 0;
  /** Frames since anything changed. */
  still = 0;
  /** Whether this frame still makes the resting picture better. */
  get adds(): boolean { return this.still > 0 && this.still <= ENOUGH; }

  /** The resting picture is finished, the frame that took the last one into it included. */
  get isDone(): boolean { return this.still > ENOUGH; }

  /** The next frame builds on nothing. */
  forget(): void {
    this.camera = null;
    this.still = this.index = 0;
  }

  /** `lightOnly`: as long as the camera stands, nothing but light changes. `now`: all that the picture depends on. `restless`: something else changes in it. The camera to draw with, by how much of a
   * pixel it is shifted, and what goes into `Past`. */
  begin(camera: CameraFrame, now: readonly Float32Array[], restless: boolean, width: number, height: number, finer: number, lightOnly = false) {
    const last = this.camera;
    const same = last !== null && !restless && now.every((words, k) => words.length === this.seen[k].length && words.every((x, i) => x === this.seen[k][i]));
    this.still = same ? this.still + 1 : 0;
    if (!same) this.seen = now.map((words) => words.slice());
    this.camera = camera;
    this.index = (this.index + 1) % 4096;
    const jitter = STEP.map((s) => ((this.index * s) % 1) - 0.5) as [number, number];
    const past = new Float32Array(PAST_BYTES / 4);
    past.set((last ?? camera).viewProjection);
    const isCalm = lightOnly && last !== null && camera.viewProjection.every((x, i) => x === last.viewProjection[i]);
    past.set([!last ? 0 : isCalm ? CALM.keeps : KEEPS, finer, Math.max(0, 1 - this.still / GIVES_WAY), isCalm ? CALM.cut : CUT], 16);
    return { camera: shifted(camera, jitter, width, height), jitter, past };
  }
}
