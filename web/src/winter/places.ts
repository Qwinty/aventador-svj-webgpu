// Where the bulbs hang and the studs sit.
import { PartId } from '../generated/abi';

type Vec3 = [x: number, y: number, z: number];

/** The same as in edges.wgsl. */
export const LINES = 6;
export const SLICES = 192;
const OUT = 1 / 16384;
const HIGH = 1 / 32768;
/** A line of bulbs: how many, between which shares of its slices, how many of all are lit when it begins, and what a slice stands for. */
interface Row { bulbs: number; from: number; to: number; begins: number; place(along: number, out: number, y: number): Vec3; away(along: number): Vec3 }
const splitterAngle = (along: number) => along * 4 - 2;
const ROWS: readonly Row[] = [
  {
    bulbs: 25, from: 0.18, to: 0.82, begins: 0,
    place: (a, out, y) => [Math.sin(splitterAngle(a)) * out, y, 1.45 + Math.cos(splitterAngle(a)) * out],
    away: (a) => [Math.sin(splitterAngle(a)), 0, Math.cos(splitterAngle(a))],
  },
  { bulbs: 13, from: 0.09, to: 0.93, begins: 0.4, place: (a, out, y) => [out, y, a * 2 - 1], away: () => [1, 0, 0] },
  { bulbs: 13, from: 0.09, to: 0.93, begins: 0.4, place: (a, out, y) => [-out, y, a * 2 - 1], away: () => [-1, 0, 0] },
  { bulbs: 15, from: 0.1, to: 0.9, begins: 0.68, place: (a, out, y) => [a * 2 - 1, y, -out], away: () => [0, 0, -1] },
];
/** All of them. */
export const BULBS = ROWS.reduce((sum, { bulbs }) => sum + bulbs, 0);
/** How far the middle of a drop stands off its edge, and how much of that is upwards. */
const OFF = 0.015;
const UP = 0.55;
/** Red, green, blue, amber, warm white. */
const COLOURS = [[6.5, 0.22, 0.12], [0.18, 2.9, 0.45], [0.22, 0.85, 6.5], [6, 2.3, 0.25], [4.6, 3.3, 1.9]] as const;
const BULB_WORDS = 12;

/** The middle value of the slices around `i` that hold something: a corner that sticks out is no edge. */
function around(row: Uint32Array, i: number, value: (word: number) => number): number {
  for (let reach = 3; reach < row.length; reach += 3) {
    const found = Array.from(row.subarray(Math.max(0, i - reach), i + reach + 1)).filter((word) => word > 0).map(value).sort((a, b) => a - b);
    if (found.length > 2) return found[found.length >> 1];
  }
  throw new Error('Winter found no edge for its bulbs.');
}

export interface Places { words: ArrayBuffer; count: number }

/** `Bulb` in winter.wgsl, out of what edges.wgsl found. */
export function bulbsAlong(farthest: Uint32Array): Places {
  const words = new ArrayBuffer(BULBS * BULB_WORDS * 4);
  const [f, u] = [new Float32Array(words), new Uint32Array(words)];
  const side = Math.sqrt(1 - UP * UP);
  const starts: number[] = [];
  const found = (line: number) => farthest.subarray(line * SLICES, (line + 1) * SLICES);
  /** Both sills are alike: where one has no corner on its edge, the other may. */
  const edgeOf = (line: number) => (line === 1 || line === 2 ? found(1).map((word, i) => Math.max(word, found(2)[i])) : found(line));
  let k = 0;
  for (const [line, { bulbs, from, to, begins, place, away }] of ROWS.entries()) {
    starts.push(k);
    const first = k;
    const row = edgeOf(line);
    for (let i = 0; i < bulbs; i++, k++) {
      const along = from + ((to - from) * i) / (bulbs - 1);
      const slice = Math.floor(along * SLICES);
      const edge = place(along, around(row, slice, (word) => (word >>> 16) * OUT), around(row, slice, (word) => (word & 0xffff) * HIGH));
      const axis = away(along).map((a, xyz) => a * side + (xyz === 1 ? UP : 0));
      const at = k * BULB_WORDS;
      f.set(edge.map((e, xyz) => e + axis[xyz] * OFF), at);
      u[at + 3] = first;
      f.set(axis, at + 4);
      u[at + 7] = first + bulbs - 1;
      // No two neighbours alike.
      f.set(COLOURS[(k * 2 + Math.floor(k / COLOURS.length)) % COLOURS.length], at + 8);
      // The sills light up from the front, splitter and wing from their middle.
      const share = i / (bulbs - 1);
      f[at + 11] = begins + 0.32 * (line === 1 || line === 2 ? 1 - share : Math.abs(share * 2 - 1));
    }
  }
  starts.forEach((start, line) => { u[line * BULB_WORDS + 3] |= start << 16; });
  return { words, count: BULBS };
}

