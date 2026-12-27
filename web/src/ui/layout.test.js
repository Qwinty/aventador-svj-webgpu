import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { besidePin, covers, LOW, NARROW, roomTo, sideFor } from './layout';

// The OnePlus lying down, 792 x 354, with a panel at its right.
const WIDTH = 792;
const PANEL = { left: 404, top: 52, right: 764, bottom: 344 };
const CARD = { width: 300, height: 160 };

test('a button on the car goes away as soon as a panel would touch it', () => {
  expect(covers(null, 480, 140)).toBe(false);
  expect(covers(PANEL, 480, 140)).toBe(true);
  expect(covers(PANEL, 390, 140)).toBe(true);
  expect(covers(PANEL, 380, 140)).toBe(false);
  expect(covers({ ...PANEL, bottom: 200 }, 480, 230)).toBe(false);
});

test('words and cards end at the panel only where it is', () => {
  expect(roomTo(null, 140, 22, WIDTH)).toBe(WIDTH);
  expect(roomTo(PANEL, 140, 22, WIDTH)).toBe(PANEL.left);
  expect(roomTo({ ...PANEL, bottom: 200 }, 300, 22, WIDTH)).toBe(WIDTH);
});

test('without a panel the card stands on the side with more room', () => {
  expect(besidePin({ x: 400, y: 500 }, CARD, null, 1920)).toEqual({ x: 426, leftward: false });
  expect(besidePin({ x: 1200, y: 500 }, CARD, null, 1920)).toEqual({ x: 1174, leftward: true });
});

test('a card never reaches into the panel', () => {
  const panel = { left: 700, top: 62, right: 980, bottom: 500 };
  for (let x = 10; x < 700; x += 10) {
    const { x: at, leftward } = besidePin({ x, y: 300 }, CARD, panel, 1024);
    expect(leftward ? at : at + CARD.width).toBeLessThan(panel.left);
  }
});

test('at the edge the card changes sides once, when its pin comes under it', () => {
  let leftward = false;
  const sides = [396, 430, 480, 430, 400, 330].map((x) => (leftward = sideFor(x, leftward, 340, WIDTH)));
  expect(sides).toEqual([false, true, true, true, true, false]);
});

test('page and style sheet agree on the layouts', () => {
  const css = readFileSync(new URL('ui.css', import.meta.url), 'utf8');
  expect(css).toContain(`@media ${LOW} {`);
  expect(css).toContain(`@media ${NARROW} {`);
});
