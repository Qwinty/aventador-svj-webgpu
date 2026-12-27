// The studio. Seven finite softboxes over a black void, a glow from below for the shaded side and one panel
// and two lamps inside the cabin; nothing else emits light except the lamps of the car.
import type { LightName, Vec3, ViewSettings } from '../contracts';
import { cross, normalize } from './math';

export const LIGHT_COUNT = 11;
/** Hidden lamps of the wheels, two before each: front left, front right, rear left, rear right; then the same behind them, on
 *  the side that looks into the car. Same as in common.wgsl. */
export const WHEEL_LAMPS = 16;
export const LIGHT_FLOATS = 28;
export const EXPOSURE = 1.5;

export interface Softbox {
  center: Vec3;
  /** Where the front of the box points. */
  aim: Vec3;
  /** Direction of the gradient's bright end; made perpendicular to the aim. */
  bright: Vec3;
  /** Full width across the gradient and length along it, metres. */
  size: [number, number];
  /** Share of each half side over which the rim feathers out. */
  soft: [number, number];
  radiance: Vec3;
  /** Brightness at the dim and the bright end as the eye ranks it; radiance goes with the square. */
  gradient: [number, number];
  /** How fast the diffuser darkens away from the lamp behind its middle. */
  sag: number;
  /** Share the floor mirrors. Below one stands for black flags between the light and the floor. */
  floor: number;
  /** Bright middle: half sizes along both axes and its place along v, as fractions of the half size. */
  core?: Vec3;
  /** Radiance around the bright middle as a fraction of it. */
  dim?: number;
  /** Bare tubes instead of a diffuser: how many side by side across and along (0: they run that way), and how much of
   * the space for each one it fills. */
  tubes?: [number, number, number];
}

/** One way to light the hall. Lamps keep their place in the list, because lights.wgsl knows them by it: 0 over the car,
 * 1 and 2 above its left and right flank, 3 and 4 walls beside it, 5 ahead, 6 behind, 7 the glow from below. */
export interface LightSetup {
  lights: Softbox[];
  /** How much of the walls' image in the floor that only doors and sills mirror (`flank_light`). */
  flank: number;
  /** How much of the bright strips that only nose and tail mirror (`edge_light`). */
  edges: number;
  /** Strength of the lights that only the panes mirror (`pane_field`); they mirror none of the lamps. */
  panes: number;
  /** Extra light in the engine bay, in tenfold. */
  bay: number;
  /** Hidden lamp on brakes and hubs: how much more of the walls they get. */
  wheels: number;
  /** What the bronze of the wheels, then the tyres, get of the lamp over the car, of the tubes above the flank and of the wall on their
   *  side. The same with the body on or off (`wheelsOf`): nothing on a wheel changes while the body leaves. */
  rims: readonly [number, number, number, number, number, number];
  /** Colour and strength of the hidden lamps of the wheels (`WHEEL_LIGHT`) on the left and on the right side of the car. */
  rimLight: readonly [Vec3, Vec3];
  /** The left tube's extra light on the driver's end of the dash, with an open door. */
  dash: number;
  /** How much stronger than for Dusk the panel in the cabin burns. The lamps in the roof burn the same in both. */
  cabin: number;
  /** How much stronger each lamp burns for the bare mechanics (`hallFor` in departure.ts): black castings, tyres and carbon throw
   * back a tenth of what paint does. The roof of the tub gets most from the lamps above the flanks, the sides from the walls. */
  bare: readonly number[];
}

