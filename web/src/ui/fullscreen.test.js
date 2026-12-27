import { expect, test } from 'bun:test';
import { Fullscreen } from './fullscreen';

/** A browser as far as fullscreen goes, on a phone that is held `portrait` or not. */
function phone({ enabled = true, refuses = false, locks = true, portrait = false, ...rest } = {}) {
  const calls = [];
  let held = null;
  const document = {
    fullscreenEnabled: enabled,
    fullscreenElement: null,
    documentElement: {
      async requestFullscreen(options) {
        calls.push(['enter', options]);
        if (refuses) throw new TypeError('refused');
        document.fullscreenElement = document.documentElement;
        full.switched();
      },
    },
    async exitFullscreen() {
      calls.push(['leave']);
      document.fullscreenElement = held = null;
      full.switched();
    },
  };
  const display = {
    document, touchOnly: true, installed: false,
    isPortrait: () => (held ? held === 'portrait' : portrait),
    async lock(to) {
      calls.push(['lock', to]);
      if (!locks || (!document.fullscreenElement && !display.installed)) throw new Error('refused');
      held = to;
    },
    unlock() { calls.push(['unlock']); held = null; },
    wait: async () => {},
    ...rest,
  };
  const full = new Fullscreen(display);
  return { full, display, calls, names: () => calls.map(([name]) => name), hold: (upright) => { portrait = upright; } };
}
const settled = () => new Promise((resolve) => { setTimeout(resolve); });

test('a phone enters without the browser\'s bars, held as it is', async () => {
  const { full, display, calls } = phone({ portrait: true });
  await full.enter();
  await full.enter();
  expect(calls).toEqual([['enter', { navigationUI: 'hide' }]]);
  expect([full.on, display.isPortrait()]).toEqual([true, true]);
});

test('the button turns the picture in fullscreen, and back', async () => {
  const { full, display, names } = phone({ portrait: true });
  await full.turn();
  expect([full.on, display.isPortrait(), names()]).toEqual([true, false, ['enter', 'lock']]);
  // The hand still holds it upright: let go, it turns by itself.
  await full.turn();
  expect([display.isPortrait(), names().slice(2)]).toEqual([true, ['unlock']]);
});

test('who has laid the phone down meanwhile gets the upright picture all the same', async () => {
  const { full, display, hold } = phone({ portrait: true });
  await full.turn();
  hold(false);
  await full.turn();
  expect(display.isPortrait()).toBe(true);
});

test('no button to turn where it could not work', async () => {
  const refused = phone({ locks: false });
  expect(refused.full.canTurn).toBe(true);
  await refused.full.turn();
  expect(refused.full.canTurn).toBe(false);
  for (const { full } of [phone({ lock: null }), phone({ touchOnly: false }), phone({ enabled: false })]) expect(full.canTurn).toBe(false);
  expect(phone({ installed: true }).full.canTurn).toBe(true);
});

test('it tells when it is over, whoever ended it', async () => {
  const { full, display } = phone();
  let left = 0;
  full.onLeft = () => { left++; };
  await full.enter();
  expect(left).toBe(0);
  await display.document.exitFullscreen();
  full.toggle();
  await settled();
  full.toggle();
  await settled();
  expect([full.on, left]).toEqual([false, 2]);
});

test('a computer keeps its orientation', async () => {
  const { full, names } = phone({ touchOnly: false });
  full.toggle();
  await settled();
  expect(names()).toEqual(['enter']);
});

test('a refusal changes nothing', async () => {
  const { full, names } = phone({ refuses: true });
  full.toggle();
  await settled();
  expect(names()).toEqual(['enter']);
  expect(full.on).toBe(false);
});

test('nothing to press on an iPhone or from the home screen', () => {
  // An iPhone does not know the property at all.
  for (const { full, names } of [phone({ enabled: null }), phone({ enabled: false }), phone({ installed: true })]) {
    full.toggle();
    expect(full.possible).toBe(false);
    expect(names()).toEqual([]);
  }
});
