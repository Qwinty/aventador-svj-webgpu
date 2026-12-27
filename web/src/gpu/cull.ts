// Draws of the two visibility passes only what can be seen; see shaders/cull.wgsl.
import type { Gpu } from './device';
import type { Scene } from './scene';
import { source } from './shaders';

/** Same as in cull.wgsl. */
const BLOCK = 128;
const LEVELS = 4;
/** The lists of what is drawn hold a third of all triangles; the late step draws in as many portions as it takes. */
export const PORTIONS = 3;
type Step = 'early' | 'late';
type View = 'main' | 'mirror';

export class Culling {
  /** What the vertex and fragment stages read of the chosen triangles. */
  readonly drawnLayout: GPUBindGroupLayout;
  private readonly frameLayout: GPUBindGroupLayout;
  private readonly layout: GPUBindGroupLayout;
  private readonly gatheringLayout: GPUBindGroupLayout;
  private pipelines!: Record<`${View} ${Step}`, GPUComputePipeline> & { sumBlock: GPUComputePipeline; sumAll: GPUComputePipeline; gather: GPUComputePipeline[]; levels: GPUComputePipeline[] };
  private buffers?: ReturnType<Culling['allocate']>;
  private depths?: Record<View, GPUTexture>;
  private targets?: { pyramid: GPUBuffer; sizes: Record<View, [number, number][]>; groups: Record<View, GPUBindGroup> };

  private constructor(private readonly gpu: Gpu, private readonly scene: Scene) {
    const compute = GPUShaderStage.COMPUTE;
    this.drawnLayout = gpu.layout('drawn triangles', GPUShaderStage.FRAGMENT, ['read']);
    // The four of the scene's bindings that are needed, at their usual places.
    this.frameLayout = gpu.device.createBindGroupLayout({
      label: 'cull frame',
      entries: [0, 2, 6, 9].map((binding) => ({ binding, visibility: compute, buffer: { type: binding === 0 ? 'uniform' as const : 'read-only-storage' as const } })),
    });
    this.layout = gpu.layout('cull', compute, ['read', 'write', 'write', 'write', 'write', 'write', 'write', 'write', 'depthMs', 'write']);
    this.gatheringLayout = gpu.layout('cull gathering', compute, ['write']);
  }

  /** Usable once `compiled` has resolved; its layouts are there at once. */
  static create(gpu: Gpu, scene: Scene): Culling {
    const culling = new Culling(gpu, scene);
    culling.compiled = culling.compile();
    return culling;
  }
  compiled!: Promise<void>;

  private async compile(): Promise<void> {
    const { gpu } = this;
    const module = gpu.module('cull', source('cull'));
    const layout = gpu.device.createPipelineLayout({ bindGroupLayouts: [this.frameLayout, this.layout] });
    const summing = gpu.device.createPipelineLayout({ bindGroupLayouts: [this.frameLayout, this.layout, this.gatheringLayout] });
    const pipeline = (label: string, entryPoint: string, constants?: Record<string, number>) =>
      gpu.device.createComputePipelineAsync({ label, layout: entryPoint === 'sum_all' || entryPoint === 'choose' ? summing : layout, compute: { module, entryPoint, constants } });
    const [mainEarly, mainLate, mirrorEarly, mirrorLate, sumBlock, sumAll, ...others] = await Promise.all([
      pipeline('cull', 'choose', { MIRRORED: 0, LATE: 0 }),
      pipeline('cull late', 'choose', { MIRRORED: 0, LATE: 1 }),
      pipeline('cull mirror', 'choose', { MIRRORED: 1, LATE: 0 }),
      pipeline('cull mirror late', 'choose', { MIRRORED: 1, LATE: 1 }),
      pipeline('cull sums', 'sum_block'),
      pipeline('cull total', 'sum_all'),
      ...Array.from({ length: PORTIONS }, (_, PORTION) => pipeline(`cull gather ${PORTION}`, 'gather', { PORTION })),
      pipeline('farthest depth', 'first_level'),
      ...Array.from({ length: LEVELS - 1 }, (_, i) => pipeline(`farthest depth ${i + 1}`, 'next_level', { LEVEL: i + 1 })),
    ]);
    this.pipelines = { 'main early': mainEarly, 'main late': mainLate, 'mirror early': mirrorEarly, 'mirror late': mirrorLate, sumBlock, sumAll, gather: others.slice(0, PORTIONS), levels: others.slice(PORTIONS) };
  }

  private allocate() {
    const { gpu, scene } = this;
    const { STORAGE, INDEX, INDIRECT } = GPUBufferUsage;
    const n = scene.clusterCount;
    const room = Math.ceil(scene.triangleCount / PORTIONS);
    const { COPY_SRC } = GPUBufferUsage;
    const drawnTriangles = gpu.buffer('drawn triangles', room * 4, STORAGE);
    const gathering = gpu.buffer('cull gathering', 4 + PORTIONS * 12, STORAGE | INDIRECT);
    return {
      ...this.bindFrame(),
      clusters: scene.clusters,
      seen: { main: gpu.buffer('clusters seen', n * 4, STORAGE | COPY_SRC), mirror: gpu.buffer('clusters seen in the floor', n * 4, STORAGE | COPY_SRC) },
      chosen: gpu.buffer('clusters chosen', n * 8, STORAGE),
      picked: gpu.buffer('clusters picked', n * 4, STORAGE),
      blocks: gpu.buffer('cluster sums', Math.ceil(n / BLOCK) * 4, STORAGE),
      gathering,
      groups: gpu.bind('cull gathering', this.gatheringLayout, [gathering]),
      drawnIndices: gpu.buffer('drawn indices', room * 12, STORAGE | INDEX),
      drawnTriangles,
      draw: gpu.buffer('cull draw', PORTIONS * 20, STORAGE | INDIRECT),
      drawn: gpu.bind('drawn triangles', this.drawnLayout, [drawnTriangles]),
    };
  }