/** Lamps that both setups share, each in its own colour. */
const lamp = (box: Omit<Softbox, 'radiance'>) => (radiance: Vec3): Softbox => ({ ...box, radiance });
// Walls beside the car, long enough to be what a door mirrors in a three-quarter view.
const wall = (side: 1 | -1) => lamp({ center: [5.4 * side, 1.35, 0.0], aim: [-side, 0, 0], bright: [0, 1, 0], size: [15.0, 2.6], soft: [0.4, 0.4], gradient: [0.3, 1.0], sag: 0.5, floor: 0.03 });
// Fills ahead and behind, bright only high up: a fender end seen from the other end of the car mirrors what
// stands behind it at eye level at full strength.
const ahead = lamp({ center: [-0.2, 1.8, 5.7], aim: [0.0, -0.22, -0.975], bright: [0, 1, 0], size: [7.6, 3.1], soft: [0.5, 0.15], gradient: [2.0, 0.54], sag: 0.4, floor: 0.02, core: [0.55, 0.22, 0.48], dim: 0.045 });
const behind = lamp({ center: [0.2, 1.95, -5.4], aim: [0.0, -0.36, 0.93], bright: [0, 1, 0], size: [7.2, 3.1], soft: [0.5, 0.15], gradient: [1.7, 0.63], sag: 0.4, floor: 0.02, core: [0.60, 0.34, 0.42], dim: 0.06 });
// What a pale studio floor would throw back at sills, arches and diffuser. It lies below the black one, which
// hides it from the camera. Negative sag: dark in the middle, where the car itself would shade it.
const glow = lamp({ center: [0.0, -0.4, -0.8], aim: [0, 1, 0], bright: [0, 0, 1], size: [10.0, 16.0], soft: [0.9, 0.9], gradient: [1.0, 1.0], sag: -3.8, floor: 0.0 });

/** Inside the car, the same in every setup. */
const CABIN: Softbox[] = [
  // A soft panel under the headliner for the cabin alone, turned a little towards the dash; `cabin` in lights.wgsl fences it in.
  { center: [0.0, 1.0, 0.0], aim: [0.0, -0.97, 0.24], bright: [0, 0, 1], size: [1.1, 0.6], soft: [0.6, 0.8], radiance: [6.2, 6.15, 6.05], gradient: [0.9, 1.0], sag: 0.3, floor: 0.0 },
  // The two lamps in the roof console, just below their lenses. How they share out their light is in `lamp_pool`,
  // how bright they burn in `frame.cabin_light`.
  ...[0.0425, -0.0425].map((x): Softbox => (
    { center: [x, 1.0368, 0.4044], aim: [0.0, -0.9942, -0.1074], bright: [0, 0, 1], size: [0.018, 0.018], soft: [0.9, 0.9], radiance: [31000, 32500, 34300], gradient: [1.0, 1.0], sag: 0.0, floor: 0.0 })),
];

/** Four bare tubes along the car, two over it and one above each flank: every edge of the body gets one thin line. */
const BLADES: Softbox[] = [
  { center: [0, 2.9, 0], aim: [0, -1, 0], bright: [0, 0, 1], size: [4.4, 7.6], soft: [0.02, 0.12], radiance: [13.0, 13.4, 14.2], gradient: [0.8, 1.0], sag: 0.1, floor: 0, tubes: [2, 0, 0.035] },
  ...[3.9, -3.9].map((x): Softbox => (
    { center: [x, 2.4, -0.1], aim: [-0.8 * Math.sign(x), -0.6, 0], bright: [0, -1, 0], size: [8.4, 1.8], soft: [0.12, 0.02], radiance: [14.0, 14.4, 15.3], gradient: [0.7, 1.0], sag: 0.1, floor: 0, tubes: [0, 1, 0.042] })),
  wall(1)([0.05, 0.053, 0.06]),
  wall(-1)([0.05, 0.053, 0.06]),
  ahead([0.8, 0.82, 0.86]),
  behind([1.61, 1.645, 1.715]),
  glow([0.014, 0.0141, 0.0143]),
];

/** A low warm sun behind the left haunch, cold sky behind the right one, and next to nothing from ahead. */
const DUSK: Softbox[] = [
  { center: [0, 3.4, -1.4], aim: [0, -1, 0], bright: [0, 0, -1], size: [0.7, 5.2], soft: [0.2, 0.3], radiance: [1.4, 1.89, 2.8], gradient: [0.2, 1.0], sag: 0.3, floor: 0.03 },
  { center: [4.3, 1.75, -3.7], aim: [-0.76, -0.2, 0.62], bright: [0, 1, 0], size: [3.4, 1.2], soft: [0.25, 0.1], radiance: [8.5, 4.25, 1.62], gradient: [0.25, 1.0], sag: 1.0, floor: 0 },
  { center: [-4.3, 2.85, -3.0], aim: [0.8, -0.25, 0.54], bright: [0, 1, 0], size: [3.6, 0.65], soft: [0.25, 0.1], radiance: [3.1, 5.1, 8.5], gradient: [0.35, 1.0], sag: 0.8, floor: 0 },
  wall(1)([0.324, 0.192, 0.106]),
  wall(-1)([0.252, 0.408, 0.66]),
  ahead([1.45, 1.98, 3.04]),
  behind([7.36, 5.44, 3.84]),
  glow([0.0157, 0.0158, 0.016]),
];

