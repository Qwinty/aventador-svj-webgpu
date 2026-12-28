// The small renderer behind the same door as the big one: a frame in four passes, for cards that cannot trace rays. See
// shaders/small.wgsl. The page loads this file only when it is chosen (choose.ts).
import type { FrameInput, GeometryRange, LightName, PickResult } from '../contracts';
import { ControlField, MaterialId, PART_COUNT, PartId } from '../generated/abi';
import { bareness, depart } from '../departure';
import type { BuiltScene } from '../geometry/store';
import type { PageRenderer } from '../gpu';
import { Watch } from '../gpu/watch';
import { BAKED_BYTES } from '../gpu/baked';
import { FrameTimer, type Gpu } from '../gpu/device';
import { FRAME_WORDS, JITTER_AT, QUALITY_AT, Lamps, LIGHT_POINT_BYTES, LIGHT_POINTS, MATERIAL_BYTES, PAINT_ROWS, writeFrame } from '../gpu/frame';
import { cameraFrame } from '../gpu/math';
import { Screens } from '../gpu/screens';
import { source } from '../gpu/shaders';
import { orNone } from '../lost';
import { isCoverOff } from '../pose';
import { HIGH_QUALITY } from '../picture/levels';
import { inCabin } from '../picture/place';
import type { Way } from '../ui/way';
import { comesAs, CORNER_BUFFERS, Pieces, type Car, type CarMesh, type Insides, type Opened, type Poses, type Range, type Step, type What } from './car';
import { buildInternals, buildSmallCar, type Arrived } from './geometry';
import { isMechanics, SKINS } from './mechanics';
import { smallCode } from './shader';
import { PAST_BYTES, Steady } from './steady';
import { materialOf, partOf } from './box';
import type { SmallMesh } from './thin';
import type { SmallWinter } from '../winter/small';

const COLOR: GPUTextureFormat = 'rgba8unorm';
const HDR: GPUTextureFormat = 'rgba16float';
const SURFACE: GPUTextureFormat = 'rg16uint';
const LIT: GPUTextureFormat = 'rgba8unorm';
const DEPTH: GPUTextureFormat = 'depth32float';
const PICKED: GPUTextureFormat = 'rgba32uint';
const SAMPLES = 4;
/** Never leaves the memory of the tiles, where the browser knows how. */
const TRANSIENT = (GPUTextureUsage as { TRANSIENT_ATTACHMENT?: number }).TRANSIENT_ATTACHMENT ?? 0;
/** The picture in the floor has this share of the pixels along each side. */
const BELOW = 0.5;
/** What stands behind the panes, too: seen through dark glass. */
const BEHIND = 0.5;
/** The glow around bright lamps, as in gpu/present.ts. */
const GLOW = 0.125;
/** The lamps for it, drawn once more by themselves. */
const BRIGHT = 0.25;
/** What rises high above the floor shows softer in it: the same picture once more, blurred. */
const SOFT = BELOW / 2;
/** Of the main screen in the cabin; half as fine as on the desktop. */
const SCREEN_SIZE = [1024, 512] as const;
/** Kinds of pixels in small.wgsl, `EMPTY` to `INSIDE`: each has a pipeline that shades it. */
const KINDS = [1, 2, 3, 4, 5, 6] as const;
/** The two one sees most of, the second with the car's lamps, and what stands in for that. */
const [PAINT, OUTSIDE, SHINING] = [3, 4, 7];
/** Holds the kind of each pixel, only while they are shaded. */
const KIND: GPUTextureFormat = 'depth16unorm';
/** What the pipelines of all kinds read, so that they share their bindings: frame, pose, materials, light points, screens. */
const SHADE_SCENE: Record<number, Omit<GPUBindGroupLayoutEntry, 'binding' | 'visibility'>> = { 0: { buffer: {} }, 6: { buffer: { type: 'read-only-storage' } }, 7: { buffer: { type: 'read-only-storage' } }, 8: { buffer: { type: 'read-only-storage' } }, 11: { texture: { viewDimension: '2d-array' } }, 12: { sampler: {} } };
/** The car's surfaces, light and depth, the floor's picture, sharp and soft, what stands behind the panes, the glow. */
const SHADE_PICTURE: typeof SHADE_SCENE = { 0: { texture: { sampleType: 'uint', multisampled: true } }, 1: { texture: { sampleType: 'unfilterable-float', multisampled: true } }, 2: { texture: { sampleType: 'depth', multisampled: true } }, 3: { texture: {} }, 4: { sampler: {} }, 6: { texture: {} }, 8: { texture: {} }, 9: { texture: {} }, 11: { texture: {} } };
/** Words of `Frame` (writeFrame): the clock, and how hot the pipes are, which shows from so many kelvin on. */
const [TIME_AT, EXHAUST_AT, GLOWS_FROM_K] = [39, 59, 800];
/** New parts rise out of the dark this long. */
const FADE_S = 0.7;
/** And its lamps so long, when they are the first thing one sees. */
const LAMPS_RISE_S = 1.6;
/** A picture that took longer than this was a standstill of the page: in the dark whatever comes up goes on from where it was. */
const LONGEST_S = 0.05;
/** In the dark new parts take their places this softly; most of them were there before, coarser. The same for another size of the picture. */
const SETTLES_S = 0.35;
/** Between two handfuls of parts in the dark. */
const HANDFUL_MS = 900;
/** The car's picture in the floor, the first time. */
const MIRROR_S = 1.8;
/** So long what other lamps throw on the car goes over into it. */
const RELIGHT_S = 0.4;

export interface SmallScene {
  renderer: PageRenderer;
  /** What the page and the harness ask the geometry for. */
  scene: Pick<BuiltScene, 'vertexCount' | 'triangleCount' | 'improvable' | 'improve'> & { ranges: readonly GeometryRange[] };
}

interface View { surfaces: GPUTextureView; lits: GPUTextureView; depth: GPUTextureView }
type Pass = readonly [GPUComputePipeline, GPUBindGroup];
interface Mixed { groups: number; bound: GPUBindGroup }
/** `shut`: what the closed car shows; `extra`: what only open doors show besides; `all`: both; `bare`: also what shows only
 * without the body. */
type Draw = readonly [pipeline: GPURenderPipeline, what: What | 'casings', which: 'shut' | 'extra' | 'all' | 'bare'];
/** What can be drawn of the car. */
type Drawable = Pick<CarMesh, 'corners' | 'indices'> & { parts: Partial<Record<What | 'casings', Range>> };

/** The car closed and wide open, for `createSmall`. `state`: of `SharedState`, as it is when the page starts. */
export function restAndOpen(solve: (state: Uint32Array) => Float32Array<ArrayBuffer>, state: Uint32Array<ArrayBuffer>): Poses {
  const posed = (open: number) => {
    const words = state.slice();
    new Float32Array(words.buffer).fill(open, ControlField.door.at, ControlField.door.at + 2).fill(open, ControlField.front_hood.at, ControlField.front_hood.at + 1).fill(open, ControlField.engine_deck.at, ControlField.engine_deck.at + 1);
    const pose = solve(words).slice();
    return pose;
  };
  const [rest, open, bare, tubless] = [posed(0), posed(1), posed(0), posed(0)];
  for (const pose of [rest, open]) depart(pose, undefined);
  depart(bare, { gone: 1, way: 'apart', tub: true, inside: 0 });
  depart(tubless, { gone: 1, way: 'apart', tub: false, inside: 0 });
  return { rest, open, bare, tubless };
}

const OPENING = [PartId.DoorL, PartId.DoorR, PartId.FrontHood];
/** How far a part has turned from where it rests. */
function turned(part: number, { rest }: Poses, pose: Float32Array): number {
  const at = part * 16;
  let trace = 0;
  for (let c = 0; c < 3; c++) for (let r = 0; r < 3; r++) trace += rest[at + c * 4 + r] * pose[at + c * 4 + r];
  return Math.acos(Math.min(1, Math.max(-1, (trace - 1) / 2)));
}
/** How far the engine cover is off, by what its light does: it lifts, and with this many metres of air under it the bay
 * is as bright as without. At the end of its way it is gone, not high up. */
const COVER_CLEAR = 0.8;
function lifted({ rest }: Poses, pose: Float32Array): number {
  const at = PartId.EngineDeck * 16;
  return isCoverOff(pose) ? 1 : Math.min(1, (pose[at + 13] - rest[at + 13]) / COVER_CLEAR);
}
/** With this share of the body's way behind it doors, hood and cover are as good as open, for the light. */
const UNCOVERED = 0.4;
/** From here on what stays gets the light it has without the body. */
const BARE_FROM = 0.25;
/** Seconds in which the picture gets its full size back after the body has left. */
const GOES_OVER_S = 0.25;
/** While something opens, its light follows in so many turns, a part of the corners in each frame. */
const TURNS = 4;
/** Unless it has jumped by more than this share of its way. */
const JUMP = 0.15;
/** Less counts as closed: a hundredth of the way. */
const AJAR = 0.01;

