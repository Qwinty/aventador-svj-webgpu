// The drawing of the panel: three canvases one on the other. `ground` has frames and words and is touched only where a word changes, `glow`
// keeps the pressures of the last turns and lets them fade like the screen of an old scope, `live` is drawn anew in every picture.
// Nothing here is allocated per picture.
import { REDLINE_RPM } from '../generated/abi';
import { latch } from '../ui/dom';
import { CYCLE, FIRING_ORDER, type EngineWatch } from './engine';
import { layoutOf, type Cell, type Layout } from './layout';
import { columnsOf, firingHz, levelAt, markAt, MARKS, placeOf, SWEEP, SWEEP_S, type Scope } from './signal';
import type { TapeReader } from './tape';

const INK = '#edece8';
const DIM = '#a9a8a3';
const FAINT = '#ffffff2e';
/** Verde Ermes, light enough for a thin line on black. */
const GREEN = '#4bd18d';
/** The red of the page's own rev counter. */
const RED = '#ff5546';

/** The crank strip begins this far before cylinder 1 fires, so that its peak is not cut in two. */
const BEFORE = CYCLE / 24;
/** Top of the strip, bar. Its scale is a square root: squeezed 25 and burnt 100 stand clearly apart, and idle is still to be seen. */
const TOP_BAR = 144;
const BARS = [25, 100];
/** Less than this is no pressure to speak of: as a line, and as single dots, which would only be a carpet. */
const NOTHING_BAR = [1.6, 4] as const;
/** States farther apart on the crank than this are not joined: nobody knows what was between them. */
const JOINED = CYCLE / 18;
/** How long a pressure glows, seconds. At full revs that is what 60 turns of the crank have shown of each curve. */
const GLOW_S = 0.42;
/** How long the light under a cylinder's number stays after its fire. */
const FIRE_S = 0.05;
/** The crank as a line up to here, then only as the way it went since the last picture; at 3,600 rpm that is all of it. */
const LINE_RPM = [1500, 3000] as const;

/** Range of the spectrum, dB, and the quietest that counts as its top. */
const RANGE_DB = 60;
const QUIET_DB = -72;

/** Room for the name of an order. */
const MARK = { width: 24, height: 12 };
const DIGITS = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
const TORQUE = [-200, 800] as const;
const ROLL_DEG = 1.5;
/** Numbers beside their bars change this often: faster nobody could read them. */
const NUMBERS_S = 0.1;

const clamp = (v: number, low = 0, high = 1) => Math.min(high, Math.max(low, v));

/** What the panel shows beside the plots. */
export interface Reading {
  rpm: number; pedal: number; throttle: number; valve: number; torque: number;
  /** Degrees. */
  roll: number;
  /** -1 .. 7. */
  gear: number;
  mode: string;
  /** Strength of the last bang, 0 .. 1. */
  pop: number;
  /** Share of its time that the audio thread computes. */
  load: number;
  rate: number;
}

type Pen = CanvasRenderingContext2D;

const GLYPHS = '0123456789.,−+';
const [POINT, COMMA, MINUS, PLUS] = [10, 11, 12, 13];
/** The digits of one size and colour, drawn once. Text on a canvas of the page makes the browser finish all styles of the page first, which
 * costs more than the whole panel: while it runs, writing is copying. */
interface Strip { picture: ImageBitmap; cell: number; height: number; base: number; wide: number; comma: number }

/** Pieces of one colour, collected over the states of a picture: x0, y0, x1, y1, or x, y. */
const pieces = (color: string, size: number) => ({ color, data: new Float32Array(128 * 12 * size), n: 0 });

export class Painter {
  layout: Layout = layoutOf({ width: 0, height: 0 }, true);
  private readonly pens: { ground: Pen; glow: Pen; live: Pen };
  private columns: Float32Array = new Float32Array(0);
  /** Where each cylinder was in the last state, for the line to the next one. */
  private readonly before = new Float32Array(12);
  private lastTheta = -1;
  private readonly fires = new Float32Array(12);
  private range = 1 / 64;
  private topDb = QUIET_DB;
  private sinceNumbers = Infinity;
  private faded = 0;
  private ratio = 1;
  private readonly strips = new Map<string, Strip>();
  /** The names of the orders. */
  private marks: ImageBitmap[] = [];
  private readonly fired = { lines: pieces(GREEN, 4), dots: pieces(GREEN, 2) };
  private readonly squeezed = { lines: pieces('#b9b8b3', 4), dots: pieces('#b9b8b38c', 2) };
  /** How long the last picture took, seconds: scope and spectrum come in every other one. */
  private beforeTurn = 0;
  /** Where the sweep began that is to be seen. */
  private shown = -1;
  private isOdd = false;
  /** Writers of all words that change; made anew with the layout. */
  private words: ReturnType<typeof this.wordsFor> | null = null;

