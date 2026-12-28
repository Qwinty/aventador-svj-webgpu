// Draws what the cockpit's screens show into a texture that every material reads. Drawn again only where another value changes
// it, and only as fine as the camera can see.
import type { FrameInput, Vec3 } from '../contracts';
import type { FrameTimer, Gpu } from './device';
import type { CameraFrame } from './math';
import { changedBoxes, type Box, type Shown } from './screen_boxes';
import { source } from './shaders';

/** A layer as in `screens.wgsl`. Its lines are at least 0.0024 of its height wide, so finer texels show nothing more. */
const SIZE = [2048, 1024] as const;
const LEVELS = 6;
/** Main screen, side screens, centre screen: the first of the words on each in `screens.wgsl`, the figures of the rev counter
 *  before all others, and how many. */
const WORDS = [[0, 35], [35, 12], [47, 14]] as const;
/** It never changes. */
const CENTRE = 2;
const WHOLE: Box = [0, 0, 1, 1];
/** Only the light is read, and none of it is below zero: half the bytes where the card can draw into them. The same choice as
 *  `paneLight` in realtime.ts, which the phone's page must not load for it. */
const formatOf = ({ device }: Gpu): GPUTextureFormat => (device.features.has('rg11b10ufloat-renderable') ? 'rg11b10ufloat' : 'rgba16float');

/** Around the instrument cluster, some centimetres to spare. */
const CLUSTER: [Vec3, Vec3] = [[0.18, 0.66, 0.68], [0.62, 0.88, 0.84]];
/** Height of the smallest screen in metres, and how much finer than a pixel a level may be read. */
const LOWEST = 0.0704;
const FINER = 0.2;

/** The panels, and the words that are added to them. */
export interface ScreenPipelines { layout: GPUBindGroupLayout; panel: GPURenderPipeline; words: GPURenderPipeline }

export class Screens {
  readonly view: GPUTextureView;
  readonly sampler: GPUSampler;
  private readonly texture: GPUTexture;
  private readonly bindings: GPUBindGroup;
  /** What each level of the live screens shows. */
  private readonly shown = Array<Shown | null>(LEVELS).fill(null);
  /** The centre screen is there from this level on. */
  private centre = LEVELS;

  static async pipeline(gpu: Gpu): Promise<ScreenPipelines> {
    const module = gpu.module('screens', source('screens'));
    const layout = gpu.layout('screens', GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT, ['uniform']);
    const make = (vertex: string, fragment: string, topology: GPUPrimitiveTopology, blend?: GPUBlendState) => gpu.device.createRenderPipelineAsync({
      label: 'screens',
      layout: gpu.device.createPipelineLayout({ bindGroupLayouts: [layout] }),
      vertex: { module, entryPoint: vertex },
      primitive: { topology },
      fragment: { module, entryPoint: fragment, targets: [{ format: formatOf(gpu), blend }] },
    });
    const [panel, words] = await Promise.all([
      make('whole_panel', 'draw_panel', 'triangle-list'), make('word_quad', 'draw_word', 'triangle-strip', { color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' }, alpha: { srcFactor: 'zero', dstFactor: 'one' } }),
    ]);
    return { layout, panel, words };
  }

  constructor(private readonly gpu: Gpu, private readonly pipelines: ScreenPipelines, frame: GPUBuffer, private readonly size: readonly [number, number] = SIZE) {
    this.texture = gpu.texture('screens', ...size, formatOf(gpu), GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING, { mips: LEVELS, layers: 3 });
    this.view = this.texture.createView();
    this.sampler = gpu.device.createSampler({ magFilter: 'linear', minFilter: 'linear', mipmapFilter: 'linear', maxAnisotropy: 16 });
    this.bindings = gpu.bind('screens', pipelines.layout, [frame]);
  }

  /** Before anything that reads them in this frame, and after the frame's values are on the graphics card. */
  draw(timer: FrameTimer, live: FrameInput['live'], { eye, pixelAngle }: CameraFrame): void {
    const away = Math.hypot(...eye.map((x, i) => Math.max(CLUSTER[0][i] - x, 0, x - CLUSTER[1][i])));
    const wanted = Math.min(LEVELS - 1, Math.max(0, Math.floor(Math.log2(FINER * away * pixelAngle * this.size[1] / LOWEST))));
    this.bring(timer, live, wanted, LEVELS, 0);
  }

  /** While nobody sees them: one level a frame that was never drawn, or whoever sits down waits for all of them. */
  drawAhead(timer: FrameTimer, live: FrameInput['live']): void {
    const level = this.shown.lastIndexOf(null);
    if (level >= 0) this.bring(timer, live, level, level + 1, level);
  }
  get isAhead(): boolean { return !this.shown.includes(null); }

  /** Levels `from` to `end` show the values of now, the centre screen is there from level `centre` on. */
  private bring(timer: FrameTimer, { rpm, gear, speedKmh, driveMode, heat }: FrameInput['live'], from: number, end: number, centre: number): void {
    const now: Shown = { rpm, gear, speed: Math.trunc(speedKmh), mode: driveMode, heat };
    let encoder: GPUCommandEncoder | undefined;
    const draw = (layer: number, level: number, boxes: readonly Box[]) => {
      if (boxes.length > 0) this.panel(encoder ??= this.gpu.device.createCommandEncoder(), timer, layer, level, boxes);
    };
    while (this.centre > centre) draw(CENTRE, --this.centre, [WHOLE]);
    for (let level = from; level < end; level++) {
      const before = this.shown[level];
      const { main, side, shows } = before ? changedBoxes(before, now, this.size[1] >> level) : { main: [WHOLE], side: [WHOLE], shows: now };
      draw(0, level, main);
      draw(1, level, side);
      this.shown[level] = shows;
    }
    if (encoder) this.gpu.device.queue.submit([encoder.finish()]);
  }

  private panel(encoder: GPUCommandEncoder, timer: FrameTimer, layer: number, level: number, boxes: readonly Box[]): void {
    const view = this.texture.createView({ dimension: '2d', baseArrayLayer: layer, arrayLayerCount: 1, baseMipLevel: level, mipLevelCount: 1 });
    const pass = encoder.beginRenderPass({ ...timer.pass('screens'), colorAttachments: [{ view, loadOp: boxes[0] === WHOLE ? 'clear' : 'load', storeOp: 'store' }] });
    const [width, height] = this.size.map((length) => length >> level);
    const [first, count] = WORDS[layer];
    pass.setBindGroup(0, this.bindings);
    for (const [left, top, right, bottom] of boxes) {
      // A texel to spare on each side.
      const [x, y] = [Math.max(0, Math.floor(left * width) - 1), Math.max(0, Math.floor(top * height) - 1)];
      const [w, h] = [Math.min(width, Math.ceil(right * width) + 1) - x, Math.min(height, Math.ceil(bottom * height) + 1) - y];
      pass.setScissorRect(x, y, w, h);
      pass.setPipeline(this.pipelines.panel);
      pass.draw(3, 1, 0, layer);
      pass.setPipeline(this.pipelines.words);
      pass.draw(4, count, 0, first);
    }
    pass.end();
  }
}
