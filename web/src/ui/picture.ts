// The panel "Picture": five levels for everybody, single knobs for those who want them.
import type { App } from '../contracts';
import type { Picture } from '../picture';
import { KNOBS, type Knobs } from '../picture/levels';
import { LIMITS } from '../picture/pacing';
import type { Mode } from '../picture/settings';
import { h, latch, present, refill, reword, settle } from './dom';
import { choice, toggle } from './widgets';

/** The numbers would not be readable if they changed faster. */
const READ_OUT_S = 0.5;

type Control = { node: Node; set(knobs: Knobs): void };

/** A switch for a knob with two values, a row of words for one with more. */
function knob<K extends keyof Knobs>(name: K, picture: Picture): Control {
  const { label, values, words } = KNOBS[name];
  const turn = (value: Knobs[K]) => picture.setKnob({ [name]: value });
  if (values.length === 2) {
    const { node, set } = toggle(label, () => turn(picture.knobs[name] === values[1] ? values[0] : values[1]));
    return { node, set: (knobs) => set(knobs[name] === values[1]) };
  }
  const { node, set } = choice<string>(`knob-${name}`, label, values.map((value, i) => [String(value), words[i]] as const), (text) => turn(values.find((v) => String(v) === text)!));
  return { node: h('div', { class: values.length > 3 ? 'knob wide' : 'knob' }, h('h3', {}, label), node), set: (knobs) => set(String(knobs[name])) };
}

export function createPicturePanel(app: App, picture: Picture): { body: Node[]; sync(): void } {
  const levels = choice<Exclude<Mode, 'custom'>>('picture', 'Picture quality',
    [['auto', 'Auto'], ...Object.entries(picture.tables.levels).map(([name, { label }]) => [name as keyof typeof picture.tables.levels, label] as const)], (mode) => picture.setMode(mode), 'list');
  const chosen = h('span', { role: 'status' });
  const rate = h('span', { class: 'rate' });

  const knobs = picture.tables.knobs.map((name) => knob(name, picture));
  const limit = choice<string>('fps', 'Frame limit', [['none', 'None'], ...LIMITS.toReversed().map((l) => [String(l), String(l)] as const)],
    (text) => picture.setLimit(LIMITS.find((l) => String(l) === text) ?? null));
  const evenly = h('p', { class: 'note' });
  const lens = toggle('Lens blur', () => picture.setLensBlur(!picture.settings.lensBlur));
  const back = h('button', { type: 'button', class: 'plain' }, 'Back to Auto');
  back.onclick = () => picture.setMode('auto');
  const advanced = h('div', { class: 'advanced', id: 'picture-advanced' },
    ...knobs.map((k) => k.node), ...(app.focus ? [lens.node] : []), h('div', { class: 'knob wide' }, h('h3', {}, 'Frame limit'), limit.node), evenly, back);
  advanced.hidden = true;
  settle(advanced);
  const more = h('button', { type: 'button', class: 'more', 'aria-expanded': 'false', 'aria-controls': advanced.id }, h('span', {}, 'Advanced'));
  const showFps = toggle('Show FPS', () => picture.setShowFps(!picture.settings.showFps));
  let isOpen = false;
  more.onclick = () => {
    isOpen = !isOpen;
    present(advanced, isOpen);
    more.setAttribute('aria-expanded', String(isOpen));
    readOut();
  };

  const rests = 'At rest';
  /** A number that runs is not faded: only the change between it and the words. */
  const tell = latch((text: string) => {
    if (text === rests || rate.textContent === rests) refill(rate, () => { rate.textContent = text; });
    else rate.textContent = text;
  });

  const readOut = () => {
    if (!levels.node.checkVisibility()) return;
    const { fps, ms } = picture.reading(performance.now());
    const frame = !isOpen || ms === 0 ? '' : `, ${ms.toFixed(1)} ms`;
    tell(fps === 0 ? rests : `${Math.round(fps)} FPS${frame}`);
    const { pacer, settings } = picture;
    reword(evenly, settings.limit !== null && Math.abs(pacer.fps - settings.limit) > 1.5
      ? `Your screen refreshes ${Math.round(pacer.hz)} times a second. ${Math.round(pacer.fps)} FPS is the closest even pace below ${settings.limit}.` : '');
  };
  const sync = () => {
    const { mode } = picture.settings;
    levels.set(mode === 'custom' ? null : mode);
    for (const k of knobs) k.set(picture.knobs);
    lens.set(picture.settings.lensBlur);
    showFps.set(picture.settings.showFps);
    present(lens.node, picture.stills);
    limit.set(String(picture.settings.limit ?? 'none'));
    back.disabled = mode === 'auto';
    levels.say(picture.measuring ? 'Auto' : `Auto (${picture.tables.levels[picture.near].label})`);
    reword(chosen, mode === 'custom' ? 'Custom' : mode === 'auto' && picture.measuring ? 'Measuring your graphics card' : '');
    readOut();
  };
  picture.onChange(sync);
  let since = 0;
  app.onFrame((dt) => {
    since += dt;
    if (since < READ_OUT_S) return;
    since = 0;
    readOut();
  });

  const light = picture.tables.isLight ? [h('p', { class: 'note' }, 'This is the light version for your graphics card. Medium and higher add ray tracing, airflow and See inside, but run slowly here.')] : [];
  return { body: [levels.node, h('p', { class: 'note state' }, chosen, rate), ...light, showFps.node, more, advanced], sync };
}
