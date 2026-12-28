//! The studio's lift: four rams that come out of the floor under the jacking points of the tub. Sim moves them, geometry builds
//! them, sound needs to know when the wheels hang free. The page gives one number, 0 with the rams away .. 1 held up.
use crate::hardpoints::mirror;
use glam::Vec3;

/// Lower face of the rings in the tub's floor.
const POINT_Y: f32 = 0.1220;
/// Jacking points of the left side: front, rear. They follow the sill, which lies further in behind.
pub const POINTS: [Vec3; 2] = [Vec3::new(0.7236, POINT_Y, 0.480), Vec3::new(0.6700, POINT_Y, -0.250)];

/// The body goes up by this much.
pub const RISE: f32 = 0.150;
/// The wheels hang this much lower in the body then.
pub const DROOP: f32 = 0.028;
/// From the lower face of a pad to the top of its rubber: the pad stands on the floor in its rest pose.
pub const PAD: f32 = 0.034;
/// Drawn length of a ram; it is stretched to what stands out of the floor.
pub const RAM: f32 = 0.100;

/// Here the pads touch the car, and by here the ring in the floor has come up.
pub const TOUCH: f32 = 0.36;
const RING_UP: f32 = 0.06;
/// The pads carry the whole car once it is up by this much: from there on it rocks no more.
const CARRIED: f32 = 0.020;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lift {
    /// 0 .. 1 of the ring round each ram.
    pub ring: f32,
    /// Top of the pads above the floor.
    pub pad: f32,
    /// How far body and wheels are up, metres.
    pub body: f32,
    pub wheels: f32,
    /// 0 the car stands on its wheels .. 1 on the pads.
    pub carried: f32,
}

fn ease(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn at(lift: f32) -> Lift {
    let body = RISE * ease((lift - TOUCH) / (1.0 - TOUCH));
    Lift {
        ring: ease(lift / RING_UP),
        pad: POINT_Y * ease(lift / TOUCH) + body,
        body,
        // The springs give way first, and ever less.
        wheels: (body + DROOP * (-body / DROOP).exp_m1()).max(0.0),
        carried: ease(body / CARRIED),
    }
}

/// The four points, FL FR RL RR.
pub fn points() -> [Vec3; 4] {
    let [front, rear] = POINTS;
    [front, mirror(front, -1.0), rear, mirror(rear, -1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_up_without_a_step_and_never_back() {
        assert_eq!(at(0.0), Lift::default());
        let up = at(1.0);
        assert_eq!((up.ring, up.body, up.carried), (1.0, RISE, 1.0));
        assert!((up.body - up.wheels - DROOP).abs() < 5e-4);
        let mut last = at(0.0);
        for i in 1..=1000 {
            let now = at(i as f32 / 1000.0);
            for (a, b) in [(last.pad, now.pad), (last.body, now.body), (last.wheels, now.wheels), (last.carried, now.carried)] {
                assert!(b >= a, "{last:?} {now:?}");
            }
            assert!(now.pad - last.pad < 1e-3 && now.wheels - last.wheels < 1e-3, "{last:?} {now:?}");
            // The pads touch before anything moves, and stay there.
            assert!(now.body == 0.0 || (now.pad - now.body - POINT_Y).abs() < 1e-6);
            last = now;
        }
    }
}
