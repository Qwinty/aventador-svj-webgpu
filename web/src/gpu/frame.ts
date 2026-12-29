// Sizes that the shaders and whoever fills their buffers agree on, for the big and the small renderer.
import { glowOf, lightsUp } from '../brakes';
import { PAINT_FRONTS, type FloorPreset, type FrameInput, type PaintPreset, type ViewSettings } from '../contracts';
import { bareness } from '../departure';
import { EXPOSURE, LIGHT_COUNT, LIGHT_FLOATS, packLights, setupOf, sharesOf, WHEEL_LAMPS, wheelsOf } from './lights';
import type { CameraFrame } from './math';

export const MATERIAL_BYTES = 112;
/** Same as in bsdf_materials.wgsl. */
export const PAINT_ROWS = 2048;
export const LIGHT_POINT_BYTES = 32;
/** Same as in lights.wgsl, and four for each hidden lamp of the wheels. */
export const LIGHT_POINTS = 54 + 4 * WHEEL_LAMPS;
/** Words of `Frame` in common.wgsl before the lights, and before the emission within one. */
export const LIGHTS_AT = 64;
export const CABIN_LIGHT_AT = 55;
export const GEAR_AT = 57;
export const EMISSION_AT = 12;
export const JITTER_AT = LIGHTS_AT + (LIGHT_COUNT + WHEEL_LAMPS) * LIGHT_FLOATS;
export const QUALITY_AT = JITTER_AT + 8;
export const SHARES_AT = QUALITY_AT + 4;
/** `panes` and `over` of `Shares`. */
const [PANES_AT, OVER_AT] = [SHARES_AT + 2, SHARES_AT + 6];
/** `Shares.discs`. */
const DISCS_AT = SHARES_AT + 7;
export const PACE_AT = SHARES_AT + 8;
/** `Frame.walls`. */
const WALLS_AT = PACE_AT + 2;
/** `Frame.rims`. */
export const RIMS_AT = PACE_AT + 4;
/** `Frame.seats`. */
export const SEATS_AT = RIMS_AT + 16;
export const FRAME_WORDS = SEATS_AT + 4;

/** Words of `Frame`: `exhaust` and `exhaust_behind`. */
export const EXHAUST_AT = 59;
/** Below this no wall of the exhaust is seen to glow, however dark it is around it. */
const EXHAUST_DARK_K = 760;
const COLD_K = 293;
/** What the picture shows of a wall's temperature: below the glow nothing changes, and steps of a kelvin nobody sees. */
export const wallOf = (k: number): number => (k < EXHAUST_DARK_K ? COLD_K : Math.min(2000, Math.round(k)));
export const glows = (exhaustK: readonly number[]): boolean => exhaustK.some((k) => k >= EXHAUST_DARK_K);

/** So many pictures long. */
const SWITCHES = 24;

const ALL_LIT = [1, 1, 1, 1, 1];

export const AOVS = ['beauty', 'clay', 'normal', 'albedo', 'wireframe', 'zebra'] as const;
const PAINTS: PaintPreset[] = ['verde_ermes', 'viola_pasifae', 'rosso_efesto', 'blu_nethuns'];
const FLOORS: FloorPreset[] = ['gloss_black_epoxy', 'matte_obsidian', 'dark_basalt'];

/** `Frame.paint` in common.wgsl: every paint on the car, and how the fronts between them run. */
function paintWord({ paint, repaint }: ViewSettings): number {
  if (!repaint) return PAINTS.indexOf(paint);
  return repaint.fronts.reduce((word, { to }, i) => word | ((PAINTS.indexOf(to) + 1) << (6 * (i + 1))), PAINTS.indexOf(repaint.from) | (repaint.plain ? 1 << 24 : 0));
}

/** Which lamps of the car are on besides those that always are. */
const switched = (gear: number, brake: number): string => (gear < 0 ? ' reversing' : '') + (lightsUp(brake) ? ' braking' : '');

/** The lamps of a picture at full strength, worked out anew only when another setup of them is asked for. */
export class Lamps {
  private readonly packed = new Float32Array((LIGHT_COUNT + WHEEL_LAMPS) * LIGHT_FLOATS);
  private shares: number[] = [];
  private wheels: readonly number[] = [];
  /** How much stronger the tubes above the flanks burn for the bare mechanics. */
  private tubes = 1;
  private made = '';
  private lit = '';
  /** Pictures since the reversing lamps or the brake lights went on or out. */
  private since = SWITCHES;