  private bindFrame() {
    const { scene } = this;
    return {
      indices: scene.indexBuffer,
      frame: this.gpu.device.createBindGroup({
        label: 'cull frame',
        layout: this.frameLayout,
        entries: ([[0, scene.frameBuffer], [2, scene.indexBuffer], [6, scene.pose], [9, scene.roles]] as const).map(([binding, buffer]) => ({ binding, resource: { buffer } })),
      }),
    };
  }

  /** The scene has got more triangles behind the ones it had. */
  private follow(): void {
    const old = this.buffers!;
    if (old.indices !== this.scene.indexBuffer) Object.assign(old, this.bindFrame());
    if (old.clusters === this.scene.clusters) return;
    const b = this.buffers = this.allocate();
    // What was seen stays seen, or the next frame would draw everything in its late step.
    const encoder = this.gpu.device.createCommandEncoder();
    for (const view of ['main', 'mirror'] as const) encoder.copyBufferToBuffer(old.seen[view], 0, b.seen[view], 0, old.seen[view].size);
    this.gpu.device.queue.submit([encoder.finish()]);
    this.gpu.release(old.seen.main, old.seen.mirror, old.chosen, old.picked, old.blocks, old.gathering, old.drawnIndices, old.drawnTriangles, old.draw);
    this.resize(this.depths!);
  }

  /** The depth of each view, whenever the picture gets another size. */
  resize(depths: Record<View, GPUTexture>): void {
    this.depths = depths;
    this.gpu.release(this.targets?.pyramid);
    const b = (this.buffers ??= this.allocate());
    const sizesOf = ({ width, height }: GPUTexture) => {
      let size: [number, number] = [width, height];
      return Array.from({ length: LEVELS }, () => (size = [Math.ceil(size[0] / 4), Math.ceil(size[1] / 4)]));
    };
    const sizes = { main: sizesOf(depths.main), mirror: sizesOf(depths.mirror) };
    const pyramid = this.gpu.buffer('farthest depths', sizes.main.reduce((sum, [w, h]) => sum + w * h, 0) * 4, GPUBufferUsage.STORAGE);
    const group = (view: View) => this.gpu.bind(`cull ${view}`, this.layout,
      [this.scene.clusters, b.seen[view], b.chosen, b.blocks, b.drawnIndices, b.drawnTriangles, b.draw, pyramid, depths[view].createView(), b.picked]);
    this.targets = { pyramid, sizes, groups: { main: group('main'), mirror: group('mirror') } };
  }

  /** Chooses the triangles of one step. The late one needs the depth that the early one has drawn. */
  choose(pass: GPUComputePassEncoder, view: View, step: Step): void {
    this.follow();
    const { pipelines, scene } = this;
    const { sizes, groups } = this.targets!;
    pass.setBindGroup(0, this.buffers!.frame);
    pass.setBindGroup(1, groups[view]);
    pass.setBindGroup(2, this.buffers!.groups);
    const run = (pipeline: GPUComputePipeline, x: number, y = 1) => { pass.setPipeline(pipeline); pass.dispatchWorkgroups(x, y); };
    if (step === 'late') pipelines.levels.forEach((p, i) => run(p, Math.ceil(sizes[view][i][0] / 8), Math.ceil(sizes[view][i][1] / 8)));
    run(pipelines[`${view} ${step}`], Math.ceil(scene.clusterCount / 64));
    run(pipelines.sumBlock, Math.ceil(scene.clusterCount / BLOCK));
    run(pipelines.sumAll, 1);
    this.gather(pass, view, 0);
  }

  /** Puts a portion of what `choose` has chosen last into the lists. Mostly there is only the first, and nothing runs. */
  gather(pass: GPUComputePassEncoder, view: View, portion: number): void {
    pass.setBindGroup(0, this.buffers!.frame);
    pass.setBindGroup(1, this.targets!.groups[view]);
    pass.setPipeline(this.pipelines.gather[portion]);
    pass.dispatchWorkgroupsIndirect(this.buffers!.gathering, 4 + portion * 12);
  }

  /** Draws the portion that was gathered last. */
  draw(pass: GPURenderPassEncoder, portion = 0): void {
    const b = this.buffers!;
    pass.setBindGroup(0, this.scene.bindings);
    pass.setBindGroup(1, b.drawn);
    pass.setIndexBuffer(b.drawnIndices, 'uint32');
    pass.drawIndexedIndirect(b.draw, portion * 20);
  }
}
