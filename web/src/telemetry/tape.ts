// What the audio thread hands to the panel: after every block of 128 samples the whole state of the engine and the sound of that block.
// One picture has 3 to 8 of them, so nothing between two pictures is lost: a cylinder burns for 1 ms at full revs. Shared by both threads.
import { SNAPSHOT_WORD, SnapshotField } from '../generated/abi';

export const BLOCK = 128;
export const STATE_WORDS = Math.max(...Object.values(SnapshotField).map((f) => f.at + f.n)) - SNAPSHOT_WORD;
const RECORD_WORDS = STATE_WORDS + BLOCK;
/** A power of two. 0.34 s: a slower page loses what is older. */
const RECORDS = 128;
/** The writer is never this close behind the oldest record that is still read. */
const SAFE = 8;

export const createTape = () => new SharedArrayBuffer((1 + RECORDS * RECORD_WORDS) * 4);

/** The first word counts what has been written; the rest are the records in a ring. */
class Tape {
  readonly count: Int32Array;
  readonly floats: Float32Array;
  readonly words: Uint32Array;
  constructor(tape: SharedArrayBuffer) {
    this.count = new Int32Array(tape, 0, 1);
    this.floats = new Float32Array(tape, 4);
    this.words = new Uint32Array(tape, 4);
  }
  at(record: number): number { return (record & (RECORDS - 1)) * RECORD_WORDS; }
}

export class TapeWriter {
  private readonly tape: Tape;
  constructor(tape: SharedArrayBuffer) { this.tape = new Tape(tape); }

  /** `state`: the words of `AudioStateSnapshot`. Silence where there is no sound. */
  write(state: Uint32Array, left?: Float32Array, right = left): void {
    const { count, floats, words } = this.tape;
    const at = this.tape.at(count[0]);
    words.set(state, at);
    const sound = at + STATE_WORDS;
    for (let i = 0; i < BLOCK; i++) floats[sound + i] = left && right ? (left[i] + right[i]) / 2 : 0;
    Atomics.store(count, 0, (count[0] + 1) | 0);
  }
}

export type StateName = Exclude<keyof typeof SnapshotField, 'gear' | 'engine_state' | 'seq'>;

export class TapeReader {
  private readonly tape: Tape;
  private read: number;
  private at = 0;
  constructor(tape: SharedArrayBuffer) {
    this.tape = new Tape(tape);
    this.read = Atomics.load(this.tape.count, 0);
  }

  /** Steps to the next record; false when all are read. */
  next(): boolean {
    const written = Atomics.load(this.tape.count, 0);
    if (written === this.read) return false;
    // After a pause only what is left in the ring.
    if (written - this.read > RECORDS - SAFE) this.read = written - (RECORDS - SAFE);
    this.at = this.tape.at(this.read);
    this.read = (this.read + 1) | 0;
    return true;
  }

  value(name: StateName, index = 0): number { return this.tape.floats[this.at + SnapshotField[name].at - SNAPSHOT_WORD + index]; }
  /** -1 reverse, 0 neutral, 1 to 7. */
  get gear(): number { return this.tape.words[this.at + SnapshotField.gear.at - SNAPSHOT_WORD] | 0; }
  get engineState(): number { return this.tape.words[this.at + SnapshotField.engine_state.at - SNAPSHOT_WORD]; }
  sample(i: number): number { return this.tape.floats[this.at + STATE_WORDS + i]; }
}
