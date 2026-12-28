// Every action the page offers, whoever asks for it: a click on the car, a button or a key.
import type { App, DriveMode, FrameInput, LightName, PaintPreset } from '../contracts';
import { DEPARTURE_S, LEAVES, TUB_S } from '../departure';
import { Attention } from './attention';
import { CabinLight } from './cabinlight';
import { Director, type UnitName } from './director';
import { Driver, ENGINE } from './driver';
import { FACTS, type FactKey } from './facts';
import { Gears } from './gears';
import { Lift } from './lift';
import { Openings, type OpeningName } from './openings';
import { Quiet } from './quiet';
import { outlined, SHIFT_LENS, SHIFT_VIEW, ShiftShow, SlowShifts } from './shift';
import type { Held } from './focus';
import { LightChange } from './relight';
import { PaintChange } from './repaint';
import { SPOTS } from './spots';
import { outlineOf, type TargetName } from './targets';
import { landing, WinterChange } from './winter';

export const DRIVE_MODES: readonly DriveMode[] = ['strada', 'sport', 'corsa'];
/** The listening clips were made in this one. */
const DEFAULT_MODE: DriveMode = 'corsa';

/** Flap openings: front L, front R, rear L, rear R. A closed flap makes downforce; opening one stalls its side. */
export const ALA = {
  closed: { label: 'Closed, downforce', openings: [0, 0, 0, 0] },
  open: { label: 'Open, top speed', openings: [1, 1, 1, 1] },
  left: { label: 'Left turn', openings: [0, 0, 0, 1] },
  right: { label: 'Right turn', openings: [0, 0, 1, 0] },
} as const;
export type AlaState = keyof typeof ALA;
export type PanelName = 'finish' | 'views' | 'body' | 'inspect' | 'sound' | 'picture' | 'keys' | 'about';

const FLAPS = ['alaFrontL', 'alaFrontR', 'alaRearL', 'alaRearR'] as const;

/** What is inside is mostly there sooner than this. Only later the page says that it is on its way. */
const SAYS_WAIT_S = 0.4;
const PREPARING = 'Getting the inside of the engine ready.';
/** The casings turn to glass, and back. */
const INSIDE_S = 0.7;
/** What a gear change needs first. */
const NEEDS_LIFT = 'Gears work on the lift. Raise the car: "Lift" in Body, or key U.';
/** The low beams come up and die away. */
const BEAM_ON_S = 0.35;
const BEAM_OFF_S = 0.5;
/** The cover stays up this long after the button under it was pressed from the panel. */
const COVER_LINGERS_S = 2.2;
/** How long a press of the pedal with the engine off shows how to start it. */
const HINT_S = 3;
/** How long the page shows a sentence of its own. */
const SAYS_S = 4;
/** Where a card cannot trace rays through the car. */
export const NOT_HERE = 'not available on this graphics card';
/** How long the way back is shown after the page was hidden. */
const WAY_BACK_S = 3.5;
const AUTO_HIDE = 'svj.autoHide';
const TELEMETRY = 'svj.telemetry';

/** Remembered between visits. A browser that blocks storage refuses even to be asked. */
const remembered = {
  get autoHide(): boolean { try { return localStorage.getItem(AUTO_HIDE) !== 'off'; } catch { return true; } },
  set autoHide(on: boolean) { try { localStorage.setItem(AUTO_HIDE, on ? 'on' : 'off'); } catch { /* for this visit only */ } },
  get telemetry(): string | null { try { return localStorage.getItem(TELEMETRY); } catch { return null; } },
  set telemetry(how: string) { try { localStorage.setItem(TELEMETRY, how); } catch { /* for this visit only */ } },
};

/** What is pressed, not opened. Every click on one of them counts. */
const KEYS_OF_CAR = ['button', 'cover', 'paddleDown', 'paddleUp', 'reverse'] as const satisfies readonly TargetName[];
/** Whether what lies under the cursor was aimed at: neither on a way the page chose nor in the entrance, which is the only one besides
 *  the change to winter and back to set the lamps of the hall. A hand on the camera has aimed. */
export const isAimed = (camera: { gliding: boolean }, hall: unknown, winterMoves: boolean): boolean => !camera.gliding && (hall === undefined || winterMoves);
export const isKeyOfCar = (target: TargetName | null): boolean => KEYS_OF_CAR.some((name) => name === target);

