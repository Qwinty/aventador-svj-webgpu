// Flames out of the tailpipes: only for the hardest bangs after the pedal is dropped at high revs, with a hot
// exhaust, in CORSA. The bangs are the ones that are heard: the audio engine reports each as a jump of `overrun_flash`.
import type { FrameInput } from '../contracts';

/** `false` takes the flames out completely. */
export const FLAMES = true;

export type FlameDrive = Pick<FrameInput['live'], 'rpm' | 'throttle' | 'exhaustTempK' | 'overrunFlash' | 'driveMode'>;

const CORSA = 2;
/** The least bang that burns, on the scale of `overrun_flash`. */
const HARDEST = 0.915;
const HOT_K = 520;
/** The pedal counts as dropped below this, and the drop as one from high revs above that. */
const CLOSED = 0.15;
const HIGH_RPM = 7300;
/** Unburnt fuel is left for this long after the drop. */
const FUEL_S = 0.9;
/** Most bangs of a volley stay dark: no flame follows another faster than this. */
const APART_S = 0.22;
const SHORTEST_S = 0.045;
const LONGEST_S = 0.115;
/** How far a flame reaches out of the tip, m. */
const REACH = [0.10, 0.19];
/** The flash falls by this factor a second on its own; a value above that is a new bang. */
const FLASH_TAU_S = 0.055;

/** Level 0..1, share of its time gone, reach, and a number that shapes it: for each of the two pipes. */
export const FLAME_FLOATS = 4;

interface Flame { start: number; lasts: number; reach: number; seed: number; sides: readonly [boolean, boolean] }

export class Flames {
  flame: Flame | null = null;
  private time = NaN;
  private lastFlash = 0;
  private lastHigh = -Infinity;
  private lastStart = -Infinity;

  /** Advance to `timeS`. A clock that jumped starts over. */
  update(timeS: number, { rpm, throttle, exhaustTempK, overrunFlash, driveMode }: FlameDrive): void {
    const dt = timeS - this.time;
    this.time = timeS;
    if (!(dt >= 0 && dt < 0.5)) { this.flame = null; this.lastFlash = overrunFlash; this.lastHigh = this.lastStart = -Infinity; return; }
    const bang = overrunFlash > this.lastFlash * Math.exp(-dt / FLASH_TAU_S) + 0.05;
    this.lastFlash = overrunFlash;
    if (rpm > HIGH_RPM && throttle > CLOSED) this.lastHigh = timeS;
    if (this.flame && timeS - this.flame.start >= this.flame.lasts) this.flame = null;
    if (!FLAMES || !bang || overrunFlash < HARDEST || driveMode !== CORSA || exhaustTempK < HOT_K) return;
    if (throttle > CLOSED || timeS - this.lastHigh > FUEL_S) return;
    if (timeS - this.lastStart < APART_S) return;
    this.lastStart = timeS;
    const force = Math.min(1, (overrunFlash - HARDEST) / (0.99 - HARDEST));
    // The bang itself decides which pipe it leaves by: its last digits, and both when it is hard.
    const digits = (overrunFlash * 4096) % 1;
    const both = force > 0.45;
    this.flame = {
      start: timeS, lasts: SHORTEST_S + (LONGEST_S - SHORTEST_S) * force, reach: REACH[0] + (REACH[1] - REACH[0]) * force, seed: digits,
      sides: [both || digits < 0.5, both || digits >= 0.5],
    };
  }

  /** Writes both pipes (left first); returns their levels. */
  pack(out: Float32Array): [number, number] {
    out.fill(0);
    const f = this.flame;
    if (!f) return [0, 0];
    const gone = Math.min(1, (this.time - f.start) / f.lasts);
    const levels = f.sides.map((on, i) => {
      if (!on) return 0;
      // The second pipe never does quite the same.
      const share = f.sides[0] && f.sides[1] && (f.seed < 0.5) === (i === 1) ? 0.62 : 1;
      const level = share * (1 - gone * gone);
      out.set([level, gone, f.reach * (0.6 + 0.4 * share), (f.seed + i * 0.37) % 1], i * FLAME_FLOATS);
      return level;
    });
    return [levels[0], levels[1]];
  }
}
