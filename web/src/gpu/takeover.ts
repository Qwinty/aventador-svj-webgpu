// When the path tracer takes over from the real-time picture, and how its picture is laid over that one.
import type { Vec3 } from '../contracts';
import type { FrameTimer, Gpu } from './device';
import type { Scene } from './scene';
import { source } from './shaders';
import { Later } from './turns';

/** Samples after which the traced picture is clean enough. In the cabin one takes three times as long, but there most of them find something. */
const CLEAN_SPP = 40;
const CLEAN_SPP_CABIN = 16;
const FADE_S = 0.8;
/** Another floor starts a new picture, which needs a few frames to become clean: the old one fades away over it. */
const CHANGE_S = 0.35;
/** A frame that came late must not make the fade jump. */
const LONGEST_STEP_S = 1 / 30;
/** Within these the eye is in the cabin. */
const CABIN: [Vec3, Vec3] = [[-0.85, 0.25, -0.75], [0.85, 1.12, 0.95]];

const smooth = (t: number) => t * t * t * (t * (t * 6 - 15) + 10);

/**
 * live: the real-time picture, drawn anew every frame. gathering: it stays as it is while the path tracer works unseen.
 * fading: the traced picture comes in; nothing is traced meanwhile, so that the fade runs at the full frame rate.
 * traced: the path tracer alone, which goes on adding samples.
 */
export type Stage = 'live' | 'gathering' | 'fading' | 'traced';

export class Takeover {
  stage: Stage = 'live';
  private faded = 0;
  private last = 0;

  /** Share of the traced picture in what is shown. */
  get share(): number { return this.stage === 'traced' ? 1 : smooth(this.faded / FADE_S); }

  gather(): void { this.stage = 'gathering'; }

  /** Something moved. */
  interrupt(): void {
    this.stage = 'live';
    this.faded = 0;
  }

  /** Once per frame while nothing moves. */
  advance(timeS: number, spp: number, eye: Vec3): void {
    const step = Math.min(LONGEST_STEP_S, Math.max(0, timeS - this.last));
    this.last = timeS;
    const inside = eye.every((v, i) => v > CABIN[0][i] && v < CABIN[1][i]);
    if (this.stage === 'gathering' && spp >= (inside ? CLEAN_SPP_CABIN : CLEAN_SPP)) this.stage = 'fading';
    else if (this.stage === 'fading') {
      this.faded = Math.min(FADE_S, this.faded + step);
      if (this.faded === FADE_S) this.stage = 'traced';
    }
  }
}

/** How much of the old picture still shows after a change of floor. */
export class Farewell {
  private left = 0;
  private last = 0;

  /** Once per real-time frame. `begins`: this frame is the first one of the new picture. */
  share(timeS: number, begins: boolean): number {
    const step = Math.min(LONGEST_STEP_S, Math.max(0, timeS - this.last));
    this.last = timeS;
    this.left = begins ? CHANGE_S : Math.max(0, this.left - step);
    return smooth(this.left / CHANGE_S);
  }

  /** What moves would leave a second image of itself. */
  end(): void { this.left = 0; }
}

const HDR: GPUTextureFormat = 'rgba16float';

/** Lays one picture over another in scene light. Nothing may be laid before `pipelines` are there. */
export class Layover {
  private mixed?: GPUTexture;

  static create(gpu: Gpu, scene: Scene): Layover {
    const layout = gpu.layout('lay over', GPUShaderStage.FRAGMENT, ['textureUnfilterable']);
    const module = gpu.module('lay over', source('present'));
    const share: GPUBlendComponent = { srcFactor: 'constant', dstFactor: 'one-minus-constant' };
    const pipeline = (label: string, entryPoint: string) => gpu.device.createRenderPipelineAsync({
      label,
      layout: gpu.device.createPipelineLayout({ bindGroupLayouts: [scene.layout, layout] }),
      vertex: { module, entryPoint: 'fullscreen' },
      // Alpha stays: in the history it counts frames.
      fragment: { module, entryPoint, targets: [{ format: HDR, blend: { color: share, alpha: share }, writeMask: GPUColorWrite.RED | GPUColorWrite.GREEN | GPUColorWrite.BLUE }] },
    });
    const pipelines = Promise.all([pipeline('lay over picture', 'lay_light'), pipeline('lay over history', 'lay_compressed')]).then(([light, compressed]) => ({ light, compressed }));
    return new Layover(gpu, scene, layout, new Later(pipelines));
  }

  private constructor(
    private readonly gpu: Gpu,
    private readonly scene: Scene,
    private readonly layout: GPUBindGroupLayout,
    readonly pipelines: Later<Record<'light' | 'compressed', GPURenderPipeline>>,
  ) {}

  resize(): void {
    this.gpu.release(this.mixed);
    this.mixed = undefined;
  }

  /** `below` with `share` of `above`. */
  mix(encoder: GPUCommandEncoder, timer: FrameTimer, below: GPUTextureView, above: GPUTextureView | undefined, share: number, width: number, height: number): GPUTextureView {
    this.mixed ??= this.gpu.texture('taking over', width, height, HDR, GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING);
    const target = this.mixed.createView();
    this.lay(encoder, timer, target, this.pipelines.value!.light, above && share > 0 ? [[below, 1], [above, share]] : [[below, 1]], 'clear');
    return target;
  }

  /** Lets `share` of what `mix` made last show through `target`. */
  leave(encoder: GPUCommandEncoder, timer: FrameTimer, target: GPUTextureView, share: number): void {
    if (this.mixed && share > 0) this.lay(encoder, timer, target, this.pipelines.value!.light, [[this.mixed.createView(), share]], 'load');
  }

  /** Puts `share` of a traced picture into the history of the real-time one. */
  remember(encoder: GPUCommandEncoder, timer: FrameTimer, history: GPUTextureView, traced: GPUTextureView, share: number): void {
    this.lay(encoder, timer, history, this.pipelines.value!.compressed, [[traced, share]], 'load');
  }

  private lay(encoder: GPUCommandEncoder, timer: FrameTimer, target: GPUTextureView, pipeline: GPURenderPipeline, layers: [GPUTextureView, number][], loadOp: GPULoadOp): void {
    const pass = encoder.beginRenderPass({ ...timer.pass('lay over'), colorAttachments: [{ view: target, loadOp, storeOp: 'store', clearValue: [0, 0, 0, 1] }] });
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, this.scene.bindings);
    for (const [picture, share] of layers) {
      pass.setBindGroup(1, this.gpu.bind('lay over', this.layout, [picture]));
      pass.setBlendConstant([share, share, share, share]);
      pass.draw(3);
    }
    pass.end();
  }
}
