// The page over the picture: name, tabs with their panels, instruments, pins, hover caption.
import './ui.css';
import type { App, CreateUi, FloorPreset, LightName, PaintPreset } from '../contracts';
import { HOTSPOTS } from '../generated/abi';
import { ALA, controlsOf, NOT_HERE, type AlaState, type Controls, type PanelName } from '../interaction/controls';
import { UNITS, VIEWS, type UnitName, type ViewName } from '../interaction/director';
import { FACTS } from '../interaction/facts';
import { FLOORS, KEYS, PAINTS, SEE_INSIDE } from '../interaction/keys';
import { LIGHTS } from '../interaction/relight';
import { createAbout, createAboutMark } from './about';
import { createButtons } from './buttons';
import { createCluster } from './cluster';
import { h, present, reword, settle } from './dom';
import { createFps } from './fps';
import { createFullscreen } from './fullscreen';
import { LOW, NARROW, placeOf, type Box } from './layout';
import { createPicturePanel } from './picture';
import { createPins } from './pins';
import { createShift } from './shift';
import { awaited, choice, slider, toggle } from './widgets';
import { createSnowflake } from './snowflake';
import { telemetrySwitch } from '../telemetry/switch';

const entries = <K extends string, V>(o: Record<K, V>) => Object.entries(o) as [K, V][];

/** How long the ring on a new point of focus stays, with its coming. It fades after that. */
const RING_MS = 800;

interface Panel { tab: string; body: Node[]; sync?(): void }

/** Its heading stands beside it where the page is low. */
const titled = (title: string, node: Node) => h('div', { class: 'titled' }, h('h3', {}, title), node);
/** Side by side where the page is low. */
const pairs = (...nodes: Node[]) => {
  const node = h('div', { class: 'pairs' }, ...nodes);
  settle(node);
  return node;
};

