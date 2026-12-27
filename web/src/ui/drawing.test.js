import { expect, test } from 'bun:test';
import { MaterialId } from '../generated/abi';
import { addMesh, allOf, emptyCracks, emptyDepths, findCracks, inkOf, moveDepths, sheetFor } from './drawing';
import { Sketch } from './sketch';
import { MOMENTS, RANGE, SOFTLY } from './strokes';

/** A box of half size `r` around `c`, seen straight from the front. */
function box(r, c, material) {
  const corners = [0, 1, 2, 3, 4, 5, 6, 7].map((i) => [i & 1, (i >> 1) & 1, i >> 2].map((b, k) => c[k] + (b ? r : -r)));
  const vertices = new Uint32Array(8 * 8);
  const floats = new Float32Array(vertices.buffer);
  corners.forEach((p, i) => { floats.set(p, i * 8); vertices[i * 8 + 7] = material; });
  const sides = [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]];
  return { vertices, indices: new Uint32Array(sides.flatMap(([a, b, d, e]) => [a, b, d, a, d, e])) };
}
const camera = { eye: [0, 0.6, 10], target: [0, 0.6, 0], up: [0, 1, 0], fovYDeg: 30 };
const SIZE = 200;
/** The ink on the whole picture, whatever part of it was computed. */
function spread(ink, sheet) {
  const all = new Uint8Array(SIZE * SIZE);
  for (let y = 0; y < sheet.height; y++) all.set(ink.subarray(y * sheet.width, (y + 1) * sheet.width), (y + sheet.y) * SIZE + sheet.x);
  return all;
}
const inkIn = (depths, sheet) => {
  const cracks = emptyCracks(sheet);
  findCracks(depths, sheet, allOf(sheet), cracks);
  return inkOf(cracks, sheet, { x0: 0, y0: 0, x1: sheet.width - 1, y1: sheet.height - 1 });
};
function draw(mesh, view = camera) {
  const sheet = sheetFor(view, SIZE, SIZE);
  const depths = emptyDepths(sheet);
  addMesh(mesh, sheet, depths);
  return spread(inkIn(depths, sheet), sheet);
}
const inked = (ink) => ink.reduce((n, v) => n + (v > 100 ? 1 : 0), 0);

test('a box from the front is one square: its sides are inked, its face is empty', () => {
  const ink = draw(box(0.5, [0, 0.6, 0], MaterialId.gloss_black));
  // The front face, 9.5 m away: half of it covers 50 / (9.5 tan 15°) pixels.
  const half = 50 / (9.5 * Math.tan(Math.PI / 12));
  const row = Array.from(ink.slice(100 * 200, 101 * 200));
  const marks = row.flatMap((v, x) => (v > 100 ? [x] : []));
  expect(marks.every((x) => Math.abs(Math.abs(x + 0.5 - 100) - half) < 2)).toBe(true);
  expect(marks.some((x) => x < 100) && marks.some((x) => x > 100)).toBe(true);
  expect(ink[100 * 200 + 100]).toBe(0);
});

test('an edge between two visible faces is drawn', () => {
  const corner = draw(box(0.5, [0, 0.6, 0], MaterialId.gloss_black), { ...camera, eye: [7, 0.6, 7] });
  // Fainter than the outline.
  const edge = Math.max(...corner.slice(100 * 200 + 97, 100 * 200 + 103));
  expect(edge).toBeGreaterThan(50);
  expect(edge).toBeLessThan(Math.max(...corner) * 0.7);
});

test('glass is left out, and what is behind the camera too', () => {
  expect(inked(draw(box(0.5, [0, 0.6, 0], MaterialId.window_glass)))).toBe(0);
  expect(inked(draw(box(0.5, [0, 0.6, 30], MaterialId.gloss_black)))).toBe(0);
});

test('what is in front hides what is behind, in whichever order they come', () => {
  const sheet = sheetFor(camera, SIZE, SIZE);
  const [front, back] = [[0.5, [0, 0.6, 1]], [0.2, [0, 0.6, -1]]].map(([r, c]) => {
    const depths = emptyDepths(sheet);
    addMesh(box(r, c, MaterialId.gloss_black), sheet, depths);
    return depths;
  });
  const alone = inkIn(front, sheet);
  expect(inked(inkIn(back, sheet))).toBeGreaterThan(0);
  moveDepths(front, back, sheet, allOf(sheet));
  expect(inkIn(back, sheet)).toEqual(alone);
});

