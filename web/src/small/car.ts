// The car on the graphics card of the small renderer: all pieces that are there in one mesh, with their light.
import type { GeometryRange, Vec3, ViewSettings } from '../contracts';
import { BAKED_BYTES, Baker, type CornerLayout } from '../gpu/baked';
import { CASING, COMES, LEAVES } from '../departure';
import { MaterialId, PartId, XRAY_ROLE } from '../generated/abi';
import type { Gpu } from '../gpu/device';
import { GLASS_MATERIALS } from '../gpu/prepare';
import type { Arrived, Sketched } from './geometry';
import { isMechanics, SKINS, TUB } from './mechanics';
import { BOX_LOW, BOX_SIZE, kindOf, MATERIAL_MASK, materialOf, PART_SHIFT, partOf } from './box';
import { keyOf, type SmallMesh } from './thin';

const PLACE_BYTES = 8;
const NORMAL_BYTES = 4;

/** For the baker: the two streams of `SmallMesh`. */
export const SMALL_CORNERS: CornerLayout = {
  buffers: 2,
  code: `@group(2) @binding(0) var<storage, read> small_places: array<vec2u>;
@group(2) @binding(1) var<storage, read> small_normals: array<u32>;
struct Corner { p: vec3f, n: vec3f, part: u32, material: u32, solid: bool }
fn corner_at(i: u32) -> Corner {
  let v = small_places[i];
  let place = vec3f(vec3u(v.x & 0xffffu, v.x >> 16u, v.y & 0xffffu)) / 65535.0 * ${BOX_SIZE} + vec3f(${BOX_LOW.join(', ')});
  let material = (v.y >> 16u) & ${MATERIAL_MASK}u;
  return Corner(place, oct_decode(small_normals[i]), v.y >> ${16 + PART_SHIFT}u, material, ${[...GLASS_MATERIALS].map((m) => `material != ${m}u`).join(' && ')});
}`,
};

/** For `car_vertex` in small.wgsl. */
export const CORNER_BUFFERS: GPUVertexBufferLayout[] = [
  { arrayStride: PLACE_BYTES, attributes: [{ shaderLocation: 0, offset: 0, format: 'uint16x4' }] },
  { arrayStride: NORMAL_BYTES, attributes: [{ shaderLocation: 1, offset: 0, format: 'uint32' }] },
  { arrayStride: BAKED_BYTES, attributes: [{ shaderLocation: 2, offset: 0, format: 'unorm8x4' }, { shaderLocation: 3, offset: 4, format: 'unorm8x4' }, { shaderLocation: 4, offset: 8, format: 'snorm8x4' }] },
];

/** What is drawn by itself: what stands on the wheels without the body, then of the body the outside, its panes, the lit
 * parts of the lamps, the cabin behind the panes, and the whole cabin for an eye that no pane parts from it. */
const WHAT = ['stays', 'outside', 'panes', 'lamps', 'cabin', 'inside'] as const;
export type What = (typeof WHAT)[number];
/** The closed car, the open one, the one without its body: see `Range`. */
const STATES = 3;
/** As `lamp` in small.wgsl; `kind` as the corners keep it. */
const LAMPS = new Set<number>([MaterialId.drl_emitter_white, MaterialId.tail_emitter_red, MaterialId.indicator_amber]);
const isLamp = (kind: number) => LAMPS.has(materialOf(kind)) || kind === kindOf(MaterialId.anodized_red, PartId.TailLamps);
/** As `is_pane` in small.wgsl. */
const PANES = new Set<number>([MaterialId.window_glass, MaterialId.window_glass_tinted, MaterialId.door_glass, MaterialId.engine_glass]);

/** Indices in a row: first what the closed car shows, `shut` of them; up to `all` what only open doors show; up to `bare`
 * what only the car without its body shows. */
