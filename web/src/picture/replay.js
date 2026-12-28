// Plays recorded frame times to an Auto as the page would (`loop` in main.ts): a frame begins with a refresh of the screen if fewer
// than two are under way, the card works on one after the other. For replay.test.js and web/scripts/auto_replay.mjs.
import { expected, lossOf } from './auto';
import { BIG } from './levels';

const median = (list) => list.toSorted((a, b) => a - b)[list.length >> 1];
const FULL_HD = 1920 * 1080;
const SETTLE_S = 0.4;
const QUEUED = 2;
/** What a view is to Auto. */
export const PLACE = { front34: 'shut, far', wheel: 'shut, near', doors: 'shut, far', engine: 'deck, near', bare: 'bare, far', inside: 'inside, far', seat: 'seat' };

/** What the card takes for the n-th frame of a view: the recorded times of the nearest size, brought to this one along the line
 * through the sizes of its level. Levels that were not recorded cost what the table says, times what the view costs more. */
export function worldOf(views, pixels, tables = BIG) {
  const runs = Object.fromEntries(Object.entries(views).map(([name, list]) => [name, list.map((r) => ({ ...r, frames: r.frames.map(([ms]) => ms), middle: median(r.frames.map(([ms]) => ms)) }))]));
  const line = (list, scale) => {
    if (list.length === 1) return list[0].middle * (scale / list[0].scale) ** 1.2;
    const [x, y] = [list.map((r) => r.scale ** 2), list.map((r) => r.middle)];
    const [mx, my] = [x, y].map((v) => v.reduce((a, b) => a + b) / v.length);
    const slope = x.reduce((sum, v, i) => sum + (v - mx) * (y[i] - my), 0) / x.reduce((sum, v) => sum + (v - mx) ** 2, 0);
    return my + slope * (scale ** 2 - mx);
  };
  const found = new Map();
  const costOf = (view, { mix, scale }) => {
    const same = runs[view].filter((r) => r.mix === mix || tables.enough !== null);
    const list = same.length > 0 ? same : runs[view].filter((r) => r.mix === (tables.mixes[mix].knobs.reflections === 'full' ? 'high' : 'medium'));
    const near = list.reduce((a, b) => (Math.abs(b.scale - scale) < Math.abs(a.scale - scale) ? b : a));
    const middle = same.length > 0 ? line(list, scale) : (near.middle * expected(1, { mix, scale }, pixels, tables)) / expected(1, near, pixels, tables);
    return near.frames.map((ms) => (ms / near.middle) * middle);
  };
  return (view, choice, n) => {
    const key = `${view} ${choice.mix} ${choice.scale}`;
    if (!found.has(key)) found.set(key, costOf(view, choice));
    const frames = found.get(key);
    return frames[n % frames.length];
  };
}

/**
 * `steps`: [seconds, view, how]; how: 'moves' (default: 4 s turning, 3 s standing with the engine on), 'stands', 'turns', 'leaves' (the
 * body on its way: `leaving` times as dear as the closed car, at `leavingSize` of the size). `load(t)`: how many times as long everything takes. `stalls`: [t, ms]
 * by which the first frame from then on is late. `offset`: seconds of a refresh by which the card's work lies apart from it. `away`: [from, to] in which the page is hidden. `idle`: what the card waits after each frame, as a share of it.
 */
export function replay(auto, world, steps, { hz = 60, load = () => 1, stalls = [], away = [], idle = 0, offset = 0, leaving = 1.2, leavingSize = 1, seesInside = true, tables = BIG } = {}) {
  const ends = [];
  steps.reduce((sum, [seconds]) => (ends.push(sum + seconds), sum + seconds), 0);
  const total = ends.at(-1);
  const log = [];
  const changes = [];
  const under = [];
  let [free, last, settled, n, step, stalled] = [0, 0, 0, Math.round(offset * 7000), 0, 0];
  for (let tick = 0; tick / hz < total; tick++) {
    const t = tick / hz + offset;
    if (t >= total) break;
    if (away.some(([from, to]) => t >= from && t < to)) continue;
    while (under.length > 0 && under[0].done <= t) {
      const { done, ms, seen, began } = under.shift();
      const dt = done - last;
      last = done;
      const before = auto.choice;
      log.push({ t: done, dt, choice: before, view: seen.view, passing: seen.passing, leaving: seen.place === null });
      if (auto.frame({ ...seen, ms, between: dt * 1000, dt, counts: began >= settled })) {
        changes.push({ t: done, from: before, to: auto.choice, moving: seen.moving, view: seen.view });
        settled = done + SETTLE_S;
      }
    }
    if (under.length >= QUEUED) continue;
    while (t >= ends[step]) step++;
    const [seconds, asked, how = 'moves'] = steps[step];
    const view = asked === 'inside' && !seesInside ? 'bare' : asked;
    const inside = t - (ends[step] - seconds);
    const travels = inside < 1.2 && how !== 'stands';
    const isLeaving = how === 'leaves';
    const { mix, scale } = auto.choice;
    const ms = world(isLeaving ? 'front34' : view, { mix, scale: isLeaving ? scale * leavingSize : scale }, n++) * load(t) * (isLeaving ? leaving : 1);
    const late = stalls[stalled]?.[0] <= t ? stalls[stalled++][1] : 0;
    free = Math.max(free, t) + (ms * (1 + idle) + late) / 1000;
    under.push({ done: free, ms, began: t, seen: {
      view, place: isLeaving ? null : PLACE[view], passing: isLeaving || travels, led: travels,
      moving: travels || how === 'turns' || (how === 'moves' && inside % 7 < 4),
    } });
  }
  return { log, changes, ...sum(log, changes, tables) };
}

