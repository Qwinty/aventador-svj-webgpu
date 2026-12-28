// Real-time renderer: raster visibility with 4x MSAA, then compute shading. See shaders/realtime.wgsl.
import { XRAY_ROLE } from '../generated/abi';
import { type Counted, Culling, MIRRORED_PANE, PORTIONS } from './cull';
import type { FrameTimer, Gpu } from './device';
import type { DrawRange, Scene } from './scene';
import { source } from './shaders';
import { CASING } from '../departure';
import { HIGH_QUALITY, type Quality } from '../picture/levels';
import { XRAY_ONLY } from './join';
import type { Steady } from './temporal';
import { Later } from './turns';

const ID_FORMAT: GPUTextureFormat = 'rg16uint';
const DEPTH: GPUTextureFormat = 'depth32float';
const HDR: GPUTextureFormat = 'rgba16float';
const PASSED: GPUTextureFormat = 'rgba8unorm';
/** Light of the panes. The mirror's keeps their distance in the alpha of what they let pass (`GLASS_FAR` in common.wgsl). */
const paneLight = (device: GPUDevice): GPUTextureFormat => (device.features.has('rg11b10ufloat-renderable') ? 'rg11b10ufloat' : HDR);
const MIRROR_MIPS = 5;
/** `KEEP` in visibility.wgsl. */
const KEEP = { opaque: 0, casing: 1, pane: 2 } as const;

export interface RealtimeOutput {
  hdr: GPUTextureView;
  glass: { added: GPUTextureView; passed: GPUTextureView } | null;
}
/** With what the blending of frames needs to know about the picture. */
export interface RealtimeFrame extends RealtimeOutput {
  ids: GPUTextureView;
  depth: GPUTextureView;
  mirrorDistance: GPUTextureView;
  /** The triangles that the floor mirrors. */
  mirrorIds: GPUTextureView;
  /** How far behind mirror glass its image seems to lie. */
  imageDistance: GPUTextureView;
}

/** Goes over the picture of the car that the floor mirrors before the floor blurs it. */
export type Mirrored = (picture: GPUTextureView, depth: GPUTextureView, width: number, height: number) => void;

type ComputeName = 'planMirror' | 'layMirror' | 'shrink' | 'planShadows' | 'shadows' | 'probes' | 'fill' | 'blur' | 'soften' | 'settle'
  | 'plan' | 'shadePaint' | 'shade' | 'mirrorRays' | 'hits' | 'finish' | 'count';
/** Work lists in the order of the counters in realtime.wgsl. */
const LIST = { items: 0, rays: 1, thin: 2, shadows: 3, probes: 4, fills: 5, mirrorShadows: 6, painted: 7, others: 8, probeHits: 9, rayHits: 10, floorHits: 11, woven: 12, softPaint: 13, edgedPaint: 14 } as const;
const COUNTER_BYTES = 16;
/** A dispatch over an image, over a list filled by an earlier pass, or over the mirror image if it shows anything. */
type Work = [name: ComputeName, group: GPUBindGroup, width: number, height: number] | [name: ComputeName, group: GPUBindGroup, list: keyof typeof LIST | Counted];

export class Realtime {
  private targets?: ReturnType<Realtime['allocate']>;
  private glassTargets?: ReturnType<Realtime['allocateGlass']>;
  private layer?: ReturnType<Realtime['allocateLayer']>;
  /** See `lists`; `coming`: those of the next size. */
  private readonly surfaces: GPUBuffer[] = [];
  private readonly coming: GPUBuffer[] = [];
  /** Off for comparisons: every part in view is drawn whole. */
  culls = true;
  private size = { width: 0, height: 0 };
  private quality = HIGH_QUALITY;
  /** As the last frame had them. */
  private shadows: Quality['shadows'] = HIGH_QUALITY.shadows;
  private readonly sampler: GPUSampler;
  private readonly noShares: GPUBuffer;
  private readonly blank: { float: GPUTextureView; uintMs: GPUTextureView };

