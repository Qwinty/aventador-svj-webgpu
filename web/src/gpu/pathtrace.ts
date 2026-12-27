// Progressive accumulation and the denoised image it presents.
import type { FrameTimer, Gpu } from './device';
import type { Opening } from './math';
import type { Scene } from './scene';
import { source } from './shaders';
import { Later } from './turns';

/** Rows per submit adapt so one submit stays near this long; Windows resets the GPU at two seconds. */
const TARGET_SUBMIT_MS = 45;
/** The same while something else moves over the picture, which has one piece per frame. */
const GENTLE_MS = 11;
const FILTER_STEPS = [1, 2, 4, 8];
/** After this the picture no longer changes visibly, so stop burning power. */
const MAX_SPP = 4096;

export class PathTracer {
  spp = 0;
  /** Denoised scene radiance, rgba16float. */
  output!: GPUTextureView;
  private size = { width: 0, height: 0 };
  private accumulator?: GPUBuffer;
  private guides?: GPUBuffer;
  private images: GPUTexture[] = [];
  private traceBindings!: GPUBindGroup;
  private filterBindings: GPUBindGroup[] = [];
  private resolveBindings!: GPUBindGroup;
  private readonly band: GPUBuffer;
  private readonly steps: GPUBuffer[];
  private bands = 4;
  /** The next row of an unfinished sample. */
  private row = 0;
  private gently = false;
  private hasLens = false;
  private lensFilter?: Later<GPUComputePipeline>;

  /** Nothing may be drawn before `pipelines` are there. */
  static create(gpu: Gpu, scene: Scene): PathTracer {
    const traceLayout = gpu.layout('path tracer', GPUShaderStage.COMPUTE, ['write', 'write', 'uniform']);
    const filterLayout = gpu.layout('denoiser', GPUShaderStage.COMPUTE, ['read', 'read', 'textureUnfilterable', 'storageRgba16f', 'uniform']);
    const denoise = gpu.module('denoise', source('denoise'));
    const pipelines = Promise.all([
      gpu.compute('path trace', gpu.module('pathtracer', source('pathtracer')), 'path_trace', [scene.layout, traceLayout]),
      gpu.compute('resolve accumulator', denoise, 'resolve_accumulator', [scene.layout, filterLayout]),
      gpu.compute('a-trous', denoise, 'filter_pass', [scene.layout, filterLayout]),
    ]).then(([trace, resolve, filter]) => ({ trace, resolve, filter }));
    return new PathTracer(gpu, scene, new Later(pipelines), { trace: traceLayout, filter: filterLayout });
  }

  private constructor(
    private readonly gpu: Gpu,
    private readonly scene: Scene,
    readonly pipelines: Later<Record<'trace' | 'resolve' | 'filter', GPUComputePipeline>>,
    private readonly layouts: Record<'trace' | 'filter', GPUBindGroupLayout>,
  ) {
    this.band = gpu.buffer('band', 16, GPUBufferUsage.UNIFORM);
    this.steps = FILTER_STEPS.map((s) => gpu.buffer(`filter step ${s}`, 16, GPUBufferUsage.UNIFORM, new Int32Array([s, 0, 0, 0])));
  }

  resize(width: number, height: number): void {
    this.gpu.release(this.accumulator, this.guides, ...this.images);
    this.accumulator = this.guides = undefined;
    this.images = [];
    this.size = { width, height };
    this.reset();
  }

  /** Buffers exist only once the path tracer is really used. */
  private allocate(): void {
    if (this.accumulator) return;
    const { gpu, layouts } = this;
    const { width, height } = this.size;
    this.accumulator = gpu.buffer('accumulator', width * height * 16, GPUBufferUsage.STORAGE);
    this.guides = gpu.buffer('guides', width * height * 16, GPUBufferUsage.STORAGE);
    this.images = [0, 1].map((i) => gpu.texture(`denoised ${i}`, width, height, 'rgba16float', GPUTextureUsage.STORAGE_BINDING | GPUTextureUsage.TEXTURE_BINDING));
    const views = this.images.map((t) => t.createView());
    this.traceBindings = gpu.bind('path tracer', layouts.trace, [this.accumulator, this.guides, this.band]);
    const pass = (from: number, step: number) => gpu.bind('denoiser', layouts.filter, [this.accumulator!, this.guides!, views[from], views[1 - from], this.steps[step]]);
    this.resolveBindings = pass(1, 0);
    this.filterBindings = FILTER_STEPS.map((_, i) => pass(i % 2, i));
    this.output = views[FILTER_STEPS.length % 2];
  }

  reset(): void { this.spp = this.row = 0; }
  /** No more samples are added. */
  get isDone(): boolean { return this.spp >= MAX_SPP; }