const ease = (u: number) => u * u * (3 - 2 * u);

/** Resolves with the closed car, or `early` with the first pieces worth looking at; the rest appears in the running picture. `whole`: only with the whole car.
 * `bytes`: of the module, to keep the car for later visits. `way` hears how far it is and what it looks like from outside, `closed` when all of the closed car is there.
 * `early`: it is looked at from the first piece on, straight from the front in a dark hall; what shows there comes first, and only
 * what will not be seen to change. `lit` hears of which lamps of the hall can be shaded. `quiet` resolves once nothing moves that a slow frame would spoil. */
export async function createSmall(canvas: HTMLCanvasElement, card: Promise<Gpu>, wasm: Promise<WebAssembly.Module>, bytes: Promise<ArrayBuffer> | null, posed: Promise<Poses>, light: LightName, whole: boolean, way: Pick<Way, 'pieces' | 'came'> & { piece(mesh: SmallMesh): void; early: boolean; lit(which: 'few' | 'all'): void; quiet(): Promise<void> } | null, closed: () => void): Promise<SmallScene> {
  const gpu = await card;
  const { device } = gpu;
  const { queue } = device;
  const { STORAGE, UNIFORM } = GPUBufferUsage;
  const pieces = new Pieces(gpu);
  const early = way?.early ?? false;
  /** Hears of every piece that comes, and at the end of the last. */
  let heard = () => {};
  /** What has come, all of it. */
  let ready: Step = 0;
  const isClosed = Promise.withResolvers<void>();
  let handed = 0;
  const built = buildSmallCar(wasm, bytes, (piece) => {
    pieces.add(piece);
    way?.pieces(++handed);
    // What comes a second time, finer, and the insides are not for the drawing on the loading screen.
    const mesh = piece.early || (piece.group !== 'body' && piece.group !== 'inside' && !isMechanics(piece.group)) ? piece.coarse : null;
    if (mesh) way?.piece(mesh);
    heard();
  }, () => { ready = 1; isClosed.resolve(); heard(); }, early ? (sketches) => { sketches.forEach((s) => pieces.sketch(s)); heard(); } : undefined).then(() => { ready = 2; heard(); });

  const module = gpu.module('small', smallCode);
  /** The second surface of a pixel over the first, by its share. */
  const OVER: GPUBlendState = { color: { srcFactor: 'src-alpha', dstFactor: 'one-minus-src-alpha' }, alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' } };
  const ADD: GPUBlendComponent = { operation: 'add', srcFactor: 'one', dstFactor: 'one' };
  const drawing = { multisample: { count: SAMPLES }, depthStencil: { format: DEPTH, depthWriteEnabled: true, depthCompare: 'greater' as const } };
  const shadeLayout = device.createPipelineLayout({
    bindGroupLayouts: [SHADE_SCENE, SHADE_PICTURE].map((group) => device.createBindGroupLayout({ entries: Object.entries(group).map(([binding, kind]) => ({ binding: Number(binding), visibility: GPUShaderStage.FRAGMENT, ...kind })) })),
  });
  const make = (vertex: string, fragment: string, formats: GPUTextureFormat[], MIRRORED: number, more: Partial<GPURenderPipelineDescriptor> = {}, buffers: GPUVertexBufferLayout[] = [], INTERIOR = 0) =>
    device.createRenderPipelineAsync({
      label: fragment, layout: 'auto',
      vertex: { module, entryPoint: vertex, buffers, constants: buffers.length > 1 ? { MIRRORED, INTERIOR } : undefined },
      fragment: { module, entryPoint: fragment, targets: formats.map((format) => ({ format })) },
      ...more,
    });
  const inRounds = (entryPoint: string, MIRRORED: number) => make('cover_kind', entryPoint, [], 0, { fragment: { module, entryPoint, constants: { MIRRORED }, targets: [{ format: HDR, blend: OVER }] } });
  const glare = gpu.module('glare', source('glare'));
  const spread = (BLUR_X: number, BLUR_STEP: number) => device.createComputePipelineAsync({ label: 'spread', layout: 'auto', compute: { module: glare, entryPoint: 'spread', constants: { BLUR_X, BLUR_STEP } } });
  const compute = (entryPoint: string) => device.createComputePipelineAsync({ label: entryPoint, layout: 'auto', compute: { module, entryPoint } });
  /** `sort_pixels`, or what shades one kind: laid over what is there, as the second surface of a pixel has a share of it. */
  const kindPipeline = (PIXELS?: number, FEW = 0) => device.createRenderPipelineAsync({
    label: PIXELS ? `shade kind ${PIXELS}` : 'sort pixels', layout: shadeLayout, vertex: { module, entryPoint: 'cover_kind' },
    fragment: PIXELS
      ? { module, entryPoint: 'shade_kind', constants: { PIXELS, FEW }, targets: [{ format: COLOR, blend: OVER }] }
      : { module, entryPoint: 'sort_pixels', targets: [{ format: COLOR, writeMask: 0 }] },
    depthStencil: { format: KIND, depthWriteEnabled: !PIXELS, depthCompare: PIXELS ? 'equal' : 'always' },
  });
  /** The next frame differs, though nothing it is told of does. */
  let renewed = false;
  const shadeKinds: (GPURenderPipeline | undefined)[] = [];
  /** Those of `KINDS`; the shader for one of the first two takes a tenth of the time of the others. */
  const shades = (...kinds: number[]) => Promise.all(kinds.map(async (kind) => { shadeKinds[kind - 1] = await kindPipeline(kind); }));
  /** Stands in for the kind that has the lamps. */
  const shining = early ? kindPipeline(SHINING) : null;
  // These take seconds: asked for with the first ones, so that they are there with the first light.
  const lit = shades(PAINT, OUTSIDE).then(() => {
    renewed = true;
    performance.mark('light all');
    way?.lit('all');
  });
  // In the dark a smaller version of both goes ahead: the same picture as long as the other lamps are off.
  if (early) void Promise.all([PAINT, OUTSIDE].map((kind) => kindPipeline(kind, 1))).then((few) => {
    if (shadeKinds[OUTSIDE - 1]) return;
    [shadeKinds[PAINT - 1], shadeKinds[OUTSIDE - 1]] = few;
    renewed = true;
    performance.mark('light few');
    way?.lit('few');
  });
  pieces.warm(light);
  const basics = Promise.all([
    make('car_vertex', 'car_surface', [SURFACE, LIT], 0, { ...drawing, primitive: { cullMode: 'back' } }, CORNER_BUFFERS),
    make('lamp_vertex', 'lamp_surface', [SURFACE, LIT], 0, { ...drawing, primitive: { cullMode: 'back' } }, CORNER_BUFFERS),
    make('lamp_vertex', 'lamp_bright', [HDR], 0, { ...drawing, primitive: { cullMode: 'back' } }, CORNER_BUFFERS),
    make('floor_corners', 'floor_surface', [SURFACE, LIT], 0, { ...drawing, primitive: { topology: 'triangle-strip' } }),
    kindPipeline(), shades(1),
    // Drawn over what is there, by the constant.
    make('stretch', 'enlarge', [COLOR], 0, { fragment: { module, entryPoint: 'enlarge', targets: [{ format: COLOR, blend: { color: { srcFactor: 'constant', dstFactor: 'one-minus-constant' }, alpha: {} } }] } }),
    compute('gather_glow'),
    compute('soften'),
    compute('mix_light'),
    make('stretch', 'follow', [HDR], 0),
    make('stretch', 'add_up', [HDR], 0, { fragment: { module, entryPoint: 'add_up', targets: [{ format: HDR, blend: { color: ADD, alpha: ADD } }] } }),
    make('stretch', 'settled', [COLOR], 0),
    Promise.all([spread(1, 2), spread(0, 2)]),
    compute('setup_tables'), compute('setup_paints'),
  ]);

  /** The picture in the floor; what panes and open doors show; what is under the cursor. When the car is looked at `early` they come
   *  one after the other, what counts most first. Else nobody sees anything before the last of them, so all are asked for at once. */
  let mirrored: { car: GPURenderPipeline; lamps: GPURenderPipeline; shade: GPURenderPipeline } | null = null;
  let within: { car: GPURenderPipeline; shade: GPURenderPipeline } | null = null;
  let picking: GPURenderPipeline | null = null;
  const others = [
    async () => {
      if (early) await lit;
      const [car, lamps, shade] = await Promise.all([
        make('car_vertex', 'car_surface', [SURFACE, LIT], 1, { ...drawing, primitive: { cullMode: 'front' } }, CORNER_BUFFERS),
        make('lamp_vertex', 'lamp_surface', [SURFACE, LIT], 1, { ...drawing, primitive: { cullMode: 'front' } }, CORNER_BUFFERS),
        // Two rounds, one for each surface of a pixel. So has the next.
        inRounds('shade_below', 1), shades(2),
      ]);
      mirrored = { car, lamps, shade };
    },
    async () => {
      const [car, shade] = await Promise.all([make('car_vertex', 'car_surface', [SURFACE, LIT], 0, { ...drawing, primitive: { cullMode: 'back' } }, CORNER_BUFFERS, 1), inRounds('shade_behind', 0), shades(5, 6)]);
      within = { car, shade };
    },
    async () => { picking = await make('pick_vertex', 'pick_surface', [PICKED], 0, { depthStencil: drawing.depthStencil, primitive: { cullMode: 'back' } }, CORNER_BUFFERS.slice(0, 1)); },
  ];
  const equip = async (next: () => Promise<void>) => {
    await next();
    renewed = true;
  };
  const equippedAll = early ? basics.then(async () => { for (const next of others) await equip(next); }) : Promise.all(others.map(equip));
  /** Everything the closed and the open car are drawn with. */
  const shaders = Promise.all([lit, equippedAll]);
  const [carAbove, lampsAbove, lampsBright, floor, sortPixels, , enlarge, gather, soften, mixLight, follow, addUp, settled, spreads, tables, paints] = await basics;

  const words = new Float32Array(FRAME_WORDS);
  /** What the picture depends on of that. */
  const looks = new Float32Array(FRAME_WORDS);
  const steady = new Steady();
  const pastBuffer = gpu.buffer('last view', PAST_BYTES, UNIFORM);
  const lamps = new Lamps(true);
  const frameBuffer = gpu.buffer('frame', words.byteLength, UNIFORM);
  const pose = gpu.buffer('pose', PART_COUNT * 64, STORAGE);
  const arrived = gpu.buffer('arrived', PART_COUNT * 4, STORAGE);
  const arrivedBelow = gpu.buffer('arrived in the floor', PART_COUNT * 4, STORAGE);
  const materials = gpu.buffer('materials', (Object.keys(MaterialId).length + PAINT_ROWS) * MATERIAL_BYTES, STORAGE);
  const points = gpu.buffer('light points', LIGHT_POINTS * LIGHT_POINT_BYTES, STORAGE);
  const linear = device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
  const bind = (p: GPURenderPipeline | GPUComputePipeline, group: number, resources: Record<number, GPUBuffer | GPUTextureView | GPUSampler>) => device.createBindGroup({
    layout: p.getBindGroupLayout(group),
    entries: Object.entries(resources).map(([binding, r]) => ({ binding: Number(binding), resource: r instanceof GPUBuffer ? { buffer: r } : r })),
  });
  const presence = gpu.buffer('presence', (PART_COUNT + 2) * 4, STORAGE);
  /** The bindings of what draws corners, once made. */
  const scenes = new Map<GPURenderPipeline, GPUBindGroup[]>();
  const sceneOf = (p: GPURenderPipeline) => {
    if (!scenes.has(p)) scenes.set(p, [bind(p, 0, { 0: frameBuffer, 6: pose }), bind(p, 1, { 5: p === mirrored?.car || p === mirrored?.lamps ? arrivedBelow : arrived })]);
    return scenes.get(p)!;
  };
  const floorScene = bind(floor, 0, { 0: frameBuffer });
  const [followScene, addUpScene] = [follow, addUp].map((p) => bind(p, 0, { 0: frameBuffer }));
  const brightScene = bind(lampsBright, 0, { 0: frameBuffer, 6: pose, 7: materials });
  // The screens stay dark until there is time to compile what draws them: behind panes nobody sees them.
  let screens: Screens | null = null;
  const dark = gpu.texture('dark screens', 1, 1, HDR, GPUTextureUsage.TEXTURE_BINDING, { layers: 3 }).createView();
  const shadeScenes = new Map<GPURenderPipeline, GPUBindGroup>();
  const shadeScene = (p: GPURenderPipeline) => {
    if (!shadeScenes.has(p)) shadeScenes.set(p, bind(p, 0, { 0: frameBuffer, 6: pose, 7: materials, 8: points, 11: screens?.view ?? dark, 12: screens?.sampler ?? linear }));
    return shadeScenes.get(p)!;
  };
  const tablesGroups = [bind(tables, 0, { 0: frameBuffer }), bind(tables, 1, { 0: materials, 1: points })];
  const paintsGroups = [bind(paints, 0, { 0: frameBuffer }), bind(paints, 1, { 0: materials })];

  const context = canvas.getContext('webgpu')!;
  context.configure({ device, format: COLOR, usage: GPUTextureUsage.RENDER_ATTACHMENT });
  const timer = new FrameTimer(gpu);
  Object.assign(globalThis, { __svjTimer: { reset: () => timer.reset(), averages: () => timer.averages(), ms: () => timer.gpuMs, memory: () => gpu.bufferBytes } });

  let screen = { width: 0, height: 0 };
  let quality = HIGH_QUALITY;
  /** What stays from frame to frame: two pictures that take turns, the last one and the next, and the sum of all frames at rest. */
  type Kept = { pictures: { view: GPUTextureView; follow: GPUBindGroup; stretch: GPUBindGroup; settled: GPUBindGroup }[]; sum: GPUTextureView; addUp: GPUBindGroup };
  type Targets = { textures: GPUTexture[]; size: [number, number]; below: View; above: View; cabin: View; image: GPUTextureView; behind: GPUTextureView; small: GPUTextureView; kinds: GPUTextureView; group(p: GPURenderPipeline): GPUBindGroup; /** Depth of the nearest casing, once somebody looks inside. */ glass?: { depth: GPUTextureView; group: GPUBindGroup }; glow: { size: [number, number]; steps: Pass[]; lamps: { drawn: GPUTextureView; depth: GPUTextureView; resolved: GPUTextureView; group: GPUBindGroup } }; soft: { size: [number, number]; group: GPUBindGroup }; stretch: GPUBindGroup; kept: Kept | null };
  let targets: Targets | undefined;
  /** Smaller ones, there only while the body is on its way (`quality.leaving`), when a pixel costs half as much again. */
  let onItsWay: Targets | undefined;
  /** Its last picture, which goes over into the finer one: at once it would be seen, as nothing moves any more. */
  let over: { from: Targets; since: number; camera: string } | undefined;
  /** The last picture before new parts came in the dark, or before another size, which goes over into the next one. */
  let before: { texture: GPUTexture; group: GPUBindGroup; since: number; camera: string } | undefined;
  /** Those of the last frame. */
  let drawn: Targets | undefined;

  const allocate = () => {
    if (screen.width === 0) return;
    gpu.release(...[targets, onItsWay, over?.from].flatMap((t) => t?.textures ?? []));
    before?.texture.destroy();
    onItsWay = over = before = undefined;
    steady.forget();
    drawn = targets = targetsAt(quality.scale, true);
  };
  /** `keeps`: frames build on each other here. */
  const targetsAt = (scale: number, keeps = false): Targets => {
    const textures: GPUTexture[] = [];
    const { RENDER_ATTACHMENT, TEXTURE_BINDING, STORAGE_BINDING } = GPUTextureUsage;
    const texture = (label: string, [w, h]: [number, number], format: GPUTextureFormat, usage: number, samples = 1) => {
      const t = gpu.texture(label, w, h, format, usage | RENDER_ATTACHMENT, { samples });
      textures.push(t);
      return t;
    };
    const size: [number, number] = [Math.max(1, Math.ceil(screen.width * scale)), Math.max(1, Math.ceil(screen.height * scale))];
    const share = (of: number) => size.map((s) => Math.ceil(s * of)) as [number, number];
    const [belowSize, behindSize, glowSize, softSize] = [share(BELOW), share(BEHIND), share(GLOW), share(SOFT)];
    const brightSize = share(BRIGHT);
    const view = (label: string, dims: [number, number]): View => {
      const [surfaces, lits, depth] = ([['surfaces', SURFACE], ['lit', LIT], ['depth', DEPTH]] as const).map(([what, format]) => texture(`${label} ${what}`, dims, format, TEXTURE_BINDING, SAMPLES).createView());
      return { surfaces, lits, depth };
    };
    const [below, above, cabin] = [view('below', belowSize), view('car', size), view('cabin', behindSize)];
    const image = texture('car below', belowSize, HDR, TEXTURE_BINDING).createView();
    const softImage = texture('car below, soft', softSize, HDR, TEXTURE_BINDING | STORAGE_BINDING).createView();
    const behind = texture('cabin behind panes', behindSize, HDR, TEXTURE_BINDING).createView();
    const [near, spare, far] = ['near', 'spare', 'far'].map((name) => texture(`glow ${name}`, glowSize, HDR, TEXTURE_BINDING | STORAGE_BINDING).createView());
    const bright = texture('lamps for the glow', brightSize, HDR, TEXTURE_BINDING).createView();
    const shining = {
      drawn: texture('lamps for the glow, samples', brightSize, HDR, 0, SAMPLES).createView(), depth: texture('lamps for the glow, depth', brightSize, DEPTH, 0, SAMPLES).createView(),
      resolved: bright, group: bind(lampsBright, 1, { 2: above.depth, 5: arrived }),
    };
    const small = texture('small color', size, COLOR, TEXTURE_BINDING).createView();
    // Read by the same shader, though the picture in the floor shows no floor and no cabin, and the cabin neither.
    const nothing = texture('nothing', [1, 1], HDR, TEXTURE_BINDING).createView();
    const read = (p: GPURenderPipeline, v: View, mirror: GPUTextureView, softMirror: GPUTextureView, inside: GPUTextureView, more = {}) => bind(p, 1, { 0: v.surfaces, 1: v.lits, 2: v.depth, 3: mirror, 4: linear, 6: inside, 11: softMirror, ...more });
    const groups = new Map<GPURenderPipeline, GPUBindGroup>([[sortPixels, read(sortPixels, above, image, softImage, behind, { 8: near, 9: far })]]);
    const group = (p: GPURenderPipeline) => {
      if (!groups.has(p)) groups.set(p, p === mirrored?.shade ? read(p, below, nothing, nothing, nothing) : read(p, cabin, nothing, nothing, nothing, { 7: above.surfaces }));
      return groups.get(p)!;
    };
    const keptAt = (): Kept => {
      const sum = texture('frames at rest', [screen.width, screen.height], HDR, TEXTURE_BINDING).createView();
      const views = [0, 1].map((i) => texture(`last picture ${i}`, size, HDR, TEXTURE_BINDING).createView());
      return {
        sum, addUp: bind(addUp, 1, { 0: small, 21: pastBuffer }),
        pictures: views.map((view, i) => ({
          view, follow: bind(follow, 1, { 0: small, 2: above.depth, 4: linear, 21: pastBuffer, 22: views[1 - i] }),
          stretch: bind(enlarge, 1, { 0: view, 4: linear }), settled: bind(settled, 1, { 0: view, 4: linear, 21: pastBuffer, 23: sum }),
        })),
      };
    };
    const kinds = texture('kinds of pixels', size, KIND, TRANSIENT).createView();
    const steps: Pass[] = [
      [gather, bind(gather, 1, { 4: linear, 10: near, 12: bright })],
      ...([[near, spare], [spare, far]] as const).map(([from, to], i) => [spreads[i], bind(spreads[i], 0, { 0: from, 3: to })] as const),
    ];
    return { textures, size, below, above, cabin, image, behind, small, kinds, group, glow: { size: glowSize, steps, lamps: shining }, soft: { size: softSize, group: bind(soften, 1, { 3: image, 4: linear, 10: softImage }) }, stretch: bind(enlarge, 1, { 0: small, 4: linear }), kept: keeps ? keptAt() : null };
  };

  // ---- the car, which comes in steps ----
  let car: Car | null = null;
  const poses = await posed;
  const wide = OPENING.map((part) => turned(part, poses, poses.open));
  /** Left door, right door, hood and engine cover, 0..1: whose light lies in the car now, and what there is to mix it. */
  let lightFor: number[] = [];
  let mixing: { all: number; doors: Mixed; stays: Mixed }[] = [];
  /** Until when new light goes over the car; 0: it does not. */
  let relitAt = 0;
  let lastBare = 0;
  /** Turns still to come until the light of doors and lids, and of what stays without the body, is where they are. */
  const owed = { doors: 0, stays: 0 };
  let turn = 0;
  const openedBuffer = gpu.buffer('opened', 32, UNIFORM);
  /** The same, for all corners of what stays without the body. */
  const staysBuffer = gpu.buffer('opened, for what stays', 32, UNIFORM);
  const noBare = gpu.buffer('no light without the body', 4, STORAGE);
  const mixable = ({ corners, lights, runs }: CarMesh) => {
    if (!lights) return [];
    const mixed = (count: number, by: GPUBuffer): Mixed => ({ groups: Math.ceil(count / 64), bound: bind(mixLight, 1, { 13: corners[0], 14: lights.shut, 15: lights.open, 16: corners[2], 17: by, 19: lights.changing, 20: lights.bare ?? noBare }) });
    return [{ all: Math.ceil(corners[1].size / 4 / 64), doors: mixed(lights.changing.size / 4, openedBuffer), stays: mixed(runs[0], staysBuffer) }];
  };
  let relighting = false;
  /** Whose light is baked into the car, and whose is asked for. */
  let [bakedFor, askedFor] = [light, light];
  const came = new Map<number, number>();
  let clock = 0;
  /** The clock of what comes up: in the dark without the standstills of the page. */
  let grownS = 0;
  let shown: readonly Arrived[] = [];
  /** Somebody may be looking at the picture. `early` it is black before the first pieces, else they have a loading screen before them. */
  const isSeen = () => (early ? car !== null : isHandedOver);
  let isHandedOver = false;
  const arrive = async (all: readonly Arrived[], step: Step) => {
    shown = all;
    const asked = askedFor;
    const next = await pieces.car(all, poses, asked, isSeen, step === 2 ? way?.quiet : undefined);
    bakedFor = asked;
    if (car) {
      if (relighting || step === 2) {
        // Corners that were there start from the light they have.
        const encoder = device.createCommandEncoder();
        for (const [from, to] of [[car.above, next.above], [car.below, next.below]]) {
          let [read, write] = [0, 0];
          from.runs.forEach((n, k) => {
            encoder.copyBufferToBuffer(from.corners[2], read * BAKED_BYTES, to.corners[2], write * BAKED_BYTES, n * BAKED_BYTES);
            read += n;
            write += to.runs[k];
          });
        }
        queue.submit([encoder.finish()]);
        relitAt = clock + RELIGHT_S;
      }
      pieces.release(car);
    }
    car = next;
    mixing = [car.above, car.below].flatMap(mixable);
    lightFor = [];
    if (!early) way?.came('first picture');
    if (step > 0) closed();
    const finished = step === 2;
    for (const piece of all) {
      const part = finished ? piece.part : comesAs(piece);
      // The skin has come long ago, under other names.
      if (!came.has(part)) came.set(part, whole || (finished && SKINS.has(part)) ? -FADE_S : grownS);
    }
    // For check scripts.
    performance.mark(`car ${step === 2 ? 'with mechanics' : step === 1 ? 'whole' : `${all.length} pieces, ${all.filter((p) => p.early).length} coarse`}`);
  };
  /** Other lamps in the hall: their light is worked out anew. While pieces still come, the next of them brings it. */
  const relight = async () => {
    relighting = true;
    await alone(async () => {
      while (bakedFor !== askedFor) await arrive(shown, 2);
      if (internals) await openUp();
    });
    relighting = false;
  };
  /** What is made of the finished car, one after the other: each reads what the last one has left. */
  let working: Promise<unknown> | undefined;
  const alone = (work: () => Promise<void>): Promise<void> => {
    const own = (working ?? grown).then(work);
    working = own.catch(() => {});
    return own;
  };
  /** Of the engine and what else has casings; null until somebody looks inside. */
  let internals: Arrived[] | null = null;
  let insides: (Insides & { mixing: { groups: number; bound: GPUBindGroup }[] }) | null = null;
  /** How far the casings had turned to glass when the light in them was last mixed. */
  let insideFor = -1;
  const insidesBuffer = gpu.buffer('opened, for the casings', 32, UNIFORM);
  const openUp = async () => {
    const next = await pieces.insides(car!, shown, internals!, poses, () => new Promise(requestAnimationFrame));
    const mixed = ({ corners, lights }: Opened) => ({ groups: Math.ceil(lights.changing.size / 4 / 64), bound: bind(mixLight, 1, { 13: corners[0], 14: lights.shut, 15: lights.open, 16: corners[2], 17: insidesBuffer, 19: lights.changing, 20: noBare }) });
    if (insides) pieces.release(insides);
    insides = { ...next, mixing: [mixed(next.above), mixed(next.below)] };
    insideFor = -1;
    renewed = true;
  };
  /** The nearest casing, then its glass. Compiled when somebody asks to look inside. */
  let glass: { nearest: GPURenderPipeline; shown: GPURenderPipeline } | null = null;
  const bringInside = async (): Promise<number> => {
    const corners = CORNER_BUFFERS.slice(0, 2);
    const depthStencil = (depthCompare: GPUCompareFunction, depthWriteEnabled: boolean) => ({ depthStencil: { format: DEPTH, depthWriteEnabled, depthCompare }, primitive: { cullMode: 'back' as const } });
    const light: GPUBlendComponent = { operation: 'add', srcFactor: 'one', dstFactor: 'one-minus-src' };
    const [nearest, shownGlass, own] = await Promise.all([
      make('casing_vertex', '', [], 0, { ...depthStencil('greater', true), label: 'nearest casing', fragment: undefined }, corners),
      make('casing_vertex', 'casing_surface', [], 0, { ...depthStencil('equal', false), fragment: { module, entryPoint: 'casing_surface', constants: { PIXELS: PAINT }, targets: [{ format: COLOR, blend: { color: light, alpha: ADD } }] } }, corners),
      buildInternals(wasm, bytes), prepared,
    ]);
    glass = { nearest, shown: shownGlass };
    internals = own;
    // Behind casings that are still closed nobody sees them come.
    for (const { part } of own) came.set(part, -FADE_S);
    await alone(openUp);
    return own.reduce((n, { fine, coarse }) => n + ((fine ?? coarse)?.indices.length ?? 0) / 3, 0);
  };
  /** Goes on for as long as pieces come: each time with all that are there by then. */
  const grow = async (first: () => void) => {
    let handfuls = 0;
    // Behind a drawing nobody sees single pieces, and each handful costs the light of all of them.
    if (!early) await isClosed.promise;
    for (let step: Step = 0; ;) {
      // The wheels at once; what comes one by one after them in handfuls. Then one step after the other. A car that is there from the start, kept by an
      // earlier visit, comes with its cabin.
      const next: Step = whole ? ready : (Math.min(ready, shown.length === 0 ? 1 : step + 1) as Step);
      // To put the mechanics in takes the page some 0.2 s, in pieces.
      if (next === 2) await way?.quiet();
      const all = pieces.current(next, early && ready === 0);
      if (whole ? next === 2 : next > step || all.length !== shown.length || all.some((p, i) => p !== shown[i])) {
        step = next;
        await arrive(all, step);
        first();
      }
      if (step === 2) return;
      if (ready <= next) await new Promise<void>((resolve) => { heard = resolve; });
      // In the dark nobody waits for a part, and each handful costs the light of all of them.
      if (early && ready === 0 && all.length > 0 && handfuls++ > 0) await Promise.race([isClosed.promise, new Promise((resolve) => { setTimeout(resolve, HANDFUL_MS); })]);
    }
  };
  const first = Promise.withResolvers<void>();
  // Also ends when a worker breaks after the first picture: `grow` alone would wait for its pieces for ever, and See inside with it.
  const grown = Promise.all([grow(first.resolve), built]).then(() => {});
  grown.catch(first.reject);
  await (early ? first.promise : Promise.all([first.promise, shaders]));
  isHandedOver = true;
  const equipped = Promise.all([grown, equippedAll]).then(async () => {
    screens = new Screens(gpu, await Screens.pipeline(gpu), frameBuffer, SCREEN_SIZE);
    shadeScenes.clear();
  });
  /** For a body that is half there: as those above, but a share of the samples passes. */
  let leaving: { above: GPURenderPipeline; inside: GPURenderPipeline; below: GPURenderPipeline } | null = null;
  const prepared = equipped.then(async () => {
    const leave = (MIRRORED: number, INTERIOR: number) => make('leaving_vertex', 'leaving_surface', [SURFACE, LIT], MIRRORED, { ...drawing, primitive: { cullMode: MIRRORED ? 'front' : 'back' } }, CORNER_BUFFERS, INTERIOR);
    const [below, above, inside] = await Promise.all([leave(1, 0), leave(0, 0), leave(0, 1)]);
    for (const p of [below, above, inside]) scenes.set(p, [bind(p, 0, { 0: frameBuffer, 6: pose }), bind(p, 1, { 5: p === below ? arrivedBelow : arrived, 20: presence })]);
    leaving = { below, above, inside };
  });
  prepared.catch((error: unknown) => console.error(error));

  /** What else is drawn over a picture in the same pass. */
  type Then = (pass: GPURenderPassEncoder) => void;
  /** Brings a smaller picture to the size of the screen; `share` of it, over what is there. */
  const stretch = (pass: GPURenderPassEncoder, picture: GPUBindGroup, share: number) => {
    pass.setPipeline(enlarge);
    pass.setBindGroup(1, picture);
    pass.setBlendConstant([share, share, share, share]);
    pass.draw(3);
  };
  const stretched = (encoder: GPUCommandEncoder, target: GPUTextureView, picture: GPUBindGroup, then?: Then) => {
    const pass = encoder.beginRenderPass({ ...timer.pass('enlarge'), colorAttachments: [{ view: target, loadOp: 'clear', storeOp: 'store' }] });
    stretch(pass, picture, 1);
    then?.(pass);
    pass.end();
  };
  /** Lays the casings over the picture as glass. */
  const layGlass = (encoder: GPUCommandEncoder, { corners, indices, parts }: Opened) => {
    const { small, size, above, textures } = drawn!;
    if (!drawn!.glass) {
      const texture = gpu.texture('nearest casing', ...size, DEPTH, GPUTextureUsage.RENDER_ATTACHMENT);
      textures.push(texture);
      drawn!.glass = { depth: texture.createView(), group: bind(glass!.shown, 1, { 2: above.depth }) };
    }
    const { depth: view, group } = drawn!.glass;
    const lay = (pipeline: GPURenderPipeline, colorAttachments: GPURenderPassColorAttachment[], ops: Pick<GPURenderPassDepthStencilAttachment, 'depthLoadOp' | 'depthStoreOp'>) => {
      const pass = encoder.beginRenderPass({ ...timer.pass(pipeline === glass!.shown ? 'glass casings' : 'nearest casing'), colorAttachments, depthStencilAttachment: { view, depthClearValue: 0, ...ops } });
      if (!scenes.has(pipeline)) scenes.set(pipeline, [bind(pipeline, 0, { 0: frameBuffer, 6: pose })]);
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, scenes.get(pipeline)![0]);
      if (pipeline === glass!.shown) pass.setBindGroup(1, group);
      for (const b of [0, 1]) pass.setVertexBuffer(b, corners[b]);
      pass.setIndexBuffer(indices, 'uint32');
      pass.drawIndexed(parts.casings.all, 1, parts.casings.first);
      pass.end();
    };
    lay(glass!.nearest, [], { depthLoadOp: 'clear', depthStoreOp: 'store' });
    lay(glass!.shown, [{ view: small, loadOp: 'load', storeOp: 'store' }], { depthLoadOp: 'load', depthStoreOp: 'discard' });
  };
  /** Shades the surfaces drawn last. */
  const shade = (encoder: GPUCommandEncoder) => {
    const { small, kinds, group } = drawn!;
    const pass = encoder.beginRenderPass({
      ...timer.pass('car shading'), colorAttachments: [{ view: small, loadOp: 'clear', storeOp: 'store' }],
      depthStencilAttachment: { view: kinds, depthLoadOp: 'clear', depthStoreOp: 'discard', depthClearValue: 0 },
    });
    for (const second of [0, 1]) {
      pass.setBindGroup(0, shadeScene(sortPixels));
      pass.setBindGroup(1, group(sortPixels));
      pass.setPipeline(sortPixels);
      pass.draw(3, 1, 0, second);
      KINDS.forEach((kind, i) => {
        // What cannot be shaded yet is dark, but the glow of the lamps lies over it, too.
        pass.setPipeline(shadeKinds[i] ?? (kind === OUTSIDE && standIn ? standIn : shadeKinds[0]!));
        pass.draw(3, 1, 0, kind * 2 + second);
      });
      if (second === 0 && isWinter) winter!.skin(pass, [PAINT, OUTSIDE]);
    }
    pass.end();
  };
  /** One triangle over the whole of `view`. */
  const fill = (encoder: GPUCommandEncoder, label: string, view: GPUTextureView, loadOp: GPULoadOp, pipeline: GPURenderPipeline, group: GPUBindGroup, scene?: GPUBindGroup, then?: Then) => {
    const pass = encoder.beginRenderPass({ ...timer.pass(label), colorAttachments: [{ view, loadOp, storeOp: 'store' }] });
    pass.setPipeline(pipeline);
    if (scene) pass.setBindGroup(0, scene);
    pass.setBindGroup(1, group);
    pass.draw(3);
    then?.(pass);
    pass.end();
  };
  /** Which of the pictures in `Kept` is the last one. */
  let newest = 0;
  /** Brings what the last frame made to the size of the screen; for `readPixels` once more, as the canvas keeps nothing to read. */
  let finish: (encoder: GPUCommandEncoder, target: GPUTextureView, then?: Then) => void = () => {};
  /** What it reads. */
  let finishes: Targets | undefined;

  /** What `view.winter` shows, once somebody has asked for it, and whether the last frame had it. */
  let winter: SmallWinter | null = null;
  let winterComes: Promise<void> | undefined;
  let isWinter = false;
  /** How much of tree and bulbs the car mirrors: with another share of them it looks different. */
  const wintry = ({ view }: FrameInput) => new Float32Array([view.winter?.tree ?? 0, view.winter?.bulbs ?? 0]);
  let mirrors = '';
  /** The picture of the car as coarse as the frame, that which trembles least. */
  let latest: GPUTextureView | undefined;
  /** By how much the last frame was shifted. */
  let shift: [number, number] = [0, 0];
  let flurry = '';
  /** Hands `view.winter` to its shaders, for the frame that is being drawn. */
  const beginWinter = (input: FrameInput) => {
    isWinter = winter !== null && input.view.winter !== undefined;
    if (!isWinter) return;
    const { above, below, size: [width, height] } = drawn!;
    winter!.begin(input, input.view.winter!, cameraFrame(input.camera, screen.width, screen.height), { ...above, depthBelow: below.depth, width, height, jitter: shift }, screen.width, screen.height);
  };
  /** Ice and snow, in the pass that brings the picture to the screen. */
  const overWinter = (pass: GPURenderPassEncoder) => { winter!.over(pass, latest!); };
  /** The finished picture once more, with the snow of this moment. */
  const drawOver = (input: FrameInput) => {
    beginWinter(input);
    timer.begin();
    const encoder = device.createCommandEncoder();
    finish(encoder, context.getCurrentTexture().createView(), overWinter);
    const readBack = timer.resolve(encoder);
    queue.submit([encoder.finish()]);
    readBack();
  };
  let lastCamera = '';
  const keepLast = (encoder: GPUCommandEncoder) => {
    before?.texture.destroy();
    const texture = device.createTexture({ label: 'before', size: [screen.width, screen.height], format: COLOR, usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING });
    finish(encoder, texture.createView());
    before = { texture, group: bind(enlarge, 1, { 0: texture.createView(), 4: linear }), since: grownS, camera: lastCamera };
  };

  let tablesFor = '';
  const standIn = await shining;
  /** When the floor's picture began to come up. */
  let mirroredAt: number | null = null;
  /** What the last frame showed. */
  let [drawnCar, drawnScreens]: [Car | null, Screens | null] = [null, null];
  /** It showed what is in the casings, and a finger reaches through them. */
  let drawnInside = false;
  const draw = (input: FrameInput) => {
    if (!targets || !car) return;
    const gone = input.presence ? input.view.body!.gone : 0;
    /** The body is on its way: what is drawn when, by which pipelines. Until those are there it leaves at once. */
    const half = gone > 0 && gone < 1 ? leaving : null;
    /** The mechanics with what is in them, as soon as the casings begin to turn to glass, and how far they have. */
    const inside = gone === 1 ? input.view.body!.inside : 0;
    const opened = inside > 0 ? insides : null;
    drawnInside = opened !== null && inside >= 0.5;
    const fading = opened && inside < 1 ? leaving : null;
    if (half && quality.leaving) onItsWay ??= targetsAt(quality.scale * quality.leaving);
    else if (onItsWay) {
      over = { from: onItsWay, since: input.timeS, camera: JSON.stringify(input.camera) };
      onItsWay = undefined;
    }
    /** How much of it is left. A camera that moves hides the change by itself. */
    const softer = over && !half && over.camera === JSON.stringify(input.camera) ? 1 - (input.timeS - over.since + 1 / 60) / GOES_OVER_S : 0;
    if (over && softer <= 0) {
      gpu.release(...over.from.textures);
      over = undefined;
    }
    const { size, below, above, cabin, image, behind, group, glow, soft } = drawn = onItsWay ?? targets;
    const [passed, left] = [input.timeS - clock, relitAt - clock];
    clock = input.timeS;
    grownS = early ? grownS + Math.min(LONGEST_S, passed) : clock;
    askedFor = input.view.light;
    if (askedFor !== bakedFor && !relighting) void orNone(relight(), undefined);
    const camera = cameraFrame(input.camera, ...size);
    const key = JSON.stringify(writeFrame(words, input, camera, ...size, lamps));
    const { body } = input.view;
    words[QUALITY_AT + 3] = bareness(body);
    words.fill(0, JITTER_AT, JITTER_AT + 2);
    queue.writeBuffer(pose, 0, input.pose);
    // The first ones, wherever the clock stood when they were built.
    if (early && !drawnCar) for (const part of came.keys()) came.set(part, grownS);
    const share = new Float32Array(PART_COUNT);
    for (const [part, at] of came) share[part] = part === PartId.LampStatic && early ? ease(Math.min(1, Math.max(0, (grownS - at) / LAMPS_RISE_S))) : Math.min(1, Math.max(0, (grownS - at) / FADE_S));
    // A lamp goes out before it leaves.
    if (input.presence) for (const part of [PartId.LampStatic, PartId.TailLamps]) share[part] *= Math.max(0, input.presence.parts[part] * 2 - 1);
    queue.writeBuffer(arrived, 0, share);
    if (mirrored) mirroredAt ??= early ? grownS : -MIRROR_S;
    const inFloor = ease(Math.min(1, (grownS - (mirroredAt ?? grownS)) / MIRROR_S));
    const shareBelow = share.map((s) => s * inFloor);
    queue.writeBuffer(arrivedBelow, 0, shareBelow);
    const uncovered = Math.min(1, gone / UNCOVERED);
    // A part that has left has no matrix to turn.
    const openness = gone > 0 ? [uncovered, uncovered, uncovered, uncovered] : [...OPENING.map((part, i) => Math.min(1, turned(part, poses, input.pose) / wide[i])), lifted(poses, input.pose)];
    const isOpen = openness.some((o) => o > AJAR);
    const bare = ease(Math.min(1, Math.max(0, (gone - BARE_FROM) / (1 - BARE_FROM))));
    // From there no pane is drawn.
    const seated = inCabin(input.camera.eye);
    const extra = isOpen || seated ? 'all' : 'shut';
    // Of the mechanics doors show nothing.
    const bay = openness[2] > AJAR || openness[3] > AJAR ? 'all' : 'shut';
    const relit = relitAt > 0;
    const moved = openness.some((o, i) => o !== lightFor[i]);
    const baring = bare !== lastBare || (bare > 0 && lightFor.length === 0);
    const { kept } = drawn;
    // A body that is half there lets a pattern of samples through, which has to stand still.
    const isAlone = half !== null || fading !== null || !kept;
    shift = [0, 0];
    if (isAlone) steady.forget();
    else {
      looks.set(words);
      looks[TIME_AT] = 0;
      looks[EXHAUST_AT] = Math.max(GLOWS_FROM_K, looks[EXHAUST_AT]);
      const next = steady.begin(camera, [looks, input.pose, share, shareBelow, wintry(input)], renewed || relit || moved || baring || owed.doors > 0 || owed.stays > 0 || car !== drawnCar || screens !== drawnScreens, ...size, screen.width / size[0], early && input.view.hall !== undefined);
      writeFrame(words, input, next.camera, ...size, lamps);
      words.set(next.jitter, JITTER_AT);
      shift = next.jitter;
      queue.writeBuffer(pastBuffer, 0, next.past);
    }
    beginWinter(input);
    const isNew = drawnCar !== null && car !== drawnCar;
    [drawnCar, drawnScreens] = [car, screens];
    renewed = false;
    queue.writeBuffer(frameBuffer, 0, words);
    timer.begin();
    // Without the body the cabin is not there either.
    if (extra === 'all' && gone < 1) screens?.draw(timer, input.live, camera);
    else screens?.drawAhead(timer, input.live);
    const encoder = device.createCommandEncoder();
    const jumped = lightFor.length === 0 || Math.abs(bare - lastBare) > JUMP || openness.some((o, i) => Math.abs(o - lightFor[i]) > JUMP);
    if (moved) owed.doors = TURNS;
    if (baring) owed.stays = TURNS;
    if (mixing.length > 0 && (relit || owed.doors > 0 || owed.stays > 0)) {
      lightFor = openness;
      lastBare = bare;
      const turns = relit || jumped ? 1 : TURNS;
      turn = (turn + 1) % turns;
      const tell = (buffer: GPUBuffer, step: number) => {
        const words = new Float32Array([...openness, step, bare, 0, 0]);
        new Uint32Array(words.buffer).set([turn, turns], 6);
        queue.writeBuffer(buffer, 0, words);
      };
      tell(openedBuffer, !relit ? 0 : left <= passed ? 1 : Math.max(1e-3, passed / left));
      tell(staysBuffer, 1);
      if (left <= passed) relitAt = 0;
      const pass = encoder.beginComputePass(timer.pass('light of the doors'));
      pass.setPipeline(mixLight);
      for (const { all, doors, stays } of mixing) {
        for (const [{ bound }, groups] of [[doors, relit ? all : owed.doors > 0 ? doors.groups : 0], [stays, owed.stays > 0 && !relit ? stays.groups : 0]] as const) {
          if (groups === 0) continue;
          pass.setBindGroup(1, bound);
          pass.dispatchWorkgroups(Math.ceil(groups / turns));
        }
      }
      pass.end();
      owed.doors = turns === 1 ? 0 : Math.max(0, owed.doors - 1);
      owed.stays = turns === 1 ? 0 : Math.max(0, owed.stays - 1);
    }
    if (opened && insideFor !== inside) {
      insideFor = inside;
      // Everywhere by the same share: nothing opens here but the casings.
      queue.writeBuffer(insidesBuffer, 0, new Float32Array([inside, inside, inside, inside, 0, 0, 0, 0]));
      queue.writeBuffer(insidesBuffer, 24, new Uint32Array([0, 1]));
      const pass = encoder.beginComputePass(timer.pass('light behind the casings'));
      pass.setPipeline(mixLight);
      for (const { groups, bound } of insides!.mixing) {
        pass.setBindGroup(1, bound);
        pass.dispatchWorkgroups(groups);
      }
      pass.end();
    }
    if (key !== tablesFor || input.view.repaint) {
      const pass = encoder.beginComputePass();
      if (key !== tablesFor) {
        tablesFor = key;
        pass.setPipeline(tables);
        tablesGroups.forEach((g, i) => pass.setBindGroup(i, g));
        pass.dispatchWorkgroups(1);
      }
      if (input.view.repaint) {
        pass.setPipeline(paints);
        paintsGroups.forEach((g, i) => pass.setBindGroup(i, g));
        pass.dispatchWorkgroups(PAINT_ROWS / 64);
      }
      pass.end();
    }
    const clear = { loadOp: 'clear', storeOp: 'store' } as const;
    const surfaces = (label: string, v: View, mesh: Drawable, draws: readonly Draw[], withFloor = false) => {
      const pass = encoder.beginRenderPass({ ...timer.pass(label), colorAttachments: [{ view: v.surfaces, ...clear }, { view: v.lits, ...clear }], depthStencilAttachment: { view: v.depth, depthLoadOp: 'clear', depthStoreOp: 'store', depthClearValue: 0 } });
      mesh.corners.forEach((b, i) => pass.setVertexBuffer(i, b));
      pass.setIndexBuffer(mesh.indices, 'uint32');
      for (const [pipeline, what, which] of draws) {
        const { first, shut, all, bare } = mesh.parts[what]!;
        const count = { shut, extra: all - shut, all, bare }[which];
        if (count === 0) continue;
        pass.setPipeline(pipeline);
        sceneOf(pipeline).forEach((g, i) => pass.setBindGroup(i, g));
        pass.drawIndexed(count, 1, which === 'extra' ? first + shut : first);
      }
      if (withFloor) {
        pass.setPipeline(floor);
        pass.setBindGroup(0, floorScene);
        pass.draw(4);
      }
      pass.end();
    };
    const cover = (label: string, target: GPUTextureView, pipeline: GPURenderPipeline) => {
      const pass = encoder.beginRenderPass({ ...timer.pass(label), colorAttachments: [{ view: target, ...clear }] });
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, shadeScene(pipeline));
      pass.setBindGroup(1, group(pipeline));
      for (const second of [0, 1]) pass.draw(3, 1, 0, second);
      pass.end();
    };
    if (half || fading) queue.writeBuffer(presence, 0, new Float32Array([...input.presence!.parts, 1e3, 1]));
    const openedBy = (stays: GPURenderPipeline, casings: GPURenderPipeline | undefined): Draw[] => [[stays, 'stays', 'all'], ...(casings ? [[casings, 'casings', 'all']] as const : [])];
    const parting = (stays: GPURenderPipeline, body: GPURenderPipeline, cabin: GPURenderPipeline | null): Draw[] =>
      half ? [[body, 'stays', 'bare'], [body, 'outside', 'all'], ...(cabin ? [[cabin, 'inside', 'all']] as const : []), [body, 'panes', 'all'], [body, 'lamps', 'all']] : [[stays, 'stays', 'bare']];
    if (quality.mirror && mirrored) {
      const { car: shown, lamps, shade } = mirrored;
      if (opened) surfaces('floor triangles', below, opened.below, openedBy(shown, fading?.below));
      else surfaces('floor triangles', below, car.below, gone > 0 ? parting(shown, half?.below ?? shown, null) : [[shown, 'stays', bay], [shown, 'outside', extra], [shown, 'panes', extra], [lamps, 'lamps', extra]]);
      cover('floor shading', image, shade);
      const pass = encoder.beginComputePass(timer.pass('floor soft'));
      pass.setPipeline(soften);
      pass.setBindGroup(1, soft.group);
      pass.dispatchWorkgroups(Math.ceil(soft.size[0] / 8), Math.ceil(soft.size[1] / 8));
      pass.end();
    } else {
      encoder.beginRenderPass({ colorAttachments: [{ view: image, ...clear }] }).end();
    }
    const inner: Draw[] = within ? [[within.car, 'outside', 'extra'], [within.car, 'inside', 'all']] : [];
    if (opened) surfaces('car triangles', above, opened.above, openedBy(carAbove, fading?.above), true);
    else surfaces('car triangles', above, car.above, gone > 0 ? parting(carAbove, half?.above ?? carAbove, half?.inside ?? null) : [[carAbove, 'stays', bay], [carAbove, 'outside', 'shut'], ...(extra === 'all' ? inner : []), ...(seated ? [] : [[carAbove, 'panes', extra]] as const), [lampsAbove, 'lamps', extra]], true);
    if (within && car.above.parts.cabin.shut > 0 && !seated && gone === 0) {
      surfaces('cabin triangles', cabin, car.above, [[carAbove, 'cabin', 'shut']]);
      cover('cabin shading', behind, within.shade);
    }
    const shining = encoder.beginRenderPass({ ...timer.pass('glow lamps'), colorAttachments: [{ view: glow.lamps.drawn, resolveTarget: glow.lamps.resolved, loadOp: 'clear', storeOp: 'discard' }], depthStencilAttachment: { view: glow.lamps.depth, depthLoadOp: 'clear', depthStoreOp: 'discard', depthClearValue: 0 } });
    if (car.above.parts.lamps.shut > 0 && gone < 1) {
      const { corners, indices, parts } = car.above;
      shining.setPipeline(lampsBright);
      shining.setBindGroup(0, brightScene);
      shining.setBindGroup(1, glow.lamps.group);
      corners.forEach((b, i) => shining.setVertexBuffer(i, b));
      shining.setIndexBuffer(indices, 'uint32');
      shining.drawIndexed(parts.lamps.shut, 1, parts.lamps.first);
    }
    shining.end();
    const spreading = encoder.beginComputePass(timer.pass('glow'));
    glow.steps.forEach(([pipeline, group], i) => {
      spreading.setPipeline(pipeline);
      spreading.setBindGroup(i === 0 ? 1 : 0, group);
      spreading.dispatchWorkgroups(Math.ceil(glow.size[0] / 8), Math.ceil(glow.size[1] / 8));
    });
    spreading.end();
    const canvasView = context.getCurrentTexture().createView();
    lastCamera = JSON.stringify(input.camera);
    // While the lamps come up there is nothing else to be seen.
    if (early && isNew && finishes === drawn && input.view.hall && grownS - (came.get(PartId.LampStatic) ?? grownS) > LAMPS_RISE_S) {
      keepLast(encoder);
    }
    shade(encoder);
    if (opened) layGlass(encoder, opened.above);
    if (isWinter) winter!.clear(encoder, timer);
    if (isAlone || !kept) {
      const { stretch: small } = drawn;
      latest = drawn.small;
      finish = (to, target, then) => stretched(to, target, small, then);
    } else if (steady.still > 0) {
      if (steady.adds) fill(encoder, 'frames at rest', kept.sum, steady.still === 1 ? 'clear' : 'load', addUp, kept.addUp, addUpScene);
      const picture = kept.pictures[newest];
      latest = picture.view;
      finish = (to, target, then) => fill(to, 'enlarge', target, 'clear', settled, picture.settled, undefined, then);
    } else {
      newest = 1 - newest;
      const picture = kept.pictures[newest];
      fill(encoder, 'follow', picture.view, 'clear', follow, picture.follow, followScene);
      latest = picture.view;
      finish = (to, target, then) => stretched(to, target, picture.stretch, then);
    }
    const settling = before && before.camera === lastCamera ? 1 - ease(Math.min(1, (grownS - before.since) / SETTLES_S)) : 0;
    // All in one pass: a second one has to read the canvas again, and with Winter in it the OnePlus put every tile of it in the wrong place.
    finish(encoder, canvasView, (pass) => {
      if (over) stretch(pass, over.from.stretch, softer);
      if (before && settling > 0) stretch(pass, before.group, settling);
      if (isWinter) overWinter(pass);
    });
    finishes = drawn;
    const readBack = timer.resolve(encoder);
    queue.submit([encoder.finish()]);
    readBack();
    if (before && settling === 0) {
      before.texture.destroy();
      before = undefined;
    }
  };

  const cursor = gpu.buffer('cursor', 16, UNIFORM);
  let pickGroups: GPUBindGroup[] | null = null;
  const under = gpu.texture('under the cursor', 1, 1, PICKED, GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC);
  const underDepth = gpu.texture('under the cursor, depth', 1, 1, DEPTH, GPUTextureUsage.RENDER_ATTACHMENT);
  /** In the frame drawn last. `x`, `y`: 0..1 from the upper left corner. */
  const pick = async (x: number, y: number, eye: readonly number[], bodyThere: boolean): Promise<PickResult | null> => {
    if (!car || !picking) return null;
    pickGroups ??= [bind(picking, 0, { 0: frameBuffer, 6: pose }), bind(picking, 1, { 18: cursor })];
    queue.writeBuffer(cursor, 0, new Float32Array([x * 2 - 1, 1 - y * 2, 0, 0]));
    const staging = device.createBuffer({ size: 256, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
    const encoder = device.createCommandEncoder();
    const pass = encoder.beginRenderPass({ colorAttachments: [{ view: under.createView(), loadOp: 'clear', storeOp: 'store' }], depthStencilAttachment: { view: underDepth.createView(), depthLoadOp: 'clear', depthStoreOp: 'discard', depthClearValue: 0 } });
    pass.setPipeline(picking);
    pickGroups.forEach((g, i) => pass.setBindGroup(i, g));
    const shownCar: Drawable = drawnInside && !bodyThere ? insides!.above : car.above;
    pass.setVertexBuffer(0, shownCar.corners[0]);
    pass.setIndexBuffer(shownCar.indices, 'uint32');
    for (const what of bodyThere ? [...(inCabin(eye) ? [] : ['panes'] as const), 'stays', 'outside', 'lamps', 'inside'] as const : ['stays'] as const) {
      const { first, all, bare } = shownCar.parts[what]!;
      const count = bodyThere ? all : bare;
      if (count > 0) pass.drawIndexed(count, 1, first);
    }
    pass.end();
    encoder.copyTextureToBuffer({ texture: under }, { buffer: staging, bytesPerRow: 256 }, [1, 1]);
    queue.submit([encoder.finish()]);
    await staging.mapAsync(GPUMapMode.READ);
    const bytes = staging.getMappedRange().slice(0, 16);
    staging.destroy();
    const position = [...new Float32Array(bytes, 0, 3)] as [number, number, number];
    const kind = new Uint32Array(bytes)[3];
    // Where nothing is, all is zero; the car never reaches that point.
    if (position.every((c) => c === 0)) return null;
    return { part: partOf(kind), material: materialOf(kind), position, distance: Math.hypot(...position.map((c, i) => c - eye[i])) };
  };

  const watch = new Watch();
  let [rests, drifts, stirred] = [false, false, false];
  /** Whether what the last frame showed is all there is to show. */
  const isFinished = () => steady.isDone && !renewed && !relighting && relitAt === 0 && !over && !before && car === drawnCar && screens === drawnScreens && screens?.isAhead !== false;
  const { info } = gpu.adapter;
  const renderer: PageRenderer = {
    adapterDescription: `${info.vendor} ${info.architecture} ${info.description}`.trim(),
    resize(width, height) {
      screen = { width, height };
      allocate();
    },
    frame: draw,
    show(input) {
      const lastFlurry = flurry;
      flurry = JSON.stringify(input.view.winter) ?? '';
      const lastMirrors = mirrors;
      mirrors = wintry(input).join();
      const isStill = !watch.changed(input) && isFinished() && !stirred && mirrors === lastMirrors;
      const isSame = flurry === lastFlurry;
      drifts = isStill && !isSame && flurry !== '' && isWinter;
      rests = isStill && isSame;
      stirred = false;
      if (drifts) drawOver(input);
      else if (!rests) draw(input);
      return !rests;
    },
    get rests() { return rests; },
    get drifts() { return drifts; },
    stir() { stirred = true; },
    setQuality(next) {
      const resized = next.scale !== quality.scale || next.leaving !== quality.leaving;
      if (next.mirror !== quality.mirror) renewed = true;
      quality = next;
      if (!resized) return;
      if (finishes && finishes === drawn) {
        const encoder = device.createCommandEncoder();
        keepLast(encoder);
        queue.submit([encoder.finish()]);
      }
      const last = before;
      before = undefined;
      allocate();
      before = last;
    },
    complete: prepared,
    prepareWinter: (progress = () => {}) => winterComes ??= Promise.all([import('../winter/small'), prepared]).then(async ([module]) => {
      const layout = device.createBindGroupLayout({ entries: ([[0, 'uniform'], [6, 'read-only-storage'], [7, 'read-only-storage']] as const).map(([binding, type]) => ({ binding, visibility: GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT | GPUShaderStage.COMPUTE, buffer: { type } })) });
      const bindings = device.createBindGroup({ layout, entries: ([[0, frameBuffer], [6, pose], [7, materials]] as const).map(([binding, buffer]) => ({ binding, resource: { buffer } })) });
      const [buffer] = car!.above.corners;
      winter = await module.SmallWinter.create(gpu, { format: COLOR, kinds: KIND, scene: { layout, bindings }, corners: { entry: 'scan_small', count: buffer.size / 8, buffer } }, progress);
      renewed = true;
    }).catch((error: unknown) => { winterComes = undefined; throw error; }),
    live: true,
    bringInside,
    improve() {},
    improving: false,
    get baking() { return bakedFor !== askedFor; },
    /** New light has faded in with the next frame. */
    restart() {
      steady.forget();
      if (relitAt > 0) relitAt = Number.MIN_VALUE;
    },
    finished: () => queue.onSubmittedWorkDone().then(() => undefined),
    async readPixels() {
      const { width, height } = screen;
      const stride = Math.ceil((width * 4) / 256) * 256;
      const staging = device.createBuffer({ size: stride * height, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
      const encoder = device.createCommandEncoder();
      const picture = device.createTexture({ size: [width, height], format: COLOR, usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC });
      const target = picture.createView();
      finish(encoder, target, isWinter ? overWinter : undefined);
      encoder.copyTextureToBuffer({ texture: picture }, { buffer: staging, bytesPerRow: stride }, [width, height]);
      queue.submit([encoder.finish()]);
      await staging.mapAsync(GPUMapMode.READ);
      const mapped = new Uint8Array(staging.getMappedRange());
      const data = new Uint8ClampedArray(width * height * 4);
      for (let y = 0; y < height; y++) data.set(mapped.subarray(y * stride, y * stride + width * 4), y * width * 4);
      staging.destroy();
      picture.destroy();
      return { width, height, data };
    },
    pick: (x, y, input) => pick(x, y, input.camera.eye, !input.presence),
    stats: () => ({ gpuMs: timer.gpuMs, allocatedBytes: gpu.allocatedBytes, spp: 0 }),
  };
  return {
    renderer,
    scene: {
      ranges: pieces.ranges,
      get vertexCount() { return car!.above.corners[1].size / 4; },
      get triangleCount() { return car!.above.indices.size / 12; },
      improvable: false,
      improve: () => Promise.resolve(),
    },
  };
}