  static async create(gpu: Gpu, scene: Scene): Promise<Realtime> {
    const { device } = gpu;
    const layout = gpu.layout('realtime', GPUShaderStage.COMPUTE,
      ['textureUintMs', 'textureUintMs', 'texture', 'textureUnfilterable', 'textureUnfilterable', 'sampler', 'storageRgba16f', 'storageR32f', 'textureUnfilterable', 'storageRgba16f',
        'textureUnfilterable', 'textureUnfilterable']);
    const queueLayout = gpu.layout('work lists', GPUShaderStage.COMPUTE, ['write', 'write', 'write', 'write', 'read']);
    const layouts = [scene.layout, layout, queueLayout];
    const raster = gpu.module('visibility', source('visibility'));
    const glass = gpu.module('glass', source('glass'));
    const compute = gpu.module('realtime', source('realtime'));
    const rasterLayout = device.createPipelineLayout({ bindGroupLayouts: [scene.layout] });
    const culling = Culling.create(gpu, scene);
    const drawnLayout = device.createPipelineLayout({ bindGroupLayouts: [scene.layout, culling.drawnLayout] });
    const ids = (label: string, MIRRORED: number, count: number, culled = false) => device.createRenderPipelineAsync({
      label,
      layout: culled ? drawnLayout : rasterLayout,
      vertex: { module: raster, entryPoint: 'raster_vertex', constants: { MIRRORED, KEEP: KEEP.opaque } },
      fragment: { module: raster, entryPoint: culled ? 'raster_drawn' : 'raster_id', targets: [{ format: ID_FORMAT }] },
      depthStencil: { format: DEPTH, depthWriteEnabled: true, depthCompare: 'greater' },
      multisample: { count },
    });
    // While the body goes, some of its samples are left out. Pipelines of their own, so that the whole car pays nothing.
    const dissolving = (label: string, MIRRORED: number) => device.createRenderPipelineAsync({
      label,
      layout: drawnLayout,
      vertex: { module: raster, entryPoint: 'dissolve_vertex', constants: { MIRRORED } },
      fragment: { module: raster, entryPoint: 'dissolve_drawn', constants: { MIRRORED }, targets: [{ format: ID_FORMAT }] },
      depthStencil: { format: DEPTH, depthWriteEnabled: true, depthCompare: 'greater' },
      multisample: { count: 4 },
    });
    const pipeline = (label: string, entryPoint: string, constants?: Record<string, number>) => device.createComputePipelineAsync({
      label, layout: device.createPipelineLayout({ bindGroupLayouts: layouts }), compute: { module: compute, entryPoint, constants },
    });
    // Which triangle is the nearest casing, or the nearest pane of glass.
    const nearest = (label: string, keep: number) => device.createRenderPipelineAsync({
      label,
      layout: rasterLayout,
      vertex: { module: raster, entryPoint: 'raster_vertex', constants: { MIRRORED: 0, KEEP: keep } },
      fragment: { module: raster, entryPoint: 'raster_id', targets: [{ format: ID_FORMAT }] },
      depthStencil: { format: DEPTH, depthWriteEnabled: true, depthCompare: 'greater' },
    });
    const glassLayout = gpu.layout('glass', GPUShaderStage.FRAGMENT, ['textureUnfilterable', 'depthMs']);
    // One pipeline for both views: a second one for another format of target would take 0.34 MB of the 6 that the
    // browser keeps.
    const glassLayers = device.createRenderPipelineAsync({
      label: 'glass',
      layout: device.createPipelineLayout({ bindGroupLayouts: [scene.layout, glassLayout] }),
      vertex: { module: raster, entryPoint: 'glass_vertex' },
      fragment: {
        module: glass,
        entryPoint: 'shade_glass',
        // Panes have no other material.
        constants: { PLAIN: 1 },
        targets: [
          { format: paneLight(device), blend: { color: { srcFactor: 'one', dstFactor: 'one' }, alpha: {} } },
          { format: PASSED, blend: { color: { srcFactor: 'zero', dstFactor: 'src' }, alpha: { operation: 'min', srcFactor: 'one', dstFactor: 'one' } } },
        ],
      },
      depthStencil: { format: DEPTH, depthWriteEnabled: false, depthCompare: 'greater' },
      multisample: { count: 4 },
    });
    const casingLayout = gpu.layout('casings', GPUShaderStage.COMPUTE, ['textureUint', 'depth', 'depthMs', 'textureUnfilterable', 'storageRgba16f']);
    const casings = new Later(Promise.all([
      gpu.compute('lay casings', gpu.module('casings', source('casings')), 'lay_casings', [scene.layout, casingLayout]),
      nearest('nearest casing', KEEP.casing),
    ]).then(([lay, nearest]) => ({ lay, nearest })));
    const whole = new Later(Promise.all([ids('visibility', 0, 4), ids('mirror visibility', 1, 4)]).then(([main, mirror]) => ({ main, mirror })));
    const dissolve = new Later(Promise.all([dissolving('dissolving', 0), dissolving('dissolving mirror', 1)]).then(([main, mirror]) => ({ main, mirror })));
    const sightLayout = gpu.layout('glass sight', GPUShaderStage.COMPUTE, ['textureUint', 'depth', 'depthMs', 'storageRgba16f']);
    const [glassSight, nearestPane, culledMain, culledMirrored, floor, glassPipeline, planMirror, layMirror, shrink, planShadows, shadows, probes, fill, blur, soften, settle, plan, shadePaint, shade, mirrorRays, hits, finish, count] = await Promise.all([
      gpu.compute('glass sight', gpu.module('glass sight', source('glassSight')), 'look_from_glass', [scene.layout, sightLayout]),
      nearest('nearest pane', KEEP.pane),
      ids('culled visibility', 0, 4, true),
      ids('culled mirror visibility', 1, 4, true),
      device.createRenderPipelineAsync({
        label: 'floor depth',
        layout: rasterLayout,
        vertex: { module: raster, entryPoint: 'floor_vertex' },
        fragment: { module: raster, entryPoint: 'floor_id', targets: [{ format: ID_FORMAT }] },
        primitive: { topology: 'triangle-strip' },
        depthStencil: { format: DEPTH, depthWriteEnabled: true, depthCompare: 'greater' },
        multisample: { count: 4 },
      }),
      glassLayers,
      pipeline('plan mirror', 'plan_mirror'),
      pipeline('lay mirror', 'lay_mirror'),
      pipeline('shrink mirror', 'shrink_mirror'),
      pipeline('plan shadows', 'plan_shadows'),
      pipeline('shadows', 'trace_shadows'),
      pipeline('probes', 'trace_probes'),
      pipeline('fill shadows', 'fill_shadows'),
      pipeline('blur shadows', 'blur_shadows'),
      pipeline('soften mirror image', 'soften_probes'),
      pipeline('settle mirror image', 'settle_probes'),
      pipeline('plan shading', 'plan_shading'),
      pipeline('shade paint', 'shade_items', { ONLY_PAINT: 1, PANES: 0 }),
      pipeline('shade', 'shade_items', { PANES: 0 }),
      pipeline('mirror rays', 'trace_mirror_rays'),
      pipeline('reflected car', 'shade_hits'),
      pipeline('finish', 'finish_pixels'),
      pipeline('count groups', 'count_groups'),
      culling.compiled,
    ]);
    return new Realtime(gpu, scene, layout, queueLayout, casingLayout, casings, whole, dissolve, { pipeline: glassSight, layout: sightLayout, readBy: glassLayout }, culling, { culledMain, culledMirrored, floor, glass: glassPipeline, nearestPane }, { planMirror, layMirror, shrink, planShadows, shadows, probes, fill, blur, soften, settle, plan, shadePaint, shade, mirrorRays, hits, finish, count });
  }

