//! C ABI for the AudioWorklet. The caller owns the instance pointer; TypeScript copies the
//! `ControlState` words in, calls `svj_audio_process`, and reads samples and snapshot out.
use crate::Engine;
use svj_core::{AudioStateSnapshot, ControlState};

pub const MAX_BLOCK: usize = 128;

pub struct Instance {
    engine: Engine,
    control: ControlState,
    left: [f32; MAX_BLOCK],
    right: [f32; MAX_BLOCK],
}

#[no_mangle]
pub extern "C" fn svj_audio_new(sample_rate: f32) -> *mut Instance {
    Box::into_raw(Box::new(Instance {
        engine: Engine::new(sample_rate),
        control: ControlState::default(),
        left: [0.0; MAX_BLOCK],
        right: [0.0; MAX_BLOCK],
    }))
}

/// # Safety
/// `i` comes from `svj_audio_new`; the same holds for every function below.
#[no_mangle]
pub unsafe extern "C" fn svj_audio_control(i: *mut Instance) -> *mut ControlState {
    &raw mut (*i).control
}

/// # Safety
/// See `svj_audio_control`.
#[no_mangle]
pub unsafe extern "C" fn svj_audio_left(i: *mut Instance) -> *const f32 {
    (&raw const (*i).left).cast()
}

/// # Safety
/// See `svj_audio_control`.
#[no_mangle]
pub unsafe extern "C" fn svj_audio_right(i: *mut Instance) -> *const f32 {
    (&raw const (*i).right).cast()
}

/// Renders up to `MAX_BLOCK` frames and returns the address of the snapshot.
///
/// # Safety
/// See `svj_audio_control`.
#[no_mangle]
pub unsafe extern "C" fn svj_audio_process(i: *mut Instance, frames: usize) -> *const AudioStateSnapshot {
    let i = &mut *i;
    let n = frames.min(MAX_BLOCK);
    i.engine.process(&i.control, &mut i.left[..n], &mut i.right[..n]);
    i.engine.snapshot()
}
