import { expect, test } from 'bun:test';
import { AIM_FPS, budget, choose, expected, inTime, lossOf, stepBelow } from './auto';
import { Follow, knownFrom } from './follow';
import { BIG, COMPUTER_FPS } from './levels';
import { ENTRANCE, placeOf } from './place';
import { MACHINES } from './recorded';
import { replay, SCENES } from './replay';
import { SMALL } from './small';

const FULL_HD = 1920 * 1080;
/** The canvas of a OnePlus in landscape. */
const PHONE = 2632 * 907;
/** The same every time, evenly spread over 0 .. 1. */
const noise = (i) => (i * 0.61803399) % 1;
const REST = { counts: true, passing: false, place: ENTRANCE, moving: true, led: false };

/** `seconds` with a machine so slow; `load(t)` slows it further, `frame(t)` says what else there is to a frame. */
function drive(follow, slowness, seconds, load = () => 1, frame = () => ({})) {
  const steps = [];
  let i = 0;
  for (let t = 0; t < seconds;) {
    const ms = expected(slowness * load(t), follow.choice, FULL_HD) * (0.95 + 0.1 * noise(i++));
    const dt = Math.max(1 / 60, ms / 1000);
    t += dt;
    if (follow.frame({ ...REST, ms, dt, ...frame(t) })) steps.push({ t, ...follow.choice });
  }
  return steps;
}
const laptop = (known) => new Follow(1, false, FULL_HD, AIM_FPS, BIG, known);

test('a machine that is fast enough is left alone', () => {
  expect(drive(laptop(), 1, 120)).toEqual([]);
});

test('a load that comes makes the picture coarser, not at once but within a few seconds, and once', () => {
  const steps = drive(laptop(), 1, 60, (t) => (t > 10 ? 1.4 : 1));
  expect(steps.length).toBe(1);
  expect(steps[0].t).toBeGreaterThan(11);
  expect(steps[0].t).toBeLessThan(14);
});

test('when the load goes the picture gets finer again, more slowly, but only while the camera moves', () => {
  const load = (t) => (t > 10 && t < 30 ? 1.4 : 1);
  const follow = laptop();
  const top = follow.choice;
  const steps = drive(follow, 1, 60, load);
  expect(follow.choice).toEqual(top);
  expect(steps.find((s) => s.t > 30).t).toBeGreaterThan(37);
  const standing = drive(laptop(), 1, 60, load, (t) => ({ moving: t < 30 || t > 50 }));
  expect(standing.find((s) => s.t > 30).t).toBeGreaterThan(50);
});

test('one long frame, a tab that wakes, a way of the page and frames that do not count change nothing', () => {
  expect(drive(laptop(), 1, 60, (t) => (t % 5 < 0.1 ? 4 : 1))).toEqual([]);
  expect(drive(laptop(), 2, 20, undefined, () => ({ passing: true }))).toEqual([]);
  expect(drive(laptop(), 2, 20, undefined, () => ({ counts: false }))).toEqual([]);
  const follow = laptop();
  for (let i = 0; i < 60; i++) expect(follow.frame({ ...REST, ms: 90, dt: 2 })).toBe(false);
});

test('no load makes it swing', () => {
  for (let load = 1; load < 3; load += 0.05) {
    const follow = laptop();
    const losses = [follow.choice, ...drive(follow, load, 300)].map((c) => lossOf(c, FULL_HD));
    expect(losses).toEqual(losses.toSorted((a, b) => a - b));
  }
}, 60_000);

test('a load that comes and goes is followed less and less', () => {
  const steps = drive(laptop(), 1, 600, (t) => (t % 24 < 12 ? 1.4 : 1));
  expect(steps.filter((s) => s.t > 300).length).toBeLessThanOrEqual(6);
});

test('the body on its way is dear and changes nothing, neither then nor after', () => {
  const leaving = (t) => t > 10 && t < 12.4;
  expect(drive(laptop(), 1, 30, (t) => (leaving(t) ? 1.6 : 1), (t) => ({ place: leaving(t) ? null : ENTRANCE, passing: leaving(t) }))).toEqual([]);
});

