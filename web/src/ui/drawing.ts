// Draws finished parts as line drawings: outlines, edges and creases, with what lies behind left out. Runs in a worker of its
// own, so neither the page nor the parts still being built wait for it.
import type { CameraState, Vec3 } from '../contracts';
import { MaterialId } from '../generated/abi';
import { cameraFrame } from '../gpu/math';

export interface Mesh {
  /** 32-byte SurfaceVertex records. */
  vertices: Uint32Array<ArrayBuffer>;
  indices: Uint32Array<ArrayBuffer>;
}

/** The part of the picture the car can cover, in pixels. Nothing is computed outside. */
export interface Sheet { x: number; y: number; width: number; height: number; viewProjection: Float32Array; full: readonly [number, number]; /** How far to the front a point is: of the eye, and per metre away from it straight ahead, at the right and at the upper edge. */ ahead: readonly [number, number, number, number] }
/** What is nearest at each point, at twice the resolution: one over the distance (0: nothing), and which way it faces. */
export interface Depths { near: Float32Array; facing: Uint32Array }
/** Points, or pixels, the last ones included. Empty: `x1` lies before `x0`. */
export interface Box { x0: number; y0: number; x1: number; y1: number }
/** The lines run between the points of `Depths`: ink, 0 to 255, between a point and the next one to its right, and the one below. */
export interface Cracks { right: Uint8Array; below: Uint8Array }

/** Points per pixel, each way. */
export const FINE = 2;
/** Points across. */
const WIDE = 12;
/** Around the whole car, in metres. */
const CAR: readonly [Vec3, Vec3] = [[-1.15, 0, -2.4], [1.15, 1.2, 2.6]];
/** One looks through these. */
const isGlass = new Uint8Array(256);
for (const id of [MaterialId.window_glass, MaterialId.window_glass_tinted, MaterialId.door_glass, MaterialId.engine_glass, MaterialId.lamp_lens_clear, MaterialId.lamp_lens_red]) isGlass[id] = 1;
/** Neighbouring faces that turn by less than this belong to one curved surface: cosines where a line begins and is full. */
const [CREASE_FROM, CREASE_FULL] = [0.94, 0.7];
/** A step in distance as a share of it, for the same. */
const [STEP_FROM, STEP_FULL] = [0.003, 0.01];
/** A crease is drawn thinner than an outline. */
const CREASE_INK = 0.5;

export function sheetFor(camera: CameraState, width: number, height: number): Sheet {
  const { viewProjection: m, eye, forward, right, up } = cameraFrame(camera, width, height);
  const rest = { viewProjection: m, full: [width, height], ahead: [eye[2], forward[2], right[2], up[2]] } as const;
  let [x0, y0, x1, y1] = [width, height, 0, 0];
  for (let k = 0; k < 8; k++) {
    const [x, y, z] = CAR[0].map((low, i) => ((k >> i) & 1 ? CAR[1][i] : low));
    const w = m[3] * x + m[7] * y + m[11] * z + m[15];
    // A corner behind the camera: the whole picture.
    if (w <= 0) return { x: 0, y: 0, width, height, ...rest };
    const px = (0.5 + (0.5 * (m[0] * x + m[4] * y + m[8] * z + m[12])) / w) * width;
    const py = (0.5 - (0.5 * (m[1] * x + m[5] * y + m[9] * z + m[13])) / w) * height;
    [x0, y0, x1, y1] = [Math.min(x0, px), Math.min(y0, py), Math.max(x1, px), Math.max(y1, py)];
  }
  [x0, y0, x1, y1] = [Math.max(0, Math.floor(x0) - 2), Math.max(0, Math.floor(y0) - 2), Math.min(width, Math.ceil(x1) + 2), Math.min(height, Math.ceil(y1) + 2)];
  return { x: x0, y: y0, width: Math.max(1, x1 - x0), height: Math.max(1, y1 - y0), ...rest };
}

export const allOf = ({ width, height }: Sheet): Box => ({ x0: 0, y0: 0, x1: width * FINE - 1, y1: height * FINE - 1 });

export function emptyDepths({ width, height }: Sheet): Depths {
  const points = width * height * FINE * FINE;
  return { near: new Float32Array(points), facing: new Uint32Array(points) };
}

/** A unit vector as three signed bytes. */
function packed(x: number, y: number, z: number): number {
  const k = 127 / (Math.sqrt(x * x + y * y + z * z) || 1);
  return ((x * k) & 255) | (((y * k) & 255) << 8) | (((z * k) & 255) << 16);
}

