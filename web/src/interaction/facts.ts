// The seven facts of docs/INSPECT_FACTS.md. Shown only in Inspect or X-ray mode.
import { HOTSPOTS, PartId } from '../generated/abi';
import type { View } from './director';

export type FactKey = (typeof HOTSPOTS)[number]['key'];

export interface Fact {
  title: string;
  figure?: string;
  text: string;
  /** The parts it is about: a pin in front of one of them counts as uncovered. The first carries the pin. */
  parts: readonly number[];
  view: View;
  /** What hides it on a closed car. */
  needs?: 'mechanics' | 'inside' | 'deck' | 'doorL';
}

const four = (first: number) => [first, first + 1, first + 2, first + 3];

export const FACTS: Record<FactKey, Fact> = {
  monocoque: {
    title: 'Carbon fiber monocoque',
    figure: '147.5 kg',
    text: 'The whole passenger cell is molded from carbon fiber in one piece. It weighs just 147.5 kg with a torsional rigidity of 35,000 Nm/deg, almost twice as stiff as a steel body.',
    parts: [PartId.MonocoqueStatic],
    view: { eye: [4.6, 1.9, 3.1], target: [0.1, 0.45, 0.15], fovYDeg: 24 },
    needs: 'mechanics',
  },
  pushrod_suspension: {
    title: 'Horizontal F1-style pushrod suspension',
    text: 'The magnetorheological dampers lie flat inside the body instead of at the wheels, as in Formula 1. Diagonal pushrods pass each bump on through rockers, which cuts unsprung mass sharply.',
    parts: [...four(PartId.DamperBody), ...four(PartId.DamperRod), ...four(PartId.Spring), ...four(PartId.Rocker), ...four(PartId.Pushrod), PartId.SuspensionStatic],
    view: { eye: [1.9, 1.75, 3.9], target: [0.1, 0.45, 1.3], fovYDeg: 26 },
    needs: 'mechanics',
  },
  l539_v12: {
    title: 'Naturally aspirated L539 V12',
    figure: '8,700 rpm',
    text: 'Only the second all-new V12 Lamborghini has built since 1963. Titanium intake valves and a dry sump let this 6.5-liter giant rev to 8,700 rpm without a single turbo.',
    parts: [PartId.EngineExternal, PartId.EngineCasing, PartId.EngineBayTrim],
    view: { eye: [-2.6, 2.2, -4.3], target: [-0.05, 0.72, -1.25], fovYDeg: 24 },
    needs: 'deck',
  },
  ala_wing: {
    title: 'ALA 2.0 active aerodynamics',
    text: 'The carbon fin hides air channels and two electric flaps. In a corner the SVJ opens only one side of the wing and presses down the inside wheel on its own (aero vectoring).',
    parts: [PartId.RearWingStatic, PartId.AlaRearL, PartId.AlaRearR],
    view: { eye: [-3.3, 1.75, -5.1], target: [0, 0.95, -1.9], fovYDeg: 24 },
  },
  isr_gearbox: {
    title: '7-speed ISR gearbox',
    figure: '50 ms',
    text: 'The gearbox sits ahead of the engine, not behind it, right in the center tunnel between the seats. Independent shifting rods: one already brings the next gear up while another still pulls the last one out, so a shift slams home in 50 ms.',
    parts: [PartId.GearboxCasing, PartId.GearInputShaft, PartId.GearOutputShaft, PartId.RearStepIdler, ...four(PartId.GearIdler), ...four(PartId.GearIdler + 4), ...four(PartId.ShiftRod), ...four(PartId.GearSleeve), ...four(PartId.BlockerRing), ...four(PartId.BlockerRing + 4)],
    view: { eye: [3.1, 1.6, 1.3], target: [0, 0.38, -0.3], fovYDeg: 24 },
    needs: 'inside',
  },
  start_button: {
    title: 'Start button under a red cover',
    text: 'The red anodized cover on the center console is borrowed from the missile switch of a fighter jet. You have to flip it up before you can wake the 12 cylinders.',
    parts: [PartId.StartCover, PartId.StartButton, PartId.InteriorStatic],
    view: { eye: [1.55, 1.12, -0.55], target: [0.05, 0.56, 0.3], fovYDeg: 26 },
    needs: 'doorL',
  },
  ccb_brakes: {
    title: '400 mm carbon-ceramic brakes and Leirion wheels',
    text: 'The front discs measure 400 mm, with 6-piston calipers, and sit behind forged wheels held by a single center lock instead of five bolts, as in GT3 racing.',
    parts: [PartId.Upright, PartId.WheelSpin],
    view: { eye: [3.5, 0.62, 2.35], target: [0.9, 0.36, 1.35], fovYDeg: 22 },
  },
};
