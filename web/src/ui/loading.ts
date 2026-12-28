// What the page shows before the car exists, and when it cannot exist. The first paint is in index.html; everything that
// moves here is opacity or transform in loading.css, because the page itself stands still while the car is computed.
import './ui.css';
import './loading.css';
import type { GroupUpload } from '../contracts';
import type { BuildGroupName } from '../generated/abi';
import { addClaim } from './claim';
import { h } from './dom';
import { startCamera, type Framing } from '../interaction/arrival';
import { sheetFor } from './drawing';
import type { DrawJob, Part } from './drawing-worker';
import drawingUrl from './drawing-worker?worker&url';
import type { Progress } from './progress';
import type { RevealJob } from './reveal-worker';
import revealUrl from './reveal-worker?worker&url';

type DrawParts = Extract<DrawJob, { parts: Part[] }>;

/** The lines are gone when the camera sets off: this share of the entrance. */
const LINES = 0.34;
/** Wider pictures are drawn at this width and stretched. A phone's processor needs every thread for the car, and its points are
 *  too small to tell. */
const MAX_WIDTH = { big: 1920, small: 1080 };
/** Kept when the entrance is over and nothing moves. */
const KEEP_AFTER_MS = 5000;

export interface Loading {
  /** The drawing is on the screen, and goes on by itself while the page stands still. Without a drawing at once. */
  seen: Promise<void>;
  /** `along`: what lies in it and is only drawn. `missing`: how many are still to come. */
  groupBuilt(name: BuildGroupName, group: GroupUpload, along: Part | null, missing: number): void;
  /** What one stage added to the body, while the rest of it is still being computed. */
  stageBuilt(stage: Part & { stage: string }): void;
  /** A piece of the car of the small renderer. It comes without its inside. */
  pieceBuilt(piece: Part): void;
  /** The small car is whole. */
  whole(): void;
  /** `entrance`: seconds until the page stands as it will. */
  finish(entrance: number): void;
}

export interface LoadingOptions {
  /** Line and note, null where another screen lies over this one and has them. */
  progress: Progress | null;
  /** The car may still be there from an earlier visit; then it is within so many milliseconds. */
  returning: number | null;
  /** Of the first picture: what is drawn here lies exactly over it. */
  framing: Framing;
  /** False: nothing is drawn, for a start screen covers it. */
  lines: boolean;
  /** Only touched: it draws somewhat coarser. */
  small: boolean;
}

export function showLoading(root: HTMLElement, { progress, returning, framing, lines, small }: LoadingOptions): Loading {
  const box = h('div', { class: 'loading' });
  // Kept with the car: so long no part is drawn, for the drawing of the earlier visit will do.
  const picture = lines ? createDrawing(box, returning ?? 0, framing, small ? 'small' : 'big') : null;
  // The shapes of the controls, unseen (loading.css).
  box.append(h('i', { class: 'loading-shapes', 'aria-hidden': 'true' }, 'SVJ'), h('p', { class: 'loading-name' }, 'Aventador SVJ'), ...(progress ? [progress.node] : []));
  addClaim(box);
  root.append(box);
  document.getElementById('first')?.remove();

  let staged = false;
  return {
    seen: picture?.seen ?? Promise.resolve(),
    groupBuilt(name, group, along, missing) {
      // After its stages the body is drawn already; copying all of it once more would hold up the first picture.
      if (name !== 'body') picture?.draw(along ? [group, along] : [group], false);
      else if (!staged) picture?.draw([group], true);
      if (missing === 0) picture?.complete();
    },
    stageBuilt(mesh) {
      staged = true;
      picture?.draw([mesh], true);
    },
    pieceBuilt(piece) { picture?.draw([piece], true); },
    whole() { picture?.complete(); },
    finish(entrance) {
      picture?.end();
      const lines = LINES * entrance * 1000;
      box.style.setProperty('--lines', `${lines}ms`);
      box.classList.add('done');
      // Whichever is gone last.
      void Promise.all([progress?.leave(), new Promise((resolve) => { setTimeout(resolve, lines + 100); })]).then(() => {
        box.remove();
        picture?.gone();
      });
    },
  };
}

// ---------------------------------------------------------------- each part drawn from its own vertices as soon as it is built