export class Controls {
  readonly openings: Openings;
  readonly driver: Driver;
  readonly director: Director;
  readonly lift: Lift;
  private readonly gears: Gears;
  private lastGear = 0;
  ala: AlaState = 'closed';
  /** Only the mechanics are wanted. The body may still be on its way. */
  bodyOff = false;
  /** The bare carbon tub stays when the body goes. */
  tub = true;
  /** The casings of engine and gearbox are to be of glass; only without the body. */
  inside = false;
  /** The page has given up: no gesture starts the sound again. */
  ended = false;
  /** What the page has to say, without alarm. */
  said: string | null = null;
  private saysFor = 0;
  headlights = false;
  readonly attention = new Attention<TargetName>();
  /** The shift in slow motion. The page is out of the way while it runs. */
  readonly shift = new ShiftShow();
  private readonly slowShifts = new SlowShifts();
  /** The tub went for the sake of a view of the mechanics, and comes back with the body. */
  private tubLent = false;
  /** The pedal was pressed with the engine off. */
  hint = false;
  /** A click on the car whose answer is still on its way. */
  asking: { x: number; y: number } | null = null;
  visible = true;
  /** Hide the page while the camera travels. */
  autoHide = remembered.autoHide;
  /** The hand has turned the camera and is still on it. Set by the pointer. */
  turning = false;
  /** The page is hidden and shows how to get it back. */
  wayBack = false;
  private wayBackLeft = 0;
  private readonly quiet = new Quiet();
  panel: PanelName | null = null;
  /** The page has room for a panel or a fact card, not for both, nor for them and all instruments. Set by the page. */
  crowded = false;
  soundFailed = false;
  /** The panel "V12 Telemetry", and whether it is folded to one line. Captures never show it. */
  telemetry = remembered.telemetry === 'open' || remembered.telemetry === 'folded';
  telemetryFolded = remembered.telemetry === 'folded';
  /** Hotspot whose card is open. */
  fact: FactKey | null = null;

  /** Set by the pointer and key bindings. */
  releasePointers = () => {};
  releaseKeys = () => {};
  refreshHover = () => {};
  /** Set by the page where the browser has it. */
  toggleFullscreen = () => {};

  private readonly listeners: (() => void)[] = [];
  private readonly reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
  /** The frame on screen. */
  picture: Pick<FrameInput, 'camera' | 'pose' | 'view'> | null = null;
  /** Start and stop requests the audio thread has not seen yet, because it is not running. */
  private waitingToStart = false;
  private waking = false;
  openingsMoving = false;
  private press: { t: number; pressed: boolean; closeCover: boolean } | null = null;
  private lastState = -1;
  private readonly cabinLight = new CabinLight();
  private readonly paintChange: PaintChange;
  private readonly lightChange: LightChange;
  private readonly winterChange: WinterChange;
  private hintLeft = 0;
  private outlined: TargetName | null = null;

  constructor(readonly app: App) {
    this.openings = new Openings(app.shared);
    this.driver = new Driver(app.shared);
    this.lift = new Lift(app.shared);
    this.gears = new Gears(app.shared);
    this.paintChange = new PaintChange(app.view, (patch) => app.setView(patch));
    this.lightChange = new LightChange(app.view, (patch) => app.setView(patch));
    this.winterChange = new WinterChange(app.view, (patch) => app.setView(patch), (progress) => app.prepareWinter((share) => {
      progress(share);
      this.changed();
    }), () => (this.picture ? landing(this.picture.camera, app.canvas.width / app.canvas.height) : [0, 0]));
    app.shared.setControl('drive_mode', DRIVE_MODES.indexOf(DEFAULT_MODE));
    this.director = new Director(app.camera, app.canvas, this.openings, this.reducedMotion, () => this.changed());
    app.onFrame((dt) => this.update(dt));
    app.onFrameReady((frame) => { this.picture = frame; });
    addEventListener('resize', () => this.director.resized());
  }

  onChange(listener: () => void): void { this.listeners.push(listener); }
  changed(): void { for (const listener of this.listeners) listener(); }

  // ---------------------------------------------------------------- engine and sound

