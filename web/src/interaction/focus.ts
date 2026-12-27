// The lens of the picture: how far it opens in this view, what it is focused on, and how that follows what moves. No DOM and
// no GPU here.
import type { CameraState, PickResult, Vec3 } from '../contracts';
import type { Depths } from '../gpu/bokeh';
import { along, cameraFrame, dot, focalLength, sub, type CameraFrame } from '../gpu/math';

export type Point = readonly [x: number, y: number];

/** How wide the opening is, metres, for something a metre away; a little wider farther off. Approved: f/4 at the headlamp
 * from 0.96 m with 49 mm, f/5.6 from 2.7 m with 86 mm. */
const OPENING_M = 0.01235;
const WIDENS = 0.22;
/** But never wider than this. Approved for the engine and the cockpit. */
const WIDEST = 2.8;
/** How much a fifth of the picture is blurred at least at `WIDEST`, in pixels of a picture 1080 high: from the first number on a
 * lens is worth it, from the second on it opens all the way. The whole car has 0 to 0.2 and the wheel, where all lies in one
 * plane, 1.0; the approved views 1.9 (engine) to 16. Distance and field of view alone cannot tell: in both the wheel stands
 * between the headlamp and the engine. */
const DEPTH_PX = [1.2, 1.85] as const;
const DEEPEST_SHARE = 0.2;
/** Below this share of its opening nobody sees the difference. */
const LEAST = 0.1;
/** The next thing for the keyboard has to be blurred at least this much now, and its neighbours count as one with it. */
const APART_PX = 2;
const SAME_PX = 1;

/** The camera comes to rest within this after a hand has let go of it: a click meanwhile holds. */
const EASES_MS = 1000;

const MIDDLE = 48;
const MIDDLE_RADIUS = 0.1;
const [ACROSS, DOWN] = [16, 9];

/** Where it looks: the middle of the picture first, then all of it. */
export function sights(aspect: number): Point[] {
  const middle = Array.from({ length: MIDDLE }, (_, i): Point => {
    const [r, angle] = [MIDDLE_RADIUS * Math.sqrt((i + 0.5) / MIDDLE), i * 2.399963];
    return [0.5 + (r * Math.cos(angle)) / aspect, 0.5 + r * Math.sin(angle)];
  });
  return [...middle, ...Array.from({ length: ACROSS * DOWN }, (_, i): Point => [((i % ACROSS) + 0.5) / ACROSS, (Math.floor(i / ACROSS) + 0.5) / DOWN])];
}

interface Seen { at: Point; position: Vec3; ahead: number }

/** One view, as far as a lens needs it. */
export class Sight {
  /** What the looks into the middle met, and those spread evenly over the picture. */
  private readonly middle: Seen[];
  private readonly all: Seen[];
  /** What the visitor looks at: the middle one of what lies in the middle. Panes, gaps and the edge of a wing in front of the
   * engine do not count that way. Null: there is no car in this picture. */
  readonly subject: Vec3 | null;
  private readonly pixels: number;

  /** `aheads`: how far ahead the car is at each point, 0 where there is none. */
  constructor(private readonly camera: CameraFrame, points: readonly Point[], aheads: ArrayLike<number>) {
    this.pixels = 540 / Math.hypot(...camera.up);
    const seen = (from: number, to: number) => points.slice(from, to).flatMap((at, i) => {
      const ahead = aheads[from + i];
      return ahead > 0 ? [{ at, position: along(camera, at, ahead), ahead }] : [];
    });
    this.middle = seen(0, MIDDLE).sort((a, b) => a.ahead - b.ahead);
    this.all = seen(MIDDLE, points.length);
    const aspect = Math.hypot(...camera.right) / Math.hypot(...camera.up);
    const off = ({ at: [x, y] }: Seen) => Math.hypot((x - 0.5) * aspect, y - 0.5);
    const nearest = this.all.reduce<Seen | null>((a, b) => (a && off(a) <= off(b) ? a : b), null);
    this.subject = (this.middle[this.middle.length >> 1] ?? nearest)?.position ?? null;
  }

  ahead(p: Vec3): number { return dot(sub(p, this.camera.eye), this.camera.forward); }

  /** How much one of two things, this far ahead, is blurred when the other is sharp, in pixels. `opening`: 1 / f-number. */
  apart(a: number, b: number, opening: number): number { return Math.abs(this.blur(a, b, focalLength(this.camera.right, b) * opening)); }

