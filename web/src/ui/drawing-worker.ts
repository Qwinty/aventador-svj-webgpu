// Draws the parts in the order in which they are finished (sketch.ts), and hands each change of the drawing to reveal-worker.ts,
// past the page, which stands still for long moments.
import type { Mesh, Sheet } from './drawing';
import { keep } from './kept';
import { Sketch } from './sketch';
import { BOX_LOW, BOX_SIZE } from '../small/box';

/** A mesh, or one of the small renderer: x, y, z and a word with the material in its low byte per corner. */
export interface Part { vertices: Uint16Array<ArrayBuffer> | Uint32Array<ArrayBuffer>; indices: Uint32Array<ArrayBuffer> }

export type DrawJob =
  /** First of all. */
  | { sheet: Sheet; layers: MessagePort }
  /** Drawn in one change. `body`: a piece of the body, which closes over what is inside. */
  | { parts: Part[]; body: boolean }
  /** Keep the whole drawing for the next visit under this name, and end. */
  | { keep: string };

/** From one change to the next. What comes meanwhile is drawn together: a phone's car comes in 200 pieces, and every change costs
 *  time for the whole drawing, on a processor that is busy with the car. */
const EVERY_MS = 300;

/** With the eight words of a SurfaceVertex, of which the drawing reads the place and the material. */
function meshOf({ vertices, indices }: Part): Mesh {
  if (vertices instanceof Uint32Array) return { vertices, indices };
  const words = new Uint32Array(vertices.length * 2);
  const floats = new Float32Array(words.buffer);
  for (let i = 0, o = 0; i < vertices.length; i += 4, o += 8) {
    for (let k = 0; k < 3; k++) floats[o + k] = (vertices[i + k] / 65535) * BOX_SIZE + BOX_LOW[k];
    words[o + 7] = vertices[i + 3] & 0xff;
  }
  return { vertices: words, indices };
}

let sketch: Sketch;
let layers: MessagePort;
let waiting: { parts: Part[]; body: boolean }[] = [];
let timer = 0;
let last = -Infinity;

function draw(): void {
  timer = 0;
  if (waiting.length === 0) return;
  last = performance.now();
  const came = waiting;
  waiting = [];
  const layer = sketch.add(came.flatMap(({ parts }) => parts.map(meshOf)), came.some(({ body }) => body));
  if (layer) layers.postMessage(layer, [layer.pixels.buffer]);
}

self.onmessage = async ({ data }: MessageEvent<DrawJob>) => {
  if ('sheet' in data) {
    sketch = new Sketch(data.sheet);
    layers = data.layers;
  } else if ('keep' in data) {
    clearTimeout(timer);
    draw();
    await keep(data.keep, sketch.whole());
    self.close();
  } else {
    waiting.push(data);
    // By a timer also when it is time already: what has arrived while the last ones were drawn is then all here.
    timer ||= self.setTimeout(draw, Math.max(0, last + EVERY_MS - performance.now()));
  }
};
