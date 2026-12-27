// Remembers the half-resolution shadows, and the car's image in the floor, from one frame to the next. See shaders/shadow_memory.wgsl.
import type { FrameTimer, Gpu } from './device';
import type { CameraFrame } from './math';
import type { Scene } from './scene';
import { source } from './shaders';
import type { Shift } from './temporal';

const HDR: GPUTextureFormat = 'rgba16float';
/** Frames that a shadow remembers while something moves; two in a row share their rays. */
const FRAMES = 8;
/** The sample that stands for a texel, as in the shader. */
const LOOKS = [0.625, 0.875];
/** The same for the floor's image, in pixels of the screen. */
const MIRROR_LOOKS = [0.75, 0.25];

/** What a frame leaves to the next. */
export interface Viewed { camera: CameraFrame; shift: Shift }

/** Where the texels of that frame looked, in pixels from the corner of their 2x2. */
export function looked({ jitter, index }: Shift, mirrored = false): [number, number] {
  // `grid` in realtime.wgsl.
  const k = index >> 1;
  const grid = [(k ^ (k >> 1)) & 1, (k >> 1) & 1];
  const [x, y] = mirrored ? MIRROR_LOOKS : LOOKS.map((s, a) => s + grid[a]);
  return [x - jitter[0], y - jitter[1]];
}

/** Of the car, or of its image in the floor. */
export class ShadowMemory {
  private readonly before: GPUBuffer;
  private textures: GPUTexture[] = [];
  private newer = 0;
  /** Whether this frame and the one before it came by. */
  private came = [false, false];

  static async create(gpu: Gpu, scene: Scene): Promise<{ car: ShadowMemory; floor: ShadowMemory }> {
    const layout = gpu.layout('shadow memory', GPUShaderStage.COMPUTE, ['textureUintMs', 'textureUnfilterable', 'textureUnfilterable', 'storageRgba16f', 'storageRgba16f', 'uniform', 'read']);
    const pipeline = await gpu.compute('remember shadows', gpu.module('shadow memory', source('shadowMemory')), 'remember_shadows', [scene.layout, layout]);
    return { car: new ShadowMemory(gpu, scene, layout, pipeline, false), floor: new ShadowMemory(gpu, scene, layout, pipeline, true) };
  }

  private constructor(private readonly gpu: Gpu, private readonly scene: Scene, private readonly layout: GPUBindGroupLayout, private readonly pipeline: GPUComputePipeline, private readonly mirrored: boolean) {
    this.before = gpu.buffer('last shadows', 96, GPUBufferUsage.UNIFORM);
  }

  /** `last`: what the kept shadows were seen with; null when they show something else, or when nothing moves: the average
   * of whole frames is better then. */
  begin(last: Viewed | null): void {
    this.came = [false, this.came[0]];
    const words = new Float32Array(24);
    words[19] = 1;
    words[22] = this.mirrored ? 1 : 0;
    if (last) {
      const { camera, shift } = last;
      const [x, y, z] = camera.eye;
      words.set(this.mirrored ? camera.mirrorViewProjection : camera.viewProjection);
      words.set([x, this.mirrored ? -y : y, z, FRAMES, ...looked(shift, this.mirrored)], 16);
    }
    this.gpu.device.queue.writeBuffer(this.before, 0, words);
  }

  /** What the last frame left, once this one is remembered too. */
  get older(): GPUTextureView | null { return this.came.every(Boolean) ? this.textures[this.newer].createView() : null; }

  /** Writes to `out` what of `shadow` is steady. */
  remember(encoder: GPUCommandEncoder, timer: FrameTimer, ids: GPUTextureView, shadow: GPUTextureView, out: GPUTextureView, pastPose: GPUBuffer, width: number, height: number): void {
    if (this.textures[0]?.width !== width || this.textures[0].height !== height) {
      this.gpu.release(...this.textures);
      this.textures = [0, 1].map((i) => this.gpu.texture(`kept shadow ${i}`, width, height, HDR, GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.STORAGE_BINDING));
    }
    const views = this.textures.map((t) => t.createView());
    const { newer } = this;
    this.newer = 1 - newer;
    this.came[0] = true;
    const pass = encoder.beginComputePass(timer.pass('remember shadows'));
    pass.setPipeline(this.pipeline);
    pass.setBindGroup(0, this.scene.bindings);
    pass.setBindGroup(1, this.gpu.bind('shadow memory', this.layout, [ids, shadow, views[1 - newer], out, views[newer], this.before, pastPose]));
    pass.dispatchWorkgroups(Math.ceil(width / 8), Math.ceil(height / 8));
    pass.end();
  }
}
