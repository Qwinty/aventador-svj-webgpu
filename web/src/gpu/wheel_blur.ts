// The blur of turning wheels in the real-time picture. See shaders/wheel_blur.wgsl.
import type { FrameInput, Vec3 } from '../contracts';
import { PartId } from '../generated/abi';
import type { FrameTimer, Gpu } from './device';
import { cross, dot, normalize, scale, sub, type CameraFrame } from './math';
import { source } from './shaders';
import { Later } from './turns';

const HDR: GPUTextureFormat = 'rgba16float';
const WHEEL_BYTES = 160;
/** How long the shutter is open, seconds. By time and not by frames: 30 and 60 pictures a second look alike. */
export const SHUTTER = 1 / 60;
/** From one Y of the rim to the next. Gathered over exactly this angle the spokes are an even disc, whatever way they point. */
export const PITCH = (2 * Math.PI) / 7;
/** The tyre has no pitch; farther than this its letters are gone, and the light on it would run. */
export const TYRE_MOST = PITCH;
/** From this angle on, radians, the memory of the frames stays with the axle. */
const FAST = 0.05;
/** A blur narrower than this at the tread is not worth drawing, pixels. */
const LEAST = 0.3;

/** Middle of the tyres in the pose at rest, and what the spokes sweep, read off the geometry. Metres; `face`, `back`: x at the axle
 *  and its rise with the radius. */
const AXLES = [
  { hub: [0.86, 0.322, 1.35], face: [0.0888, 0.145], back: [0.035, 0.24], spokes: 0.264, radius: 0.3335, half: 0.134, disc: 0.016 },
  { hub: [0.84, 0.346, -1.35], face: [0.097, 0.312], back: [0.039, 0.413], spokes: 0.277, radius: 0.3585, half: 0.186, disc: 0.029 },
] as const;

/** Where a wheel is: the middle of its tyre, its axle outwards, and two directions across it that do not turn with it. */
export interface Axes { hub: Vec3; axes: [Vec3, Vec3, Vec3] }

/** From the pose of wheel 0..3, however it is steered or hangs; null while it is not there. */
export function axesOf(pose: Float32Array, wheel: number): Axes | null {
  const m = (PartId.WheelSpin + wheel) * 16;
  if (pose[m + 15] === 0) return null;
  const side = wheel % 2 === 0 ? 1 : -1;
  const [x, y, z] = AXLES[wheel >> 1].hub;
  const [a, b, c, d] = [0, 4, 8, 12].map((k): Vec3 => [pose[m + k], pose[m + k + 1], pose[m + k + 2]]);
  const hub = [0, 1, 2].map((i) => a[i] * x * side + b[i] * y + c[i] * z + d[i]) as Vec3;
  const out = normalize(scale(a, side));
  const across = normalize(cross(out, [0, 1, 0]));
  return { hub, axes: [out, cross(across, out), across] };
}

/** The angles over which spokes, tyre and the cap in the middle are gathered at a speed in radians per second. */
export function windowsOf(speed: number): [spokes: number, tyre: number, cap: number] {
  const swept = Math.abs(speed) * SHUTTER;
  return [Math.min(swept, PITCH), Math.min(swept, TYRE_MOST), Math.min(swept, 2 * Math.PI)];
}

/** From this share of the pitch on, the spokes of some frames are blended; a full pitch, all of `FRAMES`. */
const BLENDS = 0.75;
const FRAMES = 8;
/** How far the spokes have become an even disc, 0..1. */
const even = (spokes: number): number => Math.max(0, (spokes / PITCH - BLENDS) / (1 - BLENDS));

/** From one picture to the next the spokes of an even disc move on by this share of a pitch. Left to themselves they would beat with the
 *  frame rate, and the light on them would creep or pulse. The golden section spreads any few pictures evenly and never repeats: a round of
 *  eight places kept step with the eighths of the samples and with the shifts of the frame, and patches stayed in the barrel. */
