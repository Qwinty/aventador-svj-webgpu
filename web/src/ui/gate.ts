// On phones and tablets the visitor is asked in before the car is shown: that tap may wake the sound, and it brings fullscreen
// where the browser has it (not on an iPhone), held as it is. On an upright phone the screen is the car itself in the dark
// (start.ts). On one that lies, and on any tablet, the loading screen stays with its drawing, and "Tap to enter", line and note stand on
// it. For whoever leaves fullscreen a plain one comes back. With a mouse nobody is asked.
// Decides only when. Until then nothing is drawn behind it, unless it is `live`.
import type { AudioEngine } from '../contracts';
import { theFullscreen, type Fullscreen } from './fullscreen';
import { h } from './dom';
import { NARROW } from './layout';
import { createProgress, type Waiting } from './progress';
import { createStart } from './start';
import type { Reached } from './way';

/** Entering fullscreen takes up to a second. A browser that never answers must not lock anybody out. */
const ANSWER_MS = 2500;
/** Longer than any exit of the screen: after this it is taken away. */
const GONE_MS = 4000;

interface Parts {
  full: Pick<Fullscreen, 'enter'>;
  sound: Pick<AudioEngine, 'start' | 'pause'>;
  /** Puts the screen up. */
  show(again: boolean): { look: Waiting; remove(): void };
  /** After so many milliseconds. */
  wait(ms: number): Promise<unknown>;
}

export class Gate {
  /** The screen is there: the page behind it rests. */
  closed = true;
  /** The page is drawn nevertheless: this screen lets it through, or is about to. */
  live = false;
  /** It came back: let go of everything that is held. */
  onClosed = () => {};
  /** It opens, or came back. */
  onSwitched = () => {};
  private screen: { look: Waiting; remove(): void };
  private at: Reached | null = null;
  private isReady = false;
  /** This screen has been. */
  tapped = false;
  /** The browser has answered the tap, whatever it said. */
  private answered = false;
  /** Counts the screens, so that a late answer to an old one does not open the next. */
  private turn = 0;
  private waiting: (() => void)[] = [];

  constructor(private readonly parts: Parts) { this.screen = parts.show(false); }

  loaded(at: Reached): void {
    if (this.isReady || (this.at && at.share < this.at.share)) return;
    this.at = at;
    if (this.closed) this.screen.look.loaded(at);
  }

  ready(): void {
    if (this.isReady) return;
    this.isReady = true;
    if (this.closed) this.screen.look.ready();
    this.advance();
  }

  /** To be called within the tap itself: only then may a page ask for sound and fullscreen. */
  tap(): void {
    if (!this.closed || this.tapped) return;
    this.tapped = true;
    this.screen.look.tapped();
    // Should it fail, the page asks for it again with the next tap and says so.
    this.parts.sound.start().catch(() => {});
    const { turn } = this;
    void Promise.race([this.parts.full.enter(), this.parts.wait(ANSWER_MS)]).then(() => {
      if (turn !== this.turn) return;
      this.answered = true;
      this.advance();
    });
  }

  /** Fullscreen is over, whoever ended it. */
  left(): void {
    this.turn++;
    this.tapped = this.answered = this.live = false;
    if (this.closed) this.screen.remove();
    this.closed = true;
    void this.parts.sound.pause();
    this.screen = this.parts.show(true);
    if (this.isReady) this.screen.look.ready();
    else if (this.at) this.screen.look.loaded(this.at);
    this.onClosed();
    this.onSwitched();
  }

  /** Resolves once the page may go on. */
  opened(): Promise<void> {
    return this.closed ? new Promise((resolve) => { this.waiting.push(resolve); }) : Promise.resolve();
  }

  private advance(): void {
    if (!this.closed || !this.isReady || !this.answered) return;
    this.closed = false;
    const { look, remove } = this.screen;
    void Promise.race([look.leave().catch(() => {}), this.parts.wait(GONE_MS)]).then(remove);
    this.onSwitched();
    for (const go of this.waiting.splice(0)) go();
  }
}

/** After the tap that let the visitor in, a second one belongs to it (a double tap) and must not end the entrance. */
const SAME_TAP_MS = 400;

/** The one of this page, or null where nobody is asked: with a mouse, and in a frame (tools/phone measures in one). `isDark`:
 *  its first screen is that of an upright phone, behind which the car stands from the start. */
export function openGate(sound: AudioEngine, page: HTMLElement): { gate: Gate; isDark: boolean } | null {
  const full = theFullscreen();
  if (!full.touchOnly || window !== window.top) return null;
  const upright = matchMedia(`(orientation: portrait) and ${NARROW}`).matches;
  const gate: Gate = new Gate({
    // Not on an iPhone, inside an app that allows no fullscreen, or opened from the home screen.
    full: full.possible ? full : { enter: async () => {} },
    sound,
    show(again) {
      const element = h('button', { type: 'button', class: upright || again ? 'start-screen' : 'enter-screen' });
      element.style.cssText = 'position: fixed; inset: 0; z-index: 20; width: 100%; border: 0; padding: 0; appearance: none; touch-action: manipulation; user-select: none; -webkit-user-select: none; -webkit-tap-highlight-color: transparent; outline-offset: -4px;';
      element.addEventListener('click', () => gate.tap());
      document.body.append(element);
      if (!again && !upright) return { look: createEnter(element), remove: () => element.remove() };
      return { look: createStart(element, again), remove: () => element.remove() };
    },
    wait: (ms) => new Promise((resolve) => { setTimeout(resolve, ms); }),
  });
  let openedAt = 0;
  const switched = () => {
    page.inert = gate.closed;
    openedAt = performance.now();
  };
  switched();
  gate.onSwitched = switched;
  if (full.possible) full.onLeft = () => gate.left();
  // The keyboard speaks to this screen, not to the car behind it.
  let held = '';
  addEventListener('keydown', (e) => {
    if (gate.closed) {
      e.stopImmediatePropagation();
      if (e.repeat || (e.code !== 'Enter' && e.code !== 'NumpadEnter' && e.code !== 'Space')) return;
      e.preventDefault();
      held = e.code;
      gate.tap();
    } else if (e.repeat && e.code === held) e.stopImmediatePropagation();
  }, true);
  addEventListener('pointerdown', (e) => { if (!gate.closed && performance.now() - openedAt < SAME_TAP_MS) e.stopImmediatePropagation(); }, true);
  gate.live = upright;
  return { gate, isDark: upright };
}

/** Where the drawing of the car stays in view: only line, note and words, and a tap anywhere. */
function createEnter(element: HTMLElement): Waiting {
  const progress = createProgress({ text: 'Tap to enter', early: true });
  element.append(progress.node);
  return {
    ...progress,
    tapped() {
      element.classList.add('taken');
      progress.tapped();
    },
    leave() {
      element.style.pointerEvents = 'none';
      return progress.leave();
    },
  };
}
