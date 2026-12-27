// When each line of the drawing appears. Edges are joined into long strokes, and each is drawn from its front end to its rear end.
// What is short or lies close together, treads and meshes, is not drawn piece by piece, which sparkles: it comes up softly where a
// long stroke has passed. Every pixel gets one number, and reveal-worker.ts only compares it with the clock. No DOM here.
import { bezier } from '../curve';
import { around, FINE, pixelsOf, type Box, type Cracks, type Depths, type Sheet } from './drawing';

/** Of a pixel's 16 bits the highest one says that it comes up softly, the others when: a share of so many seconds. */
export const SOFTLY = 0x8000;
export const MOMENTS = 0x7fff;
export const RANGE = 2.6;
/** Seconds within which a line comes up behind the hand, and within which an area does. */
export const SOFT = { line: 0.07, area: 0.55 };

/** Lines are followed in this order, so that faint ones that touch it do not cut an outline into pieces: against the empty
 *  background, then those with at least so much ink. Fainter ones are never part of a stroke. */
const FOLLOWED = [Infinity, 190, 40];
/** A stroke's direction at its end is taken from so many steps. */
const TANGENT = 20;
/** Where strokes meet, one goes on into the other if it turns by less than this (cosine). */
const GOES_ON = 0.55;
/** So far apart, in points, two ends in line still are one stroke. */
const GAP = 24;
/** Pixels. Longer strokes are drawn; if there is none, those half as long as the longest. */
const LONG = 110;
/** The net over the drawing on which it is noted how much lies beside each other and when a stroke has passed: points. */
const CELL = 16;
/** Steps of line per cell, on average over 3 x 3 cells. One straight line has 5; from here on it is a pattern. */
const DENSE = 34;
/** A stroke goes on through a pattern for so many steps. */
const THROUGH = 60;
/** Seconds: of a stroke by its length, of the start of the strokes from front to rear, from a stroke to what lies beside it, to
 *  the next cell of the net, and of all. */
const SHORTEST = 0.35;
const LONGEST = 1.6;
const LONGEST_AT = 1400;
const LEAD = 0.45;
const FOLLOW = 0.1;
const NEXT = 0.02;
const TRIM_S = 1.9;

/** Metres to the front of what is seen at a point, by the nearer side of a line. */
function frontOf({ near }: Depths, sheet: Sheet, i: number, j: number): number {
  const width = sheet.width * FINE;
  const k = near[j] > near[i] ? j : i;
  const { ahead: [eye, forward, right, up], full } = sheet;
  const x = ((k % width) + 0.5) / FINE + sheet.x, y = (Math.floor(k / width) + 0.5) / FINE + sheet.y;
  return eye + (forward + right * ((2 * x) / full[0] - 1) + up * (1 - (2 * y) / full[1])) / near[k];
}

/** Pieces of line between two crossings or ends, and how they go on. */
interface Pieces {
  /** Lines one after another, each as twice its point, plus one if it lies below. */
  lines: Uint32Array;
  /** The corner each of them leads to. */
  corners: Uint32Array;
  /** Where each piece begins in both; one more than there are pieces. */
  from: number[];
  /** The corner each piece starts at. */
  first: number[];
  /** By end (twice the piece, plus one for its far end): the end it goes on at, or -1. */
  next: Int32Array;
}

/** Two bytes per point, all empty between two calls: making them anew for every part would take longer than the work itself.
 *  `open`: what of the present level leads from a point, 1 the line to its right, 2 the one below. `left`: what of that is not
 *  part of a piece yet. */
interface Room { open: Uint8Array; left: Uint8Array }