/** Seen from the car's left: the nose is on the left of the picture. */
const fromLeft = { ...camera, eye: [10, 0.6, 0] };
/** What every pixel of the sheet does: a layer covers a part of it. */
const spreadOut = (layer, sheet) => {
  const all = Array.from({ length: sheet.width * sheet.height }, () => ({ ink: 0, at: 0, soft: false }));
  layer.pixels.forEach((p, i) => {
    const when = p >>> 16;
    all[(layer.y + Math.floor(i / layer.width)) * sheet.width + layer.x + (i % layer.width)] = { ink: (p >> 8) & 255, at: ((when & MOMENTS) / MOMENTS) * RANGE, soft: (when & SOFTLY) !== 0 };
  });
  return all;
};
/** The row of a long level edge, from left to right. */
const levelEdge = (layer, sheet) => {
  const all = spreadOut(layer, sheet);
  const rows = Array.from({ length: sheet.height }, (_, y) => all.slice(y * sheet.width, (y + 1) * sheet.width).filter((p) => p.ink > 50));
  return rows.reduce((a, b) => (b.length > a.length ? b : a));
};

test('a line is drawn along its length, without a jump', () => {
  const sheet = sheetFor(fromLeft, SIZE, SIZE);
  const edge = levelEdge(new Sketch(sheet).add([box(0.5, [0, 0.6, 0], MaterialId.gloss_black)], false), sheet);
  expect(edge.length).toBeGreaterThan(30);
  expect(edge.every((p) => !p.soft)).toBe(true);
  const all = edge.at(-1).at - edge[0].at;
  expect(all).toBeGreaterThan(0.08);
  // The outline is one closed stroke: in one place its end meets its beginning.
  const jumps = edge.slice(1).filter(({ at }, i) => Math.abs(at - edge[i].at) > all / 5);
  expect(jumps.length).toBeLessThanOrEqual(1);
});

test('a pattern comes up softly as one, the outline beside it is drawn', () => {
  const big = 800;
  const sheet = sheetFor(fromLeft, big, big);
  const plate = box(0.5, [0, 0.6, 0], MaterialId.gloss_black);
  // Studs 1.5 cm wide, 3 cm apart, on the side one looks at.
  const studs = Array.from({ length: 144 }, (_, i) => box(0.0075, [0.5, 0.45 + 0.03 * Math.floor(i / 12), -0.18 + 0.03 * (i % 12)], MaterialId.gloss_black));
  const inked = spreadOut(new Sketch(sheet).add([plate, ...studs], true), sheet)
    .map((p, i) => ({ ...p, away: Math.hypot((i % sheet.width) + sheet.x - big / 2, Math.floor(i / sheet.width) + sheet.y - big / 2) }))
    .filter((p) => p.ink > 80);
  const pattern = inked.filter((p) => p.away < 20), outline = inked.filter((p) => p.away > 70);
  expect(pattern.length).toBeGreaterThan(50);
  expect(pattern.every((p) => p.soft)).toBe(true);
  const moments = pattern.map((p) => p.at);
  expect(Math.max(...moments) - Math.min(...moments)).toBeLessThan(0.3);
  expect(outline.filter((p) => p.soft).length).toBeLessThan(outline.length / 10);
});

test('every change begins with the picture the last one ended with, and the body hides what is in it', () => {
  const sheet = sheetFor(camera, SIZE, SIZE);
  const sketch = new Sketch(sheet);
  const inside = box(0.2, [0, 0.6, -1], MaterialId.gloss_black);
  const shell = box(0.5, [0, 0.6, 1], MaterialId.gloss_black);
  const wing = box(0.1, [0.9, 0.6, 1], MaterialId.gloss_black);
  const shown = new Uint8Array(sheet.width * sheet.height);
  const strongest = [];
  for (const [mesh, body] of [[inside, false], [shell, true], [wing, true]]) {
    const layer = sketch.add([mesh], body);
    layer.pixels.forEach((p, i) => {
      const o = (layer.y + Math.floor(i / layer.width)) * sheet.width + layer.x + (i % layer.width);
      expect(p & 255).toBe(shown[o]);
      shown[o] = p >> 8;
      // What goes, fades.
      if (((p >> 8) & 255) < (p & 255)) expect((p >>> 16) & SOFTLY).toBe(SOFTLY);
    });
    strongest.push(Math.max(...spread(shown, sheet).slice(100 * SIZE + 80, 100 * SIZE + 120)));
  }
  expect(strongest[0]).toBeGreaterThan(90);
  expect(strongest[1]).toBeLessThan(40);
  // The next visit gets the same car in one go, without what was hidden.
  const depths = emptyDepths(sheet);
  for (const mesh of [inside, shell, wing]) addMesh(mesh, sheet, depths);
  expect(sketch.whole().ink).toEqual(inkIn(depths, sheet));
});

test('what lies behind the camera or is of glass changes nothing', () => {
  const sketch = new Sketch(sheetFor(camera, SIZE, SIZE));
  expect(sketch.add([box(0.5, [0, 0.6, 30], MaterialId.gloss_black)], false)).toBe(null);
  expect(sketch.add([box(0.5, [0, 0.6, 0], MaterialId.window_glass)], false)).toBe(null);
});
