// "Copy link" and "Copy URL": into the clipboard, or, where a browser inside an app does not let a page do that, the address stands
// there selected, for the visitor to copy.
import { h, reword } from './dom';

/** "Copied" stays this long. */
const SAID_MS = 2000;

/** `address` is asked for at each press. The words beside the button are told to screen readers, too. */
export function createCopy(words: string, address: () => string): HTMLElement {
  const button = h('button', { type: 'button', class: 'plain' }, words);
  const said = h('span', { class: 'copied', role: 'status' });
  const shown = h('input', { type: 'text', readonly: '', class: 'address', 'aria-label': 'Address of this page, ready to copy' });
  shown.hidden = true;
  let away = 0;
  const say = (text: string) => {
    clearTimeout(away);
    reword(said, text);
  };
  button.onclick = async () => {
    const text = address();
    try {
      await navigator.clipboard.writeText(text);
      shown.hidden = true;
      say('Copied');
      away = window.setTimeout(() => reword(said, ''), SAID_MS);
    } catch {
      shown.value = text;
      shown.hidden = false;
      // After the click has given the keyboard back (index.ts).
      setTimeout(() => {
        shown.focus();
        shown.setSelectionRange(0, text.length);
      });
      say('Copy the address below');
    }
  };
  return h('div', { class: 'copy' }, button, said, shown);
}
