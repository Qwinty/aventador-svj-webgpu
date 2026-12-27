// The shaders of Winter, joined with what they share with the rest. Only for whoever loads Winter.
import { reachable } from '../gpu/reachable';
import { pieces } from '../gpu/shaders';
import present from '../shaders/present.wgsl?raw';
import edges from './edges.wgsl?raw';
import ground from './ground.wgsl?raw';
import cracks from './ice.wgsl?raw';
import big from './on_big.wgsl?raw';
import small from './on_small.wgsl?raw';
import { BULBS } from './places';
import things from './things.wgsl?raw';
import winter from './winter.wgsl?raw';

/** Constants of the car, and what every shader shares. */
const shared = pieces('screens').slice(0, 2);
/** The graphics card of a phone wants loops written out: arrays read inside one cost it most of a frame. And on the OnePlus (Adreno 730)
 * all bulbs hung in one place, as if `arrayLength` were 1. */
const forPhones = (code: string) => code.replaceAll('w.sixteen', '16.0').replaceAll('arrayLength(&bulbs)', `${BULBS}u`).replaceAll('k % count', 'k - select(0u, count, k >= count)');

/** Each reads a frame of one of the two renderers. */
export const winterCode = reachable([...shared, winter, ground, things, big]);
export const winterSmallCode = reachable([...shared, forPhones(winter), forPhones(things), present, small]);
export const cracksCode = reachable([...shared, cracks]);
export const edgesCode = reachable([...shared, edges]);
