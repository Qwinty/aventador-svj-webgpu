// The car for the small renderer, piece by piece: every part comes as soon as it stands, coarse at first where that is quicker.
import { MaterialId, PartId } from '../generated/abi';
import { openCache } from '../geometry/cache';
import { isMechanics, TUB } from './mechanics';
import type { Built, BuildJob, KeepJob, KeptJob, Piece, SmallGroup, Thinned, ThinJob } from './worker';
import { handfuls, SMALL_FOLDER, type SmallFile } from './store';
import type { SmallMesh } from './thin';
import workerUrl from './worker?worker&url';

/** How far a triangle may lie off the real surface, in metres: for the car, and for its picture in the floor. */
const FINE = 0.0008;
const COARSE = 0.004;
/** For the car's lamps: light guides a few millimetres thick, close to dark walls. */
const LAMPS = 0.0002;
const LAMP_PARTS = new Set<number>([PartId.LampStatic, PartId.TailLamps]);
/** As round as those: the two exhaust tips, in the middle of the car from behind. */
const isTip = ({ group, part }: Piece) => group === 'body' && part === PartId.ExhaustStatic;
/** Of the panes: they are nearly flat, and a kink in what they mirror shows. */
const PANES = 0.00015;
/** Of raised letters and badges: some stand out by half a millimetre. */
const LETTERS = 0.0001;
/** For the cabin behind the panes, and for the one seen through an open door. */
const CABIN = 0.006;
const INSIDE = 0.0008;
/** Of the steering wheel and the small controls, right before the eye, and of the carbon floor, which was missing beside the
 * mats. */
const CLOSE = 0.0004;
const DELICATE = new Set<number>([MaterialId.switch_gloss, MaterialId.satin_grey_plastic, MaterialId.start_cover_red, MaterialId.monocoque_carbon_matte]);
/** Of what is printed there, and of the orange stripes on the seats; of the seams. */
const PRINT = 0.0002;
const SEAMS = 0.0006;
const PRINTED = new Set<number>([MaterialId.leather_accent, MaterialId.backlit_legend, MaterialId.mode_legend, MaterialId.legend_green, MaterialId.start_button_lit, MaterialId.badge_gold, MaterialId.badge_black_enamel, MaterialId.caliper_logo, MaterialId.plaque_silver, MaterialId.plaque_ink]);
/** Of the mechanics: nobody comes as close to them. */
const MECHANICS = 0.001;
/** Of what is in them: teeth of gears, right behind the glass. Only computers draw it. */
const INTERNALS = 0.0006;
/** Edges of the tub are no longer than this. */
const WALLS = 0.12;
/** The wheels first: they are the quickest thing worth looking at. The body takes two workers by itself. */
const FIRST: readonly SmallGroup[] = ['wheels', 'body', 'brakes'];
/** Built when those are: never more memory than they need. */
const LAST: SmallGroup = 'cockpit';
const MECHANICS_LAST = 3;
/** Builders and thinners together leave the page and the system a processor each. */
const thinners = () => Math.min(4, Math.max(1, navigator.hardwareConcurrency - 4));

export interface Arrived extends Omit<Piece, 'welded' | 'uncut'> {
  /** The fine one is still to come. */
  early: boolean;
  /** Missing from an early piece and from `cockpit`. Null: nothing of it is large enough to be seen. */
  fine: SmallMesh | null;
  /** Missing from `inside`. */
  coarse: SmallMesh | null;
}

/** In metres: for the coarse mesh, then for the fine one. */
function errorsFor(piece: Piece): number[] {
  const { group, kind, part } = piece;
  if (group === 'inside') {
    const material = Number(kind.split(' ')[1]);
    return [PRINTED.has(material) ? PRINT : material === MaterialId.stitch_accent ? SEAMS : part === PartId.SteeringWheel || DELICATE.has(material) ? CLOSE : INSIDE];
  }
  if (group === LAST) return [CABIN];
  return [COARSE, kind === 'glass' ? PANES : kind === 'letters' ? LETTERS : LAMP_PARTS.has(part) || isTip(piece) ? LAMPS : isMechanics(group) ? MECHANICS : group === 'internals' ? INTERNALS : FINE];
}

