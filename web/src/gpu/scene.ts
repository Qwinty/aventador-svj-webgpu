// Buffers and bind group 0, shared by every pipeline in both renderers.
import type { FrameInput, GroupUpload, SceneUpload } from '../contracts';
import { MaterialId, PART_COUNT, VERTEX_STRIDE, XRAY_ROLE } from '../generated/abi';
import { CLUSTER_WORDS } from './clusters';
import { bareness, halfThere, piecesGone, seatsOf, type Presence, type Seats } from '../departure';
import { pause, type Gpu } from './device';
import { FRAME_WORDS, GEAR_AT, JITTER_AT, Lamps, LIGHT_POINT_BYTES, LIGHT_POINTS, MATERIAL_BYTES, PACE_AT, PAINT_ROWS, QUALITY_AT, SEATS_AT, writeFrame } from './frame';
import { outOfView, shifted, type CameraFrame } from './math';
import { source } from './shaders';
import { HIGH_QUALITY, type Quality } from '../picture/levels';
import { NO_SHIFT, type Shift } from './temporal';
import { Screens } from './screens';
import { marksOf, XRAY_ONLY } from './join';
import { Tlas } from './tlas';
import { Shares } from './shares';
import { Trees } from './trees';
import { placed, release } from './prepare';

export interface DrawRange {
  part: number;
  firstIndex: number;
  indexCount: number;
  hasOpaque: boolean;
  hasGlass: boolean;
  /** Whether this frame's camera, or its mirror image under the floor, can see any of it. */
  inView: boolean;
  inMirror: boolean;
}

const drawOf = ({ part, firstIndex, indexCount, glassTriangles }: SceneUpload['ranges'][number]): DrawRange => (
  { part, firstIndex, indexCount, hasGlass: glassTriangles > 0, hasOpaque: glassTriangles * 3 < indexCount, inView: true, inMirror: true });

export class Scene {
  readonly layout: GPUBindGroupLayout;
  /** Until this resolves only the layout exists. */
  loaded!: Promise<void>;
  bindings!: GPUBindGroup;
  indexBuffer!: GPUBuffer;
  clusters!: GPUBuffer;
  roles!: GPUBuffer;
  screens!: Screens;
  pose!: GPUBuffer;
  frameBuffer!: GPUBuffer;
  triangleCount = 0;
  clusterCount = 0;
  draws: DrawRange[] = [];
  hasGlass = false;
  /** Some parts are half there. */
  dissolving = false;
  /** Parts are half there in this frame or will be in one of the next: more surfaces a pixel than otherwise. */
  crowded = false;
  /** Whether the lists of surfaces have room for that; see `lists` in realtime.ts. */
  roomy = false;
  /** The last frame had other shares than the whole car, which has to be told the graphics card once more. */
  private bodyOff = false;
  private tlas!: Tlas;
  trees!: Trees;
  /** Whether the car's shadow shows on the floor of this frame: in polished black nobody sees it. */
  matteFloor = false;
  /** For `shadows: 'baked'`. */
  readonly shares: Shares;
  private vertices!: GPUBuffer;
  vertexCount = 0;
  ranges: SceneUpload['ranges'] = [];
  private materials!: GPUBuffer;
  private lightPoints!: GPUBuffer;
  private tlasNodes!: GPUBuffer;
  private instances!: GPUBuffer;
  private readonly words = new Float32Array(FRAME_WORDS);
  private lamps!: Lamps;
  private readonly wordsU32 = new Uint32Array(this.words.buffer);
  private setup!: GPUComputePipeline;
  private setupBindings!: GPUBindGroup;
  private setupFrame!: GPUBindGroup;
  /** Mixes the paints while another one comes. */
  private paints!: { pipeline: GPUComputePipeline; frame: GPUBindGroup; table: GPUBindGroup };
  private tablesFor = '';

  /** Does not wait for the geometry: pipelines need only the layout and can compile in the meantime. */
  static async create(gpu: Gpu, geometry: Promise<SceneUpload>): Promise<Scene> {
    const scene = new Scene(gpu);
    scene.loaded = scene.load(geometry);
    // The renderer awaits it once the pipelines are there; until then a failure is not lost, only early.
    scene.loaded.catch(() => {});
    return scene;
  }

