// Which parts of the cockpit's displays another value changes: the measures are those of `screens.wgsl`, in heights of the screen.
/** Left, top, right, bottom as shares of a layer, as they lie in the texture. */
export type Box = readonly [number, number, number, number];
/** The values on the displays. */
export interface Shown { rpm: number; gear: number; speed: number; mode: number; /** `Frame.heat`. */ heat: number }

/** The rev counter: middle of its arc below the screen, the angle of the whole scale, the radii between which cells and needle
 *  lie, half the needle's width, and how far its glow trails behind it, as a share of the scale. */
const ARC = { below: 0.604, angle: 2.129, inner: 0.955, outer: 1.09, needle: 0.0042, glow: 0.045 };
/** A needle that moves less than this share of a texel is not drawn anew. */
const UNSEEN = 0.25;
/** Around the gear, the speed, the name of the drive mode and the two words of Corsa: left, lower, right, upper edge. */
const GEAR = [-0.26, -0.16, 0.28, 0.27] as const;
const SPEED = [0.40, -0.40, 0.90, -0.23] as const;
const MODE = [-0.55, -0.09, -0.24, 0.0] as const;
const CORSA = [0.18, 0.13, 0.42, 0.23] as const;
/** The lamp of the water, and the warning. */
const WATER = [-0.65, -0.13, -0.55, -0.03] as const;
const WARNING = [-0.26, -0.43, 0.26, -0.25] as const;

const smooth = (from: number, to: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - from) / (to - from)));
  return t * t * (3 - 2 * t);
};
/** How far the bar of the oil pressure is up. */
const pressure = (rpm: number) => 0.24 * smooth(0, 700, rpm) + 0.38 * smooth(700, 4200, rpm);

const onMain = ([left, low, right, high]: readonly number[]): Box => [left / 1.9 + 0.5, low + 0.5, right / 1.9 + 0.5, high + 0.5];
/** On the left one of the two side screens. */
const onLeft = ([left, low, right, high]: readonly number[]): Box => [(left / 0.96 + 0.5) / 2, low + 0.5, (right / 0.96 + 0.5) / 2, high + 0.5];

/** The piece of the rev counter that differs between two engine speeds. `soft`: half the width of an edge. */
function arcBetween(a: number, b: number, soft: number): Box {
  const wide = (ARC.needle + soft) / (ARC.angle * ARC.inner);
  const angle = (share: number) => (Math.min(1.02, Math.max(-0.02, share)) - 0.5) * ARC.angle;
  const [from, to] = [angle(Math.min(a, b) / 10000 - Math.max(ARC.glow, wide)), angle(Math.max(a, b) / 10000 + wide)];
  const radii = [ARC.inner, ARC.outer];
  const x = [from, to].flatMap((at) => radii.map((r) => Math.sin(at) * r));
  const y = [from, to].flatMap((at) => radii.map((r) => Math.cos(at) * r));
  if (from < 0 && to > 0) y.push(ARC.outer);
  return onMain([Math.min(...x), Math.min(...y) - ARC.below, Math.max(...x), Math.max(...y) - ARC.below]);
}
/** At the foot of a bar its left and right edge, and how far each leans to the left up to its top: `left` and `right_side` in the shader. */
const TEMPERATURE = [0.000, 0.264, 0.130, 0.287] as const;
const PRESSURE = [0.215, 0.315, 0.335, 0.255] as const;
/** The piece of a bar between two marks. */
function barBetween([left, leftLeans, right, rightLeans]: readonly number[], a: number, b: number, soft: number): Box {
  const mark = (0.008 + soft) / 0.42;
  const [low, high] = [Math.min(a, b) - mark, Math.max(a, b) + mark];
  return onLeft([left - leftLeans * high - soft, low * 0.42 - 0.42, right - rightLeans * low + 0.02 + soft, high * 0.42 - 0.42]);
}

/** What is to be drawn on the main screen and the side screens so that they show `now` instead of `before`, on a level so many
 *  texels high, and what they show then: an engine speed too close to be told apart stays. */
export function changedBoxes(before: Shown, now: Shown, height: number): { main: Box[]; side: Box[]; shows: Shown } {
  const main: Box[] = [];
  const side: Box[] = [];
  const soft = 0.4 / height;
  const turns = (Math.abs(now.rpm - before.rpm) / 10000) * ARC.angle * height > UNSEEN;
  if (turns) {
    main.push(arcBetween(before.rpm, now.rpm, soft));
    const [a, b] = [pressure(before.rpm), pressure(now.rpm)];
    if (a !== b) side.push(barBetween(PRESSURE, a, b, soft));
  }
  if (now.heat !== before.heat) {
    const [a, b] = [before.heat, now.heat];
    // Above the mark of the oil is the lamp, in twos (`heatOf` in cooling.ts).
    if (a % 2 !== b % 2) side.push(barBetween(TEMPERATURE, a % 2, b % 2, soft));
    if (Math.floor(a / 2) !== Math.floor(b / 2)) main.push(onMain(WATER), onMain(WARNING));
  }
  const mode = now.mode !== before.mode;
  if (now.gear !== before.gear || mode) main.push(onMain(GEAR));
  if (now.speed !== before.speed) main.push(onMain(SPEED));
  if (mode) main.push(onMain(MODE), onMain(CORSA));
  return { main, side, shows: turns ? now : { ...now, rpm: before.rpm } };
}
