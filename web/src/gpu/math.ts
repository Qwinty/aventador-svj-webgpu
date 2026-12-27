import type { CameraState, Lens, Vec3 } from '../contracts';

export const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const scale = (a: Vec3, s: number): Vec3 => [a[0] * s, a[1] * s, a[2] * s];
export const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: Vec3, b: Vec3): Vec3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const normalize = (a: Vec3): Vec3 => scale(a, 1 / Math.hypot(...a));

export const NEAR = 0.02;

export interface CameraFrame {
  eye: Vec3;
  /** Scaled by tan(fov/2), so ndc coordinates multiply them directly. */
  right: Vec3;
  up: Vec3;
  forward: Vec3;
  /** Metres per pixel at one metre. */
  pixelAngle: number;
  /** Reversed-Z, infinite far plane, column-major. */
  viewProjection: Float32Array;
  /** The same camera looking at the world mirrored in the floor. */
  mirrorViewProjection: Float32Array;
}

export function cameraFrame({ eye, target, up, fovYDeg }: CameraState, width: number, height: number): CameraFrame {
  const back = normalize(sub(eye, target));
  const r = normalize(cross(up, back));
  const u = cross(back, r);
  const tan = Math.tan((fovYDeg * Math.PI) / 360);
  const fy = 1 / tan;
  const fx = (fy * height) / width;
  const [tx, ty, tz] = [-dot(r, eye), -dot(u, eye), -dot(back, eye)];
  const viewProjection = new Float32Array([
    fx * r[0], fy * u[0], 0, -back[0],
    fx * r[1], fy * u[1], 0, -back[1],
    fx * r[2], fy * u[2], 0, -back[2],
    fx * tx, fy * ty, NEAR, -tz,
  ]);
  const mirrorViewProjection = viewProjection.slice();
  for (let i = 4; i < 8; i++) mirrorViewProjection[i] *= -1;
  return {
    eye,
    right: scale(r, (tan * width) / height),
    up: scale(u, tan),
    forward: scale(back, -1),
    pixelAngle: (2 * tan) / height,
    viewProjection,
    mirrorViewProjection,
  };
}

const SENSOR_WIDTH = 0.036;
/** As the shader needs a lens: the radius of its opening, 0 for a pinhole, and how far ahead it is sharp. Metres. */
export type Opening = readonly [radius: number, focus: number];

export function openingOf(lens: Lens | undefined, { eye, forward, right }: CameraFrame): Opening {
  if (!lens) return [0, 0];
  const focus = typeof lens.focus === 'number' ? lens.focus : dot(sub(lens.focus, eye), forward);
  return [focalLength(right, focus) / lens.fNumber / 2, focus];
}

/** Of the lens that gives a picture this wide, metres. Focused near, it stands farther from the sensor than that. */
export const focalLength = (right: Vec3, focus: number): number => 1 / (Math.hypot(...right) / (SENSOR_WIDTH / 2) + 1 / focus);

/** The point this many metres ahead at a place of the picture, from 0 to 1, from the top left corner. */
export function along({ eye, forward, right, up }: CameraFrame, [x, y]: readonly [number, number], ahead: number): Vec3 {
  return [0, 1, 2].map((i) => eye[i] + ahead * (forward[i] + right[i] * (2 * x - 1) + up[i] * (1 - 2 * y))) as unknown as Vec3;
}

/** The same view with the picture shifted by a few tenths of a pixel to the right and down. */
export function shifted(c: CameraFrame, [x, y]: [number, number], width: number, height: number): CameraFrame {
  const [dx, dy] = [(2 * x) / width, (-2 * y) / height];
  const move = (m: Float32Array) => m.map((v, i) => (i % 4 === 0 ? v + dx * m[i + 3] : i % 4 === 1 ? v + dy * m[i + 2] : v));
  return {
    ...c,
    forward: sub(c.forward, [0, 1, 2].map((k) => c.right[k] * dx + c.up[k] * dy) as Vec3),
    viewProjection: move(c.viewProjection),
    mirrorViewProjection: move(c.mirrorViewProjection),
  };
}

/** How many pixels points move over the picture between two cameras: the mean of those well ahead of both, 0 without any. */
export function travel(last: CameraFrame, now: CameraFrame, points: readonly Vec3[]): number {
  const seen = (c: CameraFrame, p: Vec3) => {
    const d = sub(p, c.eye);
    const depth = dot(d, c.forward);
    return depth < 0.3 ? null : [normalize(c.right), normalize(c.up)].map((axis) => dot(d, axis) / (depth * c.pixelAngle));
  };
  const steps = points.flatMap((p) => {
    const [from, to] = [seen(last, p), seen(now, p)];
    return from && to ? [Math.hypot(to[0] - from[0], to[1] - from[1])] : [];
  });
  return steps.reduce((sum, s) => sum + s, 0) / Math.max(1, steps.length);
}