/** Milliseconds between two messages: the page draws there. */
const BETWEEN_MS = 16;
/** One question to a worker of its own, in one or several messages. */
function ask<T>(...jobs: (KeptJob | KeepJob)[]): Promise<T> {
  const worker = new Worker(workerUrl, { type: 'module', name: 'store' });
  return new Promise<T>((resolve, reject) => {
    worker.onmessage = ({ data }: MessageEvent<T>) => resolve(data);
    worker.onerror = (e) => reject(new Error(`store of the small car: ${e.message}`));
    const next = () => {
      const job = jobs.shift();
      if (!job) return;
      worker.postMessage(job);
      setTimeout(next, BETWEEN_MS);
    };
    next();
  }).finally(() => worker.terminate());
}

/** Hears of every piece as it comes. */
type Listener = (piece: Arrived) => void;
/** What a loading screen gets long before the parts themselves: panels and nose, under the names they will come by. */
export interface Sketched extends Pick<Piece, 'group' | 'part' | 'kind' | 'stage'> { mesh: SmallMesh }

/** Resolves when the whole car has been handed over; `closed` is called when all but the mechanics have. `wasm`: the bytes of the module, to keep the car in the browser
 * and to take what an earlier visit kept; null: neither. */
export async function buildSmallCar(module: Promise<WebAssembly.Module>, wasm: Promise<ArrayBuffer> | null, listener: Listener, closed: () => void, sketched?: (sketches: readonly Sketched[]) => void): Promise<void> {
  const folder = await folderFor(wasm);
  const kept = await keptIn(folder, 'car');
  if (kept) {
    kept.forEach(listener);
    closed();
    return;
  }
  const car: Arrived[] = [];
  await build(module, (piece) => {
    if (!piece.early) car.push(piece);
    listener(piece);
  }, closed, sketched);
  keep(folder, 'car', car);
}

const folderFor = async (wasm: Promise<ArrayBuffer> | null) => (wasm && !import.meta.env.DEV ? openCache(await wasm, workerUrl, SMALL_FOLDER) : null);
/** The page works without the store. */
const keptIn = async (folder: FileSystemDirectoryHandle | null, file: SmallFile) => folder && ask<Arrived[] | null>({ kept: folder, file }).catch(() => null);
function keep(folder: FileSystemDirectoryHandle | null, file: SmallFile, pieces: readonly Arrived[]): void {
  if (folder) void ask(...handfuls(pieces).map((some, i, { length }) => ({ keep: folder, file, car: some, isLast: i === length - 1 }))).catch((error: unknown) => console.warn(error));
}

/** What shows only when one looks inside: crank train, valves, gears. Nobody waits for it before they ask. */
export async function buildInternals(module: Promise<WebAssembly.Module>, wasm: Promise<ArrayBuffer> | null): Promise<Arrived[]> {
  const folder = await folderFor(wasm);
  const kept = await keptIn(folder, 'internals');
  if (kept) return kept;
  const workers: Worker[] = [];
  const failed = Promise.withResolvers<never>();
  const startWorker = (name: string) => {
    const worker = new Worker(workerUrl, { type: 'module', name });
    worker.onerror = (e) => failed.reject(new Error(`inside of the small car, ${name}: ${e.message}`));
    workers.push(worker);
    return worker;
  };
  const waiting: Piece[] = [];
  const internals: Arrived[] = [];
  const work = async () => {
    const compiled = await module;
    await Promise.all((['internals', 'filters'] as const).map((build) => new Promise<void>((resolve) => {
      const builder = startWorker(build);
      builder.onmessage = ({ data }: MessageEvent<Piece | 'done'>) => { if (data === 'done') resolve(); else waiting.push(data); };
      builder.postMessage({ module: compiled, build } satisfies BuildJob);
    })));
    // The largest first, so that none is left over at the end.
    waiting.sort((a, b) => b.welded.indices.length - a.welded.indices.length);
    await Promise.all(Array.from({ length: thinners() }, async (_, i) => {
      const worker = startWorker(`thinner of the inside ${i}`);
      for (let piece = waiting.shift(); piece; piece = waiting.shift()) {
        const { welded, uncut: _uncut, ...about } = piece;
        const { meshes } = await new Promise<Thinned>((resolve) => {
          worker.onmessage = ({ data }: MessageEvent<Thinned>) => resolve(data);
          worker.postMessage({ welded, errors: errorsFor(piece!) } satisfies ThinJob, Object.values(welded).map((a) => a.buffer));
        });
        internals.push({ ...about, early: false, coarse: meshes[0], fine: meshes[1] ?? null });
      }
    }));
  };
  try {
    await Promise.race([work(), failed.promise]);
  } finally {
    workers.forEach((w) => w.terminate());
  }
  keep(folder, 'internals', internals);
  return internals;
}

