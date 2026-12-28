// Shade without rays for the level Low: every corner of the car knows which share of the light reaches it. Worked out again
// by `Baker` once there are other lamps in the hall, or a door, a lid, the body or the front wheels have come to rest
// elsewhere, a little in every frame, and then faded over. While they move the old ones stay: a shade that lags a little is
// calmer than one that follows in steps. When the body leaves or casings turn to glass the old ones are plainly wrong:
// rays until there are new ones.
import { bareness, CASING } from '../departure';
import { PART_COUNT, PartId, XRAY_ROLE } from '../generated/abi';
import bakeCode from '../shaders/baked_shares.wgsl?raw';
import fadeCode from '../shaders/fade_shares.wgsl?raw';
import skyCode from '../shaders/sky_bits.wgsl?raw';
import type { LightName, ViewSettings } from '../contracts';
import { isCoverOff } from '../pose';
import type { Baker } from './baked';
import type { Gpu } from './device';
import { XRAY_ONLY } from './join';

export { fadeCode };
export const SHARES = { code: skyCode + bakeCode, entryPoint: 'bake_shares', cabinLight: 1, wheels: true };

const BYTES = 8;
const FADE_S = 0.4;
/** So long everything has to stand before the work begins. */
const RESTS_S = 0.1;
/** After this much work a frame gets no more of it. */
const BUDGET_MS = 5;
const AT_ONCE = 65535 * 64;
/** What throws or receives a shade that is seen from afar. What only spins looks the same all the time. */
const WATCHED = [...Array.from({ length: PartId.StartCover }, (_, part) => part), PartId.Upright, PartId.Upright + 1];
/** Metres, and shares of a turn. */
const MOVED = 0.004;

/** Whether a watched part stands elsewhere in `a` than in `b`. */
function apart(a: Float32Array, b: Float32Array, by: number): boolean {
  if (a.length !== b.length) return true;
  return WATCHED.some((part) => {
    for (let i = part * 16; i < part * 16 + 16; i++) if (Math.abs(a[i] - b[i]) > by) return true;
    return false;
  });
}

/** The pose without what lets the light through: the casings when they are glass. What only shows through them is left out
 *  while they are not. */
function throwing(pose: Float32Array, inside: number): Float32Array<ArrayBuffer> {
  const out = pose.slice() as Float32Array<ArrayBuffer>;
  XRAY_ROLE.forEach((role, part) => { if (role === (inside > 0 ? CASING : XRAY_ONLY)) out.fill(0, part * 16, part * 16 + 16); });
  return out;
}
/** For the baker: an engine cover that is off has shrunk to a point under the car, where no light comes. Its corners look around from
 *  its place on the car instead, throwing no shade, or it would come back black and stay so until the next shares are done:
 *  some 20 s on a slow card. */
export function returning(pose: Float32Array<ArrayBuffer>): Float32Array<ArrayBuffer> {
  if (!isCoverOff(pose)) return pose;
  const out = pose.slice();
  const [cover, body] = [PartId.EngineDeck * 16, PartId.ShellStatic * 16];
  out.copyWithin(cover, body, body + 15);
  out[cover + 15] = 0;
  return out;
}
/** Which parts there are at all. */
const there = (pose: Float32Array): string => Array.from({ length: PART_COUNT }, (_, part) => Number(pose[part * 16 + 15] !== 0)).join('');

export interface Corners { vertices: GPUBuffer; count: number; indices: GPUBuffer; indexCount: number }

export class Shares {
  /** Null until they are worked out for the first time. */
  buffer: GPUBuffer | null = null;
  private wanted = false;
  private baker: Promise<Baker> | null = null;
  /** Lamps of the last frame, of the baker, and of the shares that are there or on their way. */
  private lamps?: LightName;
  private bakerFor: { lamps: LightName; bare: boolean } | null = null;
  private bakedLamps?: LightName;
  private fading: { goal: GPUBuffer; left: number } | null = null;
  private fade: GPUComputePipeline | null = null;
  private step: GPUBuffer | null = null;
  private pose = new Float32Array(0);
  /** Seconds since something of it changed. */
  private rests = 0;
  /** Of the shares that are there or on their way. */
  private bakedFor = new Float32Array(0);
  /** Which parts there are in the last frame, null while some are neither there nor gone, and in the shares shown. */
  private parts: string | null = '';
  private partsShown = '';
  private bare = false;
  private working = false;
  private frameAt = 0;
  private next: (() => void) | null = null;

  constructor(private readonly gpu: Gpu, private readonly corners: () => Corners) {}

  /** Whether they are still on their way for the pose of the last frame. */
  get busy(): boolean { return this.wanted && this.parts !== null && (this.working || this.fading !== null || this.differs()); }
  /** `release` runs when the baker no longer reads the corners it began with: at once if it is not at work. */
  letGo(release: () => void): void {
    if (this.working) this.lettingGo.push(release);
    else release();
  }
  private lettingGo: (() => void)[] = [];
  private endWork(): void {
    this.working = false;
    for (const release of this.lettingGo.splice(0)) release();
  }
  /** Whether they hold for the parts of the last frame. */
  get fits(): boolean { return this.buffer !== null && this.parts === this.partsShown; }

