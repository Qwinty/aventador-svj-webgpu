// How hot the brake discs are. On the lift there is no car to stop, and the wheels alone warm a disc by a few degrees; but whoever
// holds gas and brake together turns all that the engine does into heat. No DOM here.
import { smoothstep } from './curve';
import type { SharedState } from './shared';

const ROOM_K = 293;
/** Full pedal, all four wheels together, Nm: `drivetrain.rs`. */
const TORQUE = 6500;
const REAR_TIRE_RADIUS = 0.346;
/** One disc of each axle: 400 and 380 mm of carbon ceramic (2,400 kg/m3), from its inner edge at 104 mm on: two plates, together 23 mm
 *  thick, and the vanes in a quarter of the 15 mm between them. A real one of this size weighs 7.5 kg with its hat. Its share of the
 *  torque, kg, and what radiates and what the air reaches, vanes included, m2. */
const DISCS = [
  { share: 0.3, mass: 5.9, faces: 0.20, washed: 0.45 },
  { share: 0.2, mass: 5.1, faces: 0.17, washed: 0.39 },
] as const;
const RADIATES = 0.85 * 5.67e-8;
/** Heat capacity of carbon ceramic, J/(kg K): much more when hot. */
const capacity = (k: number) => Math.min(1250, 800 + 0.55 * (k - ROOM_K));
/** W/(m2 K): what a turning disc pumps through its vanes for each radian per second. */
const PUMPED = 0.25;
/** The same for air that only rises from a disc that stands: 3 to 5 were measured on discs of 80 to 120 C (Topouris and others, 2020),
 *  and it grows with the fourth root of the difference. */
const stillAir = (above: number) => 5 * (above / 90) ** 0.25;
/** The pads let go when they are too hot, down to a rest. */
const [FADES_K, FADED_K, LEFT] = [1050, 1350, 0.2];
/** Their resin begins to burn, and does so thoroughly. */
const [SMOKES_K, BURNS_K] = [780, 1150];
/** From here on a disc is seen to glow (`red_heat` in bsdf_materials.wgsl), and in steps this small nobody sees one. */
export const GLOWS_FROM_K = 800;
const STEP_K = 4;
/** Its hottest places are up to 85 K hotter than the disc: below this none of them glows. */
export const DARK_K = 712;
/** From here on the pedal says how hot the discs are. */
export const WARM_K = 373;
/** So long without a picture, seconds, and the page was hidden: no foot was on the pedal. After the second every disc is cold. */
const [HIDDEN_S, FOREVER_S] = [1, 7200] as const;
const STEP_S = 1;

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
  private last?: number;

  get hottest(): number { return Math.max(...this.kelvin); }
  /** What is left of the pedal's force. */
  get grip(): number { return 1 - (1 - LEFT) * smoothstep(FADES_K, FADED_K, this.hottest); }

  /** `now`: seconds of the real clock, because discs cool on while the page sleeps or is hidden. */
  update(shared: Pick<SharedState, 'getControl' | 'snapshot'>, now: number): void {
    const before = this.last ?? now;
    this.last = Math.max(now, before);
    const seconds = Math.min(FOREVER_S, this.last - before);
    this.pressed = shared.getControl('brake');
    const turning = Math.abs(shared.snapshot('road_speed_kmh')) / 3.6 / REAR_TIRE_RADIUS;
    const rubbed = seconds > HIDDEN_S ? 0 : this.pressed * TORQUE * turning;
    const steps = Math.ceil(seconds / STEP_S);
    for (let i = 0; i < steps; i++) this.step(seconds / steps, rubbed, turning);
  }

  private step(dt: number, rubbed: number, turning: number): void {
    const next = (axle: 0 | 1) => {
      const { share, mass, faces, washed } = DISCS[axle];
      const k = this.kelvin[axle];
      const lost = RADIATES * faces * (k ** 4 - ROOM_K ** 4) + (stillAir(k - ROOM_K) + PUMPED * turning) * washed * (k - ROOM_K);
      return Math.max(ROOM_K, k + ((rubbed * share - lost) / (mass * capacity(k))) * dt);
    };
    this.kelvin = [next(0), next(1)];
  }
}
