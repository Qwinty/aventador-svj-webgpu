// Heat of the exhaust with the real engine model, faster than real time. Needs web/public/wasm (bun run wasm).
import { expect, test } from 'bun:test';
import { Exhaust } from './exhaust';
import { ControlField, SNAPSHOT_WORD, SnapshotField } from './generated/abi';
import { Driver, ENGINE } from './interaction/driver';
import { Lift } from './interaction/lift';
import { SharedState } from './shared';

const sound = new WebAssembly.Module(await Bun.file(new URL('../public/wasm/svj_audio.wasm', import.meta.url)).arrayBuffer());
const FRAME = 1 / 60;
const [PIPES, MERGES, CATALYSTS] = [0, 1, 2];
/** Where red begins to show in the dark. */
const GLOWS_K = 800;

/** With the engine running, on the lift in `gear` or on the floor. */
function car({ gear = 0, mode = 2 } = {}) {
  const x = new WebAssembly.Instance(sound).exports;
  const engine = x.svj_audio_new(48_000);
  const shared = new SharedState();
  const words = new Uint32Array(shared.buffer);
  const [lift, driver, exhaust] = [new Lift(shared), new Driver(shared), new Exhaust()];
  const controlWords = ControlField.lift.at + 1;
  const snapshotWords = SnapshotField.shift_rods.at + 4 - SNAPSHOT_WORD;
  let now = 100;
  const run = (seconds, each = () => {}) => {
    for (let t = 0; t < seconds; t += FRAME) {
      driver.update(FRAME, 1, lift.braked);
      lift.update(FRAME, false);
      new Uint32Array(x.memory.buffer, x.svj_audio_control(engine), controlWords).set(words.subarray(0, controlWords));
      let at = 0;
      for (let done = 0; done < 800; done += 128) at = x.svj_audio_process(engine, Math.min(128, 800 - done));
      words.set(new Uint32Array(x.memory.buffer, at, snapshotWords).subarray(1), SNAPSHOT_WORD + 1);
      shared.refresh();
      exhaust.update(shared, now += FRAME);
      each(t);
    }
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
  } else run(3);
  /** Only the exhaust goes on, with what the engine does now, one look every `every` seconds. */
  const rest = (seconds, every = FRAME) => {
    const end = now + seconds;
    while (now < end - 1e-9) exhaust.update(shared, now = Math.min(end, now + every));
  };
  return { shared, driver, exhaust, run, rest };
}

/** An exhaust with these temperatures and what the snapshot says to it; the clock stands at 0. */
function hot(snapshot, kelvin = [1025, 1000, 850]) {
  const exhaust = new Exhaust();
  exhaust.kelvin = [...kelvin];
  const shared = { getControl: () => 0, snapshot: (name) => snapshot[name] ?? 0 };
  exhaust.update(shared, 0);
  return { exhaust, at: (seconds) => { exhaust.update(shared, seconds); return exhaust.kelvin; } };
}
const OFF = { engine_state: ENGINE.off };
/** What the engine model settles at. */
const IDLES = { engine_state: ENGINE.running, rpm: 850, throttle_effective: 0.005 };

test('a minute of full load makes the pipes glow first, then the merges; off the gas they darken slowly', () => {
  const { shared, driver, exhaust, run, rest } = car({ gear: 4 });
  const glows = [Infinity, Infinity, Infinity];
  driver.press('key');
  driver.pressBrake('key S');
  const seen = [];
  run(60, (t) => {
    exhaust.kelvin.forEach((k, zone) => { if (k > GLOWS_K) glows[zone] = Math.min(glows[zone], t); });
    if (Math.abs(t % 10) < FRAME) seen.push(`${t.toFixed(0)} s ${exhaust.kelvin.map((k) => k.toFixed(0)).join('/')}`);
  });
  const top = exhaust.kelvin;
  console.log(`glow after ${glows.map((t) => t.toFixed(0)).join('/')} s | ${seen.join(' | ')} | ${top.map((k) => k.toFixed(0)).join('/')}`);
  expect(glows[PIPES]).toBeWithin(5, 25);
  expect(glows[MERGES]).toBeGreaterThan(glows[PIPES]);
  expect(glows[CATALYSTS]).toBeGreaterThan(glows[MERGES]);
  expect(top[PIPES]).toBeWithin(970, 1100);
  expect(top[MERGES]).toBeLessThan(top[PIPES]);
  driver.releaseAll();
  let dark = Infinity;
  run(8);
  expect(shared.snapshot('engine_state')).toBe(ENGINE.running);
  // The thin pipes have fallen below the merges, and what lies behind has hardly noticed.
  expect(exhaust.kelvin[PIPES]).toBeLessThan(exhaust.kelvin[MERGES]);
  expect(top[PIPES] - exhaust.kelvin[PIPES]).toBeGreaterThan(40);
  expect(Math.abs(top[CATALYSTS] - exhaust.kelvin[CATALYSTS])).toBeLessThan(20);
  for (let s = 9; s < 120; s++) { rest(1); if (exhaust.kelvin[PIPES] < GLOWS_K) dark = Math.min(dark, s); }
  console.log(`pipes dark ${dark} s after the foot is off`);
  expect(dark).toBeWithin(20, 45);
}, 120_000);

