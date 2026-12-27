// Main-thread wasm instance that turns the shared state into part transforms.
import { PART_COUNT } from './generated/abi';
import type { ShownShift } from './slow';

interface Exports {
  memory: WebAssembly.Memory;
  svj_shared_ptr(): number;
  svj_show_shift(from: number, to: number, progress: number): void;
  svj_pose(): number;
}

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
