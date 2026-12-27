// The entrance on an upright phone: the car stands straight ahead in the dark, its lamps on; then the camera travels round to
// the hero view while the light comes up. One shot. Its first picture stands there while the page loads, and
// light comes up in it (dawn.ts). No DOM here.
import type { CameraState } from '../contracts';
import { smooth } from './entry';
import { between, mix, type Moment } from './path';

/** Half of the short side of the picture, at one metre. */
export const LENS = 0.292;
/** Straight ahead and close. */
export const NOSE = { eye: [0, 0.5, 5.3], target: [0, 0.5, 0] } as const;
/** `view.hall` there: a breath of light on the edges. In the order of `LightSetup`: overhead, above the left and the right flank,
 *  left and right wall, front fill, rear fill, glow from the floor. */
export const DARK = [0.001, 0.05, 0.05, 1, 1, 0.7, 1, 0.8] as const;

/** Seconds: from the tap to the move, the move, and from its start until the light is up. */
const [WAIT_S, MOVE_S, LIGHT_S] = [0.2, 2.4, 1.3];
export const DARK_S = WAIT_S + MOVE_S;

/** The first picture in a window of these proportions: upright or, should the phone have been turned meanwhile, lying. */
export const noseCamera = (aspect: number): CameraState =>
  ({ eye: [...NOSE.eye], target: [...NOSE.target], up: [0, 1, 0], fovYDeg: (Math.atan(LENS * Math.max(1, 1 / aspect)) * 360) / Math.PI });

/** `seconds` after it has begun. */
export function outOfTheDark(seconds: number, start: CameraState, end: CameraState): Moment {
  const moving = seconds - WAIT_S;
  const x = Math.min(1, Math.max(0, moving / LIGHT_S));
  const light = (x * x * (3 - 2 * x)) ** 3;
  return { camera: moving >= MOVE_S ? end : between(start, end, smooth(moving / MOVE_S)), hall: DARK.map((gain) => mix(gain, 1, light)) };
}