/** Puts a mesh in front of or behind what is there, and says where. */
export function addMesh({ vertices, indices }: Mesh, sheet: Sheet, { near, facing }: Depths): Box {
  const m = sheet.viewProjection;
  const [width, height] = [sheet.width * FINE, sheet.height * FINE];
  const [fullWidth, fullHeight, left, top] = [sheet.full[0] * FINE, sheet.full[1] * FINE, sheet.x * FINE, sheet.y * FINE];
  const box: Box = { x0: width, y0: height, x1: 0, y1: 0 };
  const p = new Float32Array(vertices.buffer, vertices.byteOffset, vertices.length);
  const count = vertices.length / 8;
  // Place on the picture, and one over the distance, which is linear there.
  const at = new Float32Array(count * 3);
  // The first point to the right of it, and the first one below.
  const [column, row] = [new Int32Array(count), new Int32Array(count)];
  for (let v = 0, i = 0, o = 0; v < count; v++, i += 8, o += 3) {
    const x = p[i], y = p[i + 1], z = p[i + 2];
    const k = 1 / (m[3] * x + m[7] * y + m[11] * z + m[15]);
    at[o] = (0.5 + 0.5 * (m[0] * x + m[4] * y + m[8] * z + m[12]) * k) * fullWidth - left;
    at[o + 1] = (0.5 - 0.5 * (m[1] * x + m[5] * y + m[9] * z + m[13]) * k) * fullHeight - top;
    at[o + 2] = k;
    column[v] = Math.ceil(at[o] - 0.5);
    row[v] = Math.ceil(at[o + 1] - 0.5);
  }
  for (let t = 0; t < indices.length; t += 3) {
    const i0 = indices[t], i1 = indices[t + 1], i2 = indices[t + 2];
    const c0 = column[i0], c1 = column[i1], c2 = column[i2];
    const r0 = row[i0], r1 = row[i1], r2 = row[i2];
    // Many are so small that they lie between the points.
    if ((c0 === c1 && c0 === c2) || (r0 === r1 && r0 === r2)) continue;
    let x0 = c0 < c1 ? c0 : c1, x1 = c0 < c1 ? c1 : c0, y0 = r0 < r1 ? r0 : r1, y1 = r0 < r1 ? r1 : r0;
    if (c2 < x0) x0 = c2; else if (c2 > x1) x1 = c2;
    if (r2 < y0) y0 = r2; else if (r2 > y1) y1 = r2;
    x1--;
    y1--;
    if (x0 < 0) x0 = 0;
    if (y0 < 0) y0 = 0;
    if (x1 >= width) x1 = width - 1;
    if (y1 >= height) y1 = height - 1;
    if (x0 > x1 || y0 > y1) continue;
    const a = i0 * 3, b = i1 * 3, c = i2 * 3;
    const ax = at[a], ay = at[a + 1], az = at[a + 2], bx = at[b], by = at[b + 1], bz = at[b + 2], cx = at[c], cy = at[c + 1], cz = at[c + 2];
    if (!(az > 0 && bz > 0 && cz > 0)) continue;
    const area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    if (area === 0 || isGlass[vertices[i0 * 8 + 7] & 0xff] === 1) continue;
    if (x0 < box.x0) box.x0 = x0;
    if (y0 < box.y0) box.y0 = y0;
    if (x1 > box.x1) box.x1 = x1;
    if (y1 > box.y1) box.y1 = y1;
    const k = 1 / area;
    const most = Math.max(az, bz, cz);
    const ux = (by - cy) * k, uy = (cx - bx) * k, vx = (cy - ay) * k, vy = (ax - cx) * k;
    let face = 0;
    // Where a row enters and leaves is reckoned for wide ones; the last word is had by the test of each point, or gaps would open
    // between neighbours.
    const wide = x1 - x0 > WIDE;
    const wx = -ux - vx, ku = 1 / ux, kv = 1 / vx, kw = 1 / wx, tu = cx - 1.5;
    for (let y = y0; y <= y1; y++) {
      const dy = y + 0.5 - cy;
      const u0 = uy * dy, v0 = vy * dy;
      let from = x0, to = x1;
      if (wide) {
        const a0 = tu - u0 * ku, b0 = tu - v0 * kv, c0 = tu - (1 - u0 - v0) * kw;
        if (ux > 0) from = Math.max(from, Math.ceil(a0)); else if (ux < 0) to = Math.min(to, Math.ceil(a0) + 2);
        if (vx > 0) from = Math.max(from, Math.ceil(b0)); else if (vx < 0) to = Math.min(to, Math.ceil(b0) + 2);
        if (wx > 0) from = Math.max(from, Math.ceil(c0)); else if (wx < 0) to = Math.min(to, Math.ceil(c0) + 2);
      }
      for (let x = from, i = y * width + from; x <= to; x++, i++) {
        if (near[i] >= most) continue;
        const dx = x + 0.5 - cx;
        const u = ux * dx + u0, v = vx * dx + v0, w = 1 - u - v;
        if (u < 0 || v < 0 || w < 0) continue;
        const here = u * az + v * bz + w * cz;
        if (here <= near[i]) continue;
        if (face === 0) {
          const o = i0 * 8, e = i1 * 8, f = i2 * 8;
          const ex = p[e] - p[o], ey = p[e + 1] - p[o + 1], ez = p[e + 2] - p[o + 2], fx = p[f] - p[o], fy = p[f + 1] - p[o + 1], fz = p[f + 2] - p[o + 2];
          face = packed(ey * fz - ez * fy, ez * fx - ex * fz, ex * fy - ey * fx);
        }
        near[i] = here;
        facing[i] = face;
      }
    }
  }
  return box;
}

