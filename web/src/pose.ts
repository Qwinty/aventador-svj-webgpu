// Main-thread wasm instance that turns the shared state into part transforms.
import { PART_COUNT, PartId } from './generated/abi';
import type { ShownShift } from './slow';

interface Exports {
  memory: WebAssembly.Memory;
  svj_shared_ptr(): number;
  svj_show_shift(from: number, to: number, progress: number): void;
  svj_pose(): number;
}

/** Off the car the engine cover has shrunk to a point (`cover_pose` in svj-core); it is no longer up in the air. */
export const isCoverOff = (pose: Float32Array, at = PartId.EngineDeck * 16): boolean => Math.hypot(pose[at], pose[at + 1], pose[at + 2]) < 0.5;

export async function createPoseSolver(module: WebAssembly.Module) {
  const instance = await WebAssembly.instantiate(module);
  const wasm = instance.exports as unknown as Exports;
  const sharedPtr = wasm.svj_shared_ptr();
  const pose = new Float32Array(PART_COUNT * 16);
  /** `shift`: the gearbox shows this instead of what the engine does with it. */
  return (shared: Uint32Array, shift: ShownShift | null = null): Float32Array<ArrayBuffer> => {
    new Uint32Array(wasm.memory.buffer, sharedPtr, shared.length).set(shared);
    if (shift) wasm.svj_show_shift(shift.from, shift.to, shift.progress);
    const ptr = wasm.svj_pose();
    pose.set(new Float32Array(wasm.memory.buffer, ptr, pose.length));
    return pose;
  };
}
