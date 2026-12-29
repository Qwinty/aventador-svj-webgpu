// FROZEN by the coordinator, like crates/svj-core. Modules depend on these types, not on each other.
import type { Presence } from './departure';
import type { SlowMotion } from './slow';
import type { BuildGroupName } from './generated/abi';

export type Vec3 = [number, number, number];

/** Triangles as the packer leaves them, with one binary BVH per range. */
export interface SceneGeometry {
  /** 32-byte SurfaceVertex records. */
  vertices: Uint8Array<ArrayBuffer>;
  vertexCount: number;
  /** Absolute vertex indices, in BVH leaf order inside each range. */
  indices: Uint32Array<ArrayBuffer>;
  /** 32-byte BvhNode records; child and triangle references are relative to their range. */
  nodes: Uint8Array<ArrayBuffer>;
  ranges: GeometryRange[];
}

/** One rigid part from one build group: one BLAS, one index range. Rest-pose bounds. */
export interface GeometryRange {
  group: BuildGroupName;
  part: number;
  firstIndex: number;
  indexCount: number;
  firstNode: number;
  nodeCount: number;
  min: Vec3;
  max: Vec3;
}

/** One build group, finished in its worker. All references count from the start of the group. */
export interface GroupUpload {
  /** 32-byte SurfaceVertex records. */
  vertices: Uint32Array<ArrayBuffer>;
  /** In the packer's leaf order inside each range. */
  indices: Uint32Array<ArrayBuffer>;
  /** The 8-wide BVHs of gpu/wide.ts, those of a range side by side. */
  nodes: Uint32Array<ArrayBuffer>;
  /** The triangle at every place in their leaves. */
  order: Uint32Array<ArrayBuffer>;
  /** Runs of neighbouring triangles, drawn only when they can be seen; see gpu/clusters.ts. */
  clusters: Uint32Array<ArrayBuffer>;
  ranges: UploadRange[];
  /** Whether the instrument screen is among the surfaces: the scene is the car, not a test rig. */
  hasScreen: boolean;
}

export interface UploadRange extends GeometryRange {
  /** Root of its 8-wide BVH. */
  root: number;
  glassTriangles: number;
}

/** A ray tree over all triangles of the parts that move with `part`, better than what the groups bring and slower to
 * build; see geometry/better.ts. */
export interface BetterTree {
  part: number;
  /** Triangles of the set it was built for. Another number: the sets were made up differently then. */
  triangles: number;
  /** As in `GroupUpload`; references count from the start of this tree, its root is the first node. */
  nodes: Uint32Array<ArrayBuffer>;
  /** Triangles counted from the start of the first group. Split ones come up more than once. */
  order: Uint32Array<ArrayBuffer>;
}

/** Everything the renderer draws. */
export interface SceneUpload {
  /** To be uploaded one behind the other. */
  groups: readonly GroupUpload[];
  /** Those an earlier visit has kept. */
  better: readonly BetterTree[];
  /** Whether more of them may come later. */
  improvable: boolean;
  /** The ranges of all groups, counted from the start of the first group. */
  ranges: readonly UploadRange[];
  vertexCount: number;
  triangleCount: number;
  clusterCount: number;
}

export interface CameraState {
  eye: Vec3;
  target: Vec3;
  /** Unit length. */
  up: Vec3;
  fovYDeg: number;
}

export type PaintPreset = 'verde_ermes' | 'viola_pasifae' | 'rosso_efesto' | 'blu_nethuns';
export type FloorPreset = 'gloss_black_epoxy' | 'matte_obsidian' | 'dark_basalt';
/** How the hall is lit; see gpu/lights.ts. */
export type LightName = 'blades' | 'dusk';
export type RenderMode = 'realtime' | 'pathtrace';
/** Diagnostic outputs for the escalation ladder; every renderer mode must support them. */
export type Aov = 'beauty' | 'clay' | 'normal' | 'albedo' | 'wireframe' | 'zebra';
export type DriveMode = 'strada' | 'sport' | 'corsa';

/** Fronts of new paint that can be on the car at the same time. */
export const PAINT_FRONTS = 3;
/** A change of paint on its way over the body. */
export interface Repaint {
  /** What lies under all fronts. */
  from: PaintPreset;
  /** Oldest first. `at`: 0 nothing painted yet .. 1 the whole car. */
  fronts: readonly { to: PaintPreset; at: number }[];
  /** No front: the whole body fades at once. */
  plain: boolean;
}

