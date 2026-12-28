// Device creation plus the few allocation helpers everything else uses. Keeps the byte count honest.
import { Lacking } from '../needs';

const OPTIONAL_FEATURES = ['timestamp-query', 'rg11b10ufloat-renderable', 'indirect-first-instance'] as const;

/** What was asked of the graphics card is sent on its way, and everybody else gets a turn, on the page and in Chrome's graphics
 *  process. That one also brings pictures to the screen, and what comes in one breath it does in one breath. */
export const pause = (): Promise<void> => scheduler.postTask(() => {});

/** Chrome checks sizes that the graphics card worked out, and converts its clock, by small shaders of its own. It compiles them on
 *  the thread that brings pictures to the screen, when a frame first needs them: 50 to 90 ms. Better at once, while nothing moves. */
async function firstUse(device: GPUDevice): Promise<void> {
  const module = device.createShaderModule({ code: '@vertex fn at() -> @builtin(position) vec4f { return vec4f(); } @compute @workgroup_size(1) fn nothing() {}' });
  const format = 'depth16unorm';
  const [pipeline, compute] = await Promise.all([
    device.createRenderPipelineAsync({ layout: 'auto', vertex: { module }, depthStencil: { format, depthWriteEnabled: false, depthCompare: 'always' } }),
    device.createComputePipelineAsync({ layout: 'auto', compute: { module } }),
  ]);
  const { INDIRECT, INDEX, QUERY_RESOLVE } = GPUBufferUsage;
  const sizes = device.createBuffer({ size: 256, usage: INDIRECT | INDEX | QUERY_RESOLVE });
  const depth = device.createTexture({ size: [1, 1], format, usage: GPUTextureUsage.RENDER_ATTACHMENT });
  const query = device.features.has('timestamp-query') ? device.createQuerySet({ type: 'timestamp', count: 2 }) : null;
  const encoder = device.createCommandEncoder();
  const pass = encoder.beginRenderPass({ colorAttachments: [], depthStencilAttachment: { view: depth.createView(), depthReadOnly: true }, ...(query && { timestampWrites: { querySet: query, beginningOfPassWriteIndex: 0, endOfPassWriteIndex: 1 } }) });
  pass.setPipeline(pipeline);
  pass.setIndexBuffer(sizes, 'uint32');
  pass.drawIndexedIndirect(sizes, 0);
  pass.end();
  const work = encoder.beginComputePass();
  work.setPipeline(compute);
  work.dispatchWorkgroupsIndirect(sizes, 0);
  work.end();
  if (query) encoder.resolveQuerySet(query, 0, 2, sizes, 0);
  device.queue.submit([encoder.finish()]);
  for (const used of [sizes, depth, query]) used?.destroy();
}

/** One device can be made of each answer. */
export const askForCard = (): Promise<GPUAdapter | null> => navigator.gpu.requestAdapter({ powerPreference: 'high-performance' });

export class Gpu {
  allocatedBytes = 0;
  /** Bytes per buffer label. */
  readonly bufferBytes: Record<string, number> = {};
  readonly timed: boolean;
  private readonly sizes = new WeakMap<GPUTexture, number>();

  /** Resolves when the card stops. The page itself never ends a device, so whatever the reason, it is a loss. */
  readonly lost: Promise<void>;

  /** Hears the label of every pipeline of the first picture as soon as it is compiled. */
  onCompiled = (_label: string): void => {};

  private constructor(readonly adapter: GPUAdapter, readonly device: GPUDevice) {
    this.timed = device.features.has('timestamp-query');
    this.lost = device.lost.then(({ message }) => console.warn(`The graphics card has stopped: ${message}`));
  }

  /** `rays`: for the big renderer, which reads the number of the triangle it draws. */
  static async create(card: Promise<GPUAdapter | null>, rays: boolean): Promise<Gpu> {
    const adapter = await card;
    if (!adapter) throw new Lacking('card');
    if (rays && !adapter.features.has('primitive-index')) throw new Error('This page needs a newer browser: its WebGPU has no primitive-index.');
    const { limits } = adapter;
    const device = await adapter.requestDevice({
      requiredFeatures: [...(rays ? ['primitive-index' as GPUFeatureName] : []), ...OPTIONAL_FEATURES.filter((f) => adapter.features.has(f))],
      requiredLimits: {
        maxBufferSize: limits.maxBufferSize,
        maxStorageBufferBindingSize: limits.maxStorageBufferBindingSize,
        maxStorageBuffersPerShaderStage: Math.min(16, limits.maxStorageBuffersPerShaderStage),
      },
    });
    device.addEventListener('uncapturederror', (e) => console.error(e.error.message));
    firstUse(device).catch((error: unknown) => console.error(error));
    return new Gpu(adapter, device);
  }

