// What the panel reads out of the states of the engine: which cylinders burn, and whether the limiter holds the fuel back. The engine says
// neither by itself. No DOM here: telemetry.test.js runs it against the real engine model.
import { FUEL_CUT_RPM } from '../generated/abi';
import { ENGINE } from '../interaction/driver';
import type { TapeReader } from './tape';

/** `crank::FIRING_ORDER` of svj-core; a test compares them. */
export const FIRING_ORDER: readonly number[] = [1, 12, 4, 9, 2, 11, 6, 7, 3, 10, 5, 8];
/** Two turns of the crank. */
export const CYCLE = 4 * Math.PI;
/** Crank angle at which each cylinder (0-based) fires. */
export const FIRES_AT = FIRING_ORDER.map((_, i) => FIRING_ORDER.indexOf(i + 1) * (CYCLE / 12));

/** Those of `crank`, too. */
export const COMPRESSION_RATIO = 11.8;
export const ROD_LENGTH = 0.1375;
export const STROKE = 0.0764;
const ROD = ROD_LENGTH / (STROKE / 2);
/** `crank::cylinder_volume` in strokes, `phase` radians after the top. */
const volume = (phase: number) => 1 / (COMPRESSION_RATIO - 1) + (1 + ROD - Math.cos(phase) - Math.sqrt(ROD * ROD - Math.sin(phase) ** 2)) / 2;

const DEGREE = Math.PI / 180;
/** Both valves shut and the spark still ahead. */
const SQUEEZED = [-112 * DEGREE, -42 * DEGREE] as const;
/** The exhaust valve opens at 120. At the highest revs a block lasts 139 degrees, so one that falls into the window above is mostly followed
 *  by one before this. */
const OPENS = 118 * DEGREE;
/** From here on even a late spark would have shown. */
const LATE = 50 * DEGREE;
/** p V^K stays the same while gas is only squeezed and let out again: at most 1.02 times on the overrun. At idle, where little burns, it is
 *  at least 1.2 times after `LATE`, at full load 2 to 5 times. */
const K = 1.3;
const BURN_GAIN = 1.12;

/** The limiter is judged by the charges of this last time, seconds: two turns at full revs. */
const JUDGED_S = 0.028;
/** The foot is down. */
const PEDAL = 0.03;
/** The lamp stays on between two cuts, which come every 0.14 s, and while the revs climb again after one of the rare deep falls. */
const HOLD_S = 0.3;

export class EngineWatch {
  /** Each cylinder: whether its last charge burnt. */
  readonly burnt = new Uint8Array(12);
  /** Each cylinder: whether what the last record shows is fire, not just squeezed gas. */
  readonly fire = new Uint8Array(12);
  /** The limiter holds the fuel back right now. */
  cut = false;
  private readonly squeezed = new Float32Array(12);
  private readonly judgedAt = new Float64Array(12).fill(-1);
  private reached = false;
  private lastCut = -Infinity;
  private time = 0;
  private isPressed = false;

  /** Held by the limiter, the short moments between two cuts included. */
  get limiter(): boolean { return this.isPressed && this.time - this.lastCut < HOLD_S; }
  /** How many of the twelve. */
  get burning(): number {
    let sum = 0;
    for (let i = 0; i < 12; i++) sum += this.burnt[i];
    return sum;
  }

  /** One record of the tape. `pedal`: where the foot is. */
  take(state: TapeReader, pedal: number): void {
    this.time = state.value('time');
    const theta = state.value('crank_theta');
    for (let i = 0; i < 12; i++) {
      let phase = theta - FIRES_AT[i];
      if (phase > CYCLE / 2) phase -= CYCLE;
      else if (phase < -CYCLE / 2) phase += CYCLE;
      if (phase > SQUEEZED[0] && phase < SQUEEZED[1]) this.squeezed[i] = state.value('cylinder_pressure', i) * volume(phase) ** K;
      else if (phase > OPENS) this.squeezed[i] = 0;
      this.fire[i] = 0;
      if (this.squeezed[i] === 0 || phase < SQUEEZED[1]) continue;
      const burns = state.value('cylinder_pressure', i) * volume(phase) ** K > BURN_GAIN * this.squeezed[i];
      this.fire[i] = Number(burns);
      if (!burns && phase < LATE) continue;
      this.burnt[i] = this.fire[i];
      this.judgedAt[i] = this.time;
    }
    // A crank that stands burns nothing.
    if (state.engineState === ENGINE.off) this.burnt.fill(0);
    this.watchLimiter(state, pedal);
  }

  /** The limiter cuts the fuel at `FUEL_CUT_RPM`. So: the revs were there, the foot is down, no gear is changing, and what the cylinders
   *  have taken in since does not burn. */
  private watchLimiter(state: TapeReader, pedal: number): void {
    this.isPressed = pedal > PEDAL && state.engineState === ENGINE.running;
    if (!this.isPressed || state.value('shift_progress') < 1) {
      this.reached = this.cut = false;
      return;
    }
    if (state.value('rpm') >= FUEL_CUT_RPM) this.reached = true;
    let judged = 0;
    let burnt = 0;
    for (let i = 0; i < 12; i++) {
      if (this.time - this.judgedAt[i] > JUDGED_S) continue;
      judged++;
      burnt += this.burnt[i];
    }
    // Single charges burn late even then: they are the pops.
    const fires = burnt * 3 > judged;
    if (this.cut && fires) this.reached = false;
    this.cut = this.reached && judged > 2 && !fires;
    if (this.cut) this.lastCut = this.time;
  }
}
