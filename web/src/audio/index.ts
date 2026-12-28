// Loads the synthesizer into an AudioWorklet. The engine itself starts when the interaction layer
// bumps `start_stop_count`, before or after `start()`: a press made while loading is not lost.
import type { AudioEngine, CreateAudio } from '../contracts';
import type { WorkletOptions } from './svj-worklet';
import workletUrl from './svj-worklet?worker&url';

/** Longer than any browser needs that loads the file at all, also while it builds the car: Safari on a phone waits for a tap. */
const FILE_MS = 5000;

/** `new AudioContext` stops the main thread while the browser's audio process starts (up to 2.6 s) and while it looks at
 *  loudspeakers that have been silent for some seconds (half a second). An <audio> that loads a file, which is never played, makes
 *  the browser do both without stopping anything. Resolves when that is under way. If the process is stuck, Chrome gives up after
 *  20 s and nothing avoids that wait, so all this belongs in loading, not in a click. */
function loudspeakersAwake(): Promise<HTMLAudioElement> {
  const file = new Audio();
  const address = URL.createObjectURL(silence());
  file.preload = 'auto';
  return new Promise<void>((resolve) => {
    file.oncanplaythrough = file.onerror = () => resolve();
    setTimeout(resolve, FILE_MS);
    file.src = address;
  }).then(() => {
    URL.revokeObjectURL(address);
    return file;
  });
}

/** A tenth of a second, as a WAV file: 48 kHz, one channel of 16 bits. */
function silence(): Blob {
  const [rate, bytes] = [48_000, 9_600];
  const words = (...values: number[]) => new Uint32Array(values);
  return new Blob(['RIFF', words(36 + bytes), 'WAVEfmt ', words(16, 0x1_0001, rate, rate * 2, 0x10_0002), 'data', words(bytes), new Uint8Array(bytes)], { type: 'audio/wav' });
}

class SvjAudio implements AudioEngine {
  started = false;
  private ready: Promise<AudioContext> | null = null;
  private engine: AudioWorkletNode | null = null;
  /** Somebody waits for the sound. */
  private readonly wanted = Promise.withResolvers<void>();

  constructor(private readonly shared: SharedArrayBuffer) {}

  async prepare(): Promise<void> { await this.build(); }

  async start(): Promise<void> {
    this.wanted.resolve();
    const context = await this.build();
    // The page keeps the permission of its first gesture, so resuming after an await is allowed.
    await context.resume();
    this.started = true;
  }

  async pause(): Promise<void> {
    // The engine runs in the audio thread, so it stops with it, mid-turn.
    if (this.ready) await (await this.ready).suspend();
  }

  /** What is heard, for side branches: nobody may put anything between it and the loudspeakers. */
  async output(): Promise<{ context: AudioContext; node: AudioNode }> {
    const context = await this.build();
    return { context, node: this.engine! };
  }

  private build(): Promise<AudioContext> {
    this.ready ??= this.launch().catch((error: unknown) => {
      // Let the next user gesture try again.
      this.ready = null;
      throw error;
    });
    return this.ready;
  }

  /** Everything up to a suspended context with the synthesizer connected. */
  private async launch(): Promise<AudioContext> {
    const file = await Promise.race([loudspeakersAwake(), this.wanted.promise]);
    // The browser's audio process answers in turn, so this waits for it to start and to have looked at the loudspeakers, too.
    await navigator.mediaDevices?.enumerateDevices().catch(() => []);
    const context = new AudioContext({ sampleRate: 48_000, latencyHint: 'interactive' });
    file?.removeAttribute('src');
    try {
      const response = await fetch('/wasm/svj_audio.wasm');
      if (!response.ok) throw new Error(`svj_audio.wasm: HTTP ${response.status}`);
      const [wasm] = await Promise.all([response.arrayBuffer(), context.audioWorklet.addModule(workletUrl)]);
      const processorOptions: WorkletOptions = { wasm, shared: this.shared };
      const node = new AudioWorkletNode(context, 'svj-engine', {
        numberOfInputs: 0,
        outputChannelCount: [2],
        processorOptions,
      });
      node.onprocessorerror = () => console.error('svj-engine worklet stopped after an error');
      node.connect(context.destination);
      this.engine = node;
      return context;
    } catch (error) {
      await context.close();
      throw error;
    }
  }
}

export const createAudio: CreateAudio = (shared) => new SvjAudio(shared);
/** Of an engine that `createAudio` has made. */
export const outputOf = (audio: AudioEngine) => (audio as SvjAudio).output();
