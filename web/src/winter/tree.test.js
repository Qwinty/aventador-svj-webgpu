import { expect, test } from 'bun:test';
import { CAMERAS } from '../generated/abi';
import { treeAt, treeLeft } from './index';

const [WIDE, UPRIGHT] = [treeAt(16 / 9), treeAt(0.5)];
const eye = (name) => CAMERAS.find((c) => c.name === name).eye;

test('the tree stands in every view but from behind, where it would hide the car', () => {
  for (const name of ['cam_front_34', 'cam_side', 'cam_front', 'cam_wheel', 'cam_cockpit', 'cam_driver']) for (const at of [WIDE, UPRIGHT]) expect(treeLeft(eye(name), at)).toBe(1);
  for (const at of [WIDE, UPRIGHT]) expect(treeLeft(eye('cam_rear'), at)).toBe(0);
  // A little to either side it would still stand before the tail.
  for (const degrees of [150, 160, 170, 190, 200]) {
    const turn = (degrees * Math.PI) / 180;
    expect(treeLeft([Math.sin(turn) * 8.2, 1.45, Math.cos(turn) * 8.2], WIDE)).toBeLessThan(0.1);
  }
});

test('it winds down and up without a jump while somebody walks round the car', () => {
  let last = treeLeft([0, 1.2, 9], WIDE);
  for (let i = 1; i <= 720; i++) {
    const turn = (i / 720) * 2 * Math.PI;
    const next = treeLeft([Math.sin(turn) * 9, 1.2, Math.cos(turn) * 9], WIDE);
    expect(Math.abs(next - last)).toBeLessThan(0.05);
    last = next;
  }
});