function panels(app: App, controls: Controls, root: HTMLElement): Partial<Record<PanelName, Panel>> {
  const { openings, director } = controls;

  const paint = choice<PaintPreset>('paint', 'Paint', entries(PAINTS), (value) => controls.setPaint(value), 'paints');
  const floor = choice<FloorPreset>('floor', 'Floor', entries(FLOORS), (value) => { app.setView({ floor: value }); controls.changed(); }, 'list');
  const light = choice<LightName>('light', 'Light', entries(LIGHTS), (value) => controls.setLight(value), 'list');

  const winter = toggle('Winter', () => controls.setWinter(!controls.winter));
  const winterComes = awaited(winter.node);

  const views = entries(VIEWS).map(([name, { label }]) => {
    const button = h('button', { type: 'button', class: 'view', 'aria-pressed': 'false' }, label);
    button.onclick = () => (name === director.current && director.seated ? director.leave() : name === 'seat' || name === 'passenger' ? controls.sitDown(name) : director.show(name as ViewName));
    return { name, button };
  });

  const autoHide = toggle('Hide UI while turning', () => controls.setAutoHide(!controls.autoHide));

  const doorL = toggle('Left door', () => controls.toggle('doorL'));
  const doorR = toggle('Right door', () => controls.toggle('doorR'));
  const hood = toggle('Front trunk', () => controls.toggle('hood'));
  const deck = toggle('Engine cover', () => controls.toggle('deck'));
  const cover = toggle('Start button cover', () => controls.toggle('cover'));
  const lift = toggle('Lift', () => controls.setLift(!controls.lift.up));
  const headlights = toggle('Headlights', () => controls.setHeadlights(!controls.headlights));
  const ala = choice<AlaState>('ala', 'ALA flaps', entries(ALA).map(([k, v]) => [k, v.label] as const), (value) => controls.setAla(value), 'list');

  const inspect = toggle('Inspect mode', () => controls.setInspect(!app.inspect));
  const mechanics = toggle('Mechanics', () => controls.setBodyOff(!controls.bodyOff));
  const tub = toggle('Carbon tub stays', () => controls.setTub(!controls.tub));
  const inside = toggle('See inside', () => controls.setInside(!controls.inside));
  // From the store it is there within the time a hand takes to press.
  for (const sign of ['pointerenter', 'focus']) inside.node.addEventListener(sign, () => controls.expectInside());
  // It stays where one looks for it, and says why it does nothing.
  if (!app.seesInside) {
    inside.node.setAttribute('aria-disabled', 'true');
    inside.node.firstElementChild!.append(h('small', {}, `Not${NOT_HERE.slice(3)}`));
  }
  const slow = toggle('Slow motion', () => controls.setSlowMotion(!app.slowMotion.on));
  const units = h('div', { class: 'views' }, ...entries(UNITS).map(([name, { label }]) => {
    const button = h('button', { type: 'button', class: 'fact' }, label);
    button.onclick = () => controls.showUnit(name as UnitName);
    return button;
  }));
  const airflow = toggle('Airflow', () => controls.setAirflow(!app.view.airflow));
  const facts = h('div', { class: 'facts' }, h('h3', {}, 'Go to'), ...HOTSPOTS.map(({ key }) => {
    const button = h('button', { type: 'button', class: 'fact', 'data-fact': key }, FACTS[key].title);
    button.onclick = () => controls.visitFact(key);
    return button;
  }));

  const output = choice<'0' | '1'>('output', 'Sound output', [['0', 'Headphones'], ['1', 'Speakers']], (value) => { app.shared.setControl('audio_output', Number(value)); controls.changed(); });
  const soundState = h('p', { class: 'note', role: 'status' });
  const telemetry = toggle('V12 Telemetry', () => controls.setTelemetry(!controls.telemetry));
  const showTelemetry = app.picture ? telemetrySwitch(app, controls, root) : () => {};

  return {
    finish: {
      tab: 'Finish',
      body: [titled('Paint', paint.node), titled('Floor', floor.node), titled('Light', light.node), winter.node],
      sync() {
        paint.set(app.view.paint);
        floor.set(app.view.floor);
        light.set(app.view.light);
        winter.set(controls.winter);
        winterComes(controls.winterMaking);
      },
    },
    views: {
      tab: 'Views',
      body: [h('div', { class: 'views' }, ...views.map((v) => v.button)), autoHide.node],
      sync() {
        autoHide.set(controls.autoHide);
        for (const { name, button } of views) button.setAttribute('aria-pressed', String(name === director.current));
      },
    },
    body: {
      tab: 'Body',
      body: [pairs(lift.node, headlights.node, doorL.node, doorR.node, hood.node, deck.node, cover.node), titled('ALA flaps', ala.node)],
      sync() {
        lift.set(controls.lift.up);
        headlights.set(controls.headlights);
        doorL.set(openings.isOpen('doorL'));
        doorR.set(openings.isOpen('doorR'));
        hood.set(openings.isOpen('hood'));
        deck.set(openings.isOpen('deck'));
        cover.set(openings.isOpen('cover'));
        ala.set(controls.ala);
      },
    },
    inspect: {
      tab: 'Inspect',
      body: [pairs(inspect.node, mechanics.node, inside.node, slow.node, tub.node, ...(app.seesInside ? [airflow.node] : [])), titled('Show', units), facts],
      sync() {
        inspect.set(app.inspect);
        mechanics.set(controls.bodyOff);
        tub.set(controls.tub);
        inside.set(controls.inside);
        inside.node.setAttribute('aria-busy', String(controls.awaitsInside));
        slow.set(app.slowMotion.on);
        for (const { node } of [inside, tub, slow]) present(node, controls.bodyOff);
        airflow.set(app.view.airflow);
        present(airflow.node, !controls.bodyOff && !controls.lift.up);
        // Hidden with the page they stay, or the panel would come back without them.
        present(facts, app.inspect || controls.inside);
      },
    },
    sound: {
      tab: 'Sound',
      body: [
        output.node,
        pairs(
          slider('Volume', app.shared.getControl('master_volume'), (v) => app.shared.setControl('master_volume', v)),
          slider('Hall echo', app.shared.getControl('room_amount'), (v) => app.shared.setControl('room_amount', v)),
        ),
        telemetry.node,
        soundState,
      ],
      sync() {
        output.set(app.shared.getControl('audio_output') === 1 ? '1' : '0');
        reword(soundState, controls.soundFailed ? 'Sound failed to start. Click or tap anywhere to try again.'
          : app.audio.started ? '' : 'Sound starts with your first click or tap.');
        telemetry.set(controls.telemetry);
        showTelemetry();
      },
    },
    ...(app.picture && { picture: { tab: 'Picture', ...createPicturePanel(app, app.picture) } }),
    about: { tab: 'About', ...createAbout(app, controls) },
    keys: {
      tab: 'Keys',
      body: [
        ...KEYS.flatMap(({ title, keys }) => [
          h('h3', {}, title),
          h('dl', { class: 'keys' }, ...keys.filter((k) => k.shown && (app.seesInside || !k.bigOnly)).flatMap((k) => [
            h('dt', {}, k.shown!), h('dd', {}, k.codes.includes(SEE_INSIDE) && !app.seesInside ? `${k.does!}: ${NOT_HERE}` : k.does!)])),
        ]),
        h('p', { class: 'note' }, 'Click a door, a lid or the wing to open it, and again to close it. In the seat, point at it and its button appears.'),
        h('p', { class: 'note' }, 'Drag with the right button, or with Shift held, to move the picture. A double-click brings the car back to the middle.'),
      ],
    },
  };
}

