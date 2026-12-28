/** The longest shaders go first, in this order: the picture waits for the last one. */
const LONGEST = ['shade', 'reflected car', 'shade paint', 'glass', 'path trace'];
/** What the first picture does without: path tracing and the fade to it, looking inside, the body leaving, overlays, picking and the comparison without culling. */
const LATER = new Set(['path trace', 'resolve accumulator', 'a-trous', 'lay over picture', 'lay over history', 'lay casings', 'nearest casing', 'outline mask', 'airflow', 'pick', 'visibility', 'mirror visibility', 'dissolving', 'dissolving mirror']);

/** Pipelines that are not waited for: null until they are compiled. */
export class Later<T> {
  value: T | null = null;
  readonly ready: Promise<void>;
  constructor(pipelines: Promise<T>) {
    this.ready = pipelines.then((value) => { this.value = value; });
  }
}

/** Lets a device compile only so many pipelines at once. All 33 together take every processor thread, and then the page
 * and the browser's sound process stand still for up to 2.5 s; with four threads left over loading takes no longer.
 * Those in LATER wait until the returned function is called. `compiled` hears the label of each one that is done. */
export function compileInTurns(device: GPUDevice, compiled: (label: string) => void = () => {}, atOnce = Math.max(2, navigator.hardwareConcurrency - 4)): () => void {
  type Turn = { rank: number; compile: () => Promise<void> };
  const waiting: Turn[] = [];
  const later: Turn[] = [];
  let first = true;
  let running = 0;
  const next = () => {
    while (running < atOnce && waiting.length > 0) {
      running++;
      const turn = waiting.reduce((a, b) => (b.rank < a.rank ? b : a));
      waiting.splice(waiting.indexOf(turn), 1);
      void turn.compile().finally(() => { running--; next(); });
    }
  };
  const inTurn = <D extends GPUObjectDescriptorBase, P>(create: (descriptor: D) => Promise<P>) => (descriptor: D) => new Promise<P>((resolve, reject) => {
    const label = descriptor.label ?? '';
    const rank = LONGEST.includes(label) ? LONGEST.indexOf(label) : LONGEST.length;
    (first && LATER.has(label) ? later : waiting).push({ rank, compile: () => create.call(device, descriptor).then((made) => { compiled(label); resolve(made); }, reject) });
    // Pipelines asked for in the same breath are sorted before the first one starts.
    queueMicrotask(next);
  });
  device.createComputePipelineAsync = inTurn(device.createComputePipelineAsync);
  device.createRenderPipelineAsync = inTurn(device.createRenderPipelineAsync);
  return () => {
    first = false;
    waiting.push(...later.splice(0));
    next();
  };
}
