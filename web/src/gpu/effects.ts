// What hangs in the air around the car, in one half-resolution layer that the picture stage lays over the image:
// exhaust vapour and flames, the glow of the low beams and of the lamps in the cabin, and the light in the beams' air. A frame that shows none of it runs no pass and hands on no layer.
import { DARK_K, smokeOf } from '../brakes';
import type { FrameInput, Vec3 } from '../contracts';
import { PartId } from '../generated/abi';
import type { FrameTimer, Gpu } from './device';
import { glows } from './frame';
import { outOfView, type CameraFrame } from './math';
import type { RealtimeFrame } from './realtime';
import type { Scene } from './scene';
import { source } from './shaders';
import { FLAME_FLOATS, Flames } from './flames';
import { MAX_PUFFS, PUFF_FLOATS, Vapour, type Smoking } from './vapour';

const FORMAT: GPUTextureFormat = 'rgba16float';
const CLOUD_SIZE = 128;
const IDENTITY = new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);

/** Tileable cloud noise, four octaves in every channel. */
function clouds(): Uint8Array<ArrayBuffer> {
  const hash = (x: number, y: number, k: number) => {
    let h = Math.imul(x, 0x9e3779b1) ^ Math.imul(y, 0x85ebca77) ^ Math.imul(k, 0xc2b2ae3d);
    h = Math.imul(h ^ (h >>> 15), 0x2c1b3c6d);
    h = Math.imul(h ^ (h >>> 12), 0x297a2d39);
    return ((h ^ (h >>> 15)) >>> 0) / 0x100000000;
  };
  const ease = (t: number) => t * t * t * (t * (t * 6 - 15) + 10);
  const octave = (x: number, y: number, cells: number, k: number) => {
    const [u, v] = [(x / CLOUD_SIZE) * cells, (y / CLOUD_SIZE) * cells];
    const [i, j] = [Math.floor(u), Math.floor(v)];
    const [a, b] = [ease(u - i), ease(v - j)];
    const at = (di: number, dj: number) => hash((i + di) % cells, (j + dj) % cells, k);
    return (at(0, 0) * (1 - a) + at(1, 0) * a) * (1 - b) + (at(0, 1) * (1 - a) + at(1, 1) * a) * b;
  };
  const data = new Uint8Array(CLOUD_SIZE * CLOUD_SIZE * 4);
  for (let i = 0; i < data.length; i++) {
    const [x, y, channel] = [(i >> 2) % CLOUD_SIZE, Math.floor((i >> 2) / CLOUD_SIZE), i & 3];
    let sum = 0;
    for (let o = 0; o < 4; o++) sum += octave(x, y, 4 << o, channel * 8 + o) * 0.5 ** (o + 1);
    data[i] = Math.min(255, Math.max(0, ((sum / 0.9375 - 0.5) * 1.5 + 0.5) * 255));
  }
  return data;
}

/** Where the air in the beams can be seen to glow; see `beams_in_air`. */
const BEAMS: Box = [[-3.2, 0, 1.9], [3.2, 0.75, 8]];
/** Around both flames; lumps per flame as in flame.wgsl. */
const FIRE: Box = [[-0.38, 0.5, -2.62], [0.38, 0.75, -2.2]];
const FLAME_LUMPS = 11;
/** Bytes of flare.wgsl `Seen` for the low beams, their mirror images and the lamps in the cabin's roof. */
const SIGHT_BYTES = 6 * 8;
/** Around the lamps in the roof with their glow; from above the console nobody sees into them. */
const ROOF_LAMPS: Box = [[-0.12, 0.96, 0.32], [0.12, 1.12, 0.48]];
const ROOF_LAMPS_Y = 1.06;
/** Instances of the roof lamps: two glows, two ghosts, after those of the low beams. */
const ROOF_FLARES = 4;
/** Rays look for the lamps in every so many frames. */
const LOOK_EVERY = 4;
const GLOWS = 4;
const GHOSTS = 8;

/** Upper end of the pads of the left wheels in the pose at rest: behind the axle in front, ahead of it at the rear. */
const PADS: readonly Vec3[] = [[0.89, 0.41, 1.20], [0.88, 0.45, -1.21]];
/** Where the pads of all four wheels are now, and how much they smoke. */
function smoking({ pose, live }: Pick<FrameInput, 'pose' | 'live'>): Smoking[] {
  return [0, 1, 2, 3].flatMap((corner) => {
    const [amount, m] = [smokeOf(live.discsK[corner >> 1], live.brake), (PartId.Upright + corner) * 16];
    if (amount === 0 || pose[m + 15] === 0) return [];
    const side = corner % 2 === 0 ? 1 : -1;
    const [x, y, z] = PADS[corner >> 1];
    return [{ side, amount, at: [0, 1, 2].map((i) => pose[m + i] * x * side + pose[m + 4 + i] * y + pose[m + 8 + i] * z + pose[m + 12 + i]) as Vec3 }];
  });
}

type Box = [lo: [number, number, number], hi: [number, number, number]];
const inView = (m: Float32Array, [lo, hi]: Box) => !outOfView(m, IDENTITY, 0, lo, hi);

