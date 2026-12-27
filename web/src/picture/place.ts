// Where the visitor is, as far as it changes what a frame costs. Auto keeps a level for each of these places.
import type { CameraState, Departure } from '../contracts';

const STATES = ['shut', 'deck', 'bare', 'inside'] as const;
type State = (typeof STATES)[number];
/** The state of the car, and whether the whole of it is in the picture; in the seats neither matters. */
export type Place = 'seat' | `${State}, ${'far' | 'near'}`;
/** Where every visit begins, and what is measured there. */
export const ENTRANCE: Place = 'shut, far';
export const isPlace = (name: string): name is Place => name === 'seat' || STATES.some((s) => name === `${s}, far` || name === `${s}, near`);

/** Metres of the car that the picture shows from top to bottom: below the first it is a close-up, above the second no longer. */
const NEAR = [2, 2.4] as const;
/** The driver's and the passenger's head, and the way in once it is past the door. */
export const inCabin = ([x, y, z]: readonly number[]): boolean => Math.abs(x) < 0.74 && y > 0.25 && y < 1.09 && z > -0.75 && z < 1.25 - Math.max(0, y - 0.75) * 2.6;

/** `last`: where they were, so that nobody goes to and fro on the border. Null while the body is on its way: that says nothing
 * about the place before nor about the one after. */
export function placeOf(last: Place, { eye, target, fovYDeg }: CameraState, body: Departure | undefined, isDeckOpen: boolean): Place | null {
  if (body && body.gone < 1) return null;
  if (inCabin(eye)) return 'seat';
  const state: State = body ? (body.inside > 0.5 ? 'inside' : 'bare') : isDeckOpen ? 'deck' : 'shut';
  const shown = 2 * Math.hypot(...eye.map((v, i) => v - target[i])) * Math.tan((fovYDeg * Math.PI) / 360);
  return `${state}, ${shown < NEAR[last.endsWith('near') ? 1 : 0] ? 'near' : 'far'}`;
}
