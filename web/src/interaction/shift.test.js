// What the gearbox looks like in slow motion and in the shown shift, with the page's own pose. Needs web/public/wasm (bun run wasm).
import { expect, test } from 'bun:test';
import { INPUT_TURNS, PartId, SHARED_BYTES, SnapshotField } from '../generated/abi';
import { createPoseSolver } from '../pose';
import { SlowMotion } from '../slow';
import { ShiftShow, SlowShifts } from './shift';

const DT = 1 / 60;
const TAU = 2 * Math.PI;
const CYCLE = 2 * TAU;
/** From the middle to a gear, metres, and where a sleeve holds its gear: `svj-core/src/gearbox.rs`. */
const HOLDS = 0.0072;
/** Sleeve and side of each gear. */
const SLEEVE = { 1: [0, 1], 2: [1, 1], 3: [0, -1], 4: [1, -1], 5: [2, 1], 6: [3, 1], 7: [2, -1], '-1': [3, -1] };

const solve = await createPoseSolver(new WebAssembly.Module(await Bun.file(new URL('../../public/wasm/svj_wasm.wasm', import.meta.url)).arrayBuffer()));
const angle = (pose, part) => Math.atan2(pose[part * 16 + 1], pose[part * 16]);
const place = (pose, part) => pose[part * 16 + 14];
const apart = (a, b) => { const d = (((a - b) % TAU) + TAU) % TAU; return Math.min(d, TAU - d); };

/** A car in `gear` at `rps` turns of its wheels a second, and the pictures of it. The input's angle starts anew after a cycle, as
 *  the engine's does. */
function car(gear, turns, rps = 0) {
  const slow = new SlowMotion();
  let [wheel, input] = [0, 1];
  return {
    slow,
    next() {
      wheel += rps * TAU * DT;
      input = (input + rps * TAU * DT * turns) % CYCLE;
      const words = new Uint32Array(SHARED_BYTES / 4);
      const f32 = new Float32Array(words.buffer);
      new Int32Array(words.buffer)[SnapshotField.gear.at] = gear;
      f32[SnapshotField.shift_progress.at] = 1;
      f32.fill(wheel, SnapshotField.wheel_angle.at, SnapshotField.wheel_angle.at + 4);
      f32[SnapshotField.input_theta.at] = input;
      if (gear) { const [rod, side] = SLEEVE[gear]; f32[SnapshotField.shift_rods.at + rod] = side; }
      slow.apply(words, DT);
      return solve(words, slow.shift).slice();
    },
  };
}

for (const gear of [2, 5, -1]) {
  test(`slow motion: gear ${gear} never slides on its shaft, on the way there and back neither`, () => {
    // In reverse the wheels turn backwards, the input as ever.
    const one = car(gear, INPUT_TURNS[gear], gear < 0 ? -7 : 7);
    one.next();
    const [idler, shaft] = [PartId.GearIdler + Math.max(gear, 0), PartId.GearOutputShaft];
    let last = null;
    let way = 0;
    for (let i = 0; i < 400; i++) {
      one.slow.on = i < 200;
      const pose = one.next();
      // At real speed, where the angle begins anew, the gear goes on by whole teeth: that is old and nobody sees it.
      if (last && i < 240) {
        expect(apart(angle(pose, idler) - angle(last, idler), angle(pose, shaft) - angle(last, shaft))).toBeLessThan(2e-3);
        way += apart(angle(pose, shaft), angle(last, shaft));
      }
      last = pose;
    }
    expect(way).toBeGreaterThan(5);
  });
}

/** The whole show, picture by picture, as the page runs it. */
function show() {
  const one = car(0, 0);
  const it = new ShiftShow();
  const before = one.next();
  it.start();
  const pictures = [];
  while (it.on) {
    it.update(DT);
    one.slow.shift = it.shown;
    pictures.push({ told: it.told, shown: it.shown, pose: one.next() });
    expect(pictures.length).toBeLessThan(1000);
  }
  return { one, before, pictures, after: one.next() };
}

test('the shown shift: about three seconds, both sleeves on the move at once, never two gears held', () => {
  const { pictures } = show();
  const shift = pictures.filter(({ shown }) => shown?.from === 2 && shown.to === 3);
  expect(shift.length * DT).toBeCloseTo(3, 1);
  const places = shift.map(({ pose }) => [PartId.GearSleeve + 1, PartId.GearSleeve].map((sleeve) => place(pose, sleeve)));
  expect(places[0][0]).toBeGreaterThan(HOLDS);
  expect(places.at(-1)[1]).toBeLessThan(-HOLDS);
  const together = places.slice(1).filter(([old, next], i) => Math.abs(old - places[i][0]) > 1e-5 && Math.abs(next - places[i][1]) > 1e-5);
  expect(together.length * DT).toBeGreaterThan(0.6);
  for (const [old, next] of places) expect(Math.abs(old) > HOLDS && Math.abs(next) > HOLDS).toBe(false);
});

