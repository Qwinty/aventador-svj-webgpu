// The workers of the small renderer. Some build a group of the car and send each of its parts, welded; the others thin what
// they are given. Which does what, and in which order, is decided in geometry.ts.
import { BuildGroup, MaterialId, XRAY_ROLE } from '../generated/abi';
import { buildStage, readMesh, SIDES, writeMesh, type Mesh } from '../geometry/body';
import { start, type Wasm } from '../geometry/wasm';
import { XRAY_ONLY } from '../gpu/join';
import { GLASS_MATERIALS } from '../gpu/prepare';
import type { Arrived, Sketched } from './geometry';
import { MECHANICS, SKINS, type Mechanics } from './mechanics';
import { TO_CHECK, turnOutward } from './outward';
import { readCar, writeCar, type SmallFile } from './store';
import { divided, thin, thinningReady, unthinned, weld, type SmallMesh, type Welded } from './thin';
import { sharpTread } from './tread';

/** `internals`: only for who looks inside. */
export type SmallGroup = 'wheels' | 'brakes' | 'body' | 'cockpit' | 'internals' | Mechanics;
/** `on`: only these stages of the body, on what is there already. */
export interface BuildJob { module: WebAssembly.Module; build: SmallGroup | 'mechanics' | 'filters' | 'sketch'; on?: { mesh: Mesh; stages: readonly number[] } }
/** `errors` in metres, and `longest`, what no edge may exceed; the answer has a mesh for each error, and `welded` back. */
export interface ThinJob { welded: Welded; errors: number[]; longest?: number }

/** Asks for what an earlier visit has kept in this file; the answer is null when there is none. */
export interface KeptJob { kept: FileSystemDirectoryHandle; file: SmallFile }
/** Keeps it for the next one. It comes in handfuls: to copy all of it at once stopped the page for a tenth of a second. */
export interface KeepJob { keep: FileSystemDirectoryHandle; file: SmallFile; car: Arrived[]; isLast: boolean }

/** Thinned apart from the rest of a part, because each stands less error than that. */
const KINDS = ['solid', 'glass', 'letters'] as const;
/** The whole cabin is cut by material instead: more workers get something to do. */
export type Kind = (typeof KINDS)[number] | `material ${number}`;

/** All of one kind in one part of the car. */
export interface Piece {
  /** Wheels and brakes have parts in common: what turns with the wheel. `cockpit` is what the panes show of the cabin,
   * `inside` all of it. */
  group: SmallGroup | 'inside';
  part: number;
  kind: Kind;
  /** Of the body, which comes in stages that share parts. */
  stage: string;
  /** It comes again with less of it, from the worker that cuts into it. */
  uncut: boolean;
  welded: Welded;
}
/** From a builder: pieces one by one, what another one can do meanwhile, then that there are no more. */
export type Built = Piece | { sketch: Sketched[] } | { also: NonNullable<BuildJob['on']> } | 'done';
/** From a thinner. */
export interface Thinned { meshes: (SmallMesh | null)[]; welded: Welded }

const VERTEX_WORDS = 8;
/** Of the cabin the panes show no more than this, in metres; seams are finer than any phone draws them. */
const CABIN_FROM_Y = 0.45;
/** And its own rear pane would hide it from an eye behind the open engine cover: the outer one is dark enough. */
const NOT_THROUGH_PANES = new Set<number>([MaterialId.stitch_accent, MaterialId.engine_glass]);
/** Solid, they would hide the lamps behind them, and their clear glass changes next to nothing: left out. */
const COVERS = new Set<number>([MaterialId.lamp_lens_clear]);
const LETTERS = new Set<number>([MaterialId.tire_lettering, MaterialId.anodized_blue, MaterialId.spring_ohlins_yellow, MaterialId.caliper_logo, MaterialId.badge_gold, MaterialId.badge_black_enamel, MaterialId.badge_green_enamel, MaterialId.plaque_silver, MaterialId.plaque_ink, MaterialId.start_cover_red]);
const buffersOf = (o: object) => Object.values(o).map((a: ArrayBufferView<ArrayBuffer>) => a.buffer);

