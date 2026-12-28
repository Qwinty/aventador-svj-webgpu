// The keyboard. Bound to key positions (event.code), so a Russian layout works the same.
// The help panel is built from this table.
import type { FloorPreset, LightName, PaintPreset } from '../contracts';
import type { Controls } from './controls';
import { ALA, type AlaState } from './controls';
import { VIEWS, type ViewName } from './director';
import { LIGHTS } from './relight';

export const PAINTS: Record<PaintPreset, string> = {
  verde_ermes: 'Verde Ermes',
  viola_pasifae: 'Viola Pasifae',
  rosso_efesto: 'Rosso Efesto',
  blu_nethuns: 'Blu Nethuns',
};
export const FLOORS: Record<FloorPreset, string> = {
  gloss_black_epoxy: 'Black mirror',
  matte_obsidian: 'Matte obsidian',
  dark_basalt: 'Basalt slabs',
};

interface Key {
  codes: readonly string[];
  /** Shown in the help panel; keys that share a line are listed once. */
  shown?: string;
  does?: string;
  /** Only the big renderer has it. */
  bigOnly?: true;
  down(controls: Controls): void;
  /** Held keys get this on release, blur and tab switch. */
  up?(controls: Controls): void;
}

const next = <T>(list: readonly T[], now: T | null): T => list[(list.indexOf(now as T) + 1) % list.length];
const wheel = (code: string, side: 1 | -1, shown?: string, does?: string): Key => ({
  codes: [code], shown, does,
  down: (c) => c.driver.turn(code, side),
  up: (c) => c.driver.release(code),
});
const camera = (code: string, axis: 0 | 1 | 2, rate: number, shown?: string, does?: string): Key => ({
  codes: [code], shown, does,
  down: (c) => c.director.steer(axis, rate),
  up: (c) => c.director.steer(axis, 0),
});
const mode = (code: string, name: 'strada' | 'sport' | 'corsa', shown?: string, does?: string): Key => ({
  codes: [code], shown, does, down: (c) => c.setDriveMode(name),
});

/** Named by the page where it is missing, too. */
export const SEE_INSIDE = 'KeyX';

