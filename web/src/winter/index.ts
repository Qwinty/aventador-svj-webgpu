// Winter: black ice, bulbs along the edges of the car, a tree of light, snow, and studs in its tyres. All of it is laid over the
// finished picture by pipelines of its own; see winter.wgsl. Nothing of this is loaded, compiled or on the graphics card until
// somebody asks for it: import it with `import()`.
import type { FrameInput, Vec3, WinterAmounts } from '../contracts';
import type { BindingKind, FrameTimer, Gpu } from '../gpu/device';
import { openingOf, type CameraFrame } from '../gpu/math';
import { bulbsAlong, LINES, SLICES, studsOf, type Places } from './places';
import { cracksCode, edgesCode } from './shaders';

export { winterCode } from './shaders';

const UNIFORM_BYTES = 208;
/** Pixels of the texture of cracks each way, and in how many pieces each way it is drawn: nothing may hold up a frame. */
const CRACKS = 2048;
const PIECES = 4;
const AT_ONCE = 4;
const FLAKES = 2200;
/** Of them, where the picture is drawn coarser than the screen. */
const FEWER = 0.6;
/** Metres from where the ice begins to its farthest end. */
const REACH = 15;
/** Where the first flake lands (x, z), if nobody says so. */
const LAND = [1.4, 2.75] as const;
const smooth = (x: number) => { const t = Math.min(Math.max(x, 0), 1); return t * t * (3 - 2 * t); };
/** The middle of the tree on the floor (x, z) in a picture of this shape: beside the tail where the first view has room for all of it,
 * in a narrower one behind it. */
export function treeAt(aspect: number): readonly [number, number] {
  const narrow = Math.min(Math.max((1.75 - aspect) / 0.3, 0), 1);
  return [0.5 - 0.55 * narrow, -3.5 + 0.05 * narrow];
}
/** Half the width and the length of the car. */
const CAR = [1.05, 2.35] as const;
/** How much of the tree stays for an eye here: it winds itself down where it would stand before the car. Nowhere else is there a place for
 * it that the first view shows whole and the side view not at all. */
export function treeLeft([x, , z]: Vec3, [tx, tz]: readonly [number, number]): number {
  const far = Math.hypot(x, z);
  const [ax, az] = [-x / far, -z / far];
  const seen = (px: number, pz: number) => [(px - x) * ax + (pz - z) * az, (px - x) * az - (pz - z) * ax] as const;
  const [ahead, beside] = seen(tx, tz);
  // Where the outline of the car ends on that side at the distance of the tree, and half the tree beside it.
  const corners = [-1, 1].flatMap((side) => [-1, 1].map((end) => seen(side * CAR[0], end * CAR[1])));
  const room = Math.max(...corners.map(([deep, aside]) => (Math.sign(beside) * aside * ahead) / Math.max(deep, 0.5))) + 0.3;
  // From inside the car nothing stands before it.
  return 1 - smooth(far - 2.4) * smooth((far - ahead - 1) / 1.2) * smooth((room + 0.5 - Math.abs(beside)) / 0.5);
}
/** Pieces of the tree: 8 turns of 40, a ring of 32, rod and top; and of the wire between two bulbs. */
const TREE = 8 * 40 + 32 + 2;
const SAG = 5;

/** A renderer, as far as Winter knows it. The small one has its own way to draw all this: small.ts. */
export interface Host {
  code: string;
  /** Of the pictures. */
  format: GPUTextureFormat;
  /** Its frame, pose and materials, bound as common.wgsl has them. */
  scene: { layout: GPUBindGroupLayout; bindings: GPUBindGroup };
  /** What the frame hands over: three pictures, bound from 2 on. */
  pictures: readonly BindingKind[];
  /** Entry of edges.wgsl that reads its corners, and how many there are. `buffer`: they are not part of the scene. */
  corners: { entry: 'scan' | 'scan_small'; count: number; buffer?: GPUBuffer };
}
/** The picture that Winter is laid over: what it shows where, as in `Host.pictures`, and how it was drawn. `coarse`: with fewer flakes. */
export interface Under { pictures: readonly GPUTextureView[]; width: number; height: number; jitter: readonly [number, number]; coarse: boolean }

