// Hover outline mask and airflow ribbons, over the image of either renderer; and the picking ray.
import type { PickResult, ViewSettings } from '../contracts';
import type { FrameTimer, Gpu } from './device';
import type { Scene } from './scene';
import { source } from './shaders';
import { Later } from './turns';

const MASK: GPUTextureFormat = 'r8unorm';
const RIBBONS: GPUTextureFormat = 'rgba8unorm';
/** Same as in overlay.wgsl: strip vertices per ribbon, and ribbons on both sides of the car. */
const RIBBON_VERTICES = (72 + 1) * 2;
const RIBBON_COUNT = 9 * 2;

export interface OverlayOutput {
  mask: GPUTextureView;
  ribbons: GPUTextureView;
}

export class Overlay {
  private targets?: Record<'mask' | 'maskResolved' | 'ribbons' | 'ribbonsResolved', GPUTexture>;
  private size = { width: 0, height: 0 };

  static create(gpu: Gpu, scene: Scene): Overlay {
    const { device } = gpu;
    const module = gpu.module('overlay', source('overlay'));
    const layout = device.createPipelineLayout({ bindGroupLayouts: [scene.layout] });
    const pipelines = Promise.all([
      device.createRenderPipelineAsync({
        label: 'outline mask', layout,
        vertex: { module, entryPoint: 'mask_vertex' },
        fragment: { module, entryPoint: 'mask_fragment', targets: [{ format: MASK }] },
        multisample: { count: 4 },
      }),
      device.createRenderPipelineAsync({
        label: 'airflow', layout,
        vertex: { module, entryPoint: 'ribbon_vertex' },
        fragment: {
          module, entryPoint: 'ribbon_fragment',
          targets: [{ format: RIBBONS, blend: { color: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' }, alpha: { srcFactor: 'one', dstFactor: 'one-minus-src-alpha' } } }],
        },
        primitive: { topology: 'triangle-strip' },
        multisample: { count: 4 },
      }),
    ]).then(([mask, ribbons]) => ({ mask, ribbons }));
    return new Overlay(gpu, scene, new Later(pipelines));
  }

  private constructor(private readonly gpu: Gpu, private readonly scene: Scene, readonly pipelines: Later<Record<'mask' | 'ribbons', GPURenderPipeline>>) {}

  resize(width: number, height: number): void {
    if (this.targets) this.gpu.release(...Object.values(this.targets));
    this.targets = undefined;
    this.size = { width, height };
  }

  private allocate() {
    const { width, height } = this.size;
    const make = (label: string, format: GPUTextureFormat, samples: number) => this.gpu.texture(label, width, height, format,
      GPUTextureUsage.RENDER_ATTACHMENT | (samples === 1 ? GPUTextureUsage.TEXTURE_BINDING : 0), { samples });
    return {
      mask: make('outline mask', MASK, 4), maskResolved: make('outline mask resolved', MASK, 1),
      ribbons: make('airflow', RIBBONS, 4), ribbonsResolved: make('airflow resolved', RIBBONS, 1),
    };
  }

  /** Null when the view asks for neither, or its pipelines are not there yet. */
  draw(encoder: GPUCommandEncoder, timer: FrameTimer, view: ViewSettings): OverlayOutput | null {
    const pipelines = this.pipelines.value;
    if (!pipelines || (!view.airflow && view.highlightParts.length === 0)) return null;
    const t = (this.targets ??= this.allocate());
    const { scene } = this;
    const layer = (label: string, target: GPUTexture, resolved: GPUTexture, pipeline: GPURenderPipeline, record: (pass: GPURenderPassEncoder) => void) => {
      const pass = encoder.beginRenderPass({
        ...timer.pass(label),
        colorAttachments: [{ view: target.createView(), resolveTarget: resolved.createView(), loadOp: 'clear', storeOp: 'discard', clearValue: [0, 0, 0, 0] }],
      });
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, scene.bindings);
      record(pass);
      pass.end();
    };
    layer('outline mask', t.mask, t.maskResolved, pipelines.mask, (pass) => {
      pass.setIndexBuffer(scene.indexBuffer, 'uint32');
      for (const d of scene.draws) if (view.highlightParts.includes(d.part)) pass.drawIndexed(d.indexCount, 1, d.firstIndex);
    });
    layer('airflow', t.ribbons, t.ribbonsResolved, pipelines.ribbons, (pass) => {
      if (view.airflow) pass.draw(RIBBON_VERTICES, RIBBON_COUNT);
    });
    return { mask: t.maskResolved.createView(), ribbons: t.ribbonsResolved.createView() };
  }
}

const PICK_BYTES = 32;

export class Picker {
  static create(gpu: Gpu, scene: Scene): Picker {
    const layout = gpu.layout('pick', GPUShaderStage.COMPUTE, ['read', 'write']);
    return new Picker(gpu, scene, layout, new Later(gpu.compute('pick', gpu.module('pick', source('pick')), 'pick_surface', [scene.layout, layout])));
  }

  private constructor(private readonly gpu: Gpu, private readonly scene: Scene, private readonly layout: GPUBindGroupLayout, readonly pipeline: Later<GPUComputePipeline>) {}

  /** The nearest surface at each point; with `solid`, what is behind panes. The scene must hold the frame being picked from.
   * Buffers are per call, so picks may overlap. Finds nothing until its pipeline is there. */
  async pick(points: readonly (readonly [x: number, y: number])[], solid = false): Promise<(PickResult | null)[]> {
    const pipeline = this.pipeline.value;
    if (!pipeline) return points.map(() => null);
    const { device } = this.gpu;
    const { STORAGE, COPY_SRC, COPY_DST, MAP_READ } = GPUBufferUsage;
    const size = points.length * PICK_BYTES;
    const cursors = device.createBuffer({ size: points.length * 16, usage: STORAGE | COPY_DST });
    const result = device.createBuffer({ size, usage: STORAGE | COPY_SRC });
    const staging = device.createBuffer({ size, usage: COPY_DST | MAP_READ });
    device.queue.writeBuffer(cursors, 0, new Float32Array(points.flatMap(([x, y]) => [x, y, solid ? 1 : 0, 0])));
    const encoder = device.createCommandEncoder();
    const pass = encoder.beginComputePass({ label: 'pick' });
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, this.scene.bindings);
    pass.setBindGroup(1, this.gpu.bind('pick', this.layout, [cursors, result]));
    pass.dispatchWorkgroups(points.length);
    pass.end();
    encoder.copyBufferToBuffer(result, 0, staging, 0, size);
    device.queue.submit([encoder.finish()]);
    await staging.mapAsync(GPUMapMode.READ);
    const words = staging.getMappedRange().slice(0);
    for (const b of [cursors, result, staging]) b.destroy();
    return points.map((_, i) => {
      const [px, py, pz, distance] = new Float32Array(words, i * PICK_BYTES, 4);
      const [part, material, found] = new Uint32Array(words, i * PICK_BYTES + 16, 3);
      return found ? { part, material, position: [px, py, pz], distance } : null;
    });
  }
}
