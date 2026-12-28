// Water and oil with the real engine model, faster than real time. Needs web/public/wasm (bun run wasm).
import { expect, test } from 'bun:test';
import { Brakes } from './brakes';
import { Cooling, heatOf, IN_STILLS, LAMP } from './cooling';
import { ControlField, SNAPSHOT_WORD, SnapshotField } from './generated/abi';
import { Driver, ENGINE } from './interaction/driver';
import { Lift } from './interaction/lift';
import { SharedState } from './shared';

const sound = new WebAssembly.Module(await Bun.file(new URL('../public/wasm/svj_audio.wasm', import.meta.url)).arrayBuffer());
const FRAME = 1 / 60;
/** Temperatures go slowly, and the engine model takes long: of so many seconds it runs the first, and its mean holds for the others. With
 *  LAPSE=1 it runs all of them (minutes): the numbers are the same within a few seconds. */
const LAPSE = Number(process.env.LAPSE ?? 6);
const LIMIT_MS = LAPSE === 1 ? 600_000 : 120_000;
const MEANT = ['rpm', 'power_kw', 'road_speed_kmh'];

/** With the engine running, on the lift in `gear` or on the floor. */
function car({ gear = 0, mode = 2 } = {}) {
  const x = new WebAssembly.Instance(sound).exports;
  const engine = x.svj_audio_new(48_000);
  const shared = new SharedState();
  const words = new Uint32Array(shared.buffer);
  const [lift, driver, brakes, cooling] = [new Lift(shared), new Driver(shared), new Brakes(), new Cooling()];
  const controlWords = ControlField.lift.at + 1;
  const snapshotWords = SnapshotField.shift_rods.at + 4 - SNAPSHOT_WORD;
  let now = 100;
  const mean = {};
  const held = { getControl: (name) => shared.getControl(name), snapshot: (name) => mean[name] ?? shared.snapshot(name) };
  const run = (seconds, each = () => {}, lapse = 1) => {
    for (let t = 0; t < seconds; t += FRAME) {
      const at60 = Math.round(t * 60) % (60 * lapse);
      if (at60 >= 60) {
        brakes.update(held, FRAME);
        cooling.update(held, now += FRAME);
        if (each(t) === false) return t;
        continue;
      }
      if (at60 === 0) for (const name of MEANT) mean[name] = 0;
      driver.update(FRAME, brakes.grip, lift.braked, cooling.power);
      lift.update(FRAME, false);
      new Uint32Array(x.memory.buffer, x.svj_audio_control(engine), controlWords).set(words.subarray(0, controlWords));
      let at = 0;
      for (let done = 0; done < 800; done += 128) at = x.svj_audio_process(engine, Math.min(128, 800 - done));
      words.set(new Uint32Array(x.memory.buffer, at, snapshotWords).subarray(1), SNAPSHOT_WORD + 1);
      shared.refresh();
      for (const name of MEANT) mean[name] += shared.snapshot(name) / 60;
      brakes.update(shared, FRAME);
      cooling.update(shared, now += FRAME);
      if (each(t) === false) return t;
    }
    return Infinity;
  };
  shared.setControl('drive_mode', mode);
  shared.bumpControl('start_stop_count');
  if (gear > 0) {
    lift.up = true;
    run(6);
    for (let i = 0; i < gear; i++) {
      shared.bumpControl('shift_up_count');
      run(1.5);
    }
    expect(shared.snapshot('gear')).toBe(gear);
  } else run(2);
  /** Seconds until `reached`, at most `limit`. */
  const until = (reached, limit) => run(limit, () => !reached(), LAPSE);
  const told = () => `${cooling.water.toFixed(0)}/${cooling.oil.toFixed(0)} C ${shared.snapshot('rpm').toFixed(0)} rpm ${shared.snapshot('power_kw').toFixed(0)} kW`;
  /** The page was hidden so long. */
  const away = (seconds) => { now += seconds; };
  return { shared, driver, brakes, cooling, run, until, told, away };
}

test('idling warms the water first and then the oil, within two minutes, and there they stay', () => {
  const { cooling, run, until, told } = car();
  expect(Math.floor(cooling.heat / 2)).toBe(LAMP.cold);
  const lamp = until(() => cooling.heat < 2, 60);
  const water = lamp + until(() => cooling.water > 86, 120);
  const oil = water + until(() => cooling.oil > 88, 120);
  console.log(`idle: blue lamp out after ${lamp.toFixed(0)} s, water warm ${water.toFixed(0)} s, oil warm ${oil.toFixed(0)} s, ${told()}`);
  expect(water).toBeLessThan(75);
  expect(oil).toBeGreaterThan(water);
  expect(oil).toBeLessThan(125);
  run(120, undefined, LAPSE);
  const seen = { water: [], oil: [] };
  run(60, () => { seen.water.push(cooling.water); seen.oil.push(cooling.oil); }, LAPSE);
  console.log(`later: ${told()}`);
  for (const [values, low, high] of [[seen.water, 86, 97], [seen.oil, 92, 106]]) {
    expect(Math.min(...values)).toBeGreaterThan(low);
    expect(Math.max(...values)).toBeLessThan(high);
  }
  expect(cooling.cut).toBe(false);
}, LIMIT_MS);