test.each([['STRADA', 0], ['CORSA', 2]])('on the limiter in %s nothing jumps with the bangs, and nothing gets as hot as under load', (_, mode) => {
  const { driver, exhaust, run } = car({ mode });
  driver.press('key');
  run(20);
  let [before, jump] = [exhaust.kelvin, 0];
  run(20, () => {
    exhaust.kelvin.forEach((k, zone) => { jump = Math.max(jump, Math.abs(k - before[zone])); });
    before = exhaust.kelvin;
  });
  console.log(`mode ${mode}: ${before.map((k) => k.toFixed(0)).join('/')} K after 40 s, largest step ${jump.toFixed(2)} K`);
  expect(jump).toBeLessThan(1);
  expect(before[PIPES]).toBeWithin(600, GLOWS_K);
  expect(Math.max(...before)).toBeLessThan(900);
}, 120_000);

test('with the engine off everything cools down to the room, the thin pipes first', () => {
  const { at } = hot(OFF);
  const [pipes, merges, catalysts] = at(120);
  expect(pipes).toBeLessThan(merges);
  expect(1025 - pipes).toBeGreaterThan(850 - catalysts);
  let before = at(120);
  for (let s = 130; s < 3600; s += 10) {
    const k = at(s);
    k.forEach((now, zone) => expect(now).toBeLessThanOrEqual(before[zone]));
    before = k;
  }
  for (const k of at(7200)) expect(k).toBeWithin(293, 296);
});

test('it cools by the clock, however rarely the page looks, with the engine off and at idle', () => {
  for (const does of [OFF, IDLES]) {
    for (const seconds of [30, 600]) {
      const [often, once] = [hot(does), hot(does)];
      for (let i = 1; i < seconds * 60; i++) often.at(i * FRAME);
      const [a, b] = [often.at(seconds), once.at(seconds)];
      a.forEach((k, zone) => expect(Math.abs(k - b[zone])).toBeLessThan(3));
    }
  }
});

test('what the hidden page takes for idle is what the engine does at idle', () => {
  const [seen, hidden] = [car(), car()];
  seen.run(5);
  hidden.run(5);
  seen.rest(1200);
  hidden.rest(1200, 1200);
  console.log(`idle: ${seen.exhaust.kelvin.map((k) => k.toFixed(0)).join('/')} K`);
  seen.exhaust.kelvin.forEach((k, zone) => expect(Math.abs(k - hidden.exhaust.kelvin[zone])).toBeLessThan(15));
}, 60_000);

test('nobody was on the gas while the page was hidden', () => {
  const load = { engine_state: ENGINE.running, rpm: 6500, throttle_effective: 1, torque: 700, gear: 3 };
  const { at } = hot(load, [293, 293, 293]);
  expect(Math.max(...at(60))).toBeLessThan(600);
  const [before] = at(60);
  for (let i = 1; i <= 300; i++) at(60 + i * FRAME);
  expect(at(65 + FRAME)[PIPES]).toBeGreaterThan(before + 100);
});

test.each(Object.keys(ENGINE).flatMap((was) => Object.keys(ENGINE).map((is) => [was, is])))('ten minutes unseen, the engine %s before and %s after', (was, is) => {
  const snapshot = { ...IDLES, engine_state: ENGINE[was] };
  const { exhaust, at } = hot(snapshot, [293, 293, 293]);
  snapshot.engine_state = ENGINE[is];
  const [pipes] = at(600);
  const idled = (is === 'running' || is === 'stopping') && (was === 'cranking' || was === 'running');
  if (idled) expect(pipes).toBeGreaterThan(500);
  else for (const k of exhaust.kelvin) expect(k).toBeWithin(292, 294);
});