  /** Width of the blur at a distance, for a focus and an opening in metres. */
  private blur(ahead: number, focus: number, opening: number): number { return opening * (1 / focus - 1 / ahead) * this.pixels; }

  /** The f-number for this view, or null where a lens has nothing to do. */
  fNumber(subject: Vec3): number | null {
    const focus = this.ahead(subject);
    const focal = focalLength(this.camera.right, focus);
    // What is no car is black and has no blur.
    const blurs = Array.from({ length: ACROSS * DOWN }, (_, i) => (i < this.all.length ? Math.abs(this.blur(this.all[i].ahead, focus, focal / WIDEST)) : 0)).sort((a, b) => b - a);
    const depth = blurs[Math.round(DEEPEST_SHARE * blurs.length)];
    const t = Math.min(1, Math.max(0, (depth - DEPTH_PX[0]) / (DEPTH_PX[1] - DEPTH_PX[0])));
    const share = t * t * (3 - 2 * t);
    return share < LEAST ? null : Math.max(WIDEST, focal / (OPENING_M * focus ** WIDENS)) / share;
  }

  /** The next thing behind the focus (1) or before it (-1), nearest to the middle of the picture. */
  next({ fNumber, focus: now }: { fNumber: number; focus: number }, way: 1 | -1): Seen | null {
    const opening = focalLength(this.camera.right, now) / fNumber;
    const away = [...this.middle, ...this.all].map((seen) => ({ seen, blur: this.blur(seen.ahead, now, opening) * way })).filter(({ blur }) => blur >= APART_PX);
    const first = Math.min(...away.map(({ blur }) => blur));
    const off = ({ at: [x, y] }: Seen) => Math.hypot(x - 0.5, y - 0.5);
    return away.filter(({ blur }) => blur <= first + SAME_PX).map(({ seen }) => seen).reduce<Seen | null>((a, b) => (a && off(a) <= off(b) ? a : b), null);
  }
}

export interface Eyes {
  /** The nearest solid surface of the car at a point, by a ray: also while a finished picture stands. */
  look(points: readonly Point[]): Promise<(PickResult | null)[]>;
  /** How far ahead the car is at each point of the last real-time frame. */
  depths(points: readonly Point[]): Promise<Depths>;
}

/** How fast the focus goes over to something else and the opening follows the view, 1/s: critically damped, nine tenths of the
 * way take 4 of these. After a click about 0.35 s, by itself 0.6 s. */
const PULL = 12;
const FOLLOW = 7;
const OPENS = 5;
/** Something else in the middle counts only when it would be blurred by so much now, in pixels, and stays for so long: or the
 * focus would wander between things that take turns there. */
const WORTH_PX = 1.5;
const LASTS_MS = 120;
/** The same for the opening, as a share of it. */
const WORTH = 0.06;
/** An opening below this shows nothing; 1 / f-number. */
const SHUT = 0.004;
/** So near, as a share, it has arrived: a tenth of a pixel at most. */
const NEARLY = 2e-3;
/** A look counts for a rest that began this long before it: it sees the frame drawn last. */
const SEEN_MS = 60;

/** Goes to its goal without a jump and without swinging over it. */
class Glide {
  private speed = 0;
  value = 0;
  jump(to: number): void { this.value = to; this.speed = 0; }
  /** `rate`: 1/s. */
  step(to: number, rate: number, dt: number): void {
    const off = this.value - to;
    const swing = (this.speed + rate * off) * dt;
    const decay = Math.exp(-rate * dt);
    this.speed = (this.speed - rate * swing) * decay;
    this.value = to + (off + swing) * decay;
  }
}

/** For as long as it is the same one. */
export interface Held { position: Vec3; fNumber: number }

export interface Frame {
  /** Whether there may be a lens in the picture at all. */
  on: boolean;
  camera: CameraState;
  /** Width of the picture for a height of 1. */
  aspect: number;
  /** Seconds since the last one. */
  dt: number;
  /** When camera or car last moved. */
  moved: number;
  /** The visitor wants less motion: no slow change. */
  plain: boolean;
  /** The page itself shows something: this point is sharp, with this opening, whatever else is in the picture. */
  hold?: Held | null;
}