const GOLDEN = (Math.sqrt(5) - 1) / 2;
/** Turns wheel 0..3 of a pose about its axle, in place. */
function turn(pose: Float32Array, wheel: number, { hub, axes: [out, up, across] }: Axes, angle: number): void {
  const m = (PartId.WheelSpin + wheel) * 16;
  const [s, c] = [Math.sin(angle), Math.cos(angle)];
  for (const [k, from] of [[4, [0, 0, 0]], [8, [0, 0, 0]], [12, hub]] as const) {
    const v = sub([pose[m + k], pose[m + k + 1], pose[m + k + 2]], from as Vec3);
    const [x, y, z] = [dot(v, out), dot(v, up), dot(v, across)];
    pose.set([0, 1, 2].map((i) => from[i] + out[i] * x + up[i] * (y * c - z * s) + across[i] * (y * s + z * c)), m + k);
  }
}
/** 0 while the blur is narrower than a pitch, 1 from a tenth above it on: what is done to an even disc begins softly. */
const settled = (swept: number): number => Math.min(1, Math.max(0, (swept / PITCH - 1) * 10));
/** The pose with wheels that are an even disc turned to the place whose turn it is; the same pose if there are none. */
export function placed(pose: Float32Array<ArrayBuffer>, turning: readonly number[], frame: number): Float32Array<ArrayBuffer> {
  let shown = pose;
  for (let wheel = 0; wheel < 4; wheel++) {
    const swept = Math.abs(turning[wheel] ?? 0) * SHUTTER;
    const axes = swept > PITCH ? axesOf(pose, wheel) : null;
    if (!axes) continue;
    if (shown === pose) shown = pose.slice();
    const m = (PartId.WheelSpin + wheel) * 16 + 4;
    const b: Vec3 = [pose[m], pose[m + 1], pose[m + 2]];
    const is = Math.atan2(dot(b, axes.axes[2]), dot(b, axes.axes[1]));
    const missing = ((frame * GOLDEN) % 1) * PITCH - (((is % PITCH) + PITCH) % PITCH);
    turn(shown, wheel, axes, missing * settled(swept));
  }
  return shown;
}

/** The wheels so fast that their old pictures are not turned with them. Blurred, nobody sees where a spoke was; but what is round, the
 *  lip, the edges of the tyre and the lamps on them, stays where it is. */
export const blurred = (turning: readonly number[] = []): number[] => turning.flatMap((speed, i) => (Math.abs(speed) * SHUTTER > FAST ? [PartId.WheelSpin + i] : []));
/** How far aside along the circle their old pictures are taken, radians, once to one side and once to the other. What moves by less than
 *  half a pixel counts as calm: its old picture is trusted without a look at what is around, and the glints that pass there add up. While
 *  one can still tell the spokes it is little, or they flutter; for an even disc enough for the badge, ten pixels from the axle. */
const SWAY = { spokes: 0.03, disc: 0.12 };
export function sway(before: Float32Array, turning: readonly number[] = [], frame: number): void {
  for (const part of blurred(turning)) {
    const wheel = part - PartId.WheelSpin;
    const axes = axesOf(before, wheel);
    const angle = SWAY.spokes + (SWAY.disc - SWAY.spokes) * settled(Math.abs(turning[wheel]) * SHUTTER);
    if (axes) turn(before, wheel, axes, frame % 2 ? angle : -angle);
  }
}

type Box = [left: number, top: number, right: number, bottom: number];
/** The pixels that a wheel may cover; null for none. */
export function boxOf({ hub, axes }: Axes, { half, radius }: { half: number; radius: number }, { viewProjection: v }: CameraFrame, width: number, height: number): Box | null {
  const box: Box = [Infinity, Infinity, -Infinity, -Infinity];
  for (let k = 0; k < 8; k++) {
    const by = [k & 1 ? half : -half, k & 2 ? radius : -radius, k & 4 ? radius : -radius];
    const p = [0, 1, 2].map((i) => hub[i] + axes[0][i] * by[0] + axes[1][i] * by[1] + axes[2][i] * by[2]);
    const [x, y, w] = [0, 1, 3].map((r) => v[r] * p[0] + v[4 + r] * p[1] + v[8 + r] * p[2] + v[12 + r]);
    // Beside or behind the eye.
    if (w < 0.05) return [0, 0, width, height];
    const at = [((x / w) * 0.5 + 0.5) * width, (0.5 - (y / w) * 0.5) * height];
    for (let i = 0; i < 2; i++) {
      box[i] = Math.min(box[i], at[i]);
      box[i + 2] = Math.max(box[i + 2], at[i]);
    }
  }
  const [left, top] = [Math.max(0, Math.floor(box[0])), Math.max(0, Math.floor(box[1]))];
  const [right, bottom] = [Math.min(width, Math.ceil(box[2])), Math.min(height, Math.ceil(box[3]))];
  return right > left && bottom > top ? [left, top, right, bottom] : null;
}

