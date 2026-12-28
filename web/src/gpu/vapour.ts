// Exhaust vapour, and the smoke of hot brake pads. Exhaust: puffs that leave the two tailpipes with the exhaust flow of the simulated engine. Every puff
// moves as a slice of a turbulent jet, which hands its momentum to the air it draws in: speed times radius
// stays constant while the radius grows with the way travelled.
import type { FrameInput, Vec3 } from '../contracts';
import { smoothstep } from '../curve';

export type VapourDrive = Pick<FrameInput['live'], 'rpm' | 'throttle' | 'exhaustTempK' | 'engineRunning'>;

/** `svj-core` TAILPIPE_L; the right pipe is its mirror image. */
export const TAILPIPE: Vec3 = [0.285, 0.62, -2.271];
/** The inner pipe ends this far inside the lip of the tip. */
const BORE_END = 0.066;
export const MAX_PUFFS = 208;
/** Position and radius; half length along the flow and optical mass; seed, age 0..1, how far it has rolled, rad. The last one is spare. */
export const PUFF_FLOATS = 12;

const DISPLACEMENT = 6.498e-3;
const PIPE_AREA = 0.0045;
const PIPE_RADIUS = 0.036;
/** Seconds between two puffs of one pipe. */
const INTERVAL = 0.03;
/** A rev of a warm engine: hot pipe and fast flow, m/s. Below either, so at a cold start and at idle, nothing of `HotVapour` counts. */
const HOT_K = [359, 368] as const;
const HOT_SPEED = [3, 8] as const;

interface HotVapour {
  /** Seconds between two puffs of one pipe. */
  interval: number;
  /** What one sees is the edge of the jet, where it rolls up with the air: far slower than its core. m/s. */
  speed: number;
  /** Share of the exhaust water that shows. */
  share: number;
  /** The droplets are gone once the puff has mixed with air up to this radius, m, or after about this many seconds. */
  gone: number;
  life: number;
  /** How much its eddies turn a puff aside. */
  eddies: number;
}
/** A short thin haze at the tips. */
export const HAZE: HotVapour = { interval: 0.015, speed: 5.5, share: 0.08, gone: 0.13, life: 0.5, eddies: 2.6 };
/** Soft dim clouds that roll and break up. */
export const CLOUDS: HotVapour = { interval: 0.013, speed: 7, share: 0.11, gone: 0.36, life: 0.7, eddies: 3.2 };
/** The one in use. */
export const HOT: HotVapour = CLOUDS;
/** Rolling, rad/s for each 1/s of speed over radius, and at most. */
const ROLL = 0.12;
const FASTEST_ROLL = 5;
/** Spread of a round turbulent jet: radius won per metre travelled. */
const ENTRAINMENT = 0.13;
const LIFE_S = 1.7;
/** Fastest exit worth following: beyond it the vapour is too thin to see before it is gone. */
const MAX_SPEED = 34;
/** Share of the exhaust water that shows: all of it from a cold pipe, a trace from a hot one. */
const COLD_K = 312;
const WARM_K = 366;
const WARM_SHARE = 0.11;
/** A rev also blows out the water that lies in the cold silencer: this much more at full flow. */
const BLOWN_OUT = 0.24;
/** Extinction area of the vapour in one kilogram of cold exhaust, m². */
const OPACITY = 1.5;
/** Puffs with less than this at birth are never seen. */
const LEAST_MASS = 4e-5;

/** Smoke of a pad: thin, and carried up by the heat, out through the spokes. Seconds between two puffs, their life, radius at birth, m,
 *  optical mass at the most, m2, and speed outwards and upwards, m/s. */
const SMOKE = { interval: 0.07, life: 1.9, radius: 0.03, mass: 0.0022, out: 0.45, up: 0.55 };
/** Where a pad smokes now, which side of the car that is (1 left, -1 right), and how much, 0..1. */
export interface Smoking { at: Vec3; side: number; amount: number }