export interface Range { first: number; shut: number; all: number; bare: number }
export interface CarMesh {
  /** The light is what is drawn. With `lights` it is mixed from the first two whenever something opens, for the corners in
   * `changing`, and from `bare` while the body leaves: that is only there for the first corners, which stay. */
  corners: [places: GPUBuffer, normals: GPUBuffer, light: GPUBuffer];
  lights: { shut: GPUBuffer; open: GPUBuffer; changing: GPUBuffer; bare: GPUBuffer | null } | null;
  indices: GPUBuffer;
  parts: Record<What, Range>;
  /** How many corners there are of each group in `RUNS`. */
  runs: readonly number[];
}
/** The corners lie in this order: what stays without the body, the body, the whole cabin, the one behind the panes. */
const RUNS = ['stays', 'outside', 'inside', 'cabin'] as const;
/** The mechanics once somebody has looked inside, with what is in them: drawn instead of what stays of the car. */
export interface Opened extends Pick<CarMesh, 'corners' | 'indices'> {
  /** Between the light behind closed casings and the one behind glass, for the corners in `changing`. */
  lights: { shut: GPUBuffer; open: GPUBuffer; changing: GPUBuffer };
  /** The casings, which turn to glass, come last. */
  parts: Record<'stays' | 'casings', Range>;
}
export interface Insides { above: Opened; below: Opened }
const runOf = ({ group, part }: Pick<Arrived, 'group' | 'part'>): number => {
  if (group === 'inside' || group === 'cockpit') return group === 'inside' ? 2 : 3;
  // The exhaust tips are built with the body and stay with the engine.
  return LEAVES.has(part) && !TUB.has(part) ? 1 : 0;
};

/** While the car still comes each stage of its body fades in by itself, though they have pieces of the skin in common: all of
 * them stand still then, so one name for each stage will do. */
const COMES_AS: Readonly<Record<string, number>> = { front: PartId.NoseSkin, sides: PartId.FlankSkin, rear: PartId.TailSkin };
export const comesAs = ({ group, stage, part }: Pick<Arrived, 'group' | 'stage' | 'part'>): number => (group === 'body' && SKINS.has(part) ? COMES_AS[stage] ?? PartId.ShellStatic : part);
function renamed(mesh: SmallMesh, part: number): SmallMesh {
  const places = mesh.places.slice();
  for (let i = 3; i < places.length; i += 4) places[i] = kindOf(materialOf(places[i]), part);
  return { ...mesh, places };
}

/** What stays without the body, the mechanics apart, at the end; before them the tail lamps, if they stay. */
function staysOf(all: readonly Arrived[]): [others: Arrived[], mechanics: Arrived[]] {
  const stays = all.filter((p) => runOf(p) === 0);
  const isTail = (p: Arrived) => p.part === PartId.TailLamps;
  const others = stays.filter((p) => !isMechanics(p.group));
  return [[...others.filter((p) => !isTail(p)), ...others.filter(isTail)], stays.filter((p) => isMechanics(p.group))];
}
const isCasing = (part: number) => XRAY_ROLE[part] === CASING;

/** Work on the page that is cut into steps, or it would stand still for up to 0.1 s: see `through`. */
type Steps<T> = Generator<void, T>;
/** Triangles, corners or words between two steps: well under a millisecond each. */
const [TRIANGLES, CORNERS, WORDS] = [10_000, 20_000, 1 << 19];

/** Outside of `join`: a loop as long as this one takes three times as long inside a generator. */
function shifted(from: Uint32Array, first: number, end: number, by: number, to: Uint32Array, at: number): void {
  const last = Math.min(end, from.length);
  for (let i = first; i < last; i++) to[at + i] = from[i] + by;
}

function* join(meshes: readonly SmallMesh[]): Steps<SmallMesh> {
  const corners = meshes.reduce((n, m) => n + m.normals.length, 0);
  const all: SmallMesh = { places: new Uint16Array(corners * 4), normals: new Uint32Array(corners), indices: new Uint32Array(meshes.reduce((n, m) => n + m.indices.length, 0)) };
  let [corner, index] = [0, 0];
  for (const m of meshes) {
    all.places.set(m.places, corner * 4);
    all.normals.set(m.normals, corner);
    for (let from = 0; from < m.indices.length; from += 3 * TRIANGLES) {
      shifted(m.indices, from, from + 3 * TRIANGLES, corner, all.indices, index);
      yield;
    }
    corner += m.normals.length;
    index += m.indices.length;
  }
  return all;
}

/** A triangle with an edge longer than this may show between corners that do not. */
const LARGE = 0.03;
const LARGE_STEPS = (LARGE / BOX_SIZE) * 65535;