/** Draws no part for the first `from` milliseconds. */
function createDrawing(box: HTMLElement, from: number, framing: Framing, renderer: 'big' | 'small') {
  const scale = Math.min(devicePixelRatio, MAX_WIDTH[renderer] / innerWidth);
  const [width, height] = [Math.round(innerWidth * scale), Math.round(innerHeight * scale)];
  const sheet = sheetFor(startCamera(width / height, framing), width, height);
  const canvas = h('canvas', { class: 'sheet', width: `${sheet.width}`, height: `${sheet.height}`, 'aria-hidden': 'true' });
  // The camera keeps the height of its picture in a wide window and the width in a narrow one, and so do the lines when the
  // window changes, or the phone is turned.
  const unit = Math.min(framing.high * height, framing.wide * width);
  const units = (pixels: number) => `calc(${(pixels / unit).toFixed(5)} * var(--unit))`;
  canvas.style.setProperty('--unit', `min(${100 * framing.high}dvh, ${100 * framing.wide}vw)`);
  Object.assign(canvas.style, { left: `calc(50% + ${units(sheet.x - width / 2)})`, top: `calc(50% + ${units(sheet.y - height / 2)})`, width: units(sheet.width), height: units(sheet.height) });
  box.append(canvas);
  /** Per size of the window: only then does it lie on the car. The number goes up when the kept files change. */
  const kept = `/lines-2-${renderer}-${width}x${height}`;

  const { port1: drawn, port2: layers } = new MessageChannel();
  // At once, so that the first part finds everything ready.
  const reveal = new Worker(revealUrl, { type: 'module' });
  const offscreen = canvas.transferControlToOffscreen();
  const plain = matchMedia('(prefers-reduced-motion: reduce)').matches;
  reveal.postMessage({ canvas: offscreen, plain, layers, kept: from > 0 ? kept : null } satisfies RevealJob, [offscreen, layers]);
  const seen = new Promise<void>((resolve) => {
    reveal.onmessage = () => requestAnimationFrame(() => requestAnimationFrame(() => {
      reveal.postMessage('seen');
      resolve();
    }));
  });

  let worker: Worker | null = null;
  /** Held back for the drawing of an earlier visit. */
  let waiting: DrawParts[] | null = from > 0 ? [] : null;
  /** Not drawn from every part of this visit. */
  let gaps = false;
  const send = ({ parts, body }: DrawParts) => {
    // The renderer lets go of a part once it is on the card.
    if (parts.some(({ vertices }) => vertices.buffer.detached)) {
      gaps = true;
      return;
    }
    // Copies, because the renderer needs them too; and only of these: a stored part is one block with much more in it.
    const copies = parts.map(({ vertices, indices }) => ({ vertices: vertices.slice(), indices: indices.slice() }));
    worker!.postMessage({ parts: copies, body } satisfies DrawJob, copies.flatMap(({ vertices, indices }) => [vertices.buffer, indices.buffer]));
  };
  const start = () => {
    worker = new Worker(drawingUrl, { type: 'module' });
    worker.postMessage({ sheet, layers: drawn } satisfies DrawJob, [drawn]);
    waiting?.forEach(send);
    waiting = null;
  };
  const timer = waiting ? setTimeout(start, from) : 0;
  if (!waiting) start();
  return {
    seen,
    /** Drawn as one. `body`: a piece of the body, which closes over what is inside. */
    draw(parts: Part[], body: boolean) {
      if (waiting) waiting.push({ parts, body });
      else send({ parts, body });
    },
    /** All parts are there. If that was too soon to have drawn any, none is. */
    complete() {
      if (waiting) gaps = true;
    },
    /** The car is there, and the lines will fade. */
    end() {
      clearTimeout(timer);
      reveal.postMessage('ending');
      waiting = [];
      const w = worker;
      if (w && !gaps) setTimeout(() => w.postMessage({ keep: kept } satisfies DrawJob), KEEP_AFTER_MS);
      else w?.terminate();
    },
    gone() { reveal.terminate(); },
  };
}

/** The graphics card has stopped, and the page does not get it going again. */
export function showStopped(box: HTMLElement, root: HTMLElement): void {
  root.hidden = true;
  const again = h('button', { type: 'button' }, 'Reload');
  again.onclick = () => location.reload();
  box.replaceChildren(
    h('h1', {}, 'The graphics card stopped'),
    h('p', {}, 'The page could not bring the car back. Close other tabs and programs that keep the graphics card busy, then reload.'),
    again,
  );
  box.hidden = false;
  again.focus();
}

export function showFailure(box: HTMLElement, root: HTMLElement, error: unknown): void {
  root.hidden = true;
  const detail = error instanceof Error ? error.message : String(error);
  const noGpu = /webgpu/i.test(detail);
  box.replaceChildren(
    h('h1', {}, noGpu ? 'This page needs WebGPU' : 'Unable to start the scene'),
    h('p', {}, noGpu
      ? 'The car is drawn live on your graphics card. Open this page in an up-to-date Chrome or Edge on a computer, and check that hardware acceleration is on in the browser settings.'
      : 'Reload the page. If it fails again, close other tabs that keep the graphics card busy.'),
    h('p', { class: 'detail' }, detail),
  );
  box.hidden = false;
}
