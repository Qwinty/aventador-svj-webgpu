import { expect, mock, test } from 'bun:test';

// Only what decides is tested here; bun has no page to put the look on.
for (const css of ['./start.css', './progress.css']) mock.module(css, () => ({}));
const { Gate } = await import('./gate');

const settled = () => new Promise((resolve) => { setTimeout(resolve); });

/** A page with a start screen. `answer`: when the browser has entered fullscreen, or refused. */
function page({ answer = Promise.resolve(), soundFails = false, leaves = Promise.resolve() } = {}) {
  const said = [];
  const times = [];
  const say = (word) => () => { said.push(word); };
  const gate = new Gate({
    full: { enter: () => { said.push('enter'); return answer; } },
    sound: { start: async () => { said.push('sound'); if (soundFails) throw new Error('no device'); }, pause: async () => { said.push('pause'); } },
    show(again) {
      said.push(again ? 'continue' : 'start');
      return { look: { loaded: ({ share }) => { said.push(share); }, tapped: say('tapped'), ready: say('ready'), leave: () => { said.push('leave'); return leaves; } }, remove: say('gone') };
    },
    wait: (ms) => new Promise((resolve) => { times.push([ms, resolve]); }),
  });
  let opened = 0;
  void gate.opened().then(() => { opened++; });
  /** Time passes. */
  const late = async () => { for (const [, resolve] of times.splice(0)) resolve(); await settled(); };
  return { gate, said, late, since: () => said.splice(0), opened: () => opened };
}

test('tapped while the car still loads: fullscreen and sound at once, the page once it is there', async () => {
  const { gate, since, opened } = page();
  gate.loaded({ share: 0.3 });
  gate.tap();
  expect(since()).toEqual(['start', 0.3, 'tapped', 'sound', 'enter']);
  await settled();
  expect([gate.closed, opened()]).toEqual([true, 0]);
  gate.ready();
  await settled();
  expect(since()).toEqual(['ready', 'leave', 'gone']);
  expect([gate.closed, opened()]).toEqual([false, 1]);
});

test('loaded before the tap: it waits for the tap, and then for the browser to be in fullscreen', async () => {
  const { promise, resolve } = Promise.withResolvers();
  const { gate, since, opened } = page({ answer: promise });
  gate.ready();
  await settled();
  expect(gate.closed).toBe(true);
  gate.tap();
  gate.tap();
  expect(since()).toEqual(['start', 'ready', 'tapped', 'sound', 'enter']);
  await settled();
  expect(gate.closed).toBe(true);
  resolve();
  await settled();
  expect([gate.closed, opened()]).toEqual([false, 1]);
});

test('nobody is locked out by a browser that never answers, sound that fails or a look that never ends', async () => {
  const never = new Promise(() => {});
  const { gate, said, late, opened } = page({ answer: never, soundFails: true, leaves: never });
  gate.ready();
  gate.tap();
  await late();
  expect([gate.closed, opened()]).toEqual([false, 1]);
  await late();
  expect(said.at(-1)).toBe('gone');
});

test('who leaves fullscreen finds the screen again, with engine and sound standing still until the next tap', async () => {
  const { gate, since } = page();
  let letGo = 0;
  gate.onClosed = () => { letGo++; };
  gate.ready();
  gate.tap();
  await settled();
  since();
  gate.left();
  expect(since()).toEqual(['pause', 'continue', 'ready']);
  expect([gate.closed, letGo]).toEqual([true, 1]);
  let on = false;
  void gate.opened().then(() => { on = true; });
  await settled();
  expect(on).toBe(false);
  gate.tap();
  await settled();
  expect(since()).toEqual(['tapped', 'sound', 'enter', 'leave', 'gone']);
  expect(on).toBe(true);
});

test('who leaves while it still loads has to tap again, and only one screen is there', async () => {
  const { gate, since } = page();
  gate.loaded({ share: 0.5 });
  gate.tap();
  await settled();
  since();
  gate.left();
  expect(since()).toEqual(['gone', 'pause', 'continue', 0.5]);
  gate.ready();
  await settled();
  expect(gate.closed).toBe(true);
  gate.tap();
  await settled();
  expect(gate.closed).toBe(false);
});

test('a late answer to the first tap does not open the screen that came after it', async () => {
  const { promise, resolve } = Promise.withResolvers();
  const { gate } = page({ answer: promise });
  gate.ready();
  gate.tap();
  gate.left();
  resolve();
  await settled();
  expect(gate.closed).toBe(true);
});

test('the share never falls', () => {
  const { gate, since } = page();
  gate.loaded({ share: 0.6 });
  gate.loaded({ share: 0.4 });
  gate.loaded({ share: 0.7 });
  expect(since()).toEqual(['start', 0.6, 0.7]);
});
