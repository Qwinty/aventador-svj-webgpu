import type { CreateInteraction } from '../contracts';
import { controlsOf } from './controls';
import { bindKeys } from './keys';
import { bindPointer } from './pointer';

export const createInteraction: CreateInteraction = (app) => {
  const controls = controlsOf(app);
  bindPointer(controls);
  bindKeys(controls);
  controls.director.show('front34');

  // Whatever is touched first wakes the sound; a touch only counts once the finger lifts.
  for (const type of ['pointerdown', 'pointerup', 'keydown']) addEventListener(type, () => controls.wakeSound(), true);

  // Whoever does something else has seen enough of the shown shift, and it ends at once. A hand on the car keeps the camera there.
  addEventListener('pointerdown', () => controls.endShift(false), true);
  addEventListener('wheel', () => controls.endShift(false), { capture: true, passive: true });
  // Escape has its own order of things to end.
  addEventListener('keydown', (e) => { if (e.code !== 'Escape' && !e.repeat && !e.ctrlKey && !e.metaKey && !e.altKey) controls.endShift(true); }, true);

  // Nothing stays pressed when the page stops hearing about releases.
  addEventListener('blur', () => controls.letGo());
  document.addEventListener('visibilitychange', () => { if (document.hidden) controls.letGo(); });
  addEventListener('pagehide', () => controls.letGo());

  // For browser checks, like __svjTimer.
  Object.assign(globalThis, { __svjControls: controls });
};