/** Front, seat, front, seat: the seat takes `dearer` times as long. */
const visits = (t) => (t % 40 > 20 ? 'seat' : ENTRANCE);
test('each view gets its level back at once, and whoever comes again tomorrow finds them all', () => {
  const dear = (t) => (visits(t) === 'seat' ? 1.5 : 1);
  const follow = laptop();
  const steps = drive(follow, 1, 200, dear, (t) => ({ place: visits(t) }));
  const [seat, front] = [follow.known.seat, follow.known[ENTRANCE]];
  expect(lossOf(seat, FULL_HD)).toBeGreaterThan(lossOf(front, FULL_HD));
  // The first time the seat is found out; from then on there are only the changes that come with the view.
  for (const { t } of steps.filter((s) => s.t > 40)) expect(t % 20).toBeLessThan(0.5);
  const tomorrow = laptop(knownFrom(JSON.parse(JSON.stringify(follow.known))));
  for (const { t } of drive(tomorrow, 1, 200, dear, (t) => ({ place: visits(t) }))) expect(t % 20).toBeLessThan(0.5);
});

test('a hot machine starts coarser everywhere, and that is forgotten by tomorrow', () => {
  const follow = laptop();
  const place = (t) => ({ place: visits(t) });
  drive(follow, 1, 40, undefined, place);
  const cool = structuredClone(follow.known);
  drive(follow, 1.5, 15, undefined, () => ({}));
  expect(lossOf(follow.choice, FULL_HD)).toBeGreaterThan(lossOf(cool[ENTRANCE], FULL_HD));
  drive(follow, 1.5, 1, undefined, () => ({ place: 'seat' }));
  expect(lossOf(follow.choice, FULL_HD)).toBeGreaterThan(lossOf(cool.seat, FULL_HD));
  expect(follow.known).toEqual(cool);
});

test('what the store holds is checked', () => {
  const good = { mix: 'medium', scale: 0.7, slowness: 1.1 };
  expect(knownFrom({ seat: good, roof: good, 'bare, far': { ...good, mix: 'best' }, 'shut, near': { ...good, slowness: 'x' }, 'shut, far': null })).toEqual({ seat: good });
  for (const raw of [null, 7, 'x', []]) expect(knownFrom(raw)).toEqual({});
});

test('another window needs no new search', () => {
  const known = { seat: { mix: 'medium', scale: 0.735, slowness: 1 } };
  const follow = new Follow(1, false, 2560 * 1440, AIM_FPS, BIG, known, false, 'seat');
  expect(expected(1, follow.choice, 2560 * 1440)).toBeLessThan(budget(COMPUTER_FPS));
  expect(follow.choice.scale).toBeGreaterThan(0.5);
});

test('a phone whose card slows down because it has time left keeps its size, one that comes too late does not', () => {
  const start = 0.7;
  const run = (ms, between) => {
    const follow = new Follow(0.8, false, PHONE, AIM_FPS, SMALL, { [ENTRANCE]: { mix: 'medium', scale: start, slowness: 0.8 } });
    for (let i = 0; i < 600; i++) follow.frame({ ...REST, ms: inTime(ms, between, AIM_FPS), dt: between / 1000 });
    return follow.choice.scale;
  };
  expect(run(16.4, 16.7)).toBe(start);
  expect(run(18, 22)).toBeLessThan(start);
  expect(run(18, 22)).toBeGreaterThanOrEqual(SMALL.enough);
  // Slower than 60, but never below what looks good while 30 hold.
  expect(run(26, 28)).toBe(SMALL.enough);
  expect(run(60, 60)).toBeLessThan(SMALL.enough);
});

test('after the graphics card has failed Auto stays one step below what was drawn, whatever was found before', () => {
  const most = stepBelow({ mix: 'high', scale: 0.7 }, FULL_HD);
  const cap = { ...BIG, most };
  expect(choose(0.3, FULL_HD, AIM_FPS, cap)).toEqual(most);
  const follow = new Follow(0.3, BIG.mixes[most.mix].knobs.shadows === 'soft', FULL_HD, AIM_FPS, cap, { [ENTRANCE]: { mix: 'high', scale: 1, slowness: 0.3 } });
  for (let i = 0; i < 60 * 120; i++) follow.frame({ ...REST, ms: 2, dt: 1 / 60 });
  expect(expected(1, follow.choice, FULL_HD)).toBeLessThanOrEqual(1.002 * expected(1, most, FULL_HD));
});

