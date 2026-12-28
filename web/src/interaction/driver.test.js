// `bun test` in web/. Runs the driver against the real engine model, faster than real time.
// Needs web/public/wasm (bun run wasm).
import { expect, test } from 'bun:test';
import { ControlField, SNAPSHOT_WORD, SnapshotField } from '../generated/abi';
import { SharedState } from '../shared';
import { Driver, ENGINE, STEER_LOCK } from './driver';

const wasm = new WebAssembly.Module(await Bun.file(new URL('../../public/wasm/svj_audio.wasm', import.meta.url)).arrayBuffer());
const FRAME = 1 / 60;

function car() {
  const x = new WebAssembly.Instance(wasm).exports;
  const engine = x.svj_audio_new(48_000);
  const shared = new SharedState();
  const words = new Uint32Array(shared.buffer);
  const driver = new Driver(shared);
  const controlWords = ControlField.room_amount.at + 1;
  const snapshotWords = SnapshotField.time.at + 1 - SNAPSHOT_WORD;
  const left = x.svj_audio_left(engine);
  /** Largest bend between neighbouring samples in each 128-sample block: a click stands out. */
  const bends = [];
  const step = () => {
    driver.update(FRAME);
    new Uint32Array(x.memory.buffer, x.svj_audio_control(engine), controlWords).set(words.subarray(0, controlWords));
    let at = 0;
    for (let done = 0; done < 800; done += 128) {
      const n = Math.min(128, 800 - done);
      at = x.svj_audio_process(engine, n);
      const out = new Float32Array(x.memory.buffer, left, n);
      let bend = 0;
      for (let i = 2; i < n; i++) bend = Math.max(bend, Math.abs(out[i] - 2 * out[i - 1] + out[i - 2]));
      bends.push(bend);
    }
    words.set(new Uint32Array(x.memory.buffer, at, snapshotWords).subarray(1), SNAPSHOT_WORD + 1);
    shared.refresh();
  };
  const run = (seconds) => { for (let t = 0; t < seconds; t += FRAME) step(); };
  const until = (condition, limit = 10) => {
    let t = 0;
    while (!condition() && t < limit) { step(); t += FRAME; }
    expect(t).toBeLessThan(limit);
    return t;
  };
  shared.setControl('drive_mode', 2);
  return { bends, shared, driver, run, until, rpm: () => shared.snapshot('rpm') };
}

test('a tap blips, a hold revs, letting go returns to idle', () => {
  const { shared, driver, run, until, rpm } = car();
  shared.bumpControl('start_stop_count');
  until(() => shared.snapshot('engine_state') === ENGINE.running);
  run(3);
  let top = 0;
  driver.press('key');
  run(0.1);
  driver.release('key');
  for (let i = 0; i < 40; i++) { run(FRAME); top = Math.max(top, rpm()); }
  run(1.5);
  const before = rpm();
  driver.press('key');
  const rise = until(() => rpm() > 8000);
  driver.release('key');
  const fall = until(() => rpm() < 1300);
  console.log(`tap ${top.toFixed(0)} rpm, idle ${before.toFixed(0)}, to 8000 in ${rise.toFixed(2)} s, back below 1300 in ${fall.toFixed(2)} s`);
  expect(top).toBeGreaterThan(1300);
  expect(top).toBeLessThan(5500);
  expect(rise).toBeGreaterThan(0.4);
  expect(rise).toBeLessThan(2);
  expect(shared.getControl('throttle')).toBe(0);
  expect(shared.snapshot('gear')).toBe(0);
}, 30_000);

test('releaseAll lets the brake go without another frame, unless the lift holds it', () => {
  const { shared, driver } = car();
  driver.pressBrake('key S');
  for (let i = 0; i < 60; i++) driver.update(FRAME);
  expect(shared.getControl('brake')).toBe(1);
  driver.releaseAll();
  expect(shared.getControl('brake')).toBe(0);
  shared.setControl('brake', 1);
  driver.update(FRAME, 1, true);
  driver.releaseAll();
  expect(shared.getControl('brake')).toBe(1);
});

test('releaseAll lifts the pedal without another frame, and it stays up', () => {
  const { shared, driver } = car();
  driver.press('key');
  driver.turn('left', 1);
  for (let i = 0; i < 30; i++) driver.update(FRAME);
  expect(shared.getControl('throttle')).toBeGreaterThan(0.9);
  driver.releaseAll();
  expect(shared.getControl('throttle')).toBe(0);
  for (let i = 0; i < 180; i++) driver.update(FRAME);
  expect(shared.getControl('throttle')).toBe(0);
  expect(shared.getControl('steer')).toBe(0);
});

test('steering goes smoothly to full lock, left is positive, both keys cancel, release centres', () => {
  const { shared, driver } = car();
  const steer = () => shared.getControl('steer');
  let step = 0;
  const frames = (n) => { for (let i = 0; i < n; i++) { const was = steer(); driver.update(FRAME); step = Math.max(step, Math.abs(steer() - was)); } };
  driver.turn('a', 1);
  frames(30);
  expect(steer()).toBeGreaterThan(0.2);
  expect(steer()).toBeLessThan(STEER_LOCK);
  frames(90);
  expect(steer()).toBeCloseTo(STEER_LOCK, 3);
  driver.turn('d', -1);
  frames(150);
  expect(steer()).toBe(0);
  driver.release('a');
  frames(120);
  expect(steer()).toBeCloseTo(-STEER_LOCK, 3);
  driver.release('d');
  frames(150);
  expect(steer()).toBe(0);
  expect(step).toBeLessThan(0.03);
});

test('switching the drive mode while the engine runs neither clicks nor restarts it', () => {
  const { bends, shared, driver, run, until } = car();
  shared.bumpControl('start_stop_count');
  until(() => shared.snapshot('engine_state') === ENGINE.running);
  run(3);
  // Blocks in 1.2 s. At pedal 0.45 the engine bounces on the limiter, and each time the fuel comes back it bangs, now
  // hard, now soft, about seven times a second. Such a bang beside a mode change is no click, so what the change is
  // measured against must be long enough to hold the hard ones. With 0.3 s the test also failed without any change of
  // mode (13 of 260 windows). Flaps that jump instead of moving are caught at idle, where nothing bangs.
  const LONG = 72 * 7;
  for (const level of [0, 0.45]) {
    if (level) driver.press('pedal', level, true);
    run(1.2);
    for (const mode of [0, 1, 2, 0, 2]) {
      // Both sides of the change already hold the sound of their own mode.
      run(0.5);
      const before = Math.max(...bends.slice(-LONG));
      const from = bends.length;
      shared.setControl('drive_mode', mode);
      run(0.12);
      const during = Math.max(...bends.slice(from));
      const to = bends.length;
      run(0.8);
      const after = Math.max(...bends.slice(to));
      console.log(`pedal ${level}, to mode ${mode}: bend ${before.toFixed(4)} | ${during.toFixed(4)} | ${after.toFixed(4)}`);
      expect(during).toBeLessThan(1.5 * Math.max(before, after));
      expect(shared.snapshot('engine_state')).toBe(ENGINE.running);
    }
  }
}, 60_000);
