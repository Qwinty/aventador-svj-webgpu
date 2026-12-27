import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { SETUPS } from './lights';

const [base, height, slant, away] = /GLOW_FIT = vec4f\(([^)]+)\)/.exec(readFileSync(`${import.meta.dir}/../shaders/direct.wgsl`, 'utf8'))[1].split(',').map(Number);
const fitted = ([x, y, z], up) => {
  const below = 0.5 - 0.5 * up;
  return below * (base + y * (height + slant * below) + away * (x * x + z * z));
};

/** What a matt surface gets, counted ray by ray: `light_profile` in lights.wgsl for a lamp that lies level. */
function counted(lamp, p, n) {
  const step = (t) => { const s = Math.min(Math.max(t, 0), 1); return s * s * (3 - 2 * s); };
  const across = Math.abs(n[1]) > 0.999 ? [1, 0, 0] : [-n[2], 0, n[0]].map((v) => v / Math.hypot(n[0], n[2]));
  const down = [n[1] * across[2] - n[2] * across[1], n[2] * across[0] - n[0] * across[2], n[0] * across[1] - n[1] * across[0]];
  let sum = 0;
  const rays = 20000;
  for (let k = 0; k < rays; k++) {
    const r = Math.sqrt((k + 0.5) / rays);
    const turn = k * 2.399963;
    const d = n.map((v, a) => v * Math.sqrt(1 - r * r) + across[a] * r * Math.cos(turn) + down[a] * r * Math.sin(turn));
    if (d[1] >= 0) continue;
    const t = (p[1] - lamp.center[1]) / -d[1];
    const q = [0, 2].map((a, i) => Math.min(Math.abs((p[a] + d[a] * t - lamp.center[a]) / lamp.size[i] * 2), 1));
    sum += step((1 - q[0]) / lamp.soft[0]) * step((1 - q[1]) / lamp.soft[1]) * Math.exp(-lamp.sag * (q[0] * q[0] + q[1] * q[1]));
  }
  return sum / rays;
}

test('the formula for the glow below the floor fits that lamp', () => {
  for (const { lights } of Object.values(SETUPS)) {
    for (const [p, n] of [
      [[0.95, 0.45, 0.2], [1, 0, 0]], [[1.0, 0.25, -0.6], [0.97, -0.24, 0]], [[-0.6, 0.35, -2.2], [0, 0, -1]],
      [[0.2, 0.15, 2.3], [0, -1, 0]], [[1.2, 1.5, 0.6], [0.8, -0.6, 0]], [[-0.8, 0.8, -1.4], [-0.8, 0.6, 0]],
    ]) {
      const truth = counted(lights[7], p, n);
      expect(Math.abs(fitted(p, n[1]) / truth - 1)).toBeLessThan(0.25);
    }
  }
});