/** What can be seen of the cabin from outside. */
function throughPanes({ vertices, indices }: Mesh): Mesh {
  const f = new Float32Array(vertices.buffer, vertices.byteOffset, vertices.length);
  const kept = indices.slice();
  let n = 0;
  for (let i = 0; i < indices.length; i += 3) {
    const [a, b, c] = [indices[i], indices[i + 1], indices[i + 2]].map((k) => k * VERTEX_WORDS);
    if (NOT_THROUGH_PANES.has(vertices[a + 7] & 0xffff) || Math.max(f[a + 1], f[b + 1], f[c + 1]) < CABIN_FROM_Y) continue;
    kept[n++] = indices[i];
    kept[n++] = indices[i + 1];
    kept[n++] = indices[i + 2];
  }
  return { vertices, indices: kept.subarray(0, n) };
}

/** With the skin cut into the pieces in which it leaves the car. */
function cut(wasm: Wasm, mesh: Mesh): Mesh {
  writeMesh(wasm, 'sides', mesh);
  const pieces = readMesh(wasm, wasm.svj_body_skins());
  // The last stage would take them for the sides.
  writeMesh(wasm, 'sides', { vertices: new Uint32Array(0), indices: new Uint32Array(0) });
  return pieces;
}
/** `Stages::NAMES`. Front, sides and rear each stand on the shell alone. */
const [SHELL, FRONT, TRUNK, REAR, BAY] = [0, 1, 3, 4, 5];

const KEYS = 512;
/** Sorts the triangles by part and kind, as their first corner says, and sends them; `to`: those of the skin alone. `sketch`: there, with all
 * their triangles, instead. */
function send(group: Piece['group'], { vertices, indices }: Mesh, stage = '', to?: 'skins' | Sketched[]): void {
  const keyOf = (i: number) => {
    const word = vertices[indices[i] * VERTEX_WORDS + 7];
    const material = word & 0xffff;
    return (word >>> 16) * KEYS + (group === 'inside' ? KINDS.length + material : GLASS_MATERIALS.has(material) ? 1 : LETTERS.has(material) ? 2 : 0);
  };
  const isCover = (i: number) => COVERS.has(vertices[indices[i] * VERTEX_WORDS + 7] & 0xffff);
  const counts = new Map<number, number>();
  for (let i = 0; i < indices.length; i += 3) if (!isCover(i)) counts.set(keyOf(i), (counts.get(keyOf(i)) ?? 0) + 3);
  const lists = new Map([...counts].map(([key, n]) => [key, { list: new Uint32Array(n), at: 0 }]));
  for (let i = 0; i < indices.length; i += 3) {
    if (isCover(i)) continue;
    const own = lists.get(keyOf(i))!;
    own.list.set(indices.subarray(i, i + 3), own.at);
    own.at += 3;
  }
  for (const [key, { list }] of lists) {
    const part = Math.floor(key / KEYS);
    const kind = key % KEYS;
    if ((XRAY_ROLE[part] === XRAY_ONLY) !== (group === 'internals') || (to === 'skins' && !SKINS.has(part))) continue;
    const sharp = group === 'wheels' ? sharpTread(vertices, list) : { vertices, triangles: list };
    const welded = weld(sharp.vertices, sharp.triangles);
    if (group === 'engine_bay' && TO_CHECK.has(part)) turnOutward(welded);
    const about = { group, part, kind: KINDS[kind] ?? `material ${kind - KINDS.length}` as const, stage };
    if (Array.isArray(to)) {
      to.push({ ...about, mesh: unthinned(welded) });
      continue;
    }
    const uncut = stage === 'shell' && SKINS.has(part) && !to;
    self.postMessage({ ...about, uncut, welded } satisfies Built, { transfer: buffersOf(welded) });
  }
}

/** What is left of the first `corners` corners. */
function shellIn({ vertices, indices }: Mesh, corners: number): Mesh {
  const kept = indices.slice();
  let n = 0;
  for (let i = 0; i < indices.length; i += 3) {
    if (Math.min(indices[i], indices[i + 1], indices[i + 2]) >= corners) continue;
    for (let c = 0; c < 3; c++) kept[n++] = indices[i + c];
  }
  return { vertices, indices: kept.subarray(0, n) };
}

