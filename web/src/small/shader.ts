// All of the small renderer in one module: what it shares with the big one, then its own.
import { reachable } from '../gpu/reachable';
import { pieces } from '../gpu/shaders';
import readCode from '../shaders/baked_light.wgsl?raw';
import direct from '../shaders/direct.wgsl?raw';
import present from '../shaders/present.wgsl?raw';
import small from '../shaders/small.wgsl?raw';

export const smallCode = reachable([...pieces('setup'), direct, present, readCode, small]);
