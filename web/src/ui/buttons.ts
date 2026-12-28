// The small round buttons: on the parts of the car, in an open doorway, and at the door's side of the page inside.
import type { App } from '../contracts';
import { PartId } from '../generated/abi';
import type { Controls } from '../interaction/controls';
import { DOORWAY, SPOTS, type Spot } from '../interaction/spots';
import type { TargetName } from '../interaction/targets';
import { h, latch, reword, s, safeEdges } from './dom';
import { covers, roomTo, type Box } from './layout';
import { projector, type Placed } from './project';

/** Drawn on a 16 px grid. */
const SIGNS = {
  open: 'M4.2 9.8 8 6l3.8 3.8',
  close: 'M4.2 6.2 8 10l3.8-3.8',
  press: 'M8 3.6v4M5.2 5.4a4 4 0 1 0 5.6 0',
  sit: 'M6.4 2.9a1.1 1.1 0 1 1-2.2 0a1.1 1.1 0 1 1 2.2 0M5.3 6v3.9h4.6v3.3M5.3 7.4h3.6',
  exitLeft: 'M12 8H4M7.2 4.8 4 8l3.2 3.2',
  exitRight: 'M4 8h8M8.8 4.8 12 8l-3.2 3.2',
};
type Sign = keyof typeof SIGNS;

/** A doorway offers its seat once the door is this far open and seen from this side of it. */
const DOOR_OPEN = 0.6;
const FACING = 0.12;
/** Pixels kept clear at the edges of the page, and the room a word needs. */
const EDGE = 30;
const TOP = 76;
const WORD = 170;

function roundButton(press: (byKey: boolean) => void) {
  const path = s('path', {});
  const word = h('span', { 'aria-hidden': 'true' });
  const node = h('button', { type: 'button', class: 'spot' }, h('i', {}, s('svg', { viewBox: '0 0 16 16', 'aria-hidden': 'true' }, path)), word);
  node.onclick = (e) => press(e.detail === 0);
  return {
    node,
    sign: latch((sign: Sign) => path.setAttribute('d', SIGNS[sign])),
    word: (text: string) => reword(word, text),
    name: latch((text: string) => node.setAttribute('aria-label', text)),
  };
}

/** One that follows a point of the car. */
function carButton(press: (byKey: boolean) => void) {
  const button = roundButton(press);
  const { node } = button;
  const word = node.querySelector('span')!;
  node.hidden = true;
  return {
    ...button,
    place: latch((at: string) => { node.style.transform = at; }),
    flip: latch((left: boolean) => {
      node.classList.toggle('left', left);
      // The word stands on the other side now: it comes there, it does not jump there.
      word.animate({ opacity: [0, 1] }, { duration: 150, easing: 'ease' });
    }),
    show: latch((shown: boolean) => { node.classList.toggle('shown', shown); }),
    /** Out of reach altogether, also for the keyboard. */
    remove: latch((gone: boolean) => { node.hidden = gone; }),
  };
}

