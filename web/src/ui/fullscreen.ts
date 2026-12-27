// Fullscreen: a button for everybody. On a phone the start screen (gate.ts) enters it with the tap the sound needs anyway, held as it
// is; a second button turns the picture there where the browser lets a page do that.
import type { Controls } from '../interaction/controls';
import { h, latch, s } from './dom';

/** Drawn on a 16 px grid. Both are four corners of three points, so one bends into the other. */
const ENTER = 'M2 6 2 2 6 2M10 2 14 2 14 6M14 10 14 14 10 14M6 14 2 14 2 10';
const EXIT = 'M2 6 6 6 6 2M10 2 10 6 14 6M14 10 10 10 10 14M6 14 6 10 2 10';
/** A phone in upright hands, and the arrow it turns along. */
const ROTATE = 'M4.5 6.5 4.5 14.5 9.5 14.5 9.5 6.5ZM6.5 3.2A6 6 0 0 1 13.2 9.5M11.2 7.7 13.2 9.7 15 7.5';
/** So long a phone takes to turn back by itself once it may. */
const TURNS_MS = 700;

/** What is needed of the browser. */
export interface Display {
  document: Pick<Document, 'fullscreenEnabled' | 'fullscreenElement' | 'exitFullscreen'> & { documentElement: Pick<Element, 'requestFullscreen'> };
  /** Turns the screen and holds it there; rejects where a page may not. Null: this browser cannot. */
  lock: ((to: 'landscape' | 'portrait') => Promise<void>) | null;
  /** From here on the hand turns it again. */
  unlock(): void;
  isPortrait(): boolean;
  /** Fingers only: a phone or a tablet. */
  touchOnly: boolean;
  /** Opened from the home screen, without bars from the start. */
  installed: boolean;
  wait(ms: number): Promise<unknown>;
}

export class Fullscreen {
  /** Not on an iPhone, which has it for videos only. */
  readonly possible: boolean;
  readonly touchOnly: boolean;
  /** The page can turn the picture, as far as is known. */
  canTurn: boolean;
  /** Held the way the button has turned it. */
  private held = false;
  changed = () => {};
  /** It is over, whoever ended it. */
  onLeft = () => {};

  constructor(private readonly display: Display) {
    this.possible = display.document.fullscreenEnabled === true && !display.installed;
    this.touchOnly = display.touchOnly;
    this.canTurn = display.touchOnly && display.lock !== null && (this.possible || display.installed);
  }

  get on(): boolean { return !!this.display.document.fullscreenElement; }

  toggle(): void {
    if (!this.possible) return;
    void (this.on ? this.leave() : this.enter());
  }

  async leave(): Promise<void> {
    // It may end by itself in the same moment.
    if (this.on) await this.display.document.exitFullscreen().catch(() => {});
  }

  /** Resolves when the browser has answered, also when it refused: then the page stays as it was, and so does the button. */
  async enter(): Promise<void> {
    if (this.on) return;
    try { await this.display.document.documentElement.requestFullscreen({ navigationUI: 'hide' }); } catch { /* it stays */ }
  }

  /** Lying, and back again, in fullscreen: elsewhere no page may turn the screen. */
  async turn(): Promise<void> {
    const { display } = this;
    if (!this.canTurn) return;
    if (!display.installed) await this.enter();
    const was = display.isPortrait();
    if (this.held) {
      this.held = false;
      display.unlock();
      await display.wait(TURNS_MS);
      // It lies there as it is shown.
      if (display.isPortrait() !== was) return;
    }
    try {
      await display.lock!(was ? 'landscape' : 'portrait');
      this.held = true;
    } catch {
      this.canTurn = false;
      this.changed();
    }
  }

  /** The browser entered or left, whoever asked for it. */
  switched(): void {
    if (!this.on) this.held = false;
    this.changed();
    if (!this.on) this.onLeft();
  }
}

const upright = () => matchMedia('(orientation: portrait)');

function thisDisplay(): Display {
  // TypeScript leaves `lock` out, because Safari has none.
  const orientation = screen.orientation as ScreenOrientation & { lock?(to: string): Promise<void> };
  return {
    document,
    lock: orientation?.lock ? (to) => orientation.lock!(to) : null,
    unlock: () => orientation.unlock(),
    isPortrait: () => upright().matches,
    touchOnly: !matchMedia('(any-pointer: fine)').matches,
    installed: matchMedia('(display-mode: fullscreen)').matches && !document.fullscreenElement,
    wait: (ms) => new Promise((resolve) => { setTimeout(resolve, ms); }),
  };
}

let only: Fullscreen | null = null;
/** The one of this page, shared by the button and the start screen. */
export const theFullscreen = (): Fullscreen => (only ??= new Fullscreen(thisDisplay()));

/** The two buttons, each only where it can work. */
export function createFullscreen(controls: Controls): HTMLElement[] {
  const full = theFullscreen();
  const rotate = h('button', { type: 'button', class: 'tab rotate', 'aria-label': 'Rotate', title: 'Rotate' }, s('svg', { viewBox: '0 0 16 16', 'aria-hidden': 'true' }, s('path', { d: ROTATE })));
  rotate.onclick = () => { void full.turn(); };
  if (!full.possible) return full.canTurn ? [rotate] : [];

  const path = s('path', {});
  const button = h('button', { type: 'button', class: 'tab fullscreen' }, s('svg', { viewBox: '0 0 16 16', 'aria-hidden': 'true' }, path));
  button.onclick = () => full.toggle();
  controls.toggleFullscreen = () => full.toggle();

  const show = latch((on: boolean) => {
    path.setAttribute('d', on ? EXIT : ENTER);
    const name = on ? 'Exit fullscreen' : 'Fullscreen';
    button.setAttribute('aria-label', name);
    button.title = name;
  });
  full.changed = () => {
    show(full.on);
    rotate.hidden = !full.canTurn;
  };
  full.changed();

  document.addEventListener('fullscreenchange', () => full.switched());
  // Browsers keep this key to themselves in fullscreen. Should it arrive, it does nothing else.
  addEventListener('keydown', (e) => {
    if (e.code !== 'Escape' || !full.on) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    void full.leave();
  }, true);
  return [button, rotate];
}