  constructor(readonly canvases: { ground: HTMLCanvasElement; glow: HTMLCanvasElement; live: HTMLCanvasElement }) {
    const pen = (canvas: HTMLCanvasElement) => canvas.getContext('2d')!;
    this.pens = { ground: pen(canvases.ground), glow: pen(canvases.glow), live: pen(canvases.live) };
  }

  resize(layout: Layout, ratio: number, rate: number): void {
    this.layout = layout;
    this.ratio = ratio;
    this.strips.clear();
    for (const canvas of Object.values(this.canvases)) {
      canvas.width = Math.round(layout.width * ratio);
      canvas.height = Math.round(layout.height * ratio);
    }
    for (const pen of Object.values(this.pens)) pen.setTransform(ratio, 0, 0, ratio, 0, 0);
    this.columns = columnsOf(Math.max(2, Math.round(layout.spectrum.w)), rate);
    this.lastTheta = -1;
    this.sinceNumbers = Infinity;
    this.isOdd = false;
    this.shown = -1;
    this.frames();
    this.words = this.wordsFor(layout);
    this.marks = MARKS.map(({ label }) => this.mark(label));
  }

  // ---------------------------------------------------------------- words

  private font(pen: Pen | OffscreenCanvasRenderingContext2D, size: number, weight = 400): void {
    pen.font = `${weight} ${size}px Saira, sans-serif`;
    // Wide figures, as in the page's own instruments.
    pen.fontStretch = 'semi-expanded';
  }

  /** What never changes. */
  private frames(): void {
    const { ground: pen } = this.pens;
    const { layout: l } = this;
    pen.clearRect(0, 0, l.width, l.height);
    if (l.folded) return;
    pen.textAlign = 'left';
    pen.fillStyle = DIM;
    this.font(pen, 10);
    if (l.title !== null) {
      pen.font = '9px Michroma, sans-serif';
      pen.fillText('V12 TELEMETRY', l.crank.x, l.title);
      this.font(pen, 10);
      pen.textAlign = 'right';
      pen.fillText('AUDIO THREAD', l.width - 74, l.title);
      pen.textAlign = 'left';
      pen.fillText('CRANK, 720°', l.crank.x, l.crank.y - 7);
    }
    pen.fillText(l.scope.w < 150 ? 'OUTPUT' : `OUTPUT, ${SWEEP_S * 1000} ms`, l.scope.x, l.scope.y - 6);
    if (l.wideCells) pen.fillText('SPECTRUM', l.spectrum.x, l.spectrum.y - 6);
    for (const cell of l.cells) {
      pen.fillText(cell.name, cell.x, cell.y + (l.wideCells ? 10 : 7));
      this.line(FAINT, cell.x, this.barAt(cell) + 0.5, cell.x + cell.w, this.barAt(cell) + 0.5);
    }
    // Zero of what goes both ways.
    const [, , torque, roll] = l.cells;
    for (const [cell, at] of [[torque, -TORQUE[0] / (TORQUE[1] - TORQUE[0])], [roll, 0.5]] as const) {
      const x = Math.round(cell.x + cell.w * at) + 0.5;
      this.line(DIM, x, this.barAt(cell) - 2, x, this.barAt(cell) + 3);
    }

    const { crank, scope, spectrum } = l;
    for (const bar of BARS) this.line('#ffffff14', crank.x, this.barsAt(bar), crank.x + crank.w, this.barsAt(bar));
    this.line(FAINT, crank.x, crank.y + crank.h + 0.5, crank.x + crank.w, crank.y + crank.h + 0.5);
    this.line('#ffffff14', scope.x, scope.y + scope.h / 2, scope.x + scope.w, scope.y + scope.h / 2);
    this.line(FAINT, spectrum.x, spectrum.y + spectrum.h + 0.5, spectrum.x + spectrum.w, spectrum.y + spectrum.h + 0.5);
    this.font(pen, 9);
    pen.fillStyle = DIM;
    pen.textAlign = 'right';
    for (const bar of BARS) pen.fillText(bar === 100 ? '100 bar' : `${bar}`, crank.x + crank.w, this.barsAt(bar) - 2);
    pen.textAlign = 'center';
    for (const [slot, cylinder] of FIRING_ORDER.entries()) pen.fillText(`${cylinder}`, crank.x + ((slot + 0.5) * crank.w) / 12, crank.y + crank.h + 14);
    for (const [hz, text] of [[100, '100'], [1000, '1k'], [10_000, '10k']] as const) {
      const x = Math.round(spectrum.x + placeOf(hz) * spectrum.w) + 0.5;
      this.line('#ffffff14', x, spectrum.y, x, spectrum.y + spectrum.h);
      pen.fillText(text, x, spectrum.y + spectrum.h + 11);
    }
  }