  private constructor(
    private readonly gpu: Gpu,
    private readonly scene: Scene,
    private readonly layout: GPUBindGroupLayout,
    private readonly queueLayout: GPUBindGroupLayout,
    private readonly casingLayout: GPUBindGroupLayout,
    /** Until they are there the casings turn to nothing, not to glass. */
    readonly casings: Later<{ lay: GPUComputePipeline; nearest: GPURenderPipeline }>,
    /** For `culls = false`. */
    readonly whole: Later<Record<'main' | 'mirror', GPURenderPipeline>>,
    /** Until they are there the body leaves without fading. */
    readonly dissolve: Later<Record<'main' | 'mirror', GPURenderPipeline>>,
    private readonly sight: { pipeline: GPUComputePipeline; layout: GPUBindGroupLayout; readBy: GPUBindGroupLayout },
    private readonly culling: Culling,
    private readonly raster: Record<'culledMain' | 'culledMirrored' | 'floor' | 'glass' | 'nearestPane', GPURenderPipeline>,
    private readonly compute: Record<ComputeName, GPUComputePipeline>,
  ) {
    this.noShares = gpu.buffer('no shares', 8, GPUBufferUsage.STORAGE);
    this.sampler = gpu.device.createSampler({ magFilter: 'linear', minFilter: 'linear', mipmapFilter: 'linear' });
    const one = (format: GPUTextureFormat, usage: GPUTextureUsageFlags, samples = 1) => gpu.texture('blank', 1, 1, format, GPUTextureUsage.TEXTURE_BINDING | usage, { samples }).createView();
    this.blank = {
      float: one(HDR, 0),
      uintMs: one(ID_FORMAT, GPUTextureUsage.RENDER_ATTACHMENT, 4),
    };
  }

  /** What of it changes textures lets go of them. */
  setQuality(quality: Quality): void {
    // Images that are no longer drawn must not go on showing the last frame that did.
    const same = quality.mirror === this.quality.mirror && (quality.reflections > 0) === (this.quality.reflections > 0);
    this.quality = quality;
    if (!same) this.resize(this.size.width, this.size.height);
  }

  /** Of the floor's mirror image. Without one its textures stay as they are made, black and empty, and as small as their mips allow. */
  private mirrorSize(): [number, number] {
    if (!this.quality.mirror) return [1 << MIRROR_MIPS, 1 << MIRROR_MIPS];
    return [Math.ceil(this.size.width / 2), Math.ceil(this.size.height / 2)];
  }

  resize(width: number, height: number): void {
    if (this.targets) this.gpu.release(...this.targets.textures);
    if (this.glassTargets) this.gpu.release(...this.glassTargets.textures);
    if (this.layer) this.gpu.release(...this.layer.textures);
    this.gpu.release(...this.surfaces.splice(0), ...this.coming.splice(0));
    this.targets = this.glassTargets = this.layer = undefined;
    this.size = { width, height };
  }