interface FlarePipelines { sight: GPUComputePipeline; follow: GPUComputePipeline; air: GPURenderPipeline; flare: GPURenderPipeline; writing: GPUBindGroupLayout; reading: GPUBindGroupLayout }

export class Effects {
  private readonly vapour = new Vapour();
  private readonly flames = new Flames();
  private readonly burning = new Float32Array(2 * FLAME_FLOATS);
  private readonly fires: GPUBuffer;
  private readonly words = new Float32Array(MAX_PUFFS * PUFF_FLOATS);
  private readonly puffs: GPUBuffer;
  private readonly clouds: GPUTextureView;
  private readonly repeat: GPUSampler;
  private readonly sight: GPUBuffer;
  private readonly noDepth: GPUTextureView;
  private layer?: GPUTexture;
  private looks = 0;
  /** The last frame showed vapour, smoke or fire, which move by themselves, or a disc that glows and cools. */
  stirring = false;
  private size = { width: 0, height: 0 };

  static async create(gpu: Gpu, scene: Scene): Promise<Effects> {
    const layout = gpu.layout('vapour', GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT, ['read', 'texture', 'sampler', 'depthMs', 'textureUnfilterable', 'uniform']);
    const module = gpu.module('vapour', source('vapour'));
    const over: GPUBlendComponent = { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' };
    const hanging = (vertex: string, fragment: string) => gpu.device.createRenderPipelineAsync({
      label: 'vapour',
      layout: gpu.device.createPipelineLayout({ bindGroupLayouts: [scene.layout, layout] }),
      vertex: { module, entryPoint: vertex },
      fragment: { module, entryPoint: fragment, targets: [{ format: FORMAT, blend: { color: over, alpha: over } }] },
      primitive: { topology: 'triangle-strip' },
    });
    const flareModule = gpu.module('flare', source('flare'));
    const writing = gpu.layout('lamp sight', GPUShaderStage.COMPUTE, ['write']);
    // Bindings 1 and 2; the first one belongs to the pass that looks for the lamps.
    const reading = gpu.device.createBindGroupLayout({
      label: 'flare',
      entries: [
        { binding: 1, visibility: GPUShaderStage.VERTEX, buffer: { type: 'read-only-storage' } },
        { binding: 2, visibility: GPUShaderStage.FRAGMENT, texture: { sampleType: 'depth', multisampled: true } },
      ],
    });
    // The path tracer finds the light in the air itself: while its picture comes in, this one goes by the blend constant.
    const thinned: GPUBlendComponent = { srcFactor: 'constant', dstFactor: 'one-minus-src-alpha' };
    const added = (vertex: string, fragment: string, topology: GPUPrimitiveTopology, color = over) => gpu.device.createRenderPipelineAsync({
      label: 'flare',
      layout: gpu.device.createPipelineLayout({ bindGroupLayouts: [scene.layout, reading] }),
      vertex: { module: flareModule, entryPoint: vertex },
      fragment: { module: flareModule, entryPoint: fragment, targets: [{ format: FORMAT, blend: { color, alpha: over } }] },
      primitive: { topology },
    });
    const [vapour, flame, sight, follow, air, flare] = await Promise.all([
      hanging('puff_vertex', 'puff_light'), hanging('flame_vertex', 'flame_lit'),
      gpu.compute('lamp sight', flareModule, 'look_for_lamps', [scene.layout, writing]), gpu.compute('lamp sight', flareModule, 'follow_lamps', [scene.layout, writing]),
      added('air_vertex', 'air_light', 'triangle-list', thinned), added('flare_vertex', 'flare_light', 'triangle-strip'),
    ]);
    return new Effects(gpu, scene, layout, vapour, flame, { sight, follow, air, flare, writing, reading });
  }

  private constructor(private readonly gpu: Gpu, private readonly scene: Scene, private readonly layout: GPUBindGroupLayout, private readonly drawVapour: GPURenderPipeline, private readonly drawFlame: GPURenderPipeline, private readonly lamps: FlarePipelines) {
    this.puffs = gpu.buffer('puffs', this.words.byteLength, GPUBufferUsage.STORAGE);
    this.fires = gpu.buffer('flames', this.burning.byteLength, GPUBufferUsage.UNIFORM);
    this.sight = gpu.buffer('lamp sight', SIGHT_BYTES, GPUBufferUsage.STORAGE);
    this.noDepth = gpu.texture('no depth', 1, 1, 'depth32float', GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT, { samples: 4 }).createView();
    const texture = gpu.texture('clouds', CLOUD_SIZE, CLOUD_SIZE, 'rgba8unorm', GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST);
    gpu.device.queue.writeTexture({ texture }, clouds(), { bytesPerRow: CLOUD_SIZE * 4 }, [CLOUD_SIZE, CLOUD_SIZE]);
    this.clouds = texture.createView();
    this.repeat = gpu.device.createSampler({ magFilter: 'linear', minFilter: 'linear', addressModeU: 'repeat', addressModeV: 'repeat' });
  }

  resize(width: number, height: number): void {
    if (width === this.size.width && height === this.size.height) return;
    this.gpu.release(this.layer);
    this.layer = undefined;
    this.size = { width, height };
  }

  /** Around all puffs. */
  private cloudBox(count: number): Box {
    const lo: Box[0] = [Infinity, Infinity, Infinity];
    const hi: Box[1] = [-Infinity, -Infinity, -Infinity];
    for (let i = 0; i < count; i++) {
      const at = i * PUFF_FLOATS;
      for (let k = 0; k < 3; k++) {
        const reach = 2 * (this.words[at + 3] + Math.abs(this.words[at + 4 + k]));
        lo[k] = Math.min(lo[k], this.words[at + k] - reach);
        hi[k] = Math.max(hi[k], this.words[at + k] + reach);
      }
    }
    return [lo, hi];
  }

  /** Moves on to the time of the frame; returns the levels of the flames, which light the car too. */
  update(input: FrameInput): [number, number] {
    this.vapour.update(input.timeS, input.live, smoking(input));
    this.flames.update(input.timeS, input.live);
    return this.flames.pack(this.burning);
  }

  /**
   * The layer of this frame, or null when there is nothing to see. `seen`: the real-time picture it belongs to; the
   * path tracer has none and finds the light in the air itself. `traced`: the share of its picture in this frame.
   */
  draw(encoder: GPUCommandEncoder, timer: FrameTimer, input: FrameInput, camera: CameraFrame, seen: Pick<RealtimeFrame, 'depth' | 'mirrorDistance'> | null, traced = 0, depth = seen?.depth): GPUTextureView | null {
    this.stirring = false;
    if (input.view.aov !== 'beauty') return null;
    const count = seen ? this.vapour.pack(this.words, camera.eye) : 0;
    const cloud = count > 0 ? this.cloudBox(count) : null;
    const vapour = cloud !== null && (inView(camera.viewProjection, cloud) || inView(camera.mirrorViewProjection, cloud));
    // A lamp shines to the front only, and its glow reaches as far as the lamp is out of the picture.
    const flare = input.view.headlights > 0 && camera.eye[2] > 1.5;
    const roof = input.live.cabinLight > 0 && camera.eye[1] < ROOF_LAMPS_Y && inView(camera.viewProjection, ROOF_LAMPS);
    const air = input.view.headlights > 0 && seen !== null && inView(camera.viewProjection, BEAMS);
    const fire = seen !== null && this.flames.flame !== null && (inView(camera.viewProjection, FIRE) || inView(camera.mirrorViewProjection, FIRE));
    this.stirring = vapour || fire || input.live.discsK.some((k) => k > DARK_K) || glows(input.live.exhaustK);
    if (!vapour && !flare && !roof && !air && !fire) return null;

    const { gpu, scene, lamps } = this;
    if (vapour) gpu.device.queue.writeBuffer(this.puffs, 0, this.words, 0, count * PUFF_FLOATS);
    if (fire) gpu.device.queue.writeBuffer(this.fires, 0, this.burning);
    if (flare || roof) {
      const look = encoder.beginComputePass(timer.pass('lamp sight'));
      look.setBindGroup(0, scene.bindings);
      look.setBindGroup(1, gpu.bind('lamp sight', lamps.writing, [this.sight]));
      if (this.looks++ % LOOK_EVERY === 0) {
        look.setPipeline(lamps.sight);
        look.dispatchWorkgroups(roof ? 2 : 1);
      }
      look.setPipeline(lamps.follow);
      look.dispatchWorkgroups(1);
      look.end();
    }
    this.layer ??= gpu.texture('effects', Math.ceil(this.size.width / 2), Math.ceil(this.size.height / 2), FORMAT, GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING);
    const view = this.layer.createView();
    const pass = encoder.beginRenderPass({ ...timer.pass('effects'), colorAttachments: [{ view, loadOp: 'clear', storeOp: 'store', clearValue: [0, 0, 0, 0] }] });
    pass.setBindGroup(0, scene.bindings);
    if (air || flare || roof) {
      pass.setBindGroup(1, gpu.device.createBindGroup({
        label: 'flare', layout: lamps.reading,
        entries: [{ binding: 1, resource: { buffer: this.sight } }, { binding: 2, resource: depth ?? this.noDepth }],
      }));
    }
    if (air) {
      pass.setPipeline(lamps.air);
      pass.setBlendConstant([1 - traced, 1 - traced, 1 - traced, 1 - traced]);
      pass.draw(3);
    }
    if (flare || roof) {
      pass.setPipeline(lamps.flare);
      if (flare) pass.draw(4, GLOWS + GHOSTS);
      if (roof) pass.draw(4, ROOF_FLARES, 0, GLOWS + GHOSTS);
    }
    if (seen && (vapour || fire)) {
      pass.setBindGroup(1, gpu.bind('vapour', this.layout, [this.puffs, this.clouds, this.repeat, seen.depth, seen.mirrorDistance, this.fires]));
      if (vapour) {
        pass.setPipeline(this.drawVapour);
        pass.draw(4, count * 2);
      }
      if (fire) {
        pass.setPipeline(this.drawFlame);
        pass.draw(4, FLAME_LUMPS * 4);
      }
    }
    pass.end();
    return view;
  }
}
