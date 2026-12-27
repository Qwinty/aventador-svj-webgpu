import { expect, test } from 'bun:test';
import { LINES, SLICES, studsOf } from './places';

test('studs stand on the tread, all over it, also where only the rim has corners', () => {
  const crown = (z, edge, top) => top - 0.012 * (z / edge) ** 6 - 0.004 * (z / edge) ** 2;
  const found = new Uint32Array(LINES * SLICES);
  const tyres = [{ line: 4, edge: 0.117, top: 0.33, hub: [0.86, 0.322, 1.35] }, { line: 5, edge: 0.166, top: 0.355, hub: [0.84, 0.346, -1.35] }];
  for (const { line, edge, top } of tyres) {
    for (let i = 0; i < SLICES; i++) {
      const z = (i + 0.5 - SLICES / 2) / (2.5 * SLICES);
      if (Math.abs(z) > edge * 1.08) continue;
      const r = i % 7 === 0 || Math.abs(z) > edge * 0.9 ? crown(z, edge, top) : i % 7 < 5 ? 0.05 + (i % 5) * 0.04 : 0;
      found[line * SLICES + i] = Math.round(r * 16384) << 16;
    }
  }
  const { words, count } = studsOf(found);
  const f = new Float32Array(words);
  for (const [wheel, { edge, top, hub }] of [tyres[0], tyres[1]].map((t, i) => [i * 2, t])) {
    const lines = new Set();
    for (let k = (count / 4) * wheel; k < (count / 4) * (wheel + 1); k++) {
      const [x, y, z] = f.subarray(k * 8, k * 8 + 3);
      const across = x - hub[0];
      expect(Math.abs(Math.hypot(y - hub[1], z - hub[2]) - crown(across, edge, top))).toBeLessThan(0.001);
      expect(Math.abs(across)).toBeLessThan(edge);
      lines.add(Math.round(across * 1000));
    }
    // Hardly two behind each other.
    expect(lines.size).toBeGreaterThan(30);
  }
});