  buffer(label: string, size: number, usage: GPUBufferUsageFlags, data?: BufferSource): GPUBuffer {
    const buffer = this.device.createBuffer({ label, size: Math.max(16, Math.ceil(size / 4) * 4), usage: usage | GPUBufferUsage.COPY_DST });
    this.allocatedBytes += buffer.size;
    this.bufferBytes[label] = buffer.size;
    if (data && size) this.device.queue.writeBuffer(buffer, 0, data);
    return buffer;
  }

  /** Room behind `old` for `more` bytes, what it holds copied over. The old one is given back: whatever was sent before still finds it.
   *  `free` instead, if somebody else still has to send work that reads it. */
  longer(label: string, old: GPUBuffer, more: number, usage: GPUBufferUsageFlags, free = (buffer: GPUBuffer) => this.release(buffer)): GPUBuffer {
    const buffer = this.buffer(label, old.size + more, usage);
    const encoder = this.device.createCommandEncoder();
    encoder.copyBufferToBuffer(old, 0, buffer, 0, old.size);
    this.device.queue.submit([encoder.finish()]);
    free(old);
    return buffer;
  }

  texture(label: string, width: number, height: number, format: GPUTextureFormat, usage: GPUTextureUsageFlags, options: { samples?: number; mips?: number; layers?: number } = {}): GPUTexture {
    const { samples = 1, mips = 1, layers = 1 } = options;
    const texture = this.device.createTexture({ label, size: [width, height, layers], format, usage, sampleCount: samples, mipLevelCount: mips });
    const bytes = width * height * layers * TEXEL_BYTES[format]! * samples * (mips > 1 ? 4 / 3 : 1);
    this.sizes.set(texture, bytes);
    this.allocatedBytes += bytes;
    return texture;
  }

  /** Destroy whatever exists; used on resize. */
  release(...resources: (GPUTexture | GPUBuffer | undefined)[]): void {
    for (const r of resources) {
      if (!r) continue;
      this.allocatedBytes -= 'sampleCount' in r ? (this.sizes.get(r) ?? 0) : r.size;
      r.destroy();
    }
  }

  module(label: string, code: string): GPUShaderModule {
    const module = this.device.createShaderModule({ label, code });
    void module.getCompilationInfo().then((info) => {
      for (const m of info.messages) {
        if (m.type === 'error') console.error(`${label}:${m.lineNum}:${m.linePos} ${m.message}\n${code.split('\n')[m.lineNum - 1] ?? ''}`);
      }
    });
    return module;
  }

  compute(label: string, module: GPUShaderModule, entryPoint: string, layouts: GPUBindGroupLayout[], constants?: Record<string, number>): Promise<GPUComputePipeline> {
    return this.device.createComputePipelineAsync({
      label,
      layout: this.device.createPipelineLayout({ bindGroupLayouts: layouts }),
      compute: { module, entryPoint, constants },
    });
  }

  /** Bind group layout and factory from a compact description, in binding order. */
  layout(label: string, visibility: GPUShaderStageFlags, kinds: BindingKind[]): GPUBindGroupLayout {
    return this.device.createBindGroupLayout({
      label,
      entries: kinds.map((kind, binding) => ({ binding, visibility, ...BINDINGS[kind] })),
    });
  }

  bind(label: string, layout: GPUBindGroupLayout, resources: (GPUBuffer | GPUTextureView | GPUSampler)[]): GPUBindGroup {
    return this.device.createBindGroup({
      label,
      layout,
      entries: resources.map((r, binding) => ({ binding, resource: r instanceof GPUBuffer ? { buffer: r } : r })),
    });
  }
}

const TEXEL_BYTES: Partial<Record<GPUTextureFormat, number>> = {
  r8unorm: 1, rg8unorm: 2, rgba8unorm: 4, rg16uint: 4, r32float: 4, rg16float: 4, rgba16float: 8, rgba32uint: 16, rg11b10ufloat: 4, depth32float: 4, depth16unorm: 2,
};