function build(module: Promise<WebAssembly.Module>, listener: Listener, closed: () => void, sketched?: (sketches: readonly Sketched[]) => void): Promise<void> {
  return new Promise((resolve, reject) => {
    const startWorker = (name: string) => {
      const worker = new Worker(workerUrl, { type: 'module', name });
      worker.onerror = (e) => { stop(); reject(new Error(`small car, ${name}: ${e.message}`)); };
      return worker;
    };
    /** `coarse`: what a first round has made of the piece. */
    interface Waiting { piece: Piece; coarse?: SmallMesh | null }
    const waiting: Waiting[] = [];
    const idle = Array.from({ length: thinners() }, (_, i) => startWorker(`thinner ${i}`));
    const all = [...idle];
    const stop = () => all.forEach((w) => w.terminate());
    /** Builders at work or still to begin; one that hands stages to another adds that. */
    let building = FIRST.length + 2;
    /** The ranks of what is being thinned. */
    const thinning: number[] = [];
    /** All but the mechanics has been handed over. */
    let isClosed = false;
    /** Thinned in two rounds, to be there sooner. Panes are quick, and coarse ones mirror crookedly. */
    const twice = ({ group, kind }: Piece) => group === 'body' && kind !== 'glass';
    // The whole cabin late, and last of all the mechanics.
    const rank = ({ piece, coarse }: Waiting) => (isMechanics(piece.group) ? MECHANICS_LAST : piece.group === 'inside' ? 2 : coarse !== undefined ? 1 : 0);

    const next = () => {
      while (idle.length > 0 && waiting.length > 0) {
        // Then the largest, so that none is left over at the end.
        waiting.sort((a, b) => rank(a) - rank(b) || b.piece.welded.indices.length - a.piece.welded.indices.length);
        const turn = waiting.shift()!;
        const { piece, coarse } = turn;
        const own = rank(turn);
        const [first, ...more] = errorsFor(piece);
        const errors = !twice(piece) ? [first, ...more] : coarse === undefined ? [first] : more;
        const { welded, uncut, ...about } = piece;
        const worker = idle.pop()!;
        thinning.push(own);
        worker.onmessage = ({ data: { meshes, welded: back } }: MessageEvent<Thinned>) => {
          thinning.splice(thinning.indexOf(own), 1);
          idle.push(worker);
          if (piece.group === 'inside') {
            listener({ ...about, early: false, coarse: null, fine: meshes[0] });
          } else if (twice(piece) && coarse === undefined) {
            listener({ ...about, early: true, coarse: meshes[0], fine: null });
            if (!uncut) waiting.push({ piece: { ...about, uncut, welded: back }, coarse: meshes[0] });
          } else if (twice(piece)) {
            listener({ ...about, early: false, coarse: coarse ?? null, fine: meshes[0] });
          } else {
            listener({ ...about, early: false, coarse: meshes[0], fine: meshes[1] ?? null });
          }
          next();
        };
        worker.postMessage({ welded, errors, ...(TUB.has(piece.part) && { longest: WALLS }) } satisfies ThinJob, Object.values(welded).map((a) => a.buffer));
      }
      if (!isClosed && building <= 1 && ![...thinning, ...waiting.map(rank)].some((r) => r < MECHANICS_LAST)) {
        isClosed = true;
        closed();
      }
      if (building + thinning.length + waiting.length === 0) {
        stop();
        resolve();
      }
    };

    const begin = (build: BuildJob['build'], on?: BuildJob['on']) => {
      const worker = startWorker(on ? `${build}, stage ${on.stages.join()}` : build);
      all.push(worker);
      if (on) building++;
      worker.onmessage = ({ data }: MessageEvent<Built>) => {
        if (data !== 'done' && 'sketch' in data) return sketched!(data.sketch);
        if (build === 'sketch') {
          if (data === 'done') FIRST.filter((after) => after !== 'body').forEach((after) => begin(after));
          return;
        }
        if (data === 'done') {
          building--;
          if (building === 2 && build !== LAST) begin(LAST);
          else if (build === LAST) begin('mechanics');
        } else if ('also' in data) {
          begin(build, data.also);
        } else {
          waiting.push({ piece: data });
        }
        next();
      };
      const job = { build, ...(on && { on }) };
      module.then((m) => worker.postMessage({ module: m, ...job } satisfies BuildJob, on ? [on.mesh.vertices.buffer, on.mesh.indices.buffer] : []), reject);
    };
    // Three at once make the first of them late, and the sketch is a matter of a moment.
    (sketched ? ['body', 'sketch'] as const : FIRST).forEach((build) => begin(build));
  });
}
