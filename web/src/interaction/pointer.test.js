// What a click on the canvas does, with the real pointer code on a page of a few lines.
import { afterEach, beforeEach, expect, test } from 'bun:test';
import { Attention } from './attention';
import { OrbitCamera } from '../camera';
import { isAimed, isKeyOfCar } from './controls';
import { bindPointer } from './pointer';
import { PartId } from '../generated/abi';

const kept = globalThis.addEventListener;
let page;
beforeEach(() => { page = {}; globalThis.addEventListener = (type, heard) => { (page[type] ??= []).push(heard); }; });
afterEach(() => { globalThis.addEventListener = kept; });

const PARTS = { doorL: PartId.DoorL, doorR: PartId.DoorR, cover: PartId.StartCover, paddleUp: PartId.PaddleUp };

/** `under`: the part a ray meets now. */
function car() {
  const heard = {};
  const done = [];
  const canvas = { clientWidth: 1000, clientHeight: 500, width: 1000, height: 500, style: {}, addEventListener: (type, f) => { (heard[type] ??= []).push(f); } };
  const it = {
    under: null,
    done,
    controls: {
      app: { canvas, camera: { lastMoved: 0 }, ranges: [], focus: { at: () => { done.push('focus'); } }, pick: async () => (it.under ? { part: PARTS[it.under], position: [9, 9, 9] } : null) },
      director: { moved() {}, drag: () => false },
      attention: new Attention(),
      lift: { raised: 0 },
      openings: { isOpen: () => false },
      openingsMoving: false,
      picture: {},
      visible: true,
      calm: true,
      fact: null,
      dismiss: () => false,
      setAsking() {},
      changed() {},
      answers: (target) => target !== null,
      activate(target) { this.attention.press(target); done.push(target); },
      openFact(key) { this.fact = key; done.push('card closed'); },
    },
    /** `t`: milliseconds on the clock of the events. */
    async click(t, { x = 100, pointerType = 'mouse' } = {}) {
      const event = (at) => ({ pointerId: 1, pointerType, button: 0, buttons: 0, clientX: x, clientY: 100, movementX: 0, movementY: 0, timeStamp: at, target: canvas });
      if (pointerType === 'mouse') for (const f of page.pointermove) f(event(t - 1));
      await Bun.sleep(1);
      for (const f of [...page.pointerdown, ...heard.pointerdown]) f(event(t));
      for (const f of heard.pointerup) f(event(t + 50));
      await Bun.sleep(1);
      return done.splice(0);
    },
  };
  bindPointer(it.controls);
  return it;
}

test('a click on a door moves it, the same place takes it back, and a double-click moves it once', async () => {
  const it = car();
  it.under = 'doorL';
  expect(await it.click(1000)).toEqual(['doorL']);
  it.under = null;
  expect(await it.click(1300)).toEqual([]);
  expect(await it.click(2000)).toEqual(['doorL']);
  expect(await it.click(3000, { x: 600 })).toEqual(['focus']);
});

test('two doors one after the other both open, however fast', async () => {
  const it = car();
  it.under = 'doorL';
  await it.click(1000);
  it.under = 'doorR';
  expect(await it.click(1200, { x: 600 })).toEqual(['doorR']);
});

test('under the start cover comes what lies there, and every click on a paddle counts', async () => {
  const it = car();
  it.under = 'cover';
  expect(isKeyOfCar('cover')).toBe(true);
  expect(await it.click(1000)).toEqual(['cover']);
  it.under = 'paddleUp';
  expect(await it.click(1800)).toEqual(['paddleUp']);
  expect(await it.click(2000)).toEqual(['paddleUp']);
});

test('with a card open a click on a door moves it and closes the card, one beside the car only closes it', async () => {
  const it = car();
  it.controls.fact = 'engine';
  it.under = 'doorL';
  expect(await it.click(1000)).toEqual(['doorL', 'card closed']);
  it.controls.fact = 'engine';
  it.under = null;
  expect(await it.click(3000, { x: 600 })).toEqual(['card closed']);
});

test('a click that stops the camera on its way moves nothing', async () => {
  const it = car();
  it.under = 'doorL';
  it.controls.calm = false;
  expect(await it.click(1000)).toEqual(['focus']);
  it.controls.calm = true;
  expect(await it.click(2000)).toEqual(['doorL']);
});

test('a tap that opens a door sets no focus, one on the ground does', async () => {
  const it = car();
  it.under = 'doorL';
  expect(await it.click(1000, { pointerType: 'touch' })).toEqual(['doorL']);
  it.under = null;
  expect(await it.click(3000, { x: 600, pointerType: 'touch' })).toEqual(['focus']);
});

test('only a flight of the page and the entrance hold a click back, not a turn by hand nor the change to winter', () => {
  const camera = new OrbitCamera({ addEventListener() {}, clientHeight: 500 });
  const aimed = (hall, winter = false) => isAimed(camera, hall, winter);
  expect(aimed()).toBe(true);
  camera.turn(1, 0, 0.8);
  camera.update(1 / 60);
  expect(aimed()).toBe(true);
  camera.glideTo({ eye: [6, 1, 0], target: [0, 0.6, 0], fovYDeg: 30 });
  camera.update(1 / 60);
  expect(aimed()).toBe(false);
  for (let i = 0; i < 600; i++) camera.update(1 / 60);
  expect(aimed()).toBe(true);
  expect(aimed([0, 0, 0])).toBe(false);
  expect(aimed([0, 0, 0], true)).toBe(true);
});
