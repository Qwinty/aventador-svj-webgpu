// Light and openness of every corner of a mesh, worked out on the graphics card instead of by shadow rays in every frame:
// see baked.wgsl. Nothing here is compiled or allocated until somebody asks for a `Baker`; import it with `import()`.
import { PART_COUNT } from '../generated/abi';
import bakedCode from '../shaders/baked.wgsl?raw';
import readCode from '../shaders/baked_light.wgsl?raw';
import type { Gpu } from './device';
import type { LightName } from '../contracts';
import { CABIN_LIGHT_AT, EMISSION_AT, FRAME_WORDS, LIGHT_POINT_BYTES, LIGHT_POINTS, LIGHTS_AT, MATERIAL_BYTES, PAINT_ROWS, QUALITY_AT, RIMS_AT, SHARES_AT } from './frame';
import { LIGHT_FLOATS, packLights, SETUPS, sharesOf, wheelsOf } from './lights';
import { GLASS_MATERIALS } from './prepare';
import { reachable } from './reachable';
import { pieces } from './shaders';

/** What the baker writes per corner. */
export const BAKED_BYTES = 12;
/** Same as in baked.wgsl. */
const SIDES = 96;
const NEAREST = 32;
/** Pixels of the car's picture from one side, and how many of them share a texture. */
const PICTURE = 1024;
const ACROSS = 4;
const DOWN = 2;
const AT_ONCE = ACROSS * DOWN;
/** The pictures show what lies within this distance of a point above the middle of the car. */
const HALF_BOX = 2.8;
const MIDDLE = 0.5;
const SIDE_WORDS = 24;
/** Corners lit in one piece of work: a few milliseconds even on a phone. */
const CORNERS_AT_ONCE = 1 << 18;
const SEEN_AT_ONCE = 65535 * 64;

type Direction = [number, number, number];

/** As `side_direction` in baked.wgsl. */
function sideDirection(k: number): Direction {
  const y = 1 - (2 * k + 1) / SIDES;
  const ring = Math.sqrt(1 - y * y);
  const turn = k * Math.PI * (3 - Math.sqrt(5));
  return [ring * Math.cos(turn), y, ring * Math.sin(turn)];
}

/** `Side`: what stands towards the side is at depth 0, what lies behind the car at 1. */
function sideWords(k: number, out: Float32Array, at: number): void {
  const to = sideDirection(k);
  const ring = Math.hypot(to[0], to[2]);
  const right = [to[2] / ring, 0, -to[0] / ring];
  const up = [to[1] * right[2], to[2] * right[0] - to[0] * right[2], -to[1] * right[0]];
  for (let c = 0; c < 3; c++) out.set([right[c] / HALF_BOX, up[c] / HALF_BOX, -to[c] / (2 * HALF_BOX), 0], at + c * 4);
  out.set([0, (-up[1] * MIDDLE) / HALF_BOX, 0.5 + (to[1] * MIDDLE) / (2 * HALF_BOX), 1], at + 12);
  const place = k % AT_ONCE;
  out.set([(place % ACROSS) / ACROSS, Math.floor(place / ACROSS) / DOWN, 1 / ACROSS, 1 / DOWN], at + 16);
  new Uint32Array(out.buffer)[at + 20] = k;
}

/** The numbers of the four sides around every direction. */
function nearestSides(): Uint32Array<ArrayBuffer> {
  const sides = Array.from({ length: SIDES }, (_, k) => sideDirection(k));
  return Uint32Array.from({ length: NEAREST * NEAREST }, (_, i) => {
    const e = [i % NEAREST, Math.floor(i / NEAREST)].map((cell) => ((cell + 0.5) / NEAREST) * 2 - 1);
    const y = 1 - Math.abs(e[0]) - Math.abs(e[1]);
    const [x, z] = y >= 0 ? e : [(1 - Math.abs(e[1])) * (e[0] < 0 ? -1 : 1), (1 - Math.abs(e[0])) * (e[1] < 0 ? -1 : 1)];
    const four = sides.map((s, k) => [s[0] * x + s[1] * y + s[2] * z, k]).sort((a, b) => b[0] - a[0]).slice(0, 4);
    return four.reduce((word, [, k], j) => word | (k << (8 * j)), 0) >>> 0;
  });
}