/** Whether a box, moved by the affine matrix at `pose[m]`, lies wholly beyond one side of the image. */
export function outOfView(view: Float32Array, pose: Float32Array, m: number, min: Vec3, max: Vec3): boolean {
  // Left, right, lower and upper side, then the plane of the camera: `side * row + w` is positive on the inside.
  for (let plane = 0; plane < 5; plane++) {
    const row = plane >> 1;
    const side = plane === 4 ? 0 : plane & 1 ? -1 : 1;
    const x = view[3] + side * view[row];
    const y = view[7] + side * view[4 + row];
    const z = view[11] + side * view[8 + row];
    // The corner of the box that lies farthest inside.
    let most = view[15] + side * view[12 + row] + x * pose[m + 12] + y * pose[m + 13] + z * pose[m + 14];
    for (let a = 0; a < 3; a++) {
      const along = x * pose[m + a * 4] + y * pose[m + a * 4 + 1] + z * pose[m + a * 4 + 2];
      most += along > 0 ? along * max[a] : along * min[a];
    }
    if (most < 0) return true;
  }
  return false;
}

/** Inverse of an affine column-major mat4 as three rows (3x4), written to `out` at `at`. */
export function writeInverseRows(m: Float32Array, i: number, out: Float32Array, at: number): void {
  const [a, b, c, d, e, f, g, h, k] = [m[i], m[i + 4], m[i + 8], m[i + 1], m[i + 5], m[i + 9], m[i + 2], m[i + 6], m[i + 10]];
  const [x, y, z] = [m[i + 12], m[i + 13], m[i + 14]];
  const A = e * k - f * h;
  const B = f * g - d * k;
  const C = d * h - e * g;
  const s = 1 / (a * A + b * B + c * C);
  const r = [A * s, (c * h - b * k) * s, (b * f - c * e) * s, B * s, (a * k - c * g) * s, (c * d - a * f) * s, C * s, (b * g - a * h) * s, (a * e - b * d) * s];
  for (let j = 0; j < 3; j++) {
    out[at + j * 4] = r[j * 3];
    out[at + j * 4 + 1] = r[j * 3 + 1];
    out[at + j * 4 + 2] = r[j * 3 + 2];
    out[at + j * 4 + 3] = -(r[j * 3] * x + r[j * 3 + 1] * y + r[j * 3 + 2] * z);
  }
}

/** The affine matrix that takes a point on a part from where it is to where it was; `m` is the part's place in both poses. */
export function movement(last: Float32Array, now: Float32Array, m: number): Float32Array {
  const back = new Float32Array(12);
  writeInverseRows(now, m, back, 0);
  const out = new Float32Array(16);
  for (let c = 0; c < 4; c++) {
    for (let r = 0; r < 4; r++) {
      for (let k = 0; k < 3; k++) out[c * 4 + r] += last[m + k * 4 + r] * back[k * 4 + c];
      if (c === 3) out[c * 4 + r] += last[m + 12 + r];
    }
  }
  return out;
}

/** From where to where along the car (z) a part's box lies in a pose. */
export function lengthwise(pose: Float32Array, m: number, min: Vec3, max: Vec3): [number, number] {
  let from = pose[m + 14];
  let to = from;
  for (let a = 0; a < 3; a++) {
    const ends = [pose[m + a * 4 + 2] * min[a], pose[m + a * 4 + 2] * max[a]];
    from += Math.min(...ends);
    to += Math.max(...ends);
  }
  return [from, to];
}

/** The farthest a corner of a part's box came since the last pose, in metres; with `body`, on top of that movement. */
export function stray(last: Float32Array, now: Float32Array, m: number, body: Float32Array | null, min: Vec3, max: Vec3): number {
  const at = (pose: Float32Array, i: number, [x, y, z]: Vec3): Vec3 =>
    [0, 1, 2].map((r) => pose[i + r] * x + pose[i + 4 + r] * y + pose[i + 8 + r] * z + pose[i + 12 + r]) as Vec3;
  let most = 0;
  for (let k = 0; k < 8; k++) {
    const corner: Vec3 = [k & 1 ? max[0] : min[0], k & 2 ? max[1] : min[1], k & 4 ? max[2] : min[2]];
    const here = at(now, m, corner);
    most = Math.max(most, Math.hypot(...sub(at(last, m, corner), body ? at(body, 0, here) : here)));
  }
  return most;
}
