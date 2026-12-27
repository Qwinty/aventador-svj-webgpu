// The blur of a lens for the real-time picture, and the depths by which its focus is chosen. See shaders/bokeh.wgsl.
import type { FrameTimer, Gpu } from './device';
import { along, type CameraFrame, type Opening } from './math';
import type { RealtimeFrame } from './realtime';
import { source } from './shaders';
import { Later } from './turns';

const HDR: GPUTextureFormat = 'rgba16float';
const LENS_BYTES = 208;
/** Pixels of the half-size picture that share one entry of the widest blur. */
const TILE = 8;
/** Frames over which it is worked out how blurred a pixel is: at rest and while the camera moves. */
const STEADY = 24;
const MOVING = 8;

/** Metres above the floor from which on something is the car. */
const LOWEST = 0.02;

/** Of the picture, from 0 to 1, from the top left corner. */
export type Points = readonly (readonly [x: number, y: number])[];
/** How far ahead the car is at some points, metres, 0 where there is none, and the camera that saw it; none before the first frame. */
export interface Depths { aheads: ArrayLike<number>; camera: CameraFrame | null }
/** A path-traced picture through a lens that something has just moved away from. */
export interface Leaving { picture: GPUTextureView; camera: CameraFrame; share: number }

const PASSES = ['prepare', 'gather', 'compose', 'sound'] as const;
type Pass = (typeof PASSES)[number];

export class Bokeh {
  private readonly lens: GPUBuffer;
  private readonly sampler: GPUSampler;
  private readonly shared: GPUBindGroupLayout;
  private readonly none: GPUBindGroupLayout;
  private readonly layouts: Record<Pass, GPUBindGroupLayout>;
  private pipelines?: Later<Record<Pass, GPUComputePipeline>>;
  private textures: GPUTexture[] = [];
  private size = { width: 0, height: 0 };
  /** Which of the two pictures is written next, and frames since the last cut or movement. */
  private newer = 0;
  private frames = 0;
  private last?: CameraFrame;

  constructor(private readonly gpu: Gpu) {
    const layout = (label: string, kinds: Parameters<Gpu['layout']>[2]) => gpu.layout(`bokeh: ${label}`, GPUShaderStage.COMPUTE, kinds);
    this.shared = layout('lens', ['uniform', 'sampler', 'depthMs', 'textureUnfilterable', 'textureUnfilterable']);
    this.none = layout('nothing', []);
    this.layouts = {
      prepare: layout('prepare', ['storageRgba16f', 'storageRgba16f', 'storageRgba16f', 'storageRgba16f']),
      gather: layout('gather', ['texture', 'texture', 'texture', 'texture', 'storageRgba16f', 'storageRgba16f']),
      compose: layout('compose', ['texture', 'texture', 'texture', 'texture', 'storageRgba16f']),
      sound: layout('sound', ['read', 'write', 'depthMs']),
    };
    this.lens = gpu.buffer('bokeh', LENS_BYTES, GPUBufferUsage.UNIFORM);
    this.sampler = gpu.device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
  }

  /** Whether it can be drawn. The first question starts the compiler, which works beside the page. */
  get ready(): boolean {
    this.pipelines ??= new Later(this.compile());
    return this.pipelines.value !== null;
  }
  private async compile(): Promise<Record<Pass, GPUComputePipeline>> {
    const module = this.gpu.module('bokeh', source('bokeh'));
    const made = await Promise.all(PASSES.map(async (name) =>
      [name, await this.gpu.compute(`bokeh: ${name}`, module, name, [name === 'sound' ? this.none : this.shared, this.layouts[name]])] as const));
    return Object.fromEntries(made) as Record<Pass, GPUComputePipeline>;
  }

  resize(width: number, height: number): void {
    this.gpu.release(...this.textures);
    this.textures = [];
    this.size = { width, height };
    this.forget();
  }
  /** The next picture does not build on this one. */
  forget(): void { this.last = undefined; }

  private allocate(): GPUTextureView[] {
    if (this.textures.length === 0) {
      const { width, height } = this.size;
      const usage = GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.STORAGE_BINDING;
      const [w, h] = [Math.ceil(width / 2), Math.ceil(height / 2)];
      this.textures = [
        ...['far', 'near', 'radii', 'far blur', 'near blur'].map((label) => this.gpu.texture(`bokeh ${label}`, w, h, HDR, usage)),
        this.gpu.texture('bokeh tiles', Math.ceil(w / TILE), Math.ceil(h / TILE), HDR, usage),
        ...[0, 1].map((i) => this.gpu.texture(`bokeh ${i}`, width, height, HDR, usage | GPUTextureUsage.RENDER_ATTACHMENT)),
      ];
    }
    return this.textures.map((t) => t.createView());
  }