/** The camera under the floor that sees what the floor mirrors. */
export function below(c: CameraFrame): CameraFrame {
  const flip = ([x, y, z]: Vec3): Vec3 => [x, -y, z];
  return { ...c, eye: flip(c.eye), right: flip(c.right), up: flip(c.up), forward: flip(c.forward), viewProjection: c.mirrorViewProjection };
}

/** What belongs to one picture. */
interface Sheet {
  uniforms: GPUBuffer[];
  textures: GPUTexture[];
  width: number;
  height: number;
  /** Which of the two pictures of what is behind the spokes is written next. */
  newer: number;
  last?: { camera: CameraFrame; wheels: (Axes | null)[] };
  /** Frames in the memory. */
  frames: number;
}

export class WheelBlur {
  private pipelines?: Later<Record<'gather' | 'lay', GPUComputePipeline>>;
  private readonly layout: GPUBindGroupLayout;
  private frame = 0;
  private readonly sampler: GPUSampler;
  private readonly sheets: Record<'screen' | 'floor', Sheet>;

  constructor(private readonly gpu: Gpu) {
    this.layout = gpu.layout('wheel blur', GPUShaderStage.COMPUTE, ['uniform', 'sampler', 'depthMs', 'texture', 'texture', 'storageRgba16f', 'storageRgba16f', 'texture']);
    const sheet = (): Sheet => ({ uniforms: [0, 1, 2, 3].map((i) => gpu.buffer(`turning wheel ${i}`, WHEEL_BYTES, GPUBufferUsage.UNIFORM)), textures: [], width: 0, height: 0, newer: 0, frames: 0 });
    this.sheets = { screen: sheet(), floor: sheet() };
    this.sampler = gpu.device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
  }

  private async compile(): Promise<Record<'gather' | 'lay', GPUComputePipeline>> {
    const module = this.gpu.module('wheel blur', source('wheelBlur'));
    const [gather, lay] = await Promise.all((['gather', 'lay'] as const).map((name) => this.gpu.compute(`wheel blur: ${name}`, module, name, [this.layout])));
    return { gather, lay };
  }

  /** What the picture is to show: wheels that are an even disc need not stand where they are. */
  placed<T extends Pick<FrameInput, 'pose' | 'turning'>>(input: T): T {
    if (!input.turning || !this.pipelines?.value) return input;
    const pose = placed(input.pose, input.turning, this.frame++);
    return pose === input.pose ? input : { ...input, pose };
  }

  /** The wheels whose blur one can see, the farthest first. */
  private turning(camera: CameraFrame, wheels: (Axes | null)[], speeds: readonly number[], width: number, height: number) {
    return wheels.flatMap((axes, i) => {
      const [spokes, tyre, cap] = windowsOf(speeds[i]);
      if (!axes || spokes === 0) return [];
      const shape = AXLES[i >> 1];
      const ahead = dot(sub(axes.hub, camera.eye), camera.forward);
      // As high as the picture is at that distance.
      const metres = 2 * Math.hypot(...camera.up) * Math.max(ahead, 0.1);
      if (spokes * shape.radius < (LEAST * metres) / height) return [];
      const box = boxOf(axes, shape, camera, width, height);
      return box ? [{ i, axes, shape, box, spokes, tyre, cap, ahead }] : [];
    }).sort((a, b) => b.ahead - a.ahead);
  }

