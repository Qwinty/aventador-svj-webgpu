// The way into a seat as a person takes it: walk round the car to the open door, lean in over the sill, duck under
// the edge of the roof, slide back and up into the seat, sink into it. No DOM here.
import type { CameraState, Vec3 } from '../contracts';
import { DRIVER_EYE } from '../generated/abi';

export type View = Pick<CameraState, 'eye' | 'target' | 'fovYDeg'>;
/** The car's left, where the driver sits, or its right. */
export type Side = 1 | -1;
export interface Gaze { yaw: number; pitch: number; fovYDeg: number }

/** Runs from outside (0) to the seat (`seconds`); walked backwards it is the way out. */
export interface Walk {
  readonly seconds: number;
  /** From here on the door has to be out of the way. */
  readonly doorBy: number;
  at(t: number): CameraState;
}

/** Eyes of someone standing at the open door, and where they look: at the seat. Left side; the right one mirrors. */
const STAND: Vec3 = [1.95, 1.4, -0.04];
const STAND_LOOK: Vec3 = [0.3, 0.6, 0.12];
const STAND_FOV = 46;

interface Key { t: number; eye: Vec3; look: Vec3; fovYDeg: number; /** Of the head towards the middle of the car. */ lean: number }
/** Seconds after standing at the door. With the doors open the free height over the sill is 0.52 to 0.96 m at x 0.64,
 * and only in front of z -0.1: behind that is the rear pillar. */
const KEYS: readonly Key[] = [
  { t: 0.8, eye: [1.27, 1.16, -0.01], look: [0.36, 0.52, 0.1], fovYDeg: 51, lean: 0.03 },
  { t: 1.5, eye: [0.85, 0.915, 0.02], look: [0.36, 0.58, 0.42], fovYDeg: 55, lean: 0.11 },
  { t: 2.0, eye: [0.61, 0.815, 0], look: [0.36, 0.67, 0.6], fovYDeg: 58, lean: 0.12 },
];
const SIT_T = 2.75;
/** The body is this much too high when it arrives, and the cushion gives. */
const SINK = 0.015;
const SETTLE_S = 0.6;

/** Half width and half length of the room kept around the car on the way to the door. */
const AROUND: [number, number] = [1.6, 3.1];

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
export const smooth = (t: number) => { const x = clamp(t, 0, 1); return x * x * x * (x * (6 * x - 15) + 10); };
const mix = (a: number, b: number, t: number) => a + (b - a) * t;
const mix3 = (a: Vec3, b: Vec3, t: number) => a.map((v, i) => mix(v, b[i], t)) as Vec3;
const unit = (a: Vec3): Vec3 => { const k = 1 / Math.hypot(...a); return [a[0] * k, a[1] * k, a[2] * k]; };
const towards = (from: Vec3, to: Vec3) => unit(to.map((v, i) => v - from[i]) as Vec3);
export const look = (yaw: number, pitch: number): Vec3 => [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)];
/** The equivalent of `angle` nearest to `to`. */
const nearest = (angle: number, to: number) => angle + Math.round((to - angle) / (2 * Math.PI)) * 2 * Math.PI;

export const seatEye = (side: Side): Vec3 => [DRIVER_EYE[0] * side, DRIVER_EYE[1], DRIVER_EYE[2]];

/** Smooth curve through values at given times; the ends have given speeds. */
function curve(times: readonly number[], values: readonly number[], first: number, last: number): (t: number) => number {
  const slope = values.map((v, i) => {
    if (i === 0) return first;
    if (i === values.length - 1) return last;
    const [a, b] = [times[i] - times[i - 1], times[i + 1] - times[i]];
    return (((v - values[i - 1]) / a) * b + ((values[i + 1] - v) / b) * a) / (a + b);
  });
  return (t) => {
    let i = 0;
    while (i < times.length - 2 && t > times[i + 1]) i++;
    const h = times[i + 1] - times[i];
    const u = clamp((t - times[i]) / h, 0, 1);
    const [a, b, c, d] = [values[i], values[i + 1], slope[i] * h, slope[i + 1] * h];
    return a + u * (c + u * (3 * (b - a) - 2 * c - d + u * (2 * (a - b) + c + d)));
  };
}

