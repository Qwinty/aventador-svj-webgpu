import { expect, test } from 'bun:test';
import { MaterialId, PartId } from '../generated/abi';
import { BOX_LOW, BOX_SIZE, kindOf } from './box';
import { comesAs, differing, glimpsed, keepCasings, openedUp, parting, Pieces, takeTunnel, visible } from './car';

/** To the end of what is cut into steps. */
const through = (steps) => {
  for (;;) {
    const step = steps.next();
    if (step.done) return step.value;
  }
};
const parted = (...about) => through(parting(...about));

const steps = (metres) => Math.round((metres / BOX_SIZE) * 65535);
/** Corners of single triangles, `size` metres wide. */
const triangles = (...sizes) => ({
  places: Uint16Array.from(sizes.flatMap((s) => [0, 0, 0, 0, steps(s), 0, 0, 0, 0, steps(s), 0, 0])),
  indices: Uint32Array.from({ length: sizes.length * 3 }, (_, i) => i),
});
/** `open` as the baker writes it: 0 for a corner no side sees. */
const all = () => true;
/** First indices of the triangles that stay. */
const kept = (mesh, light) => Array.from({ length: mesh.indices.length / 3 }, (_, i) => i * 3).filter(visible(mesh, light));
const baked = (...open) => Uint32Array.from(open.flatMap((o) => [0, 0, o | 0x11223300]));

test('what no side sees goes, one visible corner is enough to stay', () => {
  expect(kept(triangles(0.01, 0.01, 0.01), baked(0, 0, 0, 0, 9, 0, 9, 9, 9))).toEqual([3, 6]);
});

test('a large triangle stays: its middle may show', () => {
  expect(kept(triangles(0.01, 0.2), baked(0, 0, 0, 0, 0, 0))).toEqual([3]);
});

test('mechanics that are hardly to be seen through a grille wait for the cover to come off', () => {
  const mesh = triangles(0.01, 0.01, 0.01);
  const light = baked(3, 3, 3, 3, 3, 3, 0, 9, 0);
  expect([0, 3, 6].filter(glimpsed(mesh, light, 3, 9, visible(mesh, light)))).toEqual([0, 6]);
});

const meshOf = (...materials) => ({ places: Uint16Array.from(materials.flatMap((m) => [m, m, m]).flatMap((m) => [0, 0, 0, m | 0x0300])), indices: Uint32Array.from({ length: materials.length * 3 }, (_, i) => i) });

test('lamps, panes and both cabins are drawn by themselves', () => {
  const { indices, parts } = parted(meshOf(MaterialId.tail_emitter_red, MaterialId.window_glass, MaterialId.drl_emitter_white, MaterialId.leather_black, MaterialId.window_glass), [0, 9, 3, 3], [all, all, all]);
  expect(parts).toEqual({ stays: { first: 0, shut: 0, all: 0, bare: 0 }, outside: { first: 0, shut: 0, all: 0, bare: 0 }, panes: { first: 0, shut: 3, all: 3, bare: 3 }, lamps: { first: 3, shut: 6, all: 6, bare: 6 }, cabin: { first: 9, shut: 3, all: 3, bare: 3 }, inside: { first: 12, shut: 3, all: 3, bare: 3 } });
  expect([...indices]).toEqual([3, 4, 5, 0, 1, 2, 6, 7, 8, 12, 13, 14, 9, 10, 11]);
});

test('what only an open door shows lies behind what always shows, what nobody sees is gone, but nothing of the whole cabin', () => {
  const leather = MaterialId.leather_black;
  const { indices, parts } = parted(meshOf(leather, leather, leather, leather), [0, 9, 3, 0], [(k) => k === 6, (k) => k === 0, all]);
  expect(parts.outside).toEqual({ first: 0, shut: 3, all: 6, bare: 6 });
  expect(parts.inside).toEqual({ first: 6, shut: 3, all: 3, bare: 3 });
  expect([...indices]).toEqual([6, 7, 8, 0, 1, 2, 9, 10, 11]);
});

test('of what stays also what only the car without its body shows', () => {
  const cast = MaterialId.aluminum_cast;
  const { indices, parts } = parted(meshOf(cast, cast, cast, cast), [9, 3, 0, 0], [(k) => k === 6, () => false, (k) => k !== 3]);
  expect(parts.stays).toEqual({ first: 0, shut: 3, all: 3, bare: 6 });
  expect(parts.outside).toEqual({ first: 6, shut: 0, all: 0, bare: 0 });
  expect([...indices]).toEqual([6, 7, 8, 0, 1, 2]);
});

