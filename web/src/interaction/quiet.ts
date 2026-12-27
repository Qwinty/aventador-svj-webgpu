// While the camera travels the page gets out of the way. Decides only when; the fades are in ui.css. No DOM here.
import type { CameraState } from '../contracts';

/** Travel per second (radians of turning, or shares of the distance) that counts as moving: the end of a glide does not. */
const MOVING = 0.03;
/** A click with a trembling hand moves the camera less than this altogether: 3 px of drag are 0.009. */
const TRAVEL = 0.02;
const MOVED_S = 0.12;
const REST_S = 0.5;
/** Someone turning in short strokes waits longer, or it would come and go between them. */
const STROKES_REST_S = 1;
const STROKES_WITHIN_S = 2;

/** How far one picture is from the next. */
export function travel(a: CameraState, b: CameraState): number {
  const from = [0, 1, 2].map((i) => a.target[i] - a.eye[i]);
  const to = [0, 1, 2].map((i) => b.target[i] - b.eye[i]);
  const distance = Math.hypot(...from);
  const step = Math.hypot(...b.eye.map((v, i) => v - a.eye[i])) / Math.max(1, distance);
  const turn = Math.hypot(...to.map((v, i) => v / Math.hypot(...to) - from[i] / distance));
  return Math.max(step, turn) + Math.abs(b.fovYDeg - a.fovYDeg) / a.fovYDeg;
}

export class Quiet {
  on = false;
  private last: CameraState | null = null;
  private moved = 0;
  private way = 0;
  private rested = 0;
  private sinceBack = Infinity;
  private needed = REST_S;

  /** `held`: the hand is still on the camera, so a pause is not the end. Whether `on` changed. */
  update(dt: number, camera: CameraState, held: boolean, enabled: boolean): boolean {
    const step = this.last ? travel(this.last, camera) : 0;
    this.last = camera;
    const before = this.on;
    this.sinceBack += dt;
    if (step > MOVING * dt) {
      this.moved += dt;
      this.way += step;
      this.rested = 0;
    } else {
      this.rested += dt;
      if (!this.on) this.moved = this.way = 0;
    }
    if (!enabled) this.on = false;
    else if (!this.on && this.moved >= MOVED_S && this.way >= TRAVEL) {
      this.on = true;
      this.needed = this.sinceBack < STROKES_WITHIN_S ? STROKES_REST_S : REST_S;
    } else if (this.on && !held && this.rested >= this.needed) this.on = false;
    if (before && !this.on) {
      this.sinceBack = 0;
      this.moved = this.way = 0;
    }
    return this.on !== before;
  }
}