/** The points at which something new in `box` can have changed a line, the last ones included: a line looks at the points beside
 *  its own two. */
export function around({ x0, y0, x1, y1 }: Box, sheet: Sheet): Box {
  return { x0: Math.max(1, x0 - 2), y0: Math.max(1, y0 - 2), x1: Math.min(sheet.width * FINE - 3, x1 + 1), y1: Math.min(sheet.height * FINE - 3, y1 + 1) };
}

/** The pixels, the last ones included, in which the lines `around` a box lie. */
export function pixelsOf(box: Box, sheet: Sheet): Box {
  const { x0, y0, x1, y1 } = around(box, sheet);
  return { x0: Math.floor(x0 / FINE), y0: Math.floor(y0 / FINE), x1: Math.floor((x1 + 1) / FINE), y1: Math.floor((y1 + 1) / FINE) };
}

/** Moves what `from` has in `box` into `to`, in front of or behind what is there, and leaves `from` empty. */
export function moveDepths(from: Depths, to: Depths, { width }: Sheet, { x0, y0, x1, y1 }: Box): void {
  for (let y = y0; y <= y1; y++) {
    for (let i = y * width * FINE + x0, end = i + x1 - x0; i <= end; i++) {
      const here = from.near[i];
      if (here === 0) continue;
      from.near[i] = 0;
      if (here <= to.near[i]) continue;
      to.near[i] = here;
      to.facing[i] = from.facing[i];
    }
  }
}

export function emptyCracks({ width, height }: Sheet): Cracks {
  const points = width * height * FINE * FINE;
  return { right: new Uint8Array(points), below: new Uint8Array(points) };
}

/** Finds the lines anew `around` a box in which `depths` have changed. */
export function findCracks({ near, facing }: Depths, sheet: Sheet, box: Box, cracks: Cracks): void {
  const width = sheet.width * FINE;
  const { right, below } = cracks;
  /** Ink between a point at `a` and the next one in a direction `by`, at `b`. */
  const compare = (i: number, by: number, a: number, b: number): number => {
    if (a === 0 || b === 0) return a === b ? 0 : 255;
    // One over the distance is linear along a plane: how far off is each from where the plane on the other side leads?
    const before = near[i - by], after = near[i + by + by];
    const step = Math.min(Math.abs(before > 0 ? b - 2 * a + before : b - a), Math.abs(after > 0 ? a - 2 * b + after : a - b));
    let ink = step > STEP_FROM * a ? Math.min(1, (step / a - STEP_FROM) / (STEP_FULL - STEP_FROM)) : 0;
    const f = facing[i], g = facing[i + by];
    if (f !== g) {
      const turn = Math.abs((f << 24 >> 24) * (g << 24 >> 24) + (f << 16 >> 24) * (g << 16 >> 24) + (f << 8 >> 24) * (g << 8 >> 24)) / 16129;
      if (turn < CREASE_FROM) ink = Math.max(ink, CREASE_INK * Math.min(1, (CREASE_FROM - turn) / (CREASE_FROM - CREASE_FULL)));
    }
    return Math.round(ink * 255);
  };
  const { x0, y0, x1, y1 } = around(box, sheet);
  for (let y = y0; y <= y1; y++) {
    let i = y * width + x0;
    let here = near[i];
    for (const end = i + x1 - x0; i <= end; i++) {
      const next = near[i + 1], down = near[i + width];
      const empty = here === 0 && next === 0 && down === 0;
      right[i] = empty ? 0 : compare(i, 1, here, next);
      below[i] = empty ? 0 : compare(i, width, here, down);
      here = next;
    }
  }
}

/** Alpha of the ink for the pixels of a box, row by row. */
export function inkOf({ right, below }: Cracks, sheet: Sheet, { x0, y0, x1, y1 }: Box): Uint8Array<ArrayBuffer> {
  const width = sheet.width * FINE;
  const ink = new Uint8Array((x1 - x0 + 1) * (y1 - y0 + 1));
  for (let y = y0, o = 0; y <= y1; y++) {
    for (let x = x0, i = (y * width + x) * FINE; x <= x1; x++, i += FINE, o++) {
      // Each of the four points is as dark as the darkest of the lines beside it.
      const down = i + width;
      const [a, b, c, d] = [right[i], right[down], below[i], below[i + 1]];
      const [a0, a1, b0, b1, c1, d1] = [i > 0 ? right[i - 1] : 0, right[i + 1], right[down - 1], right[down + 1], below[down], below[down + 1]];
      const [c0, d0] = i >= width ? [below[i - width], below[i + 1 - width]] : [0, 0];
      if ((a | b | c | d | a0 | a1 | b0 | b1 | c0 | c1 | d0 | d1) === 0) continue;
      ink[o] = Math.round((Math.max(a, c, a0, c0) + Math.max(a, d, a1, d0) + Math.max(b, c, b0, c1) + Math.max(b, d, b1, d1)) / 4);
    }
  }
  return ink;
}
