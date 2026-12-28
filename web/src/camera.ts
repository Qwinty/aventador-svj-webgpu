// Damped orbit camera. Pointer handling lives here; clicks are the interaction layer's job.
import type { CameraState, Vec3 } from './contracts';
import type { CameraPreset } from './generated/abi';

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** How far it may tilt, and how near and far it may go. */
const PITCH = [0.015, 1.5] as const;
export const DISTANCE = [0.6, 16] as const;

/** `target`: what it turns about. */
interface Orbit { yaw: number; pitch: number; distance: number; target: Vec3; fovYDeg: number }

/** On the way to another view: how far there was to go, and how fast the camera already was. */
interface Flight { t: number; away: number[]; speed: number[] }
/** As long as the chase of the goal took to come to rest. */
export const FLIGHT_S = 1.2;
/** Share of the way that is left at `u`, and of the first speed that is still in it. Both end at rest. */
const left = (u: number) => 1 - u * u * u * (10 + u * (6 * u - 15));
const carried = (u: number) => u - u * u * u * (6 + u * (3 * u - 8));

/** Seen from a corner the nearer end of the car takes more of the picture, and its middle stands beside the point the camera looks
 *  at. So the camera looks this far beside it, metres to its own right; the angle to the car stays the same. Measured: the lines
 *  of the whole car, mean of their outer edges and of the area they enclose. */
const CORNER = 0.237;
/** Not near a single part: metres where it begins and is full. */
const WHOLE_CAR = [4, 7];
function aside(yaw: number, pitch: number, distance: number): number {
  const u = clamp((distance - WHOLE_CAR[0]) / (WHOLE_CAR[1] - WHOLE_CAR[0]), 0, 1);
  return -CORNER * Math.sin(2 * yaw) * Math.cos(pitch) * u * u * (3 - 2 * u);
}
const beside = (point: Vec3, yaw: number, by: number): Vec3 => [point[0] + Math.cos(yaw) * by, point[1], point[2] - Math.sin(yaw) * by];

const around = (eye: Vec3, target: Vec3) => {
  const d = eye.map((v, i) => v - target[i]);
  const distance = Math.hypot(...d);
  return { yaw: Math.atan2(d[0], d[2]), pitch: Math.min(Math.asin(d[1] / distance), 1.5), distance };
};

type Seen = Pick<CameraPreset, 'eye' | 'target' | 'fovYDeg'>;
/** The same view with the car in the middle of the picture. */
export function centred({ eye, target, fovYDeg }: Seen): Seen {
  const { yaw, pitch, distance } = around(eye, target);
  return { eye, target: beside(target, yaw, aside(yaw, pitch, distance)), fovYDeg };
}
/** The other way round: what a camera that looks at `target` turns about. */
function pivotOf(eye: Vec3, target: Vec3): Vec3 {
  let pivot = target;
  for (let i = 0; i < 12; i++) {
    const { yaw, pitch, distance } = around(eye, pivot);
    pivot = beside(target, yaw, -aside(yaw, pitch, distance));
  }
  return pivot;
}

/** The room for the point the camera turns about: by hand it stays near the car and above the floor. */
const ROOM: readonly [Vec3, Vec3] = [[-1.4, 0.05, -2.7], [1.4, 1.5, 2.8]];
/** Where that point comes when the picture is moved by so many pixels of a window `height` pixels high. The car follows the hand. */
export function shifted(point: Vec3, { yaw, pitch, distance, fovYDeg }: Omit<Orbit, 'target'>, dx: number, dy: number, height: number): Vec3 {
  const k = (2 * Math.tan((fovYDeg * Math.PI) / 360) * distance) / height;
  const right = [Math.cos(yaw), 0, -Math.sin(yaw)];
  const up = [-Math.sin(pitch) * Math.sin(yaw), Math.cos(pitch), -Math.sin(pitch) * Math.cos(yaw)];
  const [lo, hi] = ROOM;
  // Who starts outside of it is not pulled in.
  return point.map((v, i) => clamp(v + (up[i] * dy - right[i] * dx) * k, Math.min(lo[i], v), Math.max(hi[i], v))) as Vec3;
}

const toList = (o: Orbit): number[] => [o.yaw, o.pitch, o.distance, o.fovYDeg, ...o.target];
const toOrbit = ([yaw, pitch, distance, fovYDeg, x, y, z]: number[]): Orbit => ({ yaw, pitch, distance, fovYDeg, target: [x, y, z] });

export class OrbitCamera {
  private goal: Orbit = { yaw: 0.74, pitch: 0.13, distance: 8.4, target: [0, 0.4, 0], fovYDeg: 22 };
  private now: Orbit = structuredClone(this.goal);
  private flight: Flight | null = null;
  /** `now` and what is left of the flight. */
  private shown: Orbit = this.now;
  /** Of `shown`, per second. */
  private speed: number[] = toList(this.now).map(() => 0);
  /** Set while a fixed camera (capture, cockpit seat) overrides the orbit. */
  private fixed: CameraState | null = null;
  /** The point it turned about when it came to the view, before a hand moved it. */
  private centre: Vec3 = this.goal.target;
  /** performance.now() of the last visible movement. */
  lastMoved = 0;

  constructor(canvas: HTMLCanvasElement) {
    canvas.addEventListener('pointerdown', (e) => canvas.setPointerCapture(e.pointerId));
    canvas.addEventListener('pointermove', (e) => {
      if (!(e.buttons & 1) || this.fixed) return;
      const k = 3.2 / canvas.clientHeight;
      this.goal.yaw -= e.movementX * k;
      this.goal.pitch = clamp(this.goal.pitch + e.movementY * k, ...PITCH);
    });
    canvas.addEventListener('wheel', (e) => {
      e.preventDefault();
      this.goal.distance = clamp(this.goal.distance * Math.exp(e.deltaY * 0.0011), ...DISTANCE);
    }, { passive: false });
  }

