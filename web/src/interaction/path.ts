// The way of a camera from one picture to another, and what light it finds there. No DOM here.
import type { CameraState, Vec3 } from '../contracts';
import type { View } from './entry';

/** One picture of an entrance. */
export interface Moment { camera: CameraState; hall: number[] }

export const mix = (a: number, b: number, t: number) => a + (b - a) * t;

interface Polar { yaw: number; pitch: number; far: number }
function polar({ eye, target }: View): Polar {
  const [x, y, z] = eye.map((v, i) => v - target[i]);
  const far = Math.hypot(x, y, z);
  return { yaw: Math.atan2(x, z), pitch: Math.asin(y / far), far };
}

/** At the share `t` of the way: round the car, not through it; the distance grows by equal shares. */
export function between(start: View, end: View, t: number): CameraState {
  const [a, b] = [polar(start), polar(end)];
  const [yaw, pitch, far] = [mix(a.yaw, b.yaw, t), mix(a.pitch, b.pitch, t), a.far * (b.far / a.far) ** t];
  const target = start.target.map((v, i) => mix(v, end.target[i], t)) as Vec3;
  const away = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)];
  return { eye: target.map((v, i) => v + away[i] * far) as Vec3, target, up: [0, 1, 0], fovYDeg: mix(start.fovYDeg, end.fovYDeg, t) };
}