/** Whether a triangle, by its first index, can be seen from outside: a corner is hidden when none of the baker's sides sees it.
 * `baked`: the three words per corner that the baker writes. */
export function visible({ places, indices }: Pick<SmallMesh, 'places' | 'indices'>, baked: Uint32Array): (first: number) => boolean {
  const hidden = (i: number) => (baked[i * 3 + 2] & 0xff) === 0;
  const far = (a: number, b: number) => Math.hypot(places[a * 4] - places[b * 4], places[a * 4 + 1] - places[b * 4 + 1], places[a * 4 + 2] - places[b * 4 + 2]) > LARGE_STEPS;
  return (k) => {
    const [a, b, c] = [indices[k], indices[k + 1], indices[k + 2]];
    return !(hidden(a) && hidden(b) && hidden(c)) || far(a, b) || far(b, c) || far(c, a);
  };
}

/** Between the seats, metres: gearbox and shafts, which nobody sees while the tub is there. */
const TUNNEL = { min: [-0.35, 0, -0.58], max: [0.35, 0.75, 1.2] };
/** Gives what lies in the tunnel the light that it has without the tub. */
export function* takeTunnel(places: Uint16Array, light: Uint32Array, tubless: Uint32Array): Steps<void> {
  for (let i = 0; i < light.length / 3; i++) {
    if (i % CORNERS === 0) yield;
    const inside = [0, 1, 2].every((c) => {
      const x = (places[i * 4 + c] / 65535) * BOX_SIZE + BOX_LOW[c];
      return x > TUNNEL.min[c] && x < TUNNEL.max[c];
    });
    if (inside && !TUB.has(partOf(places[i * 4 + 3]))) light.set(tubless.subarray(i * 3, i * 3 + 3), i * 3);
  }
}

/** Openness, of 127, from which on mechanics show on the closed car: the rest nobody makes out through a grille, and it was a
 * quarter of all triangles. */
const GLIMPSED = 8;
/** `seen` for the closed car, whose mechanics begin at corner `from`. */
export function glimpsed({ indices }: Pick<SmallMesh, 'indices'>, baked: Uint32Array, from: number, to: number, seen: (first: number) => boolean): (first: number) => boolean {
  const open = (i: number) => baked[indices[i] * 3 + 2] & 0xff;
  return (k) => seen(k) && (indices[k] < from || indices[k] >= to || Math.max(open(k), open(k + 1), open(k + 2)) >= GLIMPSED);
}

/** Less than this many of 255 steps apart, two values look the same. */
const SAME = 3;
/** The corners that a door or the hood lights otherwise once it is open. Both as the baker writes them. */
export function* differing(shut: Uint32Array<ArrayBuffer>, open: Uint32Array<ArrayBuffer>): Steps<Uint32Array<ArrayBuffer>> {
  const views = (Kind: typeof Uint8Array | typeof Int8Array) => [shut, open].map((w) => new Kind(w.buffer, w.byteOffset, w.byteLength));
  const [[a, b], [c, d]] = [views(Uint8Array), views(Int8Array)];
  const found = new Uint32Array(shut.length / 3);
  let n = 0;
  for (let i = 0; i < found.length; i++) {
    if (i % CORNERS === 0) yield;
    // Light without a sign, then openness with one.
    for (let k = i * 12; k < i * 12 + 12; k++) {
      if (Math.abs(k % 12 < 8 ? a[k] - b[k] : c[k] - d[k]) >= SAME) { found[n++] = i; break; }
    }
  }
  return found.slice(0, n);
}

/** Sorts triangles by `What` and leaves out what neither the closed car shows (`seen[0]`) nor the open one nor, of what
 * stays, the bare one; the whole cabin is kept. `runs`: as in `CarMesh`. */