  private line(color: string, x0: number, y0: number, x1: number, y1: number): void {
    const { ground: pen } = this.pens;
    pen.strokeStyle = color;
    pen.lineWidth = 1;
    pen.beginPath();
    pen.moveTo(x0, y0);
    pen.lineTo(x1, y1);
    pen.stroke();
  }

  private barAt(cell: Cell): number { return cell.y + (this.layout.wideCells ? 15 : 22); }
  private barsAt(bar: number): number { return this.layout.crank.y + this.layout.crank.h * (1 - Math.sqrt(Math.min(bar, TOP_BAR) / TOP_BAR)); }

  private strip(size: number, weight: number, color: string): Strip {
    const key = `${size} ${weight} ${color}`;
    const known = this.strips.get(key);
    if (known) return known;
    const canvas = new OffscreenCanvas(1, 1);
    const pen = canvas.getContext('2d')!;
    this.font(pen, size, weight);
    const [wide, comma] = [pen.measureText('0').width, pen.measureText(',').width];
    const { ratio } = this;
    const [cell, height, base] = [Math.ceil((wide + 2) * ratio), Math.ceil(size * 1.15 * ratio), Math.round(size * 0.86 * ratio)];
    canvas.width = cell * GLYPHS.length;
    canvas.height = height;
    pen.scale(ratio, ratio);
    this.font(pen, size, weight);
    pen.textAlign = 'center';
    pen.fillStyle = color;
    for (let i = 0; i < GLYPHS.length; i++) pen.fillText(GLYPHS[i], ((i + 0.5) * cell) / ratio, base / ratio);
    const strip = { picture: canvas.transferToImageBitmap(), cell, height, base, wide, comma };
    this.strips.set(key, strip);
    return strip;
  }

  private mark(label: string): ImageBitmap {
    const { ratio } = this;
    const canvas = new OffscreenCanvas(Math.ceil(MARK.width * ratio), Math.ceil(MARK.height * ratio));
    const pen = canvas.getContext('2d')!;
    pen.scale(canvas.width / MARK.width, canvas.height / MARK.height);
    this.font(pen, 9);
    pen.fillStyle = GREEN;
    pen.fillText(label, 0, 9);
    return canvas.transferToImageBitmap();
  }