  /** `car`: as for `packLights`. */
  constructor(private readonly car: boolean) {}

  /** `Frame.gear` of the big renderer (the small one begins its picture anew by itself): a quarter beside the gear while the reversing lamps or the brake lights have just gone on or out, so that the picture forgets how they
   *  looked before (temporal.wgsl). At rest it remembers so long that they would take seconds. */
  gear(gear: number, brake: number): number {
    const lit = switched(gear, brake);
    if (lit !== this.lit) [this.lit, this.since] = [lit, 0];
    return this.since++ < SWITCHES ? gear + (gear < 0 ? -0.25 : 0.25) : gear;
  }

  /** Says which setup these are. */
  write(w: Float32Array, view: Pick<ViewSettings, 'light' | 'relight' | 'lamps' | 'body' | 'hall'>): string {
    const up = bareness(view.body);
    const asked = JSON.stringify([view.light, view.relight, view.lamps, up]);
    if (asked !== this.made) {
      this.made = asked;
      const setup = setupOf(view);
      packLights(this.packed, 0, this.car, setup);
      this.shares = sharesOf(setup);
      this.wheels = wheelsOf(setup, up);
      this.tubes = 1 + (setup.bare[1] - 1) * up;
    }
    w.set(this.packed, LIGHTS_AT);
    w.set(this.shares, SHARES_AT);
    w.set(this.wheels, RIMS_AT);
    const times = (k: number, gain: number) => { for (let i = 0; i < 3; i++) w[LIGHTS_AT + k * LIGHT_FLOATS + EMISSION_AT + i] *= gain; };
    view.hall?.forEach((gain, k) => { times(k, gain); });
    // The hidden lamps of the wheels come up with the tubes above their flank, but burn no stronger without the body.
    for (let k = 0; view.hall && k < WHEEL_LAMPS; k++) times(LIGHT_COUNT + k, (view.hall[(k & 2) === 0 ? 1 : 2] ?? 1) / this.tubes);
    return asked;
  }
}

/** Fills `Frame` as far as every renderer needs it. What the tables of materials depend on comes back. */
export function writeFrame(w: Float32Array<ArrayBuffer>, { view, live, timeS }: FrameInput, camera: CameraFrame, width: number, height: number, lamps: Lamps): { paint: number; floor: number; light: string } {
  const u = new Uint32Array(w.buffer);
  const paint = paintWord(view);
  const floor = FLOORS.indexOf(view.floor);
  const beauty = view.aov === 'beauty';
  w.set(camera.viewProjection, 0);
  w.set(camera.mirrorViewProjection, 16);
  w.set([...camera.eye, camera.pixelAngle, ...camera.right, timeS, ...camera.up, view.body?.inside ?? 0, ...camera.forward, EXPOSURE], 32);
  w.set([width, height], 48);
  u.set([0, AOVS.indexOf(view.aov), floor, paint, 0], 50);
  w[55] = live.cabinLight;
  w.set([live.rpm, live.gear, live.speedKmh, 0, 0, live.driveMode, live.heat], 56);
  // The lamps that somebody switches shine by the table of materials.
  const light = lamps.write(w, view) + switched(live.gear, live.brake);
  // Panes, floor and the strips at nose and tail go with these lamps. Without the body its gains are for the mechanics alone (`hallFor`).
  const [over, , , left, right] = (view.body?.gone ? undefined : view.hall) ?? ALL_LIT;
  w[PANES_AT] *= over;
  w[OVER_AT] = over;
  w[WALLS_AT] = left;
  w[WALLS_AT + 1] = right;
  u[DISCS_AT] = live.discsK.reduce((word, k, axle) => word | (Math.min(0x7fff, glowOf(k) * 16) << (16 * axle)), lightsUp(live.brake) ? 1 << 31 : 0);
  const [head, merge, behind] = live.exhaustK.map(wallOf);
  u[EXHAUST_AT] = (head * 16) | ((merge * 16) << 16);
  w[EXHAUST_AT + 1] = behind;
  w[JITTER_AT + 2] = beauty ? view.headlights : 0;
  w[JITTER_AT + 4] = beauty ? view.dust : 0;
  for (let i = 0; i < PAINT_FRONTS; i++) w[JITTER_AT + 5 + i] = view.repaint?.fronts[i]?.at ?? 0;
  return { paint, floor, light };
}