  /** Adds one sample per pixel, then refreshes the denoised image into `encoder`. */
  frame(encoder: GPUCommandEncoder, timer: FrameTimer, filtered: boolean, opening: Opening): void {
    this.trace(timer, opening);
    this.denoise(encoder, timer, filtered);
  }

  /** One sample per pixel, or with `gently` the next piece of one. Whether a sample is finished now: only then the picture may be used. */
  trace(timer: FrameTimer, opening: Opening, gently = false): boolean {
    this.allocate();
    this.hasLens = opening[0] > 0;
    const { device } = this.gpu;
    const { width, height } = this.size;
    const groups = [Math.ceil(width / 8), Math.ceil(height / 8)];
    if (this.spp >= MAX_SPP) return false;
    if (this.row === 0) this.adapt(timer, gently);
    const rows = Math.ceil(height / 8 / this.bands) * 8;
    this.scene.setSample(this.spp, this.spp + 1);
    device.queue.writeBuffer(this.band, 8, new Float32Array(opening));
    do {
      const count = Math.min(rows, height - this.row);
      device.queue.writeBuffer(this.band, 0, new Uint32Array([this.row, count]));
      const part = device.createCommandEncoder();
      const pass = part.beginComputePass(timer.pass('path trace'));
      pass.setPipeline(this.pipelines.value!.trace);
      pass.setBindGroup(0, this.scene.bindings);
      pass.setBindGroup(1, this.traceBindings);
      pass.dispatchWorkgroups(groups[0], Math.ceil(count / 8));
      pass.end();
      device.queue.submit([part.finish()]);
      this.row += rows;
    } while (this.row < height && !gently);
    if (this.row < height) return false;
    this.row = 0;
    this.spp++;
    return true;
  }

  denoise(encoder: GPUCommandEncoder, timer: FrameTimer, filtered: boolean): void {
    const pipelines = this.pipelines.value!;
    const groups = [Math.ceil(this.size.width / 8), Math.ceil(this.size.height / 8)];
    // The scene's update has cleared the count, and this frame may not have added a sample.
    this.scene.setSample(this.spp - 1, this.spp);
    const pass = encoder.beginComputePass(timer.pass('denoise'));
    pass.setBindGroup(0, this.scene.bindings);
    pass.setPipeline(pipelines.resolve);
    pass.setBindGroup(1, this.resolveBindings);
    pass.dispatchWorkgroups(groups[0], groups[1]);
    if (filtered) {
      pass.setPipeline(this.hasLens ? this.lensFilter?.value ?? this.filterAtOnce() : pipelines.filter);
      for (const b of this.filterBindings) {
        pass.setBindGroup(1, b);
        pass.dispatchWorkgroups(groups[0], groups[1]);
      }
    }
    pass.end();
    // Unfiltered diagnostics stay in the first image; an even number of filter passes ends there too.
  }

  /** Whether a picture through a lens can be drawn without waiting. The first question starts the compiler, which works beside
   * the page: that is when a picture first comes to rest, long after the entrance. */
  get lensReady(): boolean {
    this.lensFilter ??= new Later(this.gpu.device.createComputePipelineAsync(this.forLens()));
    return this.lensFilter.value !== null;
  }
  /** Tools ask for a lens out of the blue and can wait. */
  private filterAtOnce(): GPUComputePipeline {
    const pipeline = this.gpu.device.createComputePipeline(this.forLens());
    this.lensFilter = new Later(Promise.resolve(pipeline));
    this.lensFilter.value = pipeline;
    return pipeline;
  }
  private forLens(): GPUComputePipelineDescriptor {
    const { gpu, scene, layouts } = this;
    return {
      label: 'a-trous for a lens',
      layout: gpu.device.createPipelineLayout({ bindGroupLayouts: [scene.layout, layouts.filter] }),
      compute: { module: gpu.module('denoise', source('denoise')), entryPoint: 'filter_pass', constants: { BLURRED: 1 } },
    };
  }

  private adapt(timer: FrameTimer, gently: boolean): void {
    const measured = timer.passes['path trace'];
    // What was measured last was a piece or a whole sample.
    const ms = measured === undefined ? undefined : measured * (this.gently ? this.bands : 1);
    if (gently !== this.gently) {
      this.gently = gently;
      // The clock still tells of the other kind for a few frames.
      this.bands = gently ? Math.min(24, this.bands * 4) : 4;
      return;
    }
    if (ms === undefined) return;
    const wanted = Math.min(24, Math.max(1, Math.ceil(ms / (gently ? GENTLE_MS : TARGET_SUBMIT_MS))));
    // Grow at once, shrink slowly.
    this.bands = wanted > this.bands ? wanted : Math.max(wanted, this.bands - 1);
  }
}