/** The numbers of the kinds in winter.wgsl. They are one pipeline, because each takes its share of the browser's store of shaders. */
const Kind = { stud: 0, tree: 1, wire: 2, bulb: 3, flake: 4, star: 5 } as const;
export const LAID: GPUBlendState = { color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' }, alpha: { srcFactor: 'zero', dstFactor: 'one' } };

interface Placed { buffer: GPUBuffer; count: number }
/** What both renderers draw it with. */
export interface Common { uniform: GPUBuffer; samplers: readonly [sharp: GPUSampler, plain: GPUSampler]; cracks: GPUTexture; bulbs: Placed; studs: Placed }
interface Made { layout: GPUBindGroupLayout; ground: GPURenderPipeline; things: GPURenderPipeline }

/** Works beside the page: every step is a small one. */
export async function commonOf(gpu: Gpu, host: Pick<Host, 'scene' | 'corners'>, step: () => void): Promise<Common> {
  const sampler = (maxAnisotropy: number) => gpu.device.createSampler({ addressModeU: 'repeat', addressModeV: 'repeat', magFilter: 'linear', minFilter: 'linear', mipmapFilter: 'linear', maxAnisotropy });
  const placed = (label: string, { words, count }: Places): Placed => ({ buffer: gpu.buffer(label, words.byteLength, GPUBufferUsage.STORAGE, words), count });
  const [cracks, [bulbs, studs]] = await Promise.all([crackedIce(gpu, step), farthest(gpu, host).then((found) => { step(); return [bulbsAlong(found), studsOf(found)] as const; })]);
  return { uniform: gpu.buffer('winter', UNIFORM_BYTES, GPUBufferUsage.UNIFORM), samplers: [sampler(4), sampler(1)], cracks, bulbs: placed('bulbs', bulbs), studs: placed('studs', studs) };
}
/** Hears of the steps of `commonOf` and `more` others. */
export const steps = (more: number, progress: (share: number) => void) => {
  let done = 0;
  return () => { progress(++done / (PIECES * PIECES + 1 + more)); };
};

/** What of Winter there is for this eye, once the tree has made room for the car and the body has taken the bulbs along. */
export interface There { winter: WinterAmounts; tree: number; bulbs: number }
/** Hands the frame to the shaders: `Winter` in winter.wgsl. `width`, `height`: of the picture that all of it is laid over. */
export function describe(gpu: Gpu, { uniform }: Common, input: FrameInput, winter: WinterAmounts, camera: CameraFrame, under: Pick<Under, 'width' | 'height' | 'jitter'>, width: number, height: number): There {
  const { light, body, lens } = input.view;
  const [radius, focus] = openingOf(lens, camera);
  const lit = (winter.hall ?? 1) * (light === 'dusk' ? 0.4 : 1);
  const at = treeAt(width / height);
  const tree = winter.tree * treeLeft(camera.eye, at);
  // The bulbs are gone before the body leaves.
  const solid = 1 - smooth((body?.gone ?? 0) * 4);
  const bulbs = winter.bulbs * solid;
  const w = new Float32Array(UNIFORM_BYTES / 4);
  w.set(camera.viewProjection);
  w.set([
    ...camera.eye, camera.pixelAngle, ...camera.right, winter.clock ?? input.timeS, ...camera.up, winter.ice < 1 ? winter.ice * (REACH + 1) - 1 : 2 * REACH, ...camera.forward, winter.snow,
    width, height, bulbs, tree, winter.studs * (1 - smooth((Math.abs(input.live.speedKmh) - 2) / 8)), lit, 1, 16, under.width, under.height, ...under.jitter,
    ...(winter.land ?? LAND), winter.star ?? -1, solid, radius, radius > 0 ? 1 / focus : 0, ...at,
  ], 16);
  gpu.device.queue.writeBuffer(uniform, 0, w);
  return { winter, tree, bulbs };
}

/** What stands and hangs in the air, and the studs, by the pipeline of `thing`. */
export function drawThings(pass: GPURenderPassEncoder, { studs, bulbs }: Common, there: There, coarse: boolean): void {
  const { winter } = there;
  // One over the other in this order.
  const run = (kind: keyof typeof Kind, count: number, amount: number) => { if (amount > 0) pass.draw(4, count, 0, Kind[kind] << 16); };
  run('stud', studs.count, winter.studs);
  run('tree', TREE, there.tree);
  run('wire', (bulbs.count - 1) * SAG, there.bulbs);
  run('bulb', bulbs.count * 2, there.bulbs);
  run('flake', Math.round(FLAKES * (coarse ? FEWER : 1)), winter.snow);
  run('star', 2, (winter.star ?? -1) + 1);
}

export class Winter {
  private target?: GPUTexture;

  private constructor(private readonly gpu: Gpu, private readonly host: Host, private readonly common: Common, private readonly made: Made) {}

  static async create(gpu: Gpu, host: Host, progress: (share: number) => void): Promise<Winter> {
    const { device } = gpu;
    const step = steps(2, progress);
    const layout = gpu.layout('winter', GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT, ['uniform', 'textureUnfilterable', ...host.pictures, 'textureArray', 'sampler', 'read', 'read', 'sampler']);
    const both = device.createPipelineLayout({ bindGroupLayouts: [host.scene.layout, layout] });
    const module = gpu.module('winter', host.code);
    const pipeline = async (name: string, vertex: string, topology: GPUPrimitiveTopology, blend?: GPUBlendState) => {
      const made = await device.createRenderPipelineAsync({
        label: `winter: ${name}`, layout: both, primitive: { topology }, vertex: { module, entryPoint: vertex }, fragment: { module, entryPoint: name, targets: [{ format: host.format, blend }] },
      });
      step();
      return made;
    };
    const [common, ground, things] = await Promise.all([commonOf(gpu, host, step), pipeline('ground', 'whole', 'triangle-list'), pipeline('thing', 'thing_corner', 'triangle-strip', LAID)]);
    return new Winter(gpu, host, common, { layout, ground, things });
  }

  resize(): void {
    this.gpu.release(this.target);
    this.target = undefined;
  }

  /** `picture`, `width` by `height` pixels, with winter over it, in a texture of its own. */
  draw(encoder: GPUCommandEncoder, timer: FrameTimer, input: FrameInput, winter: WinterAmounts, camera: CameraFrame, under: Under, picture: GPUTextureView, width: number, height: number): GPUTextureView {
    const { gpu, common, made, host } = this;
    const out = (this.target ??= gpu.texture('winter', width, height, host.format, GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT)).createView();
    const there = describe(gpu, common, input, winter, camera, under, width, height);
    const pass = encoder.beginRenderPass({ ...timer.pass('winter'), colorAttachments: [{ view: out, loadOp: 'clear', storeOp: 'store' }] });
    pass.setBindGroup(0, host.scene.bindings);
    pass.setBindGroup(1, gpu.bind('winter', made.layout, [common.uniform, picture, ...under.pictures, common.cracks.createView(), common.samplers[0], common.bulbs.buffer, common.studs.buffer, common.samplers[1]]));
    pass.setPipeline(made.ground);
    pass.draw(3);
    pass.setPipeline(made.things);
    drawThings(pass, common, there, under.coarse);
    pass.end();
    return out;
  }
}

/** A hidden page draws none, and need not hurry. */
const nextPicture = () => new Promise((resolve) => { requestAnimationFrame(resolve); });

/** The texture of cracks, a piece at a time. */
async function crackedIce(gpu: Gpu, step: () => void): Promise<GPUTexture> {
  const { device } = gpu;
  const pipeline = await device.createComputePipelineAsync({ label: 'cracks', layout: 'auto', compute: { module: gpu.module('cracks', cracksCode), entryPoint: 'crack' } });
  const levels = Math.log2(CRACKS) + 1;
  const texture = gpu.texture('cracks', CRACKS, CRACKS, 'rgba8unorm', GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.STORAGE_BINDING, { mips: levels, layers: 2 });
  const level = (baseMipLevel: number) => texture.createView({ dimension: '2d-array', baseMipLevel, mipLevelCount: 1 });
  const [drawn, halved] = [0, 1].map((coarser) => gpu.buffer('cracks', 16, GPUBufferUsage.UNIFORM, new Float32Array([CRACKS, 9, 3, coarser])));
  const smoothly = device.createSampler({ minFilter: 'linear', magFilter: 'linear' });
  const corner = gpu.buffer('cracks', 16, GPUBufferUsage.UNIFORM);
  const draw = (encoder: GPUCommandEncoder, sizes: GPUBuffer, finer: number, into: number, side: number) => {
    const pass = encoder.beginComputePass();
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, gpu.bind('cracks', pipeline.getBindGroupLayout(0), [sizes, level(finer), level(into), corner, smoothly]));
    pass.dispatchWorkgroups(Math.ceil(side / 8), Math.ceil(side / 8));
    pass.end();
  };
  const side = CRACKS / PIECES;
  // One with each picture. A few may be under way: each waits for all pictures that the card still has before it.
  const drawnPieces: Promise<void>[] = [];
  for (let i = 0; i < PIECES * PIECES; i++) {
    device.queue.writeBuffer(corner, 0, new Uint32Array([(i % PIECES) * side, Math.floor(i / PIECES) * side]));
    const encoder = device.createCommandEncoder();
    // A level that is not being drawn has to stand in for `finer`.
    draw(encoder, drawn, 1, 0, side);
    device.queue.submit([encoder.finish()]);
    drawnPieces.push(device.queue.onSubmittedWorkDone().then(step));
    await drawnPieces[i - AT_ONCE];
    await nextPicture();
  }
  await Promise.all(drawnPieces);
  device.queue.writeBuffer(corner, 0, new Uint32Array(2));
  const encoder = device.createCommandEncoder();
  for (let i = 1; i < levels; i++) { draw(encoder, halved, i - 1, i, CRACKS >> i); }
  device.queue.submit([encoder.finish()]);
  await device.queue.onSubmittedWorkDone();
  gpu.release(drawn, halved, corner);
  return texture;
}