/** A ring where the car was clicked, while the answer is on its way. */
function createReceipt(controls: Controls): HTMLElement {
  const node = h('div', { class: 'receipt', 'aria-hidden': 'true' });
  node.hidden = true;
  controls.onChange(() => {
    node.hidden = !controls.asking;
    if (controls.asking) node.style.transform = `translate(${controls.asking.x}px, ${controls.asking.y}px)`;
  });
  return node;
}

/** A ring where the lens is focused now, for a moment. */
function createFocusRing(app: App): Node[] {
  const { focus, canvas } = app;
  if (!focus) return [];
  const node = h('div', { class: 'focus-ring', 'aria-hidden': 'true' });
  let away = 0;
  focus.onSet = (at) => {
    clearTimeout(away);
    // Away first, so that it lands anew on every spot.
    node.classList.remove('shown');
    if (!at) return;
    node.style.translate = `${at[0] * canvas.clientWidth}px ${at[1] * canvas.clientHeight}px`;
    node.getBoundingClientRect();
    node.classList.add('shown');
    away = window.setTimeout(() => node.classList.remove('shown'), RING_MS);
  };
  return [node];
}

export const createUi: CreateUi = (app, root) => {
  const controls = controlsOf(app);
  const all = Object.entries(panels(app, controls, root)) as [PanelName, Panel][];

  const tabs = all.map(([name, panel]) => {
    const button = name === 'about' ? createAboutMark() : h('button', { type: 'button', class: 'tab', 'aria-expanded': 'false', 'aria-controls': `panel-${name}`, 'data-panel': name }, panel.tab);
    button.onclick = () => controls.togglePanel(name);
    const box = h('section', { class: 'panel', id: `panel-${name}`, 'aria-label': panel.tab }, ...panel.body);
    box.hidden = true;
    settle(box);
    return { name, button, box };
  });
  /** Beside the name, not among the settings. */
  const about = tabs.find((t) => t.name === 'about')!;
  const hide = h('button', { type: 'button', class: 'tab hide', 'aria-label': 'Hide UI' }, 'Hide UI');
  hide.onclick = () => controls.setVisible(false);

  const cluster = createCluster(app, controls);
  /** Where the open panel lies. */
  let place: Box | null = null;
  const measure = () => {
    const box = tabs.find((t) => t.name === controls.panel)?.box;
    place = box ? placeOf(box) : null;
    root.classList.toggle('crowding', place !== null && place.bottom > cluster.offsetTop);
  };
  const openPanel = () => (controls.panel ? place : null);
  const resized = new ResizeObserver(measure);
  for (const { box } of tabs) resized.observe(box);
  addEventListener('resize', measure);
  const crowds = [LOW, NARROW].map((query) => matchMedia(query));
  const crowd = () => { controls.crowded = crowds.some((c) => c.matches); };
  for (const c of crowds) c.addEventListener('change', crowd);
  crowd();

  const notice = h('p', { class: 'notice', role: 'alert' });
  /** What the page has to say without alarm. */
  const note = h('p', { class: 'notice', role: 'status' });
  const header = h('header', {}, h('div', { class: 'name' }, h('h1', {}, 'Aventador SVJ'), ...createSnowflake(controls), about.button), about.box,
      h('nav', { 'aria-label': 'Settings' }, ...tabs.filter((t) => t !== about).flatMap((t) => [t.button, t.box]), hide, ...createFullscreen(controls)));
  const wayBack = h('p', { class: 'way-back', role: 'status' });
  root.append(
    header,
    createButtons(app, controls, openPanel),
    createPins(app, controls, openPanel),
    createShift(app, controls),
    cluster,
    notice,
    note,
    createReceipt(controls),
    ...createFocusRing(app),
    wayBack,
  );

  // A panel the visitor works in stays when the camera moves; it is left with the next press or wheel on the car.
  root.addEventListener('pointerdown', (e) => { header.classList.toggle('used', e.target instanceof Element && e.target.closest('.panel') !== null); });
  for (const type of ['pointerdown', 'wheel'] as const) app.canvas.addEventListener(type, () => header.classList.remove('used'), { passive: true });
  const withKeyboard = matchMedia('(hover: hover)');

  let open: PanelName | null = null;
  controls.onChange(() => {
    root.classList.toggle('away', !controls.visible);
    root.classList.toggle('travelling', controls.travelling);
    root.classList.toggle('showing', controls.shift.on);
    root.classList.toggle('reading', controls.factsShown && controls.fact !== null);
    wayBack.classList.toggle('shown', controls.wayBack);
    // The words stay while they fade.
    if (controls.wayBack) wayBack.textContent = withKeyboard.matches ? 'Press H or double-click to show the UI' : 'Tap to show the UI';
    notice.classList.toggle('shown', controls.soundFailed);
    if (controls.soundFailed) notice.textContent = 'Sound failed to start. Click or tap anywhere to try again.';
    note.classList.toggle('shown', controls.said !== null);
    if (controls.said !== null) note.textContent = controls.said;
    if (controls.panel !== open) {
      const closed = tabs.find((t) => t.name === open);
      // Keep the keyboard where it was when its panel goes away.
      if (closed?.box.contains(document.activeElement)) closed.button.focus();
      header.classList.toggle('swap', open !== null && controls.panel !== null);
      open = controls.panel;
      if (!open) measure();
      for (const { name, button, box } of tabs) {
        button.setAttribute('aria-expanded', String(name === open));
        box.hidden = name !== open;
        if (name !== open) continue;
        measure();
        const tab = button.getBoundingClientRect();
        box.style.setProperty('--from', `${Math.round(tab.x + tab.width / 2 - place!.left)}px`);
      }
    }
    for (const [, panel] of all) panel.sync?.();
  });

  // A control clicked with the pointer gives the keyboard back, or Space would press it again instead of the throttle.
  let byPointer = false;
  addEventListener('pointerdown', () => { byPointer = true; }, true);
  let keys = 0;
  addEventListener('keydown', (e) => {
    byPointer = false;
    if (e.repeat) return;
    // What the key brings about is there with the next frame. Whatever comes later moves as ever.
    root.classList.add('instant');
    const press = ++keys;
    requestAnimationFrame(() => requestAnimationFrame(() => { if (press === keys) root.classList.remove('instant'); }));
  }, true);
  for (const type of ['click', 'change']) {
    root.addEventListener(type, () => {
      // But an address that is to be copied stays selected.
      if (byPointer && document.activeElement instanceof HTMLElement && !document.activeElement.matches('.address')) document.activeElement.blur();
    });
  }
  if (app.picture) {
    const { picture } = app;
    const showFps = createFps(root, picture);
    const sync = () => showFps(picture.settings.showFps);
    picture.onChange(sync);
    sync();
  }
  controls.changed();

  return {
    // For captures: at once, and without a word.
    setVisible(visible) {
      root.hidden = !visible;
      controls.setVisible(visible);
    },
  };
};