  /** Off, or asked to stop. */
  get engineOn(): boolean {
    if (!this.app.audio.started) return this.waitingToStart;
    const state = this.app.shared.snapshot('engine_state');
    return state === ENGINE.cranking || state === ENGINE.running;
  }

  /** The engine lives in the audio thread, which a browser only allows after a user gesture. */
  wakeSound(): void {
    if (this.ended || this.waking || this.app.audio.started || !navigator.userActivation.isActive) return;
    this.waking = true;
    this.app.audio.start().then(
      () => { this.waitingToStart = false; this.soundFailed = false; },
      (error: unknown) => { console.error(error); this.soundFailed = true; },
    ).finally(() => { this.waking = false; this.changed(); });
  }

  /** Lift the cover, press the button. */
  ignition(): void {
    if (this.press) return;
    const closed = !this.openings.isOpen('cover');
    this.openings.set('cover', 1);
    this.press = { t: 0, pressed: false, closeCover: closed };
    this.changed();
  }

  private advancePress(dt: number): void {
    const { press, openings } = this;
    if (!press) return;
    press.t += dt;
    if (!press.pressed && openings.value('cover') > 0.85) {
      press.pressed = true;
      press.t = 0;
      openings.set('button', 1);
      if (!this.app.audio.started) this.waitingToStart = !this.waitingToStart;
      this.app.shared.bumpControl('start_stop_count');
      this.changed();
    }
    if (press.pressed && press.t > 0.22) openings.set('button', 0);
    if (press.pressed && press.t > (press.closeCover ? COVER_LINGERS_S : 0.3)) {
      if (press.closeCover) openings.set('cover', 0);
      this.press = null;
      this.changed();
    }
  }

  get driveMode(): DriveMode { return DRIVE_MODES[this.app.shared.getControl('drive_mode')]; }
  setDriveMode(mode: DriveMode): void {
    this.app.shared.setControl('drive_mode', DRIVE_MODES.indexOf(mode));
    this.changed();
  }

  /** 0 in neutral, -1 in reverse. */
  get gear(): number { return this.app.audio.started ? this.gears.gear : 0; }

  /** The car stands in a hall, so the wheels have to hang free for any gear. Says what is missing. */
  private canShift(): boolean {
    const missing = !this.lift.up ? NEEDS_LIFT : !this.lift.free ? 'The car is still on its way up.' : !this.engineOn ? 'Start the engine first.'
      : this.app.shared.snapshot('engine_state') !== ENGINE.running ? 'The engine is still starting.' : null;
    if (missing) this.say(missing);
    return missing === null;
  }

  /** Up or down by one, between reverse and the seventh. */
  changeGear(by: 1 | -1): void { if (this.canShift()) this.gears.shift(by); }

  /** The paddles and the key R on the console, as the car has them. */
  private useLever(lever: 'paddleDown' | 'paddleUp' | 'reverse'): void {
    if (!this.canShift()) return;
    const words = lever === 'reverse' ? this.gears.pressReverse() : this.gears.pull(lever === 'paddleUp' ? 1 : -1);
    if (words) this.say(words);
  }

  private updateGears(dt: number): void {
    // On the way down the lift takes the gear out by itself.
    if (!this.lift.free || !this.engineOn) this.gears.forget();
    const words = this.gears.update(dt);
    if (words) this.say(words);
    const { gear } = this;
    if (gear !== this.lastGear) {
      this.lastGear = gear;
      this.changed();
    }
  }

  /** The car goes up on the lift, and its wheels hang free. */
  setLift(on: boolean): void {
    this.lift.up = on;
    if (on) this.setAirflow(false);
    this.changed();
  }

  setTelemetry(on: boolean, folded = false): void {
    this.telemetry = on;
    this.telemetryFolded = folded;
    remembered.telemetry = !on ? 'off' : folded ? 'folded' : 'open';
    this.changed();
  }

  // ---------------------------------------------------------------- car and view

  toggle(name: 'doorL' | 'doorR' | 'hood' | 'deck' | 'cover'): void {
    this.openings.toggle(name);
    this.changed();
  }

  toggleDoors(): void {
    const open = this.openings.isOpen('doorL') && this.openings.isOpen('doorR') ? 0 : 1;
    this.openings.set('doorL', open);
    this.openings.set('doorR', open);
    this.changed();
  }

