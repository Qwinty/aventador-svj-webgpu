//! SharedArrayBuffer ABI. Every field is one or more 32-bit words, so TypeScript reads both
//! structs through Float32Array / Uint32Array views at the generated word offsets.
//!
//! SAB layout: `ControlState` at byte 0, `AudioStateSnapshot` at byte `SNAPSHOT_OFFSET`.
//! The snapshot is written by the audio thread under a seqlock: `seq` is odd while writing.
//! `ControlState` is written by the main thread only; torn reads of independent scalars are fine.
use bytemuck::{Pod, Zeroable};

pub const SNAPSHOT_OFFSET: usize = 512;
pub const SHARED_BYTES: usize = 1024;

macro_rules! words {
    ($(#[$doc:meta])* $name:ident { $($(#[$fd:meta])* $f:ident : $t:ident [$n:literal]),* $(,)? }) => {
        $(#[$doc])*
        #[repr(C)]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
        pub struct $name { $($(#[$fd])* pub $f: [$t; $n]),* }
        impl $name {
            /// (field, scalar type, word count), in memory order.
            pub const FIELDS: &'static [(&'static str, &'static str, usize)] =
                &[$((stringify!($f), stringify!($t), $n)),*];
        }
    };
}

words! {
    /// UI → audio + sim. Scalars are length-1 arrays so the layout table stays uniform.
    ControlState {
        /// 0..1 pedal.
        throttle: f32[1],
        brake: f32[1],
        /// Incremented once per paddle pull; the audio side acts on the change.
        shift_up_count: u32[1],
        shift_down_count: u32[1],
        /// Incremented to request a start (if stopped) or a stop (if running).
        start_stop_count: u32[1],
        /// 0 STRADA, 1 SPORT, 2 CORSA.
        drive_mode: u32[1],
        /// 1 = virtual dyno engaged (engine works against the load through the current gear).
        dyno_enabled: u32[1],
        /// 0..1 brake-load scale.
        dyno_load: f32[1],
        master_volume: f32[1],
        /// Camera in car space, for the 3-zone mix.
        listener_pos: f32[3],
        listener_forward: f32[3],
        /// 0 outside .. 1 seated in the cabin.
        in_cabin: f32[1],
        // Animated openings, already eased by the interaction layer: 0 rest .. 1 fully open.
        door: f32[2],
        engine_deck: f32[1],
        front_hood: f32[1],
        start_cover: f32[1],
        /// 0 released .. 1 pressed.
        start_button: f32[1],
        side_intake: f32[1],
        /// Flap openings: front L, front R, rear L, rear R.
        ala: f32[4],
        nose_lift: f32[1],
        /// Front road-wheel angle, radians, positive = turn left.
        steer: f32[1],
        xray: f32[1],
        /// 0 headphones (binaural), 1 loudspeakers.
        audio_output: u32[1],
        /// 0 dry .. 1 full room acoustics.
        room_amount: f32[1],
        /// 0 off .. 1 on: the lamps in the cabin, already faded by the interaction layer.
        cabin_light: f32[1],
        /// The studio's lift, see `lift`: 0 the car stands on its wheels .. 1 held up.
        lift: f32[1],
    }
}

words! {
    /// Audio thread → renderer, UI and sim.
    AudioStateSnapshot {
        seq: u32[1],
        /// 0 off, 1 cranking, 2 running, 3 stopping.
        engine_state: u32[1],
        /// 0..4π, see `crank`.
        crank_theta: f32[1],
        rpm: f32[1],
        throttle_effective: f32[1],
        /// −1 R, 0 N, 1..7; stored as i32 bits.
        gear: i32[1],
        /// 1 while the 50 ms ISR torque cut is active.
        shift_cut: f32[1],
        /// 0..1 progress of the current shift; 1 when idle.
        shift_progress: f32[1],
        /// Gross crank torque, Nm.
        torque: f32[1],
        power_kw: f32[1],
        /// Exhaust gas temperature at the collectors, K.
        exhaust_temp: f32[1],
        /// 0 muffled .. 1 bypass open.
        exhaust_valve: f32[1],
        /// 0..1, decaying; drives tailpipe flash.
        overrun_flash: f32[1],
        /// Bar, cylinders 1..12.
        cylinder_pressure: f32[12],
        /// Accumulated roller angle per wheel, radians, FL FR RL RR.
        wheel_angle: f32[4],
        road_speed_kmh: f32[1],
        /// Wheel travel, metres, positive = bump. FL FR RL RR.
        suspension_travel: f32[4],
        /// Body roll about the crank from torque reaction, radians.
        engine_roll: f32[1],
        /// Audio thread load, 0..1.
        dsp_load: f32[1],
        /// Seconds of audio rendered.
        time: f32[1],
        /// 0..4π: angle of the gearbox input shaft. It leaves the crank when the clutch opens.
        input_theta: f32[1],
        /// 0 open .. 1 closed.
        clutch: f32[1],
        /// How far the drive shafts are wound up, radians at the rear wheels: gearbox and final drive are ahead of them.
        shaft_twist: f32[1],
        /// Shift rods, see `gearbox`: -1 back .. 0 middle .. 1 forward. Two of them move at once in most shifts.
        shift_rods: f32[4],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_fit_the_shared_buffer() {
        assert!(size_of::<ControlState>() <= SNAPSHOT_OFFSET);
        assert!(SNAPSHOT_OFFSET + size_of::<AudioStateSnapshot>() <= SHARED_BYTES);
        let words = |f: &[(&str, &str, usize)]| f.iter().map(|x| x.2 * 4).sum::<usize>();
        assert_eq!(words(ControlState::FIELDS), size_of::<ControlState>());
        assert_eq!(words(AudioStateSnapshot::FIELDS), size_of::<AudioStateSnapshot>());
    }
}