/** From an outside view to the door: round the car rather than through it. `s` 0..1. */
function approach(from: View, side: Side): (s: number) => { eye: Vec3; target: Vec3; fovYDeg: number } {
  const stand: Vec3 = [STAND[0] * side, STAND[1], STAND[2]];
  const lookAt: Vec3 = [STAND_LOOK[0] * side, STAND_LOOK[1], STAND_LOOK[2]];
  const goal = Math.atan2(stand[0], stand[2]);
  const start = nearest(Math.atan2(from.eye[0], from.eye[2]), goal);
  const [near, far] = [Math.hypot(stand[0], stand[2]), Math.max(0.01, Math.hypot(from.eye[0], from.eye[2]))];
  return (s) => {
    const angle = mix(start, goal, s);
    const straight = far * (near / far) ** s;
    const room = ((Math.abs(Math.sin(angle)) / AROUND[0]) ** 4 + (Math.abs(Math.cos(angle)) / AROUND[1]) ** 4) ** -0.25;
    // A view from above comes down beside the car, so the room only counts once it has left the middle.
    const kept = room * smooth(s / 0.35);
    const away = (straight ** 8 + kept ** 8) ** 0.125;
    const settled = mix(away, near, smooth((s - 0.6) / 0.4));
    return {
      eye: [Math.sin(angle) * settled, mix(from.eye[1], stand[1], s), Math.cos(angle) * settled],
      target: mix3(from.target, lookAt, s),
      fovYDeg: mix(from.fovYDeg, STAND_FOV, s),
    };
  };
}

/** `sink`: end with the seat giving way under the body. */
export function wayIn(from: View, side: Side, seat: Gaze, sink: boolean): Walk {
  const path = approach(from, side);
  let length = 0;
  for (let i = 0; i < 16; i++) {
    const [a, b] = [path(i / 16).eye, path((i + 1) / 16).eye];
    length += Math.hypot(...a.map((v, k) => v - b[k]));
  }
  const walkS = clamp(0.8 + 0.2 * length, 1.1, 3.4);
  // Starts from rest and is still moving at the door, so walking and leaning in are one movement.
  const eased = (t: number) => { const u = clamp(t / walkS, 0, 1); return u * u * (2.4 - 1.4 * u); };
  const outside = (t: number) => {
    const { eye, target, fovYDeg } = path(eased(t));
    const d = towards(eye, target);
    return [...eye, Math.atan2(d[0], d[2]), Math.asin(d[1]), fovYDeg, 0];
  };

  const H = 1e-3;
  const door = outside(walkS);
  const speed = outside(walkS - H).map((v, i) => (door[i] - (i === 3 ? nearest(v, door[i]) : v)) / H);
  const end = seatEye(side);
  const rows = [door, ...KEYS.map(({ eye, look: at, fovYDeg, lean }) => {
    const d = towards(eye, at);
    return [eye[0] * side, eye[1], eye[2], Math.atan2(d[0] * side, d[2]), Math.asin(d[1]), fovYDeg, lean];
  }), [end[0], end[1] + (sink ? SINK : 0), end[2], seat.yaw, seat.pitch, seat.fovYDeg, 0]];
  for (const row of rows.slice(1)) row[3] = nearest(row[3], door[3]);
  const times = [0, ...KEYS.map((k) => k.t), SIT_T];
  const curves = door.map((_, i) => curve(times, rows.map((r) => r[i]), speed[i], 0));

  const seated = walkS + SIT_T;
  return {
    seconds: seated + (sink ? SETTLE_S : 0),
    doorBy: walkS,
    at(t) {
      const row = t < walkS ? outside(t) : curves.map((c) => c(t - walkS));
      const after = t - seated;
      if (after > 0) {
        const fade = Math.exp(-3 * after) * (1 - smooth(after / SETTLE_S));
        row[1] = end[1] + SINK * fade * Math.cos(11 * after);
        row[4] = seat.pitch - 0.014 * fade * Math.sin(11 * after);
      }
      const eye: Vec3 = [row[0], row[1], row[2]];
      const d = look(row[3], row[4]);
      return { eye, target: eye.map((v, i) => v + d[i]) as Vec3, up: unit([-side * row[6], 1, 0]), fovYDeg: row[5] };
    },
  };
}

const SLIDE_S = 1.1;

/** Over the tunnel into the seat on `side`. */
export function slideOver(side: Side, from: Gaze, to: Gaze): Walk {
  const [a, b] = [seatEye(side === 1 ? -1 : 1), seatEye(side)];
  return {
    seconds: SLIDE_S,
    doorBy: Infinity,
    at(t) {
      const s = smooth(t / SLIDE_S);
      const eye = mix3(a, b, s);
      const d = look(mix(from.yaw, to.yaw, s), mix(from.pitch, to.pitch, s));
      return { eye, target: eye.map((v, i) => v + d[i]) as Vec3, up: [0, 1, 0], fovYDeg: mix(from.fovYDeg, to.fovYDeg, s) };
    },
  };
}
