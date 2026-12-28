// Where the bulbs hang.
type Vec3 = [x: number, y: number, z: number];

/** The same as in edges.wgsl. */
export const LINES = 4;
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