  private allocate() {
    const { gpu, layout, sampler, blank } = this;
    const { width, height } = this.size;
    const { RENDER_ATTACHMENT: RENDER, TEXTURE_BINDING: READ, STORAGE_BINDING: STORE, COPY_SRC: COPY } = GPUTextureUsage;
    const [hw, hh] = [Math.ceil(width / 2), Math.ceil(height / 2)];
    const [mw, mh] = this.mirrorSize();
    const ids = gpu.texture('ids', width, height, ID_FORMAT, RENDER | READ, { samples: 4 });
    const depth = gpu.texture('depth', width, height, DEPTH, RENDER | READ | COPY, { samples: 4 });
    const mirrorIds = gpu.texture('mirror ids', mw, mh, ID_FORMAT, RENDER | READ, { samples: 4 });
    const mirrorDepth = gpu.texture('mirror depth', mw, mh, DEPTH, RENDER | READ | COPY, { samples: 4 });
    this.culling.resize({ main: depth, mirror: mirrorDepth });
    const mirror = gpu.texture('mirror', mw, mh, HDR, READ | STORE | COPY | GPUTextureUsage.COPY_DST, { mips: MIRROR_MIPS });
    const mirrorShadow = gpu.texture('mirror shadow', mw, mh, HDR, READ | STORE | COPY | GPUTextureUsage.COPY_DST);
    const mirrorDistance = gpu.texture('mirror distance', mw, mh, 'r32float', READ | STORE);
    const shadows = [0, 1].map((i) => gpu.texture(`shadow ${i}`, hw, hh, HDR, READ | STORE | COPY | GPUTextureUsage.COPY_DST));
    // What single rays met, colour and distance, and the mirror image made of it.
    const [probe, softProbe] = ['reflection probe', 'mirror image'].map((label) => gpu.texture(label, hw, hh, HDR, READ | STORE));
    const imageDistance = gpu.texture('image distance', hw, hh, 'r32float', READ | STORE);
    // Pigment and flakes of paint under all lamps; cleared in every frame, or a texel would go on telling what it once showed.
    const paintLight = ['matt', 'glow'].map((label) => gpu.texture(`paint ${label}`, hw, hh, HDR, READ | STORE | RENDER));
    const { STORAGE, COPY_SRC, INDIRECT } = GPUBufferUsage;
    const lists = Object.keys(LIST).length;
    const counters = gpu.buffer('list counters', lists * COUNTER_BYTES, STORAGE | COPY_SRC);
    const emptyCounters = gpu.buffer('empty counters', lists * COUNTER_BYTES, COPY_SRC, new Uint32Array(Array.from({ length: lists }, () => [0, 1, 1, 0]).flat()));
    const indirect = gpu.buffer('list dispatches', lists * COUNTER_BYTES, INDIRECT);
    const rays = gpu.buffer('mirror rays', hw * hh * 2 * 48, STORAGE);
    const hdr = gpu.texture('hdr', width, height, HDR, READ | STORE);
    const spare = gpu.texture('unused distance', 1, 1, 'r32float', READ | STORE);
    const spareOut = gpu.texture('unused probe', 1, 1, HDR, READ | STORE);
    // Their sizes tell `blur_shadows` which round it is.
    const rounds = [1, 2, 4].flatMap((step) => [1, 2].map((axis) => gpu.texture('blur round', step, axis, 'r32float', READ)));
    const spareColor = gpu.texture('unused color', 1, 1, HDR, READ | STORE);
    // Its size tells `shade_items` to take the list of what is apart.
    const apart = gpu.texture('list apart', 2, 1, 'r32float', READ | STORE);

    const v = (t: GPUTexture) => t.createView();
    const level = (i: number) => mirror.createView({ baseMipLevel: i, mipLevelCount: 1 });
    interface Slots { ids?: GPUTextureView; mirrorIds?: GPUTextureView; mirror?: GPUTextureView; distance?: GPUTextureView; shadow?: GPUTextureView; probe?: GPUTextureView; out: GPUTextureView; outDistance?: GPUTextureView; outProbe?: GPUTextureView; glass?: GPUTextureView[] }
    const bind = (label: string, s: Slots) => gpu.bind(label, layout, [
      s.ids ?? blank.uintMs, s.mirrorIds ?? blank.uintMs, s.mirror ?? v(spareColor), s.distance ?? v(spareColor), s.shadow ?? v(spareColor),
      sampler, s.out, s.outDistance ?? v(spare), s.probe ?? v(spareColor), s.outProbe ?? v(spareOut), ...(s.glass ?? [v(spareColor), v(spareColor)]),
    ]);
    const [s0, s1] = shadows.map(v);
    const shading = (label: string, more: Partial<Slots> = {}) => bind(label, { ids: v(ids), mirror: v(mirror), distance: v(mirrorDistance), shadow: s0, probe: v(probe), out: v(hdr), glass: paintLight.map(v), ...more });
    return {
      counters, emptyCounters, indirect, rays,
      textures: [counters, rays, emptyCounters, indirect, ids, depth, mirrorIds, mirrorDepth, mirror, mirrorShadow, mirrorDistance, ...shadows, probe, softProbe, imageDistance, ...paintLight, apart, hdr, spare, spareOut, spareColor, ...rounds],
      depthTexture: depth, mirrorDepthTexture: mirrorDepth, mirrorTexture: mirror, mirrorTop: level(0), mirrorShadowTexture: mirrorShadow, mirrorShadow: v(mirrorShadow), shadows, blurred: s1, steady: s0,
      ids: v(ids), depth: v(depth), mirrorIds: v(mirrorIds), mirrorDepth: v(mirrorDepth), mirrorDistance: v(mirrorDistance), imageDistance: v(imageDistance), hdr: v(hdr), paintMatt: v(paintLight[0]),
      groups: {
        mirror: (glass?: GPUTextureView[]) => bind('mirror', { ids: v(ids), mirrorIds: v(mirrorIds), shadow: v(mirrorShadow), out: level(0), outDistance: v(mirrorDistance), glass }),
        shrink: Array.from({ length: MIRROR_MIPS - 1 }, (_, i) => bind('shrink', { mirror: level(i), out: level(i + 1) })),
        shadows: bind('shadows', { ids: v(ids), out: s0, outProbe: v(probe) }),
        softPaint: bind('broad light of paint', { ids: v(ids), out: v(paintLight[0]), outProbe: v(paintLight[1]) }),
        fill: bind('fill', { ids: v(ids), shadow: s0, out: s1 }),
        blur: rounds.map((round, i) => bind('blur', { distance: v(round), shadow: i % 2 ? s0 : s1, out: i % 2 ? s1 : s0 })),
        soften: bind('soften', { ids: v(ids), shadow: s0, probe: v(probe), out: v(softProbe), outDistance: v(imageDistance) }),
        settle: bind('settle', { shadow: s0, probe: v(softProbe), out: v(probe) }),
        shade: shading('shade'),
        apart: shading('shade what is apart', { outDistance: v(apart) }),
      },
    };
  }