async function build({ module, build: name, on }: BuildJob): Promise<void> {
  const wasm = await start(module);
  if (name === 'mechanics') {
    for (const group of MECHANICS) send(group, readMesh(wasm, wasm.svj_group_mesh(BuildGroup[group])));
    self.postMessage('done' satisfies Built);
    self.close();
    return;
  }
  if (name === 'filters') {
    // They are built with the boxes they lie in.
    send('internals', readMesh(wasm, wasm.svj_group_mesh(BuildGroup.engine_bay)), name);
    self.postMessage('done' satisfies Built);
    self.close();
    return;
  }
  if (name === 'sketch') {
    await thinningReady();
    // The panels go with the lamps: they are what frames them.
    let sketch: Sketched[] = [];
    ['shell', 'front', 'front'].forEach((stage, k) => {
      send('body', readMesh(wasm, wasm.svj_body_sketch(k)), stage, sketch);
      if (k === 0) return;
      self.postMessage({ sketch } satisfies Built, { transfer: sketch.flatMap(({ mesh }) => buffersOf(mesh)) });
      sketch = [];
    });
    self.postMessage('done' satisfies Built);
    self.close();
    return;
  }
  const run = (k: number) => {
    const { stage, ...mesh } = buildStage(wasm, k);
    // The last stage has done it itself.
    send(name, k === BAY ? mesh : cut(wasm, mesh), stage);
  };
  const also = (...stages: number[]) => {
    const mesh = readMesh(wasm, wasm.svj_body_mesh());
    self.postMessage({ also: { mesh, stages } } satisfies Built, { transfer: buffersOf(mesh) });
  };
  if (on) {
    writeMesh(wasm, 'mesh', on.mesh);
    on.stages.forEach(run);
    // The rear lays new cloth on the diffuser, which is its own from then on, and cuts holes for grille and engine cover.
    if (on.stages.includes(REAR)) send(name, cut(wasm, shellIn(readMesh(wasm, wasm.svj_body_mesh()), on.mesh.vertices.length / VERTEX_WORDS)), 'shell', 'skins');
  } else if (name === 'body') {
    run(SHELL);
    also(REAR);
    also(SIDES);
    run(FRONT);
    run(TRUNK);
    run(BAY);
  } else {
    const mesh = readMesh(wasm, wasm.svj_group_mesh(BuildGroup[name]));
    send(name, name === 'cockpit' ? throughPanes(mesh) : mesh);
    if (name === 'cockpit') send('inside', mesh);
  }
  self.postMessage('done' satisfies Built);
  self.close();
}

/** What has come of the car that is to be kept. */
const toKeep: Arrived[] = [];

// A failure in here reaches `onerror` on the page.
self.onunhandledrejection = (e) => reportError(e.reason);

self.onmessage = async ({ data: job }: MessageEvent<BuildJob | ThinJob | KeptJob | KeepJob>) => {
  if ('build' in job) return build(job);
  if ('kept' in job) {
    const car = await readCar(job.kept, job.file);
    // All of it lies in one piece of memory.
    const buffers = new Set(car?.flatMap(({ fine, coarse }) => [fine, coarse].flatMap((m) => (m ? buffersOf(m) : []))));
    self.postMessage(car, { transfer: [...buffers] });
    return;
  }
  if ('keep' in job) {
    toKeep.push(...job.car);
    if (!job.isLast) return;
    await writeCar(job.keep, job.file, toKeep);
    self.postMessage('done');
    return;
  }
  await thinningReady();
  const meshes = job.errors.map((error) => {
    const mesh = thin(job.welded, error);
    return mesh && job.longest ? divided(mesh, job.longest) : mesh;
  });
  self.postMessage({ meshes, welded: job.welded } satisfies Thinned, { transfer: [...meshes.flatMap((m) => (m ? buffersOf(m) : [])), ...buffersOf(job.welded)] });
};