/** `seen`: lines that are there already are left out. */
function piecesOf({ right, below }: Cracks, seen: Cracks | null, { near }: Depths, sheet: Sheet, box: Box, { open, left }: Room): Pieces {
  const width = sheet.width * FINE;
  const levels: number[][] = FOLLOWED.map(() => []);
  let count = 0;
  /** Each as twice its point, plus one if it lies below. */
  const sort = (line: number, ink: number, i: number, j: number) => {
    const level = ink < FOLLOWED[2] ? -1 : near[i] === 0 || near[j] === 0 ? 0 : ink >= FOLLOWED[1] ? 1 : 2;
    if (level < 0) return;
    levels[level].push(line);
    count++;
  };
  const { x0, y0, x1, y1 } = around(box, sheet);
  for (let y = y0; y <= y1; y++) {
    for (let i = y * width + x0, end = i + x1 - x0; i <= end; i++) {
      if (right[i] > 0 && !(seen && seen.right[i] > 0)) sort(i * 2, right[i], i, i + 1);
      if (below[i] > 0 && !(seen && seen.below[i] > 0)) sort(i * 2 + 1, below[i], i, i + width);
    }
  }
  // The corner `c` is the upper left one of point `c`. The line to the right of a point leads from corner i + 1 down, the one below
  // it from corner i + width to the right.
  const degree = (c: number) => (open[c - width - 1] & 1) + (open[c - 1] & 1) + ((open[c - width - 1] & 2) >> 1) + ((open[c - width] & 2) >> 1);
  const lines = new Uint32Array(count);
  const corners = new Uint32Array(count);
  const [from, first]: [number[], number[]] = [[], []];
  let n = 0;
  /** Takes a line that leads away from a corner, if one is left. */
  const step = (c: number): number => {
    if (left[c - 1] & 1) { left[c - 1] &= ~1; lines[n] = (c - 1) * 2; return c + width; }
    if (left[c - width] & 2) { left[c - width] &= ~2; lines[n] = (c - width) * 2 + 1; return c + 1; }
    if (left[c - width - 1] & 1) { left[c - width - 1] &= ~1; lines[n] = (c - width - 1) * 2; return c - width; }
    if (left[c - width - 1] & 2) { left[c - width - 1] &= ~2; lines[n] = (c - width - 1) * 2 + 1; return c - 1; }
    return -1;
  };
  const walk = (start: number, through: boolean) => {
    for (;;) {
      const begun = n;
      let c = step(start);
      if (c < 0) return;
      from.push(begun);
      first.push(start);
      for (;;) {
        corners[n++] = c;
        if (c === start || degree(c) !== 2) break;
        c = step(c);
        if (c < 0) break;
      }
      if (through) return;
    }
  };
  for (const level of levels) {
    for (const line of level) open[line >> 1] |= left[line >> 1] |= 1 << (line & 1);
    const each = (visit: (c: number) => void) => {
      for (const line of level) {
        if (!(left[line >> 1] & (1 << (line & 1)))) continue;
        visit((line >> 1) + (line & 1 ? width : 1));
        visit((line >> 1) + width + 1);
      }
    };
    each((c) => { if (degree(c) !== 2) walk(c, false); });
    // Only closed ones are left.
    each((c) => walk(c, true));
    for (const line of level) open[line >> 1] = 0;
  }
  from.push(n);
  return { lines, corners, from, first, next: new Int32Array(first.length * 2).fill(-1) };
}

/** Which way a piece leaves through each of its ends, as unit vectors, and where it ends. */
function endsOf({ corners, from, first }: Pieces, width: number) {
  const ends = first.length * 2;
  const [x, y, dx, dy] = [0, 1, 2, 3].map(() => new Float32Array(ends));
  for (let e = 0; e < ends; e++) {
    const piece = e >> 1;
    const [begin, end] = [from[piece], from[piece + 1]];
    const far = e & 1;
    const at = far ? corners[end - 1] : first[piece];
    const inner = far ? (end - 1 - TANGENT >= begin ? corners[end - 1 - TANGENT] : first[piece]) : corners[Math.min(end - 1, begin + TANGENT - 1)];
    x[e] = at % width;
    y[e] = Math.floor(at / width);
    const [u, v] = [x[e] - (inner % width), y[e] - Math.floor(inner / width)];
    const k = 1 / (Math.hypot(u, v) || 1);
    dx[e] = u * k;
    dy[e] = v * k;
  }
  return { x, y, dx, dy };
}

