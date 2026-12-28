// The lift and the gears with the real pose and the real engine model, faster than real time. Needs web/public/wasm (bun run wasm).
import { expect, test } from 'bun:test';
import { ControlField, LIFT, PartId, SHARED_BYTES, SNAPSHOT_WORD, SnapshotField } from '../generated/abi';
import { createPoseSolver } from '../pose';
import { SharedState } from '../shared';
import { ENGINE } from './driver';
import { FROM_NEUTRAL, Gears, LEAVES_REVERSE, PADDLE_ENDS, tooFast } from './gears';
import { Lift, raisedBy } from './lift';
import { SlowShifts } from './shift';

const module = async (name) => new WebAssembly.Module(await Bun.file(new URL(`../../public/wasm/${name}.wasm`, import.meta.url)).arrayBuffer());
const [solve, sound] = await Promise.all([module('svj_wasm').then(createPoseSolver), module('svj_audio')]);
const FRAME = 1 / 60;

test('camera, buttons and car agree on how high it is', () => {
  const words = new Uint32Array(SHARED_BYTES / 4);
  const at = (way) => {
    new Float32Array(words.buffer)[ControlField.lift.at] = way;
    return solve(words)[PartId.MonocoqueStatic * 16 + 13];
  };
  const rest = at(0);
  for (let i = 0; i <= 20; i++) expect(at(i / 20) - rest).toBeCloseTo(raisedBy(i / 20), 4);
  expect(raisedBy(1)).toBe(LIFT.rise);
});

function car() {
  const x = new WebAssembly.Instance(sound).exports;
  const engine = x.svj_audio_new(48_000);
  const shared = new SharedState();
  const words = new Uint32Array(shared.buffer);
  const lift = new Lift(shared);
  const gears = new Gears(shared);
  const said = [];
  const controlWords = ControlField.lift.at + 1;
  const snapshotWords = SnapshotField.shift_rods.at + 4 - SNAPSHOT_WORD;
  const step = () => {
    lift.update(FRAME, false);
    const answer = gears.update(FRAME);
    if (answer) said.push(answer);
    new Uint32Array(x.memory.buffer, x.svj_audio_control(engine), controlWords).set(words.subarray(0, controlWords));
    let at = 0;
    for (let done = 0; done < 800; done += 128) at = x.svj_audio_process(engine, Math.min(128, 800 - done));
    words.set(new Uint32Array(x.memory.buffer, at, snapshotWords).subarray(1), SNAPSHOT_WORD + 1);
    shared.refresh();
  };
  const run = (seconds, each = () => {}) => { for (let t = 0; t < seconds; t += FRAME) { step(); each(); } };
  shared.setControl('drive_mode', 2);
  shared.bumpControl('start_stop_count');
  run(4);
  expect(shared.snapshot('engine_state')).toBe(ENGINE.running);
  const onLift = () => {
    lift.up = true;
    run(5.2);
    expect(lift.free).toBe(true);
  };
  /** How far a part turns about the axis across the car in the next `seconds`, positive when the car would drive forwards. */
  const turned = (part, seconds) => {
    const angle = () => { const pose = solve(words); return Math.atan2(pose[part * 16 + 6], pose[part * 16 + 5]); };
    let [last, sum] = [angle(), 0];
    run(seconds, () => {
      const now = angle();
      sum += Math.atan2(Math.sin(now - last), Math.cos(now - last));
      last = now;
    });
    return sum;
  };
  return { shared, words, lift, gears, said, run, onLift, turned };
}

test('up, through the gears, and down only once the wheels stand still in neutral', () => {
  const { shared, lift, run } = car();
  lift.up = true;
  run(5.2);
  expect(lift.free).toBe(true);
  for (let gear = 1; gear <= 4; gear++) {
    shared.bumpControl('shift_up_count');
    run(1.5);
    expect(shared.snapshot('gear')).toBe(gear);
  }
  expect(shared.snapshot('road_speed_kmh')).toBeGreaterThan(20);
  lift.up = false;
  let seconds = 0;
  run(12, () => {
    if (lift.way > 0) seconds += FRAME;
    // The wheels come within reach of the floor only at rest.
    if (lift.way < 0.97) {
      expect(shared.snapshot('gear')).toBe(0);
      expect(Math.abs(shared.snapshot('road_speed_kmh'))).toBeLessThan(0.6);
    }
  });
  console.log(`from 4th gear to the floor in ${seconds.toFixed(1)} s`);
  expect(lift.way).toBe(0);
  expect(seconds).toBeLessThan(10);
  expect(shared.getControl('brake')).toBe(0);
  expect(shared.snapshot('engine_state')).toBe(ENGINE.running);
}, 60_000);

test('slow motion shows a shift for more than a second, and several fast ones as one', () => {
  const slow = new SlowShifts();
  slow.skip(1);
  expect(slow.update(FRAME, 1)).toEqual({ from: 1, to: 1, progress: 1, roll: 0 });
  const seen = [];
  for (let i = 0; i < 300; i++) {
    const { from, to, progress } = slow.update(FRAME, i < 20 ? 2 : 4);
    const last = seen.at(-1);
    if (last?.name === `${from} ${to}`) {
      expect(progress).toBeGreaterThanOrEqual(last.progress);
      Object.assign(last, { progress, frames: last.frames + 1 });
    } else seen.push({ name: `${from} ${to}`, progress, frames: 1 });
  }
  expect(seen.map(({ name }) => name)).toEqual(['1 2', '2 4', '4 4']);
  for (const { frames } of seen) expect(frames * FRAME).toBeGreaterThan(1);
});

