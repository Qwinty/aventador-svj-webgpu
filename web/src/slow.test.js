import { expect, test } from 'bun:test';
import { SHARED_BYTES, SnapshotField } from './generated/abi';
import { SlowMotion } from './slow';

const CYCLE = 4 * Math.PI;
const DT = 1 / 60;

/** Runs an engine at `rpm` and gives the crank angle shown in each picture. */
function run(slow, pictures, rpm, engine) {
  return Array.from({ length: pictures }, () => {
    const step = rpm / 60 * 2 * Math.PI * DT;
    engine.theta = (engine.theta + step) % CYCLE;
    const words = new Uint32Array(SHARED_BYTES / 4);
    const f32 = new Float32Array(words.buffer);
    f32[SnapshotField.rpm.at] = rpm;
    f32[SnapshotField.crank_theta.at] = engine.theta;
    slow.apply(words, DT);
    return f32[SnapshotField.crank_theta.at];
  });
}
const steps = (angles) => angles.slice(1).map((a, i) => (a - angles[i] + CYCLE) % CYCLE);

test('at real speed nothing is touched', () => {
  const engine = { theta: 1 };
  const shown = run(new SlowMotion(), 50, 850, engine);
  expect(shown.at(-1)).toBe(Math.fround(engine.theta));
});

test('slow: 24 times fewer turns at any revs, always forwards, and no jump on the way there and back', () => {
  for (const rpm of [850, 8500]) {
    const slow = new SlowMotion();
    const engine = { theta: 1 };
    const real = (rpm / 60 * 2 * Math.PI * DT) % CYCLE;
    run(slow, 10, rpm, engine);
    slow.on = true;
    run(slow, 60, rpm, engine);
    for (const step of steps(run(slow, 100, rpm, engine))) expect(step).toBeCloseTo(rpm / 60 * 2 * Math.PI * DT / 24, 4);
    slow.on = false;
    run(slow, 60, rpm, engine);
    for (const step of steps(run(slow, 20, rpm, engine))) expect(Math.min(Math.abs(step - real), CYCLE - Math.abs(step - real))).toBeLessThan(1e-4);
  }
});

test('an engine that stands still stands still', () => {
  const slow = new SlowMotion();
  const engine = { theta: 1 };
  slow.on = true;
  run(slow, 100, 850, engine);
  for (const on of [true, false]) {
    slow.on = on;
    for (const step of steps(run(slow, 100, 0, engine))) expect(Math.min(step, CYCLE - step)).toBeLessThan(1e-5);
  }
});