/** WGSL that declares the buffers of the mesh as `@group(2) @binding(0..)`, read-only storage, and
 * `struct Corner { p: vec3f, n: vec3f, part: u32, material: u32, solid: bool }` with `fn corner_at(i: u32) -> Corner`. What is not solid,
 * glass, lets the light through; all corners of a triangle say the same. */
export interface CornerLayout {
  code: string;
  buffers: number;
}
/** The 32 bytes a corner that the big renderer keeps. */
export const PLAIN_CORNERS: CornerLayout = {
  buffers: 1,
  code: `@group(2) @binding(0) var<storage, read> plain_corners: array<Vertex>;
struct Corner { p: vec3f, n: vec3f, part: u32, material: u32, solid: bool }
fn corner_at(i: u32) -> Corner {
  let v = plain_corners[i];
  let material = v.material_part & 0xffffu;
  return Corner(vec3f(v.x, v.y, v.z), oct_decode(v.normal), v.material_part >> 16u, material, ${[...GLASS_MATERIALS].map((id) => `material != ${id}u`).join(' && ')});
}`,
};

/** What is written per corner. The studio's light unless told otherwise. */
export interface BakedResult {
  /** WGSL after baked.wgsl with a stage that writes `baked_out`. */
  code: string;
  entryPoint: string;
  /** Level of the lamps in the cabin. */
  cabinLight: number;
  /** The hall burns as for the bare mechanics (`hallFor` in departure.ts). */
  bare?: boolean;
  /** What the wheels get of each lamp is in it. If not, whoever reads it asks `frame.rims`, which follow the body. */
  wheels?: boolean;
}
const LIGHT: BakedResult = { code: '', entryPoint: 'bake_corners', cabinLight: 0 };

/** The whole module of a `Baker`. */
export const bakerCode = (corners: CornerLayout, result = LIGHT): string => reachable([...pieces('setup'), readCode, corners.code, bakedCode, result.code]);

export interface BakeJob {
  buffers: GPUBuffer[];
  corners: number;
  /** 32-bit, all of them: what is there throws shadows. */
  indices: GPUBuffer;
  indexCount: number;
  /** A matrix per part, as in `FrameInput.pose`. */
  pose: Float32Array<ArrayBuffer>;
  /** STORAGE, `BAKED_BYTES` per corner. Holds the old light until all sides have been looked at, then changes in pieces. */
  out: GPUBuffer;
  /** Called between two pieces of work; the rest of the page gets its turn there. */
  pause?: () => Promise<unknown>;
  /** Drawn in one piece of work, 1, 2, 4 or 8. */
  sidesAtOnce?: number;
}

export class Baker {
  private constructor(
    private readonly gpu: Gpu,
    private readonly draw: GPURenderPipeline,
    private readonly see: GPUComputePipeline,
    private readonly light: GPUComputePipeline,
    private readonly studio: { frame: GPUBuffer; points: GPUBuffer; nearest: GPUBuffer },
  ) {}