test('while the car comes, stages have names of their own for the skin they share', () => {
  const from = (stage, part) => comesAs({ group: 'body', stage, part });
  expect([from('shell', PartId.NoseSkin), from('front', PartId.FenderSkin), from('sides', PartId.ShellStatic), from('rear', PartId.FlankSkin + 1)]).toEqual([PartId.ShellStatic, PartId.NoseSkin, PartId.FlankSkin, PartId.TailSkin]);
  expect(from('rear', PartId.TailLamps)).toBe(PartId.TailLamps);
});

test('a fine piece takes the place of its coarse one, stages share parts, the cabin and the mechanics wait for their turn', () => {
  const pieces = new Pieces(null);
  const piece = (group, stage, early) => ({ group, stage, part: 0, early, kind: 'solid', fine: null, coarse: null });
  const [coarse, fine, front, cabin, engine] = [piece('body', 'shell', true), piece('body', 'shell', false), piece('body', 'front', true), piece('inside', '', false), piece('engine_bay', '', false)];
  for (const p of [engine, coarse, front, cabin]) pieces.add(p);
  expect(pieces.current(0)).toEqual([coarse, front]);
  pieces.add(fine);
  expect(pieces.current(0)).toEqual([fine, front]);
  expect(pieces.current(1)).toEqual([fine, front, cabin]);
  expect(pieces.current(2)).toEqual([engine, fine, front, cabin]);
});

test('only corners whose light really changes are mixed, signed bytes too', () => {
  const shut = Uint32Array.from([0x10, 0, 0, 0x10, 0, 0, 0, 0, 0x0000ff00, 0, 0, 0]);
  const open = Uint32Array.from([0x12, 0, 0, 0x40, 0, 0, 0, 0, 0x00000100, 0, 0, 0x90000000]);
  expect([...through(differing(shut, open))]).toEqual([1, 3]);
});

test('gearbox and shafts take the light they have without the tub, the tub itself and what stands elsewhere do not', () => {
  const at = (x, y, z, part) => [...[x, y, z].map((v, c) => steps(v - BOX_LOW[c])), kindOf(0, part)];
  const places = Uint16Array.from([at(0, 0.3, 0, PartId.GearboxCasing), at(0, 0.3, 0, PartId.TubTunnel), at(0, 0.3, -1, PartId.EngineCasing)].flat());
  const light = new Uint32Array(9).fill(1);
  through(takeTunnel(places, light, new Uint32Array(9).fill(2)));
  expect([...light]).toEqual([2, 2, 2, 1, 1, 1, 1, 1, 1]);
});

/** One triangle of each part. */
const partsOf = (...parts) => ({ places: Uint16Array.from(parts.flatMap((part) => [0, 1, 2].flatMap(() => [0, 0, 0, kindOf(MaterialId.aluminum_cast, part)]))), indices: Uint32Array.from({ length: parts.length * 3 }, (_, i) => i) });

test('looking inside: casings come last and only where they show from outside, the rest where it shows either way', () => {
  const mesh = partsOf(PartId.EngineCasing, PartId.Crankshaft, PartId.GearboxCasing, PartId.ExhaustHeaders, PartId.Piston);
  // The gearbox casing is hidden, the crank shows through glass alone, the first piston not even then.
  const { indices, parts } = through(openedUp(mesh, (k) => k === 0 || k === 9, (k) => k === 0 || k === 3 || k === 6));
  expect([...indices]).toEqual([3, 4, 5, 9, 10, 11, 0, 1, 2]);
  expect([parts.stays, parts.casings].map(({ first, all }) => [first, all])).toEqual([[0, 6], [6, 3]]);
});

test('a casing on its way to glass keeps the light it had, what is in it gets the light of the open engine', () => {
  const { places } = partsOf(PartId.EngineCasing, PartId.Crankshaft);
  const light = new Uint32Array(18).fill(2);
  through(keepCasings(places, light, new Uint32Array(18).fill(1)));
  expect([...light]).toEqual([...Array(9).fill(1), ...Array(9).fill(2)]);
});