export function* parting({ places, indices }: Pick<SmallMesh, 'places' | 'indices'>, runs: readonly number[], seen: readonly ((first: number) => boolean)[]): Steps<Pick<CarMesh, 'parts'> & { indices: Uint32Array<ArrayBuffer> }> {
  const [outsideFrom, insideFrom, cabinFrom] = [1, 2, 3].map((k) => runs.slice(0, k).reduce((sum, n) => sum + n, 0));
  const kindOf = (corner: number) => {
    if (corner < outsideFrom) return 0;
    if (corner >= cabinFrom) return 4;
    if (corner >= insideFrom) return 5;
    const kind = places[corner * 4 + 3];
    return isLamp(kind) ? 3 : PANES.has(materialOf(kind)) ? 2 : 1;
  };
  // Three places for each: shown by the closed car, only by the open one, only without the body.
  const place = new Int8Array(indices.length / 3).fill(-1);
  const counts = new Array<number>(WHAT.length * STATES).fill(0);
  for (let i = 0; i < indices.length; i += 3) {
    if (i % (3 * TRIANGLES) === 0) yield;
    const kind = kindOf(indices[i]);
    const at = kind === 5 ? 0 : seen.findIndex((s, k) => (k < 2 || kind === 0) && s(i));
    if (at < 0) continue;
    place[i / 3] = kind * STATES + at;
    counts[kind * STATES + at] += 3;
  }
  const firsts = counts.map((_, k) => counts.slice(0, k).reduce((sum, n) => sum + n, 0));
  const next = [...firsts];
  const sorted = new Uint32Array(counts.reduce((sum, n) => sum + n, 0));
  for (let i = 0; i < indices.length; i += 3) {
    if (i % (3 * TRIANGLES) === 0) yield;
    const k = place[i / 3];
    if (k < 0) continue;
    sorted.set(indices.subarray(i, i + 3), next[k]);
    next[k] += 3;
  }
  const range = (k: number): Range => {
    const [shut, open, bare] = counts.slice(k * STATES);
    return { first: firsts[k * STATES], shut, all: shut + open, bare: shut + open + bare };
  };
  return { indices: sorted, parts: { stays: range(0), outside: range(1), panes: range(2), lamps: range(3), cabin: range(4), inside: range(5) } };
}

/** Sorts the triangles of `Opened`, the casings to the end. `shut`, `open`: whether one shows with closed casings, and with those of glass. */
export function* openedUp({ places, indices }: Pick<SmallMesh, 'places' | 'indices'>, shut: (first: number) => boolean, open: (first: number) => boolean): Steps<Pick<Opened, 'parts'> & { indices: Uint32Array<ArrayBuffer> }> {
  const sorted = new Uint32Array(indices.length);
  let [stays, casings] = [0, 0];
  for (let i = 0; i < indices.length; i += 3) {
    if (i % (3 * TRIANGLES) === 0) yield;
    const triangle = indices.subarray(i, i + 3);
    if (isCasing(partOf(places[triangle[0] * 4 + 3]))) {
      if (!shut(i)) continue;
      // From behind, until it is known how many there are.
      casings += 3;
      sorted.set(triangle, sorted.length - casings);
    } else if (shut(i) || open(i)) {
      sorted.set(triangle, stays);
      stays += 3;
    }
  }
  sorted.copyWithin(stays, sorted.length - casings);
  const range = (first: number, count: number): Range => ({ first, shut: count, all: count, bare: count });
  return { indices: sorted.slice(0, stays + casings), parts: { stays: range(0, stays), casings: range(stays, casings) } };
}
/** A casing of glass is not there for the light, but on its way to that it keeps the light it had. */
export function* keepCasings(places: Uint16Array, light: Uint32Array, shut: Uint32Array): Steps<void> {
  for (let i = 0; i < light.length / 3; i++) {
    if (i % CORNERS === 0) yield;
    if (isCasing(partOf(places[i * 4 + 3]))) light.set(shut.subarray(i * 3, i * 3 + 3), i * 3);
  }
}

function* copying(from: Uint32Array): Steps<Uint32Array<ArrayBuffer>> {
  const to = new Uint32Array(from.length);
  for (let at = 0; at < from.length; at += WORDS) {
    to.set(from.subarray(at, at + WORDS), at);
    yield;
  }
  return to;
}

/** Fills a buffer. */
function* filling(queue: GPUQueue, buffer: GPUBuffer, data: Uint16Array<ArrayBuffer> | Uint32Array<ArrayBuffer>): Steps<GPUBuffer> {
  for (let at = 0; at < data.byteLength; at += WORDS * 4) {
    queue.writeBuffer(buffer, at, data.buffer, data.byteOffset + at, Math.min(WORDS * 4, data.byteLength - at));
    yield;
  }
  return buffer;
}

