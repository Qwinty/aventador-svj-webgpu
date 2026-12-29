// Spreads the samples of the real-time picture over several frames. See shaders/temporal.wgsl.
import { glowOf } from '../brakes';
import type { FrameInput, Vec3 } from '../contracts';
import { COMES, halfThere, LEAVES } from '../departure';
import { PART_COUNT, PartId } from '../generated/abi';
import type { FrameTimer, Gpu } from './device';
import { wallOf } from './frame';
import { dot, lengthwise, movement, stray, sub, travel, type CameraFrame } from './math';
import type { RealtimeFrame, RealtimeOutput } from './realtime';
import type { Scene } from './scene';
import { looked, ShadowMemory, type Viewed } from './shadow_memory';
import { source } from './shaders';
import { blurred, sway } from './wheel_blur';

const HDR: GPUTextureFormat = 'rgba16float';
const PAST_BYTES = 192;
/** Metres per frame above which a door or a flap counts as moving on the body. */
const TREMBLE = 3e-4;
/** So far along the car, in metres, light and shadow change visibly around a door or a lid that moves. */
const OPENING_REACH = 0.35;
/** Where the lamps in the cabin light anything (z): `in_lamp_room` in lights.wgsl. */
const CABIN_LIGHT: [number, number] = [-0.75, 1.35];
/** Frames to remember while the light of the hall changes. */
const RELIT = 10;
/** A turn (cosine) or a step (metres) between two frames that only a cut to another view can make. */
export const CUT_TURN = 0.98;
export const CUT_STEP = 2;

/** How far this frame's picture is shifted, in pixels, and its number. */
export interface Shift {
  jitter: [number, number];
  index: number;
  /** How fast the car moves over the picture: 0 while it rests or creeps, 1 from `MOVES` on. */
  pace: number;
  /** The same from `READS` to `BLURS`. */
  swift: number;
}
/** Writes to `out` what of `shadow`, on the car or on its image in the floor, stays from frame to frame. */
export type Steady = (of: 'car' | 'floor', encoder: GPUCommandEncoder, timer: FrameTimer, ids: GPUTextureView, shadow: GPUTextureView, out: GPUTextureView, width: number, height: number) => void;
export const NO_SHIFT: Shift = { jitter: [0, 0], index: 0, pace: 0, swift: 0 };

/** Frames in which a traced picture gives way to this renderer once something moves. */
const TRACED_FRAMES = 12;

/** Frames in which a picture drawn with other settings gives way to the new one, as if something moved. */
const RESTYLED_FRAMES = 20;

/** Evenly spread over the pixel, also when only every second frame counts. */
const STEP = [0.61803399, 0.41421356];
/** How far frames are shifted against each other, in pixels from end to end: wide while the picture rests or creeps, or edges turn
 * into stairs; narrow once the car itself moves over the pixels, or fine lines flicker. */
const SHIFT = { wide: 0.75, narrow: 0.3 };
/** The same for frames coarser than the screen: only shifts over the whole pixel show what lies between its samples. */
const SHIFT_COARSE = { wide: 1, narrow: 0.7 };
/** Pixels per frame at which the shift begins to shrink and at which it is narrow. */
const CREEPS = 0.1;
const MOVES = 0.4;
/** Pixels per frame up to which small letters can be read, and from which on only their blinking is seen. */
const READS = 2;
const BLURS = 10;
/** Points of the car that tell how fast it moves over the picture: at the wheels, near the nose and the tail. */
const WATCHED: Vec3[] = [[0.9, 0.4, 1.35], [-0.9, 0.4, 1.35], [0.9, 0.4, -1.35], [-0.9, 0.4, -1.35], [0, 0.6, 2.3], [0, 0.8, -2.2]];

/** Everything the picture takes from the running engine. What does not glow yet changes nothing by cooling slowly; gas and bangs
 *  show only in vapour and flames, which `Effects` looks after. */