// The lowest, one in the middle, the highest; the mildest pedal and the sharpest.
test.each([[1, 2], [4, 2], [4, 0], [7, 1]])('gear %i, mode %i: full gas against the brake is cut, holds without stalling, and comes back off the gas', (gear, mode) => {
  const { shared, driver, cooling, run, until, told } = car({ gear, mode });
  driver.press('key');
  driver.pressBrake('key S');
  const seen = [];
  let warned = false;
  const after = until(() => { warned ||= Math.floor(cooling.heat / 2) === LAMP.hot; return cooling.cut; }, 180);
  expect(warned).toBe(true);
  seen.push(`cut after ${after.toFixed(0)} s ${told()}`);
  expect(after).toBeGreaterThan(40);
  expect(after).toBeLessThan(150);
  // The power goes smoothly.
  let steepest = 0;
  let before = shared.getControl('throttle');
  run(5, () => { const at = shared.getControl('throttle'); steepest = Math.max(steepest, Math.abs(at - before)); before = at; });
  expect(steepest).toBeLessThan(0.02);
  expect(before).toBeCloseTo([0.294, 0.210, 0.134][mode], 3);
  let [lowest, changes, was, hottest] = [Infinity, 0, true, 0];
  run(90, () => {
    lowest = Math.min(lowest, shared.snapshot('rpm'));
    hottest = Math.max(hottest, cooling.water);
    if (cooling.cut !== was) { changes++; was = cooling.cut; }
  }, LAPSE);
  seen.push(`90 s later ${told()}, lowest ${lowest.toFixed(0)} rpm, hottest ${hottest.toFixed(1)} C`);
  expect(shared.snapshot('engine_state')).toBe(ENGINE.running);
  expect(lowest).toBeGreaterThan(1500);
  expect(changes).toBe(0);
  expect(hottest).toBeLessThan(124);
  driver.release('key');
  driver.release('key S');
  const back = until(() => !cooling.cut && cooling.power === 1, 90);
  seen.push(`back ${back.toFixed(0)} s after the foot is off`);
  expect(back).toBeLessThan(60);
  driver.press('key');
  run(1);
  expect(shared.getControl('throttle')).toBe(1);
  console.log(`gear ${gear} mode ${mode}: ${seen.join(' | ')}`);
}, LIMIT_MS);

test('let go at the hottest, it idles itself cool', () => {
  const { driver, cooling, until, told, shared } = car({ gear: 4 });
  driver.press('key');
  driver.pressBrake('key S');
  until(() => cooling.cut, 180);
  driver.releaseAll();
  const back = until(() => !cooling.cut, 90);
  console.log(`cut to clear at idle: ${back.toFixed(0)} s, ${told()}`);
  expect(back).toBeGreaterThan(5);
  expect(back).toBeLessThan(60);
  expect(shared.snapshot('engine_state')).toBe(ENGINE.running);
}, LIMIT_MS);

test('revving in neutral heats, but never cuts', () => {
  const { driver, cooling, run, told } = car();
  driver.press('key');
  run(180, undefined, LAPSE);
  console.log(`three minutes on the limiter: ${told()}`);
  expect(cooling.cut).toBe(false);
}, LIMIT_MS);

test('off while hot and on again: still hot, then cool; the dash rests while it is off', () => {
  const { shared, driver, cooling, run, until } = car({ gear: 4 });
  driver.press('key');
  driver.pressBrake('key S');
  until(() => cooling.cut, 180);
  driver.releaseAll();
  shared.bumpControl('start_stop_count');
  run(20, () => shared.snapshot('engine_state') !== ENGINE.off);
  const rests = cooling.heat;
  expect(rests).toBeLessThan(2);
  run(3);
  expect(cooling.heat).toBe(rests);
  shared.bumpControl('start_stop_count');
  run(3);
  expect(shared.snapshot('engine_state')).toBe(ENGINE.running);
  expect(Math.floor(cooling.heat / 2)).toBe(LAMP.cut);
  expect(until(() => !cooling.cut, 90)).toBeLessThan(60);
}, LIMIT_MS);

test('a page that comes back after an hour has idled meanwhile, or cooled down with the engine off', () => {
  const { shared, driver, cooling, run, until, away } = car({ gear: 4 });
  driver.press('key');
  driver.pressBrake('key S');
  until(() => cooling.cut, 180);
  driver.releaseAll();
  away(3600);
  run(FRAME);
  expect(cooling.cut).toBe(false);
  expect(cooling.power).toBe(1);
  expect(cooling.water).toBeGreaterThan(86);
  expect(cooling.water).toBeLessThan(98.5);
  shared.bumpControl('start_stop_count');
  run(20, () => shared.snapshot('engine_state') !== ENGINE.off);
  away(1e6);
  run(FRAME);
  for (const celsius of [cooling.water, cooling.oil]) {
    // As warm as at the first start, not as cold as the room.
    expect(celsius).toBeGreaterThan(59);
    expect(celsius).toBeLessThan(62);
  }
}, LIMIT_MS);

test('stills show what older ones did, and what they ask for', () => {
  const cooling = new Cooling();
  cooling.show(IN_STILLS);
  expect(Math.fround(cooling.heat)).toBe(Math.fround(0.62));
  // The figures printed beside the scale.
  expect([50, 130, 170].map((oil) => heatOf(oil, LAMP.none))).toEqual([0, 0.5, 1]);
  cooling.show([60, 60]);
  expect(Math.floor(cooling.heat / 2)).toBe(LAMP.cold);
  cooling.show([114, 130]);
  expect(Math.floor(cooling.heat / 2)).toBe(LAMP.hot);
  cooling.show([120, 150]);
  expect(Math.floor(cooling.heat / 2)).toBe(LAMP.cut);
  cooling.show(IN_STILLS);
  expect(cooling.heat).toBe(0.62);
});