  /** `lamps`: which light to work out; what it writes holds for that one alone. */
  static async create(gpu: Gpu, corners: CornerLayout, lamps: LightName, result: BakedResult = LIGHT): Promise<Baker> {
    const { device } = gpu;
    const { COMPUTE, VERTEX } = GPUShaderStage;
    const module = gpu.module('baked', bakerCode(corners, result));
    const read: GPUBufferBindingLayout = { type: 'read-only-storage' };
    const scene = device.createBindGroupLayout({
      label: 'baked scene',
      entries: [{ binding: 0, visibility: COMPUTE, buffer: {} }, { binding: 6, visibility: COMPUTE | VERTEX, buffer: read }, { binding: 8, visibility: COMPUTE, buffer: read }],
    });
    const mesh = gpu.layout('baked corners', COMPUTE | VERTEX, Array.from({ length: corners.buffers }, () => 'read' as const));
    const stage = (entryPoint: string, kinds: Parameters<Gpu['layout']>[2]) => gpu.compute(entryPoint, module, entryPoint, [scene, gpu.layout(entryPoint, COMPUTE, kinds), mesh]);
    const [draw, see, light, tables] = await Promise.all([
      device.createRenderPipelineAsync({
        label: 'side of the car',
        layout: device.createPipelineLayout({ bindGroupLayouts: [scene, gpu.layout('side', VERTEX, ['uniform']), mesh] }),
        vertex: { module, entryPoint: 'side_vertex' },
        depthStencil: { format: 'depth16unorm', depthWriteEnabled: true, depthCompare: 'less' },
      }),
      stage('see_corners', ['uniform', 'write', 'read', 'depth']),
      stage(result.entryPoint, ['uniform', 'write', 'read', 'write']),
      device.createComputePipelineAsync({ label: 'baked tables', layout: 'auto', compute: { module, entryPoint: 'setup_tables' } }),
    ]);

    // The lamps at full strength: how far each of them is up is asked when the light is read.
    const { STORAGE, UNIFORM } = GPUBufferUsage;
    const words = new Float32Array(FRAME_WORDS);
    const setup = SETUPS[lamps];
    packLights(words, LIGHTS_AT, true, setup);
    words.set(sharesOf(setup), SHARES_AT);
    words.set(result.wheels ? wheelsOf(setup, result.bare ? 1 : 0) : Array<number>(16).fill(1), RIMS_AT);
    words[CABIN_LIGHT_AT] = result.cabinLight;
    if (result.bare) {
      setup.bare.forEach((gain, k) => { for (let i = 0; i < 3; i++) words[LIGHTS_AT + k * LIGHT_FLOATS + EMISSION_AT + i] *= gain; });
      words[QUALITY_AT + 3] = 1;
    }
    const frame = gpu.buffer('baked frame', words.byteLength, UNIFORM, words);
    const points = gpu.buffer('baked light points', LIGHT_POINTS * LIGHT_POINT_BYTES, STORAGE);
    const nearest = gpu.buffer('baked nearest', NEAREST * NEAREST * 4, STORAGE, nearestSides());
    // No materials but the rows of the paint, which it leaves alone.
    const materials = gpu.buffer('baked no materials', PAINT_ROWS * MATERIAL_BYTES, STORAGE);
    const encoder = device.createCommandEncoder();
    const pass = encoder.beginComputePass();
    pass.setPipeline(tables);
    pass.setBindGroup(0, gpu.bind('baked tables', tables.getBindGroupLayout(0), [frame]));
    pass.setBindGroup(1, gpu.bind('baked tables', tables.getBindGroupLayout(1), [materials, points]));
    pass.dispatchWorkgroups(1);
    pass.end();
    device.queue.submit([encoder.finish()]);
    gpu.release(materials);
    return new Baker(gpu, draw, see, light, { frame, points, nearest });
  }