/** Exhaust of one pipe: kilograms a second and speed at the tip. */
export function exhaustFlow({ rpm, throttle, exhaustTempK }: VapourDrive): { mass: number; speed: number } {
  // The throttle plate limits the charge the more, the faster the engine asks for it.
  const filling = Math.min(0.95, (throttle + 0.004) * 28 * (850 / Math.max(rpm, 200)));
  const mass = (DISPLACEMENT * filling * (rpm / 120) * 1.2) / 2;
  const gasK = exhaustTempK + 420 * filling;
  return { mass, speed: (mass * 287 * gasK) / (101_325 * PIPE_AREA) };
}

export const condensed = (exhaustTempK: number) => 1 - (1 - WARM_SHARE) * smoothstep(COLD_K, WARM_K, exhaustTempK);

const hotShare = (drive: VapourDrive) => smoothstep(...HOT_K, drive.exhaustTempK) * smoothstep(...HOT_SPEED, exhaustFlow(drive).speed);
const mix = (a: number, b: number, k: number) => a + (b - a) * k;

interface Puff { p: Vec3; v: Vec3; radius: number; age: number; life: number; mass: number; seed: number; hot: number; interval: number; roll: number }

export class Vapour {
  readonly puffs: Puff[] = [];
  private since = 0;
  private smoked = 0;
  private count = 0;
  private time = NaN;

  constructor(private readonly look = HOT) {}

  /** Repeatable: every puff differs from the last, every run is the same. */
  private random(salt: number): number {
    const x = Math.sin(this.count * 12.9898 + salt * 78.233) * 43758.5453;
    return x - Math.floor(x);
  }

  clear(): void { this.puffs.length = 0; this.since = this.smoked = this.count = 0; }

  /** Advance to `timeS`. A clock that jumped starts over. */
  update(timeS: number, drive: VapourDrive, pads: readonly Smoking[] = []): void {
    const dt = timeS - this.time;
    this.time = timeS;
    if (!(dt >= 0 && dt < 0.5)) { this.clear(); return; }
    if (dt === 0) return;
    const steps = Math.ceil(dt / 0.02);
    for (let i = 0; i < steps; i++) this.step(dt / steps, timeS - dt + ((i + 1) * dt) / steps, drive, pads);
  }

  private step(dt: number, time: number, drive: VapourDrive, pads: readonly Smoking[]): void {
    for (const q of this.puffs) this.move(q, dt, time);
    for (let i = this.puffs.length - 1; i >= 0; i--) if (this.puffs[i].age >= this.puffs[i].life || this.left(this.puffs[i]) <= 0) this.puffs.splice(i, 1);
    for (this.smoked += dt; this.smoked >= SMOKE.interval; this.smoked -= SMOKE.interval) for (const pad of pads) this.smoke(pad);
    if (!drive.engineRunning || drive.rpm < 150) { this.since = 0; return; }
    const hot = hotShare(drive);
    const interval = hot > 0.5 ? this.look.interval : INTERVAL;
    this.since += dt;
    while (this.since >= interval) {
      this.since -= interval;
      this.emit(drive, this.since, hot, interval);
    }
  }

  /** Share of the droplets that has not dried up yet. */
  private left(q: Puff): number {
    return (1 - q.age / q.life) ** 1.4 * (1 - q.hot * smoothstep(0.35 * this.look.gone, this.look.gone, q.radius));
  }

