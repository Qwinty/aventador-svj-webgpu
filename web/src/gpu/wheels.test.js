import { expect, test } from 'bun:test';
import { between, SETUPS, wheelsOf } from './lights';

test('bronze and tyres keep their light while the lamps of the hall come up for the bare mechanics', () => {
  for (const setup of Object.values(SETUPS)) {
    const whole = wheelsOf(setup, 0);
    for (let i = 1; i <= 20; i++) wheelsOf(setup, i / 20).forEach((share, k) => { expect(share * (1 + ((setup.bare[k % 8] - 1) * i) / 20)).toBeCloseTo(whole[k], 9); });
  }
});

test('from one light to the other the wheels never jump and never go dark', () => {
  const { blades, dusk } = SETUPS;
  let last = blades.rimLight.flat();
  for (let i = 1; i <= 40; i++) {
    const now = between(blades, dusk, i / 40).rimLight.flat();
    now.forEach((v, k) => {
      const [a, b] = [blades.rimLight.flat()[k], dusk.rimLight.flat()[k]];
      expect(v).toBeGreaterThanOrEqual(Math.min(a, b) - 1e-9);
      expect(Math.abs(v - last[k])).toBeLessThanOrEqual(0.04 * Math.abs(a - b) + 1e-9);
    });
    last = now;
  }
});
