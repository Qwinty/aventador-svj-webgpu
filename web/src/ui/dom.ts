type Child = Node | string;

function fill<E extends Element>(node: E, attributes: Record<string, string>, children: Child[]): E {
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  node.append(...children);
  return node;
}

export const h = <K extends keyof HTMLElementTagNameMap>(tag: K, attributes: Record<string, string>, ...children: Child[]) =>
  fill(document.createElement(tag), attributes, children);

export const s = <K extends keyof SVGElementTagNameMap>(tag: K, attributes: Record<string, string>, ...children: Child[]) =>
  fill(document.createElementNS('http://www.w3.org/2000/svg', tag), attributes, children);

/** The keyboard has asked for what happens now. Its answers come at once, without a fade (`instant` in ui.css). */
export const atOnce = () => document.getElementById('ui')?.classList.contains('instant') === true;

/** What is to stand in a place once the old words are gone. */
const coming = new WeakMap<HTMLElement, () => void>();
/** `--dur-exit` and `--dur-enter`, a little shorter because the two follow each other. */
const [WORDS_OUT_MS, WORDS_IN_MS] = [100, 150];

/** Something new in a place that had something else: the old fades out, then the new fades in, never both at once.
 *  Asked again meanwhile, only the last `change` counts. */
export function refill(node: HTMLElement, change: () => void): void {
  const waits = coming.has(node);
  if (!waits && (atOnce() || !node.checkVisibility({ opacityProperty: true, visibilityProperty: true }))) {
    change();
    return;
  }
  coming.set(node, change);
  if (waits) return;
  const out = node.animate({ opacity: [1, 0] }, { duration: WORDS_OUT_MS, easing: 'ease', fill: 'forwards' });
  void out.finished.then(() => {
    const last = coming.get(node);
    coming.delete(node);
    last?.();
    out.cancel();
    node.animate({ opacity: [0, 1] }, { duration: WORDS_IN_MS, easing: 'ease' });
  });
}

const wordsOf = new WeakMap<HTMLElement, string>();
/** Other words in the same place. */
export function reword(node: HTMLElement, text: string): void {
  if ((wordsOf.get(node) ?? '') === text) return;
  wordsOf.set(node, text);
  refill(node, () => { node.textContent = text; });
}

const there = new WeakMap<HTMLElement, boolean>();
/** A piece of a panel comes out from under what stands above it, and goes back there, a little faster. */
export function present(node: HTMLElement, shown: boolean): void {
  if ((there.get(node) ?? !node.hidden) === shown) return;
  there.set(node, shown);
  node.inert = !shown;
  if (shown) node.hidden = false;
  if (atOnce() || !node.checkVisibility()) {
    node.hidden = !shown;
    return;
  }
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const away = { opacity: '0', transform: still ? 'none' : 'translateY(-6px)' };
  // From wherever it is, if it is still on its way.
  const { opacity, transform } = getComputedStyle(node);
  const running = node.getAnimations().filter((a) => a.id === 'present');
  const from = shown && running.length === 0 ? away : { opacity, transform };
  const go = node.animate([from, shown ? { opacity: '1', transform: 'none' } : away], { id: 'present', duration: shown ? SETTLE.duration : WORDS_OUT_MS, delay: shown && running.length === 0 ? ROOM_MS : 0, easing: SETTLE.easing, fill: 'both' });
  for (const a of running) a.cancel();
  go.finished.then(() => { node.hidden = !shown; go.cancel(); }, () => { /* turned round */ });
}

/** What comes waits until what stands below has made room, or words would pass over words. */
const ROOM_MS = 80;
/** `--dur-enter` and `--ease-out` of ui.css. */
const SETTLE = { duration: 200, easing: 'cubic-bezier(.2, 0, 0, 1)' };

/** When something in `box` comes or goes, what stands after it glides to its new place instead of jumping. Another width of
 *  the box, or its first showing, is no such change. */
export function settle(box: HTMLElement): void {
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  let width = 0;
  let places = new Map<Element, [number, number]>();
  // Told after the page is laid out and before it is painted, so nobody sees the jump.
  const sizes = new ResizeObserver(() => {
    const before = places;
    const same = box.offsetWidth === width;
    width = box.offsetWidth;
    // A panel that stands on the lower edge of the page grows upwards, and all its words with it.
    const top = box.matches('.panel') ? box.offsetTop : 0;
    places = new Map([...box.children].filter((c): c is HTMLElement => c instanceof HTMLElement && c.offsetHeight > 0).map((c) => [c, [c.offsetLeft, top + c.offsetTop]]));
    if (!same || width === 0 || still.matches || atOnce()) return;
    for (const [child, [x, y]] of places) {
      const old = before.get(child);
      // Added to what is still under way, so that a second change does not make it jump either.
      if (old && (old[0] !== x || old[1] !== y)) child.animate({ transform: [`translate(${old[0] - x}px, ${old[1] - y}px)`, 'none'] }, { ...SETTLE, composite: 'add' });
    }
  });
  // Its parts too: a panel as high as the page allows keeps its size, whatever comes into it.
  for (const node of [box, ...box.children]) sizes.observe(node);
}

/** Pixels under a camera hole or a rounded corner: `--safe-*` of ui.css. */
export function safeEdges(): { left: number; right: number; top: number } {
  const style = getComputedStyle(document.documentElement);
  const [left, right, top] = ['left', 'right', 'top'].map((edge) => parseFloat(style.getPropertyValue(`--safe-${edge}`)));
  return { left, right, top };
}

/** Writes to the page only when the value differs from the last one. */
export function latch<T>(write: (value: T) => void): (value: T) => void {
  let last: T | undefined;
  return (value) => {
    if (value === last) return;
    last = value;
    write(value);
  };
}
