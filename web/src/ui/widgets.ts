// The three kinds of control the panels are made of. Native inputs, so keys and screen readers work.
import { h, latch } from './dom';

/** Radio group. */
export function choice<T extends string>(name: string, label: string, options: readonly (readonly [T, string])[], pick: (value: T) => void, look = 'row') {
  const inputs = options.map(([value]) => {
    const input = h('input', { type: 'radio', name, value });
    input.onchange = () => pick(value);
    return input;
  });
  const node = h('div', { class: `choice ${look}`, role: 'radiogroup', 'aria-label': label },
    ...options.map(([value, text], i) => h('label', { 'data-value': value }, inputs[i], h('span', {}, text))));
  const put = look === 'row' ? slidingMark(node, inputs) : () => {};
  const set = latch((value: T | null) => {
    inputs.forEach((input) => { input.checked = input.value === value; });
    put();
  });
  /** Another word for one of them. */
  const say = latch((text: string) => {
    inputs[0].nextElementSibling!.textContent = text;
    put();
  });
  return { node, set, say };
}

/** The line under the chosen word. Measured again when the row appears or a font arrives. */
function slidingMark(node: HTMLElement, inputs: HTMLInputElement[]): () => void {
  const mark = h('i', { class: 'mark', 'aria-hidden': 'true' });
  node.append(mark);
  const put = () => {
    const word = inputs.find((input) => input.checked)?.nextElementSibling;
    if (!(word instanceof HTMLElement) || !word.offsetWidth) return;
    // The label is the word's offset parent.
    const left = word.offsetLeft + (word.offsetParent as HTMLElement).offsetLeft;
    mark.style.transform = `translateX(${left}px) scaleX(${word.offsetWidth / 100})`;
    // The first place is taken without sliding there.
    if (!mark.classList.contains('placed')) requestAnimationFrame(() => mark.classList.add('placed'));
  };
  const observer = new ResizeObserver(put);
  for (const input of inputs) observer.observe(input.parentElement!);
  // Another width of the page may only move the words apart.
  addEventListener('resize', put);
  return put;
}

/** What a switch turns on is on its way: how far, 0 .. 1. Null: it is not. */
export const awaited = (node: HTMLElement) => latch((share: number | null) => {
  node.setAttribute('aria-busy', String(share !== null));
  node.style.setProperty('--at', `${(share ?? 0) * 100}%`);
});

/** On/off line. */
export function toggle(label: string, flip: () => void) {
  const node = h('button', { type: 'button', class: 'toggle', role: 'switch', 'aria-checked': 'false' }, h('span', {}, label), h('i', { 'aria-hidden': 'true' }));
  node.onclick = flip;
  return { node, set: latch((on: boolean) => node.setAttribute('aria-checked', String(on))) };
}

/** 0..1 slider shown as a percentage. */
export function slider(label: string, start: number, change: (value: number) => void) {
  const input = h('input', { type: 'range', min: '0', max: '100', step: '1', value: `${Math.round(start * 100)}` });
  const shown = h('output', {}, `${input.value}%`);
  input.oninput = () => {
    shown.textContent = `${input.value}%`;
    input.style.setProperty('--at', `${input.value}%`);
    change(Number(input.value) / 100);
  };
  input.style.setProperty('--at', `${input.value}%`);
  return h('label', { class: 'slider' }, h('span', {}, label), shown, input);
}
