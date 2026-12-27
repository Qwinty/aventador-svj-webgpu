// Loads the synthesizer into an AudioWorklet. The engine itself starts when the interaction layer
// bumps `start_stop_count`, before or after `start()`: a press made while loading is not lost.
import type { AudioEngine, CreateAudio } from '../contracts';
import type { WorkletOptions } from './svj-worklet';
import workletUrl from './svj-worklet?worker&url';

class SvjAudio implements AudioEngine {
  started = false;
  private ready: Promise<AudioContext> | null = null;
  private engine: AudioWorkletNode | null = null;

  constructor(private readonly shared: SharedArrayBuffer) {}

  async prepare(): Promise<void> { await this.build(); }

  async start(): Promise<void> {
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
    // `new AudioContext` stops the main thread until the browser's audio process answers. On a cold start that is up to
    // 2.6 s; listing the devices first starts that process without stopping anything and leaves under 0.1 s. If the
    // process is stuck, Chrome gives up after 20 s and nothing avoids that wait, so it belongs in loading, not in a click.
    await navigator.mediaDevices?.enumerateDevices().catch(() => []);
    const context = new AudioContext({ sampleRate: 48_000, latencyHint: 'interactive' });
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
