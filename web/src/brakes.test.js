// Gas and brake on the lift with the real engine model, faster than real time. Needs web/public/wasm (bun run wasm).
import { expect, test } from 'bun:test';
import { Brakes, DARK_K, glowOf, GLOWS_FROM_K, smokeOf, WARM_K } from './brakes';
import { ControlField, SNAPSHOT_WORD, SnapshotField } from './generated/abi';
import { Driver, ENGINE } from './interaction/driver';
import { Lift } from './interaction/lift';
import { SharedState } from './shared';

const sound = new WebAssembly.Module(await Bun.file(new URL('../public/wasm/svj_audio.wasm', import.meta.url)).arrayBuffer());
const FRAME = 1 / 60;

/** On the lift with the engine running, in `gear`. */
function car(gear) {
  const x = new WebAssembly.Instance(sound).exports;
  const engine = x.svj_audio_new(48_000);
  const shared = new SharedState();
  const words = new Uint32Array(shared.buffer);
  const [lift, driver, brakes] = [new Lift(shared), new Driver(shared), new Brakes()];
  const controlWords = ControlField.lift.at + 1;
  const snapshotWords = SnapshotField.shift_rods.at + 4 - SNAPSHOT_WORD;
  let now = 100;
  const run = (seconds, each = () => {}) => {
    for (let t = 0; t < seconds; t += FRAME) {
      driver.update(FRAME, brakes.grip, lift.braked);
      lift.update(FRAME, false);
      new Uint32Array(x.memory.buffer, x.svj_audio_control(engine), controlWords).set(words.subarray(0, controlWords));
      let at = 0;
      for (let done = 0; done < 800; done += 128) at = x.svj_audio_process(engine, Math.min(128, 800 - done));
      words.set(new Uint32Array(x.memory.buffer, at, snapshotWords).subarray(1), SNAPSHOT_WORD + 1);
      shared.refresh();
      brakes.update(shared, now += FRAME);
      each(t);
    }
  };
  shared.setControl('drive_mode', 2);
  shared.bumpControl('start_stop_count');
  lift.up = true;
  run(6);
  for (let i = 0; i < gear; i++) {
    shared.bumpControl('shift_up_count');
    run(1.5);
  }
  expect(shared.snapshot('gear')).toBe(gear);
  return { shared, lift, driver, brakes, run };
}

test('braking alone stops the wheels, warms the discs a little and leaves the engine running', () => {
  const { shared, driver, brakes, run } = car(3);
  driver.press('key');
  run(3);
  driver.release('key');
  const fast = shared.snapshot('road_speed_kmh');
  expect(fast).toBeGreaterThan(80);
  driver.pressBrake('key S');
  run(3);
  expect(Math.abs(shared.snapshot('road_speed_kmh'))).toBeLessThan(1);
  expect(brakes.hottest).toBeGreaterThan(293.5);
  expect(brakes.hottest).toBeLessThan(400);
  driver.release('key S');
  run(2);
  expect(shared.getControl('brake')).toBe(0);
  expect(shared.snapshot('engine_state')).toBe(ENGINE.running);
}, 60_000);

// The lowest, where the brake is weaker than the engine, one in the middle, and the highest.
test.each([1, 4, 7])('gas and brake together in gear %i: the discs glow, the engine does not stall, nothing melts', (gear) => {
  const { shared, driver, brakes, run } = car(gear);
  let glows = Infinity;
  driver.press('key');
  driver.pressBrake('key S');
  const seen = [];
  run(60, (t) => {
    if (brakes.hottest > GLOWS_FROM_K + 100) glows = Math.min(glows, t);
    if (Math.abs(t % 10) < FRAME) seen.push(`${t.toFixed(0)} s ${brakes.hottest.toFixed(0)} K ${shared.snapshot('rpm').toFixed(0)} rpm ${driver.brake.toFixed(2)}`);
  });
  console.log(`gear ${gear}: glows after ${glows.toFixed(0)} s | ${seen.join(' | ')}`);
  expect(shared.snapshot('engine_state')).toBe(ENGINE.running);
  expect(glows).toBeLessThan(50);
  expect(brakes.hottest).toBeLessThan(1500);
}, 60_000);

/** Discs of 1300 K on wheels that stand; `at`: how hot they are when somebody looks after so many seconds. */
function hot(shared = new SharedState()) {
  const brakes = new Brakes();
  brakes.kelvin = [1300, 1300];
  brakes.update(shared, 0);
  return { brakes, at: (seconds) => { brakes.update(shared, seconds); return brakes.hottest; } };
}

test('on wheels that stand, glowing discs are dark after four to five minutes and warm for half an hour', () => {
  const { at } = hot();
  const below = (k) => { let s = 0; while (s < 3600 && at(s) > k) s++; return s; };
  const [dark, cool] = [below(GLOWS_FROM_K), below(WARM_K)];
  console.log(`dark again after ${dark} s, 100 C after ${cool} s`);
  expect(dark).toBeWithin(240, 300);
  expect(cool).toBeWithin(1800, 2400);
});

test('discs cool by the clock, however rarely the page looks', () => {
  const [often, once] = [hot(), hot()];
  for (let s = 0; s < 300; s += FRAME) often.at(s);
  expect(Math.abs(often.at(300) - once.at(300))).toBeLessThan(3);
});

test('nobody braked while the page was hidden', () => {
  const brakes = new Brakes();
  const fast = { getControl: () => 1, snapshot: () => 100 };
  brakes.update(fast, 0);
  brakes.update(fast, 60);
  expect(brakes.hottest).toBe(293);
  brakes.update(fast, 60 + FRAME);
  expect(brakes.hottest).toBeGreaterThan(293);
});

test('on its way down the lift brakes whatever the foot does, and lets go at the end', () => {
  const { shared, lift, driver, run } = car(2);
  driver.press('key');
  run(2);
  driver.release('key');
  lift.up = false;
  driver.pressBrake('key S', 0.2);
  run(1);
  expect(lift.braked).toBe(true);
  expect(shared.getControl('brake')).toBe(1);
  driver.release('key S');
  run(12);
  expect(lift.way).toBe(0);
  expect(shared.getControl('brake')).toBe(0);
}, 60_000);

test('below the glow the picture has nothing to do; smoke comes with heat and pressure', () => {
  // The shader adds up to 85 K to the hottest places of a disc, and red begins at 800.
  expect(glowOf(293) + 85).toBeLessThan(GLOWS_FROM_K);
  expect(glowOf(293)).toBe(glowOf(DARK_K));
  expect(glowOf(1000)).toBe(1000);
  expect(smokeOf(700, 1)).toBe(0);
  expect(smokeOf(1200, 0)).toBeGreaterThan(0);
  expect(smokeOf(1200, 1)).toBeGreaterThan(smokeOf(1200, 0));
});
