// Moves the camera: presets, the driver's seat, keyboard and pinch. Orbiting by drag and wheel zoom
// belong to OrbitCamera; everything here goes through its public glideTo / flyTo / setFixed / update.
import { centred, FLIGHT_S, type OrbitCamera } from '../camera';
import type { CameraState, Vec3 } from '../contracts';
import { CAMERAS } from '../generated/abi';
import { look, seatEye, slideOver, smooth, wayIn, type Gaze, type Side, type View, type Walk } from './entry';
import { mix } from './path';
import type { Openings } from './openings';

export type { View };

const preset = (name: string): View => CAMERAS.find((c) => c.name === name)!;

/** `upright`: on a phone held that way, where the view for a wide window would leave most of the picture empty. */
export const VIEWS = {
  // Where the page stands. The fixed camera of the captures stays as it is.
  front34: { label: 'Front 3/4', view: centred(preset('cam_front_34')), upright: { eye: [3.5973, 0.8229, 5.9382], target: [-0.2341, 0.1027, 0.2579], fovYDeg: 21.34 } },
  front: { label: 'Front', view: preset('cam_front') },
  side: { label: 'Side', view: preset('cam_side') },
  rear34: { label: 'Rear 3/4', view: preset('cam_rear_34') },
  rear: { label: 'Rear', view: preset('cam_rear') },
  top: { label: 'Top', view: preset('cam_top') },
  wheel: { label: 'Wheel', view: preset('cam_wheel') },
  // Its length runs up the screen.
  engine: { label: 'Engine', view: preset('cam_engine'), upright: { eye: [-0.55, 3.1, -3.9], target: [0, 0.62, -1.18], fovYDeg: 11.7 } },
  seat: { label: "Driver's seat", view: null },
  passenger: { label: 'Passenger seat', view: null },
} as const satisfies Record<string, { label: string; view: View | null; upright?: View }>;
export type ViewName = keyof typeof VIEWS;

/** The mechanics by themselves, with body and tub out of the way, from the car's left: the engine behind, the gearbox before it. */
export const UNITS = {
  engine: { label: 'Engine', view: { eye: [1.5, 2, -0.1], target: [0, 0.6, -1.15], fovYDeg: 27 } },
  gearbox: { label: 'Gearbox', view: { eye: [1.85, 0.95, 0.55], target: [0, 0.36, -0.27], fovYDeg: 27 } },
} as const satisfies Record<string, { label: string; view: View }>;
export type UnitName = keyof typeof UNITS;
/** Nearer to the middle of the car than this, metres, one who looked at them has the closed body right before the eye. */
const AT_THE_BODY = 4;

export const isUpright = () => innerWidth < innerHeight;
/** From outside; the seats have none. */
function outside(name: ViewName): View | null {
  const { view, upright } = VIEWS[name] as { view: View | null; upright?: View };
  return (isUpright() && upright) || view;
}

/** Presets are framed for 16:9. A narrower window keeps this much of their width in the picture. */
const FRAMED_ASPECT = 1.55;

interface Seats {
  /** Where the driver and the passenger look when they have sat down. */
  driver: { yaw: number; pitch: number };
  passenger: { yaw: number; pitch: number };
  fovYDeg: number;
  /** By hand. */
  zoom: readonly [number, number];
  /** Made for a window of these proportions, and in a narrower one never wider than so many degrees. */
  aspect: number;
  limit: number;
}
/** Frames the road ahead at the top and the red start cover at the lower right. The passenger's head is turned a little to the
 *  instruments. */
const WIDE: Seats = { driver: { yaw: 0, pitch: -0.28 }, passenger: { yaw: 0.16, pitch: -0.28 }, fovYDeg: 60, zoom: [24, 72], aspect: 1.05, limit: 80 };
/** The whole wheel with the console beside it, over the lap: a tall picture shows what lies before one, not the dark hall. */
const TALL: Seats = { driver: { yaw: -0.15, pitch: -0.4 }, passenger: { yaw: 0.36, pitch: -0.38 }, fovYDeg: 98, zoom: [40, 104], aspect: 412 / 892, limit: 106 };
const seats = (upright = isUpright()) => (upright ? TALL : WIDE);
const headOf = (side: Side, upright?: boolean) => seats(upright)[side === 1 ? 'driver' : 'passenger'];
const DOOR_CLEAR = 0.8;
/** Share of the full speed gained or lost per second when setting off, waiting or turning back. */
const PACE_CHANGE = 4;
/** Space the driver's head can be in, and how far outside it the cabin sound has faded away. */
const CABIN: [Vec3, Vec3] = [[-0.6, 0.45, -0.4], [0.6, 1.06, 0.7]];
const CABIN_FADE = 0.7;