export const liveKey = (live: FrameInput['live']): string => JSON.stringify({ ...live, exhaustTempK: 0, overrunFlash: 0, exhaustK: live.exhaustK.map(wallOf), discsK: live.discsK.map(glowOf) });

interface Seen {
  camera: CameraFrame;
  /** What was asked for: the look, and the state of the car. */
  look: string;
  paint: string;
  repaint?: string;
  light: string;
  inside: number;
  /** How far body and tub have gone: what fades where it stands changes nothing else. */
  away: string;
  live: string;
  /** What of `live` lights more than its own screen. Flames and low beams do too: the shader looks after them. */
  lights: string;
  /** The light of the hall and how far its change has come. */
  relight: string;
  cabinLight: number;
  headlights: number;
  pose: Float32Array;
}

/** Round and smooth: turning, they look as if they stood still, and so do the lamps they mirror. Were their old pictures turned with
 *  them, those lights would be smeared round the shaft. They follow the body alone. */
const ROUND = [PartId.PropShaft, PartId.RearShaft, PartId.CoolantPumpShaft];
const BODY = PartId.SuspensionStatic * 16;

export class Temporal {
  private readonly past: GPUBuffer;
  private readonly pastPose: GPUBuffer;
  private readonly sampler: GPUSampler;
  private readonly blank: GPUTextureView;
  private textures: GPUTexture[] = [];
  private last?: Seen;
  /** Frames since anything changed. */
  still = 0;
  private index = 0;
  /** Which of the two history textures is written next. */
  private newer = 0;
  /** How much of the traced picture that was laid into the history may stay in the next frame; see the shader. */
  private traced = 0;
  /** Frames left of `RESTYLED_FRAMES`. */
  private restyling = 0;
  /** The last frame started a new picture. */
  private fresh = false;
  private viewed?: Viewed;

  static async create(gpu: Gpu, scene: Scene): Promise<Temporal> {
    const layout = gpu.layout('temporal', GPUShaderStage.COMPUTE,
      ['textureUintMs', 'depthMs', 'textureUnfilterable', 'textureUnfilterable', 'textureUnfilterable', 'textureUnfilterable', 'texture', 'sampler', 'storageRgba16f', 'storageRgba16f', 'uniform', 'read', 'textureUnfilterable', 'texture', 'storageRgba16f', 'textureUintMs', 'textureUnfilterable']);
    const [pipeline, shadows] = await Promise.all([gpu.compute('blend frames', gpu.module('temporal', source('temporal')), 'blend_frames', [scene.layout, layout]), ShadowMemory.create(gpu, scene)]);
    return new Temporal(gpu, scene, layout, pipeline, shadows);
  }

  private constructor(private readonly gpu: Gpu, private readonly scene: Scene, private readonly layout: GPUBindGroupLayout, private readonly pipeline: GPUComputePipeline, private readonly shadows: Record<'car' | 'floor', ShadowMemory>) {
    this.past = gpu.buffer('last view', PAST_BYTES, GPUBufferUsage.UNIFORM);
    this.pastPose = gpu.buffer('last pose', PART_COUNT * 64, GPUBufferUsage.STORAGE);
    this.sampler = gpu.device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
    this.blank = gpu.texture('no glass', 1, 1, HDR, GPUTextureUsage.TEXTURE_BINDING).createView();
  }

  /** The history now holds `share` of a traced picture. */
  handOver(share: number): void { this.traced = share; }

  /** From the next frame on the same things are drawn in another quality. */
  restyle(): void { this.restyling = RESTYLED_FRAMES; }

  /** What the next frame builds on, or null when there is nothing. */
  get history(): GPUTextureView | null { return this.last && this.textures.length > 0 ? this.textures[1 - this.newer].createView() : null; }

  resize(): void {
    this.gpu.release(...this.textures);
    this.textures = [];
    this.forget();
  }

  /** The next picture starts afresh, with the same samples every time. */
  forget(): void {
    this.last = undefined;
    this.still = 0;
    this.index = 0;
    this.traced = 0;
    this.restyling = 0;
  }