  /** A number in cells of equal width, so that nothing shakes while it runs. `x`: its left end, or the right one. */
  private figure(size: number, x: number, y: number, room: number, { unit = '', decimals = 0, signed = false, left = false, color = INK, weight = 500 } = {}) {
    const { ground: pen } = this.pens;
    const { ratio } = this;
    let strip = this.strip(size, weight, color);
    const { wide, comma } = strip;
    this.font(pen, 10);
    const tail = unit ? pen.measureText(unit).width + 3 : 0;
    const top = y - size * 0.86;
    const glyph = (i: number, middle: number) => {
      const { picture, cell, height, base } = strip;
      pen.drawImage(picture, i * cell, 0, cell, height, Math.round(middle * ratio - cell / 2) / ratio, (Math.round(y * ratio) - base) / ratio, cell / ratio, height / ratio);
    };
    // Written only where it moves.
    const unitAt = latch((at: number) => {
      pen.clearRect(left ? x - 1 : x - tail, top, left ? room + 1 : tail + 1, size * 1.15);
      this.font(pen, 10);
      pen.fillStyle = DIM;
      pen.textAlign = 'right';
      pen.fillText(unit, at, y);
    });
    const write = latch((value: number) => {
      let rest = Math.abs(value);
      const places = Math.max(decimals + 1, rest < 10 ? 1 : Math.floor(Math.log10(rest) + 1e-9) + 1);
      let at = left ? x + places * wide + (places > 3 ? comma : 0) : x - tail;
      if (unit) unitAt(at + tail);
      const from = left ? x - 1 : x - room;
      pen.clearRect(from, top, at + 1 - from, size * 1.15);
      for (let i = 0; i < places; i++) {
        if (i > 0 && i === (decimals || 3)) {
          glyph(decimals ? POINT : COMMA, at - comma / 2);
          at -= comma;
        }
        glyph(rest % 10, at - wide / 2);
        at -= wide;
        rest = Math.floor(rest / 10);
      }
      if (value < 0) glyph(MINUS, at - wide / 2);
      else if (signed && value > 0) glyph(PLUS, at - wide / 2);
    });
    return {
      write,
      /** Another colour counts from the next number on. */
      ink: latch((to: string) => { strip = this.strip(size, weight, to); }),
    };
  }

  /** A lamp with its name. */
  private lamp({ x, y }: { x: number; y: number }, name: string, color: string) {
    const { ground: pen } = this.pens;
    const word = latch((lit: boolean) => {
      pen.clearRect(x + 10, y - 10, 93, 14);
      this.font(pen, 10, lit ? 600 : 400);
      pen.textAlign = 'left';
      pen.fillStyle = lit ? INK : DIM;
      pen.fillText(name, x + 13, y);
    });
    return latch((level: number) => {
      const lit = level > 0;
      word(lit);
      pen.clearRect(x - 1, y - 8, 9, 9);
      pen.beginPath();
      pen.arc(x + 3.5, y - 3.5, lit ? 3.5 : 3, 0, 2 * Math.PI);
      if (lit) {
        pen.globalAlpha = 0.4 + 0.6 * level;
        pen.fillStyle = color;
        pen.fill();
        pen.globalAlpha = 1;
      } else {
        pen.strokeStyle = '#ffffff5c';
        pen.lineWidth = 1;
        pen.stroke();
      }
    });
  }

  private text(x: number, y: number, size: number, room: number, color: string) {
    const { ground: pen } = this.pens;
    return latch((text: string) => {
      pen.clearRect(x - room, y - size, room + 1, size * 1.3);
      this.font(pen, size, 500);
      pen.textAlign = 'right';
      pen.fillStyle = color;
      pen.fillText(text, x, y);
    });
  }

  private wordsFor(l: Layout) {
    const none = () => {};
    const { revs, mode } = l;
    const cell = (i: number, unit: string, room: number, more: { decimals?: number; signed?: boolean } = {}) => {
      const c = l.cells[i];
      return this.figure(11, c.x + c.w, l.wideCells ? c.y + 10 : c.y + 19, Math.min(room, c.w + 10), { unit, ...more }).write;
    };
    const open = !l.folded;
    const isTall = l.title !== null;
    const { spectrum, crank, scope } = l;
    return {
      revs: this.figure(revs.size, revs.x, revs.y, revs.size * 4.4, { unit: 'rpm', left: true }),
      mode: this.text(mode.x - (open ? 26 : 0), mode.y, open ? 12 : 11, 56, INK),
      gear: open ? this.text(mode.x, mode.y, 12, 18, INK) : none,
      limiter: open ? this.lamp(l.lamps[0], 'LIMITER', RED) : none,
      pop: open ? this.lamp(l.lamps[1], 'OVERRUN POP', INK) : none,
      throttle: open ? cell(0, '%', 42) : none,
      valve: open ? cell(1, '%', 42) : none,
      torque: open ? cell(2, 'Nm', 66) : none,
      roll: open ? cell(3, '°', 54, { decimals: 2, signed: true }) : none,
      load: isTall ? this.figure(10, l.width - 40, l.title!, 32, { unit: '%', weight: 400, color: DIM }).write : none,
      burning: isTall ? this.figure(10, crank.x + crank.w, crank.y - 7, 100, { unit: 'of 12 burning' }).write : none,
      firing: open ? this.figure(10, spectrum.x + spectrum.w, spectrum.y - 6, 92, { unit: isTall ? 'Hz firing' : 'Hz' }).write : none,
      range: open ? this.figure(10, scope.x + scope.w, scope.y - 6, isTall ? 100 : 30, { decimals: 2, unit: isTall ? 'of full scale' : '' }).write : none,
    };
  }

