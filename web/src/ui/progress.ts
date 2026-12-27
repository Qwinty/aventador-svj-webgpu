// How far the car is, for every screen that waits for it: a thin line, under it a note of what is being made, over it the
// words that ask to come in. The page stands still for long moments while the car is computed, so whatever moves here is
// handed to the compositor in one piece (transform and opacity) and needs no script to go on.
import './progress.css';
import { h } from './dom';
import { creep, type Reached } from './way';

/** What a screen that waits for the car can be told. */
export interface Waiting {
  /** How far it is. Never falls. */
  loaded(at: Reached): void;
  /** The tap or click was taken. If the car is not `ready` yet, line and note stay. */
  tapped(): void;
  /** Everything is loaded. If nobody has tapped yet, only that is missing. */
  ready(): void;
  /** Goes away. Resolves when nothing of it is to be seen any more. */
  leave(): Promise<void>;
}
export interface Progress extends Waiting {
  /** To be put wherever the screen wants it: progress.css says how it looks, the screen only where it stands. */
  readonly node: HTMLElement;
  /** `screen`: goes instead of the node, with everything on it. */
  leave(screen?: HTMLElement): Promise<void>;
}

/** `--dur-exit`, `--dur-return`, `--dur-enter` and `--ease-out` of ui.css. */
const [OUT_MS, IN_MS, FILL_MS] = [150, 300, 200];
const EASE_OUT = 'cubic-bezier(.2, 0, 0, 1)';
/** The full line stands this long before it goes. */
const REST_MS = 150;
/** Long enough to be read. What comes sooner waits, and only the last of it is shown. */
const NOTE_MS = 1100;
/** Even if the next step is expected at once, the line walks there. */
const SHORTEST_MS = 250;
/** The line stops this share of a step short of its end, until that has come. */
const SHORT_OF = 0.06;

const CORNERS = [0, 1, 1.2, 1.4, 1.7, 2, 2.5, 3.2, 4];
const LAST = CORNERS.at(-1)!;

/** `words`: how the visitor is asked to come in, `early` or only once the car is ready; null: nobody is asked. `faint`: how much of
 *  early words is to be seen until then. */
export function createProgress(words: { text: string; early: boolean; faint?: number } | null): Progress {
  const line = h('i', {});
  const note = h('span', { class: 'progress-note', 'aria-hidden': 'true' });
  const track = h('span', { class: 'progress-line', 'aria-hidden': 'true' }, line);
  const ask = h('span', { class: 'progress-words' }, words?.text ?? '');
  const node = h('span', { class: words?.early ? 'progress' : 'progress after' }, ask, track, note);
  // Outside, because the screen may be a button, and what lies in a button is only its name.
  const status = h('p', { class: 'progress-status', role: 'status' });
  document.body.append(status);

  let isReady = false;
  let isTapped = false;
  /** When the full line has rested. */
  let rested = 0;
  let left: Promise<void> | null = null;

  const fade = (element: HTMLElement, to: number, delay = 0) => element.animate(
    { opacity: [getComputedStyle(element).opacity, to] }, { duration: to ? IN_MS : OUT_MS, delay, easing: 'ease', fill: 'both' });
  if (!words?.early) ask.style.opacity = '0';
  else if (words.faint) ask.style.opacity = `${words.faint}`;

  /** Where the line is on its way to, and since when. By the real clock: while the page stands still that of its animations
   *  stands too, but on the screen the line goes on, and would be set back. */
  let walk: { from: number; to: number; ms: number; begun: number; runs: Animation } | null = null;
  const reached = () => (walk ? walk.from + (walk.to - walk.from) * creep(Math.min(LAST, (performance.now() - walk.begun) / walk.ms)) : 0);
  const go = (from: number, to: number, ms: number) => {
    // 'both': the clock of the page may lag behind the real one, and before its start the line would show empty for a frame.
    const runs = line.animate(CORNERS.map((u) => ({ transform: `scaleX(${(from + (to - from) * creep(u)).toFixed(4)})`, offset: u / LAST })), { duration: ms * LAST, fill: 'both' });
    const begun = performance.now();
    runs.startTime = begun;
    walk?.runs.cancel();
    walk = { from, to, ms, begun, runs };
  };

  let shown = '';
  let wanted = '';
  let since = 0;
  let timer = 0;
  const say = () => {
    clearTimeout(timer);
    if (wanted === shown || isReady) return;
    const early = since + NOTE_MS - performance.now();
    if (shown && early > 0) {
      timer = window.setTimeout(say, early);
      return;
    }
    const old = note.lastElementChild;
    const next = h('span', {}, wanted);
    note.append(next);
    // One after the other, but ordered in one go: no script is needed between them. The first words stand there already.
    if (old) {
      old.animate({ opacity: [1, 0] }, { duration: OUT_MS, easing: 'ease', fill: 'forwards' }).finished.then(() => old.remove(), () => {});
      next.animate({ opacity: [0, 1] }, { duration: IN_MS, delay: OUT_MS, easing: 'ease', fill: 'backwards' });
    }
    status.textContent = shown = wanted;
    since = performance.now();
  };

  return {
    node,
    loaded({ share, next, seconds, words: now }) {
      if (isReady || share >= 1) return;
      wanted = now;
      say();
      // A screen that came back begins where the last one was.
      const from = walk ? reached() : share;
      const to = share + (next - share) * (1 - SHORT_OF);
      if (to > from) go(from, to, Math.max(SHORTEST_MS, seconds * 1000));
    },
    tapped() {
      if (isTapped) return;
      isTapped = true;
      if (words?.early || isReady) fade(ask, 0);
    },
    ready() {
      if (isReady) return;
      isReady = true;
      clearTimeout(timer);
      // Nothing was loaded while this screen was there: there is no line to fill.
      const wait = walk ? FILL_MS + REST_MS : 0;
      if (walk) line.animate({ transform: [`scaleX(${reached()})`, 'scaleX(1)'] }, { duration: FILL_MS, easing: EASE_OUT, fill: 'forwards' });
      else track.style.opacity = note.style.opacity = '0';
      rested = performance.now() + wait;
      for (const element of [track, note]) if (walk) fade(element, 0, wait);
      if (!words || isTapped) return;
      status.textContent = words.text;
      if (!words.early) fade(ask, 1, wait + OUT_MS);
      else if (words.faint) fade(ask, 1, wait);
    },
    leave(screen) {
      status.remove();
      return (left ??= (screen ?? node).animate({ opacity: [1, 0] }, { duration: screen ? IN_MS : OUT_MS, delay: Math.max(0, rested - performance.now()), easing: 'ease', fill: 'both' }).finished.then(() => undefined));
    },
  };
}
