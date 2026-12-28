// Draws of the two visibility passes only what can be seen; see shaders/cull.wgsl.
import type { FrameTimer, Gpu } from './device';
import type { DrawRange, Scene } from './scene';
import { source } from './shaders';

/** Same as in cull.wgsl. */
const BLOCK = 128;
const LEVELS = 4;
/** The lists of what is drawn hold a third of all triangles; the late step draws in as many portions as it takes. */
export const PORTIONS = 3;
type Step = 'early' | 'late';
type View = 'main' | 'mirror';
/** Bytes before parts of `Gathering` in cull.wgsl. */
const GATHERING = { begun: 4 + PORTIONS * 12, image: 8 + PORTIONS * 12, panes: 28 + PORTIONS * 12 } as const;
/** Words of `Pane`, and those before its draw. */
const PANE = { size: 16, draw: 8 } as const;
/** On top of the first triangle's number: `glass_vertex` then draws the mirror image. */
export const MIRRORED_PANE = 0x80000000;
/** Groups of threads that the graphics card has counted. */
export interface Counted { buffer: GPUBuffer; offset: number }

export class Culling {
  /** What the vertex and fragment stages read of the chosen triangles. */
  readonly drawnLayout: GPUBindGroupLayout;
  private readonly frameLayout: GPUBindGroupLayout;
  private readonly layout: GPUBindGroupLayout;
  private readonly gatheringLayout: GPUBindGroupLayout;
  private pipelines!: { early: GPUComputePipeline; late: Record<View, GPUComputePipeline>; sumBlock: GPUComputePipeline; sumAll: GPUComputePipeline; findFloor: GPUComputePipeline; gather: GPUComputePipeline[]; levels: GPUComputePipeline[] };
  private buffers?: ReturnType<Culling['allocate']>;
  private depths?: Record<View, GPUTexture>;
  /** The place of a part among those with panes. */
  private paneOf = new Map<DrawRange, number>();
  private targets?: { pyramid: GPUBuffer; sizes: Record<View, [number, number][]>; groups: Record<View, GPUBindGroup>; mirrorCulling: GPUBuffer; finding: GPUBindGroup; toCull: GPUBuffer; noImage: GPUBuffer; allImage: GPUBuffer };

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
      gpu.device.createComputePipelineAsync({ label, layout: ['sum_all', 'choose', 'find_floor'].includes(entryPoint) ? summing : layout, compute: { module, entryPoint, constants } });
    const [early, main, mirror, sumBlock, sumAll, findFloor, ...others] = await Promise.all([
      pipeline('cull', 'choose'),
      pipeline('cull late', 'choose', { MIRRORED: 0, LATE: 1 }),
      pipeline('cull mirror late', 'choose', { MIRRORED: 1, LATE: 1 }),
      pipeline('cull sums', 'sum_block'),
      pipeline('cull total', 'sum_all'),
      pipeline('find floor', 'find_floor'),
      ...Array.from({ length: PORTIONS }, (_, PORTION) => pipeline(`cull gather ${PORTION}`, 'gather', { PORTION })),
      pipeline('farthest depth', 'first_level'),
      ...Array.from({ length: LEVELS - 1 }, (_, i) => pipeline(`farthest depth ${i + 1}`, 'next_level', { LEVEL: i + 1 })),
    ]);
    this.pipelines = { early, late: { main, mirror }, sumBlock, sumAll, findFloor, gather: others.slice(0, PORTIONS), levels: others.slice(PORTIONS) };
  }

  /** `Gathering.panes`, none of them drawn yet. */
  private panes(): Uint32Array<ArrayBuffer> {
    const { draws, ranges } = this.scene;
    this.paneOf = new Map(draws.filter((d) => d.hasGlass).map((d, i) => [d, i]));
    const words = new Uint32Array(Math.max(this.paneOf.size, 1) * PANE.size);
    const floats = new Float32Array(words.buffer);
    draws.forEach((d, i) => {
      const at = this.paneOf.get(d);
      if (at === undefined) return;
      const { min, max } = ranges[i];
      floats.set(min, at * PANE.size);
      floats.set(max, at * PANE.size + 4);
      words[at * PANE.size + 7] = d.part << 16;
      words.set([d.indexCount, 0, d.firstIndex, 0, d.firstIndex / 3 + MIRRORED_PANE], at * PANE.size + PANE.draw);
    });
    return words;
  }

  private allocate() {
    const { gpu, scene } = this;
    const panes = this.panes();
    const { STORAGE, INDEX, INDIRECT, COPY_SRC } = GPUBufferUsage;
    const n = scene.clusterCount;
    const room = Math.ceil(scene.triangleCount / PORTIONS);
    const drawnTriangles = gpu.buffer('drawn triangles', room * 4, STORAGE);
    const gathering = gpu.buffer('cull gathering', GATHERING.panes + panes.byteLength, STORAGE | INDIRECT | COPY_SRC);
    return {
      ...this.bindFrame(),
      clusters: scene.clusters,
      seen: { main: gpu.buffer('clusters seen', n * 4, STORAGE | COPY_SRC), mirror: gpu.buffer('clusters seen in the floor', n * 4, STORAGE | COPY_SRC) },
      chosen: gpu.buffer('clusters chosen', n * 8, STORAGE),
      picked: gpu.buffer('clusters picked', n * 4, STORAGE),
      blocks: gpu.buffer('cluster sums', Math.ceil(n / BLOCK) * 4, STORAGE),
      gathering,
      noPanes: gpu.buffer('no mirrored panes', panes.byteLength, COPY_SRC, panes),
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
    // Whether the mirror image is empty.
    encoder.copyBufferToBuffer(old.gathering, 0, b.gathering, 0, GATHERING.panes);
    this.gpu.device.queue.submit([encoder.finish()]);
    this.gpu.release(old.seen.main, old.seen.mirror, old.chosen, old.picked, old.blocks, old.gathering, old.noPanes, old.drawnIndices, old.drawnTriangles, old.draw);
    this.resize(this.depths!);
  }

  /** The depth of each view, whenever the picture gets another size. */
  resize(depths: Record<View, GPUTexture>): void {
    this.depths = depths;
    const old = this.targets;
    this.gpu.release(old?.pyramid, old?.mirrorCulling, old?.toCull, old?.noImage, old?.allImage);
    const b = (this.buffers ??= this.allocate());
    const sizesOf = ({ width, height }: GPUTexture) => {
      let size: [number, number] = [width, height];
      return Array.from({ length: LEVELS }, () => (size = [Math.ceil(size[0] / 4), Math.ceil(size[1] / 4)]));
    };
    const sizes = { main: sizesOf(depths.main), mirror: sizesOf(depths.mirror) };
    const { STORAGE, INDIRECT, COPY_SRC } = GPUBufferUsage;
    const tiles = Math.ceil(depths.main.width / 8) * Math.ceil(depths.main.height / 8);
    const pyramid = this.gpu.buffer('farthest depths', (sizes.main.reduce((sum, [w, h]) => sum + w * h, 0) + tiles) * 4, STORAGE);
    const group = (view: View) => this.gpu.bind(`cull ${view}`, this.layout,
      [this.scene.clusters, b.seen[view], b.chosen, b.blocks, b.drawnIndices, b.drawnTriangles, b.draw, pyramid, depths[view].createView(), b.picked]);
    const { width, height } = depths.mirror;
    const n = this.scene.clusterCount;
    const work = [[n / 64 + this.paneOf.size, 1], [n / BLOCK, 1], ...sizes.mirror.map(([w, h]) => [w / 8, h / 8])];
    const toCull = new Uint32Array(work.flatMap(([x, y]) => [Math.ceil(x), Math.ceil(y), 0, 0]));
    const [across, down] = [Math.ceil(width / 8), Math.ceil(height / 8)];
    const mirrorCulling = this.gpu.buffer('mirror culling', toCull.byteLength, STORAGE | INDIRECT);
    const fresh = (label: string, words: Uint32Array<ArrayBuffer>) => this.gpu.buffer(label, words.byteLength, COPY_SRC, words);
    this.targets = {
      pyramid, sizes, groups: { main: group('main'), mirror: group('mirror') }, mirrorCulling, finding: this.gpu.bind('find floor', this.gatheringLayout, [mirrorCulling]),
      toCull: fresh('all mirror culling', toCull), noImage: fresh('no mirror image', new Uint32Array([0, across, down, 0])), allImage: fresh('all mirror image', new Uint32Array([1, across, down, 1, 1])),
    };
  }

  /** Once the main view stands, with the floor in it: looks where that shows, and `choose` leaves out of the mirror image what no floor
   *  shows. Where nothing is left, `counted` is no work at all. `culls` as in realtime.ts. */
  findFloor(encoder: GPUCommandEncoder, timer: FrameTimer, culls: boolean): void {
    const { mirrorCulling, toCull, noImage, allImage, groups, finding } = this.targets!;
    const image = culls ? noImage : allImage;
    encoder.copyBufferToBuffer(image, 0, this.buffers!.gathering, GATHERING.begun, image.size);
    if (!culls) return;
    const { gathering, noPanes } = this.buffers!;
    encoder.copyBufferToBuffer(noPanes, 0, gathering, GATHERING.panes, noPanes.size);
    encoder.copyBufferToBuffer(toCull, 0, mirrorCulling, 0, toCull.size);
    const [across, down] = this.targets!.sizes.main[0];
    const pass = encoder.beginComputePass(timer.pass('find floor'));
    pass.setPipeline(this.pipelines.findFloor);
    pass.setBindGroup(0, this.buffers!.frame);
    pass.setBindGroup(1, groups.main);
    pass.setBindGroup(2, finding);
    // Tiles of 8 pixels, 8x8 of them a group; the first level has tiles of 4.
    pass.dispatchWorkgroups(Math.ceil(across / 16), Math.ceil(down / 16));
    pass.end();
  }

  /** The mirror image in groups of 8x8 texels. */
  get counted(): Counted { return { buffer: this.buffers!.gathering, offset: GATHERING.image }; }

  /** Draws those panes of a part that some floor may show, once the mirror image is culled. */
  drawPane(pass: GPURenderPassEncoder, d: DrawRange): void {
    pass.drawIndexedIndirect(this.buffers!.gathering, GATHERING.panes + (this.paneOf.get(d)! * PANE.size + PANE.draw) * 4);
  }

  /** Chooses the triangles of one step. The late one needs the depth that the early one has drawn. */
  choose(pass: GPUComputePassEncoder, view: View, step: Step): void {
    this.follow();
    const { pipelines, scene } = this;
    const { sizes, groups, mirrorCulling } = this.targets!;
    pass.setBindGroup(0, this.buffers!.frame);
    pass.setBindGroup(1, groups[view]);
    pass.setBindGroup(2, this.buffers!.groups);
    /** `at`: its place in `toCull`, which has the numbers for the mirror image. */
    const run = (pipeline: GPUComputePipeline, at: number, x: number, y = 1) => {
      pass.setPipeline(pipeline);
      if (view === 'main') pass.dispatchWorkgroups(x, y); else pass.dispatchWorkgroupsIndirect(mirrorCulling, at * 16);
    };
    if (step === 'late') pipelines.levels.forEach((p, i) => run(p, 2 + i, Math.ceil(sizes.main[i][0] / 8), Math.ceil(sizes.main[i][1] / 8)));
    run(step === 'early' ? pipelines.early : pipelines.late[view], 0, Math.ceil(scene.clusterCount / 64));
    run(pipelines.sumBlock, 1, Math.ceil(scene.clusterCount / BLOCK));
    pass.setPipeline(pipelines.sumAll);
    pass.dispatchWorkgroups(1);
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
