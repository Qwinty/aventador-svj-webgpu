// The screen that asks in on an upright phone: small words, line and note. Behind it stands the car itself, straight ahead in the dark:
// the live picture, whose light comes up as far as the page has loaded (interaction/dawn.ts). When the screen comes, what a tap does
// and when it may go is decided in gate.ts; line, note and "Tap to enter" are progress.ts.
import './start.css';
import { addClaim } from './claim';
import { createProgress, type Waiting } from './progress';

/** The words are to be seen this much until the car is there. */
const FAINT = 0.55;
/** So long it turns black for whoever wants no motion; as in start.css. */
const COVER_MS = 250;

/** Fills `element`, a button as large as the page: any tap on it counts. Its text is what a screen reader says.
 *  `again`: the visitor was in already and has left fullscreen; then it is only words on black. */
export function createStart(element: HTMLElement, again: boolean): Waiting {
  const progress = createProgress({ text: again ? 'Tap to continue' : 'Tap to enter', early: true, faint: again ? undefined : FAINT });
  element.classList.toggle('again', again);
  element.append(progress.node);
  if (!again) addClaim(element);
  return {
    ...progress,
    async leave() {
      // Without motion the car changes its place under a black page.
      if (!again && matchMedia('(prefers-reduced-motion: reduce)').matches) {
        element.classList.add('covers');
        await new Promise((resolve) => { setTimeout(resolve, 2 * COVER_MS); });
      }
      await progress.leave(element);
    },
  };
}
/** After a tap the camera may be moved without anybody seeing it. */
export const covered = (): Promise<void> => new Promise((resolve) => { setTimeout(resolve, COVER_MS); });