  /** Lays the blur into `picture`, that of the screen or the one that the floor mirrors, before the floor blurs it. Nothing happens
   *  while no wheel turns. The compiler starts when the car is first raised. */
  draw(on: 'screen' | 'floor', encoder: GPUCommandEncoder, timer: FrameTimer, picture: GPUTextureView, depth: GPUTextureView, eye: CameraFrame, { pose, turning }: Pick<FrameInput, 'pose' | 'turning'>, width: number, height: number): void {
    if (pose[PartId.LiftPad * 16 + 15] !== 0) this.pipelines ??= new Later(this.compile());
    const { gpu } = this;
    const sheet = this.sheets[on];
    const { last } = sheet;
    const camera = on === 'floor' ? below(eye) : eye;
    const pipelines = this.pipelines?.value;
    const wheels = pipelines && turning?.some((speed) => speed !== 0) ? [0, 1, 2, 3].map((i) => axesOf(pose, i)) : [];
    const drawn = this.turning(camera, wheels, turning ?? [], width, height);
    sheet.last = drawn.length > 0 ? { camera, wheels } : undefined;
    sheet.frames = last && drawn.length > 0 ? Math.min(sheet.frames + 1, FRAMES) : 1;
    if (!pipelines || drawn.length === 0) return;
    if (sheet.width !== width || sheet.height !== height) {
      gpu.release(...sheet.textures);
      Object.assign(sheet, { width, height });
      const usage = GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.STORAGE_BINDING | GPUTextureUsage.RENDER_ATTACHMENT;
      sheet.textures = ['turned', 'behind the spokes 0', 'behind the spokes 1', 'spokes 0', 'spokes 1'].map((label) => gpu.texture(label, width, height, HDR, usage));
    }
    const [turned, ...kept] = sheet.textures.map((t) => t.createView());
    const [before, now, spokesBefore, spokesNow] = [kept[1 - sheet.newer], kept[sheet.newer], kept[3 - sheet.newer], kept[2 + sheet.newer]];
    sheet.newer = 1 - sheet.newer;
    encoder.beginRenderPass({ label: 'clear behind the spokes', colorAttachments: [now, spokesNow].map((view) => ({ view, loadOp: 'clear', storeOp: 'store', clearValue: [0, 0, 0, 0] })) }).end();

    const pass = encoder.beginComputePass(timer.pass('wheel blur'));
    for (const { i, axes, shape, box: [left, top, right, bottom], spokes, tyre, cap } of drawn) {
      const seenFrom = ({ hub, axes: [x, y, z] }: Axes, c: CameraFrame, more: number[]) =>
        [sub(c.eye, hub), c.right, c.up, c.forward].flatMap((v, k) => [dot(v, x), dot(v, y), dot(v, z), more[k]]);
      const old = last?.wheels[i];
      gpu.device.queue.writeBuffer(sheet.uniforms[i], 0, new Float32Array([
        ...seenFrom(axes, camera, [spokes, tyre, left, top]),
        ...seenFrom(old ?? axes, last?.camera ?? camera, [old ? 1 : 0, cap, 1 - even(spokes) * (1 - 1 / sheet.frames), 0]),
        ...shape.face, ...shape.back, shape.spokes, shape.radius, shape.half, shape.disc,
      ]));
      const round = (name: 'gather' | 'lay', from: GPUTextureView, memory: GPUTextureView, to: GPUTextureView, keep: GPUTextureView, old: GPUTextureView) => {
        pass.setPipeline(pipelines[name]);
        pass.setBindGroup(0, gpu.bind(`wheel blur: ${name}`, this.layout, [sheet.uniforms[i], this.sampler, depth, from, memory, to, keep, old]));
        pass.dispatchWorkgroups(Math.ceil((right - left) / 8), Math.ceil((bottom - top) / 8));
      };
      // The first round does not read the spokes; the place for them has to be filled all the same.
      round('gather', picture, before, turned, now, before);
      round('lay', turned, now, picture, spokesNow, spokesBefore);
    }
    pass.end();
  }
}
