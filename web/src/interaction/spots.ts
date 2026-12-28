// Where on the car the small buttons sit, and what they say. A spot rides on its part.
import type { Vec3 } from '../contracts';
import { PartId } from '../generated/abi';
import type { Controls } from './controls';
import type { Side } from './entry';
import type { TargetName } from './targets';

export interface Spot {
  part: number;
  /** In the car's rest pose. */
  at: Vec3;
  /** The same for someone sitting inside. */
  inside?: Vec3;
  /** Which way the surface looks: from behind it, the keyboard does not stop here. */
  facing?: Vec3;
  /** Only offered to the keyboard from this near, metres. */
  within?: number;
  /** One word beside the button, and the same for a screen reader. */
  word(c: Controls): string;
  name(c: Controls): string;
  sign(c: Controls): 'open' | 'close' | 'press';
}

const opening = (target: 'doorL' | 'doorR' | 'hood' | 'deck', what: string): Pick<Spot, 'word' | 'name' | 'sign'> => ({
  word: (c) => (c.openings.isOpen(target) ? 'Close' : 'Open'),
  name: (c) => `${c.openings.isOpen(target) ? 'Close' : 'Open'} ${what}`,
  sign: (c) => (c.openings.isOpen(target) ? 'close' : 'open'),
});

const door = (side: Side): Spot => ({
  part: side === 1 ? PartId.DoorL : PartId.DoorR,
  // Just ahead of the handle.
  at: [0.945 * side, 0.735, 0.03],
  // The pull strap.
  inside: [0.752 * side, 0.655, 0.36],
  facing: [side, 0, 0],
  ...opening(side === 1 ? 'doorL' : 'doorR', side === 1 ? 'left door' : 'right door'),
});

/** Behind the steering wheel: left one gear down, right one up. */
const paddle = (side: Side): Spot => ({
  part: side === 1 ? PartId.PaddleDown : PartId.PaddleUp,
  at: [0.379 + 0.14 * side, 0.79, 0.53],
  within: 1.2,
  word: () => (side === 1 ? 'Gear down' : 'Gear up'),
  name: () => (side === 1 ? 'Gear down' : 'Gear up'),
  sign: () => (side === 1 ? 'close' : 'open'),
});

/** On top of the start cover the button would hide it. */
const BESIDE_START: Vec3 = [-0.054, 0.552, 0.296];

export const SPOTS: Record<TargetName, Spot> = {
  doorL: door(1),
  doorR: door(-1),
  hood: { part: PartId.FrontHood, at: [0, 0.655, 2.04], facing: [0, 0.9, 0.44], ...opening('hood', 'front trunk') },
  // The cover flies off, so the button belongs to the body.
  deck: { part: PartId.ShellStatic, at: [0, 1.03, -1.17], facing: [0, 0.95, -0.3], ...opening('deck', 'engine cover') },
  ala: {
    part: PartId.RearWingStatic,
    at: [0, 1.1, -2.17],
    word: (c) => (c.ala === 'closed' ? 'Open flaps' : 'Close flaps'),
    name: (c) => (c.ala === 'closed' ? 'Open flaps on the wing' : 'Close flaps on the wing'),
    sign: (c) => (c.ala === 'closed' ? 'open' : 'close'),
  },
  cover: {
    part: PartId.InteriorStatic,
    at: BESIDE_START,
    within: 1.2,
    word: (c) => (c.openings.isOpen('cover') ? 'Lower' : 'Lift'),
    name: (c) => `${c.openings.isOpen('cover') ? 'Lower' : 'Lift'} start button cover`,
    sign: (c) => (c.openings.isOpen('cover') ? 'close' : 'open'),
  },
  button: {
    part: PartId.InteriorStatic,
    at: BESIDE_START,
    within: 1.2,
    word: (c) => (c.engineOn ? 'Stop' : 'Start'),
    name: (c) => (c.engineOn ? 'Stop engine' : 'Start engine'),
    sign: () => 'press',
  },
  paddleDown: paddle(1),
  paddleUp: paddle(-1),
  // Beside the key, or the button would hide its letter.
  reverse: {
    part: PartId.InteriorStatic,
    at: [0.078, 0.488, 0.214],
    within: 1.2,
    word: (c) => (c.gear < 0 ? 'Neutral' : 'Reverse'),
    name: (c) => (c.gear < 0 ? 'Take reverse out' : 'Engage reverse'),
    sign: () => 'press',
  },
};

/** In the doorway, where the open door does not cover it from the front. */
export const DOORWAY: readonly { side: Side; at: Vec3; facing: Vec3; name: string }[] = [
  { side: 1, at: [0.78, 0.68, -0.22], facing: [1, 0, 0], name: 'Get in, driver side' },
  { side: -1, at: [-0.78, 0.68, -0.22], facing: [-1, 0, 0], name: 'Get in, passenger side' },
];