/** Maxim wanted the car under Blades 45 % brighter than it was at an exposure of 1.5. The lamps burn brighter, not the
 *  picture: what shines by itself, the lamps in the cabin's roof and Dusk were approved as they are. */
const BRIGHTER = 1.45;
const brighter = (lights: Softbox[]): Softbox[] => lights.map((l) => ({ ...l, radiance: l.radiance.map((v) => v * BRIGHTER) as Vec3 }));

/** `el` degrees above level straight outwards from the hub of a wheel, `r` metres away and turned to it. `gain`: what it gives, whatever its size. */
function overWheel(el: number, r: number, size: [number, number], gain: number, floor: number): Softbox {
  const [up, out] = [Math.sin((el * Math.PI) / 180), Math.cos((el * Math.PI) / 180)];
  const radiance = (0.405 * gain * r * r) / (size[0] * size[1]);
  return { center: [out * r, up * r, 0], aim: [-out, -up, 0], bright: [0, 1, 0], size, soft: [0.3, 0.3], radiance: [radiance, radiance, radiance], gradient: [1, 1], sag: 0.2, floor };
}
/** Two hidden lamps that light nothing but bronze and tyre of a wheel, here for a left one: `center` from its hub, `floor` the share of it for
 *  the tyre. Maxim's choice of four, 2026-12-26, "From above": a small one close over the wheel and a wide faint one before it. Light runs
 *  down spokes and tyre from their upper edges. */
const WHEEL_LIGHT: readonly [Softbox, Softbox] = [overWheel(60, 0.9, [0.9, 0.22], 5.5, 0.25), overWheel(28, 1.6, [1.3, 0.3], 0.9, 0)];

export const SETUPS: Record<LightName, LightSetup> = {
  blades: { lights: brighter(BLADES), flank: 0.3, edges: 0.5, panes: 0.9 * BRIGHTER, bay: 0.5, wheels: 9, rims: [0.4, 0.1, 0.3, 0.35, 0.5, 1], rimLight: [[0.97, 1, 1.05], [0.97, 1, 1.05]], dash: 1, cabin: BRIGHTER, bare: [0.6, 1, 1, 22, 22, 5, 3, 14].map((gain) => gain / BRIGHTER) },
  dusk: { lights: DUSK, flank: 0.4, edges: 0.7, panes: 0.6, bay: 0.6, wheels: 2, rims: [0.4, 0.6, 0.6, 0.35, 0.6, 1], rimLight: [[0.69, 0.43, 0.27], [0.33, 0.54, 0.88]], dash: 0.08, cabin: 1, bare: [0.6, 1.8, 1.8, 3.3, 3.3, 1.6, 0.75, 7.5] },
};

const mixed = (a: Vec3, b: Vec3, t: number): Vec3 => [0, 1, 2].map((i) => a[i] + (b[i] - a[i]) * t) as Vec3;
/** When each of the lamps that stand elsewhere changes, as a share of the whole: the left flank, over the car, the right
 *  flank. One after another, so that never more than one is out. */
const TURNS = [[0.16, 0.84], [0, 0.64], [0.36, 1]] as const;
/** The hall on its way from one light to another, `t` from 0 to 1. A lamp that stands in the same place in both changes its
 *  colour; any other goes out, and the one that has its place in the list comes up. */
