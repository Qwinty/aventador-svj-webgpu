import { expect, test } from 'bun:test';
import { LINGERS_MS, Rest } from './rest';

/** A page with 60 turns a second. */
const page = () => {
  let [now, running, begun] = [0, true, 0];
  const rest = new Rest(() => { running = true; begun++; });
  return {
    rest,
    get begun() { return begun; },
    get running() { return running; },
    /** Milliseconds until the loop stops, at most `ms`. */
    run(ms, finished = true) {
      const from = now;
      while (running && now - from < ms) {
        now += 16;
        running = !rest.after(now, finished);
      }
      return now - from;
    },
  };
};

test('the loop stops a while after the last picture, not before', () => {
  const p = page();
  p.run(60_000, false);
  expect(p.running).toBe(true);
  expect(p.run(60_000)).toBeWithin(LINGERS_MS, LINGERS_MS + 100);
  expect(p.running).toBe(false);
});

test('whatever wakes it starts it once, for as long again', () => {
  const p = page();
  p.run(60_000);
  p.rest.wake();
  p.rest.stir();
  expect([p.running, p.begun]).toEqual([true, 1]);
  expect(p.run(60_000)).toBeWithin(LINGERS_MS, LINGERS_MS + 100);
});

test('a glance is one turn, unless there is something to draw or somebody comes', () => {
  const p = page();
  p.rest.glance();
  expect(p.begun).toBe(0);
  p.run(60_000);
  p.rest.glance();
  expect([p.running, p.begun]).toEqual([true, 1]);
  expect(p.run(60_000)).toBe(16);
  p.rest.glance();
  p.run(16, false);
  expect(p.run(60_000)).toBeGreaterThan(LINGERS_MS - 1);
  p.rest.glance();
  p.rest.stir();
  expect(p.begun).toBe(3);
  expect(p.run(60_000)).toBeGreaterThan(LINGERS_MS - 1);
});

test('who does something has all of the time again; a change of the page itself does not hold it up', () => {
  const p = page();
  p.run(LINGERS_MS - 1000);
  p.rest.wake();
  expect(p.run(60_000)).toBeLessThan(1100);
  p.rest.stir();
  p.run(LINGERS_MS - 1000);
  p.rest.stir();
  expect(p.run(60_000)).toBeGreaterThan(LINGERS_MS - 1);
});
