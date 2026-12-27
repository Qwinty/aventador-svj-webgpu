// Film curve, overlays, canvas and pixel readback.
import type { FrameTimer, Gpu } from './device';
import type { OverlayOutput } from './overlay';
import type { RealtimeOutput } from './realtime';
import type { Scene } from './scene';
import { source } from './shaders';

const FORMAT: GPUTextureFormat = 'rgba8unorm';

/** The glare is worked out at this fraction of the picture. */
const GLARE_SCALE = 4;

export class Presenter {
  color!: GPUTexture;
  private glare: GPUTexture[] = [];
  private glareViews: GPUTextureView[] = [];
  private colorView!: GPUTextureView;
  private readonly blank: GPUTextureView;
  private readonly sampler: GPUSampler;

  static async create(gpu: Gpu, scene: Scene, canvas: HTMLCanvasElement): Promise<Presenter> {
    const layout = gpu.layout('present', GPUShaderStage.FRAGMENT, [...Array<'textureUnfilterable'>(5).fill('textureUnfilterable'), 'texture', 'texture', 'sampler', 'texture']);
    const glareLayout = gpu.layout('glare', GPUShaderStage.COMPUTE, ['textureUnfilterable', 'textureUnfilterable', 'textureUnfilterable', 'storageRgba16f']);
    const glareModule = gpu.module('glare', source('glare'));
    const glareStep = (entryPoint: string, constants?: Record<string, number>) => gpu.device.createComputePipelineAsync({
      label: 'glare', layout: gpu.device.createPipelineLayout({ bindGroupLayouts: [glareLayout] }), compute: { module: glareModule, entryPoint, constants },
    });
    const glare = await Promise.all([
      glareStep('gather'), ...[1, 4].flatMap((step) => [1, 0].map((x) => glareStep('spread', { BLUR_X: x, BLUR_STEP: step }))),
    ]);
    const module = gpu.module('present', source('present'));
    const pipeline = await gpu.device.createRenderPipelineAsync({
      label: 'present',
      layout: gpu.device.createPipelineLayout({ bindGroupLayouts: [scene.layout, layout] }),
      vertex: { module, entryPoint: 'fullscreen' },
      fragment: { module, entryPoint: 'present', targets: [{ format: FORMAT }] },
    });
    const context = canvas.getContext('webgpu')!;
    context.configure({ device: gpu.device, format: FORMAT, usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_DST });
    return new Presenter(gpu, scene, context, layout, pipeline, glareLayout, glare);
  }

  private constructor(
    private readonly gpu: Gpu,
    private readonly scene: Scene,
    private readonly context: GPUCanvasContext,
    private readonly layout: GPUBindGroupLayout,
    private readonly pipeline: GPURenderPipeline,
    private readonly glareLayout: GPUBindGroupLayout,
    private readonly glareSteps: GPUComputePipeline[],
  ) {
    this.sampler = gpu.device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
    this.blank = gpu.texture('no layer', 1, 1, FORMAT, GPUTextureUsage.TEXTURE_BINDING).createView();
  }

  resize(width: number, height: number): void {
    this.gpu.release(this.color, ...this.glare);
    this.color = this.gpu.texture('color', width, height, FORMAT, GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC);
    this.colorView = this.color.createView();
    const [w, h] = [Math.ceil(width / GLARE_SCALE), Math.ceil(height / GLARE_SCALE)];
    this.glare = ['near', 'spare', 'far'].map((name) => this.gpu.texture(`glare ${name}`, w, h, 'rgba16float', GPUTextureUsage.STORAGE_BINDING | GPUTextureUsage.TEXTURE_BINDING));
    this.glareViews = this.glare.map((t) => t.createView());
  }

  private drawGlare(encoder: GPUCommandEncoder, timer: FrameTimer, hdr: GPUTextureView, added: GPUTextureView, passed: GPUTextureView): void {
    const [near, spare, far] = this.glareViews;
    const pass = encoder.beginComputePass(timer.pass('glare'));
    [[hdr, near], [near, spare], [spare, near], [near, spare], [spare, far]].forEach(([from, to], i) => {
      pass.setPipeline(this.glareSteps[i]);
      pass.setBindGroup(0, this.gpu.bind('glare', this.glareLayout, [from, i === 0 ? added : this.blank, i === 0 ? passed : this.blank, to]));
      pass.dispatchWorkgroups(Math.ceil(this.glare[0].width / 8), Math.ceil(this.glare[0].height / 8));
    });
    pass.end();
  }

  draw(encoder: GPUCommandEncoder, timer: FrameTimer, { hdr, glass }: RealtimeOutput, overlay: OverlayOutput | null, effects: GPUTextureView | null): void {
    const added = glass?.added ?? this.blank;
    const passed = glass?.passed ?? this.blank;
    this.drawGlare(encoder, timer, hdr, added, passed);
    const bindings = this.gpu.bind('present', this.layout, [
      hdr, added, passed, overlay?.mask ?? this.blank, overlay?.ribbons ?? this.blank, this.glareViews[0], this.glareViews[2], this.sampler, effects ?? this.blank,
    ]);
    const pass = encoder.beginRenderPass({
      ...timer.pass('present'),
      colorAttachments: [{ view: this.colorView, loadOp: 'clear', storeOp: 'store', clearValue: [0, 0, 0, 1] }],
    });
    pass.setPipeline(this.pipeline);
    pass.setBindGroup(0, this.scene.bindings);
    pass.setBindGroup(1, bindings);
    pass.draw(3);
    pass.end();
    encoder.copyTextureToTexture({ texture: this.color }, { texture: this.context.getCurrentTexture() }, [this.color.width, this.color.height]);
  }

  async readPixels() {
    const { width, height } = this.color;
    const stride = Math.ceil((width * 4) / 256) * 256;
    const { device } = this.gpu;
    const staging = device.createBuffer({ size: stride * height, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
    const encoder = device.createCommandEncoder();
    encoder.copyTextureToBuffer({ texture: this.color }, { buffer: staging, bytesPerRow: stride }, [width, height]);
    device.queue.submit([encoder.finish()]);
    await staging.mapAsync(GPUMapMode.READ);
    const mapped = new Uint8Array(staging.getMappedRange());
    const data = new Uint8ClampedArray(width * height * 4);
    for (let y = 0; y < height; y++) data.set(mapped.subarray(y * stride, y * stride + width * 4), y * width * 4);
    staging.destroy();
    return { width, height, data };
  }
}