export function between(a: LightSetup, b: LightSetup, t: number): LightSetup {
  const smooth = t * t * (3 - 2 * t);
  const share = (key: Exclude<keyof LightSetup, 'lights' | 'bare' | 'rims' | 'rimLight'>) => a[key] + (b[key] - a[key]) * smooth;
  const bare: number[] = [];
  return {
    rimLight: [mixed(a.rimLight[0], b.rimLight[0], smooth), mixed(a.rimLight[1], b.rimLight[1], smooth)],
    lights: a.lights.map((from, k) => {
      const to = b.lights[k];
      if (from.center.every((v, i) => v === to.center[i])) {
        bare[k] = a.bare[k] + (b.bare[k] - a.bare[k]) * smooth;
        return { ...from, radiance: mixed(from.radiance, to.radiance, smooth) };
      }
      const [begins, ends] = TURNS[k];
      const own = Math.min(1, Math.max(0, (t - begins) / (ends - begins))) * 2 - 1;
      const lamp = own < 0 ? from : to;
      bare[k] = (own < 0 ? a : b).bare[k];
      // Bright tubes clip: the eye sees them fade only in the last tenth of their light.
      return { ...lamp, radiance: mixed([0, 0, 0], lamp.radiance, Math.abs(own) ** 3) };
    }),
    bare,
    flank: share('flank'), edges: share('edges'), panes: share('panes'), bay: share('bay'), wheels: share('wheels'), rims: a.rims.map((v, i) => v + (b.rims[i] - v) * smooth) as unknown as LightSetup['rims'], dash: share('dash'), cabin: share('cabin'),
  };
}
export const setupOf = ({ light, relight, lamps }: Pick<ViewSettings, 'light' | 'relight' | 'lamps'>): LightSetup =>
  lamps ?? (relight ? between(SETUPS[relight.from], SETUPS[relight.to], relight.at) : SETUPS[light]);
/** The shares, in the order of `Shares` in common.wgsl. */
export const sharesOf = (s: LightSetup): number[] => [s.flank, s.edges, s.panes, s.bay, s.wheels, s.dash];

/** What is left of each lamp of the hall for the bronze and for the tyres (`Frame.rims`) with `up` of the strength for the bare
 *  mechanics (`bareness` in departure.ts): they burn up to 22 times stronger then, for black castings, and the wheels keep the light they had. */
export function wheelsOf({ rims, bare }: LightSetup, up: number): number[] {
  return [0, 3].flatMap((at) => [0, 1, 1, 2, 2, 3, 3, 3].map((of, k) => (of < 3 ? rims[at + of] : 1) / (1 + (bare[k] - 1) * up)));
}
/** `wheel`: 0 front left, 1 front right, 2 rear left, 3 rear right. */
function besideWheel(l: Softbox, wheel: number, inside: boolean, light: readonly [Vec3, Vec3]): Softbox {
  const [right, rear] = [wheel & 1, wheel >= 2];
  const outwards = right ? -1 : 1;
  const side = inside ? -outwards : outwards;
  const [x, y, z] = l.center;
  return {
    ...l, center: [(rear ? 0.84 : 0.86) * outwards + x * side, (rear ? 0.346 : 0.322) + y, (rear ? -1.35 : 1.35) + z], aim: [l.aim[0] * side, l.aim[1], l.aim[2]],
    radiance: light[right].map((c, i) => c * l.radiance[i]) as Vec3,
  };
}

/** `car`: whether there is a cabin and an engine bay; without them the lights inside have no size and stay out. */
export function packLights(out: Float32Array, at: number, car: boolean, setup: LightSetup): void {
  const [panel, ...roof] = CABIN;
  const wheels = Array.from({ length: WHEEL_LAMPS }, (_, k) => besideWheel(WHEEL_LIGHT[k & 1], (k & 7) >> 1, k >= 8, setup.rimLight));
  [...setup.lights, { ...panel, radiance: panel.radiance.map((v) => v * setup.cabin) }, ...roof, ...wheels].forEach((l, k) => {
    const size = k < LIGHT_COUNT - 3 || car ? l.size : [0, 0];
    const n = normalize(l.aim);
    const d = l.bright[0] * n[0] + l.bright[1] * n[1] + l.bright[2] * n[2];
    const v = normalize([l.bright[0] - n[0] * d, l.bright[1] - n[1] * d, l.bright[2] - n[2] * d]);
    // axis_u × axis_v must equal the emitting normal.
    const u = cross(v, n);
    out.set([
      ...l.center, size[0] / 2,
      ...u, size[1] / 2,
      ...v, l.soft[0],
      ...l.radiance, l.gradient[0],
      l.gradient[1], l.sag, l.floor, l.soft[1],
      ...(l.core ?? [2, 2, 0]), l.dim ?? 1,
      ...(l.tubes ? [...l.tubes, 1] : [0, 0, 1, 0]),
    ], at + k * LIGHT_FLOATS);
  });
}
