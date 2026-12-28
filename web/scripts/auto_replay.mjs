// Auto beside an older one on the same recorded frames:
//   mkdir an unpublished file && git archive c4dd37a8 web/src/picture | tar -x -C an unpublished file
//   bun web/scripts/auto_replay.mjs an unpublished file [part of a scene's name] [machine]
import { AIM_FPS, choose, expected, inTime } from '../src/picture/auto';
import { Follow } from '../src/picture/follow';
import { BIG } from '../src/picture/levels';
import { replays, SCENES } from '../src/picture/replay';
import { MACHINES } from '../src/picture/recorded';

const folder = process.argv[2];
const older = Object.assign({}, ...await Promise.all(['auto', 'follow', 'levels', 'small'].map((name) => import(`${folder}/${name}.ts`))));
const [scene = '', only = ''] = process.argv.slice(3);
const intime = (tables, f) => ({ ...f, ms: tables.clocked ? inTime(f.ms, f.between, AIM_FPS) : f.ms });

/** Until 2026-12-28 Auto had levels and sizes only, and aimed at 60. */
function before(slowness, pixels, tables, known) {
  const theirs = tables === BIG ? older.BIG : older.SMALL;
  // The costs were others: the same frames made another number of them.
  const slow = tables === BIG ? slowness * OLD_COSTS : slowness;
  const follow = new older.Follow(slow, theirs.enough === null && older.choose(slow, pixels, AIM_FPS, theirs).level === 'low', pixels, AIM_FPS, theirs, known);
  return { follow, get choice() { return { mix: follow.choice.level, scale: follow.choice.scale }; }, frame: (f) => follow.frame(intime(tables, f)) };
}
const entrance = { mix: 'medium', level: 'medium', scale: 0.735 };
const OLD_COSTS = expected(1, entrance, 1920 * 1080) / older.expected(1, entrance, 1920 * 1080);
function now(slowness, pixels, tables, known) {
  const isSoft = tables.mixes[choose(slowness, pixels, AIM_FPS, tables).mix].knobs.shadows === 'soft';
  const follow = new Follow(slowness, isSoft, pixels, AIM_FPS, tables, known);
  return { follow, get choice() { return follow.choice; }, frame: (f) => follow.frame(intime(tables, f)) };
}

const percent = (x) => `${(100 * x).toFixed(1)}`.padStart(5);
const row = (name, r) => `  ${name.padEnd(12)} changes ${r.count.toFixed(0).padStart(3)}, standing ${r.still.toFixed(1).padStart(4)}, swings ${r.swings.toFixed(1).padStart(4)} | under 30: ${percent(r.slow)} %, without the flight ${percent(r.slow - r.flight)} % | under 40: ${percent(r.under40)} % | above 55: ${percent(r.smooth)} % | lacks ${r.loss.toFixed(3)}`;
for (const [name, { slowness, pixels, tables = BIG, world, ...machine }] of Object.entries(MACHINES)) {
  if (!name.includes(only)) continue;
  console.log(`\n### ${name}`);
  for (const [what, { steps, next, ...how }] of Object.entries(SCENES)) {
    if (!what.includes(scene)) continue;
    const options = { ...machine, ...how, tables };
    let first;
    const [old_, new_] = [() => before(slowness, pixels, tables), () => (first = now(slowness, pixels, tables))];
    const results = [['before', replays(old_, world, steps, options)], ['now', replays(new_, world, steps, options)]];
    // Of `next` where the visit after it is another one.
    const later = { ...options, ...next };
    if (next) results.push(['before, next', replays(old_, world, steps, later)]);
    const { known } = first.follow;
    results.push(['now, next', replays(() => now(slowness, pixels, tables, known), world, steps, later)]);
    console.log(what);
    const old = (i) => results[next && i > 1 ? 2 : 0][1];
    results.forEach(([who, r], i) => console.log(row(who, r) + (r.slow - r.flight > old(i).slow - old(i).flight + 0.002 ? '  WORSE' : r.slow > old(i).slow + 0.002 ? '  worse in flight' : '')));
    if (scene) for (const [who, r] of results) console.log(who, r.changes.map((c) => `${c.t.toFixed(0)}s ${c.view}${c.moving ? '' : ' (standing)'} ${c.from.mix} ${c.from.scale.toFixed(2)} > ${c.to.mix} ${c.to.scale.toFixed(2)}`).join(', '));
  }
}
