// Plays the drawing: every change of it appears by its own clock. On the graphics card and in a worker, so it goes on while the
// page stands still and the processor computes the car.
import { recall } from './kept';
import { layerOfKept, type Layer } from './sketch';
import { MOMENTS, RANGE, SOFT, SOFTLY } from './strokes';

/** The first message. Later ones: 'seen', once the first picture is on the screen, and 'ending', once the car is there. */
export interface RevealJob {
  canvas: OffscreenCanvas;
  /** Only fade in, all at once. */
  plain: boolean;
  /** From drawing-worker.ts. */
  layers: MessagePort;
  /** Name of the drawing of an earlier visit, if there may be one. Once that is shown nothing else is. */
  kept: string | null;
}

/** So many changes may be on their way at once; what comes then waits until one of them has ended. */
const AT_ONCE = 8;
/** Seconds between the beginnings of two, so that what arrives together does not begin together; and if more are waiting. */
const APART = 0.35;
const APART_BUSY = 0.18;
/** How fast the clock of the lines goes. Slowly while parts are still to come, so that they seldom wait for the next one; a little
 *  faster for each one that waits; and once the car is there they come to their end. It takes so many seconds to change over. */
const PACE = { calm: 0.72, waiting: 0.3, ending: 1.7 };
const PACE_S = 0.3;
/** A repeat visit is over soon: its lines are drawn this fast, and come up within at least so many seconds, or they would flash. */
const HURRY = 2.6;
const HURRIED_SOFT = { line: 0.12, area: 0.4 };
const FADE_S = 0.5;
/** After a standstill the lines go on from where they were: the clock never takes more than this for one picture. */
const STEP_S = 0.05;
/** `--ink` of the page. */
const INK = [0xee, 0xec, 0xe8].map((v) => (v / 255).toFixed(4)).join();

const CORNERS = `#version 300 es
void main() { gl_Position = vec4(gl_VertexID == 1 ? 3 : -1, gl_VertexID == 2 ? 3 : -1, 0, 1); }`;
const SHADER = `#version 300 es
precision highp float; precision highp int; precision highp usampler2D; precision highp usampler2DArray;
uniform usampler2D settled;
uniform usampler2DArray layers;
uniform int count, height;
uniform ivec4 box[${AT_ONCE}]; // of each layer: from, to
uniform vec2 clock[${AT_ONCE}]; // and its place in the array, the seconds since it began
uniform vec3 soft; // how many seconds a line and an area take to come up, and whether the moments count
out vec4 color;
void main() {
  ivec2 at = ivec2(gl_FragCoord.x, height - 1 - int(gl_FragCoord.y));
  float ink = float(texelFetch(settled, at, 0).x);
  for (int k = 0; k < count; k++) {
    if (any(lessThan(at, box[k].xy)) || any(greaterThanEqual(at, box[k].zw))) continue;
    uvec4 p = texelFetch(layers, ivec3(at - box[k].xy, int(clock[k].x)), 0);
    if (p.x == p.y) continue;
    uint when = p.z | (p.w << 8);
    float since = clock[k].y - float(when & ${MOMENTS}u) * ${(RANGE / MOMENTS).toExponential(6)} * soft.z;
    float there = smoothstep(0.0, (when & ${SOFTLY}u) == 0u ? soft.x : soft.y, since);
    ink += (float(p.y) - float(p.x)) * there;
  }
  color = vec4(${INK}, 1) * clamp(ink / 255.0, 0.0, 1.0);
}`;

/** `at`: seconds since it began. */
interface Playing { layer: Layer; place: number; at: number; seconds: number }