  private constructor(private readonly gpu: Gpu) {
    this.shares = new Shares(gpu, () => ({ vertices: this.vertices, count: this.vertexCount, indices: this.indexBuffer, indexCount: this.triangleCount * 3 }));
    this.layout = gpu.layout('scene', GPUShaderStage.COMPUTE | GPUShaderStage.VERTEX | GPUShaderStage.FRAGMENT,
      ['uniform', 'read', 'read', 'read', 'read', 'read', 'read', 'read', 'read', 'read', 'read', 'textureArray', 'sampler']);
  }

  private async load(loading: Promise<SceneUpload>): Promise<void> {
    const { gpu } = this;
    const module = gpu.module('setup', source('setup'));
    const pipeline = (label: string, entryPoint: string) => gpu.device.createComputePipelineAsync({ label, layout: 'auto', compute: { module, entryPoint } });
    const [geometry, setup, paints, fill, screens] = await Promise.all([loading, pipeline('setup', 'setup_tables'), pipeline('setup paints', 'setup_paints'), Trees.compile(gpu), Screens.pipeline(gpu)]);
    this.setup = setup;
    const { STORAGE, UNIFORM, INDEX, COPY_SRC } = GPUBufferUsage;
    // Everything else the page and the graphics process have to do gets its turn between two pieces: taking room for the large
    // buffers alone would hold up the loading screen for 70 to 100 ms.
    const vertices = gpu.buffer('vertices', geometry.vertexCount * VERTEX_STRIDE, STORAGE | COPY_SRC);
    await pause();
    const indices = gpu.buffer('indices', geometry.triangleCount * 12, STORAGE | INDEX | COPY_SRC);
    await pause();
    const clusters = gpu.buffer('clusters', geometry.clusterCount * CLUSTER_WORDS * 4, STORAGE | COPY_SRC);
    // Rays meet some parts only when one looks inside: better trees for those are not worth the wait.
    const mayImprove = ({ part }: { part: number }) => geometry.improvable && XRAY_ROLE[part] !== XRAY_ONLY;
    this.roles = gpu.buffer('roles', 3 * PART_COUNT * 4, STORAGE);
    gpu.device.queue.writeBuffer(this.roles, 0, new Uint32Array(XRAY_ROLE));
    gpu.device.queue.writeBuffer(this.roles, 2 * PART_COUNT * 4, Uint32Array.from({ length: PART_COUNT }, (_, part) => marksOf(part) << 4));
    this.words.set(this.writeSeats(null), SEATS_AT);
    await pause();
    this.trees = new Trees(gpu, fill, { ...geometry, mayImprove }, vertices, indices, this.roles);
    await pause();
    const targets = { vertices, indices, clusters };
    for (const { array, offset, data } of placed(geometry.groups)) {
      gpu.device.queue.writeBuffer(targets[array], offset, data);
      await pause();
    }
    await this.trees.upload(pause);
    release(geometry.groups);
    this.indexBuffer = indices;
    this.vertices = vertices;
    this.vertexCount = geometry.vertexCount;
    this.clusters = clusters;
    this.triangleCount = geometry.triangleCount;
    this.clusterCount = geometry.clusterCount;
    this.ranges = geometry.ranges;
    this.placeTrees();
    this.pose = gpu.buffer('pose', PART_COUNT * 64, STORAGE);
    this.frameBuffer = gpu.buffer('frame', FRAME_WORDS * 4, UNIFORM);
    const materials = this.materials = gpu.buffer('materials', (Object.keys(MaterialId).length + PAINT_ROWS) * MATERIAL_BYTES, STORAGE);
    const lightPoints = this.lightPoints = gpu.buffer('light points', LIGHT_POINTS * LIGHT_POINT_BYTES, STORAGE);

    this.screens = new Screens(gpu, screens, this.frameBuffer);
    this.rebind();
    this.setupFrame = gpu.bind('setup frame', setup.getBindGroupLayout(0), [this.frameBuffer]);
    this.paints = {
      pipeline: paints,
      frame: gpu.bind('paints frame', paints.getBindGroupLayout(0), [this.frameBuffer]),
      table: gpu.bind('paints table', paints.getBindGroupLayout(1), [materials]),
    };
    this.setupBindings = gpu.bind('setup tables', setup.getBindGroupLayout(1), [materials, lightPoints]);

    this.draws = geometry.ranges.map(drawOf);
    this.hasGlass = this.draws.some((d) => d.hasGlass);
    this.lamps = new Lamps(geometry.groups.some((g) => g.hasScreen));
  }

