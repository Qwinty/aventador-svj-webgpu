// The sound of the engine as a scope and as a spectrum. No DOM here.
import { BLOCK, type TapeReader } from './tape';
import { CYCLE } from './engine';

const RATE = 48_000;
/** What the scope shows, seconds: 3 firings at idle, 34 at full revs. */
export const SWEEP_S = 0.04;
export const SWEEP = SWEEP_S * RATE;
/** Without a turn of the crank for this long it runs free. */
const FREE = 0.3 * RATE;
/** Powers of two, both. The ring holds a sweep that began `FREE` ago. */
const RING = 16_384;
const TRIGGERS = 8;

/** Begins each sweep in the moment cylinder 1 fires. Turn for turn the pipes ring the same way, so the picture stands. */
export class Scope {
  private readonly ring = new Float32Array(RING);
  /** Samples so far. */
  private head = 0;
  private readonly triggers = new Float64Array(TRIGGERS).fill(-1);
  private count = 0;
  private theta = 0;
  /** Largest swing of the last block. */
  peak = 0;

  take(state: TapeReader): void {
    let peak = 0;
    for (let i = 0; i < BLOCK; i++) {
      const v = state.sample(i);
      this.ring[(this.head + i) & (RING - 1)] = v;
      peak = Math.max(peak, Math.abs(v));
    }
    this.peak = peak;
    const theta = state.value('crank_theta');
    // It only turns forwards, so a smaller angle is a new cycle. `theta` is that at the end of the block.
    if (theta < this.theta - CYCLE / 4) {
      this.triggers[this.count++ & (TRIGGERS - 1)] = this.head + Math.round((BLOCK * (CYCLE - this.theta)) / (theta + CYCLE - this.theta));
    }
    this.theta = theta;
    this.head += BLOCK;
  }

  /** Where the newest whole sweep begins. */
  begin(): number {
    const latest = this.head - SWEEP;
    for (let k = 1; k <= Math.min(TRIGGERS, this.count); k++) {
      const at = this.triggers[(this.count - k) & (TRIGGERS - 1)];
      if (at <= latest) return latest - at < FREE ? at : latest;
    }
    return latest;
  }
  sample(at: number): number { return at < 0 ? 0 : this.ring[at & (RING - 1)]; }
}

/** The ends of the axis, Hz. */
export const LOWEST = 30;
export const HIGHEST = 12_000;
/** Where a frequency lies on it, 0 .. 1. */
export const placeOf = (hz: number) => Math.log(hz / LOWEST) / Math.log(HIGHEST / LOWEST);
const hzAt = (place: number) => LOWEST * (HIGHEST / LOWEST) ** place;

/** Six cylinders fire in each turn of the crank. */
export const firingHz = (rpm: number) => (rpm / 60) * 6;
/** What stands out in the sound of a twelve: half the firing order (one bank), itself, and twice that. */
export const MARKS: readonly { times: number; label: string }[] = [{ times: 0.5, label: '0.5×' }, { times: 1, label: '1×' }, { times: 2, label: '2×' }];

/** Where a mark stands on the axis, or null: while the starter turns, half the order is below it. */
export function markAt(rpm: number, times: number): number | null {
  const place = placeOf(firingHz(rpm) * times);
  return place < 0 || place > 1 ? null : place;
}

/** 171 ms: tells the orders of the idle apart, 42 Hz from each other, and still follows a blip. */
export const FFT = 8192;

/** Which bins of the transform each column of the picture shows. */
export function columnsOf(width: number, rate: number): Float32Array {
  // The edges of the columns, in bins.
  return Float32Array.from({ length: width + 1 }, (_, i) => (hzAt((i - 0.5) / (width - 1)) * FFT) / rate);
}

/** Level of a column, dB: the loudest bin in it, or between two bins where it is narrower than one. */
export function levelAt(levels: Float32Array, columns: Float32Array, i: number): number {
  const [from, to] = [columns[i], columns[i + 1]];
  const first = Math.ceil(from);
  if (first >= to) {
    const middle = (from + to) / 2;
    const bin = Math.floor(middle);
    return levels[bin] + (levels[bin + 1] - levels[bin]) * (middle - bin);
  }
  let level = -Infinity;
  for (let bin = first; bin < to; bin++) if (levels[bin] > level) level = levels[bin];
  return level;
}