test('places: closer and farther have a gap between them, and a body on its way is nowhere', () => {
  const from = (distance) => ({ eye: [0, 0.5, distance], target: [0, 0.5, 0], up: [0, 1, 0], fovYDeg: 22 });
  const body = { way: 'apart', gone: 1, tub: true, inside: 0 };
  expect(placeOf(ENTRANCE, from(8.4), undefined, false)).toBe('shut, far');
  // 22 degrees show 0.389 m for each metre of distance.
  expect(placeOf('shut, far', from(5.6), undefined, false)).toBe('shut, far');
  expect(placeOf('shut, near', from(5.6), undefined, false)).toBe('shut, near');
  expect(placeOf('shut, near', from(3), undefined, true)).toBe('deck, near');
  expect(placeOf(ENTRANCE, from(8.4), body, false)).toBe('bare, far');
  expect(placeOf(ENTRANCE, from(8.4), { ...body, gone: 0.99 }, false)).toBe(null);
  expect(placeOf(ENTRANCE, from(8.4), { ...body, inside: 1 }, true)).toBe('inside, far');
  expect(placeOf(ENTRANCE, { ...from(1), eye: [0.35, 0.8, -0.1] }, undefined, true)).toBe('seat');
});

/** With the Auto before this one on the same frames (web/scripts/auto_replay.mjs, 2026-12-28): per cent of the time under 30 pictures
 * a second, without the body on its way, and what its picture lacked on the average (`lossOf`). */
const BEFORE = {
  'laptop, 60 Hz': { 'views in turns': [0, 0.557], 'single long frames': [0, 0.56], 'a tab that wakes': [0.8, 0.569], 'getting hot in 5 minutes': [0, 0.905], 'another program, on and off': [0, 0.803] },
  'faster, 0.75': { 'views in turns': [0, 0.285], 'getting hot in 5 minutes': [0, 0.6], 'another program, on and off': [0, 0.538] },
  'slower, 1.5': { 'views in turns': [0, 2.7], 'getting hot in 5 minutes': [0, 2.975], 'another program, on and off': [0, 2.997] },
  'phone, 60 Hz': { 'views in turns': [0.2, 0.726], 'single long frames': [0.3, 0.726], 'a tab that wakes': [1.6, 0.72], 'getting hot in 5 minutes': [7.7, 1.12], 'another program, on and off': [3.5, 1.154] },
  'slower, 3': { 'views in turns': [0, 3.3], 'getting hot in 5 minutes': [0, 3.3], 'another program, on and off': [0, 3.3] },
};
for (const [name, scenes] of Object.entries(BEFORE)) {
  test(`recorded frames, ${name}: no more often under 30 than before, no poorer, and calm while the camera stands`, () => {
    const { slowness, pixels, tables = BIG, world, ...machine } = MACHINES[name];
    const isSoft = tables.mixes[choose(slowness, pixels, AIM_FPS, tables).mix].knobs.shadows === 'soft';
    for (const [scene, [under, loss]] of Object.entries(scenes)) {
      const { steps, ...how } = SCENES[scene];
      const follow = new Follow(slowness, isSoft, pixels, AIM_FPS, tables);
      const auto = { get choice() { return follow.choice; }, frame: (f) => follow.frame({ ...f, ms: tables.clocked ? inTime(f.ms, f.between, AIM_FPS) : f.ms }) };
      const now = replay(auto, world, steps, { ...machine, ...how, tables });
      expect([scene, 100 * (now.slow - now.flight) < under + 0.3]).toEqual([scene, true]);
      expect([scene, now.loss < loss + 0.005]).toEqual([scene, true]);
      expect([scene, now.closest >= 10]).toEqual([scene, true]);
    }
  });
}