/** `panel`: where the open one lies. No button shows under it or over it. */
export function createButtons(app: App, controls: Controls, panel: () => Box | null): HTMLElement {
  const { attention, director, openings } = controls;
  const layer = h('div', { class: 'spots', role: 'group', 'aria-label': 'Car' });
  let size = [innerWidth, innerHeight];
  let safe = safeEdges();
  addEventListener('resize', () => { size = [innerWidth, innerHeight]; safe = safeEdges(); });

  const parts = (Object.entries(SPOTS) as [TargetName, Spot][]).map(([target, spot]) => {
    const button = carButton(() => controls.activate(target));
    const { node } = button;
    node.addEventListener('pointerenter', (e) => { if (e.pointerType !== 'touch') attention.held = target; });
    node.addEventListener('pointerleave', () => { if (attention.held === target) attention.held = null; });
    node.addEventListener('focus', () => { if (node.matches(':focus-visible')) attention.focused = target; });
    node.addEventListener('blur', () => { if (attention.focused === target) attention.focused = null; });
    layer.append(node);
    return { target, spot, button };
  });

  /** The way in was taken with the keyboard, so it goes on inside. */
  let keyboardFollows = false;
  const doorways = DOORWAY.map((way) => {
    const button = carButton((byKey) => {
      keyboardFollows = byKey;
      attention.drop();
      director.enter(way.side);
    });
    button.sign('sit');
    button.word('Get in');
    button.name(way.name);
    layer.append(button.node);
    return { way, button };
  });

  const exit = roundButton(() => director.leave());
  exit.word('Get out');
  exit.name('Get out of the car');
  const door = roundButton(() => controls.toggle(director.side === 1 ? 'doorL' : 'doorR'));
  const cabin = h('div', { class: 'cabin', role: 'group', 'aria-label': 'Cabin' }, exit.node, door.node);
  cabin.hidden = true;
  layer.append(cabin);

  controls.onChange(() => {
    for (const { spot, button } of parts) {
      button.word(spot.word(controls));
      button.name(spot.name(controls));
      button.sign(spot.sign(controls));
    }
    const { inside, side } = director;
    if (cabin.hidden === inside) {
      cabin.hidden = !inside;
      if (!inside) keyboardFollows = false;
    }
    // Hidden things take no focus, so it waits until the page is back; the class goes after this listener.
    if (inside && keyboardFollows && !controls.travelling) {
      keyboardFollows = false;
      queueMicrotask(() => { if (document.activeElement === document.body) exit.node.focus(); });
    }
    cabin.classList.toggle('right', side === -1);
    exit.sign(side === 1 ? 'exitLeft' : 'exitRight');
    const spot = SPOTS[side === 1 ? 'doorL' : 'doorR'];
    door.word(`${spot.word(controls)} door`);
    door.name(spot.name(controls));
    door.sign(spot.sign(controls));
  });

  const put = (button: ReturnType<typeof carButton>, { x, y }: Placed) => {
    const [width, height] = size;
    button.flip(x > roomTo(panel(), y, EDGE, width) - WORD);
    button.place(`translate(${Math.min(width - EDGE - safe.right, Math.max(EDGE + safe.left, x)).toFixed(1)}px, ${Math.min(height - EDGE, Math.max(TOP + safe.top, y)).toFixed(1)}px)`);
  };
  const onPage = ({ inFront, x, y }: Placed) => inFront && x > 0 && x < size[0] && y > 0 && y < size[1] && !covers(panel(), x, y);

  app.onFrameReady((frame) => {
    if (!controls.visible) return;
    const project = projector(frame, size);
    const { inside, inOrbit } = director;
    for (const { target, spot, button } of parts) {
      // The strap of a door is there for those inside, its handle for those outside.
      const at = inside && spot.inside ? project(spot.part, spot.inside) : project(spot.part, spot.at, spot.facing);
      // Inside, a raised door is out of sight and has its button at the side of the page.
      const allowed = !controls.bodyMissing && ((inOrbit && at.inFront && !covers(panel(), at.x, at.y)) || (inside && onPage(at)));
      // Where a click on the part itself does it, only the keyboard needs the button.
      const shown = allowed && attention.target === target && (attention.focused === target || !controls.answers(target));
      // An open lid shows its back.
      const seen = at.facing > FACING || spot.sign(controls) === 'close';
      const reachable = allowed && onPage(at) && seen && at.distance < (spot.within ?? Infinity);
      button.remove(!shown && !reachable);
      button.show(shown);
      if (shown || reachable) put(button, at);
    }
    for (const { way, button } of doorways) {
      const at = project(PartId.ShellStatic, way.at, way.facing);
      const shown = !controls.bodyMissing && inOrbit && openings.value(way.side === 1 ? 'doorL' : 'doorR') > DOOR_OPEN && onPage(at) && at.facing > FACING;
      button.remove(!shown);
      button.show(shown);
      if (shown) put(button, at);
    }
  });
  return layer;
}
