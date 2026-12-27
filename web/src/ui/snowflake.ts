// The small button beside the name that turns the hall to winter. It is there only in the season; the switch in the Finish panel always is.
import type { Controls } from '../interaction/controls';
import { inSeason } from '../interaction/winter';
import { h, latch, s } from './dom';
import { awaited } from './widgets';

/** Three lines through the middle, each with a small fork at both ends, in a box of 28. */
const FLAKE = [0, 60, 120].map((turn) => {
  const at = (r: number, angle: number, [x, y]: readonly [number, number] = [14, 14]): [number, number] => [x + r * Math.sin((angle * Math.PI) / 180), y - r * Math.cos((angle * Math.PI) / 180)];
  const word = (p: number[]) => p.map((v) => v.toFixed(2)).join(' ');
  return [turn, turn + 180].map((way) => {
    const fork = at(4.4, way);
    return `M14 14L${word(at(7.6, way))}M${word(at(2.7, way - 48, fork))}L${word(fork)}L${word(at(2.7, way + 48, fork))}`;
  }).join('');
}).join('');

export function createSnowflake(controls: Controls): HTMLElement[] {
  if (!inSeason(new Date())) return [];
  const node = h('button', { type: 'button', class: 'snowflake', 'aria-label': 'Winter', 'aria-pressed': 'false', title: 'Winter' },
    s('svg', { viewBox: '0 0 28 28', 'aria-hidden': 'true' }, s('circle', { cx: '14', cy: '14', r: '12.5', pathLength: '100' }), s('path', { d: FLAKE })));
  node.onclick = () => controls.setWinter(!controls.winter);
  const press = latch((on: boolean) => node.setAttribute('aria-pressed', String(on)));
  const wait = awaited(node);
  controls.onChange(() => {
    const { winter, winterMaking } = controls;
    press(winter);
    wait(winterMaking);
    node.style.setProperty('--ring', String((winterMaking ?? (winter ? 1 : 0)) * 100));
  });
  return [node];
}
