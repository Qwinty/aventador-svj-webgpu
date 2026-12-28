import { expect, test } from 'bun:test';
import { creep, Way } from './way';

const PARTS = ['monocoque', 'brakes', 'suspension', 'wheels', 'engine_bay', 'cutaway', 'cockpit', 'body'];

/** `events`: [seconds, name, or number of pieces]. Returns what was told, with the time. */
function walk(events, { parts = PARTS, kept = false, lateAt } = {}) {
  let clock = 0;
  const told = [];
  const way = new Way(parts, kept, (at) => told.push({ t: clock / 1000, ...at }), () => clock);
  for (const [t, name] of [...events, ...(lateAt ? [[lateAt, 'late']] : [])].sort((a, b) => a[0] - b[0])) {
    clock = t * 1000;
    if (name === 'late') way.late();
    else if (typeof name === 'number') way.pieces(name);
    else way.came(name);
  }
  return told;
}

/** A real first visit, whole after 11.8 s. */
const VISIT = [[0.98, 'brakes'], [1.0, 'monocoque'], [1.66, 'suspension'], [2.32, 'engine_bay'], [3.23, 'cutaway'], [3.23, 'wheels'], [4.9, 'shell'], [5.52, 'cockpit'],
  [5.88, 'front'], [6.59, 'trunk'], [8.75, 'sides'], [8.76, 'rear'], [8.77, 'bay'], [10.45, 'body']];

/** The shaders after it get more of the line than they take here, so the whole of it stands for 16.5 s. */
test('while the car is built the share follows the clock', () => {
  for (const { t, share } of walk(VISIT)) expect(Math.abs(share - t / 16.5)).toBeLessThan(0.05);
});

test('in any order it never falls, and only the screen itself can say that all is there', () => {
  const told = walk(VISIT.toReversed().map(([, name], i) => [i, name]));
  told.forEach(({ share, next, seconds }, i) => {
    expect(share).toBeGreaterThanOrEqual(told[i - 1]?.share ?? 0);
    expect(next).toBeGreaterThan(share);
    expect(next).toBeLessThanOrEqual(1);
    expect(seconds).toBeGreaterThan(0);
  });
  expect(told.at(-1).share).toBeLessThan(0.9);
});

test('a slower machine is given more time', () => {
  const [fast, slow] = [1, 3].map((times) => walk(VISIT.map(([t, name]) => [t * times, name])).at(-1).seconds);
  expect(slow / fast).toBeGreaterThan(2.5);
});

test('a kept car has one note from beginning to end, and light takes most of the time', () => {
  const told = walk(PARTS.map((name, i) => [0.36 + i * 0.003, name]), { kept: true, lateAt: 2 });
  expect(new Set(told.map((x) => x.words)).size).toBe(1);
  expect(told.at(-1).share).toBeCloseTo(0.25);
});

test('a car that was not kept after all goes on from where the line is', () => {
  const told = walk(VISIT.map(([t, name]) => [t + 2, name]), { kept: true, lateAt: 2 });
  const shares = told.map((x) => x.share);
  expect(shares).toEqual(shares.toSorted((a, b) => a - b));
  expect(told.at(-1).words).toBe('Preparing your graphics card');
});

test('single groups and the pieces of the small car', () => {
  expect(walk([[1, 'wheels'], ...['shade', 'shade paint', 'reflected car'].map((name) => [1, name])], { parts: ['wheels'] }).at(-1)).toMatchObject({ next: 1, words: 'Setting the light' });
  const told = walk([[4.7, 10], [5, 14], [7, 30], [12.8, 201], [13.4, 'first picture']], { parts: 'small' });
  expect(told.map((x) => x.words)).toEqual(['Loading the car', 'Building the wheels', 'Shaping the body', 'Setting the light', 'Setting the light']);
});

test('the line walks evenly while the next step is in time, then slower and slower, and never gets there by itself', () => {
  const at = Array.from({ length: 60 }, (_, i) => creep(i / 10));
  const steps = at.slice(1).map((v, i) => v - at[i]);
  expect(steps.slice(0, 10).every((s) => Math.abs(s - 0.065) < 1e-9)).toBe(true);
  steps.slice(1).forEach((s, i) => {
    expect(s).toBeGreaterThan(0);
    expect(s).toBeLessThanOrEqual(steps[i] + 1e-9);
  });
  expect(at.at(-1)).toBeLessThan(1);
});

test('the shaders of a first visit have a place of their own, and the line never stands at its end before them', () => {
  const told = walk([...VISIT, [11, 'finish'], [12, 'shade paint'], [13, 'shade'], [20, 'reflected car']]);
  const at = (t) => told.filter((x) => x.t === t);
  // Most pipelines are no step.
  expect(at(11)).toHaveLength(0);
  expect(at(10.45)[0]).toMatchObject({ words: 'Preparing your graphics card' });
  expect(at(10.45)[0].share).toBeLessThan(0.7);
  // While the slowest is awaited, seven seconds here.
  expect(at(13)[0].next).toBeLessThan(0.96);
  expect(at(20)[0].words).toBe('Setting the light');
});

test('a pipeline from the store is no sign that the car was kept', () => {
  const told = walk([[0.5, 'shade']], { kept: true, lateAt: 2 });
  expect(told.at(-1).words).toBe('Loading the car');
  expect(told.at(-1).next).toBeLessThan(0.9);
});