self.onmessage = async ({ data: { canvas, plain, layers, kept } }: MessageEvent<RevealJob>) => {
  const gl = canvas.getContext('webgl2', { antialias: false, depth: false });
  if (!gl) {
    self.postMessage('there');
    return;
  }
  const { width, height } = canvas;
  const program = gl.createProgram();
  for (const [kind, text] of [[gl.VERTEX_SHADER, CORNERS], [gl.FRAGMENT_SHADER, SHADER]] as const) {
    const shader = gl.createShader(kind)!;
    gl.shaderSource(shader, text);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  gl.useProgram(program);
  const uniform = (name: string) => gl.getUniformLocation(program, name);
  const [count, box, clock, soft] = ['count', 'box', 'clock', 'soft'].map(uniform);
  gl.uniform1i(uniform('height'), height);
  gl.uniform1i(uniform('layers'), 1);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  /** `settled` lies in unit 0, `layers` in unit 1; every upload goes to the unit that is active. */
  for (const [unit, target] of [[gl.TEXTURE1, gl.TEXTURE_2D_ARRAY], [gl.TEXTURE0, gl.TEXTURE_2D]] as const) {
    gl.activeTexture(unit);
    gl.bindTexture(target, gl.createTexture());
    gl.texParameteri(target, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(target, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    if (target === gl.TEXTURE_2D) gl.texStorage2D(target, 1, gl.R8UI, width, height);
    else gl.texStorage3D(target, 1, gl.RGBA8UI, width, height, AT_ONCE);
  }

  const waiting: Layer[] = [];
  let playing: Playing[] = [];
  let pace = PACE.calm;
  let [ending, hurried] = [false, false];
  /** Seconds since the last one began, and the moment of the last picture, null while everything stands. */
  let since = Infinity;
  let last: number | null = null;

  /** The next one begins, if it is its turn. */
  const begin = () => {
    if (waiting.length === 0 || playing.length === AT_ONCE || since < (waiting.length > 2 ? APART_BUSY : APART)) return;
    const layer = waiting.shift()!;
    const place = Array.from({ length: AT_ONCE }, (_, i) => i).find((i) => playing.every((p) => p.place !== i))!;
    gl.activeTexture(gl.TEXTURE1);
    gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, place, layer.width, layer.height, 1, gl.RGBA_INTEGER, gl.UNSIGNED_BYTE, new Uint8Array(layer.pixels.buffer));
    playing.push({ layer, place, at: 0, seconds: plain ? FADE_S : layer.seconds + (hurried ? HURRIED_SOFT.area * HURRY : 0) });
    since = 0;
  };
  /** The oldest ones that are over become the ground on which the others lie. */
  const settle = () => {
    while (playing.length > 0 && playing[0].at >= playing[0].seconds) {
      const { layer } = playing.shift()!;
      const ink = new Uint8Array(layer.pixels.length);
      for (let i = 0; i < ink.length; i++) ink[i] = layer.pixels[i] >> 8;
      gl.activeTexture(gl.TEXTURE0);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, layer.x, layer.y, layer.width, layer.height, gl.RED_INTEGER, gl.UNSIGNED_BYTE, ink);
    }
  };
  const draw = (now: number) => {
    const step = last === null ? 0 : Math.min(STEP_S, (now - last) / 1000);
    last = now;
    since += step;
    const wanted = plain ? 1 : hurried ? HURRY : ending ? PACE.ending : PACE.calm + PACE.waiting * waiting.length;
    pace += (wanted - pace) * Math.min(1, step / PACE_S);
    for (const p of playing) p.at += step * pace;
    settle();
    begin();
    gl.uniform1i(count, playing.length);
    if (playing.length > 0) {
      gl.uniform4iv(box, playing.flatMap(({ layer: { x, y, width: w, height: h } }) => [x, y, x + w, y + h]));
      gl.uniform2fv(clock, playing.flatMap(({ place, at }) => [place, at]));
    }
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (playing.length > 0 || waiting.length > 0) requestAnimationFrame(draw);
    else last = null;
  };
  const play = (layer: Layer) => {
    waiting.push(layer);
    if (last !== null || waiting.length > 1) return;
    since = Infinity;
    requestAnimationFrame(draw);
  };

  // The first picture comes to the screen only through the page, and that may stand still for a second. Nothing begins before:
  // it would pass unseen.
  gl.drawArrays(gl.TRIANGLES, 0, 3);
  const seen = new Promise((resolve) => { self.onmessage = resolve; });
  self.postMessage('there');
  const earlier = kept === null ? null : await recall(kept, width * height);
  await seen;
  self.onmessage = () => { ending = true; };
  hurried = earlier !== null;
  if (hurried) pace = HURRY;
  else if (plain) pace = 1;
  const { line, area } = earlier ? { line: HURRIED_SOFT.line * HURRY, area: HURRIED_SOFT.area * HURRY } : SOFT;
  if (plain) gl.uniform3f(soft, FADE_S, FADE_S, 0);
  else gl.uniform3f(soft, line, area, 1);
  const whole = earlier && layerOfKept(earlier, width, height);
  if (whole) play(whole);
  else layers.onmessage = ({ data }: MessageEvent<Layer>) => play(data);
};