  want(on: boolean): void {
    this.wanted = on;
    if (on || this.working) return;
    this.drop();
  }

  private drop(): void {
    if (this.fading) this.gpu.release(this.fading.goal);
    if (this.buffer) this.gpu.release(this.buffer);
    this.fading = this.buffer = null;
    this.bakedFor = new Float32Array(0);
  }

  private differs(): boolean { return this.lamps !== this.bakedLamps || apart(this.pose, this.bakedFor, MOVED); }

  /** Once per frame, before it is drawn. Whether what the frame shows of them is new. */
  update(posed: Float32Array, { light, body }: ViewSettings, dt: number): boolean {
    this.frameAt = performance.now();
    this.next?.();
    this.next = null;
    if (!this.wanted) return false;
    const { gone = 0, inside = 0 } = body ?? {};
    const settled = Number.isInteger(gone) && Number.isInteger(inside);
    const pose = throwing(posed, inside);
    const did = this.fits;
    this.parts = settled ? there(pose) : null;
    this.bare = bareness(body) === 1;
    this.rests = !settled || apart(pose, this.pose, MOVED / 100) ? 0 : this.rests + dt;
    this.pose = pose;
    this.lamps = light;
    const { fading } = this;
    const fresh = this.fresh || did !== this.fits;
    this.fresh = false;
    if (fading) {
      const share = Math.min(1, dt / fading.left);
      fading.left -= dt;
      this.run(fading.goal, share);
      if (share === 1) {
        this.gpu.release(fading.goal);
        this.fading = null;
      }
      return true;
    }
    if (!this.working && settled && (this.rests >= RESTS_S || !this.buffer) && this.differs()) {
      void this.bake().catch((error: unknown) => {
        // The shadow rays stay then; asking again in every frame would not help.
        console.error(error);
        this.wanted = false;
        this.endWork();
        this.drop();
      });
    }
    return fresh;
  }
  private fresh = false;

  private async bake(): Promise<void> {
    this.working = true;
    const { gpu } = this;
    const { vertices, count, indices, indexCount } = this.corners();
    const { STORAGE, UNIFORM } = GPUBufferUsage;
    const { bare, pose } = this;
    const lamps = this.lamps!;
    const parts = this.parts!;
    if (this.baker && (lamps !== this.bakerFor?.lamps || bare !== this.bakerFor?.bare)) {
      (await this.baker).release();
      this.baker = null;
    }
    this.bakerFor = { lamps, bare };
    this.baker ??= import('./baked').then(({ Baker, PLAIN_CORNERS }) => Baker.create(gpu, PLAIN_CORNERS, lamps, { ...SHARES, bare }));
    this.fade ??= await gpu.device.createComputePipelineAsync({ label: 'fade shares', layout: 'auto', compute: { module: gpu.module('fade shares', fadeCode), entryPoint: 'fade_shares' } });
    this.step ??= gpu.buffer('fade step', 16, UNIFORM);
    const baker = await this.baker;
    this.bakedFor = pose;
    this.bakedLamps = lamps;
    const goal = gpu.buffer('shares', count * BYTES, STORAGE);
    await baker.bake({
      buffers: [vertices], corners: count, indices, indexCount, pose: returning(pose), out: goal, sidesAtOnce: 1,
      pause: () => (performance.now() - this.frameAt < BUDGET_MS ? Promise.resolve() : new Promise<void>((resolve) => { this.next = resolve; })),
    });
    this.endWork();
    if (!this.wanted) {
      gpu.release(goal);
      this.drop();
    } else if (this.buffer && parts === this.partsShown) this.fading = { goal, left: FADE_S };
    else {
      // Nobody looks at the old ones: they were made for other parts.
      if (this.buffer) gpu.release(this.buffer);
      this.buffer = goal;
      this.partsShown = parts;
      this.fresh = true;
    }
  }

  private turn = 0;
  private run(goal: GPUBuffer, share: number): void {
    this.turn++;
    const { device } = this.gpu;
    // One of the two may be from before the parts inside came; nobody sees those yet.
    const count = Math.min(goal.size, this.buffer!.size) / BYTES;
    for (let first = 0; first < count; first += AT_ONCE) {
      const n = Math.min(count - first, AT_ONCE);
      device.queue.writeBuffer(this.step!, 0, new Uint32Array([first, n]));
      device.queue.writeBuffer(this.step!, 8, new Float32Array([share]));
      device.queue.writeBuffer(this.step!, 12, new Uint32Array([this.turn]));
      const encoder = device.createCommandEncoder();
      const pass = encoder.beginComputePass({ label: 'fade shares' });
      pass.setPipeline(this.fade!);
      pass.setBindGroup(0, this.gpu.bind('fade shares', this.fade!.getBindGroupLayout(0), [this.step!, goal, this.buffer!]));
      pass.dispatchWorkgroups(Math.ceil(n / 64));
      pass.end();
      device.queue.submit([encoder.finish()]);
    }
  }
}