  setAla(state: AlaState): void {
    this.ala = state;
    FLAPS.forEach((flap, i) => this.openings.set(flap, ALA[state].openings[i]));
    this.changed();
  }

  setPaint(paint: PaintPreset): void {
    this.paintChange.start(paint);
    this.changed();
  }

  setLight(light: LightName): void {
    this.lightChange.start(light);
    this.changed();
  }

  /** On, or wanted. */
  get winter(): boolean { return this.winterChange.on; }
  /** How far it is made ready, 0 .. 1, while somebody waits for that. */
  get winterMaking(): number | null { return this.winterChange.on ? this.winterChange.making : null; }
  /** `opens`: the page was opened in it, and it comes without the long way. */
  setWinter(on: boolean, opens = false): void {
    this.winterChange.want(on, opens).catch((error: unknown) => {
      console.error(error);
      this.say('Winter could not be prepared.');
    }).finally(() => this.changed());
    this.changed();
  }

  /** The new renderer has to make it anew, if somebody asks. */
  forgetWinter(): void { this.winterChange.forget(); }

  say(words: string, seconds = SAYS_S): void {
    this.said = words;
    this.saysFor = seconds;
    this.changed();
  }

  /** Somebody waits for what is inside: neither body nor casings give way before it is there. */
  get awaitsInside(): boolean { return this.inside && !this.app.inside.ready; }
  private waited = 0;

  private awaitInside(dt: number): void {
    const before = this.waited;
    this.waited = this.awaitsInside ? before + dt : 0;
    if (before < SAYS_WAIT_S && this.waited >= SAYS_WAIT_S) this.say(PREPARING, Infinity);
    if (before > 0 && this.waited === 0) {
      if (this.said === PREPARING) this.said = null;
      this.changed();
    }
  }

  /** Glass casings, for which the body has to go. What turns in there is slowed down, or nobody could follow it. */
  setInside(on: boolean): void {
    if (on && !this.app.seesInside) {
      this.say(`See inside is ${NOT_HERE}.`);
      return;
    }
    if (on) {
      this.app.inside.load().catch((error: unknown) => {
        console.error(error);
        this.setInside(false);
        this.say('The inside of the engine could not be prepared.');
      });
    }
    if (on && !this.bodyOff) this.setBodyOff(true);
    this.inside = on;
    this.app.slowMotion.on = this.inside;
    this.dropFactOutside();
    this.changed();
  }

  /** Only with glass casings, and while the engine leaves the gearbox alone. */
  get canShowShift(): boolean {
    const { seesInside, view, shared } = this.app;
    return seesInside && this.inside && view.body?.inside === 1 && shared.snapshot('gear') === 0 && [0, 1, 2, 3].every((rod) => shared.snapshot('shift_rods', rod) === 0);
  }

  showShift(): void {
    if (this.shift.on || !this.canShowShift) return;
    this.shift.start();
    this.director.visit(SHIFT_VIEW);
    this.changed();
  }

  /** From a link. `shift`: shows the shift, too, as soon as there is glass to see it through. */
  lookInside(shift: boolean): void {
    this.setInside(true);
    this.shiftAsked = shift;
  }
  private shiftAsked = false;

  /** The gearbox shows what the engine does with it again, at once. `home`: the camera goes back, too. */
  endShift(home: boolean): void {
    if (!this.shift.on) return;
    if (home && !this.shift.leaving) this.director.goBack();
    this.shift.stop();
    this.app.slowMotion.shift = null;
    this.app.setView({ highlightParts: [] });
    this.changed();
  }

  /** With slow motion on, the shifts of the car on the lift are slowed down as well. */
  private slowDownShifts(dt: number): void {
    const { slowMotion } = this.app;
    const { gear } = this;
    if (slowMotion.on && this.lift.way > 0) slowMotion.shift = this.slowShifts.update(dt, gear);
    else {
      this.slowShifts.skip(gear);
      slowMotion.shift = null;
    }
  }

  /** Where the lens of the shown shift is held. */
  get shiftLens(): Held | null {
    if (!this.shift.on) return null;
    const [x, y, z] = SHIFT_LENS.position;
    return { ...SHIFT_LENS, position: [x, y + this.lift.raised, z] };
  }