  private rebind(): void {
    this.bindings = this.gpu.bind('scene', this.layout,
      [this.frameBuffer, this.vertices, this.indexBuffer, this.trees.nodes, this.tlasNodes, this.instances, this.pose, this.materials, this.lightPoints, this.roles, this.trees.triangles, this.screens.view, this.screens.sampler]);
  }

  /** Room for all trees there are now at the top level. */
  private placeTrees(): void {
    const { STORAGE } = GPUBufferUsage;
    this.gpu.release(this.tlasNodes, this.instances);
    this.tlas = new Tlas(this.trees.list);
    this.tlasNodes = this.gpu.buffer('tlas', this.tlas.nodes.byteLength, STORAGE);
    this.instances = this.gpu.buffer('instances', this.tlas.instances.byteLength, STORAGE);
  }

  /** Takes a group that came later, behind all others: the parts that show only when one looks inside. One buffer after the
   *  other gets longer, with a frame or more in between, and each of those is the same picture as before. Nothing may look
   *  inside until it is done. */
  async extend(group: GroupUpload): Promise<void> {
    const { gpu } = this;
    const { STORAGE, INDEX, COPY_SRC } = GPUBufferUsage;
    const { queue } = gpu.device;
    // Once the card is through with everything so far, the copy among it, the next frame has its turn.
    const turn = async () => { await queue.onSubmittedWorkDone(); await pause(); };
    const [triangles, clusters] = [this.triangleCount, this.clusterCount];
    // The baker reads corners over many frames.
    const free = (old: GPUBuffer) => this.shares.letGo(() => gpu.release(old));
    const at = this.vertices.size;
    this.vertices = gpu.longer('vertices', this.vertices, group.vertices.byteLength, STORAGE | COPY_SRC, free);
    queue.writeBuffer(this.vertices, at, group.vertices);
    for (let i = 0; i < group.indices.length; i++) group.indices[i] += this.vertexCount;
    this.indexBuffer = gpu.longer('indices', this.indexBuffer, group.indices.byteLength, STORAGE | INDEX | COPY_SRC, free);
    queue.writeBuffer(this.indexBuffer, triangles * 12, group.indices);
    this.trees.readFrom(this.vertices, this.indexBuffer);
    this.rebind();
    await turn();
    const meet = await this.trees.extend(group, triangles, () => this.rebind(), turn);
    for (let i = 3; i < group.clusters.length; i += CLUSTER_WORDS) group.clusters[i] += triangles;
    this.clusters = gpu.longer('clusters', this.clusters, group.clusters.byteLength, STORAGE | COPY_SRC);
    queue.writeBuffer(this.clusters, clusters * CLUSTER_WORDS * 4, group.clusters);
    const ranges = group.ranges.map((r) => ({ ...r, firstIndex: r.firstIndex + triangles * 3 }));
    this.ranges = [...this.ranges, ...ranges];
    this.draws.push(...ranges.map(drawOf));
    this.vertexCount += group.vertices.length / (VERTEX_STRIDE / 4);
    this.triangleCount += group.indices.length / 3;
    this.clusterCount += group.clusters.length / CLUSTER_WORDS;
    meet();
    this.placeTrees();
    this.rebind();
    release([group]);
    await turn();
  }

  /** See `seats_of` in dissolve.wgsl. */
  private writeSeats(presence: Presence | null): Seats['shares'] {
    const { shares, shows } = seatsOf(presence);
    this.gpu.device.queue.writeBuffer(this.roles, PART_COUNT * 4, shows);
    return shares;
  }

  /** Upload everything that changes per frame. `seeThrough`: whether rays can hit casings of glass. */
  quality = HIGH_QUALITY;
  /** How the lamps are shaded right now. Rays until the baked shares are there for what is there of the car. */
  get shadows(): Quality['shadows'] { return this.quality.shadows === 'baked' && !this.shares.fits ? 'rays' : this.quality.shadows; }
  /** Levels of the flames at both tailpipes for the next frame. */
  flames: [number, number] = [0, 0];

