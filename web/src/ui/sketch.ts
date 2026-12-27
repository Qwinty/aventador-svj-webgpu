// The line drawing of the car as it grows part by part: what every new part adds to it and takes away, and when that appears.
// drawing-worker.ts makes the layers, reveal-worker.ts plays them. No DOM here.
import { addMesh, allOf, around, emptyCracks, emptyDepths, FINE, findCracks, inkOf, moveDepths, pixelsOf, type Box, type Cracks, type Depths, type Mesh, type Sheet } from './drawing';
import { MOMENTS, RANGE, SOFT, SOFTLY, Strokes } from './strokes';

/** A change of the drawing, in one rectangle of the sheet. */
export interface Layer {
  x: number;
  y: number;
  width: number;
  height: number;
  /** Per pixel, from the lowest byte: the ink before, the ink after, and in two bytes when it turns from one into the other (strokes.ts). */
  pixels: Uint32Array<ArrayBuffer>;
  /** Until all of it is there. */
  seconds: number;
}
/** A finished drawing, for the next visit. */
export interface Kept { ink: Uint8Array<ArrayBuffer>; at: Uint16Array<ArrayBuffer> }

/** The single parts, before the body closes over them, and what still shines through it. */
const PART = 0.78;
const GHOST = 0.14;

/** `was` and `at` are for the whole sheet, `ink` for the box. Null if nothing changes. */
function layerOf(was: Uint8Array | null, ink: Uint8Array, at: Uint16Array, { x0, y0, x1, y1 }: Box, across: number): Layer | null {
  const [width, height] = [x1 - x0 + 1, y1 - y0 + 1];
  const pixels = new Uint32Array(width * height);
  let [line, area] = [-1, -1];
  for (let y = 0, o = 0; y < height; y++) {
    for (let i = (y + y0) * across + x0, end = i + width; i < end; i++, o++) {
      const before = was ? was[i] : 0, after = ink[o];
      if (before === after) {
        pixels[o] = before | (after << 8);
        continue;
      }
      // What goes away fades, whatever took its place.
      const when = after < before ? at[i] | SOFTLY : at[i];
      pixels[o] = before | (after << 8) | (when << 16);
      if (when & SOFTLY) area = Math.max(area, when & MOMENTS); else line = Math.max(line, when);
    }
  }
  const seconds = Math.max(line < 0 ? 0 : (line / MOMENTS) * RANGE + SOFT.line, area < 0 ? 0 : (area / MOMENTS) * RANGE + SOFT.area);
  return seconds === 0 ? null : { x: x0, y: y0, width, height, pixels, seconds };
}

/** The whole drawing at once. */
export const layerOfKept = ({ ink, at }: Kept, width: number, height: number): Layer | null => layerOf(null, ink, at, { x0: 0, y0: 0, x1: width - 1, y1: height - 1 }, width);

const together = (a: Box, b: Box): Box => ({ x0: Math.min(a.x0, b.x0), y0: Math.min(a.y0, b.y0), x1: Math.max(a.x1, b.x1), y1: Math.max(a.y1, b.y1) });

export class Sketch {
  /** What is nearest of all that has come. */
  private readonly car: Depths;
  /** Empty between two parts: each is drawn as if it were alone until the body comes. */
  private readonly alone: Depths;
  private readonly inner: Uint8Array;
  private readonly shown: Uint8Array;
  /** The lines that are shown, and room for those of the next change. */
  private readonly seen: Cracks;
  private readonly fresh: Cracks;
  private readonly strokes: Strokes;
  private closing = false;

  constructor(private readonly sheet: Sheet) {
    this.car = emptyDepths(sheet);
    this.alone = emptyDepths(sheet);
    this.inner = new Uint8Array(sheet.width * sheet.height);
    this.shown = new Uint8Array(sheet.width * sheet.height);
    this.seen = emptyCracks(sheet);
    this.fresh = emptyCracks(sheet);
    this.strokes = new Strokes(sheet);
  }

  /** All that has come meanwhile, in one change. `body`: a piece of the body is among it, which closes over what is inside. From
   *  the first one on what lies behind is hidden. Null if nothing of it is to be seen. */
  add(meshes: readonly Mesh[], body: boolean): Layer | null {
    const { sheet, car, inner, shown, fresh, seen } = this;
    const across = sheet.width;
    const wasClosing = this.closing;
    this.closing ||= body;
    const { closing } = this;
    const depths = closing ? car : this.alone;
    const covered = meshes.map((mesh) => addMesh(mesh, sheet, depths)).reduce(together);
    // With its first piece the body hides lines all over the car.
    const box = closing && !wasClosing ? allOf(sheet) : covered;
    if (box.x1 < box.x0) return null;
    findCracks(depths, sheet, box, fresh);
    const place = pixelsOf(box, sheet);
    const now = inkOf(fresh, sheet, place);
    const at = this.strokes.times(fresh, closing ? seen : null, depths, box);
    for (let y = place.y0, o = 0; y <= place.y1; y++) {
      for (let i = y * across + place.x0, end = y * across + place.x1; i <= end; i++, o++) {
        if (!closing) inner[i] = Math.max(inner[i], now[o]);
        now[o] = closing ? Math.max(now[o], inner[i] * GHOST) : inner[i] * PART;
      }
    }
    const layer = layerOf(shown, now, at, place, across);
    const wide = place.x1 - place.x0 + 1;
    for (let y = place.y0, o = 0; y <= place.y1; y++, o += wide) shown.set(now.subarray(o, o + wide), y * across + place.x0);
    this.remember(box);
    if (!closing) moveDepths(this.alone, car, sheet, box);
    return layer;
  }

  /** The lines of the last change are there now. */
  private remember(box: Box): void {
    const { sheet, seen, fresh, closing } = this;
    const { x0, y0, x1, y1 } = around(box, sheet);
    for (let y = y0; y <= y1; y++) {
      const from = y * sheet.width * FINE + x0, end = from + x1 - x0 + 1;
      for (const [to, of] of [[seen.right, fresh.right], [seen.below, fresh.below]]) {
        if (closing) to.set(of.subarray(from, end), from);
        else for (let i = from; i < end; i++) if (of[i] > to[i]) to[i] = of[i];
      }
    }
  }

  /** The car as one drawing. */
  whole(): Kept {
    const { sheet, car, fresh } = this;
    const all = allOf(sheet);
    findCracks(car, sheet, all, fresh);
    return { ink: inkOf(fresh, sheet, { x0: 0, y0: 0, x1: sheet.width - 1, y1: sheet.height - 1 }), at: this.strokes.times(fresh, null, car, all).slice() };
  }
}