  /** Compares this frame with the last one and decides where its samples go. */
  begin({ view, live, pose, presence, turning }: FrameInput, camera: CameraFrame, coarse = false): Shift {
    const { last } = this;
    const seen: Seen = { camera, look: JSON.stringify([view.floor, view.aov, view.dust, view.lamps]), paint: view.paint, light: view.light, repaint: view.repaint && JSON.stringify(view.repaint), inside: view.body?.inside ?? 0, away: JSON.stringify([view.body?.gone, view.body?.tubGone]), live: liveKey(live), lights: JSON.stringify([live.driveMode, live.engineRunning, view.hall]), relight: JSON.stringify([view.light, view.relight]), cabinLight: live.cabinLight, headlights: view.headlights, pose };
    const valid = last !== undefined && last.look === seen.look && (last.paint === seen.paint || seen.repaint !== undefined) && (last.light === seen.light || view.relight !== undefined) && Math.abs(last.inside - seen.inside) < 0.2
      && dot(last.camera.forward, camera.forward) > CUT_TURN && Math.hypot(...sub(last.camera.eye, camera.eye)) < CUT_STEP;
    const rests = valid && last.inside === seen.inside && last.camera.viewProjection.every((x, i) => x === camera.viewProjection[i]);
    const restyled = this.restyling > 0;
    if (restyled) this.restyling--;
    const same = rests && !restyled && last.away === seen.away && last.live === seen.live && last.lights === seen.lights && last.relight === seen.relight && last.repaint === seen.repaint && last.headlights === seen.headlights && last.pose.every((x, i) => x === pose[i]);
    this.still = same ? this.still + 1 : 0;

    const past = new Float32Array(PAST_BYTES / 4);
    past.set((last?.camera ?? camera).viewProjection);
    past.set([this.still, valid ? (halfThere(presence) ? 2 : 1) : 0], 16);
    const body = movement(last?.pose ?? pose, pose, PartId.SuspensionStatic * 16);
    if (rests && !same && !restyled && (last.lights === seen.lights || last.relight !== seen.relight)) {
      const { frames, stretch: [from, to] } = this.calm(body, last.pose, pose);
      const lit = last.cabinLight !== seen.cabinLight;
      // Cut back to its surroundings, a thin line of light would blink as long as the lamps change.
      past.set(last.relight === seen.relight ? frames : frames.map((f) => Math.min(f, RELIT)), 18);
      past.set(lit ? [Math.min(from, CABIN_LIGHT[0]), Math.max(to, CABIN_LIGHT[1])] : [from, to], 38);
    }
    past.set(body, 20);
    past[36] = (last ?? seen).headlights;
    past[37] = this.traced;
    if (this.viewed) past.set([...this.viewed.camera.eye, 0, ...looked(this.viewed.shift)], 40);
    this.traced = Math.max(0, this.traced - 1 / TRACED_FRAMES);
    const { queue } = this.gpu.device;
    queue.writeBuffer(this.past, 0, past);
    if (!same) {
      const before = (last?.pose ?? pose).slice();
      // What comes back was nowhere.
      for (const part of [...LEAVES, ...COMES]) if (before[part * 16 + 15] === 0) before.set(pose.subarray(part * 16, part * 16 + 16), part * 16);
      for (const part of [...ROUND, ...blurred(turning)]) {
        for (let i = 0; i < 16; i++) before[part * 16 + i] = pose[part * 16 + i];
        for (let i = 12; i < 15; i++) before[part * 16 + i] += before[BODY + i] - pose[BODY + i];
      }
      sway(before, turning, this.index);
      queue.writeBuffer(this.pastPose, 0, before);
    }
    this.last = same ? last : { ...seen, pose: pose.slice() };

    this.index = (this.index + 1) % 4096;
    // Rays and lights change with every second frame. A picture that starts anew starts with such a pair, so
    // that the pixels shaded in odd frames and those shaded in even ones add up the same rays.
    if ((!valid || (this.still === 1 && !this.fresh)) && this.index % 2 === 1) this.index = (this.index + 1) % 4096;
    this.fresh = !valid;
    const speed = valid ? travel(last.camera, camera, WATCHED) : 0;
    const [pace, swift] = [[CREEPS, MOVES], [READS, BLURS]].map(([from, to]) => Math.min(1, Math.max(0, (speed - from) / (to - from))));
    const { wide, narrow } = coarse ? SHIFT_COARSE : SHIFT;
    const width = wide + (narrow - wide) * pace;
    const [x, y] = STEP.map((s) => (((this.index * s) % 1) - 0.5) * width);
    for (const memory of Object.values(this.shadows)) memory.begin(valid && !same && this.viewed ? this.viewed : null);
    const shift: Shift = { jitter: [x, y], index: this.index, pace, swift };
    this.viewed = { camera, shift };
    return shift;
  }

