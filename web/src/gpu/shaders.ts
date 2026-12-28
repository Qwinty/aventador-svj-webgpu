// Builds complete WGSL modules out of the shared pieces.
import { reachable } from './reachable';
import abi from '../generated/abi.wgsl?raw';
import aov from '../shaders/aov.wgsl?raw';
import materials from '../shaders/bsdf_materials.wgsl?raw';
import skyBits from '../shaders/sky_bits.wgsl?raw';
import bokeh from '../shaders/bokeh.wgsl?raw';
import bvh from '../shaders/bvh.wgsl?raw';
import casings from '../shaders/casings.wgsl?raw';
import common from '../shaders/common.wgsl?raw';
import cull from '../shaders/cull.wgsl?raw';
import denoise from '../shaders/denoise.wgsl?raw';
import direct from '../shaders/direct.wgsl?raw';
import floor from '../shaders/floor_fade.wgsl?raw';
import glass from '../shaders/glass.wgsl?raw';
import glassSight from '../shaders/glass_sight.wgsl?raw';
import glare from '../shaders/glare.wgsl?raw';
import dissolve from '../shaders/dissolve.wgsl?raw';
import fillTriangles from '../shaders/fill_triangles.wgsl?raw';
import flame from '../shaders/flame.wgsl?raw';
import flameLight from '../shaders/flame_light.wgsl?raw';
import flare from '../shaders/flare.wgsl?raw';
import headlamps from '../shaders/headlamps.wgsl?raw';
import layers from '../shaders/layers.wgsl?raw';
import lights from '../shaders/lights.wgsl?raw';
import mirrorImage from '../shaders/mirror_image.wgsl?raw';
import overlay from '../shaders/overlay.wgsl?raw';
import paneField from '../shaders/pane_field.wgsl?raw';
import pathtracer from '../shaders/pathtracer.wgsl?raw';
import pick from '../shaders/pick.wgsl?raw';
import present from '../shaders/present.wgsl?raw';
import realtime from '../shaders/realtime.wgsl?raw';
import screenLight from '../shaders/screen_light.wgsl?raw';
import screens from '../shaders/screens.wgsl?raw';
import setup from '../shaders/setup.wgsl?raw';
import stackOwn from '../shaders/stack_own.wgsl?raw';
import stackShared from '../shaders/stack_shared.wgsl?raw';
import shadowMemory from '../shaders/shadow_memory.wgsl?raw';
import temporal from '../shaders/temporal.wgsl?raw';
import vapour from '../shaders/vapour.wgsl?raw';
import visibility from '../shaders/visibility.wgsl?raw';
import wheelBlur from '../shaders/wheel_blur.wgsl?raw';

const core = [abi, common, lights, floor, bvh, headlamps, flameLight, screenLight, materials, layers, paneField];
const MODULES = {
  setup: [...core, setup],
  fillTriangles: [abi, fillTriangles],
  screens: [abi, common, screens],
  pathtracer: [...core, stackShared, aov, pathtracer],
  visibility: [visibility, abi, common, dissolve],
  cull: [abi, common, cull],
  realtime: [...core, stackShared, aov, direct, skyBits, mirrorImage, dissolve, realtime],
  temporal: [...core, stackOwn, direct, dissolve, temporal],
  shadowMemory: [...core, stackOwn, direct, shadowMemory],
  casings: [...core, stackOwn, direct, dissolve, casings],
  glass: [glass, ...core, stackOwn, direct, dissolve],
  glassSight: [...core, stackShared, direct, glassSight],
  overlay: [...core, stackOwn, overlay],
  pick: [...core, stackOwn, pick],
  denoise: [abi, common, denoise],
  glare: [glare],
  bokeh: [bokeh],
  present: [abi, common, present],
  flare: [...core, stackOwn, flare],
  vapour: [abi, common, lights, floor, flameLight, vapour, flame],
  wheelBlur: [wheelBlur],
};

export const SOURCES = Object.keys(MODULES) as (keyof typeof MODULES)[];
export const source = (name: keyof typeof MODULES): string => reachable(MODULES[name]);
/** For modules that go on from one of these. */
export const pieces = (name: keyof typeof MODULES): readonly string[] => MODULES[name];
