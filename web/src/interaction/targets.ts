// What can be clicked on the car itself. Parts of one target are outlined and move together.
import type { Vec3 } from '../contracts';
import { PartId } from '../generated/abi';

export type TargetName = 'doorL' | 'doorR' | 'hood' | 'deck' | 'ala' | 'cover' | 'button' | 'paddleDown' | 'paddleUp' | 'reverse';

export const TARGETS: Record<TargetName, readonly number[]> = {
  doorL: [PartId.DoorL, PartId.DoorStrutBody, PartId.DoorStrutRod],
  doorR: [PartId.DoorR, PartId.DoorStrutBody + 1, PartId.DoorStrutRod + 1],
  hood: [PartId.FrontHood, PartId.HoodStrutBody, PartId.HoodStrutRod, PartId.HoodLinkFront, PartId.HoodLinkRear],
  deck: [PartId.EngineDeck],
  // The flaps are small and half hidden in the wing's root, so the wing answers for them.
  ala: [PartId.AlaFrontL, PartId.AlaFrontR, PartId.AlaRearL, PartId.AlaRearR, PartId.RearWingStatic],
  cover: [PartId.StartCover],
  button: [PartId.StartButton],
  paddleDown: [PartId.PaddleDown],
  paddleUp: [PartId.PaddleUp],
  // A piece of the fixed cabin, found by its place (`onReverseKey`). The whole cabin is not outlined for it.
  reverse: [],
};

const BY_PART = new Map((Object.keys(TARGETS) as TargetName[]).flatMap((name) => TARGETS[name].map((part) => [part, name] as const)));

export const targetOf = (part: number): TargetName | null => BY_PART.get(part) ?? null;

/** What lies under the lids, metres. Pointing in there means the lid: open, or through the gaps of its louvres. */
const HOLES = {
  deck: { x: 0.68, y: [0.4, 1.07], z: [-1.85, -0.85] },
  hood: { x: 0.56, y: [0.24, 0.73], z: [1.64, 2.14] },
} as const;

export const inHole = (of: keyof typeof HOLES, [x, y, z]: Vec3): boolean => {
  const hole = HOLES[of];
  return Math.abs(x) < hole.x && y > hole.y[0] && y < hole.y[1] && z > hole.z[0] && z < hole.z[1];
};

/** The key R beside the armrest, metres: `gear_buttons` in cockpit/console.rs. */
export const REVERSE_KEY: { part: number; min: Vec3; max: Vec3 } = { part: PartId.InteriorStatic, min: [0.021, 0.474, 0.203], max: [0.055, 0.494, 0.240] };

export const onReverseKey = (part: number, at: Vec3): boolean =>
  part === REVERSE_KEY.part && at.every((v, i) => v > REVERSE_KEY.min[i] && v < REVERSE_KEY.max[i]);

const NOSE_FLAPS: readonly number[] = [PartId.AlaFrontL, PartId.AlaFrontR];
const AHEAD_OF_CAR_Z = 2.5;

/** What only carries a door or a lid. */
const HINGES: readonly number[] = [PartId.DoorStrutBody, PartId.DoorStrutBody + 1, PartId.DoorStrutRod, PartId.DoorStrutRod + 1,
  PartId.HoodStrutBody, PartId.HoodStrutRod, PartId.HoodLinkFront, PartId.HoodLinkRear];

/** Outlines show through the body: hinges are left out, and the flaps in the nose unless the camera is in front of it. */
export const outlineOf = (target: TargetName, eyeZ: number): number[] =>
  TARGETS[target].filter((part) => !HINGES.includes(part) && (eyeZ > AHEAD_OF_CAR_Z || !NOSE_FLAPS.includes(part)));
