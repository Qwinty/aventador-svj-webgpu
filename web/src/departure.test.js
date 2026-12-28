import { expect, test } from 'bun:test';
import { COMES, depart, DEPARTURE_S, LEAVES, PIECE_OF, piecesGone, seatsOf, TUB_PARTS } from './departure';
import { MOVES_WITH, PART_COUNT, PartId } from './generated/abi';

const rest = () => {
  const pose = new Float32Array(PART_COUNT * 16);
  for (let i = 0; i < pose.length; i += 16) pose[i] = pose[i + 5] = pose[i + 10] = pose[i + 15] = 1;
  return pose;
};
const WAYS = Object.keys(DEPARTURE_S);
const STAY = [PartId.SuspensionStatic, PartId.EngineExternal, PartId.EngineCasing, PartId.ExhaustStatic, PartId.WheelSpin, PartId.PropShaft, PartId.MonocoqueStatic, PartId.TubFrame, PartId.EngineBayTrim];

test('the whole car is left alone', () => {
  for (const way of WAYS) {
    const pose = rest();
    expect(depart(pose, { way, gone: 0, tub: true, inside: 0 })).toBeNull();
    const whole = rest();
    for (const part of COMES) whole.fill(0, part * 16, part * 16 + 16);
    expect(pose).toEqual(whole);
  }
  expect(depart(rest(), undefined)).toBeNull();
});

test('at the end everything of the body is gone and the mechanics stand where they stood', () => {
  for (const way of WAYS) {
    for (const tub of [true, false]) {
      const pose = rest();
      const presence = depart(pose, { way, gone: 1, tub, inside: 0 });
      for (let part = 0; part < PART_COUNT; part++) {
        const leaves = LEAVES.has(part) && !(tub && TUB_PARTS.has(part));
        expect(presence.parts[part]).toBe(leaves ? 0 : 1);
        expect(pose[part * 16 + 15]).toBe(leaves ? 0 : 1);
      }
      for (const part of STAY) expect([...pose.subarray(part * 16 + 12, part * 16 + 15)]).toEqual([0, 0, 0]);
    }
  }
});

test('no jump on the way, in either direction', () => {
  for (const way of WAYS) {
    let last = { pose: rest(), share: Float32Array.from({ length: PART_COUNT }, (_, p) => (COMES.has(p) ? 0 : 1)) };
    const frames = Math.round(DEPARTURE_S[way] * 60);
    for (let i = 1; i <= frames; i++) {
      const pose = rest();
      const presence = depart(pose, { way, gone: i / frames, tub: true, inside: 0 });
      const share = presence.parts;
      for (const p of [...LEAVES, ...COMES]) {
        expect(Math.abs(share[p] - last.share[p])).toBeLessThan(COMES.has(p) ? 0.2 : 0.12);
        if (share[p] === 0 || last.share[p] === 0) continue;
        const step = Math.hypot(...[12, 13, 14].map((k) => pose[p * 16 + k] - last.pose[p * 16 + k]));
        expect(step).toBeLessThan(0.06);
      }
      last = { pose, share };
    }
  }
});

test('the bare chassis is there before the first panel has gone a hand', () => {
  for (const way of WAYS) {
    const half = depart(rest(), { way, gone: 0.04, tub: true, inside: 0 });
    for (const part of COMES) expect(half.parts[part]).toBeCloseTo(0.5);
    const pose = rest();
    const presence = depart(pose, { way, gone: 0.08, tub: true, inside: 0 });
    for (const part of COMES) expect(presence.parts[part]).toBe(1);
    for (let part = 0; part < PART_COUNT; part++) expect(Math.hypot(...pose.subarray(part * 16 + 12, part * 16 + 15))).toBeLessThan(0.1);
  }
});

test('the reference of all movement on the body never leaves', () => {
  expect(LEAVES.has(PartId.SuspensionStatic)).toBe(false);
  expect(MOVES_WITH[PartId.SuspensionStatic]).toBe(MOVES_WITH[PartId.ShellStatic]);
});