/** Lengths of the pitches of the tread, one after the other: `PITCHES` in crates/svj-geom/src/wheels/tyre/tread.rs, backwards as there. */
const PITCHES = [
  195, 190, 180, 185, 205, 210, 175, 175, 220, 193, 182, 205, 223, 212, 175, 182, 175, 185, 218, 195, 200, 185, 230, 205, 240, 205, 175, 185, 205, 245, 215,
  185, 215, 240, 200, 175, 190, 230, 195,
].reverse();
/** Places in blocks, clear of grooves and slots: across the tread as a share of the way to its edge, with outside positive, and along the
 * pitch. All over the tread, as on a tyre made for ice; the outermost sit where it begins to round, none on the wall. */
const ACROSS = [[0.95, 0.55], [0.8, 0.25], [0.65, 0.7], [0.4, 0.25], [0.07, 0.62], [-0.04, 0.92], [-0.385, 0.15], [-0.71, 0.42], [-0.82, 0.96], [-0.95, 0.5]] as const;
/** No pitch is like the next: by how much its studs sit elsewhere, across (as a share) and along. So no two stand behind each other. */
const UNEVEN = [[0, 0], [-0.045, 0.03], [0.015, -0.035], [-0.02, 0.015], [0.03, -0.02]] as const;
/** Front left, front right, rear left, rear right: where the shoulder lies, the hub, and the slices of edges.wgsl with this tread. */
const WHEELS = [0, 1, 2, 3].map((i) => {
  const [front, side] = [i < 2, i % 2 === 0 ? 1 : -1];
  return { side, edge: front ? 0.117 : 0.166, hub: [side * (front ? 0.86 : 0.84), front ? 0.322 : 0.346, front ? 1.35 : -1.35], line: front ? 4 : 5 };
});
/** Slices to a metre. */
const FINE = 2.5 * SLICES;

/** How far the tread reaches at a place across it. Where a rib is smooth it has no corner in a slice, and what was found there is one of the
 * groove or of the rim deep below: only what lies on the outer hull is tread. Both halves are alike. */
function crown(row: Uint32Array, edge: number): (z: number) => number {
  // Its middle reaches farthest.
  const hull: [z: number, r: number][] = [[0, (row.reduce((x, y) => Math.max(x, y)) >>> 16) * OUT]];
  const last = Math.ceil(edge * 1.04 * FINE);
  for (let i = 0; i <= last; i++) {
    const r = (Math.max(row[SLICES / 2 + i], row[SLICES / 2 - 1 - i]) >>> 16) * OUT;
    const z = (i + 0.5) / FINE;
    for (let n = hull.length; n > 1; n--) {
      const [[z0, r0], [z1, r1]] = [hull[n - 2], hull[n - 1]];
      if ((r1 - r0) * (z - z0) > (r - r0) * (z1 - z0)) break;
      hull.pop();
    }
    hull.push([z, r]);
  }
  return (across) => {
    const z = Math.abs(across);
    const k = Math.min(Math.max(hull.findIndex((h) => h[0] >= z), 1), hull.length - 1);
    const [[z0, r0], [z1, r1]] = [hull[k - 1], hull[k]];
    return r0 + ((r1 - r0) * Math.max(z - z0, 0)) / (z1 - z0);
  };
}

/** `Stud` in winter.wgsl, out of what edges.wgsl found. */
export function studsOf(farthest: Uint32Array): Places {
  const count = WHEELS.length * PITCHES.length * ACROSS.length;
  const words = new ArrayBuffer(count * 32);
  const [f, u] = [new Float32Array(words), new Uint32Array(words)];
  const round = PITCHES.reduce((a, b) => a + b, 0);
  let k = 0;
  for (const [wheel, { side, edge, hub, line }] of WHEELS.entries()) {
    const row = farthest.subarray(line * SLICES, (line + 1) * SLICES);
    const radius = crown(row, edge);
    const kinds = UNEVEN.map((_, kind) => ACROSS.map(([across, along], i) => {
      // Neighbours in a pitch differ too.
      const [aside, on] = UNEVEN[(kind + i) % UNEVEN.length];
      const z = Math.sign(across) * (Math.abs(across) + aside) * edge;
      return { z, along: along + on, r: radius(z), slope: (radius(z - 0.006) - radius(z + 0.006)) / 0.012 };
    }));
    let begin = 0;
    for (const [i, pitch] of PITCHES.entries()) {
      for (const { z, along, r, slope } of kinds[i % kinds.length]) {
        const angle = ((begin + along * pitch) / round) * 2 * Math.PI;
        const [c, s] = [Math.cos(angle), Math.sin(angle)];
        const long = Math.hypot(1, slope);
        f.set([hub[0] + z * side, hub[1] + s * r, hub[2] - side * c * r], k * 8);
        u[k * 8 + 3] = PartId.WheelSpin + wheel;
        f.set([(slope / long) * side, s / long, (-side * c) / long], k * 8 + 4);
        k++;
      }
      begin += pitch;
    }
  }
  return { words, count };
}
