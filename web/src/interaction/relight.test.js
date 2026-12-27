import { expect, test } from 'bun:test';
import { between, setupOf, SETUPS, sharesOf } from '../gpu/lights';
import { CHANGE_S, LightChange } from './relight';

const DT = 1 / 60;
const { blades, dusk } = SETUPS;

function run(clicks, plain = false) {
  const view = { light: 'blades' };
  const change = new LightChange(view, (patch) => Object.assign(view, patch));
  const seen = [];
  for (let frame = 0; frame < 600; frame++) {
    for (const [at, light] of clicks) if (at === frame) change.start(light);
    change.update(DT, plain);
    seen.push(setupOf(view));
    if (!view.relight && frame > Math.max(...clicks.map(([at]) => at))) break;
  }
  return { view, seen };
}
/** Light of each lamp on the bare mechanics. Its gain is 1 with the body on. */
const burning = (s, body) => s.lights.slice(0, 8).map((l, k) => l.radiance[1] * (body ? 1 : s.bare[k]));
/** The same, 1 at the brighter of its two ends. */
const levels = (s, body) => burning(s, body).map((v, k) => v / Math.max(burning(blades, body)[k], burning(dusk, body)[k]));
/** The largest step any lamp or share takes from one picture to the next, whatever place it stands in. */
function largestStep(seen, body = true) {
  let most = 0;
  for (let i = 1; i < seen.length; i++) {
    const [a, b] = [seen[i - 1], seen[i]];
    levels(a, body).forEach((v, k) => {
      const moved = a.lights[k].center.some((v, i) => v !== b.lights[k].center[i]);
      most = Math.max(most, moved ? v + levels(b, body)[k] : Math.abs(v - levels(b, body)[k]));
    });
    sharesOf(a).forEach((v, k) => { most = Math.max(most, Math.abs(v - sharesOf(b)[k]) / Math.max(sharesOf(blades)[k], sharesOf(dusk)[k])); });
  }
  return most;
}

test('a change ends with the other light and nothing left on its way', () => {
  const { view, seen } = run([[0, 'dusk']]);
  expect(view).toEqual({ light: 'dusk', relight: undefined });
  expect(seen.at(-1)).toBe(dusk);
  expect(Math.abs(seen.length * DT - CHANGE_S)).toBeLessThan(0.05);
});

test('it begins and ends without a jump, and a lamp only changes its place when it is out', () => {
  expect(largestStep([blades, ...run([[0, 'dusk']]).seen])).toBeLessThan(0.15);
});

test('nor does the light on the bare mechanics jump', () => {
  expect(largestStep([blades, ...run([[0, 'dusk']]).seen], false)).toBeLessThan(0.15);
});

test('whoever changes their mind gets the same way back', () => {
  const { view, seen } = run([[0, 'dusk'], [40, 'blades'], [50, 'dusk'], [60, 'blades']]);
  expect(view).toEqual({ light: 'blades', relight: undefined });
  expect(largestStep([blades, ...seen])).toBeLessThan(0.15);
});

test('at most one of the lamps that change their place is out at a time', () => {
  for (let t = 0; t <= 1; t += 0.01) {
    const out = between(blades, dusk, t).lights.slice(0, 3).filter((l, k) => l.radiance[1] < 0.01 * Math.min(blades.lights[k].radiance[1], dusk.lights[k].radiance[1]));
    expect(out.length).toBeLessThan(2);
  }
});

test('with reduced motion it is short', () => {
  expect(run([[0, 'dusk']], true).seen.length * DT).toBeLessThan(0.35);
});
