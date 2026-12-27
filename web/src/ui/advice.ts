// What somebody is told whose browser cannot run the page. No DOM here. The browser's name only chooses the words: whether the page runs is
// decided by what the browser can do (needs.ts).
import type { Lack } from '../needs';

export interface Visitor {
  userAgent: string;
  /** Touches at once: an iPad calls itself a Mac. */
  maxTouchPoints: number;
  /** Telegram shows itself by an object of its own, not always by name. */
  isTelegram: boolean;
}

/** Apps that open links in a browser of their own. `wv` is any other one on Android. */
const APPS: readonly (readonly [RegExp, string])[] = [
  [/Twitter/i, 'X'], [/Telegram/i, 'Telegram'], [/Instagram/i, 'Instagram'], [/FBAN|FBAV|FB_IAB/, 'Facebook'], [/; wv\)/, 'An app'],
];

/** What to do, as a heading and the rest of it. */
export function adviceFor({ userAgent, maxTouchPoints, isTelegram }: Visitor, lack: Lack): { heading: string; text: string } {
  const isAndroid = /Android/i.test(userAgent);
  const isApple = /iPhone|iPad|iPod/.test(userAgent) || (/Macintosh/.test(userAgent) && maxTouchPoints > 1);
  if (!isAndroid && !isApple) {
    return lack === 'memory'
      ? { heading: 'Reload the page', text: 'It did not get the shared memory it needs. If a reload does not help, open it in an up-to-date Chrome or Edge.' }
      : { heading: 'Open in Chrome or Edge', text: 'Both have WebGPU on Windows and Mac. In Chrome or Edge already? Update it, and turn on graphics acceleration in its settings.' };
  }
  const app = isTelegram ? 'Telegram' : APPS.find(([name]) => name.test(userAgent))?.[1];
  const browser = isAndroid ? 'Chrome' : 'Safari';
  const needs = isAndroid ? 'WebGPU needs Android 12 and Chrome 121, or later.' : 'WebGPU needs iOS or iPadOS 26, or later.';
  if (app) return { heading: `Open in ${browser}`, text: `${app} shows this page in a browser of its own. Choose ${browser} in its menu, or copy the URL and paste it into ${browser}. ${needs}` };
  const isThere = isAndroid ? /Chrome\//.test(userAgent) && !/SamsungBrowser|OPR\/|EdgA|Firefox/.test(userAgent) : !/CriOS|FxiOS|EdgiOS|OPT\//.test(userAgent);
  return isThere
    ? { heading: isAndroid ? 'Update Chrome' : 'Update your device', text: `${needs} If yours is up to date, open the page on a computer.` }
    : { heading: `Open in ${browser}`, text: `Copy the URL and paste it into ${browser}. ${needs}` };
}
