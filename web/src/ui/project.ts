// From points on the car to points on the page.
import type { FrameInput, Vec3 } from '../contracts';
import { cross, dot, normalize } from '../gpu/math';

export interface Placed {
  /** CSS pixels. */
  x: number;
  y: number;
  /** From the eye, metres. */
  distance: number;
  inFront: boolean;
  /** Cosine between `facing` and the way to the eye; 1 without `facing`. */
  facing: number;
}

/** For one frame: where a point given in the rest pose of `part` is on the page now. */
export function projector({ camera, pose }: Pick<FrameInput, 'camera' | 'pose'>, [width, height]: readonly number[]) {
  const { eye, target, up, fovYDeg } = camera;
  const forward = normalize([target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]]);
  const right = normalize(cross(forward, up));
  const above = cross(right, forward);
  const scale = height / 2 / Math.tan((fovYDeg * Math.PI) / 360);
  return (part: number, [x, y, z]: Vec3, facing?: Vec3): Placed => {
    const m = part * 16;
    const at = [0, 1, 2].map((i) => pose[m + i] * x + pose[m + 4 + i] * y + pose[m + 8 + i] * z + pose[m + 12 + i] - eye[i]) as Vec3;
    const depth = dot(at, forward);
    const distance = Math.hypot(...at);
    const turned = facing && ([0, 1, 2].map((i) => pose[m + i] * facing[0] + pose[m + 4 + i] * facing[1] + pose[m + 8 + i] * facing[2]) as Vec3);
    return {
      x: width / 2 + (dot(at, right) / depth) * scale,
      y: height / 2 - (dot(at, above) / depth) * scale,
      distance,
      // A part that left the car has an empty matrix.
      inFront: depth > 0.05 && pose[m + 15] !== 0,
      facing: turned ? -dot(turned, at) / distance : 1,
    };
  };
}
