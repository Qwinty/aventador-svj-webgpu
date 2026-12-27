// "Show FPS": one small line at the edge of the page. It stays while the page hides itself, for recordings, and goes with H. Switched off
// there is nothing: no element, no timer.
import type { Picture } from '../picture';
import { h } from './dom';

/** Numbers that change faster cannot be read. */
const EVERY_MS = 500;

/** What stands there: the pictures a second and the time from one to the next. The panel's own number is another one, what the graphics
 *  card works on each. */
export const fpsWords = ({ fps }: { fps: number }): string => (fps === 0 ? 'At rest' : `${Math.round(fps)} FPS · ${(1000 / fps).toFixed(1)} ms`);

/** Call the result with the state of the switch. */
export function createFps(root: HTMLElement, picture: Pick<Picture, 'reading'>): (on: boolean) => void {
  let line: { node: HTMLElement; timer: number } | null = null;
  return (on) => {
    if (on === (line !== null)) return;
    if (line) {
      clearInterval(line.timer);
      line.node.remove();
      line = null;
      return;
    }
    const node = h('p', { class: 'fps' });
    const tell = () => {
      const words = fpsWords(picture.reading(performance.now()));
      if (node.textContent !== words) node.textContent = words;
    };
    tell();
    root.append(node);
    line = { node, timer: window.setInterval(tell, EVERY_MS) };
  };
}
