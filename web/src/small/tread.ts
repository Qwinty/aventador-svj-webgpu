// The tread of a tyre with sharp edges. Runs in the workers of the small renderer, before the corners are welded.
import { MaterialId, VERTEX_STRIDE } from '../generated/abi';
import { octDecode, octEncode } from './octahedral';

const WORDS = VERTEX_STRIDE / 4;
const NORMAL_WORD = 3;
/** On the tread: how deep below its surface, in metres. */
const DEPTH_WORD = 5;
const MATERIAL_WORD = 7;
/** The rounded edges of slots and grooves reach down this far: `EDGE` in tread.rs, twice where a slot meets a groove. */
const ROUNDED = 0.00095;
/** The slots end above this; the main grooves are deeper, and wide enough to be as light as the tread (bsdf_materials.wgsl). */
const SLOTS = 0.0052;
/** Places across the tyre that have a normal of their own. */
const STEP = 0.001;

const isTread = (word: number) => (word & 0xffff) === MaterialId.tire_tread;

/** Gives the rounded edges of slots and grooves in the tread the height and the normal of the block they belong to. They are
 * finer than what thinning may change, and their slanted normals would end up in the middle of the blocks. The slots become
 * black: how deep a corner lies is not kept, and that is what darkens them in the big renderer. The tyres' axles lie along x. */
export function sharpTread(vertices: Uint32Array<ArrayBuffer>, triangles: Uint32Array): { vertices: Uint32Array<ArrayBuffer>; triangles: Uint32Array } {
  const f = new Float32Array(vertices.buffer, vertices.byteOffset, vertices.length);
  const treads = new Map<number, number[]>();
  for (let i = 0; i < triangles.length; i += 3) {
    const word = vertices[triangles[i] * WORDS + MATERIAL_WORD];
    if (!isTread(word)) continue;
    const own = treads.get(word >>> 16);
    if (own) own.push(i);
    else treads.set(word >>> 16, [i]);
  }
  if (treads.size === 0) return { vertices, triangles };
  const added: number[] = [];
  const sharp = triangles.slice();
  const n = new Float32Array(3);
  for (const firsts of treads.values()) {
    const corners = firsts.flatMap((i) => [triangles[i], triangles[i + 1], triangles[i + 2]]);
    const [low, high] = [[Infinity, Infinity], [-Infinity, -Infinity]];
    for (const k of corners) for (const c of [0, 1]) {
      low[c] = Math.min(low[c], f[k * WORDS + 1 + c]);
      high[c] = Math.max(high[c], f[k * WORDS + 1 + c]);
    }
    const [y, z] = [0, 1].map((c) => (low[c] + high[c]) / 2);
    // The normal of the blocks across the tyre: outward and along the axle.
    const across = new Map<number, [out: number, along: number]>();
    for (const k of corners) {
      const o = k * WORDS;
      if (f[o + DEPTH_WORD] !== 0) continue;
      octDecode(vertices[o + NORMAL_WORD], 1, n, 0);
      const r = Math.hypot(f[o + 1] - y, f[o + 2] - z);
      const out = (n[1] * (f[o + 1] - y) + n[2] * (f[o + 2] - z)) / r;
      const sum = across.get(Math.round(f[o] / STEP)) ?? [0, 0];
      across.set(Math.round(f[o] / STEP), [sum[0] + out, sum[1] + n[0]]);
    }
    const places = [...across.keys()].sort((a, b) => a - b);
    const normalAt = (x: number) => {
      const at = places.findIndex((p) => p >= x / STEP);
      const [b, a] = [at < 0 ? places.length - 1 : at, at < 0 ? places.length - 1 : Math.max(0, at - 1)];
      const t = b === a ? 0 : (x / STEP - places[a]) / (places[b] - places[a]);
      const unit = (k: number) => across.get(places[k])!.map((v, _, s) => v / Math.hypot(...s));
      const [p, q] = [unit(a), unit(b)];
      const mixed = [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
      const l = Math.hypot(...mixed);
      return [mixed[0] / l, mixed[1] / l];
    };
    const copies = new Map<string, number>();
    /** The corner as one of the block, of the wall of a groove or of a slot. */
    const copyOf = (k: number, as: 'block' | 'groove' | 'slot'): number => {
      const old = copies.get(`${k} ${as}`);
      if (old !== undefined) return old;
      const o = k * WORDS;
      const copy = vertices.slice(o, o + WORDS);
      const depth = f[o + DEPTH_WORD];
      if (depth < ROUNDED) {
        const [cy, cz] = [f[o + 1] - y, f[o + 2] - z];
        const r = Math.hypot(cy, cz);
        const [out, along] = normalAt(f[o]);
        const place = [f[o] + along * depth, f[o + 1] + (out * depth * cy) / r, f[o + 2] + (out * depth * cz) / r];
        copy.set(new Uint32Array(Float32Array.from(place).buffer));
        if (as === 'block') copy[NORMAL_WORD] = octEncode(along, (out * cy) / r, (out * cz) / r);
      }
      if (as === 'slot') copy[MATERIAL_WORD] = ((copy[MATERIAL_WORD] & ~0xffff) | MaterialId.matte_black_cavity) >>> 0;
      const at = (vertices.length + added.length) / WORDS;
      added.push(...copy);
      copies.set(`${k} ${as}`, at);
      return at;
    };
    for (const i of firsts) {
      const own = [triangles[i], triangles[i + 1], triangles[i + 2]];
      const deepest = Math.max(...own.map((k) => f[k * WORDS + DEPTH_WORD]));
      const as = deepest < ROUNDED ? 'block' : deepest < SLOTS ? 'slot' : 'groove';
      own.forEach((k, c) => { sharp[i + c] = copyOf(k, as); });
    }
  }
  const all = new Uint32Array(vertices.length + added.length);
  all.set(vertices);
  all.set(added, vertices.length);
  return { vertices: all, triangles: sharp };
}
