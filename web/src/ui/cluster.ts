// The instruments along the bottom edge: start button, drive mode, tachometer, throttle pedal.
import type { App } from '../contracts';
import { FUEL_CUT_RPM, REDLINE_RPM } from '../generated/abi';
import { DRIVE_MODES, type Controls } from '../interaction/controls';
import { REVERSE, TOP_GEAR } from '../interaction/gears';
import { h, latch, reword, s } from './dom';
import { choice } from './widgets';

const SCALE_RPM = 9000;
/** The read-out steps this much, so it is legible while it runs. */
const READOUT_RPM = 50;
/** The mouse asks for the bar within this distance of the lower edge. */
const NEAR_PX = 130;

export function createCluster(app: App, controls: Controls): HTMLElement {
  const startWord = h('span', {});
  const start = h('button', { type: 'button', class: 'start' }, startWord);
  start.onclick = () => controls.ignition();
  const modes = choice('mode', 'Drive mode', DRIVE_MODES.map((m) => [m, m.toUpperCase()] as const), (m) => controls.setDriveMode(m));

  const ticks = s('svg', { viewBox: `0 0 ${SCALE_RPM} 10`, preserveAspectRatio: 'none', 'aria-hidden': 'true' });
  // First the dark edges, which only fingers get, then the lines on them.
  for (const look of ['edge', '']) {
    for (let rpm = 0; rpm <= SCALE_RPM; rpm += 250) {
      const length = rpm % 1000 === 0 ? 10 : rpm % 500 === 0 ? 6 : 3;
      ticks.append(s('line', { x1: `${rpm}`, x2: `${rpm}`, y1: '0', y2: `${length}`, class: look || (rpm >= REDLINE_RPM ? 'red' : '') }));
    }
  }
  const numbers = Array.from({ length: SCALE_RPM / 1000 + 1 }, (_, i) =>
    h('span', { style: `left:${(i * 1000 * 100) / SCALE_RPM}%`, class: i * 1000 >= REDLINE_RPM ? 'red' : '' }, `${i}`));
  const trail = h('i', { class: 'trail' });
  const needle = h('i', { class: 'needle' });
  const scale = h('div', { class: 'scale', role: 'img', 'aria-label': 'Tachometer, thousands of rpm' },
    h('div', { class: 'track' }, trail, needle), ticks, h('div', { class: 'numbers' }, ...numbers));
  const readout = h('b', {}, '0');
  const revs = h('p', { class: 'revs' }, readout, ' rpm');

  // Only on the lift do the wheels turn, so only there it has gears.
  const lower = h('button', { type: 'button', 'aria-label': 'Gear down' }, '\u2212');
  const higher = h('button', { type: 'button', 'aria-label': 'Gear up' }, '+');
  lower.onclick = () => controls.changeGear(-1);
  higher.onclick = () => controls.changeGear(1);
  const gear = h('b', {}, 'N');
  const speed = h('span', { class: 'speed' }, '0');
  const gears = h('div', { class: 'gears', role: 'group', 'aria-label': 'Gears' }, lower, gear, higher, h('p', {}, speed, ' km/h'));
  gears.hidden = true;

  const hint = h('p', { class: 'hint', role: 'status' });
  const pedal = createPedal(controls);
  const cluster = h('section', { class: 'cluster', 'aria-label': 'Engine' }, hint, start, modes.node, gears, revs, scale, pedal.node);

  // Live values: transforms and one short text, written only when they change.
  const setNeedle = latch((at: string) => {
    needle.style.transform = `translateX(${at}%)`;
    trail.style.transform = `scaleX(${Number(at) / 100})`;
  });
  const number = new Intl.NumberFormat('en-US', { useGrouping: 'always' });
  const setReadout = latch((rpm: number) => { readout.textContent = number.format(rpm); });
  // Whoever is on the gas wants to see the revs, also while turning.
  const setGas = latch((on: boolean) => { cluster.classList.toggle('gas', on); });
  const setHot = latch((hot: boolean) => { readout.classList.toggle('hot', hot); });
  const setGear = latch((at: number) => {
    gear.textContent = at === REVERSE ? 'R' : at === 0 ? 'N' : `${at}`;
    lower.disabled = at === REVERSE;
    higher.disabled = at === TOP_GEAR;
  });
  const setSpeed = latch((kmh: number) => { speed.textContent = `${kmh}`; });
  app.onFrameReady(({ live: { rpm, speedKmh } }) => {
    if (!controls.visible) return;
    setGear(controls.gear);
    setSpeed(Math.round(Math.abs(speedKmh)));
    setNeedle(((Math.min(rpm, FUEL_CUT_RPM + 200) / SCALE_RPM) * 100).toFixed(1));
    setReadout(Math.round(rpm / READOUT_RPM) * READOUT_RPM);
    setHot(rpm >= REDLINE_RPM);
    pedal.level(controls.driver.throttle);
    setGas(controls.driver.throttle > 0.02);
  });

  // In the seat the car's own instruments do this job. The bar comes back when the mouse comes near.
  const setNear = latch((near: boolean) => { cluster.classList.toggle('near', near); });
  addEventListener('pointermove', (e) => { setNear(e.pointerType !== 'touch' && e.clientY > innerHeight - NEAR_PX); });

  controls.onChange(() => {
    cluster.classList.toggle('seated', !controls.director.inOrbit);
    gears.hidden = !controls.lift.up;
    cluster.classList.toggle('lifted', controls.lift.up);
    const on = controls.engineOn;
    reword(startWord, on ? 'Stop' : 'Start');
    start.setAttribute('aria-label', on ? 'Stop engine' : 'Start engine');
    cluster.classList.toggle('on', on);
    cluster.classList.toggle('asks', controls.hint);
    // The words stay while they fade.
    if (controls.hint) hint.textContent = matchMedia('(hover: hover)').matches ? 'Engine is off. Press R or click Start' : 'Engine is off. Tap Start';
    modes.set(controls.driveMode);
  });
  return cluster;
}

