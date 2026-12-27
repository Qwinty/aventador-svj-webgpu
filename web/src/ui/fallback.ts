// Where the page cannot run: a picture of the car, what it needs, and the shortest way to a browser that has it (advice.ts).
import './fallback.css';
import { LINKS, SHARE_PICTURE } from '../links';
import type { Lack } from '../needs';
import { adviceFor } from './advice';
import { createCopy } from './copy';
import { h } from './dom';

export function showFallback(box: HTMLElement, root: HTMLElement, lack: Lack): void {
  root.hidden = true;
  const { heading, text } = adviceFor({ userAgent: navigator.userAgent, maxTouchPoints: navigator.maxTouchPoints, isTelegram: 'TelegramWebviewProxy' in window || 'TelegramWebview' in window }, lack);
  const title = h('h1', { tabindex: '-1' }, 'This car needs WebGPU');
  // It is a page now, not an alarm.
  box.setAttribute('role', 'main');
  box.className = 'fallback';
  box.replaceChildren(h('div', { class: 'fallback-card' },
    h('img', { src: SHARE_PICTURE, width: '1200', height: '630', alt: 'Green Lamborghini Aventador SVJ with bronze wheels on a black mirror floor' }),
    title,
    h('p', {}, 'Your graphics card draws it live, in Chrome or Edge on a computer, or in a phone browser with WebGPU.'),
    h('h2', {}, heading),
    h('p', {}, text),
    h('div', { class: 'ways' }, createCopy('Copy URL', () => location.href), h('a', { class: 'plain', href: LINKS.source, target: '_blank', rel: 'noopener noreferrer' }, 'View on GitHub', h('span', { class: 'unseen' }, ', opens in a new tab'))),
  ));
  box.hidden = false;
  title.focus({ preventScroll: true });
}
