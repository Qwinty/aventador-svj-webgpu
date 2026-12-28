import { expect, test } from 'bun:test';
import { Attention } from './attention';
import { CabinLight } from './cabinlight';

const run = (a, seconds, moving = () => false) => { for (let t = 0; t < seconds; t += 1 / 60) a.update(1 / 60, moving); };

test('the button survives the way from the part to it, and goes when nothing is pointed at', () => {
  const a = new Attention();
  a.over = 'door';
  run(a, 0.1);
  a.over = null;
  run(a, 0.3);
  expect(a.target).toBe('door');
  a.held = 'door';
  run(a, 5);
  expect(a.target).toBe('door');
  a.held = null;
  run(a, 0.6);
  expect(a.target).toBe(null);
});

test('while the pressed part moves away, what comes under the cursor does not take over', () => {
  const a = new Attention();
  a.held = 'door';
  run(a, 0.1);
  a.press('door');
  a.held = null;
  a.over = 'cover';
  run(a, 3, (t) => t === 'door');
  expect(a.target).toBe('door');
  run(a, 1.4);
  expect(a.target).toBe('door');
  run(a, 0.4);
  expect(a.target).toBe('cover');
});

test('once the cursor has moved on after a press, the next part answers at once', () => {
  const a = new Attention();
  a.held = 'deck';
  a.press('deck');
  a.held = null;
  a.over = 'wing';
  run(a, 0.2, (t) => t === 'deck');
  expect(a.target).toBe('deck');
  a.movedOn();
  run(a, 0.02, (t) => t === 'deck');
  expect(a.target).toBe('wing');
});

test('a tap shows the button without a cursor; a tap beside the car hides it', () => {
  const a = new Attention();
  a.tap('door');
  run(a, 3);
  expect(a.target).toBe('door');
  a.tap(null);
  run(a, 0.02);
  expect(a.target).toBe(null);
});

test('the keyboard shows a button too, and the cursor comes first', () => {
  const a = new Attention();
  a.focused = 'deck';
  run(a, 0.1);
  expect(a.target).toBe('deck');
  a.over = 'door';
  run(a, 0.1);
  expect(a.target).toBe('door');
});

test('the cabin light comes up with the first door and goes a moment after the last', () => {
  const light = new CabinLight();
  const go = (seconds, doors) => { for (let t = 0; t < seconds; t += 1 / 60) light.update(1 / 60, doors); return light.level; };
  expect(go(2, [0, 0])).toBe(0);
  expect(go(0.3, [0.01, 0])).toBeGreaterThan(0.3);
  expect(go(0.35, [0.2, 0])).toBe(1);
  expect(go(1, [0, 1])).toBe(1);
  expect(go(0.9, [0, 0])).toBe(1);
  expect(go(0.9, [0, 0])).toBeLessThan(0.7);
  expect(go(1, [0, 0])).toBe(0);
});

test('a pressed part can be taken back for as long as it is outlined', () => {
  const a = new Attention();
  a.over = 'door';
  run(a, 0.1);
  expect(a.returning).toBe(null);
  a.press('door');
  a.over = null;
  run(a, 1);
  expect(a.returning).toBe('door');
  run(a, 1);
  expect(a.returning).toBe(null);
  a.press('door');
  a.movedOn();
  expect(a.returning).toBe(null);
});