  private advanceShift(dt: number): void {
    const { shift } = this;
    if (this.shiftAsked && (this.canShowShift || !this.inside || this.turning)) {
      this.shiftAsked = false;
      if (this.inside && !this.turning) this.showShift();
    }
    if (!shift.on) return this.slowDownShifts(dt);
    if (!this.canShowShift) {
      this.endShift(true);
      return;
    }
    const { leaving } = shift;
    shift.update(dt);
    if (shift.leaving && !leaving) this.director.goBack();
    this.app.slowMotion.shift = shift.shown;
    const parts = shift.told ? outlined(shift.told) : [];
    if (parts.length !== this.app.view.highlightParts.length) this.app.setView({ highlightParts: parts });
    if (!shift.on) this.changed();
  }

  /** Somebody is about to look inside. If it does not come, that is told when they do. */
  expectInside(): void {
    if (this.app.seesInside) this.app.inside.load().catch(() => {});
  }

  setSlowMotion(on: boolean): void {
    this.app.slowMotion.on = on;
    this.changed();
  }

  /** From here on the body leaves, or comes back, from wherever it is. Nobody can sit in a cabin that is not there. */
  setBodyOff(on: boolean): void {
    this.bodyOff = on;
    if (on) this.setAirflow(false);
    if (on) {
      if (this.director.seated) this.director.leave();
      this.attention.drop();
    } else {
      this.setInside(false);
      this.director.makeRoom();
    }
    this.changed();
  }

  /** Air flows over a body: without one there is nothing to show. */
  setAirflow(on: boolean): void {
    if (on && this.bodyMissing) this.say('Airflow needs the body on the car.');
    else if (on && this.lift.way > 0) this.say('Airflow needs the car on the floor.');
    else if (on !== this.app.view.airflow) this.app.setView({ airflow: on });
    this.changed();
  }

  /** The driver's seat, with the car around it. */
  sit(): void {
    if (this.bodyOff) this.setBodyOff(false);
    this.director.show('seat');
  }

  setTub(tub: boolean): void {
    this.tub = tub;
    this.tubLent = false;
    this.changed();
  }

  /** Engine or gearbox alone: body and tub go out of the way, and the camera comes. */
  showUnit(name: UnitName): void {
    this.setBodyOff(true);
    if (this.tub) [this.tub, this.tubLent] = [false, true];
    this.fact = null;
    this.director.showUnit(name);
    this.changed();
  }

  /** Some of the body is missing: no button on it, no seat. */
  get bodyMissing(): boolean { return this.bodyOff || this.app.view.body !== undefined; }

  private moveBody(dt: number): void {
    const { body } = this.app.view;
    const goal = this.bodyOff ? 1 : 0;
    const gone = body?.gone ?? 0;
    if (gone === 0 && this.awaitsInside) return;
    // Around somebody who is still getting out nothing flies off: panels would pass right through the eye.
    if (gone === 0 && goal === 1 && !this.director.inOrbit) return;
    // The casings close before the body comes back.
    if (body && gone === 1) {
      const tubGoal = this.tub ? 0 : 1;
      const tubGone = body.tubGone ?? (body.tub ? 0 : 1);
      if (tubGone !== tubGoal) {
        const by = dt / (this.reducedMotion.matches ? 0.2 : TUB_S);
        const left = tubGoal > tubGone ? Math.min(1, tubGone + by) : Math.max(0, tubGone - by);
        this.app.setView({ body: { ...body, tub: this.tub, tubGone: left } });
        return;
      }
      const step = dt / (this.reducedMotion.matches ? 0.2 : INSIDE_S);
      const inside = this.inside && !this.awaitsInside ? Math.min(1, body.inside + step) : Math.max(0, body.inside - step);
      if (inside !== body.inside) this.app.setView({ body: { ...body, inside } });
      if (inside > 0) return;
    }
    if (gone === goal) return;
    const way = this.reducedMotion.matches ? 'dissolve' : body?.way ?? 'apart';
    const step = dt / DEPARTURE_S[way];
    const next = goal > gone ? Math.min(1, gone + step) : Math.max(0, gone - step);
    this.app.setView({ body: next > 0 ? { way, gone: next, tub: this.tub, inside: 0 } : undefined });
    if (next === 0 && this.tubLent) [this.tub, this.tubLent] = [true, false];
    if (next === goal) { this.refreshHover(); this.changed(); }
  }