/** Joins pieces to strokes: straight on over crossings, then over small gaps. */
function join(pieces: Pieces, width: number): void {
  const { x, y, dx, dy } = endsOf(pieces, width);
  const { next, from } = pieces;
  const straight = (a: number, b: number) => -(dx[a] * dx[b] + dy[a] * dy[b]);
  const best = (among: number[], fits: (a: number, b: number) => number) => {
    const pairs: [number, number, number][] = [];
    for (let i = 0; i < among.length; i++) {
      for (let j = i + 1; j < among.length; j++) {
        if (among[i] >> 1 === among[j] >> 1) continue;
        const good = fits(among[i], among[j]);
        if (good > 0) pairs.push([good, among[i], among[j]]);
      }
    }
    for (const [, a, b] of pairs.sort((p, q) => q[0] - p[0])) if (next[a] < 0 && next[b] < 0) [next[a], next[b]] = [b, a];
  };
  const grouped = (ends: Iterable<number>, key: (e: number) => number) => {
    const groups = new Map<number, number[]>();
    for (const e of ends) {
      const k = key(e);
      const group = groups.get(k);
      if (group) group.push(e); else groups.set(k, [e]);
    }
    return groups;
  };
  for (const group of grouped(next.keys(), (e) => y[e] * width + x[e]).values()) if (group.length > 1) best(group, (a, b) => straight(a, b) - GOES_ON);
  // Two grids, so that a gap over the border of one lies within the other.
  for (const shift of [0, GAP]) {
    const free = [...next.keys()].filter((e) => next[e] < 0 && from[(e >> 1) + 1] - from[e >> 1] > TANGENT / 2);
    const cell = (v: number) => Math.floor((v + shift) / (2 * GAP));
    for (const group of grouped(free, (e) => cell(y[e]) * 65536 + cell(x[e])).values()) {
      if (group.length < 2 || group.length > 24) continue;
      best(group, (a, b) => {
        const [u, v] = [x[b] - x[a], y[b] - y[a]];
        const apart = Math.hypot(u, v);
        const inLine = apart < 3 ? 1 : (dx[a] * u + dy[a] * v) / apart;
        return apart <= GAP && inLine > 0.75 && straight(a, b) > 0.8 ? 1 + straight(a, b) - apart / GAP : 0;
      });
    }
  }
}

/** `lines` in the order in which they are drawn. */
interface Stroke { lines: Uint32Array; length: number; start: number; seconds: number }

/** The hand sets off softly and settles slowly. The time of a place on the way, both from 0 to 1. */
const INVERSE = Array.from({ length: 257 }, (_, i) => bezier(0.2, 0.35, 1, 0.3)(i / 256));
/** When its line `k` is drawn. */
const timeOf = ({ start, seconds, lines }: Stroke, k: number) => start + seconds * INVERSE[Math.round((256 * k) / lines.length)];

/** For each cell of the net: whether its lines make a pattern with those around it. */
function crowded(lines: Uint32Array, cellOf: (line: number) => number, across: number, down: number): (line: number) => boolean {
  const count = new Uint16Array(across * down);
  for (const line of lines) count[cellOf(line)]++;
  const dense = new Uint8Array(count.length);
  for (let y = 1; y < down - 1; y++) {
    for (let c = y * across + 1; c < (y + 1) * across - 1; c++) {
      let sum = 0;
      for (const row of [c - across, c, c + across]) sum += count[row - 1] + count[row] + count[row + 1];
      dense[c] = sum > 9 * DENSE ? 1 : 0;
    }
  }
  return (line) => dense[cellOf(line)] === 1;
}