/** Follows the page: keeps choosing what is sharp while things move, listens to clicks and keys. */
export class Focus {
  /** For the renderer; undefined where a lens has nothing to do. The same one as long as nothing moves. */
  lens: { fNumber: number; focus: number } | undefined;
  /** The visitor has set the focus here; null: the picture has moved on. */
  onSet: (at: Point | null) => void = () => {};
  private sight: Sight | null = null;
  /** The point of the car that is sharp unless the visitor has chosen one. */
  private subject: Vec3 | null = null;
  private chosen: { at: Point; position: Vec3; t: number } | null = null;
  /** What the focus goes to, and how far from it, in 1/m, it still is. */
  private goal: Vec3 | null = null;
  private readonly off = new Glide();
  private rate = FOLLOW;
  /** 1 / f-number: now, and as this view wants it. */
  private readonly opening = new Glide();
  private wanted = 0;
  /** Something else that lies in the middle now, and since when. */
  private other: { ahead: number; since: number } | null = null;
  private asked = 0;
  private looking = false;

  constructor(private readonly eyes: Eyes) {}

  /** Once per frame, before it is drawn. */
  update({ on, camera, aspect, dt, moved, plain, hold = null }: Frame): void {
    if (!on) {
      this.lens = undefined;
      this.sight = this.subject = this.other = null;
      this.wanted = this.asked = 0;
      this.opening.jump(0);
      return;
    }
    if (this.chosen && this.chosen.t + EASES_MS < moved) {
      this.chosen = null;
      this.rate = FOLLOW;
      this.onSet(null);
    }
    // While something moves, once more after that, and until it is clear what lies in the middle.
    if (!this.looking && (this.asked < moved + SEEN_MS || this.other)) void this.look(sights(aspect));

    const goal = hold?.position ?? this.chosen?.position ?? this.subject;
    if (!goal) return;
    const { eye, forward } = cameraFrame(camera, aspect, 1);
    const nearness = (p: Vec3) => 1 / Math.max(dot(sub(p, eye), forward), 0.05);
    // What stays the goal stays sharp however fast the camera goes; only another one is reached slowly.
    if (goal !== this.goal && this.goal) this.off.value += nearness(this.goal) - nearness(goal);
    this.goal = goal;
    this.off.step(0, this.rate, dt);
    const wanted = hold ? 1 / hold.fNumber : this.wanted;
    this.opening.step(wanted, OPENS, dt);
    if (plain || this.opening.value < SHUT || Math.abs(this.off.value) < NEARLY * nearness(goal)) this.off.jump(0);
    if (plain || Math.abs(this.opening.value - wanted) < NEARLY * wanted) this.opening.jump(wanted);
    this.lens = this.opening.value > SHUT ? { fNumber: 1 / this.opening.value, focus: 1 / Math.max(nearness(goal) + this.off.value, 1e-3) } : undefined;
  }

  private async look(points: Point[]): Promise<void> {
    this.looking = true;
    this.asked = performance.now();
    try {
      const { camera, aheads } = await this.eyes.depths(points);
      if (camera) this.consider(new Sight(camera, points, aheads));
    } finally {
      this.looking = false;
    }
  }

  private consider(sight: Sight): void {
    this.sight = sight;
    const { subject } = sight;
    if (!subject) {
      this.wanted = 0;
      this.other = null;
      return;
    }
    const ahead = sight.ahead(subject);
    const opening = this.opening.value;
    if (this.subject && opening > SHUT && sight.apart(sight.ahead(this.subject), ahead, opening) > WORTH_PX) {
      const now = performance.now();
      // Another one than the last time counts anew.
      if (!this.other || sight.apart(this.other.ahead, ahead, opening) > WORTH_PX) this.other = { ahead, since: now };
      if (now - this.other.since < LASTS_MS) return;
      this.subject = subject;
    } else if (!this.subject || opening <= SHUT) this.subject = subject;
    this.other = null;
    const wanted = 1 / (sight.fNumber(this.subject) ?? Infinity);
    if (wanted === 0 || Math.abs(wanted - this.wanted) > WORTH * this.wanted) this.wanted = wanted;
  }

  /** A click on the picture. What is no car changes nothing. */
  async at(point: Point): Promise<void> {
    const t = performance.now();
    const [hit] = await this.eyes.look([point]);
    if (hit) this.set({ at: point, position: hit.position, t });
  }

  /** Farther (1) or nearer (-1). */
  step(way: 1 | -1): void {
    const next = this.lens && this.sight?.next(this.lens, way);
    if (next) this.set({ ...next, t: performance.now() });
  }

  private set(chosen: NonNullable<Focus['chosen']>): void {
    this.chosen = chosen;
    this.rate = PULL;
    if (this.lens) this.onSet(chosen.at);
  }
}
