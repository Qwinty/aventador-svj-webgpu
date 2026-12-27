// Winter for the small renderer: the same things as in index.ts, but no pass over the whole screen of its own. What the lacquer mirrors is
// drawn while the car is shaded, the rest in the pass that brings the picture to the screen. See on_small.wgsl.
import type { FrameInput, WinterAmounts } from '../contracts';
import type { FrameTimer, Gpu } from '../gpu/device';
import type { CameraFrame } from '../gpu/math';
import { commonOf, describe, drawThings, LAID, steps, type Common, type Host, type There } from './index';
import { winterSmallCode } from './shaders';

/** `format`: of the picture while the car is shaded and of the screen. `kinds`: of the depth that sorts its pixels. */
interface SmallHost extends Pick<Host, 'scene' | 'corners' | 'format'> { kinds: GPUTextureFormat }
/** A frame: its surfaces, depth and light, the depth of the car in the floor. */
interface Frame { surfaces: GPUTextureView; depth: GPUTextureView; lits: GPUTextureView; depthBelow: GPUTextureView; width: number; height: number; jitter: readonly [number, number] }
interface Made { layout: GPUBindGroupLayout; clearing: GPURenderPipeline; skin: GPURenderPipeline; ice: GPURenderPipeline; things: GPURenderPipeline }

const CLEARED: GPUTextureFormat = 'rg8unorm';
/** Light over a picture that has gone through the film curve: it never adds up to more than white. */
const ADDED: GPUBlendState = { color: { srcFactor: 'one-minus-dst', dstFactor: 'one-minus-src-alpha' }, alpha: { srcFactor: 'zero', dstFactor: 'one' } };
const ALONE: GPUBlendState = { ...ADDED, color: { srcFactor: 'one-minus-dst', dstFactor: 'one' } };

export class SmallWinter {
  private cleared?: GPUTexture;
  private there: There | null = null;
  private frame: Frame | null = null;
  /** Stands in for a picture that is being drawn. */
  private readonly nothing: GPUTextureView;

  private constructor(private readonly gpu: Gpu, private readonly host: SmallHost, private readonly common: Common, private readonly made: Made) {
    this.nothing = gpu.texture('nothing of winter', 1, 1, CLEARED, GPUTextureUsage.TEXTURE_BINDING).createView();
  }

  static async create(gpu: Gpu, host: SmallHost, progress: (share: number) => void): Promise<SmallWinter> {
    const { device } = gpu;
    const step = steps(4, progress);
    const layout = gpu.layout('winter', GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT, ['uniform', 'textureUnfilterable', 'textureUintMs', 'depthMs', 'depthMs', 'textureArray', 'sampler', 'read', 'read', 'sampler', 'textureUnfilterableMs', 'texture']);
    const both = device.createPipelineLayout({ bindGroupLayouts: [host.scene.layout, layout] });
    const module = gpu.module('winter', winterSmallCode);
    const pipeline = async (name: string, vertex: string, format: GPUTextureFormat, more: Partial<GPURenderPipelineDescriptor> = {}, blend?: GPUBlendState) => {
      const made = await device.createRenderPipelineAsync({ label: `winter: ${name}`, layout: both, vertex: { module, entryPoint: vertex }, fragment: { module, entryPoint: name, targets: [{ format, blend }] }, ...more });
      step();
      return made;
    };
    const strip = { primitive: { topology: 'triangle-strip' } } as const;
    const [common, clearing, skin, ice, things] = await Promise.all([
      commonOf(gpu, host, step), pipeline('clearing', 'whole', CLEARED),
      pipeline('skin', 'of_kind', host.format, { depthStencil: { format: host.kinds, depthWriteEnabled: false, depthCompare: 'equal' } }, ALONE),
      pipeline('ice', 'lake', host.format, strip, ADDED), pipeline('thing', 'thing_corner', host.format, strip, LAID),
    ]);
    return new SmallWinter(gpu, host, common, { layout, clearing, skin, ice, things });
  }

  /** Before anything else of a frame. `camera`: without its shift. */
  begin(input: FrameInput, winter: WinterAmounts, camera: CameraFrame, frame: Frame, width: number, height: number): void {
    this.frame = frame;
    this.there = describe(this.gpu, this.common, input, winter, camera, frame, width, height);
  }

  private bindings(source: GPUTextureView, cleared: GPUTextureView): GPUBindGroup {
    const { common, frame } = this;
    return this.gpu.bind('winter', this.made.layout, [common.uniform, source, frame!.surfaces, frame!.depth, frame!.depthBelow, common.cracks.createView(), common.samplers[0], common.bulbs.buffer, common.studs.buffer, common.samplers[1], frame!.lits, cleared]);
  }

  /** While the car is shaded, over the pixels of these kinds. */
  skin(pass: GPURenderPassEncoder, kinds: readonly number[]): void {
    if (!this.there || this.there.tree + this.there.bulbs <= 0) return;
    pass.setPipeline(this.made.skin);
    pass.setBindGroup(0, this.host.scene.bindings);
    pass.setBindGroup(1, this.bindings(this.nothing, this.nothing));
    for (const kind of kinds) pass.draw(3, 1, 0, kind);
  }

  /** Where the car stands in this frame, for `over`. */
  clear(encoder: GPUCommandEncoder, timer: FrameTimer): void {
    const { gpu, made, frame } = this;
    const { width, height } = frame!;
    if (this.cleared?.width !== width || this.cleared.height !== height) {
      gpu.release(this.cleared);
      this.cleared = gpu.texture('no car', width, height, CLEARED, GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT);
    }
    const pass = encoder.beginRenderPass({ ...timer.pass('winter'), colorAttachments: [{ view: this.cleared.createView(), loadOp: 'clear', storeOp: 'store' }] });
    pass.setPipeline(made.clearing);
    pass.setBindGroup(0, this.host.scene.bindings);
    pass.setBindGroup(1, this.bindings(this.nothing, this.nothing));
    pass.draw(3);
    pass.end();
  }

  /** Over the finished picture that `pass` has drawn. `last`: the car as it was shown last, as coarse as the frame. */
  over(pass: GPURenderPassEncoder, last: GPUTextureView): void {
    const { made, there } = this;
    pass.setBindGroup(0, this.host.scene.bindings);
    pass.setBindGroup(1, this.bindings(last, this.cleared!.createView()));
    // From below the floor nobody sees it.
    if (there!.winter.ice > 0) {
      pass.setPipeline(made.ice);
      pass.draw(4);
    }
    pass.setPipeline(made.things);
    drawThings(pass, this.common, there!, true);
  }
}
