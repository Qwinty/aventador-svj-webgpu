// How hot the brake discs are. On the lift there is no car to stop, and the wheels alone warm a disc by a few degrees; but whoever
// holds gas and brake together turns all that the engine does into heat. No DOM here.
import { smoothstep } from './curve';
import type { SharedState } from './shared';

const ROOM_K = 293;
/** Full pedal, all four wheels together, Nm: `drivetrain.rs`. */
const TORQUE = 6500;
const REAR_TIRE_RADIUS = 0.346;
/** One disc of each axle: 400 and 380 mm of carbon ceramic (2,400 kg/m3), its two plates together 23 mm thick. Its share of the
 *  torque, kg, and what radiates and what the air reaches, vanes included, m2. */
const DISCS = [
  { share: 0.3, mass: 4.1, faces: 0.20, washed: 0.45 },
  { share: 0.2, mass: 3.4, faces: 0.17, washed: 0.39 },
] as const;
const RADIATES = 0.85 * 5.67e-8;
/** Heat capacity of carbon ceramic, J/(kg K): much more when hot. */
const capacity = (k: number) => Math.min(1250, 800 + 0.55 * (k - ROOM_K));
/** W/(m2 K): still air, and what a turning disc pumps through its vanes for each radian per second. */
const [STILL_AIR, PUMPED] = [15, 0.25];
/** The pads let go when they are too hot, down to a rest. */
const [FADES_K, FADED_K, LEFT] = [1050, 1350, 0.2];
/** Their resin begins to burn, and does so thoroughly. */
const [SMOKES_K, BURNS_K] = [780, 1150];
/** From here on a disc is seen to glow (`red_heat` in bsdf_materials.wgsl), and in steps this small nobody sees one. */
export const GLOWS_FROM_K = 800;
const STEP_K = 4;
/** Its hottest places are up to 85 K hotter than the disc: below this none of them glows. */
export const DARK_K = 712;

/** What the picture shows of a temperature: below the glow nothing changes. */
export const glowOf = (k: number): number => Math.max(DARK_K, Math.round(k / STEP_K) * STEP_K);
/** How much a pad smokes, 0 .. 1: pressed on its disc, or beside it. */
export const smokeOf = (k: number, pressed: number): number => smoothstep(SMOKES_K, BURNS_K, k) * (0.3 + 0.7 * pressed);

/** The switch at the pedal closes long before the pads bite. */
export const lightsUp = (pressed: number): boolean => pressed > 0.02;

export class Brakes {
  /** Front and rear. */
  kelvin: [number, number] = [ROOM_K, ROOM_K];
  /** How far the pads are pressed, 0 .. 1. */
  pressed = 0;

  get hottest(): number { return Math.max(...this.kelvin); }
  /** What is left of the pedal's force. */
  get grip(): number { return 1 - (1 - LEFT) * smoothstep(FADES_K, FADED_K, this.hottest); }

  update(shared: Pick<SharedState, 'getControl' | 'snapshot'>, dt: number): void {
    this.pressed = shared.getControl('brake');
    const turning = Math.abs(shared.snapshot('road_speed_kmh')) / 3.6 / REAR_TIRE_RADIUS;
    const rubbed = this.pressed * TORQUE * turning;
    const next = (axle: 0 | 1) => {
      const { share, mass, faces, washed } = DISCS[axle];
      const k = this.kelvin[axle];
      const lost = RADIATES * faces * (k ** 4 - ROOM_K ** 4) + (STILL_AIR + PUMPED * turning) * washed * (k - ROOM_K);
      return Math.max(ROOM_K, k + ((rubbed * share - lost) / (mass * capacity(k))) * dt);
    };
    this.kelvin = [next(0), next(1)];
  }
}