test('rays pass a piece by when more than half of it is gone', () => {
  for (const way of WAYS) {
    for (let i = 1; i <= 40; i++) {
      const presence = depart(rest(), { way, gone: i / 40, tub: true, inside: 0 });
      const bits = piecesGone(presence);
      // The roof of the tub leaves with the tub, but comes first.
      for (const part of LEAVES) if (!COMES.has(part)) expect((bits >> PIECE_OF[part]) & 1).toBe(presence.parts[part] < 0.5 ? 1 : 0);
    }
  }
});

test('looking inside, the casings go and everything else of the mechanics stays', () => {
  const { parts } = depart(rest(), { way: 'apart', gone: 1, tub: true, inside: 0.75 });
  for (const part of [PartId.EngineExternal, PartId.GearboxCasing, PartId.Tub]) expect(parts[part]).toBeCloseTo(0.25);
  for (const part of [PartId.WheelSpin, PartId.SuspensionStatic, PartId.PropShaft]) expect(parts[part]).toBe(1);
  expect(depart(rest(), { way: 'apart', gone: 1, tub: false, inside: 0.75 }).parts[PartId.Tub]).toBe(0);
  // A tub of glass still stands: rays and the camera must not take it for a piece that has left.
  const tubGone = (tub) => (piecesGone(depart(rest(), { way: 'apart', gone: 1, tub, inside: 1 })) >> PIECE_OF[PartId.Tub]) & 1;
  expect([tubGone(true), tubGone(false)]).toEqual([0, 1]);
});

test('the four seats together show exactly what is left of every part, on the whole way', () => {
  for (const way of WAYS) {
    for (const tub of [true, false]) {
      let whole = 0;
      for (let i = 0; i <= 2880; i++) {
        const presence = depart(rest(), { way, gone: i / 2880, tub, inside: 0 });
        const { shares, shows } = seatsOf(presence);
        expect(shares.reduce((a, b) => a + b)).toBeCloseTo(1, 6);
        for (let part = 0; part < PART_COUNT; part++) {
          // What is gone has no matrix either.
          if (presence?.parts[part] === 0) continue;
          const shown = shares.reduce((sum, share, k) => sum + ((shows[part] >> k) & 1 ? share : 0), 0);
          if (Math.abs(shown - (presence?.parts[part] ?? 1)) > 1e-6) throw new Error(`${way} ${i} part ${part}: ${shown}`);
        }
        if (shows.every((s) => s === 15)) whole++;
      }
      expect(whole).toBeGreaterThan(0);
    }
  }
  const { shares, shows } = seatsOf(depart(rest(), { way: 'apart', gone: 1, tub: true, inside: 0.4 }));
  expect(shares.reduce((sum, share, k) => sum + ((shows[PartId.GearboxCasing] >> k) & 1 ? share : 0), 0)).toBeCloseTo(0.6, 6);
});

test('the tub alone fades once the body is gone, and leaves nothing behind', () => {
  const at = (tubGone, tub = false) => { const pose = rest(); return { pose, ...depart(pose, { way: 'apart', gone: 1, tub, tubGone, inside: 0 }) }; };
  const shares = [0, 0.25, 0.5, 0.75, 1].map((t) => at(t).parts[PartId.Tub]);
  expect(shares[0]).toBe(1);
  expect(shares[4]).toBe(0);
  shares.slice(1).forEach((share, i) => expect(share).toBeLessThan(shares[i]));
  expect(at(0).stay).not.toBe(0);
  expect(at(0.5).stay).toBe(0);
  expect(at(0.5).pose[PartId.Tub * 16 + 15]).toBe(1);
  expect(at(1).pose[PartId.Tub * 16 + 15]).toBe(0);
  expect(at(0.5).pose[PartId.DoorL * 16 + 15]).toBe(0);
});