/** Milliseconds of such work between two pictures. */
const SPELL_MS = 5;
/** To the end of it; `pause`: after each spell of work. */
async function through<T>(steps: Steps<T>, pause?: () => Promise<unknown>): Promise<T> {
  for (let since = performance.now(); ;) {
    const step = steps.next();
    if (step.done) return step.value;
    if (!pause || performance.now() - since < SPELL_MS) continue;
    await pause();
    since = performance.now();
  }
}

/** One state of the car: as the camera sees it, and coarser for the floor. */
export interface Car { above: CarMesh; below: CarMesh }
/** The closed car, the same with both doors and the front hood open and the engine cover off, without its body, and without
 * the tub too. */
export type Poses = Record<'rest' | 'open' | 'bare' | 'tubless', Float32Array<ArrayBuffer>>;

/** How much of the car there is: the closed one, also its cabin, also its mechanics. */
export type Step = 0 | 1 | 2;

export class Pieces {
  /** Boxes of the parts, for answers without the graphics card. They grow with the car. */
  readonly ranges: GeometryRange[] = [];
  private readonly pieces = new Map<string, Arrived>();
  /** What stands in for some of them while the hall is dark. */
  private readonly sketches = new Map<string, Arrived>();
  private isSketched = false;
  /** What one of them bakes holds for one setup of lamps. */
  private bakers?: { lamps: ViewSettings['light']; whole: Promise<Baker>; bare?: Promise<Baker> };
  constructor(private readonly gpu: Gpu) {}

  add(piece: Arrived): void {
    this.pieces.set(keyOf(piece), piece);
    this.measure(piece);
  }

  /** Shown until the piece of this name has come for good. */
  sketch({ mesh, ...about }: Sketched): void {
    this.isSketched = true;
    this.sketches.set(keyOf(about), { ...about, early: true, fine: mesh, coarse: mesh });
  }

  /** What is shown at this step. The cabin comes as a whole and so do the mechanics: every handful of new pieces costs the
   * light of all of them. `fine`: nothing that will be seen to change, and
   * nothing before the first sketch, or a kept car. */
  current(step: Step, fine = false): Arrived[] {
    const come = [...this.pieces.values()].filter(({ group }) => (isMechanics(group) ? 2 : group === 'inside' || group === 'cockpit' ? 1 : 0) <= step);
    if (step > 0 || !fine) return come;
    if (!this.isSketched) return [];
    const good = come.filter(({ early }) => !early);
    for (const piece of good) this.sketches.delete(keyOf(piece));
    return [...good, ...this.sketches.values()];
  }

  private measure({ group, part, fine }: Arrived): void {
    if (!fine || group === 'inside') return;
    const [min, max] = [[Infinity, Infinity, Infinity], [-Infinity, -Infinity, -Infinity]] as [Vec3, Vec3];
    for (let i = 0; i < fine.places.length; i += 4) {
      for (let c = 0; c < 3; c++) {
        const x = (fine.places[i + c] / 65535) * BOX_SIZE + BOX_LOW[c];
        if (x < min[c]) min[c] = x;
        if (x > max[c]) max[c] = x;
      }
    }
    this.ranges.push({ group, part, min, max, firstIndex: 0, indexCount: fine.indices.length, firstNode: 0, nodeCount: 0 });
  }

  /** Has the shaders for the light of these lamps compiled. */
  warm(lamps: ViewSettings['light']): void { this.bakers = { lamps, whole: Baker.create(this.gpu, SMALL_CORNERS, lamps) }; }

