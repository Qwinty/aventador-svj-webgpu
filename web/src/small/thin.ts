// One part of the car with as few triangles as nobody misses on a phone. Runs in the workers of the small renderer.
import { MaterialId, VERTEX_STRIDE } from '../generated/abi';
import { MeshoptEncoder } from './meshoptimizer/meshopt_encoder.js';
import { MeshoptSimplifier } from './meshoptimizer/meshopt_simplifier.js';
import { BOX_LOW, BOX_SIZE, kindOf, materialOf } from './box';
import { octDecode, octEncode } from './octahedral';

/** Twelve bytes a corner, in two streams. */
export interface SmallMesh {
  /** x, y, z, then material and part (`kindOf`). */
  places: Uint16Array<ArrayBuffer>;
  /** Octahedral, as in the vertices of the big renderer. */
  normals: Uint32Array<ArrayBuffer>;
  indices: Uint32Array<ArrayBuffer>;
}

/** Welded corners of one part, ready to be thinned as often as wanted, in any worker. */
export interface Welded {
  indices: Uint32Array<ArrayBuffer>;
  positions: Float32Array<ArrayBuffer>;
  /** Normals, as long as they count. */
  bends: Float32Array<ArrayBuffer>;
  /** What `SmallMesh` keeps of each corner as it is. */
  normals: Uint32Array<ArrayBuffer>;
  kinds: Uint16Array<ArrayBuffer>;
}

const WORDS = VERTEX_STRIDE / 4;
const NORMAL_WORD = 3;
const MATERIAL_PART_WORD = 7;
const U_WORD = 5;
/** The labels that light up with the drive mode differ by a number in u: each is a material of its own from here on. Same as
 * in small.wgsl. */
const LABELS = 90;
/** What mirrors sharply shows every bent normal: one that is wrong by 1 counts as so many metres there, and elsewhere. */
const GLOSSY = new Set([0, 1, 2, 3, 4, 14]);
const GLOSSY_WEIGHT = 3;
/** Nearly flat, before black, with one thin bright line in it: a kink there shows most. */
const PANES = new Set([7, 8, 78, 79]);
const PANE_WEIGHT = 6;
const MIRRORS = new Set([...GLOSSY, ...PANES]);
const OTHER_WEIGHT = 0.01;
/** Smooth sheets and bars of the bare car: a bent normal looks like a dent. */
const SMOOTH = new Set<number>([MaterialId.monocoque_carbon_matte, MaterialId.aluminum_machined, MaterialId.aluminum_forged, MaterialId.steel_polished, MaterialId.satin_black_plastic]);
const SMOOTH_WEIGHT = 0.04;
/** Covers, plastic and switches of the cabin: dents and kinks showed from the seat. */
const SOFT = new Set<number>([MaterialId.alcantara_black, MaterialId.leather_black, MaterialId.interior_plastic, MaterialId.satin_grey_plastic, MaterialId.switch_gloss, MaterialId.start_cover_red]);
const SOFT_WEIGHT = 0.08;

/** The same for a coarse piece and the fine one that replaces it. */
export const keyOf = ({ group, stage, part, kind }: { group: string; stage: string; part: number; kind: string }) => `${group} ${stage} ${part} ${kind}`;

export const thinningReady = () => Promise.all([MeshoptSimplifier.ready, MeshoptEncoder.ready]);

/** Joins corners with the same place, normal and material; tangents and texture places do not count here. */
export function weld(vertices: Uint32Array<ArrayBuffer>, triangles: Uint32Array): Welded {
  const v = vertices;
  const size = 1 << Math.ceil(Math.log2(triangles.length * 1.4 + 1));
  const table = new Int32Array(size).fill(-1);
  const from = new Uint32Array(triangles.length);
  const indices = new Uint32Array(triangles.length);
  let count = 0;
  for (let k = 0; k < triangles.length; k++) {
    const o = triangles[k] * WORDS;
    const hash = Math.imul(v[o], 73856093) ^ Math.imul(v[o + 1], 19349663) ^ Math.imul(v[o + 2], 83492791) ^ Math.imul(v[o + NORMAL_WORD], 2654435761);
    for (let at = (hash ^ (hash >>> 15)) & (size - 1); ; at = (at + 1) & (size - 1)) {
      const known = table[at];
      if (known < 0) {
        table[at] = count;
        indices[k] = count;
        from[count++] = o;
        break;
      }
      const q = from[known];
      if (v[q] === v[o] && v[q + 1] === v[o + 1] && v[q + 2] === v[o + 2] && v[q + NORMAL_WORD] === v[o + NORMAL_WORD] && v[q + MATERIAL_PART_WORD] === v[o + MATERIAL_PART_WORD]) {
        indices[k] = known;
        break;
      }
    }
  }
  const f = new Float32Array(v.buffer, v.byteOffset, v.length);
  const positions = new Float32Array(count * 3);
  const bends = new Float32Array(count * 3);
  const normals = new Uint32Array(count);
  const kinds = new Uint16Array(count);
  for (let k = 0; k < count; k++) {
    const o = from[k];
    for (let c = 0; c < 3; c++) positions[k * 3 + c] = f[o + c];
    const word = v[o + MATERIAL_PART_WORD];
    normals[k] = v[o + NORMAL_WORD];
    const material = word & 0xffff;
    kinds[k] = kindOf(material === MaterialId.mode_legend ? LABELS + Math.round(f[o + U_WORD]) : material, word >>> 16);
    octDecode(normals[k], PANES.has(material) ? PANE_WEIGHT : GLOSSY.has(material) ? GLOSSY_WEIGHT : SMOOTH.has(material) ? SMOOTH_WEIGHT : SOFT.has(material) ? SOFT_WEIGHT : OTHER_WEIGHT, bends, k * 3);
  }
  return { indices, positions, bends, normals, kinds };
}

