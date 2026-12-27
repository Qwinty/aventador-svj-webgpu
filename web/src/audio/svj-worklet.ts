// Audio thread: runs the svj-audio wasm engine and publishes its snapshot under the seqlock
// described in svj-core::state. Nothing here allocates after the constructor.
import { ControlField, SHARED_BYTES, SNAPSHOT_WORD, SnapshotField } from '../generated/abi';

export interface WorkletOptions {
  wasm: ArrayBuffer;
  shared: SharedArrayBuffer;
}

// lib.dom does not describe AudioWorkletGlobalScope.
declare const sampleRate: number;
declare function registerProcessor(name: string, processor: new (options: { processorOptions: WorkletOptions }) => object): void;
declare class AudioWorkletProcessor {
  readonly port: MessagePort;
}

interface Exports {
  memory: WebAssembly.Memory;
  svj_audio_new(sampleRate: number): number;
  svj_audio_control(engine: number): number;
  svj_audio_left(engine: number): number;
  svj_audio_right(engine: number): number;
  svj_audio_process(engine: number, frames: number): number;
}

const CONTROL_WORDS = Math.max(...Object.values(ControlField).map((f) => f.at + f.n));
const SNAPSHOT_WORDS = Math.max(...Object.values(SnapshotField).map((f) => f.at + f.n)) - SNAPSHOT_WORD;
const MAX_BLOCK = 128;
/** Time constant of the published load, seconds. */
const LOAD_SMOOTHING_S = 0.5;

/** Chrome's worklet scope may lack `performance`; Date's 1 ms steps average out over many blocks. */
const clock: { now(): number } = typeof performance === 'undefined' ? Date : performance;

class SvjProcessor extends AudioWorkletProcessor {
  private readonly wasm: Exports;
  private readonly engine: number;
  private readonly sharedWords: Uint32Array;
  private readonly sharedFloats: Float32Array;
  private readonly sharedInts: Int32Array;
  private readonly controlIn: Uint32Array;
  private readonly controlOut: Uint32Array;
  private readonly left: Float32Array;
  private readonly right: Float32Array;
  private readonly snapshotOut: Uint32Array;
  private snapshotIn: Uint32Array;
  private load = 0;

  constructor({ processorOptions }: { processorOptions: WorkletOptions }) {
    super();
    const instance = new WebAssembly.Instance(new WebAssembly.Module(processorOptions.wasm));
    this.wasm = instance.exports as unknown as Exports;
    this.engine = this.wasm.svj_audio_new(sampleRate);
    // The engine allocates only in svj_audio_new, so these views stay valid.
    const heap = this.wasm.memory.buffer;
    this.controlOut = new Uint32Array(heap, this.wasm.svj_audio_control(this.engine), CONTROL_WORDS);
    this.left = new Float32Array(heap, this.wasm.svj_audio_left(this.engine), MAX_BLOCK);
    this.right = new Float32Array(heap, this.wasm.svj_audio_right(this.engine), MAX_BLOCK);
    this.snapshotIn = new Uint32Array(heap, this.wasm.svj_audio_process(this.engine, 0), SNAPSHOT_WORDS);
    const { shared } = processorOptions;
    this.sharedWords = new Uint32Array(shared, 0, SHARED_BYTES / 4);
    this.sharedFloats = new Float32Array(shared, 0, SHARED_BYTES / 4);
    this.sharedInts = new Int32Array(shared, 0, SHARED_BYTES / 4);
    this.controlIn = this.sharedWords.subarray(0, CONTROL_WORDS);
    this.snapshotOut = this.sharedWords.subarray(SNAPSHOT_WORD + 1, SNAPSHOT_WORD + SNAPSHOT_WORDS);
    this.snapshotIn = this.snapshotIn.subarray(1);
  }

  process(_inputs: Float32Array[][], outputs: Float32Array[][]): boolean {
    const begun = clock.now();
    const [left, right] = outputs[0];
    const frames = left.length;
    this.controlOut.set(this.controlIn);
    for (let at = 0; at < frames; at += MAX_BLOCK) {
      const n = Math.min(MAX_BLOCK, frames - at);
      this.wasm.svj_audio_process(this.engine, n);
      if (n === MAX_BLOCK) {
        left.set(this.left, at);
        right?.set(this.right, at);
      } else {
        for (let i = 0; i < n; i++) {
          left[at + i] = this.left[i];
          if (right) right[at + i] = this.right[i];
        }
      }
    }

    // Odd while writing.
    Atomics.add(this.sharedInts, SnapshotField.seq.at, 1);
    this.snapshotOut.set(this.snapshotIn);
    this.sharedFloats[SnapshotField.dsp_load.at] = this.load;
    Atomics.add(this.sharedInts, SnapshotField.seq.at, 1);

    const available = (frames / sampleRate) * 1000;
    this.load += ((clock.now() - begun) / available - this.load) * Math.min(1, available / 1000 / LOAD_SMOOTHING_S);
    return true;
  }
}

registerProcessor('svj-engine', SvjProcessor);
