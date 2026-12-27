// Where everything on the panel stands, CSS pixels. No DOM here.

export interface Box { x: number; y: number; w: number; h: number }
export interface Cell extends Box { name: string }

export interface Layout {
  width: number;
  height: number;
  /** One line with revs and mode. */
  folded: boolean;
  /** Its own name on top; where it is low there is no room. */
  title: number | null;
  /** Baseline and size of the revs. */
  revs: { x: number; y: number; size: number };
  /** Baseline of mode and gear, and their right end. */
  mode: { x: number; y: number };
  lamps: { x: number; y: number }[];
  cells: Cell[];
  /** Name and value of a cell on one line. */
  wideCells: boolean;
  crank: Box;
  scope: Box;
  spectrum: Box;
}

const NONE: Box = { x: 0, y: 0, w: 0, h: 0 };
/** Of the button that folds it. */
const CORNER = 34;
export const FOLDED = { width: 188, height: 36 };
/** From here on scope and spectrum stand one above the other. */
const TALL = 330;
/** The widest phone, less its edges. */
const PHONE = 420;
/** Lower than this nothing could be read. */
const LEAST = 178;

/** `room`: what the page can spare. */
export function layoutOf(room: { width: number; height: number }, folded: boolean): Layout {
  if (folded) {
    return { ...FOLDED, folded, title: null, revs: { x: 12, y: 24, size: 17 }, mode: { x: FOLDED.width - CORNER - 2, y: 24 }, lamps: [], cells: [], wideCells: false, crank: NONE, scope: NONE, spectrum: NONE };
  }
  const height = Math.max(LEAST, Math.min(364, Math.floor(room.height)));
  const isTall = height >= TALL;
  // On a phone held upright it goes from edge to edge, as the other panels do.
  const width = Math.floor(room.width < PHONE ? room.width : isTall ? 304 : 316);
  const pad = isTall ? 14 : 12;
  const w = width - 2 * pad;
  const names = ['THROTTLE', 'EXHAUST VALVE', 'TORQUE', 'ENGINE ROLL'];
  if (isTall) {
    const [gap, column] = [20, (w - 20) / 2];
    // The plots share what is left.
    const free = height - 246;
    const [crankH, scopeH] = [Math.round(free * 0.4), Math.round(free * 0.26)];
    const crank = { x: pad, y: 156, w, h: crankH };
    const scope = { x: pad, y: crank.y + crankH + 36, w, h: scopeH };
    const spectrum = { x: pad, y: scope.y + scopeH + 24, w, h: free - crankH - scopeH };
    return {
      width, height, folded, title: 20, revs: { x: pad, y: 54, size: 30 }, mode: { x: width - pad, y: 54 },
      lamps: [{ x: pad, y: 74 }, { x: pad + column + gap, y: 74 }],
      cells: names.map((name, i) => ({ name, x: pad + (i % 2) * (column + gap), y: 84 + (i >> 1) * 26, w: column, h: 24 })),
      wideCells: true, crank, scope, spectrum,
    };
  }
  const column = (w - 3 * 12) / 4;
  const [short, half] = [['THROTTLE', 'VALVE', 'TORQUE', 'ROLL'], (w - 14) / 2];
  const free = height - 120;
  const crankH = Math.round(free * 0.5);
  const crank = { x: pad, y: 78, w, h: crankH };
  const low = { y: crank.y + crankH + 30, h: free - crankH };
  return {
    width, height, folded, title: null, revs: { x: pad, y: 27, size: 21 }, mode: { x: width - CORNER - 2, y: 27 },
    lamps: [{ x: pad, y: 43 }, { x: pad + half + 14, y: 43 }],
    cells: short.map((name, i) => ({ name, x: pad + i * (column + 12), y: 49, w: column, h: 24 })),
    wideCells: false, crank, scope: { x: pad, w: half, ...low }, spectrum: { x: pad + half + 14, w: half, ...low },
  };
}