  // ---------------------------------------------------------------- what the engine did since the last picture

  /** One state from the tape: the pressure of every cylinder at this place of the crank. */
  state(state: TapeReader, watch: EngineWatch): void {
    const { crank } = this.layout;
    const theta = state.value('crank_theta');
    let step = theta - this.lastTheta;
    if (step < 0) step += CYCLE;
    const joined = this.lastTheta >= 0 && step < JOINED && step > 0;
    const x = this.across(theta);
    // Over the end of the strip nothing is joined.
    const from = x - (step / CYCLE) * crank.w;
    for (let i = 0; i < 12; i++) {
      const bar = state.value('cylinder_pressure', i);
      const y = this.barsAt(bar);
      const last = this.before[i];
      this.before[i] = y;
      if (watch.fire[i]) this.fires[i] = 1;
      const isLine = joined && from >= crank.x;
      if (bar < NOTHING_BAR[isLine ? 0 : 1] || step === 0) continue;
      const { lines, dots } = watch.fire[i] ? this.fired : this.squeezed;
      if (isLine) {
        lines.data[lines.n++] = from;
        lines.data[lines.n++] = last;
        lines.data[lines.n++] = x;
        lines.data[lines.n++] = y;
      } else {
        dots.data[dots.n++] = x;
        dots.data[dots.n++] = y;
      }
    }
    this.lastTheta = theta;
  }

  /** What `state` has collected, one colour after the other. */
  private glow(): void {
    const { glow: pen } = this.pens;
    for (const { lines, dots } of [this.squeezed, this.fired]) {
      if (lines.n > 0) {
        pen.strokeStyle = lines.color;
        pen.beginPath();
        for (let k = 0; k < lines.n; k += 4) {
          pen.moveTo(lines.data[k], lines.data[k + 1]);
          pen.lineTo(lines.data[k + 2], lines.data[k + 3]);
        }
        pen.stroke();
        lines.n = 0;
      }
      if (dots.n > 0) {
        pen.fillStyle = dots.color;
        for (let k = 0; k < dots.n; k += 2) pen.fillRect(dots.data[k] - 1, dots.data[k + 1] - 1, 2, 2);
        dots.n = 0;
      }
    }
  }

  private across(theta: number): number {
    const { crank } = this.layout;
    const at = theta + BEFORE;
    return crank.x + ((at >= CYCLE ? at - CYCLE : at) / CYCLE) * crank.w;
  }

  // ---------------------------------------------------------------- one picture

  /** Before the states of this picture. */
  fade(dt: number): void {
    // Not in every picture, but by more: too small a step would leave a trace for ever, for the canvas has 256 shades.
    this.faded += dt;
    if (this.faded < 1 / 25) return;
    const { glow: pen } = this.pens;
    const { crank } = this.layout;
    pen.globalCompositeOperation = 'destination-out';
    pen.globalAlpha = 1 - Math.exp(-this.faded / GLOW_S);
    pen.fillRect(crank.x - 1, crank.y - 1, crank.w + 2, crank.h + 1);
    pen.globalAlpha = 1;
    pen.globalCompositeOperation = 'source-over';
    this.faded = 0;
  }

  /** Whether the next picture wants a new spectrum: every other one, for it covers 171 ms. The scope has the others. */
  wantsSpectrum(): boolean {
    this.isOdd = !this.isOdd;
    return this.isOdd && !this.layout.folded;
  }

  private wipe(pen: Pen, box: { x: number; y: number; w: number; h: number }): void { pen.clearRect(box.x - 2, box.y - 2, box.w + 4, box.h + 5); }