/** From the middle of a rod to where its sleeve holds a gear, metres: `svj-core/src/gearbox.rs`. */
const HOLDS = 0.0072;
const REVERSE_SLEEVE = PartId.GearSleeve + 3;

test('reverse below neutral: its sleeve goes back and holds, the wheels turn backwards, and out again', () => {
  const { words, shared, gears, said, run, onLift, turned } = car();
  onLift();
  const place = () => solve(words)[REVERSE_SLEEVE * 16 + 14];
  gears.shift(1);
  run(2);
  expect(turned(PartId.WheelSpin + 2, 0.5)).toBeGreaterThan(0.5);
  gears.shift(-1);
  run(6);
  expect(gears.gear).toBe(0);
  expect(Math.abs(place())).toBeLessThan(1e-5);
  gears.shift(-1);
  run(2);
  expect(gears.gear).toBe(-1);
  expect(place()).toBeLessThan(-HOLDS);
  for (const wheel of [2, 3]) expect(turned(PartId.WheelSpin + wheel, 0.5)).toBeLessThan(-0.5);
  // The page shows it without a sign.
  expect(shared.snapshot('road_speed_kmh')).toBeGreaterThan(3);
  gears.shift(-1);
  run(1);
  expect(gears.gear).toBe(-1);
  gears.shift(1);
  run(1);
  expect(gears.gear).toBe(0);
  expect(said).toEqual([]);
}, 60_000);

test('the engine model refuses reverse and a gear against it while the wheels turn: that is told, and nothing stays asked for', () => {
  const { shared, gears, said, run, onLift } = car();
  onLift();
  for (const [from, to] of [[1, -1], [-1, 1]]) {
    gears.shift(from);
    run(1);
    shared.setControl('throttle', 0.6);
    run(1.5);
    shared.setControl('throttle', 0);
    gears.shift(to);
    run(0.3);
    expect(gears.gear).toBe(0);
    gears.shift(to);
    run(0.6);
    expect(gears.gear).toBe(0);
    expect(said.splice(0)).toEqual([tooFast(to)]);
    run(20);
    expect(gears.gear).toBe(0);
  }
}, 60_000);

test('the left paddle ends at neutral, however fast it is pulled; the key R takes reverse in and out, from neutral only', () => {
  const { gears, said, run, onLift } = car();
  onLift();
  expect(gears.pull(1)).toBe(null);
  run(1);
  expect(gears.pressReverse()).toBe(FROM_NEUTRAL);
  run(0.5);
  expect(gears.gear).toBe(1);
  // The second pull comes before the first is answered.
  expect([gears.pull(-1), gears.pull(-1), gears.pull(-1)]).toEqual([null, PADDLE_ENDS, PADDLE_ENDS]);
  run(8);
  expect(gears.gear).toBe(0);
  expect(gears.pull(-1)).toBe(PADDLE_ENDS);
  expect(gears.pressReverse()).toBe(null);
  run(1);
  expect(gears.gear).toBe(-1);
  expect(gears.pull(-1)).toBe(LEAVES_REVERSE);
  run(0.5);
  expect(gears.gear).toBe(-1);
  expect(gears.pressReverse()).toBe(null);
  run(1);
  expect(gears.gear).toBe(0);
  gears.pressReverse();
  run(1);
  expect(gears.pull(1)).toBe(null);
  run(1);
  expect(gears.gear).toBe(0);
  expect(said).toEqual([]);
}, 60_000);

test('three fast presses are three gears, and one taken back is taken back', () => {
  const { gears, run, onLift } = car();
  onLift();
  for (let i = 0; i < 3; i++) gears.shift(1);
  run(1.5);
  expect(gears.gear).toBe(3);
  gears.shift(1);
  gears.shift(-1);
  run(1.5);
  expect(gears.gear).toBe(3);
}, 60_000);

test('down from reverse, on the gas until then: neutral, brake, and only still wheels reach the floor', () => {
  const { shared, lift, gears, run, onLift } = car();
  onLift();
  gears.pressReverse();
  run(1);
  shared.setControl('throttle', 0.6);
  run(1.5);
  expect(shared.snapshot('road_speed_kmh')).toBeGreaterThan(20);
  shared.setControl('throttle', 0);
  lift.up = false;
  run(12, () => {
    if (lift.way >= 0.97) return;
    expect(gears.gear).toBe(0);
    expect(shared.snapshot('road_speed_kmh')).toBeLessThan(0.6);
  });
  expect(lift.way).toBe(0);
  expect(shared.getControl('brake')).toBe(0);
  expect(shared.snapshot('engine_state')).toBe(ENGINE.running);
}, 60_000);

test('no paddle moves for the key R, the left one does for a shift down', () => {
  const { words, gears, run, onLift } = car();
  onLift();
  const PADDLES = [PartId.PaddleDown, PartId.PaddleUp];
  /** How far from rest each gets, as the sum of what changes in its turn. */
  const most = (act) => {
    const rest = solve(words).slice();
    const far = [0, 0];
    act();
    run(0.6, () => {
      const pose = solve(words);
      PADDLES.forEach((part, k) => { for (let i = 0; i < 11; i++) far[k] = Math.max(far[k], Math.abs(pose[part * 16 + i] - rest[part * 16 + i])); });
    });
    return far;
  };
  for (let i = 0; i < 2; i++) for (const far of most(() => gears.pressReverse())) expect(far).toBeLessThan(1e-4);
  // Until the wheels no longer roll backwards, or first is refused.
  run(6);
  gears.shift(1);
  gears.shift(1);
  run(2);
  expect(gears.gear).toBe(2);
  expect(most(() => gears.pull(-1))[0]).toBeGreaterThan(0.02);
}, 60_000);