export interface ViewSettings {
  paint: PaintPreset;
  /** While another paint comes; it ends with `paint` on the whole car. */
  repaint?: Repaint;
  floor: FloorPreset;
  aov: Aov;
  /** Low beams, 0 off .. 1 on. */
  headlights: number;
  /** Strength of each softbox of the hall, 0 off .. 1 as the picture is meant to be; all on when missing. */
  hall?: readonly number[];
  /** Lamps of the hall. */
  light: LightName;
  /** While they change; it ends with `light`. `at`: 0 all as `from` has them .. 1 as `to` has them. */
  relight?: { from: LightName; to: LightName; at: number };
  /** Lamps that a tool tries, instead of those of `light`. */
  lamps?: import('./gpu/lights').LightSetup;
  /** Fine dust and wipe marks: 0 none, 0.375 as Maxim chose it, 1 a dusty car. */
  dust: number;
  /** Translucent airflow ribbons over the aero parts. */
  airflow: boolean;
  /** Parts outlined by the interaction layer (hover). */
  highlightParts: readonly number[];
  /** The body on its way off the car; there when missing. */
  body?: Departure;
  /** Everything is sharp without it. On the page `App.focus` chooses it. */
  lens?: Lens;
  /** How far each thing of Winter is there, 0 .. 1; no Winter when missing. */
  winter?: WinterAmounts;
}

export interface WinterAmounts {
  ice: number; tree: number; bulbs: number; snow: number;
  /** The first flake: 1 up in the air .. 0 landed .. -1 gone, as when missing; and where it lands (x, z), from where the ice spreads. */
  star?: number;
  land?: readonly [number, number];
  /** Seconds, for snow and bulbs; those of the frame when missing. */
  clock?: number;
  /** Light on ice and snow, 0 .. 1, all when missing. Not from `ViewSettings.hall`: without the body those lamps burn for the mechanics. */
  hall?: number;
}

/** A real lens before a sensor 36 mm wide; its focal length comes from the camera's field of view. */
export interface Lens {
  fNumber: number;
  /** What is sharp: the plane this many metres ahead, or the one through a point of the current car space. */
  focus: number | Vec3;
}

export interface Departure {
  way: 'dissolve' | 'apart';
  /** Share of the time that is over: 0 the whole car .. 1 only its mechanics. */
  gone: number;
  /** The carbon tub stays. */
  tub: boolean;
  /** Once the body is gone the tub can go or come by itself: share of that way, 0 there .. 1 gone. Without it `tub` holds. */
  tubGone?: number;
  /** How far the casings of engine and gearbox have turned to glass, 0 .. 1. Only once the body is gone. */
  inside: number;
}

export interface FrameInput {
  mode: RenderMode;
  camera: CameraState;
  /** PART_COUNT column-major mat4x4<f32>, rest-pose car space → current car space. */
  pose: Float32Array<ArrayBuffer>;
  /** How fast the picture shows the wheels turn, radians per second; missing when they stand. */
  turning?: readonly number[];
  view: ViewSettings;
  /** What is left of the parts that leave with the body; null while it is whole. */
  presence: Presence | null;
  /** Live engine values for emissive parts and screens. */
  live: { rpm: number; /** Opening of the throttle plates, 0..1. */ throttle: number; gear: number; speedKmh: number; exhaustTempK: number; overrunFlash: number; driveMode: number; engineRunning: boolean; /** Lamps in the cabin, 0 off .. 1 on. */ cabinLight: number; /** Brake discs, front and rear. */ discsK: readonly [number, number]; /** Walls of the exhaust, `Exhaust.kelvin`; `exhaustTempK` is the gas that leaves it. */ exhaustK: readonly [number, number, number]; /** How far the pads are pressed on them, 0..1. */ brake: number; /** What the dash shows of oil and water: `heatOf` in cooling.ts. */ heat: number };
  timeS: number;
}

export interface PickResult {
  part: number;
  material: number;
  /** Current car space. */
  position: Vec3;
  distance: number;
}

export interface RendererStats {
  /** Last completed frame on the GPU, ms; null if timestamp queries are unavailable. */
  gpuMs: number | null;
  /** What each of its passes took, ms, if they are told apart. */
  passes?: Readonly<Record<string, number>>;
  /** Bytes the renderer allocated for buffers and textures. */
  allocatedBytes: number;
  /** Samples accumulated by the path tracer for the current view. */
  spp: number;
}