/** The mean of three, for what a refresh more or less decides. `make()`: an Auto. */
export function replays(make, world, steps, options = {}) {
  const runs = [0, 0.004, 0.009].map((offset) => replay(make(), world, steps, { ...options, offset }));
  const mean = Object.fromEntries(['count', 'still', 'swings', 'slow', 'flight', 'under40', 'smooth', 'loss'].map((key) => [key, runs.reduce((all, r) => all + r[key], 0) / runs.length]));
  return { ...mean, closest: Math.min(...runs.map((r) => r.closest)), changes: runs[0].changes };
}

/** Rates are those of the last half second. Frames that something else has held up tell nothing of a level. `flight`: how much of
 * `slow` is the body on its way, to which no Auto may answer. `loss`: what the picture lacked on the average (`lossOf`). */
function sum(all, changes, tables) {
  const log = all.filter((f) => f.dt < 0.25);
  const time = log.reduce((s, f) => s + f.dt, 0);
  const lacks = (choice) => lossOf(choice, FULL_HD, tables);
  let [from, held, slow, flight, under40, smooth, loss] = [0, 0, 0, 0, 0, 0, 0];
  log.forEach((f, i) => {
    const { dt } = f;
    held += f.dt;
    while (held - log[from].dt > 0.5 && from < i) held -= log[from++].dt;
    const rate = (i - from + 1) / held;
    if (rate < 29.5) slow += dt;
    if (rate < 29.5 && f.leaving) flight += dt;
    if (rate < 38 && !f.leaving) under40 += dt;
    if (rate > 55) smooth += dt;
    loss += lacks(f.choice) * dt;
  });
  const still = changes.filter((c) => !c.moving);
  // Finer, then coarser again within half a minute at the same place, or the other way round.
  const swings = changes.filter((c, i) => i > 0 && c.t - changes[i - 1].t < 30 && c.view === changes[i - 1].view
    && Math.sign(lacks(c.to) - lacks(c.from)) !== Math.sign(lacks(changes[i - 1].to) - lacks(changes[i - 1].from))).length;
  return { count: changes.length, still: still.length, swings, slow: slow / time, flight: flight / time, under40: under40 / time, smooth: smooth / time, loss: loss / time, closest: Math.min(Infinity, ...still.map((c) => c.t - (changes[changes.indexOf(c) - 1]?.t ?? -Infinity))) };
}

const TOUR = [[12, 'front34'], [14, 'seat'], [10, 'front34'], [12, 'engine'], [9, 'wheel'], [9, 'doors'], [2.4, 'bare', 'leaves'], [14, 'bare'], [10, 'inside'], [2.4, 'front34', 'leaves'], [10, 'front34'], [14, 'seat'], [8, 'engine']];
const times = (count, steps) => Array.from({ length: count }, () => steps).flat();
/** What visitors do and machines suffer. */
export const SCENES = {
  'views in turns': { steps: times(3, TOUR) },
  'the same, short stays': { steps: times(8, [[4, 'front34'], [5, 'seat'], [4, 'wheel'], [5, 'engine'], [4, 'bare']]) },
  'at one view': { steps: [[180, 'front34']] },
  'in the seat': { steps: [[5, 'front34'], [175, 'seat']] },
  'single long frames': { steps: times(2, TOUR), stalls: Array.from({ length: 40 }, (_, i) => [6 * i + 3, 350]) },
  'a tab that wakes': { steps: times(2, TOUR), away: [[20, 45], [70, 100], [130, 140]], stalls: [45, 100, 140].flatMap((at) => [0, 1, 2, 3, 4].map((i) => [at + i / 50, 120])) },
  'getting hot in 5 minutes': { steps: times(3, TOUR), load: (t) => 1 + 0.5 * Math.min(1, t / 300), next: { load: () => 1 } },
  'another program, on and off': { steps: times(2, TOUR), load: (t) => (t % 40 > 25 ? 1.45 : 1) },
  'the body, off and on': { steps: times(8, [[2.4, 'bare', 'leaves'], [6, 'bare'], [2.4, 'front34', 'leaves'], [6, 'front34']]) },
};