const BINDINGS = {
  uniform: { buffer: { type: 'uniform' } },
  read: { buffer: { type: 'read-only-storage' } },
  write: { buffer: { type: 'storage' } },
  texture: { texture: { sampleType: 'float' } },
  textureArray: { texture: { sampleType: 'float', viewDimension: '2d-array' } },
  textureUnfilterable: { texture: { sampleType: 'unfilterable-float' } },
  textureUnfilterableMs: { texture: { sampleType: 'unfilterable-float', multisampled: true } },
  textureUint: { texture: { sampleType: 'uint' } },
  textureUintMs: { texture: { sampleType: 'uint', multisampled: true } },
  depthMs: { texture: { sampleType: 'depth', multisampled: true } },
  depth: { texture: { sampleType: 'depth' } },
  sampler: { sampler: { type: 'filtering' } },
  storageRgba16f: { storageTexture: { access: 'write-only', format: 'rgba16float' } },
  storageR32f: { storageTexture: { access: 'write-only', format: 'r32float' } },
  storageRgba8: { storageTexture: { access: 'write-only', format: 'rgba8unorm' } },
} satisfies Record<string, Partial<GPUBindGroupLayoutEntry>>;
export type BindingKind = keyof typeof BINDINGS;

/** GPU time of the last finished frame, from timestamps at its first and last pass. */
export class FrameTimer {
  gpuMs: number | null = null;
  private readonly query?: GPUQuerySet;
  private readonly resolved?: GPUBuffer;
  private readonly idle: GPUBuffer[] = [];
  private readonly labels: string[] = [];
  /** Milliseconds per labelled pass, for tuning. */
  readonly passes: Record<string, number> = {};
  /** Sums since the last reset, for benchmarks that want averages per pass. */
  private readonly totals = new Map<string, { ms: number; frames: number }>();
  private static readonly MAX = 64;

  constructor(private readonly gpu: Gpu) {
    if (!gpu.timed) return;
    this.query = gpu.device.createQuerySet({ type: 'timestamp', count: FrameTimer.MAX * 2 });
    this.resolved = gpu.buffer('timestamps', FrameTimer.MAX * 16, GPUBufferUsage.QUERY_RESOLVE | GPUBufferUsage.COPY_SRC);
  }

  reset(): void { this.totals.clear(); }
  averages(): Record<string, number> {
    return Object.fromEntries([...this.totals].map(([label, t]) => [label, t.ms / t.frames]));
  }

  begin(): void { this.labels.length = 0; }

  /** Spread into a pass descriptor. */
  pass(label: string): { label: string; timestampWrites?: GPURenderPassTimestampWrites } {
    if (!this.query || this.labels.length >= FrameTimer.MAX) return { label };
    const i = this.labels.push(label) - 1;
    return { label, timestampWrites: { querySet: this.query, beginningOfPassWriteIndex: i * 2, endOfPassWriteIndex: i * 2 + 1 } };
  }

  /** Records the readback; call the returned function right after submit. */
  resolve(encoder: GPUCommandEncoder): () => void {
    const n = this.labels.length;
    if (!this.query || !this.resolved || n === 0) return () => {};
    const { device } = this.gpu;
    const staging = this.idle.pop() ?? device.createBuffer({ size: FrameTimer.MAX * 16, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
    encoder.resolveQuerySet(this.query, 0, n * 2, this.resolved, 0);
    encoder.copyBufferToBuffer(this.resolved, 0, staging, 0, n * 16);
    const labels = [...this.labels];
    return () => {
      void staging.mapAsync(GPUMapMode.READ).then(() => {
        const t = new BigUint64Array(staging.getMappedRange(0, n * 16));
        let first = t[0];
        let last = t[1];
        for (const key of Object.keys(this.passes)) delete this.passes[key];
        labels.forEach((label, i) => {
          if (t[i * 2] < first) first = t[i * 2];
          if (t[i * 2 + 1] > last) last = t[i * 2 + 1];
          this.passes[label] = (this.passes[label] ?? 0) + Number(t[i * 2 + 1] - t[i * 2]) / 1e6;
        });
        for (const [label, ms] of Object.entries(this.passes)) {
          const total = this.totals.get(label) ?? { ms: 0, frames: 0 };
          this.totals.set(label, { ms: total.ms + ms, frames: total.frames + 1 });
        }
        this.gpuMs = Number(last - first) / 1e6;
        staging.unmap();
        this.idle.push(staging);
      }, () => { /* device lost or destroyed */ });
    };
  }
}
