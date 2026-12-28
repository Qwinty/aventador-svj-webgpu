// What is said on a first visit, while the car is computed, about how it is made (Maxim, 2026-12-28).
import './claim.css';
import { seenBefore } from '../interaction/arrival';
import { h } from './dom';

/** That there are no such files is what the build sees to (scripts/built-page.mjs). */
const WORDS = ['Everything you will see and hear is computed in your browser.', 'No 3D\u00a0models, textures or sound files.'];
/** `--dur-return` of ui.css. */
const IN_MS = 300;
/** Said once to a screen reader, after the first note. */
const [SAID_AFTER_MS, SAID_FOR_MS] = [1500, 10_000];

/** Puts the words on a screen that waits for the car, and they leave with it. Nothing on a repeat visit: that is over before they
 *  could be read. */
export function addClaim(screen: HTMLElement): void {
  if (seenBefore()) return;
  const box = h('span', { class: 'claim', 'aria-hidden': 'true' }, ...WORDS.map((words) => h('span', {}, words)));
  screen.append(box);
  // Opacity only, ordered in one piece: it goes on while the page stands still.
  box.animate({ opacity: [0, 1] }, { duration: IN_MS, easing: 'ease', fill: 'backwards' });

  const status = h('p', { class: 'progress-status', role: 'status' });
  document.body.append(status);
  setTimeout(() => { status.textContent = WORDS.join(' '); }, SAID_AFTER_MS);
  setTimeout(() => status.remove(), SAID_AFTER_MS + SAID_FOR_MS);
}