  setHeadlights(on: boolean): void {
    this.headlights = on;
    this.changed();
  }

  setInspect(on: boolean): void {
    this.app.inspect = on;
    this.dropFactOutside();
    this.changed();
  }

  /** Facts exist only in these two modes. */
  get factsShown(): boolean { return this.visible && (this.app.inspect || this.inside); }
  private dropFactOutside(): void { if (!this.app.inspect && !this.inside) this.fact = null; }

  openFact(key: FactKey | null): void {
    this.fact = key;
    if (key && this.crowded) this.panel = null;
    this.changed();
  }

  /** Fly to a fact and uncover it. */
  visitFact(key: FactKey): void {
    const { view, needs, parts } = FACTS[key];
    if (needs === 'mechanics') this.setBodyOff(true);
    else if (needs === 'inside') {
      // Without glass casings they are at least to be seen from outside.
      this.setBodyOff(true);
      this.setInside(true);
    }
    else if (LEAVES.has(parts[0])) this.setBodyOff(false);
    if (needs === 'deck') this.openings.set('deck', 1);
    if (needs === 'doorL') this.openings.set('doorL', 1);
    this.director.flyTo(view);
    this.openFact(key);
  }

  togglePanel(name: PanelName): void {
    this.panel = this.panel === name ? null : name;
    if (this.panel && this.crowded) this.fact = null;
    this.changed();
  }

  /** The seat needs start button and throttle, so where a panel hides them it goes. */
  sitDown(side: 'seat' | 'passenger'): void {
    if (this.crowded) this.panel = null;
    if (side === 'seat') this.sit();
    else this.director.show(side);
  }

  /** A finger tapped beside an open panel or card. Whether there was one: then the tap has done its work. */
  dismiss(): boolean {
    if (!this.panel && !this.fact) return false;
    this.panel = this.fact = null;
    this.changed();
    return true;
  }

  /** One step back: card, panel, cabin. */
  escape(): void {
    if (this.shift.on) this.endShift(true);
    else if (!this.visible) this.setVisible(true);
    else if (this.fact) this.openFact(null);
    else if (this.panel) this.togglePanel(this.panel);
    else if (this.director.seated) this.director.leave();
  }

  /** Release every held key, button and finger now. */
  letGo(): void {
    this.releaseKeys();
    this.releasePointers();
    this.driver.releaseAll();
    this.changed();
  }

  setAutoHide(on: boolean): void {
    this.autoHide = on;
    remembered.autoHide = on;
    this.changed();
  }

  /** Out of the way while the camera travels. */
  get travelling(): boolean { return this.quiet.on; }

  showWayBack(): void {
    this.wayBackLeft = this.visible ? 0 : WAY_BACK_S;
    this.wayBack = !this.visible;
    this.changed();
  }

  setVisible(visible: boolean): void {
    if (visible === this.visible) return;
    this.visible = visible;
    this.showWayBack();
    if (!visible) {
      this.letGo();
      this.attention.drop();
    }
    this.changed();
  }

  // ---------------------------------------------------------------- the car under the cursor

  /** Outline what the visitor points at. */
  private outline(target: TargetName | null): void {
    if (target === this.outlined) return;
    this.outlined = target;
    this.app.setView({ highlightParts: target ? outlineOf(target, this.picture?.camera.eye[2] ?? 0) : [] });
  }

  private isMoving(target: TargetName): boolean {
    const { openings } = this;
    if (target === 'paddleDown' || target === 'paddleUp' || target === 'reverse') return false;
    return target === 'ala' ? FLAPS.some((flap) => openings.isMoving(flap)) : openings.isMoving(target satisfies OpeningName);
  }

  setAsking(at: { x: number; y: number } | null): void {
    this.asking = at;
    this.changed();
  }

  /** Whether a click on the part itself does what its button does. From outside doors, lids and wing do; from a seat they keep their
   *  buttons. The start button, its cover, the shift paddles and the key R do from as near as one could reach them. */
  answers(target: TargetName | null): target is TargetName {
    if (!target || this.bodyMissing || !this.visible || !this.picture) return false;
    const key = KEYS_OF_CAR.find((name) => name === target);
    // The engine cover is gone when it is open, and a click into the engine means what lies there: only its button closes it.
    if (!key) return this.director.inOrbit && !(target === 'deck' && this.openings.isOpen('deck'));
    const [x, y, z] = this.picture.camera.eye;
    return Math.hypot(...[x, y - this.lift.raised, z].map((v, i) => v - SPOTS[key].at[i])) < SPOTS[key].within!;
  }