test('the shown shift: what a sleeve holds turns with it, and the words say what is held', () => {
  const { pictures } = show();
  let [last, held] = [null, 0];
  for (const { pose, told } of pictures) {
    for (const [gear, state] of [[2, told?.old], [3, told?.next]]) {
      const [sleeve, side] = SLEEVE[gear];
      const isHeld = (p) => place(p, PartId.GearSleeve + sleeve) * side > HOLDS;
      if (last && isHeld(last) && isHeld(pose)) {
        const by = (part) => angle(pose, part) - angle(last, part);
        expect(apart(by(PartId.GearIdler + gear), by(PartId.GearSleeve + sleeve))).toBeLessThan(1e-3);
        held++;
      }
      if (state === 'in') expect(isHeld(pose)).toBe(true);
      if (state === 'out') expect(isHeld(pose)).toBe(false);
    }
    last = pose;
  }
  expect(held).toBeGreaterThan(200);
});

test('the shown shift: nothing jumps on the way in, through it and back to the live car', () => {
  const { before, pictures, after } = show();
  const all = [before, ...pictures.map(({ pose }) => pose), after];
  const turning = [PartId.GearOutputShaft, PartId.GearInputShaft, PartId.GearIdler + 2, PartId.GearIdler + 3, PartId.WheelSpin + 2];
  all.slice(1).forEach((pose, i) => {
    // Less than half a tooth of the finest gear, or it would seem to turn backwards.
    for (const part of turning) expect(apart(angle(pose, part), angle(all[i], part))).toBeLessThan(Math.PI / 43);
    for (let rod = 0; rod < 4; rod++) expect(Math.abs(place(pose, PartId.GearSleeve + rod) - place(all[i], PartId.GearSleeve + rod))).toBeLessThan(0.001);
  });
  for (let rod = 0; rod < 4; rod++) expect(Math.abs(place(after, PartId.GearSleeve + rod))).toBeLessThan(1e-6);
});

test('reverse in and out in slow motion: rod, sleeve, idler and wheels do it together', () => {
  // Teeth of input, idler and driven gear: `svj-sim/src/drives.rs`, `powertrain.rs`.
  const [INPUT, IDLER, DRIVEN] = [14, 14, 41];
  const one = car(-1, INPUT_TURNS[-1], -2);
  const slow = new SlowShifts();
  one.slow.on = true;
  let last = one.next();
  let held = 0;
  const places = [];
  for (let i = 0; i < 300; i++) {
    one.slow.shift = slow.update(DT, i < 150 ? -1 : 0);
    const pose = one.next();
    // Between -PI and PI, or a ratio could not be applied to it.
    const by = (part) => { const d = angle(pose, part) - angle(last, part); return Math.atan2(Math.sin(d), Math.cos(d)); };
    if (i > 50) {
      // The idler meshes with both all the time; between them the driven gear turns as the input does.
      expect(apart(by(PartId.ReverseIdler), -by(PartId.GearInputShaft) * INPUT / IDLER)).toBeLessThan(1e-3);
      expect(apart(by(PartId.GearIdler), by(PartId.GearInputShaft) * INPUT / DRIVEN)).toBeLessThan(1e-3);
    }
    expect(place(pose, PartId.ShiftRod + 3)).toBeCloseTo(place(pose, PartId.GearSleeve + 3), 6);
    expect(Math.abs(place(pose, PartId.GearSleeve + 3) - place(last, PartId.GearSleeve + 3))).toBeLessThan(i ? 0.001 : 1);
    if (place(pose, PartId.GearSleeve + 3) < -HOLDS && place(last, PartId.GearSleeve + 3) < -HOLDS && i) {
      expect(apart(by(PartId.GearIdler), by(PartId.GearSleeve + 3))).toBeLessThan(1e-3);
      held++;
    }
    for (const other of [0, 1, 2]) expect(Math.abs(place(pose, PartId.GearSleeve + other))).toBeLessThan(1e-6);
    places.push(place(pose, PartId.GearSleeve + 3));
    last = pose;
  }
  expect(Math.abs(places[0])).toBeLessThan(1e-3);
  expect(places[140]).toBeLessThan(-HOLDS);
  expect(Math.abs(places.at(-1))).toBeLessThan(1e-6);
  expect(held).toBeGreaterThan(60);
});

test('stopped at any moment, the next picture has the live rods', () => {
  const { one } = show();
  const it = new ShiftShow();
  it.start();
  it.update(2.5);
  one.slow.shift = it.shown;
  expect(Math.abs(place(one.next(), PartId.GearSleeve + 1))).toBeGreaterThan(1e-3);
  it.stop();
  one.slow.shift = it.shown;
  expect(it.told).toBe(null);
  for (let rod = 0; rod < 4; rod++) expect(Math.abs(place(one.next(), PartId.GearSleeve + rod))).toBeLessThan(1e-6);
});
