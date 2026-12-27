// Typed access to the SharedArrayBuffer defined by svj-core::state.
import { ControlField, SHARED_BYTES, SNAPSHOT_WORD, SnapshotField } from './generated/abi';

type Field = { readonly at: number; readonly t: string; readonly n: number };

export class SharedState {
  readonly buffer = new SharedArrayBuffer(SHARED_BYTES);
  private readonly f32 = new Float32Array(this.buffer);
  private readonly u32 = new Uint32Array(this.buffer);
  private readonly i32 = new Int32Array(this.buffer);
  /** Last consistent copy of the whole buffer, refreshed by `refresh`. */
  private readonly copy = new Uint32Array(SHARED_BYTES / 4);
  private readonly copyF32 = new Float32Array(this.copy.buffer);
  private readonly copyI32 = new Int32Array(this.copy.buffer);

  constructor() {
    this.setControl('master_volume', 0.8);
    this.setControl('room_amount', 1);
  }

  setControl(name: keyof typeof ControlField, value: number, index = 0): void {
    const f: Field = ControlField[name];
    (f.t === 'f32' ? this.f32 : this.u32)[f.at + index] = value;
  }

  getControl(name: keyof typeof ControlField, index = 0): number {
    const f: Field = ControlField[name];
    return (f.t === 'f32' ? this.f32 : this.u32)[f.at + index];
  }

  /** Counter fields signal events: one increment per press. */
  bumpControl(name: 'shift_up_count' | 'shift_down_count' | 'start_stop_count'): void {
    Atomics.add(this.u32, ControlField[name].at, 1);
  }

  /** Copy the buffer once per frame; the snapshot half is seqlock-consistent. */
  refresh(): Uint32Array<ArrayBuffer> {
    const seqAt = SnapshotField.seq.at;
    for (let attempt = 0; attempt < 8; attempt++) {
      const before = Atomics.load(this.i32, seqAt);
      if (before & 1) continue;
      this.copy.set(this.u32);
      if (Atomics.load(this.i32, seqAt) === before) return this.copy;
    }
    // The writer kept winning; keep the previous snapshot and take fresh controls.
    this.copy.set(this.u32.subarray(0, SNAPSHOT_WORD));
    return this.copy;
  }

  /** Stands in for the audio thread in captures: a whole snapshot as 32-bit words. */
  setSnapshot(words: ArrayLike<number>): void { this.u32.set(words, SNAPSHOT_WORD); }

  /** The whole state of a recorded frame. */
  setWords(control: ArrayLike<number>, snapshot: ArrayLike<number>): void {
    this.u32.set(control, 0);
    this.setSnapshot(snapshot);
  }

  /** Read from the last `refresh`. */
  snapshot(name: keyof typeof SnapshotField, index = 0): number {
    const f: Field = SnapshotField[name];
    return (f.t === 'f32' ? this.copyF32 : f.t === 'i32' ? this.copyI32 : this.copy)[f.at + index];
  }
}