  /** Whether a click that begins now may move a part. */
  get calm(): boolean { return isAimed(this.app.camera, this.picture?.view.hall, this.winterChange.moving); }

  /** The button on a part. */
  activate(target: TargetName): void {
    if (this.bodyMissing) return;
    this.attention.press(target);
    switch (target) {
      case 'doorL': case 'doorR': case 'hood': case 'deck': case 'cover': this.toggle(target); break;
      case 'ala': this.setAla(this.ala === 'closed' ? 'open' : 'closed'); break;
      case 'button': this.ignition(); break;
      case 'paddleDown': case 'paddleUp': case 'reverse': this.useLever(target); break;
    }
  }

  // ---------------------------------------------------------------- every frame

  private updateHint(dt: number): boolean {
    if (this.engineOn) this.hintLeft = 0;
    else if (this.driver.throttle > 0.2) this.hintLeft = HINT_S;
    else this.hintLeft -= dt;
    const before = this.hint;
    this.hint = this.hintLeft > 0;
    return this.hint !== before;
  }

  private update(dt: number): void {
    const { shared, view } = this.app;
    this.advancePress(dt);
    this.driver.update(dt, this.app.brakes.grip, this.lift.braked, this.app.cooling.power);
    this.paintChange.update(dt, this.reducedMotion.matches);
    this.lightChange.update(dt, this.reducedMotion.matches);
    this.winterChange.update(dt, this.reducedMotion.matches);
    const moving = this.openings.update(dt);
    // The car moved under a still cursor.
    if (this.openingsMoving && !moving) this.refreshHover();
    this.openingsMoving = moving;
    this.updateGears(dt);
    this.advanceShift(dt);
    if (this.lift.update(dt, this.reducedMotion.matches)) {
      this.director.setRaised(this.lift.raised);
      if (this.lift.way === 0 || this.lift.way === 1) { this.refreshHover(); this.changed(); }
    }
    this.director.update(dt);
    const { attention } = this;
    const other = attention.update(dt, (target) => this.isMoving(target));
    if (this.picture && this.quiet.update(dt, this.picture.camera, this.turning, this.autoHide)) {
      // The car stands differently under the cursor now.
      if (!this.quiet.on) this.refreshHover();
      this.changed();
    }
    if (this.wayBack && (this.wayBackLeft -= dt) <= 0) {
      this.wayBack = false;
      this.changed();
    }
    if (this.said !== null && (this.saysFor -= dt) <= 0) {
      this.said = null;
      this.changed();
    }
    this.outline(this.quiet.on || !this.visible || this.bodyMissing ? null : attention.direct ?? (this.openingsMoving ? null : attention.target));
    // The light changes without anything moving; naming the view changed keeps the picture live meanwhile.
    if (this.cabinLight.update(dt, [this.openings.value('doorL'), this.openings.value('doorR')])) {
      shared.setControl('cabin_light', this.cabinLight.level);
      this.app.setView({});
    }
    if (this.updateHint(dt) || other) this.changed();
    if (this.picture) {
      const inside = this.director.cabinSound(this.picture.camera.eye, dt);
      if (shared.getControl('in_cabin') !== inside) shared.setControl('in_cabin', inside);
    }
    this.awaitInside(dt);
    this.moveBody(dt);
    const beam = this.headlights ? Math.min(1, view.headlights + dt / BEAM_ON_S) : Math.max(0, view.headlights - dt / BEAM_OFF_S);
    if (beam !== view.headlights) this.app.setView({ headlights: beam });
    const state = shared.snapshot('engine_state');
    if (state !== this.lastState) {
      if (state === ENGINE.running) this.headlights = true;
      this.lastState = state;
      this.changed();
    }
  }
}

const registry = new WeakMap<App, Controls>();

/** The one set of controls of an app, shared by the pointer, the keys and the panels. */
export function controlsOf(app: App): Controls {
  let controls = registry.get(app);
  if (!controls) registry.set(app, (controls = new Controls(app)));
  return controls;
}