  /** The lists of surfaces, with the capacities of realtime.wgsl. While parts leave a pixel shows more surfaces, and that room, 33 MB in
   *  a picture of 1920x1080, is held for that time only. New lists are made ahead, one a frame: both at once hold a frame up by 8 ms. */
  private lists(encoder: GPUCommandEncoder): GPUBuffer[] {
    const { scene, gpu } = this;
    const { width, height } = this.size;
    const make = (k: number, roomy: boolean) => {
      const pixels = width * height;
      const surfaces = Math.floor(pixels * (roomy ? 2.5 : 1.5));
      return k === 0 ? gpu.buffer('work lists', (pixels * 2 + surfaces * 2 + Math.ceil(width / 2) * Math.ceil(height / 2) * 4) * 4, GPUBufferUsage.STORAGE)
        : gpu.buffer('light sums', surfaces * 8, GPUBufferUsage.STORAGE);
    };
    const { surfaces, coming } = this;
    if (surfaces.length > 0 && coming.length === 2) {
      gpu.release(...surfaces.splice(0, 2, ...coming.splice(0)));
    } else if (surfaces.length === 0) {
      surfaces.push(make(0, scene.roomy), make(1, scene.roomy));
    }
    if (scene.crowded === scene.roomy) gpu.release(...coming.splice(0));
    else {
      const next = make(coming.length, scene.crowded);
      encoder.clearBuffer(next);
      // The next frame is told of it and takes them.
      if (coming.push(next) === 2) scene.roomy = scene.crowded;
    }
    return surfaces;
  }

  private allocateGlass() {
    const { width, height } = this.size;
    const make = (label: string, format: GPUTextureFormat, samples: number, shrink = 1) =>
      this.gpu.texture(label, Math.ceil(width / shrink), Math.ceil(height / shrink), format,
        GPUTextureUsage.RENDER_ATTACHMENT | (samples === 1 ? GPUTextureUsage.TEXTURE_BINDING : 0), { samples });
    const textures = [
      make('glass added', paneLight(this.gpu.device), 4), make('glass passed', PASSED, 4),
      make('glass added resolved', paneLight(this.gpu.device), 1), make('glass passed resolved', PASSED, 1),
      make('mirror glass added', paneLight(this.gpu.device), 4, 2), make('mirror glass passed', PASSED, 4, 2),
      make('mirror glass added resolved', paneLight(this.gpu.device), 1, 2), make('mirror glass passed resolved', PASSED, 1, 2),
    ];
    const [added, passed, addedResolved, passedResolved, ...mirror] = textures.map((t) => t.createView());
    const { RENDER_ATTACHMENT: RENDER, TEXTURE_BINDING: READ, STORAGE_BINDING: STORE } = GPUTextureUsage;
    const half = (label: string, format: GPUTextureFormat, usage: GPUTextureUsageFlags) => this.gpu.texture(label, Math.ceil(width / 2), Math.ceil(height / 2), format, READ | usage);
    const panes = [half('pane ids', ID_FORMAT, RENDER), half('pane depth', DEPTH, RENDER), half('glass sight', HDR, STORE)];
    const [paneIds, paneDepth, sight] = panes.map((t) => t.createView());
    textures.push(...panes);
    const { readBy } = this.sight;
    const t = this.targets!;
    const lies = (label: string, sight: GPUTextureView, depth: GPUTextureView) => this.gpu.bind(label, readBy, [sight, depth]);
    const sees = { main: lies('glass', sight, t.depth), blind: lies('glass', this.blank.float, t.depth), mirror: lies('mirror glass', this.blank.float, t.mirrorDepth) };
    return { textures, paneIds, paneDepth, sight, sightSize: [Math.ceil(width / 2), Math.ceil(height / 2)], sees, added, passed, addedResolved, passedResolved, mirrorMs: mirror.slice(0, 2), mirror: mirror.slice(2) };
  }