  /** To another view, starting and ending softly: at full speed from the first frame on nothing of the picture before
   * could be used again, and the raw one would show. `home`: `recentre` leads back to it. */
  glideTo(p: Seen, home = true): void {
    this.flyTo(p);
    if (home) this.centre = this.goal.target;
    const goal = toList(this.goal);
    this.flight = { t: 0, away: toList(this.now).map((v, i) => v - goal[i]), speed: this.speed };
    this.now = structuredClone(this.goal);
  }

  /** Follow a view that is near, staying orbitable afterwards. */
  flyTo(p: Seen): void {
    this.fixed = null;
    this.flight = null;
    this.now = this.shown;
    const target = pivotOf(p.eye, p.target);
    const { yaw, pitch, distance } = around(p.eye, target);
    this.goal = { yaw: yaw + Math.round((this.now.yaw - yaw) / (2 * Math.PI)) * 2 * Math.PI, pitch, distance, target: [...target], fovYDeg: p.fovYDeg };
  }

  /** On from what is shown: so far round and up, and to so many times the distance. */
  turn(round: number, up: number, times: number): void {
    this.fixed = null;
    this.flight = null;
    this.now = this.shown;
    const { yaw, pitch, distance } = this.now;
    this.goal = { ...this.now, yaw: yaw + round, pitch: clamp(pitch + up, ...PITCH), distance: clamp(distance * times, ...DISTANCE) };
  }

  /** Moves the picture by so many pixels, without turning. */
  pan(dx: number, dy: number, height: number): void {
    this.goal.target = shifted(this.goal.target, this.goal, dx, dy, height);
  }

  /** Two fingers: from `from`, the camera when the second one landed, so many times as near and moved by so many pixels. */
  pinch(from: CameraState, nearer: number, dx: number, dy: number, height: number): void {
    this.flyTo(from);
    const { goal } = this;
    goal.distance = clamp(goal.distance / nearer, ...DISTANCE);
    goal.target = shifted(goal.target, goal, dx, dy, height);
  }

  /** Moved aside by hand. */
  get panned(): boolean { return Math.hypot(...this.goal.target.map((v, i) => v - this.centre[i])) > 0.02; }
  /** Back to the middle, from the same side and as near as now. */
  recentre(): void {
    this.goal.target = this.centre;
  }

  /** The car under it went up or down by this much, and it goes along with a part of that. */
  carry(by: number, share: number): void {
    for (const orbit of new Set([this.goal, this.now, this.shown])) orbit.target = [orbit.target[0], orbit.target[1] + by * share, orbit.target[2]];
    this.centre = [this.centre[0], this.centre[1] + by * share, this.centre[2]];
  }

  /** On a way the page chose, to a view somebody asked for. */
  get gliding(): boolean { return this.flight !== null; }
  /** Where it will stand then. */
  get destination(): CameraState { return this.fixed ?? orbitToCamera(this.goal); }

  setFixed(camera: CameraState | null): void {
    this.fixed = camera;
    this.lastMoved = performance.now();
  }

  update(dt: number): CameraState {
    if (this.fixed) return this.fixed;
    const k = 1 - Math.exp(-dt * 9);
    const step = (a: number, b: number) => (Math.abs(b - a) < 1e-5 ? b : a + (b - a) * k);
    const { now, goal } = this;
    const next: Orbit = {
      yaw: step(now.yaw, goal.yaw),
      pitch: step(now.pitch, goal.pitch),
      distance: step(now.distance, goal.distance),
      target: now.target.map((v, i) => step(v, goal.target[i])) as Vec3,
      fovYDeg: step(now.fovYDeg, goal.fovYDeg),
    };
    this.now = next;
    const shown = this.flight ? this.fly(this.flight, toList(next), dt) : next;
    if (JSON.stringify(shown) !== JSON.stringify(this.shown)) this.lastMoved = performance.now();
    if (dt > 0) {
      const before = toList(this.shown);
      this.speed = toList(shown).map((v, i) => (v - before[i]) / dt);
    }
    this.shown = shown;
    return orbitToCamera(shown);
  }

  private fly(flight: Flight, goal: number[], dt: number): Orbit {
    flight.t += dt;
    const u = Math.min(1, flight.t / FLIGHT_S);
    if (u === 1) this.flight = null;
    return toOrbit(goal.map((v, i) => v + flight.away[i] * left(u) + flight.speed[i] * FLIGHT_S * carried(u)));
  }
}

function orbitToCamera(o: Orbit): CameraState {
  const cp = Math.cos(o.pitch);
  const eye: Vec3 = [
    o.target[0] + o.distance * cp * Math.sin(o.yaw),
    Math.max(0.03, o.target[1] + o.distance * Math.sin(o.pitch)),
    o.target[2] + o.distance * cp * Math.cos(o.yaw),
  ];
  return { eye, target: beside(o.target, o.yaw, aside(o.yaw, o.pitch, o.distance)), up: [0, 1, 0], fovYDeg: o.fovYDeg };
}

export function presetCamera(p: CameraPreset): CameraState {
  const vertical = Math.abs(p.eye[0] - p.target[0]) + Math.abs(p.eye[2] - p.target[2]) < 1e-3;
  return { eye: p.eye, target: p.target, up: vertical ? [-1, 0, 0] : [0, 1, 0], fovYDeg: p.fovYDeg };
}