  /** Steadies the half-resolution shadows of the frame that has begun. */
  readonly steady: Steady = (of, encoder, timer, ids, shadow, out, width, height) => this.shadows[of].remember(encoder, timer, ids, shadow, out, this.pastPose, width, height);

  /** While the eye rests: frames to remember on the car and on the floor, and the stretch along the car (z) that must
   * forget quickly, because something opens there. Without one its start lies behind its end. */
  private calm(body: Float32Array, last: Float32Array, pose: Float32Array): { frames: [number, number]; stretch: [number, number] } {
    const stretch: [number, number] = [1e3, -1e3];
    let step = 0;
    let wheels = 0;
    for (const { part, min, max } of this.scene.ranges) {
      if (part === PartId.SuspensionStatic) step = stray(last, pose, part * 16, null, min, max);
      // When these move, light and shadow change around them.
      const opening = (part >= PartId.DoorL && part < PartId.StartCover) || LEAVES.has(part);
      if (opening && stray(last, pose, part * 16, body, min, max) > TREMBLE) {
        for (const [from, to] of [last, pose].map((p) => lengthwise(p, part * 16, min, max))) {
          stretch[0] = Math.min(stretch[0], from - OPENING_REACH);
          stretch[1] = Math.max(stretch[1], to + OPENING_REACH);
        }
      }
      if (part >= PartId.WheelSpin && part < PartId.Upright) wheels = Math.max(wheels, stray(last, pose, part * 16, body, min, max));
    }
    // Reflections on the paint do not move with it: the longer the memory, the farther they lag behind.
    const frames = Math.min(64, Math.max(20, 1.5e-3 / step));
    return { frames: [frames, wheels > 1e-3 ? 0 : frames], stretch };
  }

  blend(encoder: GPUCommandEncoder, timer: FrameTimer, now: RealtimeFrame, width: number, height: number): RealtimeOutput {
    if (this.textures.length === 0) {
      const usage = GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.STORAGE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT;
      this.textures = ['history 0', 'history 1', 'blended', 'thin 0', 'thin 1'].map((label) => this.gpu.texture(label, width, height, HDR, usage));
    }
    const views = this.textures.map((t) => t.createView());
    const newer = this.newer;
    this.newer = 1 - newer;
    const pass = encoder.beginComputePass(timer.pass('blend frames'));
    pass.setPipeline(this.pipeline);
    pass.setBindGroup(0, this.scene.bindings);
    pass.setBindGroup(1, this.gpu.bind('temporal', this.layout, [
      now.ids, now.depth, now.hdr, now.glass?.added ?? this.blank, now.glass?.passed ?? this.blank, now.mirrorDistance,
      views[1 - newer], this.sampler, views[newer], views[2], this.past, this.pastPose, now.imageDistance, views[4 - newer], views[3 + newer], now.mirrorIds, this.shadows.car.older ?? this.blank,
    ]));
    pass.dispatchWorkgroups(Math.ceil(width / 8), Math.ceil(height / 8));
    pass.end();
    return { hdr: views[2], glass: null };
  }
}