  /** These pieces, lit for the closed car and, once the cabin has come, for the open one. While `isSeen`, somebody is looking: a new
   * picture comes between two pieces of work. */
  async car(all: readonly Arrived[], poses: Poses, lamps: ViewSettings['light'], isSeen: () => boolean, quiet: () => Promise<void> = async () => {}): Promise<Car> {
    if (this.bakers?.lamps !== lamps) this.warm(lamps);
    const bakers = this.bakers!;
    const baker = await bakers.whole;
    const finished = all.some(({ group }) => isMechanics(group));
    const { gpu } = this;
    const opens = all.some(({ group }) => group === 'inside');
    const { STORAGE, VERTEX, INDEX, COPY_SRC, COPY_DST } = GPUBufferUsage;
    const pause = async () => {
      if (document.hidden || !isSeen()) return;
      await quiet();
      await new Promise(requestAnimationFrame);
    };
    /** The mechanics come while somebody looks, perhaps just as they tap. */
    const rest = finished ? pause : undefined;
    const lit = async (label: string, meshOf: (piece: Arrived) => SmallMesh | null): Promise<CarMesh> => {
      const named = (piece: Arrived) => {
        const mesh = meshOf(piece);
        const name = comesAs(piece);
        return mesh && !finished && name !== piece.part ? renamed(mesh, name) : mesh;
      };
      const meshesOf = (some: readonly Arrived[]) => some.map(named).filter((m) => m !== null);
      const [others, mechanics] = staysOf(all).map(meshesOf);
      const groups = [[...others, ...mechanics], ...RUNS.slice(1).map((_, k) => meshesOf(all.filter((p) => runOf(p) === k + 1)))];
      const count = (meshes: readonly SmallMesh[], of: 'normals' | 'indices') => meshes.reduce((n, m) => n + m[of].length, 0);
      const runs = groups.map((meshes) => count(meshes, 'normals'));
      await quiet();
      const mesh = await through(join(groups.flat()), rest);
      const corners = mesh.normals.length;
      const filled = (name: string, usage: number, data: Uint16Array<ArrayBuffer> | Uint32Array<ArrayBuffer>) => through(filling(gpu.device.queue, gpu.buffer(`${label} ${name}`, data.byteLength, usage), data), rest);
      const places = await filled('places', STORAGE | VERTEX, mesh.places);
      const normals = await filled('normals', STORAGE | VERTEX, mesh.normals);
      const everything = await filled('all indices', INDEX, mesh.indices);
      // Two cabins in one place would throw shadows on each other.
      const indexCount = mesh.indices.length - (runs[2] > 0 ? count(groups[3], 'indices') : 0);
      const light = async (pose: Float32Array<ArrayBuffer>, by = baker, [ownCorners, ownIndices] = [corners, indexCount]) => {
        const out = gpu.buffer(`${label} light`, ownCorners * BAKED_BYTES, STORAGE | VERTEX | COPY_SRC);
        await by.bake({ buffers: [places, normals], corners: ownCorners, indices: everything, indexCount: ownIndices, pose, out, pause });
        const words = await this.read(out, rest);
        await quiet();
        return { out, words, seen: visible(mesh, words) };
      };
      const shut = await light(poses.rest);
      const open = opens ? await light(poses.open) : null;
      bakers.bare ??= finished ? Baker.create(gpu, SMALL_CORNERS, lamps, { code: '', entryPoint: 'bake_corners', cabinLight: 0, bare: true }) : undefined;
      // Only what stays: it comes first.
      const bare = bakers.bare && finished ? await light(poses.bare, await bakers.bare, [runs[0], count(groups[0], 'indices')]) : null;
      if (bare) {
        const tubless = await light(poses.tubless, await bakers.bare, [runs[0], count(groups[0], 'indices')]);
        gpu.release(tubless.out);
        await through(takeTunnel(mesh.places, bare.words, tubless.words), rest);
        await through(filling(gpu.device.queue, bare.out, bare.words), rest);
      }
      // Those that come with the body off have no place before.
      const there = (seen: (first: number) => boolean) => (i: number) => !COMES.has(partOf(mesh.places[mesh.indices[i] * 4 + 3])) && seen(i);
      const { indices: shown, parts } = await through(parting(mesh, runs, [
        glimpsed(mesh, shut.words, count(others, 'normals'), runs[0], there(shut.seen)), open ? there(open.seen) : () => false, bare?.seen ?? (() => false),
      ]), rest);
      gpu.release(everything);
      let lights: CarMesh['lights'] = null;
      let now = shut.out;
      if (open) {
        const changing = await through(differing(shut.words, open.words), rest);
        lights = { shut: shut.out, open: open.out, bare: bare?.out ?? null, changing: gpu.buffer(`${label} corners of the doors`, Math.max(4, changing.byteLength), STORAGE, changing) };
        now = await filled('light now', STORAGE | VERTEX | COPY_SRC | COPY_DST, shut.words);
      }
      return {
        corners: [places, normals, now],
        lights,
        indices: await filled('indices', INDEX, shown), parts, runs,
      };
    };
    return {
      above: await lit('car', (p) => p.fine ?? p.coarse),
      // Under a car without its mechanics one looks at the tail lamps from behind: a red spot in the floor. They are the last of
      // what stays, so that whatever comes before them keeps its place when they join.
      below: await lit('car below', (p) => (runOf(p) < 2 && (finished || p.part !== PartId.TailLamps) ? p.coarse : null)),
    };
  }