export interface Renderer {
  readonly adapterDescription: string;
  /** Drawing-buffer size in physical pixels; the internal resolution always equals it. */
  resize(width: number, height: number): void;
  /**
   * Record and submit one frame. `realtime` draws the raster image. `pathtrace` adds samples to
   * the accumulator and shows it; the renderer resets accumulation itself whenever camera, pose
   * or view differ from the previous path-traced frame. Until `complete`, what is still being
   * compiled is left out: path tracing (drawn in real time instead), See inside, overlays, picking.
   */
  frame(input: FrameInput): void;
  /** Resolves when the shaders that the first picture does without are compiled too. */
  readonly complete: Promise<void>;
  /** The next frame owes nothing to earlier ones, so the same input gives the same picture. */
  restart(): void;
  /** Resolves when all submitted GPU work has finished. */
  finished(): Promise<void>;
  /** The last presented image, tightly packed sRGB RGBA8, top row first. */
  readPixels(): Promise<{ width: number; height: number; data: Uint8ClampedArray<ArrayBuffer> }>;
  /** Nearest visible surface under a point in [0,1]² canvas coordinates (origin top-left). */
  pick(x: number, y: number, input: FrameInput): Promise<PickResult | null>;
  stats(): RendererStats;
}
/** The geometry may still be on its way: shaders compile in the meantime. */
export type CreateRenderer = (canvas: HTMLCanvasElement, geometry: Promise<SceneUpload>, card: Promise<import('./gpu/device').Gpu>) => Promise<Renderer>;

export interface AudioEngine {
  /** Builds the sound silently. Call while loading: opening the audio device can freeze the page for seconds. */
  prepare(): Promise<void>;
  /** Must be called from a user gesture. Idempotent. */
  start(): Promise<void>;
  /** Engine and sound stand still until the next `start`. */
  pause(): Promise<void>;
  readonly started: boolean;
}
export type CreateAudio = (shared: SharedArrayBuffer) => AudioEngine;

/** What the UI and interaction layers can see and do. */
export interface App {
  readonly canvas: HTMLCanvasElement;
  readonly shared: import('./shared').SharedState;
  readonly audio: AudioEngine;
  /** Settings of the picture; none while captures drive the page. */
  readonly picture?: import('./picture').Picture;
  /** The lens of the picture; none in captures and where nothing is path traced. */
  readonly focus?: import('./interaction/focus').Focus;
  readonly camera: import('./camera').OrbitCamera;
  readonly view: ViewSettings;
  setView(patch: Partial<ViewSettings>): void;
  /** Inspect mode: hotspot pins and facts. */
  inspect: boolean;
  /** Of the picture alone; the engine and its sound run on. */
  slowMotion: SlowMotion;
  /** How hot the discs are. */
  readonly brakes: import('./brakes').Brakes;
  readonly cooling: import('./cooling').Cooling;
  /** How hot the walls of the exhaust are. */
  readonly exhaust: import('./exhaust').Exhaust;
  /** Drawn by the big renderer: only that has lens and airflow. */
  readonly isBig: boolean;
  /** Whether casings can turn to glass: not on a phone. */
  readonly seesInside: boolean;
  /** On the graphics card at this moment: of the car as it came, and what looking inside has added; null before. */
  readonly triangles: { car: number; inside: number | null };
  /** What shows only then. */
  readonly inside: import('./inside').Inside;
  /** Gets ready what `view.winter` shows; before this resolves nothing of it is there. `progress`: how far, 0 .. 1. */
  prepareWinter(progress: (share: number) => void): Promise<void>;
  pick(x: number, y: number): Promise<PickResult | null>;
  /** Every part's box in its rest pose, for answers that cannot wait for the GPU. */
  readonly ranges: readonly GeometryRange[];
  /** Called once per displayed frame with the elapsed seconds, before the pose is evaluated. */
  onFrame(callback: (dt: number) => void): void;
  /** Called once per displayed frame with its final camera and pose, just before it is drawn. */
  onFrameReady(callback: (frame: FrameInput) => void): void;
}
/** Mounts into #ui. `setVisible(false)` hides every pixel of UI (the H key and captures). */
export type CreateUi = (app: App, root: HTMLElement) => { setVisible(visible: boolean): void };
export type CreateInteraction = (app: App) => void;
