// Some tubes of the mechanics are modelled inside out. The big renderer shows both sides of everything and never noticed; the
// small one leaves out what faces away, and showed the far wall from within.
import { PartId } from '../generated/abi';
import type { Welded } from './thin';

/** Where such tubes are: the feet of the brace and the ends of the silencer. Looking everywhere would take a phone seconds. */
export const TO_CHECK = new Set<number>([PartId.MonocoqueStatic, PartId.ExhaustStatic]);
/** Corners closer than this are the same, per metre. */
const STEPS = 200_000;
/** How often a piece goes round the points of its own surface, on average: half for a solid one, minus half for one inside
 * out, whatever small holes it has. A sheet, which has no inside, lies about nothing. */
const INSIDE_OUT = -0.35;
const SAMPLES = 12;

const clamped = (v: number) => Math.max(-1, v / 32767);

/** The same octahedral normal, the other way round. */
export function opposite(bits: number): number {
  const x = clamped((bits << 16) >> 16);
  const y = clamped(bits >> 16);
  // (-x, -y) lies on the other half: folded over, and folding is its own inverse.
  const fx = (1 - Math.abs(y)) * (x > 0 ? -1 : 1);
  const fy = (1 - Math.abs(x)) * (y > 0 ? -1 : 1);
  return ((Math.round(fx * 32767) & 0xffff) | (Math.round(fy * 32767) << 16)) >>> 0;
}

/** That number, for the piece with these triangles: the solid angle of all of them, seen from the middle of some. */
function woundAround(f: Float32Array, indices: Uint32Array, triangles: readonly number[]): number {
  let sum = 0;
  const corner = (i: number, k: number, c: number) => f[indices[i + k] * 3 + c];
  for (let n = 0; n < SAMPLES; n++) {
    const from = triangles[Math.floor(((n + 0.5) / SAMPLES) * triangles.length)];
    const eye = [0, 1, 2].map((c) => (corner(from, 0, c) + corner(from, 1, c) + corner(from, 2, c)) / 3);
    for (const i of triangles) {
      // From its own middle a triangle covers half of all directions, on either side: none on average.
      if (i === from) continue;
      const [a, b, c] = [0, 1, 2].map((k) => [0, 1, 2].map((j) => corner(i, k, j) - eye[j]));
      const [la, lb, lc] = [a, b, c].map((v) => Math.hypot(...v));
      const dot = (p: number[], q: number[]) => p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
      const volume = a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
      sum += Math.atan2(volume, la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb) / (2 * Math.PI);
    }
  }
  return sum / SAMPLES;
}

/** Turns every closed piece round whose triangles look inwards, in place. How many triangles that were. */
export function turnOutward({ indices, positions: f, bends, normals, kinds }: Welded): number {
  const count = kinds.length;
  // Corners at the same place are one, and pieces are what hangs together by them.
  const at = new Map<string, number>();
  const piece = new Uint32Array(count);
  for (let v = 0; v < count; v++) {
    const key = `${kinds[v]} ${Math.round(f[v * 3] * STEPS)} ${Math.round(f[v * 3 + 1] * STEPS)} ${Math.round(f[v * 3 + 2] * STEPS)}`;
    const known = at.get(key);
    if (known === undefined) at.set(key, v);
    piece[v] = known ?? v;
  }
  const root = (v: number) => {
    while (piece[v] !== v) v = piece[v] = piece[piece[v]];
    return v;
  };
  for (let i = 0; i < indices.length; i += 3) {
    piece[root(indices[i + 1])] = root(indices[i]);
    piece[root(indices[i + 2])] = root(indices[i]);
  }
  const volume = new Float64Array(count);
  const own = new Map<number, number[]>();
  for (let i = 0; i < indices.length; i += 3) {
    const r = root(indices[i]);
    // Seen from a corner of the piece itself: small numbers stay exact.
    const [a, b, c] = [0, 1, 2].map((k) => [0, 1, 2].map((j) => f[indices[i + k] * 3 + j] - f[r * 3 + j]));
    volume[r] += a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
    const list = own.get(r);
    if (list) list.push(i);
    else own.set(r, [i]);
  }
  let turned = 0;
  for (const [r, triangles] of own) {
    if (volume[r] >= 0 || woundAround(f, indices, triangles) > INSIDE_OUT) continue;
    turned += triangles.length;
    for (const i of triangles) [indices[i + 1], indices[i + 2]] = [indices[i + 2], indices[i + 1]];
    for (const v of new Set(triangles.flatMap((i) => [indices[i], indices[i + 1], indices[i + 2]]))) {
      normals[v] = opposite(normals[v]);
      for (let c = 0; c < 3; c++) bends[v * 3 + c] *= -1;
    }
  }
  return turned;
}