/** How far out the body reaches along the edges that carry bulbs; see edges.wgsl. */
async function farthest(gpu: Gpu, { scene, corners: { entry, count, buffer } }: Pick<Host, 'scene' | 'corners'>): Promise<Uint32Array> {
  const { device } = gpu;
  const { STORAGE, UNIFORM, COPY_SRC, COPY_DST, MAP_READ } = GPUBufferUsage;
  const layout = gpu.layout('edges', GPUShaderStage.COMPUTE, ['write', 'uniform', ...(buffer ? ['read'] as const : [])]);
  const pipeline = await gpu.compute('edges', gpu.module('edges', edgesCode), entry, [scene.layout, layout]);
  const size = LINES * SLICES * 4;
  const found = gpu.buffer('edges', size, STORAGE | COPY_SRC);
  const span = gpu.buffer('span', 16, UNIFORM, new Uint32Array([0, count, 0, 0]));
  const staging = device.createBuffer({ size, usage: COPY_DST | MAP_READ });
  const encoder = device.createCommandEncoder();
  const pass = encoder.beginComputePass();
  pass.setPipeline(pipeline);
  pass.setBindGroup(0, scene.bindings);
  pass.setBindGroup(1, gpu.bind('edges', layout, [found, span, ...(buffer ? [buffer] : [])]));
  pass.dispatchWorkgroups(Math.ceil(count / 256));
  pass.end();
  encoder.copyBufferToBuffer(found, 0, staging, 0, size);
  device.queue.submit([encoder.finish()]);
  await staging.mapAsync(GPUMapMode.READ);
  const words = new Uint32Array(staging.getMappedRange().slice(0));
  staging.destroy();
  gpu.release(found, span);
  return words;
}
