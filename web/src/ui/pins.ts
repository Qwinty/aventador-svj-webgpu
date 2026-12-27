// Fact pins: seven rings that follow the car, and the card of the open one.
import type { App } from '../contracts';
import { HOTSPOTS } from '../generated/abi';
import type { Controls } from '../interaction/controls';
import { FACTS } from '../interaction/facts';
import { atOnce, h, latch, refill } from './dom';
import { besidePin, covers, LOW, NARROW, sideFor, type Box } from './layout';
import { projector } from './project';

/** One occlusion ray at most this often; a full round of pins takes about half a second. */
const RAY_EVERY_S = 0.06;
/** A surface this close in front of the anchor is the thing itself. */
const SKIN = 0.05;
/** The card goes back into its pin (`--dur-exit`) before it comes out of the next one. */
const GOES_BACK_MS = 130;
/** Keeps the card clear of the tabs above and the instruments below. */
const CARD_TOP = 170;
const CARD_BOTTOM = 300;

interface Pin {
  spot: (typeof HOTSPOTS)[number];
  place(at: string): void;
  show(visible: boolean): void;
  x: number;
  y: number;
  distance: number;
  onScreen: boolean;
  uncovered: boolean;
}

/** `panel`: where the open one lies. Pins and the card keep clear of it. */
export function createPins(app: App, controls: Controls, panel: () => Box | null): HTMLElement {
  const figure = h('span', { class: 'card-figure' });
  const title = h('h2', {});
  const text = h('p', {});
  const close = h('button', { type: 'button', class: 'card-close', 'aria-label': 'Close' }, '×');
  const shift = h('button', { type: 'button', class: 'plain' }, 'Watch a shift from 2nd to 3rd');
  shift.hidden = true;
  shift.onclick = () => controls.showShift();
  const offerShift = latch((offered: boolean) => { shift.hidden = !offered; });
  const words = h('div', {}, figure, title, text, shift);
  const card = h('aside', { class: 'card', id: 'fact-card', role: 'status' }, h('div', { class: 'card-body' }, close, words));
  card.hidden = true;
  close.onclick = () => controls.openFact(null);
  const layer = h('div', { class: 'pins' });

  const pins = HOTSPOTS.map((spot): Pin & { button: HTMLButtonElement } => {
    const button = h('button', { type: 'button', class: 'pin', 'aria-label': FACTS[spot.key].title, 'aria-controls': 'fact-card' });
    button.hidden = true;
    // The mouse opened it on the way in, so its click must not close it; keys toggle.
    button.onclick = (e) => controls.openFact(e.detail === 0 && controls.fact === spot.key ? null : spot.key);
    button.onpointerenter = (e) => { if (e.pointerType === 'mouse') controls.openFact(spot.key); };
    layer.append(button);
    return {
      spot, button, x: 0, y: 0, distance: 0, onScreen: false, uncovered: false,
      place: latch((at) => { button.style.transform = at; }),
      show: latch((visible) => { button.hidden = !visible; }),
    };
  });
  layer.append(card);

  const showLayer = latch((visible: boolean) => { layer.hidden = !visible; });
  const turnCard = latch((leftward: boolean) => { card.classList.toggle('leftward', leftward); });
  const placeCard = latch((at: string) => { card.style.transform = at; });
  const low = matchMedia(LOW);
  const narrow = matchMedia(NARROW);
  let cardSize = { width: 0, height: 0 };
  const measure = () => { cardSize = { width: card.offsetWidth, height: card.offsetHeight }; };
  new ResizeObserver(measure).observe(card);
  /** The fact whose words are on the card: it stays at that pin while it goes away. */
  let on: Controls['fact'] = null;
  let comes = 0;
  const write = (key: NonNullable<Controls['fact']>) => {
    const fact = FACTS[key];
    figure.textContent = fact.figure ?? '';
    figure.hidden = !fact.figure;
    title.textContent = fact.title;
    text.textContent = fact.text;
    on = key;
    measure();
  };
  const open = latch((key: Controls['fact']) => {
    clearTimeout(comes);
    for (const p of pins) p.button.setAttribute('aria-expanded', String(p.spot.key === key));
    const wasOpen = !card.hidden;
    if (key === null) card.hidden = true;
    // At an edge of the page the card stays where it is, and only its words change.
    else if (wasOpen && (low.matches || narrow.matches)) refill(words, () => write(key));
    else if (key === on) card.hidden = false;
    else {
      card.hidden = true;
      const show = () => { card.hidden = false; write(key); };
      if (card.checkVisibility() && !atOnce()) comes = window.setTimeout(show, GOES_BACK_MS);
      else show();
    }
  });

  let size = [innerWidth, innerHeight];
  addEventListener('resize', () => { size = [innerWidth, innerHeight]; });

  // Rays go round the pins until one whole round has passed since the last change of the picture.
  let turn = 0;
  let due = 0;
  let sinceRay = 0;
  let casting = false;
  let scene = 0;
  let lastTime = 0;

  const cast = async (pin: Pin) => {
    casting = true;
    const { distance } = pin;
    try {
      const hit = await app.pick(pin.x / size[0], pin.y / size[1]);
      pin.uncovered = !hit || hit.distance > distance - SKIN || FACTS[pin.spot.key].parts.includes(hit.part);
    } finally {
      casting = false;
    }
  };

  app.onFrameReady((frame) => {
    const shown = controls.factsShown;
    showLayer(shown);
    if (!shown) {
      due = pins.length;
      return;
    }
    open(controls.fact);
    offerShift(on === 'isr_gearbox' && controls.canShowShift);
    const project = projector(frame, size);
    for (const pin of pins) {
      // Anchors ride on the first part of their fact.
      const at = project(FACTS[pin.spot.key].parts[0], pin.spot.anchor);
      Object.assign(pin, { x: at.x, y: at.y, distance: at.distance });
      pin.onScreen = at.inFront && at.x > 8 && at.x < size[0] - 8 && at.y > 8 && at.y < size[1] - 8;
      pin.show(pin.onScreen && pin.uncovered && !covers(panel(), pin.x, pin.y));
      if (pin.onScreen) pin.place(`translate(${pin.x.toFixed(1)}px, ${pin.y.toFixed(1)}px)`);
      if (pin.spot.key === on) {
        if (low.matches) {
          // ui.css gives it a place of its own at the edge.
          turnCard(sideFor(pin.x, card.classList.contains('leftward'), cardSize.width, size[0]));
          continue;
        }
        const y = Math.min(size[1] - CARD_BOTTOM, Math.max(CARD_TOP, pin.y));
        const { x, leftward } = besidePin({ x: pin.x, y }, cardSize, panel(), size[0]);
        turnCard(leftward);
        placeCard(`translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) translate(${leftward ? '-100%' : '0'}, -50%)`);
      }
    }

    const { eye, target, fovYDeg } = frame.camera;
    const { openings } = controls;
    const now = eye[0] + eye[1] * 3 + eye[2] * 7 + target[0] * 11 + target[1] * 13 + target[2] * 17 + fovYDeg + size[0]
      + openings.value('doorL') * 19 + openings.value('doorR') * 23 + openings.value('deck') * 29 + openings.value('cover') * 31 + openings.value('hood') * 41 + (frame.view.body?.gone ?? 0) * 37 + (frame.view.body?.inside ?? 0) * 43;
    if (now !== scene) {
      scene = now;
      due = pins.length;
    }
    sinceRay += frame.timeS - lastTime;
    lastTime = frame.timeS;
    if (due === 0 || casting || sinceRay < RAY_EVERY_S) return;
    sinceRay = 0;
    due--;
    turn = (turn + 1) % pins.length;
    if (pins[turn].onScreen) void cast(pins[turn]);
  });
  return layer;
}