/** Pressing nearer the top pushes further; sliding while held modulates. */
function createPedal(controls: Controls) {
  const fill = h('i', {});
  const ribs = s('svg', { viewBox: '0 0 44 72', 'aria-hidden': 'true' });
  for (let y = 14; y <= 58; y += 11) ribs.append(s('line', { x1: '11', x2: '33', y1: `${y}`, y2: `${y}` }));
  const plate = h('button', { type: 'button', class: 'plate', 'aria-label': 'Throttle, press and hold' }, fill, ribs);
  const node = h('div', { class: 'pedal' }, plate, h('span', { 'aria-hidden': 'true' }, 'Throttle'));
  const { driver } = controls;
  let box: DOMRect | null = null;
  const press = (e: PointerEvent) => {
    const up = 1 - (e.clientY - box!.top) / box!.height;
    driver.press('pedal', Math.min(1, Math.max(0.2, 0.2 + (up / 0.6) * 0.8)), true);
  };
  const release = () => {
    box = null;
    driver.release('pedal');
    plate.classList.remove('held');
  };
  plate.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    plate.setPointerCapture(e.pointerId);
    box = plate.getBoundingClientRect();
    plate.classList.add('held');
    press(e);
  });
  plate.addEventListener('pointermove', (e) => {
    if (!box) return;
    if (e.buttons & 1) press(e);
    else release();
  });
  for (const type of ['pointerup', 'pointercancel', 'lostpointercapture', 'blur'] as const) plate.addEventListener(type, release);
  plate.addEventListener('contextmenu', (e) => e.preventDefault());
  plate.addEventListener('keydown', (e) => {
    if (e.code !== 'Space' && e.code !== 'Enter') return;
    e.preventDefault();
    if (!e.repeat) driver.press('pedal');
  });
  plate.addEventListener('keyup', (e) => { if (e.code === 'Space' || e.code === 'Enter') release(); });
  // The window went away: a slide that goes on must not press the pedal again.
  addEventListener('blur', release);
  document.addEventListener('visibilitychange', release);
  const setLevel = latch((v: string) => { fill.style.transform = `scaleY(${v})`; });
  return { node, level: (v: number) => setLevel(v.toFixed(2)) };
}