  update(input: FrameInput, still: CameraFrame, width: number, height: number, seeThrough: boolean, { jitter, index, pace, swift }: Shift = NO_SHIFT): void {
    const camera = shifted(still, jitter, width, height);
    const { queue } = this.gpu.device;
    if (this.trees.advance()) this.rebind();
    const { presence } = input;
    const { tlas } = this;
    const inside = input.view.body?.inside ?? 0;
    tlas.build(input.pose, inside, seeThrough, presence ? piecesGone(presence) : 0, presence?.moved ?? 0);
    if (tlas.nodeCount > 0) {
      queue.writeBuffer(this.tlasNodes, 0, tlas.nodes, 0, tlas.nodeCount * 8);
      queue.writeBuffer(this.instances, 0, tlas.instances, 0, tlas.instanceCount * 16);
    }
    if (presence || this.bodyOff) this.words.set(this.writeSeats(presence), SEATS_AT);
    this.bodyOff = presence !== null;
    // Parts that are gone are left out by their empty matrix; only what is half there needs the other pipelines.
    this.dissolving = halfThere(presence);
    const gone = input.view.body?.gone ?? 0;
    this.crowded = this.dissolving || (gone > 0 && gone < 1);
    queue.writeBuffer(this.pose, 0, input.pose);

    this.draws.forEach((d, i) => {
      const { min, max } = this.ranges[i];
      const gone = input.pose[d.part * 16 + 15] === 0;
      d.inView = !gone && !outOfView(camera.viewProjection, input.pose, d.part * 16, min, max);
      d.inMirror = !gone && !outOfView(camera.mirrorViewProjection, input.pose, d.part * 16, min, max);
    });

    const { view } = input;
    const w = this.words;
    const { paint, floor, light } = writeFrame(w, input, camera, width, height, this.lamps);
    this.matteFloor = floor > 0;
    this.wordsU32[50] = index;
    this.wordsU32[63] = (tlas.nodeCount === 0 ? 1 : 0) | (this.dissolving ? 2 : 0) | (this.roomy ? 4 : 0);
    w.set(jitter, JITTER_AT);
    this.wordsU32[JITTER_AT + 3] = this.flames.reduce((word, level, i) => word | (Math.round(level * 0xffff) << (16 * i)), 0);
    const { surfaces } = this.quality;
    // More surfaces a pixel are dear; in the second in which panels fade nobody sees the softer setting (0.2 of 255 on average): -0.9 ms.
    const reflections = this.dissolving ? Math.min(this.quality.reflections, 1) : this.quality.reflections;
    this.wordsU32.set([{ off: 0, rays: 1, baked: 2 }[this.shadows], reflections, surfaces], QUALITY_AT);
    w[QUALITY_AT + 3] = bareness(view.body);
    w[GEAR_AT] = this.lamps.gear(input.live.gear, input.live.brake);
    w[PACE_AT] = pace;
    w[PACE_AT + 1] = swift;
    queue.writeBuffer(this.frameBuffer, 0, w);

    // The setup tables hold the light of each softbox too.
    const key = `${paint}/${floor}/${view.hall ?? ''}/${light}`;
    if (key !== this.tablesFor || view.repaint) {
      const encoder = this.gpu.device.createCommandEncoder();
      const pass = encoder.beginComputePass();
      if (key !== this.tablesFor) {
        this.tablesFor = key;
        pass.setPipeline(this.setup);
        pass.setBindGroup(0, this.setupFrame);
        pass.setBindGroup(1, this.setupBindings);
        pass.dispatchWorkgroups(1);
      }
      if (view.repaint) {
        pass.setPipeline(this.paints.pipeline);
        pass.setBindGroup(0, this.paints.frame);
        pass.setBindGroup(1, this.paints.table);
        pass.dispatchWorkgroups(PAINT_ROWS / 64);
      }
      pass.end();
      queue.submit([encoder.finish()]);
    }
  }

  /** Path tracer counters: index of the sample being taken, and how many exist after it. */
  setSample(index: number, accumulated: number): void {
    this.gpu.device.queue.writeBuffer(this.frameBuffer, 50 * 4, new Uint32Array([index]));
    this.gpu.device.queue.writeBuffer(this.frameBuffer, 54 * 4, new Uint32Array([accumulated]));
  }
}