  /** Fills `out` for the car in this pose. One at a time for the same `out`. */
  async bake({ buffers, corners: count, indices, indexCount, pose, out, pause, sidesAtOnce = AT_ONCE }: BakeJob): Promise<void> {
    const { gpu, studio } = this;
    const { device } = gpu;
    const { queue } = device;
    const { STORAGE, UNIFORM } = GPUBufferUsage;
    const posed = gpu.buffer('baked pose', PART_COUNT * 64, STORAGE, pose);
    const seen = gpu.buffer('baked seen', count * 12, STORAGE);
    const piece = gpu.buffer('baked piece', 16, UNIFORM);
    const sides = gpu.buffer('baked sides', AT_ONCE * SIDE_WORDS * 4, STORAGE);
    const single = Array.from({ length: AT_ONCE }, (_, i) => gpu.buffer(`baked side ${i}`, SIDE_WORDS * 4, UNIFORM));
    const depth = gpu.texture('baked depth', PICTURE * ACROSS, PICTURE * DOWN, 'depth16unorm', GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.TEXTURE_BINDING);
    const view = depth.createView();
    const scene = device.createBindGroup({
      layout: this.see.getBindGroupLayout(0),
      entries: [{ binding: 0, resource: { buffer: studio.frame } }, { binding: 6, resource: { buffer: posed } }, { binding: 8, resource: { buffer: studio.points } }],
    });
    const mesh = gpu.bind('baked corners', this.see.getBindGroupLayout(2), buffers);
    const drawing = single.map((buffer) => gpu.bind('baked side', this.draw.getBindGroupLayout(1), [buffer]));
    const seeing = gpu.bind('baked see', this.see.getBindGroupLayout(1), [piece, seen, sides, view]);
    const lighting = gpu.bind('baked light', this.light.getBindGroupLayout(1), [piece, seen, studio.nearest, out]);
    const rest = async () => {
      await queue.onSubmittedWorkDone();
      await pause?.();
    };
    const run = (encoder: GPUCommandEncoder, pipeline: GPUComputePipeline, group: GPUBindGroup, first: number, most: number) => {
      const n = Math.min(count - first, most);
      queue.writeBuffer(piece, 0, new Uint32Array([first, n]));
      const pass = encoder.beginComputePass();
      pass.setPipeline(pipeline);
      [scene, group, mesh].forEach((g, i) => pass.setBindGroup(i, g));
      pass.dispatchWorkgroups(Math.ceil(n / 64));
      pass.end();
      queue.submit([encoder.finish()]);
    };

    for (let from = 0; from < SIDES; from += AT_ONCE) {
      const words = new Float32Array(AT_ONCE * SIDE_WORDS);
      for (let i = 0; i < AT_ONCE; i++) {
        sideWords(from + i, words, i * SIDE_WORDS);
        queue.writeBuffer(single[i], 0, words, i * SIDE_WORDS, SIDE_WORDS);
      }
      queue.writeBuffer(sides, 0, words);
      let encoder = device.createCommandEncoder();
      for (let drawn = 0; drawn < AT_ONCE; drawn += sidesAtOnce) {
        const pass = encoder.beginRenderPass({ colorAttachments: [], depthStencilAttachment: { view, depthLoadOp: drawn ? 'load' : 'clear', depthStoreOp: 'store', depthClearValue: 1 } });
        pass.setPipeline(this.draw);
        pass.setBindGroup(0, scene);
        pass.setBindGroup(2, mesh);
        pass.setIndexBuffer(indices, 'uint32');
        for (let i = drawn; i < drawn + sidesAtOnce; i++) {
          pass.setViewport((i % ACROSS) * PICTURE, Math.floor(i / ACROSS) * PICTURE, PICTURE, PICTURE, 0, 1);
          pass.setBindGroup(1, drawing[i]);
          pass.drawIndexed(indexCount);
        }
        pass.end();
        if (sidesAtOnce === AT_ONCE) break;
        queue.submit([encoder.finish()]);
        encoder = device.createCommandEncoder();
        await rest();
      }
      for (let first = 0; first < count; first += SEEN_AT_ONCE) run(first ? device.createCommandEncoder() : encoder, this.see, seeing, first, SEEN_AT_ONCE);
      await rest();
    }
    for (let first = 0; first < count; first += CORNERS_AT_ONCE) {
      run(device.createCommandEncoder(), this.light, lighting, first, CORNERS_AT_ONCE);
      await rest();
    }
    gpu.release(posed, seen, piece, sides, ...single, depth);
  }

  /** After the last `bake`. */
  release(): void { this.gpu.release(...Object.values(this.studio)); }
}