  /** `levels`: the spectrum, dB, if it is new. */
  picture(dt: number, now: Reading, watch: EngineWatch, scope: Scope, levels: Float32Array | null): void {
    const { words, layout: l } = this;
    if (!words) return;
    words.revs.ink(watch.limiter || now.rpm >= REDLINE_RPM ? RED : INK);
    words.revs.write(Math.round(now.rpm / 10) * 10);
    words.mode(now.mode);
    if (l.folded) return;
    words.gear(now.gear < 0 ? 'R' : now.gear === 0 ? 'N' : DIGITS[now.gear]);
    words.limiter(Number(watch.limiter));
    words.pop(now.pop < 0.08 ? 0 : Math.ceil(Math.min(1, now.pop) * 6) / 6);
    this.sinceNumbers += dt;
    if (this.sinceNumbers > NUMBERS_S) {
      this.sinceNumbers = 0;
      words.throttle(Math.round(now.throttle * 100));
      words.valve(Math.round(now.valve * 100));
      words.torque(Math.round(now.torque / 5) * 5);
      words.roll(Math.round(now.roll * 100));
      words.load(Math.round(now.load * 100));
      words.burning(watch.burning);
      words.firing(Math.round(firingHz(now.rpm)));
    }
    const { live: pen } = this.pens;
    this.glow();
    for (const cell of l.cells) pen.clearRect(cell.x - 2, this.barAt(cell) - 5, cell.w + 4, 11);
    this.bars(pen, now);
    this.wipe(pen, l.crank);
    this.crank(pen, dt, now.rpm, watch);
    // Scope and spectrum take turns.
    if (levels) this.spectrum(pen, dt + this.beforeTurn, now.rpm, levels);
    else this.trace(pen, dt + this.beforeTurn, scope);
    this.beforeTurn = dt;
  }

  private bars(pen: Pen, { pedal, throttle, valve, torque, roll }: Reading): void {
    const [gas, flap, turn, tilt] = this.layout.cells;
    pen.fillStyle = INK;
    pen.fillRect(gas.x, this.barAt(gas) - 0.5, gas.w * clamp(throttle), 2);
    // The foot, beside what the engine makes of it.
    pen.fillRect(gas.x + (gas.w - 1.5) * clamp(pedal), this.barAt(gas) - 3, 1.5, 7);
    pen.fillRect(flap.x, this.barAt(flap) - 0.5, flap.w * clamp(valve), 2);
    const [low, high] = TORQUE;
    const zero = -low / (high - low);
    this.fromZero(pen, turn, zero, clamp((torque - low) / (high - low)));
    this.fromZero(pen, tilt, 0.5, clamp(0.5 + roll / (2 * ROLL_DEG)));
  }

  private fromZero(pen: Pen, cell: Cell, zero: number, at: number): void {
    pen.fillRect(cell.x + cell.w * Math.min(zero, at), this.barAt(cell) - 0.5, cell.w * Math.abs(at - zero), 2);
  }

  /** The lights under the plot and the crank itself. */
  private crank(pen: Pen, dt: number, rpm: number, watch: EngineWatch): void {
    const { crank } = this.layout;
    const slot = crank.w / 12;
    pen.fillStyle = GREEN;
    for (let k = 0; k < 12; k++) {
      const i = FIRING_ORDER[k] - 1;
      // One that did not burn is dark at once.
      if (!watch.burnt[i]) this.fires[i] = 0;
      if (this.fires[i] < 0.03) continue;
      pen.globalAlpha = this.fires[i];
      pen.fillRect(crank.x + k * slot + 2, crank.y + crank.h, slot - 4, 2);
      this.fires[i] *= Math.exp(-dt / FIRE_S);
    }
    const theta = Math.max(0, this.lastTheta);
    if (rpm > 1) {
      // The way it went since the last picture, the paler the longer: all of the strip at once above 3,600 rpm, evenly.
      const way = Math.min(1, ((rpm / 60) * dt) / 2);
      const [x, wide] = [this.across(theta), way * crank.w];
      pen.fillStyle = INK;
      pen.globalAlpha = clamp(0.012 / way, 0.05, 0.3);
      const first = Math.min(wide, x - crank.x);
      pen.fillRect(x - first, crank.y, first, crank.h);
      if (wide > first) pen.fillRect(crank.x + crank.w - (wide - first), crank.y, wide - first, crank.h);
      const [from, to] = LINE_RPM;
      const line = clamp((to - rpm) / (to - from));
      if (line > 0) {
        pen.globalAlpha = 0.8 * line;
        pen.fillRect(x - 0.5, crank.y, 1, crank.h);
      }
    }
    pen.globalAlpha = 1;
  }