  /** What the nearest casing is found in and laid over the picture with; made when somebody first looks inside. */
  private allocateLayer() {
    const { width, height } = this.size;
    const { RENDER_ATTACHMENT: RENDER, TEXTURE_BINDING: READ, STORAGE_BINDING: STORE } = GPUTextureUsage;
    const ids = this.gpu.texture('casing ids', width, height, ID_FORMAT, RENDER | READ);
    const depth = this.gpu.texture('casing depth', width, height, DEPTH, RENDER | READ);
    const covered = this.gpu.texture('under glass casings', width, height, HDR, READ | STORE);
    return { textures: [ids, depth, covered], ids: ids.createView(), depth: depth.createView(), covered: covered.createView() };
  }

  private draw(pass: GPURenderPassEncoder, mirrored: boolean, keep: (d: DrawRange, role: number) => boolean, bits = 0): void {
    pass.setBindGroup(0, this.scene.bindings);
    pass.setIndexBuffer(this.scene.indexBuffer, 'uint32');
    for (const d of this.scene.draws) {
      if ((mirrored ? d.inMirror : d.inView) && keep(d, XRAY_ROLE[d.part])) pass.drawIndexed(d.indexCount, 1, d.firstIndex, 0, d.firstIndex / 3 + bits);
    }
  }

