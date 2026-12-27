// Auto beside an older one on the same recorded frames:
//   git show 92981ccc:web/src/picture/auto.ts > web/src/picture/auto_old.ts
//   bun web/scripts/auto_replay.mjs ../src/picture/auto_old.ts [part of a scene's name] [machine]
// (the file belongs beside its neighbours, or it does not find levels.ts; remove it afterwards)
import { AIM_FPS, inTime } from '../src/picture/auto';
import { Follow } from '../src/picture/follow';
import { BIG } from '../src/picture/levels';
import { replays, SCENES } from '../src/picture/replay';
import { MACHINES } from '../src/picture/recorded';

const older = await import(process.argv[2]);
const [scene = '', only = ''] = process.argv.slice(3);

/** As `Picture` used it before 2026-12-27. */
function before(slowness, pixels, tables) {
  const { level, scale } = older.choose(slowness, pixels, AIM_FPS, tables);
  const follow = new older.Follow(level, scale, pixels, AIM_FPS, tables);
  return {
    get choice() { return { level, scale: follow.scale }; },
    frame: ({ ms, between, dt, counts, passing }) => follow.frame(tables.clocked ? inTime(ms, between, AIM_FPS) : ms, Math.min(0.25, dt), counts, passing),
  };
}
export function now(slowness, pixels, tables, known) {
  const follow = new Follow(slowness, tables.enough === null && older.choose(slowness, pixels, AIM_FPS, tables).level === 'low', pixels, AIM_FPS, tables, known);
  return {
    follow,
    get choice() { return follow.choice; },
    frame: (f) => follow.frame({ ...f, ms: tables.clocked ? inTime(f.ms, f.between, AIM_FPS) : f.ms }),
  };
}

const percent = (x) => `${(100 * x).toFixed(1)}`.padStart(5);
const row = (name, r) => `  ${name.padEnd(12)} changes ${r.count.toFixed(0).padStart(3)}, standing ${r.still.toFixed(1).padStart(4)}, swings ${r.swings.toFixed(1).padStart(4)} | under 30: ${percent(r.slow)} %, without the flight ${percent(r.slow - r.flight)} % | above 55: ${percent(r.smooth)} % | size ${r.size.toFixed(3)} | High ${percent(r.high)} %`;
for (const [name, { slowness, pixels, tables = BIG, world, ...machine }] of Object.entries(MACHINES)) {
  if (!name.includes(only)) continue;
  console.log(`\n### ${name}`);
  for (const [what, { steps, next, ...how }] of Object.entries(SCENES)) {
    if (!what.includes(scene)) continue;
    const options = { ...machine, ...how };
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
    if (scene) for (const [who, r] of results) console.log(who, r.changes.map((c) => `${c.t.toFixed(0)}s ${c.view}${c.moving ? '' : ' (standing)'} ${c.from.level[0]}${c.from.scale.toFixed(2)}>${c.to.level[0]}${c.to.scale.toFixed(2)}`).join(', '));
  }
}
