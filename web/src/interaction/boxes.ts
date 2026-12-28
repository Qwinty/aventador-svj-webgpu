// What a click most likely meant, worked out without the GPU: a ray against the boxes around the clickable parts.
// Coarser than the real ray, so it only answers when that one is late.
import type { FrameInput, GeometryRange, Vec3 } from '../contracts';
import { cross, dot, normalize, sub } from '../gpu/math';
import { PartId } from '../generated/abi';
import { REVERSE_KEY, targetOf, type TargetName } from './targets';

/** Corners of a box hold little of a slanted panel: each side gives up this share of the box. */
const TRIM = 0.08;

export type Picture = Pick<FrameInput, 'camera' | 'pose'>;

/** `x`, `y` from 0 to 1, from the top left corner. */
export function targetInBoxes({ camera, pose }: Picture, ranges: readonly GeometryRange[], x: number, y: number, aspect: number): TargetName | null {
  const forward = normalize(sub(camera.target, camera.eye));
  const right = normalize(cross(forward, camera.up));
  const above = cross(right, forward);
  const tall = Math.tan((camera.fovYDeg * Math.PI) / 360);
  const across = (2 * x - 1) * tall * aspect;
  const up = (1 - 2 * y) * tall;
  const ray = forward.map((v, i) => v + right[i] * across + above[i] * up) as Vec3;

  let nearest = Infinity;
  let answer: TargetName | null = null;
  for (const range of [...ranges, REVERSE_KEY]) {
    const { part, min, max } = range;
    const target = range === REVERSE_KEY ? 'reverse' : targetOf(part);
    if (!target) continue;
    // Bounds are those of the rest pose, so the ray goes back there. Poses only turn and move.
    // The engine cover flies off and vanishes; what stays clickable is the hole it closes.
    const m = (part === PartId.EngineDeck ? PartId.ShellStatic : part) * 16;
    const from = sub(camera.eye, [pose[m + 12], pose[m + 13], pose[m + 14]]);
    let near = 0;
    let far = Infinity;
    for (let i = 0; i < 3; i++) {
      const axis: Vec3 = [pose[m + i * 4], pose[m + i * 4 + 1], pose[m + i * 4 + 2]];
      const start = dot(from, axis);
      const step = dot(ray, axis);
      const trim = (max[i] - min[i]) * TRIM;
      const [a, b] = [(min[i] + trim - start) / step, (max[i] - trim - start) / step];
      near = Math.max(near, Math.min(a, b));
      far = Math.min(far, Math.max(a, b));
    }
    // An eye inside the box, like the driver's inside an open door's, is not looking at it.
    if (near > 0 && near <= far && near < nearest) {
      nearest = near;
      answer = target;
    }
  }
  return answer;
}
