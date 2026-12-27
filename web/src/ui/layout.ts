// Who gets the place on the page: three layouts, and what has to go away from under an open panel. ui.css has the same queries.

/** A phone lying down, or a window as low. Panel and fact card take the height of the page, the instruments give way. */
export const LOW = '(max-height: 480px) and (orientation: landscape)';
/** Upright: tabs and panels at the bottom, under the thumbs. */
export const NARROW = `(max-width: 760px) and (not (${LOW}))`;

/** CSS pixels. */
export interface Box { left: number; top: number; right: number; bottom: number }

/** Half of what a finger needs around the middle of a button or a pin. */
const REACH = 22;
/** Between a card and its pin, the edge of the page or a panel. */
const GAP = 26;

/** Whether a button or pin at this place would lie on the panel, or half under it. */
export const covers = (panel: Box | null, x: number, y: number): boolean =>
  panel !== null && x > panel.left - REACH && x < panel.right + REACH && y > panel.top - REACH && y < panel.bottom + REACH;

/** How far to the right a word or a card at this height may reach. */
export const roomTo = (panel: Box | null, y: number, half: number, width: number): number =>
  panel !== null && y + half > panel.top && y - half < panel.bottom ? panel.left : width;

/** Where the card goes that follows its pin: beside it, on the side with more room, never over the panel. */
export function besidePin(pin: { x: number; y: number }, card: { width: number; height: number }, panel: Box | null, width: number): { x: number; leftward: boolean } {
  const room = roomTo(panel, pin.y, card.height / 2, width);
  const right = pin.x < width / 2 && (room === width || pin.x + GAP + card.width <= room - GAP);
  return { x: Math.min(room - GAP, Math.max(GAP, pin.x + (right ? GAP : -GAP))), leftward: !right };
}

/** On a low page the card stands at one edge. It changes sides only when it would hide its own pin. */
export const sideFor = (x: number, leftward: boolean, card: number, width: number): boolean =>
  leftward ? x > card + 2 * GAP : x > width - card - 2 * GAP;

/** The place of an element once it has stopped growing: transforms do not count. */
export function placeOf(node: HTMLElement): Box {
  let [left, top] = [0, 0];
  for (let at: HTMLElement | null = node; at; at = at.offsetParent as HTMLElement | null) {
    left += at.offsetLeft;
    top += at.offsetTop;
  }
  return { left, top, right: left + node.offsetWidth, bottom: top + node.offsetHeight };
}