  /** `picture`, blended and with its panes, as this lens shows it. */
  draw(encoder: GPUCommandEncoder, timer: FrameTimer, picture: GPUTextureView, now: Pick<RealtimeFrame, 'depth' | 'mirrorDistance'>, camera: CameraFrame, [radius, focus]: Opening, leaving: Leaving | null): GPUTextureView {
    const { gpu, last } = this;
    const [far, near, radii, farBlur, nearBlur, tiles, ...pictures] = this.allocate();
    const [before, out] = [pictures[1 - this.newer], pictures[this.newer]];
    this.newer = 1 - this.newer;
    const rests = last !== undefined && last.viewProjection.every((x, i) => x === camera.viewProjection[i]);
    this.frames = last ? Math.min(this.frames + 1, rests ? STEADY : MOVING) : 1;
    this.last = camera;

    const lens = new Float32Array(LENS_BYTES / 4);
    lens.set((last ?? camera).viewProjection);
    lens.set((leaving?.camera ?? camera).viewProjection, 16);
    // The width over the whole picture is `2 radius (1/focus - 1/ahead) / pixelAngle`; half of it, at half size.
    lens.set([...camera.eye, radius / camera.pixelAngle / 2], 32);
    lens.set([...camera.right, radius > 0 ? 1 / focus : 0], 36);
    lens.set([...camera.up, leaving?.share ?? 0], 40);
    lens.set([...camera.forward, 1 / this.frames], 44);
    gpu.device.queue.writeBuffer(this.lens, 0, lens);

    const { width, height } = this.size;
    const [w, h] = [Math.ceil(width / 2), Math.ceil(height / 2)];
    const pass = encoder.beginComputePass(timer.pass('lens blur'));
    pass.setBindGroup(0, gpu.bind('bokeh', this.shared, [this.lens, this.sampler, now.depth, now.mirrorDistance, picture]));
    const run = (name: Pass, resources: GPUTextureView[], across: number, down: number) => {
      pass.setPipeline(this.pipelines!.value![name]);
      pass.setBindGroup(1, gpu.bind(`bokeh: ${name}`, this.layouts[name], resources));
      pass.dispatchWorkgroups(Math.ceil(across / 8), Math.ceil(down / 8));
    };
    run('prepare', [far, near, radii, tiles], w, h);
    run('gather', [far, near, radii, tiles, farBlur, nearBlur], w, h);
    run('compose', [farBlur, nearBlur, before, leaving?.picture ?? before, out], width, height);
    pass.end();
    return out;
  }

  /** How far ahead the car is at each point of a finished frame, in metres; 0 where there is none. */
  async sound(depth: GPUTextureView, camera: CameraFrame, points: Points): Promise<Float32Array> {
    const { device } = this.gpu;
    const { STORAGE, COPY_SRC, COPY_DST, MAP_READ } = GPUBufferUsage;
    const size = points.length * 4;
    const where = device.createBuffer({ size: size * 2, usage: STORAGE | COPY_DST });
    const found = device.createBuffer({ size, usage: STORAGE | COPY_SRC });
    const staging = device.createBuffer({ size, usage: COPY_DST | MAP_READ });
    device.queue.writeBuffer(where, 0, new Float32Array(points.flat()));
    const encoder = device.createCommandEncoder();
    const pass = encoder.beginComputePass();
    pass.setPipeline(this.pipelines!.value!.sound);
    pass.setBindGroup(0, this.gpu.bind('nothing', this.none, []));
    pass.setBindGroup(1, this.gpu.bind('bokeh: sound', this.layouts.sound, [where, found, depth]));
    pass.dispatchWorkgroups(Math.ceil(points.length / 64));
    pass.end();
    encoder.copyBufferToBuffer(found, 0, staging, 0, size);
    device.queue.submit([encoder.finish()]);
    await staging.mapAsync(GPUMapMode.READ);
    const aheads = new Float32Array(staging.getMappedRange().slice(0));
    for (const buffer of [where, found, staging]) buffer.destroy();
    // The floor has a depth too.
    return aheads.map((ahead, i) => (along(camera, points[i], ahead)[1] < LOWEST ? 0 : ahead));
  }
}