  private trace(pen: Pen, dt: number, scope: Scope): void {
    const { scope: box } = this.layout;
    const begin = scope.begin();
    // At idle a new one comes seven times a second.
    if (begin === this.shown) return;
    this.shown = begin;
    this.wipe(pen, box);
    const columns = Math.round(box.w);
    let peak = 0;
    pen.beginPath();
    const [scale, middle] = [box.h / 2 / this.range, box.y + box.h / 2];
    for (let c = 0; c < columns; c++) {
      const from = Math.floor((c * SWEEP) / columns);
      const to = Math.floor(((c + 1) * SWEEP) / columns);
      let [low, high] = [Infinity, -Infinity];
      for (let i = from; i < to; i++) {
        const v = scope.sample(begin + i);
        if (v < low) low = v;
        if (v > high) high = v;
      }
      peak = Math.max(peak, high, -low);
      // Every other column from below, or the line would cross itself.
      const [a, b] = c & 1 ? [low, high] : [high, low];
      pen.lineTo(box.x + c, middle - clamp(a * scale, -box.h / 2, box.h / 2));
      pen.lineTo(box.x + c, middle - clamp(b * scale, -box.h / 2, box.h / 2));
    }
    pen.strokeStyle = INK;
    pen.lineWidth = 1;
    pen.lineJoin = 'round';
    pen.stroke();
    this.fit(peak, dt);
  }

  private quietFor = 0;
  /** The range goes in steps of two: up at once, down after half a second. It is written beside the plot. */
  private fit(peak: number, dt: number): void {
    this.quietFor = peak < this.range * 0.4 ? this.quietFor + dt : 0;
    if (peak > this.range && this.range < 1) this.range = Math.min(1, 2 ** Math.ceil(Math.log2(peak)));
    else if (this.quietFor > 0.5 && this.range > 1 / 64) {
      this.range /= 2;
      this.quietFor = 0.25;
    }
    this.words!.range(Math.round(this.range * 100));
  }

  private spectrum(pen: Pen, dt: number, rpm: number, levels: Float32Array): void {
    const { spectrum: box } = this.layout;
    this.wipe(pen, box);
    const columns = this.columns.length - 1;
    // The engine's own orders, where they are by the revs alone.
    if (rpm > 400) {
      pen.fillStyle = GREEN;
      for (const [k, { times }] of MARKS.entries()) {
        const place = markAt(rpm, times);
        if (place === null) continue;
        const x = Math.round(box.x + place * box.w);
        pen.globalAlpha = times === 1 ? 0.8 : 0.45;
        pen.fillRect(x, box.y, 1, box.h);
        pen.globalAlpha = 1;
        // Side by side there is no room for them.
        if (this.layout.wideCells) pen.drawImage(this.marks[k], x + 3, box.y - 2, MARK.width, MARK.height);
      }
    }
    let top = QUIET_DB;
    pen.beginPath();
    const floor = box.y + box.h;
    const perDb = box.h / RANGE_DB;
    const lowest = this.topDb - RANGE_DB;
    pen.moveTo(box.x, floor);
    for (let c = 0; c < columns; c++) {
      const level = levelAt(levels, this.columns, c);
      if (level > top) top = level;
      pen.lineTo(box.x + c, floor - clamp((level - lowest) * perDb, 0, box.h));
    }
    pen.lineTo(box.x + columns - 1, floor);
    pen.fillStyle = '#edece81f';
    pen.fill();
    pen.strokeStyle = INK;
    pen.stroke();
    // The loudest stands near the top, whatever the volume and wherever the listener.
    const goal = top + 11;
    this.topDb += (goal - this.topDb) * (1 - Math.exp(-dt / (goal > this.topDb ? 0.08 : 0.8)));
  }
}