/** The strokes that are drawn along their length: the long ones outside of patterns. */
function drawn({ lines, corners, from, first, next }: Pieces, front: (line: number) => number, isDense: (line: number) => boolean): Stroke[] {
  const used = new Uint8Array(from.length);
  const paths: { path: Uint32Array; closed: boolean }[] = [];
  const room = new Uint32Array(lines.length);
  let filled = 0;
  let longest = 0;
  for (let p = 0; p + 1 < from.length; p++) {
    if (used[p]) continue;
    // Back to where it begins; round once if it is closed.
    let e = p * 2;
    while (next[e] >= 0 && next[e] >> 1 !== p) e = next[e] ^ 1;
    const begun = filled;
    for (let at = next[e] >= 0 ? p * 2 : e; ;) {
      const [begin, end] = [from[at >> 1], from[(at >> 1) + 1]];
      for (let k = begin; k < end; k++) room[filled++] = lines[at & 1 ? end - 1 - (k - begin) : k];
      used[at >> 1] = 1;
      const on = next[at ^ 1];
      if (on < 0 || used[on >> 1]) break;
      at = on;
    }
    // Where it runs through a pattern for long, it ends and begins anew behind it.
    const path = room.subarray(begun, filled);
    let [start, dense] = [0, 0];
    const end = (at: number) => {
      if (at <= start) return;
      longest = Math.max(longest, at - start);
      paths.push({ path: path.subarray(start, at), closed: at - start === path.length && (next[e] >= 0 || corners[from[p + 1] - 1] === first[p]) });
    };
    for (let k = 0; k < path.length; k++) {
      if (isDense(path[k])) {
        dense++;
        continue;
      }
      if (dense > THROUGH || dense === k) {
        end(k - dense);
        start = k;
      }
      dense = 0;
    }
    end(path.length - dense);
  }

  const strokes: Stroke[] = [];
  const add = (path: Uint32Array) => {
    if (path.length > 0) strokes.push({ lines: path, length: path.length / FINE, start: 0, seconds: 0 });
  };
  /** Which line of a path lies farthest to the front (1) or to the rear (-1). */
  const farthest = (path: Uint32Array, way: number) => {
    let [found, most] = [0, -Infinity];
    for (let k = 0; k < path.length; k++) {
      const here = way * front(path[k]);
      if (here > most) [found, most] = [k, here];
    }
    return found;
  };
  const least = Math.min(LONG * FINE, longest / 2);
  for (const { path, closed } of paths) {
    if (path.length <= least) continue;
    // All of them move away from the nose, so that together they go one way: a long one from its foremost point to both sides.
    if (path.length > 2 * LONG * FINE) {
      const foremost = farthest(path, 1);
      if (closed) {
        // Two arms that meet where it is farthest to the rear.
        const round = new Uint32Array(path.length);
        round.set(path.subarray(foremost));
        round.set(path.subarray(0, foremost), path.length - foremost);
        const last = farthest(round, -1);
        add(round.slice(0, last));
        add(round.slice(last).reverse());
        continue;
      }
      if (foremost > LONG * FINE && path.length - foremost > LONG * FINE) {
        add(path.slice(0, foremost).reverse());
        add(path.slice(foremost));
        continue;
      }
    }
    add(front(path[0]) < front(path[path.length - 1]) ? path.slice().reverse() : path);
  }
  return strokes;
}

export class Strokes {
  private readonly room: Room;
  private readonly width: number;
  /** Cells across and down. */
  private readonly net: readonly [number, number];
  /** Per pixel: the answer, and how strong the line is that gave it. */
  private readonly at: Uint16Array<ArrayBuffer>;
  private readonly best: Uint8Array;