  /** `steady` when frames are blended. */
  frame(encoder: GPUCommandEncoder, timer: FrameTimer, inside: number, steady: Steady | null, mirrored: Mirrored | null = null): RealtimeFrame {
    if (this.shadows !== this.scene.shadows) {
      this.shadows = this.scene.shadows;
      this.resize(this.size.width, this.size.height);
    }
    this.targets ??= this.allocate();
    const { targets: t, compute, raster } = this;
    const { width, height } = this.size;
    const opaque = (d: DrawRange, role: number) => d.hasOpaque && (role === XRAY_ONLY ? inside > 0 : role !== CASING || inside < 1);

    const visibility = (view: 'main' | 'mirror') => {
      const [label, ids, depth] = view === 'main' ? ['visibility', t.ids, t.depth] as const : ['mirror visibility', t.mirrorIds, t.mirrorDepth] as const;
      const raster = (loadOp: GPULoadOp, record: (pass: GPURenderPassEncoder) => void) => {
        const pass = encoder.beginRenderPass({
          ...timer.pass(label),
          colorAttachments: [{ view: ids, loadOp, storeOp: 'store', clearValue: [0, 0, 0, 0] }],
          depthStencilAttachment: { view: depth, depthLoadOp: loadOp, depthStoreOp: 'store', depthClearValue: 0 },
        });
        record(pass);
        pass.end();
      };
      const floor = (pass: GPURenderPassEncoder) => {
        if (view === 'mirror') return;
        pass.setPipeline(this.raster.floor);
        pass.draw(4);
      };
      const whole = this.whole.value;
      if (!this.culls && whole) {
        raster('clear', (pass) => {
          pass.setPipeline(whole[view]);
          this.draw(pass, view === 'mirror', opaque);
          floor(pass);
        });
        return;
      }
      const portion = (step: 'early' | 'late', k: number) => {
        const choice = encoder.beginComputePass(timer.pass('culling'));
        if (k === 0) this.culling.choose(choice, view, step); else this.culling.gather(choice, view, k);
        choice.end();
        raster(step === 'early' ? 'clear' : 'load', (pass) => {
          const dissolve = this.scene.dissolving ? this.dissolve.value : null;
          pass.setPipeline(dissolve ? dissolve[view] : view === 'main' ? this.raster.culledMain : this.raster.culledMirrored);
          this.culling.draw(pass, k);
          if (step === 'late' && k === PORTIONS - 1) floor(pass);
        });
      };
      portion('early', 0);
      for (let k = 0; k < PORTIONS; k++) portion('late', k);
    };
    const culls = this.culls || !this.whole.value;
    visibility('main');
    if (this.quality.mirror) {
      this.culling.findFloor(encoder, timer, culls);
      visibility('mirror');
    }

    const queue = this.gpu.bind('work lists', this.queueLayout, [t.counters, ...this.lists(encoder), t.rays, this.scene.shares.buffer ?? this.noShares]);
    encoder.copyBufferToBuffer(t.emptyCounters, 0, t.counters, 0, t.counters.size);
    const dispatch = (label: string, work: Work[], fillsLists = false) => {
      const pass = encoder.beginComputePass(timer.pass(label));
      pass.setBindGroup(0, this.scene.bindings);
      pass.setBindGroup(2, queue);
      for (const [name, group, size, height] of work) {
        pass.setPipeline(compute[name]);
        pass.setBindGroup(1, group);
        if (typeof size === 'string') pass.dispatchWorkgroupsIndirect(t.indirect, LIST[size] * COUNTER_BYTES);
        else if (typeof size === 'object') pass.dispatchWorkgroupsIndirect(size.buffer, size.offset);
        else pass.dispatchWorkgroups(Math.ceil(size / 8), Math.ceil(height! / 8));
      }
      if (fillsLists) {
        pass.setPipeline(compute.count);
        pass.dispatchWorkgroups(1);
      }
      pass.end();
      if (fillsLists) encoder.copyBufferToBuffer(t.counters, 0, t.indirect, 0, t.counters.size);
    };
    const g = this.scene.hasGlass ? (this.glassTargets ??= this.allocateGlass()) : null;
    const panes = (d: DrawRange, role: number) => d.hasGlass && (role !== XRAY_ONLY || inside > 0);
    const casings = inside > 0 ? this.casings.value : null;
    const layer = casings ? (this.layer ??= this.allocateLayer()) : null;
    const glassPass = (label: string, mirrored: boolean, targets: { view: GPUTextureView; resolve: GPUTextureView; clear: number }[], depth: GPUTextureView) => {
      const pass = encoder.beginRenderPass({
        ...timer.pass(label),
        colorAttachments: targets.map(({ view, resolve, clear }) => ({ view, resolveTarget: resolve, loadOp: 'clear' as const, storeOp: 'discard' as const, clearValue: [clear, clear, clear, clear] })),
        depthStencilAttachment: { view: depth, depthReadOnly: true },
      });
      pass.setBindGroup(1, g!.sees[mirrored ? 'mirror' : this.quality.glassSight ? 'main' : 'blind']);
      pass.setPipeline(raster.glass);
      // In front of everything, and the shader sees to what stands before them (`shown_of` in glass.wgsl).
      if (this.scene.dissolving) pass.setViewport(0, 0, Math.ceil(width / (mirrored ? 2 : 1)), Math.ceil(height / (mirrored ? 2 : 1)), 1, 1);
      if (mirrored && culls && this.gpu.device.features.has('indirect-first-instance')) {
        pass.setBindGroup(0, this.scene.bindings);
        pass.setIndexBuffer(this.scene.indexBuffer, 'uint32');
        for (const d of this.scene.draws) if (d.inMirror && panes(d, XRAY_ROLE[d.part])) this.culling.drawPane(pass, d);
      } else this.draw(pass, mirrored, panes, mirrored ? MIRRORED_PANE : 0);
      pass.end();
    };
    if (g) {
      if (this.quality.mirror) glassPass('mirror glass', true, [{ view: g.mirrorMs[0], resolve: g.mirror[0], clear: 0 }, { view: g.mirrorMs[1], resolve: g.mirror[1], clear: 1 }], t.mirrorDepth);
    }
    const [hw, hh] = [Math.ceil(width / 2), Math.ceil(height / 2)];
    const [mw, mh] = this.mirrorSize();
    const mirror = t.groups.mirror(g?.mirror);
    // Without these rays their lists stay empty; on a phone an empty pass costs time too.
    const casts = this.shadows === 'rays';
    if (this.quality.mirror) {
      dispatch('mirror plan', [['planMirror', mirror, this.culling.counted]], true);
      if (casts) {
        dispatch('mirror shadows', [['shadows', mirror, 'mirrorShadows']]);
        encoder.copyTextureToTexture({ texture: t.mirrorTexture }, { texture: t.mirrorShadowTexture }, [mw, mh]);
      }
      dispatch('mirror shading', [['hits', mirror, 'floorHits'], ['layMirror', mirror, this.culling.counted]]);
      // Before the floor blurs it: behind the blur a lamp that one texel catches in one frame only is a blob that jumps.
      if (steady) {
        steady('floor', encoder, timer, t.mirrorIds, t.mirrorTop, t.mirrorShadow, mw, mh);
        encoder.copyTextureToTexture({ texture: t.mirrorShadowTexture }, { texture: t.mirrorTexture }, [mw, mh]);
      }
      mirrored?.(t.mirrorTop, t.mirrorDepth, mw, mh);
      dispatch('mirror shrink', t.groups.shrink.map((g, i): Work => ['shrink', g, mw >> (i + 1), mh >> (i + 1)]));
    }
    // Of the half-resolution images baked shade needs only the shadow on a matte floor.
    const onFloor = this.shadows === 'baked' && this.scene.matteFloor;
    const images = this.shadows !== 'baked' || this.quality.reflections > 0 || onFloor;
    // The first texture alone tells which texels hold something.
    encoder.beginRenderPass({ label: 'clear paint light', colorAttachments: [{ view: t.paintMatt, loadOp: 'clear', storeOp: 'store', clearValue: [0, 0, 0, 0] }] }).end();
    if (images) {
      dispatch('shadow plan', [['planShadows', t.groups.shadows, hw, hh]], true);
      dispatch('paint light', [['shadePaint', t.groups.softPaint, 'softPaint']]);
    }
    if (casts || onFloor) dispatch('shadows', [['shadows', t.groups.shadows, 'shadows']]);
    if (this.quality.reflections > 0) {
      dispatch('probes', [['probes', t.groups.shadows, 'probes']], true);
      dispatch('probe hits', [['hits', t.groups.shadows, 'probeHits']]);
    }
    if (images) {
      dispatch('shadow fill plan', [['fill', t.groups.fill, hw, hh]], true);
      if (casts || onFloor) dispatch('shadow fill', [['shadows', t.groups.fill, 'fills']]);
      dispatch('shadow blur', t.groups.blur.map((g): Work => ['blur', g, hw, hh]));
      if (steady && (casts || onFloor)) steady('car', encoder, timer, t.ids, t.blurred, t.steady, hw, hh);
      else encoder.copyTextureToTexture({ texture: t.shadows[1] }, { texture: t.shadows[0] }, [hw, hh]);
      dispatch('soften mirror image', [['soften', t.groups.soften, hw, hh], ['settle', t.groups.settle, hw, hh]]);
    }
    dispatch('shading plan', [['plan', t.groups.shade, width, height]], true);
    if (casts) dispatch('thin shadows', [['shadows', t.groups.shade, 'thin']]);
    dispatch('shading', [['shadePaint', t.groups.shade, 'painted'], ['shadePaint', t.groups.apart, 'edgedPaint'], ['shade', t.groups.shade, 'others'], ['shade', t.groups.apart, 'woven']], true);
    if (this.shadows !== 'baked' || this.quality.reflections > 0) {
      dispatch('mirror rays', [['mirrorRays', t.groups.shade, 'rays']], true);
      dispatch('ray hits', [['hits', t.groups.shade, 'rayHits']]);
    }
    dispatch('finish', [['finish', t.groups.shade, width, height]]);

    const picture = { hdr: layer?.covered ?? t.hdr, ids: t.ids, depth: t.depth, mirrorDistance: t.mirrorDistance, mirrorIds: t.mirrorIds, imageDistance: t.imageDistance };
    if (casings && layer) {
      const sort = encoder.beginRenderPass({
        ...timer.pass('nearest casing'),
        colorAttachments: [{ view: layer.ids, loadOp: 'clear', storeOp: 'store', clearValue: [0, 0, 0, 0] }],
        depthStencilAttachment: { view: layer.depth, depthLoadOp: 'clear', depthStoreOp: 'store', depthClearValue: 0 },
      });
      sort.setPipeline(casings.nearest);
      this.draw(sort, false, (d, role) => role === CASING && d.hasOpaque);
      sort.end();
      const pass = encoder.beginComputePass(timer.pass('casings'));
      pass.setPipeline(casings.lay);
      pass.setBindGroup(0, this.scene.bindings);
      pass.setBindGroup(1, this.gpu.bind('casings', this.casingLayout, [layer.ids, layer.depth, t.depth, t.hdr, layer.covered]));
      pass.dispatchWorkgroups(Math.ceil(width / 8), Math.ceil(height / 8));
      pass.end();
    }
    if (!g) return { ...picture, glass: null };
    if (this.quality.glassSight) this.lookFromGlass(encoder, timer, g, t.depth, panes);
    glassPass('glass', false, [{ view: g.added, resolve: g.addedResolved, clear: 0 }, { view: g.passed, resolve: g.passedResolved, clear: 1 }], t.depth);
    return { ...picture, glass: { added: g.addedResolved, passed: g.passedResolved } };
  }

