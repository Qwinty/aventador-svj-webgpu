// Audio thread, only while the panel is open: puts each block on the tape. It has no output, so the way to the loudspeakers goes on without it.
import { SNAPSHOT_WORD } from '../generated/abi';
import { STATE_WORDS, TapeWriter } from './tape';

export interface TapOptions { shared: SharedArrayBuffer; tape: SharedArrayBuffer }

// lib.dom does not describe AudioWorkletGlobalScope.
declare function registerProcessor(name: string, processor: new (options: { processorOptions: TapOptions }) => object): void;
declare class AudioWorkletProcessor { readonly port: MessagePort }

const OFF = 0;

class TapProcessor extends AudioWorkletProcessor {
  private readonly state: Uint32Array;
  private readonly tape: TapeWriter;
  private isOpen = true;
  private wasOff = true;

  constructor({ processorOptions: { shared, tape } }: { processorOptions: TapOptions }) {
    super();
    // The engine writes this in the same thread and before us, for its sound comes in here: never half a snapshot.
    this.state = new Uint32Array(shared, SNAPSHOT_WORD * 4, STATE_WORDS);
    this.tape = new TapeWriter(tape);
    this.port.onmessage = () => { this.isOpen = false; };
  }

  process([input]: Float32Array[][]): boolean {
    this.tape.write(this.state, input[0], input[1]);
    // The panel rests while the engine does.
    const isOff = this.state[1] === OFF;
    if (this.wasOff && !isOff) this.port.postMessage('on');
    this.wasOff = isOff;
    return this.isOpen;
  }
}

registerProcessor('svj-tap', TapProcessor);