  /** `car` for somebody who looks inside, `all` as it was made of; the light of its closed mechanics is there already. */
  async insides(car: Car, all: readonly Arrived[], internals: readonly Arrived[], poses: Poses, pause: () => Promise<unknown>): Promise<Insides> {
    const { gpu } = this;
    const { queue } = gpu.device;
    const baker = await this.bakers!.bare!;
    const { STORAGE, VERTEX, INDEX, COPY_SRC, COPY_DST } = GPUBufferUsage;
    const glass = (from: Float32Array<ArrayBuffer>) => {
      const pose = from.slice();
      XRAY_ROLE.forEach((_, part) => { if (isCasing(part)) pose.fill(0, part * 16, part * 16 + 16); });
      return pose;
    };
    const opened = async (label: string, closed: CarMesh, meshOf: (piece: Arrived) => SmallMesh | null): Promise<Opened> => {
      const mesh = await through(join([...staysOf(all).flat(), ...internals].map(meshOf).filter((m) => m !== null)), pause);
      const corners = mesh.normals.length;
      const filled = (name: string, usage: number, data: Uint16Array<ArrayBuffer> | Uint32Array<ArrayBuffer>) => through(filling(queue, gpu.buffer(`${label} ${name}`, data.byteLength, usage), data), pause);
      const places = await filled('places', STORAGE | VERTEX, mesh.places);
      const normals = await filled('normals', STORAGE | VERTEX, mesh.normals);
      const everything = await filled('all indices', INDEX, mesh.indices);
      const out = gpu.buffer(`${label} light, open`, corners * BAKED_BYTES, STORAGE | COPY_SRC | COPY_DST);
      const light = async (pose: Float32Array<ArrayBuffer>) => {
        await baker.bake({ buffers: [places, normals], corners, indices: everything, indexCount: mesh.indices.length, pose, out, pause });
        return this.read(out, pause);
      };
      const open = await light(glass(poses.bare));
      await through(takeTunnel(mesh.places, open, await light(glass(poses.tubless))), pause);
      gpu.release(everything);
      // What is in the casings is dark as long as they are closed.
      const shut = new Uint32Array(corners * 3);
      shut.set(await this.read(closed.lights!.bare!, pause));
      await through(keepCasings(mesh.places, open, shut), pause);
      await through(filling(queue, out, open), pause);
      const { indices, parts } = await through(openedUp(mesh, visible(mesh, shut), visible(mesh, open)), pause);
      const changing = await through(differing(shut, open), pause);
      return {
        corners: [places, normals, await filled('light now', STORAGE | VERTEX | COPY_SRC | COPY_DST, shut)],
        lights: { shut: await filled('light, shut', STORAGE, shut), open: out, changing: gpu.buffer(`${label} corners that change`, Math.max(4, changing.byteLength), STORAGE, changing) },
        indices: await filled('indices', INDEX, indices), parts,
      };
    };
    return { above: await opened('inside', car.above, (p) => p.fine ?? p.coarse), below: await opened('inside, below', car.below, (p) => p.coarse) };
  }

  private async read(from: GPUBuffer, rest?: () => Promise<unknown>): Promise<Uint32Array<ArrayBuffer>> {
    const { device } = this.gpu;
    const staging = device.createBuffer({ size: from.size, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
    const encoder = device.createCommandEncoder();
    encoder.copyBufferToBuffer(from, 0, staging, 0, from.size);
    device.queue.submit([encoder.finish()]);
    await staging.mapAsync(GPUMapMode.READ);
    const words = await through(copying(new Uint32Array(staging.getMappedRange())), rest);
    staging.destroy();
    return words;
  }

  release({ above, below }: Car | Insides): void {
    for (const m of [above, below]) this.gpu.release(...m.corners, ...Object.values(m.lights ?? {}).filter((b) => b !== null), m.indices);
  }
}