  /** What the nearest pane sees of the lamps it mirrors. */
  private lookFromGlass(encoder: GPUCommandEncoder, timer: FrameTimer, g: ReturnType<Realtime['allocateGlass']>, depth: GPUTextureView, panes: (d: DrawRange, role: number) => boolean): void {
    const nearest = encoder.beginRenderPass({
      ...timer.pass('nearest pane'),
      colorAttachments: [{ view: g.paneIds, loadOp: 'clear', storeOp: 'store', clearValue: [0, 0, 0, 0] }],
      depthStencilAttachment: { view: g.paneDepth, depthLoadOp: 'clear', depthStoreOp: 'store', depthClearValue: 0 },
    });
    nearest.setPipeline(this.raster.nearestPane);
    this.draw(nearest, false, panes);
    nearest.end();
    const look = encoder.beginComputePass(timer.pass('glass sight'));
    look.setPipeline(this.sight.pipeline);
    look.setBindGroup(0, this.scene.bindings);
    look.setBindGroup(1, this.gpu.bind('glass sight', this.sight.layout, [g.paneIds, g.paneDepth, depth, g.sight]));
    look.dispatchWorkgroups(Math.ceil(g.sightSize[0] / 8), Math.ceil(g.sightSize[1] / 8));
    look.end();
  }
}