/** At most `error` metres off. Two materials never mix: the simplifier leaves a border between corners that differ where it is.
 * Null: nothing of the part is as large as that. */
export function thin(welded: Welded, error: number): SmallMesh | null {
  const { indices, positions } = welded;
  const kept = indices.slice();
  const fitted = welded.bends.slice();
  // It moves places too, but two pieces that meet would come apart: only its normals are taken.
  const [n] = MeshoptSimplifier.simplifyWithUpdate(kept, positions.slice(), 3, fitted, 3, [1, 1, 1], null, 0, error, ['ErrorAbsolute', 'Prune']);
  if (n === 0) return null;
  return packed(welded, kept.slice(0, n), fitted);
}

/** With every triangle it has. */
export const unthinned = (welded: Welded): SmallMesh => packed(welded, welded.indices.slice(), welded.bends);

/** Sorted for the graphics card. `fitted`: normals that suit the new triangles. An old one belongs to one place alone and
 * bends the light over all of a triangle that has become large. What mirrors sharply keeps its own: it is thinned so little. */
function packed({ positions, normals: own, kinds }: Welded, kept: Uint32Array<ArrayBuffer>, fitted: Float32Array): SmallMesh {
  // Changes `kept` to the new numbers.
  const [remap, count] = MeshoptEncoder.reorderMesh(kept, true, false);
  const places = new Uint16Array(count * 4);
  const normals = new Uint32Array(count);
  for (let k = 0; k < remap.length; k++) {
    const to = remap[k];
    if (to === 0xffffffff) continue;
    for (let c = 0; c < 3; c++) places[to * 4 + c] = Math.round(((positions[k * 3 + c] - BOX_LOW[c]) / BOX_SIZE) * 65535);
    places[to * 4 + 3] = kinds[k];
    const [x, y, z] = fitted.subarray(k * 3, k * 3 + 3);
    normals[to] = MIRRORS.has(materialOf(kinds[k])) || Math.abs(x) + Math.abs(y) + Math.abs(z) < 1e-9 ? own[k] : octEncode(x, y, z);
  }
  return { places, normals, indices: new Uint32Array(kept) };
}

/** Cuts edges longer than this many metres in halves until there are none. A large flat wall has corners only in its creases,
 * where no light arrives, and light is kept per corner: it would be dark all over. */
export function divided(mesh: SmallMesh, longest: number): SmallMesh {
  const most = ((longest / BOX_SIZE) * 65535) ** 2;
  const places = [...mesh.places];
  const normals = [...mesh.normals];
  let indices = [...mesh.indices];
  const n = new Float32Array(6);
  for (;;) {
    const middles = new Map<string, number>();
    /** -1: the edge stays whole. Both triangles at an edge get the same answer. */
    const middle = (a: number, b: number): number => {
      if ([0, 1, 2].reduce((sum, c) => sum + (places[a * 4 + c] - places[b * 4 + c]) ** 2, 0) <= most) return -1;
      const key = a < b ? `${a} ${b}` : `${b} ${a}`;
      const known = middles.get(key);
      if (known !== undefined) return known;
      const m = normals.length;
      middles.set(key, m);
      places.push(...[0, 1, 2].map((c) => (places[a * 4 + c] + places[b * 4 + c]) >> 1), places[a * 4 + 3]);
      octDecode(normals[a], 1, n, 0);
      octDecode(normals[b], 1, n, 3);
      normals.push(octEncode(n[0] + n[3], n[1] + n[4], n[2] + n[5]));
      return m;
    };
    const next: number[] = [];
    for (let i = 0; i < indices.length; i += 3) {
      let [a, b, c] = [indices[i], indices[i + 1], indices[i + 2]];
      let [ab, bc, ca] = [middle(a, b), middle(b, c), middle(c, a)];
      const cut = [ab, bc, ca].filter((m) => m >= 0).length;
      // Turned until the first edge is cut and, of two, the second as well.
      while (cut > 0 && (ab < 0 || (cut === 2 && bc < 0))) [a, b, c, ab, bc, ca] = [b, c, a, bc, ca, ab];
      if (cut === 0) next.push(a, b, c);
      else if (cut === 1) next.push(a, ab, c, ab, b, c);
      else if (cut === 2) next.push(ab, b, bc, a, ab, bc, a, bc, c);
      else next.push(a, ab, ca, ab, b, bc, ca, bc, c, ab, bc, ca);
    }
    indices = next;
    if (middles.size === 0) return { places: Uint16Array.from(places), normals: Uint32Array.from(normals), indices: Uint32Array.from(indices) };
  }
}