  constructor(private readonly sheet: Sheet) {
    this.width = sheet.width * FINE;
    const pixels = sheet.width * sheet.height;
    this.room = { open: new Uint8Array(pixels * FINE * FINE), left: new Uint8Array(pixels * FINE * FINE) };
    this.net = [Math.ceil(this.width / CELL), Math.ceil((sheet.height * FINE) / CELL)];
    this.at = new Uint16Array(pixels);
    this.best = new Uint8Array(pixels);
  }

  /** When the pixels change in which the lines `around` a box lie. For the whole sheet, valid there until the next call. `seen`:
   *  lines that are there already, of which no stroke is made. */
  times(cracks: Cracks, seen: Cracks | null, depths: Depths, box: Box): Uint16Array<ArrayBuffer> {
    const { sheet, width, at, best, net: [across, down] } = this;
    const pieces = piecesOf(cracks, seen, depths, sheet, box, this.room);
    join(pieces, width);
    const front = (line: number) => frontOf(depths, sheet, line >> 1, (line >> 1) + (line & 1 ? width : 1));
    const cellOf = (line: number) => Math.floor((line >> 1) / width / CELL) * across + Math.floor(((line >> 1) % width) / CELL);
    const { near } = depths;
    const isCrowded = crowded(pieces.lines, cellOf, across, down);
    // The contour of the car leads, whatever lies beside it.
    const isDense = (line: number) => isCrowded(line) && near[line >> 1] > 0 && near[(line >> 1) + (line & 1 ? width : 1)] > 0;
    const strokes = drawn(pieces, front, isDense);

    const fronts = strokes.map((s) => front(s.lines[0]));
    const [nearest, farthest] = [Math.max(...fronts), Math.min(...fronts)];
    const passed = new Float32Array(across * down).fill(Infinity);
    strokes.forEach((s, i) => {
      s.seconds = SHORTEST + (LONGEST - SHORTEST) * Math.min(1, Math.sqrt(s.length / LONGEST_AT));
      s.start = Math.min((LEAD * (nearest - fronts[i])) / Math.max(0.5, nearest - farthest), TRIM_S - s.seconds);
      for (let k = 0; k < s.lines.length; k += 4) {
        const c = cellOf(s.lines[k]);
        passed[c] = Math.min(passed[c], timeOf(s, k));
      }
    });
    for (let i = 1; i < passed.length; i++) passed[i] = Math.min(passed[i], passed[i - 1] + NEXT, i >= across ? passed[i - across] + NEXT : Infinity);
    for (let i = passed.length - 2; i >= 0; i--) passed[i] = Math.min(passed[i], passed[i + 1] + NEXT, i + across < passed.length ? passed[i + across] + NEXT : Infinity);

    const moment = (seconds: number) => Math.round(MOMENTS * Math.min(1, Math.max(0, seconds / RANGE)));
    const area = Uint16Array.from(passed, (seconds) => SOFTLY | moment(Number.isFinite(seconds) ? Math.min(seconds + FOLLOW, TRIM_S) : 0));
    const { x0, y0, x1, y1 } = pixelsOf(box, sheet);
    for (let y = y0; y <= y1; y++) {
      const row = Math.floor((y * FINE) / CELL) * across;
      for (let x = x0, o = y * sheet.width + x0; x <= x1; x++, o++) {
        at[o] = area[row + Math.floor((x * FINE) / CELL)];
        best[o] = 0;
      }
    }
    for (const s of strokes) {
      for (let k = 0; k < s.lines.length; k++) {
        const line = s.lines[k];
        const i = line >> 1;
        const ink = (line & 1 ? cracks.below : cracks.right)[i];
        const n = moment(timeOf(s, k));
        // A line between two points lies in the pixels of both.
        for (let j = i, end = i + (line & 1 ? width : 1); j <= end; j += end - i) {
          const o = Math.floor(j / width / FINE) * sheet.width + (((j % width) / FINE) | 0);
          if (ink < best[o] || (ink === best[o] && n >= at[o])) continue;
          best[o] = ink;
          at[o] = n;
        }
      }
    }
    return at;
  }
}