export const KEYS: { title: string; keys: Key[] }[] = [
  {
    title: 'Engine and steering',
    keys: [
      { codes: ['KeyR'], shown: 'R', does: 'start or stop the engine', down: (c) => c.ignition() },
      {
        codes: ['KeyW', 'Space'], shown: 'W', does: 'throttle, hold it down',
        down: (c) => c.driver.press('key'),
        up: (c) => c.driver.release('key'),
      },
      {
        codes: ['KeyS'], shown: 'S', does: 'brake; on the lift, in gear, hold W as well and the discs glow',
        down: (c) => c.driver.pressBrake('key S'),
        up: (c) => c.driver.release('key S'),
      },
      wheel('KeyA', 1, 'A, D', 'steer left, right'),
      wheel('KeyD', -1),
      mode('Digit1', 'strada', '1, 2, 3', 'STRADA, SPORT, CORSA'),
      mode('Digit2', 'sport'),
      mode('Digit3', 'corsa'),
      { codes: ['KeyU'], shown: 'U', does: 'lift the car, lower it', down: (c) => c.setLift(!c.lift.up) },
      { codes: ['Comma'], shown: ', .', does: 'gear down, gear up, R to 7, on the lift', down: (c) => c.changeGear(-1) },
      { codes: ['Period'], down: (c) => c.changeGear(1) },
    ],
  },
  {
    title: 'Car',
    keys: [
      { codes: ['KeyO'], shown: 'O', does: 'doors', down: (c) => c.toggleDoors() },
      { codes: ['KeyT'], shown: 'T', does: 'front trunk', down: (c) => c.toggle('hood') },
      { codes: ['KeyM'], shown: 'M', does: 'engine cover', down: (c) => c.toggle('deck') },
      { codes: ['KeyL'], shown: 'L', does: 'ALA flaps', down: (c) => c.setAla(next(Object.keys(ALA) as AlaState[], c.ala)) },
      { codes: ['KeyB'], shown: 'B', does: 'headlights', down: (c) => c.setHeadlights(!c.headlights) },
      { codes: ['KeyP'], shown: 'P', does: 'paint', down: (c) => { c.setPaint(next(Object.keys(PAINTS) as PaintPreset[], c.app.view.paint)); } },
      { codes: ['KeyG'], shown: 'G', does: 'floor', down: (c) => { c.app.setView({ floor: next(Object.keys(FLOORS) as FloorPreset[], c.app.view.floor) }); c.changed(); } },
      { codes: ['KeyK'], shown: 'K', does: 'light', down: (c) => c.setLight(next(Object.keys(LIGHTS) as LightName[], c.app.view.light)) },
      { codes: ['KeyY'], shown: 'Y', does: 'winter', down: (c) => c.setWinter(!c.winter) },
    ],
  },
  {
    title: 'View',
    keys: [
      camera('ArrowLeft', 0, -1, 'Arrows', 'turn the camera'),
      camera('ArrowRight', 0, 1),
      camera('ArrowUp', 1, 1),
      camera('ArrowDown', 1, -1),
      camera('Equal', 2, 1, '+, −', 'closer, farther'),
      camera('NumpadAdd', 2, 1),
      camera('Minus', 2, -1),
      camera('NumpadSubtract', 2, -1),
      { codes: ['KeyQ'], shown: 'Q, E', does: 'focus nearer, farther, in a close-up', bigOnly: true, down: (c) => c.app.focus?.step(-1) },
      { codes: ['KeyE'], down: (c) => c.app.focus?.step(1) },
      { codes: ['KeyV'], shown: 'V', does: 'next view', down: (c) => c.director.show(next((Object.keys(VIEWS) as ViewName[]).filter((v) => VIEWS[v].view), c.director.current)) },
      { codes: ['KeyC'], shown: 'C', does: 'get in to drive, get out', down: (c) => (c.director.seated && c.director.side === 1 ? c.director.leave() : c.sit()) },
      { codes: [SEE_INSIDE], shown: 'X', does: 'see inside the engine', down: (c) => c.setInside(!c.inside) },
      { codes: ['KeyN'], shown: 'N', does: 'mechanics without the body', down: (c) => c.setBodyOff(!c.bodyOff) },
      { codes: ['KeyI'], shown: 'I', does: 'inspect mode', down: (c) => c.setInspect(!c.app.inspect) },
      { codes: ['KeyJ'], shown: 'J', does: 'airflow', bigOnly: true, down: (c) => c.setAirflow(!c.app.view.airflow) },
      { codes: ['KeyF'], shown: 'F', does: 'fullscreen', down: (c) => c.toggleFullscreen() },
      { codes: ['KeyH'], shown: 'H', does: 'hide or show the UI', down: (c) => c.setVisible(!c.visible) },
      { codes: ['Slash', 'F1'], shown: '?', does: 'this list', down: (c) => { if (c.visible) c.togglePanel('keys'); } },
      { codes: ['Escape'], shown: 'Esc', does: 'close, get out', down: (c) => c.escape() },
    ],
  },
];

export function bindKeys(controls: Controls): void {
  const byCode = new Map(KEYS.flatMap((group) => group.keys.flatMap((key) => key.codes.map((code) => [code, key] as const))));
  const held = new Map<string, Key>();

  addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const focused = document.activeElement;
    const onControl = focused instanceof HTMLElement && focused.matches('button, input');
    // A focused control keeps the keys it needs itself.
    if (onControl && (e.code === 'Space' || e.code === 'Enter')) return;
    if (focused instanceof HTMLInputElement && e.code.startsWith('Arrow')) return;
    const key = byCode.get(e.code);
    if (!key || (key.bigOnly && !controls.app.seesInside)) return;
    e.preventDefault();
    // A key still down after the window lost and regained focus repeats: that is not a new press.
    if (e.repeat || held.has(e.code)) return;
    if (key.up) held.set(e.code, key);
    key.down(controls);
  });
  const release = (code: string) => {
    const key = held.get(code);
    held.delete(code);
    // Another key of the same pedal or axis may still be down.
    if (key && ![...held.values()].includes(key)) key.up?.(controls);
  };
  addEventListener('keyup', (e) => release(e.code));
  controls.releaseKeys = () => { for (const code of [...held.keys()]) release(code); };
}