  private move(q: Puff, dt: number, time: number): void {
    const speed = Math.hypot(...q.v);
    const grown = q.radius + (ENTRAINMENT * speed + 0.05) * dt;
    const kept = q.radius / grown;
    // Eddies as large as the puff turn it aside; slow warm gas rises.
    const eddy = (0.25 + 0.9 * speed) * mix(2.6, this.look.eddies, q.hot) * dt;
    const turn = (k: number) => Math.sin(time * (2.1 + k) + q.seed * (17 + 11 * k) + q.p[2] * (5 + k)) * eddy;
    q.v = [q.v[0] * kept + turn(0), q.v[1] * kept + turn(1.3) + 0.32 * dt, q.v[2] * kept + turn(2.1) * 0.6];
    q.p = [q.p[0] + q.v[0] * dt, q.p[1] + q.v[1] * dt, q.p[2] + q.v[2] * dt];
    // The floor turns it along itself.
    const low = q.radius * 0.6;
    if (q.p[1] < low) { q.p[1] = low; q.v[1] = Math.max(q.v[1], 0); }
    q.roll += q.hot * (q.seed < 0.5 ? -1 : 1) * Math.min(FASTEST_ROLL, (ROLL * speed) / q.radius) * dt;
    q.radius = grown;
    q.age += dt;
  }

  private add(puff: Puff): void {
    if (this.puffs.length >= MAX_PUFFS) this.puffs.shift();
    this.puffs.push(puff);
  }

  private smoke({ at, side, amount }: Smoking): void {
    const mass = SMOKE.mass * amount;
    if (mass < LEAST_MASS) return;
    this.count++;
    const r = (salt: number) => this.random(salt) - 0.5;
    this.add({
      p: [at[0] + 0.03 * r(1), at[1] + 0.05 * r(2), at[2] + 0.08 * r(3)],
      v: [side * SMOKE.out * (0.7 + 0.6 * this.random(4)), SMOKE.up * (0.7 + 0.6 * this.random(5)), 0.3 * r(6)],
      radius: SMOKE.radius, age: 0, life: SMOKE.life * (0.7 + 0.6 * this.random(7)),
      mass: mass * (0.6 + 0.8 * this.random(8)), seed: this.random(9), hot: 0, interval: SMOKE.interval, roll: 0,
    });
  }

  /** One puff per pipe, already `late` seconds on its way. */
  private emit(drive: VapourDrive, late: number, hot: number, interval: number): void {
    const { mass, speed } = exhaustFlow(drive);
    const cold = Math.min(1, condensed(drive.exhaustTempK) + BLOWN_OUT * smoothstep(0.02, 0.15, mass));
    const optical = mass * interval * mix(cold, this.look.share, hot) * OPACITY;
    if (optical < (LEAST_MASS * interval) / INTERVAL) return;
    for (const side of [1, -1]) {
      this.count++;
      const r = (salt: number) => this.random(salt) - 0.5;
      const v0 = Math.min(speed, mix(MAX_SPEED, this.look.speed, hot)) * (0.85 + 0.3 * this.random(1));
      this.add({
        p: [side * TAILPIPE[0], TAILPIPE[1], TAILPIPE[2] + BORE_END - v0 * late],
        v: [v0 * 0.10 * r(2), v0 * 0.10 * r(3), -v0],
        radius: PIPE_RADIUS, age: late, life: mix(LIFE_S, this.look.life, hot) * (0.7 + 0.45 * this.random(4)),
        mass: optical * (0.65 + 0.7 * this.random(5)), seed: this.random(6), hot, interval, roll: 0,
      });
    }
  }

  /** The farthest first; returns how many were written. */
  pack(out: Float32Array, eye: Vec3): number {
    const away = (q: Puff) => Math.hypot(q.p[0] - eye[0], q.p[1] - eye[1], q.p[2] - eye[2]);
    const sorted = this.puffs.map((q) => ({ q, d: away(q) })).sort((a, b) => b.d - a.d);
    sorted.forEach(({ q }, i) => {
      // As long as the way to the next puff, but never back past the mouth it came out of. On a rev always round:
      // a long puff draws its cloud long, and many of those are streaks.
      const along = Math.min(0.5 * q.interval, 0.3 * q.age) * (1 - q.hot);
      const age = q.age / q.life;
      out.set([...q.p, q.radius, q.v[0] * along, q.v[1] * along, q.v[2] * along, q.mass * this.left(q), q.seed, age, q.roll, 0], i * PUFF_FLOATS);
    });
    return sorted.length;
  }
}