/** Half the height of the picture at the car, metres: a camera that sees no more than the first goes up with a lifted car, one that
 *  sees more than the second stays where it is and watches. */
const GOES_ALONG = [0.5, 1.1] as const;
function goesAlong({ eye, target, fovYDeg }: View): number {
  const half = Math.hypot(...eye.map((v, i) => v - target[i])) * Math.tan((fovYDeg * Math.PI) / 360);
  const [all, none] = GOES_ALONG;
  return smooth((none - half) / (none - all));
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
const doorOf = (side: Side) => (side === 1 ? 'doorL' : 'doorR');

type Seat =
  | { phase: 'outside' }
  /** On the way in or out. `rate` is the present share of the full speed, negative on the way out. */
  | { phase: 'moving'; walk: Walk; t: number; rate: number; inwards: boolean }
  | { phase: 'seated' }
  /** Still seated, waiting for the door. */
  | { phase: 'opening' };

export class Director {
  /** Last view chosen by name; null once the user has moved away from it. */
  current: ViewName | null = null;
  private seat: Seat = { phase: 'outside' };
  /** Which seat it is about. */
  side: Side = 1;
  /** The view from before getting in, to go back to. */
  private before: View = VIEWS.front34.view;
  /** Its name, if it had one: when the phone has been turned meanwhile it looks different. */
  private beforeName: ViewName | null = null;
  private yaw = 0;
  private pitch = WIDE.driver.pitch;
  private fov = WIDE.fovYDeg;
  /** The phone was turned: the head goes on from there to the new view. */
  private turned: { from: Gaze; t: number } | null = null;
  private wasUpright = isUpright();
  private closeAfter = false;
  /** Asked to get out while sliding over to the other seat. */
  private leaveNext = false;
  private thenFly: View | null = null;
  /** The view that `visit` has left. */
  private left: { view: View; name: ViewName | null } | null = null;
  /** Went to one of `UNITS`, and to no view by name since. */
  private atUnit = false;
  private held: Vec3 = [0, 0, 0];
  private inCabin = 0;
  /** How far the lift holds the body up, metres. */
  private raised = 0;
  /** Field of view before fitting it to the window. */
  private framed = 22;

  constructor(
    private readonly camera: OrbitCamera,
    private readonly canvas: HTMLCanvasElement,
    private readonly openings: Openings,
    private readonly reducedMotion: MediaQueryList,
    private readonly changed: () => void,
  ) {
    // The view the page opens with. One that fits keeps its very numbers.
    const opening = camera.update(0);
    if (this.fit(opening.fovYDeg) > opening.fovYDeg) {
      this.resized();
      camera.update(100);
    }
  }

  /** The camera is, or is about to be, inside. */
  get seated(): boolean { return this.seat.phase === 'seated' || (this.seat.phase === 'moving' && this.seat.inwards); }
  /** In the seat, able to look around. */
  get inside(): boolean { return this.seat.phase === 'seated'; }
  get inOrbit(): boolean { return this.seat.phase === 'outside'; }

  show(name: ViewName): void {
    this.atUnit = false;
    if (name === 'seat' || name === 'passenger') this.enter(name === 'seat' ? 1 : -1);
    else {
      if (name === 'engine') this.openings.set('deck', 1);
      this.flyTo(this.standing(name));
    }
    this.current = name;
    this.changed();
  }

  /** The same view of the car on the lift. */
  private onLift(view: View): View {
    const up = this.raised * goesAlong(view);
    const higher = ([x, y, z]: Vec3): Vec3 => [x, y + up, z];
    return { ...view, eye: higher(view.eye), target: higher(view.target) };
  }
  private standing(name: ViewName): View { return this.onLift(outside(name)!); }

  /** The lift has moved the car. */
  setRaised(metres: number): void {
    if (metres === this.raised) return;
    const by = metres - this.raised;
    this.raised = metres;
    if (this.inside) this.place();
    else if (this.inOrbit) this.camera.carry(by, goesAlong(this.camera.destination));
  }

  /** Go to a view of the car on the floor from outside, leaving the cabin first if needed. */
  flyTo(view: View): void { this.goTo(this.onLift(view)); }

  private goTo(view: View): void {
    this.current = null;
    if (this.inOrbit) this.fly(view);
    else {
      this.thenFly = view;
      if (this.seated) this.leave();
    }
  }

  showUnit(name: UnitName): void {
    this.flyTo(UNITS[name].view);
    this.atUnit = true;
  }

  /** The body comes back: step back from where only its mechanics were in the picture. */
  makeRoom(): void {
    if (this.atUnit && this.inOrbit && Math.hypot(...this.camera.destination.eye) < AT_THE_BODY) this.show('front34');
    this.atUnit = false;
  }

  /** To something small for a while, from outside the car; `goBack` returns to the view from before. */
  visit(view: View): void {
    this.left = { view: { ...this.camera.update(0), fovYDeg: this.framed }, name: this.current };
    this.flyTo(view);
  }

  goBack(): void {
    if (!this.left) return;
    const { view, name } = this.left;
    this.left = null;
    this.goTo(view);
    this.current = name;
    this.changed();
  }

  private fly(view: View, home = true): void {
    this.framed = view.fovYDeg;
    this.camera.glideTo({ ...view, fovYDeg: this.fit(view.fovYDeg) }, home);
    if (this.reducedMotion.matches) this.camera.update(100);
  }

  /** Same horizontal picture in a narrower window; the seat needs less of it. */
  private fit(fovYDeg: number, aspect = FRAMED_ASPECT, limit = 74): number {
    const narrower = Math.max(1, aspect / (innerWidth / innerHeight));
    const half = Math.atan(Math.tan((fovYDeg * Math.PI) / 360) * narrower);
    return Math.max(fovYDeg, Math.min(limit, (half * 360) / Math.PI));
  }

  resized(): void {
    const upright = isUpright();
    if (upright !== this.wasUpright) {
      this.wasUpright = upright;
      this.turn();
    } else if (this.inOrbit) {
      const now = this.camera.update(0);
      this.camera.flyTo({ ...now, fovYDeg: this.fit(this.framed) });
    } else if (this.inside) this.place();
  }

  /** The phone was turned. The picture starts as large as it was, and goes on to how the view looks that way. */
  private turn(): void {
    const now = this.camera.update(0);
    // Width and height have changed places.
    const fovYDeg = (Math.atan((Math.tan((now.fovYDeg * Math.PI) / 360) * innerHeight) / innerWidth) * 360) / Math.PI;
    if (this.inOrbit) {
      this.camera.flyTo({ ...now, fovYDeg });
      this.camera.update(100);
      const named = this.current && this.standing(this.current);
      this.fly(named ?? { ...now, fovYDeg: this.framed }, named !== null);
      return;
    }
    const { yaw, pitch } = this.gaze;
    // A head turned by hand stays where it looks.
    const was = headOf(this.side, !isUpright());
    if (this.yaw === was.yaw && this.pitch === was.pitch) Object.assign(this, headOf(this.side));
    this.fov = seats().fovYDeg;
    this.turned = this.reducedMotion.matches ? null : { from: { yaw, pitch, fovYDeg }, t: 0 };
    if (this.inside) this.place();
  }

  // ---------------------------------------------------------------- by hand

  /** Held arrow keys and +/-: turn, tilt and zoom rates, each -1..1. */
  steer(axis: 0 | 1 | 2, rate: number): void { this.held[axis] = rate; }

  private byHand(dt: number): void {
    const [turn, tilt, zoom] = this.held;
    if (!turn && !tilt && !zoom) return;
    if (this.inOrbit) {
      // The orbit chases its goal at 9/s, so a goal kept this far ahead moves at a steady rate.
      this.orbit((turn * 1.1) / 9, (tilt * 0.7) / 9, Math.exp((-zoom * 0.9) / 9));
    } else {
      this.look(-turn * 1.3 * dt, tilt * 0.9 * dt);
      this.zoomSeat(Math.exp(-zoom * 0.8 * dt));
    }
  }

  private orbit(turn: number, tilt: number, nearer: number): void {
    this.camera.turn(turn, tilt, nearer);
    this.moved();
  }

  /** Two fingers, so many pixels from where the second one landed; `from` is the camera of that moment. */
  pinch(from: CameraState, spread: number, dx: number, dy: number): void {
    if (!this.inOrbit) return this.zoomSeat(1 + (1 / spread - 1) * 0.1);
    this.camera.pinch(from, spread, dx, dy, this.canvas.clientHeight);
    this.moved();
  }

  /** Moves the picture. In a seat there is nothing to move: false. */
  pan(dx: number, dy: number): boolean {
    if (!this.inOrbit) return false;
    this.camera.pan(dx, dy, this.canvas.clientHeight);
    this.moved();
    return true;
  }

  /** The car back in the middle, if a hand has moved it. */
  recentre(): void { if (this.inOrbit && this.camera.panned) this.camera.recentre(); }

  /** Dragging in the seat turns the head. True if the seat used it. */
  drag(dx: number, dy: number): boolean {
    if (this.inOrbit) return false;
    const k = (this.fov * Math.PI) / 180 / this.canvas.clientHeight;
    this.look(dx * k, dy * k);
    return true;
  }

  wheel(delta: number): boolean {
    if (this.inOrbit) return false;
    this.zoomSeat(Math.exp(delta * 0.0008));
    return true;
  }

  /** The user moved the orbit camera, so no named view is current. */
  moved(): void {
    if (this.current === null || !this.inOrbit) return;
    this.current = null;
    this.changed();
  }

  private look(yaw: number, pitch: number): void {
    if (this.seat.phase !== 'seated') return;
    if (this.turned) Object.assign(this, { yaw: this.gaze.yaw, pitch: this.gaze.pitch, turned: null });
    this.yaw = clamp(this.yaw + yaw, -2.3, 2.3);
    this.pitch = clamp(this.pitch + pitch, -1.05, 0.6);
    this.place();
  }

  private zoomSeat(k: number): void {
    if (this.seat.phase !== 'seated' || k === 1) return;
    this.fov = clamp(this.fov * k, ...seats().zoom);
    this.place();
  }

  // ---------------------------------------------------------------- the seat

  private get gaze(): Gaze {
    const { aspect, limit } = seats();
    const goal = { yaw: this.yaw, pitch: this.pitch, fovYDeg: this.fit(this.fov, aspect, limit) };
    if (!this.turned) return goal;
    const { from, t } = this.turned;
    const u = smooth(t / FLIGHT_S);
    return { yaw: mix(from.yaw, goal.yaw, u), pitch: mix(from.pitch, goal.pitch, u), fovYDeg: mix(from.fovYDeg, goal.fovYDeg, u) };
  }
  private lookAhead(side: Side): void {
    this.side = side;
    this.turned = null;
    Object.assign(this, headOf(side));
  }

  enter(side: Side): void {
    const { seat } = this;
    this.thenFly = null;
    this.leaveNext = false;
    if (seat.phase === 'outside') {
      this.lookAhead(side);
      this.fov = seats().fovYDeg;
      this.beforeName = this.current;
      this.before = { ...this.camera.update(0), fovYDeg: this.framed };
      this.closeAfter = !this.reducedMotion.matches && !this.openings.isOpen(doorOf(side));
      if (this.reducedMotion.matches) this.sit();
      else this.go(wayIn(this.outsideView(), side, this.gaze, true), true);
    } else if (side === this.side) {
      // Changed their mind on the way out.
      if (seat.phase === 'moving') seat.inwards = true;
      else this.sit();
    } else if (seat.phase !== 'moving') {
      if (this.closeAfter) this.openings.set(doorOf(this.side), 0);
      this.closeAfter = false;
      const from = this.gaze;
      this.lookAhead(side);
      if (this.reducedMotion.matches) this.sit();
      else this.go(slideOver(side, from, this.gaze), true);
    }
    this.changed();
  }

  private outsideView(): View {
    if (this.beforeName) this.before = this.standing(this.beforeName);
    return { ...this.before, fovYDeg: this.fit(this.before.fovYDeg) };
  }

  private go(walk: Walk, inwards: boolean): void {
    this.seat = { phase: 'moving', walk, t: inwards ? 0 : walk.seconds, rate: inwards ? 1 : 0, inwards };
  }

  private sit(): void {
    this.seat = { phase: 'seated' };
    this.current = this.side === 1 ? 'seat' : 'passenger';
    if (this.closeAfter) this.openings.set(doorOf(this.side), 0);
    this.closeAfter = false;
    // Turned on the way: the walk has ended as it was meant to.
    if (this.turned) this.turned = { from: { ...this.turned.from, fovYDeg: this.camera.update(0).fovYDeg }, t: 0 };
    this.place();
    if (this.leaveNext) this.leave();
    this.changed();
  }

  leave(): void {
    const { seat } = this;
    if (seat.phase === 'moving') {
      if (seat.walk.doorBy === Infinity) this.leaveNext = true;
      else seat.inwards = false;
    } else if (seat.phase === 'seated') {
      this.leaveNext = false;
      if (this.reducedMotion.matches) this.stepOut();
      else {
        this.closeAfter = !this.openings.isOpen(doorOf(this.side));
        this.openings.set(doorOf(this.side), 1);
        this.seat = { phase: 'opening' };
      }
    }
    this.current = null;
    this.changed();
  }

  private stepOut(): void {
    this.seat = { phase: 'outside' };
    if (this.closeAfter) this.openings.set(doorOf(this.side), 0);
    // The orbit takes over exactly where the walk ended.
    this.framed = this.before.fovYDeg;
    this.camera.flyTo(this.outsideView());
    this.camera.update(100);
    if (this.thenFly) this.fly(this.thenFly);
    this.thenFly = null;
    this.changed();
  }

  private place(): void {
    const [x, y, z] = seatEye(this.side);
    const eye: Vec3 = [x, y + this.raised, z];
    const d = look(this.yaw, this.pitch);
    this.camera.setFixed({ eye, target: eye.map((v, i) => v + d[i]) as Vec3, up: [0, 1, 0], fovYDeg: this.gaze.fovYDeg });
  }

  update(dt: number): void {
    this.byHand(dt);
    const { seat } = this;
    if (this.turned && seat.phase !== 'moving') {
      this.turned.t += dt;
      if (this.turned.t >= FLIGHT_S) this.turned = null;
      if (seat.phase !== 'outside') this.place();
    }
    const door = doorOf(this.side);
    if (seat.phase === 'opening' && this.openings.value(door) > DOOR_CLEAR) {
      if (this.thenFly) [this.before, this.beforeName] = [this.thenFly, null];
      this.thenFly = null;
      this.go(wayIn(this.outsideView(), this.side, this.gaze, false), false);
    } else if (seat.phase === 'moving') {
      const { walk } = seat;
      // Nobody walks into a door that is still in the way, and nobody shuts it on them.
      if (walk.doorBy !== Infinity) this.openings.set(door, 1);
      const wait = seat.inwards && seat.t < walk.doorBy && seat.t > walk.doorBy - 0.4 && walk.doorBy !== Infinity && this.openings.value(door) < DOOR_CLEAR;
      const goal = wait ? 0 : seat.inwards ? 1 : -1;
      seat.rate += clamp(goal - seat.rate, -PACE_CHANGE * dt, PACE_CHANGE * dt);
      seat.t += seat.rate * dt;
      if (seat.t >= walk.seconds && seat.inwards) this.sit();
      else if (seat.t <= 0 && !seat.inwards) this.stepOut();
      else {
        const now = walk.at(clamp(seat.t, 0, walk.seconds));
        // On the lift the sill is higher: by the door one is up there, too.
        const up = this.raised * (walk.doorBy === Infinity ? 1 : smooth(seat.t / walk.doorBy));
        const higher = ([x, y, z]: Vec3): Vec3 => [x, y + up, z];
        this.camera.setFixed({ ...now, eye: higher(now.eye), target: higher(now.target) });
      }
    }
  }

  /** 0 outside .. 1 with the ears inside, following the eye rather than the button. */
  cabinSound(eye: Vec3, dt: number): number {
    const [lo, hi] = CABIN;
    const gap = Math.hypot(...[eye[0], eye[1] - this.raised, eye[2]].map((v, i) => Math.max(lo[i] - v, 0, v - hi[i])));
    const goal = 1 - smooth(gap / CABIN_FADE);
    this.inCabin += clamp(goal - this.inCabin, -3 * dt, 3 * dt);
    return this.inCabin;
  }
}
