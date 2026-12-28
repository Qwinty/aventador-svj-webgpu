//! Mechanical hardpoints in rest-pose car space. Geometry builds to them and sim moves parts
//! about them, so the two never drift apart. LEFT (+X) side values; mirror X for the right.
//!
//! Values are fitted to refs/engineering photos and OEM diagrams, not factory data.
use crate::dims::*;
use glam::{Mat4, Vec2, Vec3};

pub const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
/// Mirror to the given side: `side` is +1 (left) or −1 (right).
pub fn mirror(p: Vec3, side: f32) -> Vec3 {
    Vec3::new(p.x * side, p.y, p.z)
}
/// Side sign for a corner index (FL, FR, RL, RR).
pub const fn corner_side(corner: usize) -> f32 {
    if corner % 2 == 0 { LEFT } else { RIGHT }
}

/// Inboard-damper suspension for one left corner.
#[derive(Clone, Copy, Debug)]
pub struct CornerHardpoints {
    pub hub: Vec3,
    /// Wishbone inboard pivots, fore and aft; the pivot axis runs through both.
    pub lower_inboard: [Vec3; 2],
    pub lower_ball: Vec3,
    pub upper_inboard: [Vec3; 2],
    pub upper_ball: Vec3,
    /// Pushrod lower end, on the lower wishbone.
    pub pushrod_outer: Vec3,
    /// Pushrod upper end, on the rocker.
    pub pushrod_inner: Vec3,
    pub rocker_pivot: Vec3,
    pub rocker_axis: Vec3,
    /// Damper eye on the rocker.
    pub damper_outer: Vec3,
    /// Damper eye on the chassis near the centreline.
    pub damper_inner: Vec3,
    /// Steering rack / LRS toe-link end, and its upright end.
    pub tie_inboard: Vec3,
    pub tie_outboard: Vec3,
    pub halfshaft_inboard: Vec3,
}

/// Dampers lie across the front bulkhead, just ahead of the axle line.
pub const FRONT: CornerHardpoints = CornerHardpoints {
    hub: v(FRONT_HUB_X, FRONT_HUB_Y, FRONT_AXLE_Z),
    lower_inboard: [v(0.330, 0.190, 1.500), v(0.330, 0.195, 1.180)],
    lower_ball: v(0.735, 0.185, 1.355),
    upper_inboard: [v(0.400, 0.455, 1.470), v(0.400, 0.445, 1.210)],
    upper_ball: v(0.710, 0.470, 1.335),
    pushrod_outer: v(0.640, 0.225, 1.350),
    pushrod_inner: v(0.470, 0.545, 1.350),
    rocker_pivot: v(0.405, 0.520, 1.350),
    rocker_axis: v(0.0, 0.0, 1.0),
    damper_outer: v(0.415, 0.610, 1.350),
    damper_inner: v(0.055, 0.625, 1.350),
    tie_inboard: v(0.340, 0.250, 1.500),
    tie_outboard: v(0.730, 0.250, 1.490),
    halfshaft_inboard: v(0.130, 0.290, 1.350),
};

/// Rear dampers lie across the tail end of the bay, BEHIND the V12 and high up, right under the cross
/// beam (real_l539_engine_2/4.jpg and standalone2.jpg are shot from the tail and show them nearest).
/// Inner bolts, spring seats and the outward fall of 8 degrees: solved from four photographs of the
/// open bay whose cameras were fitted to the body.
pub const REAR: CornerHardpoints = CornerHardpoints {
    hub: v(REAR_HUB_X, REAR_HUB_Y, REAR_AXLE_Z),
    lower_inboard: [v(0.300, 0.200, -1.180), v(0.300, 0.200, -1.560)],
    lower_ball: v(0.690, 0.195, -1.355),
    upper_inboard: [v(0.420, 0.475, -1.220), v(0.420, 0.480, -1.500)],
    upper_ball: v(0.665, 0.505, -1.365),
    pushrod_outer: v(0.590, 0.240, -1.392),
    pushrod_inner: v(0.505, 0.666, -1.386),
    rocker_pivot: v(0.435, 0.636, -1.386),
    rocker_axis: v(0.0, 0.0, 1.0),
    damper_outer: v(0.445, 0.731, -1.386),
    damper_inner: v(0.030, 0.790, -1.412),
    tie_inboard: v(0.310, 0.260, -1.600),
    tie_outboard: v(0.690, 0.265, -1.530),
    halfshaft_inboard: v(0.140, 0.300, -1.250),
};

/// Anti-roll bar, left half. The drop link hangs on a lug of the rocker and pushes the bar's arm (OEM 06 and 07).
#[derive(Clone, Copy, Debug)]
pub struct RollBar {
    /// Middle of the link's ball on the rocker, and of the one on the arm.
    pub rocker: Vec3,
    pub arm: Vec3,
    /// A point of the bar itself, which turns about X.
    pub axis: Vec3,
}
/// Front and rear.
pub const ROLL_BAR: [RollBar; 2] = [
    RollBar { rocker: v(0.445, 0.506, 1.414), arm: v(0.421, 0.390, 1.414), axis: v(0.0, 0.386, 1.519) },
    RollBar { rocker: v(0.475, 0.622, -1.450), arm: v(0.451, 0.538, -1.450), axis: v(0.0, 0.534, -1.555) },
];

/// Hardpoints of a corner mirrored to its own side.
pub fn corner(i: usize) -> CornerHardpoints {
    let s = corner_side(i);
    let mut c = if i < 2 { FRONT } else { REAR };
    for p in [
        &mut c.hub,
        &mut c.lower_ball,
        &mut c.upper_ball,
        &mut c.pushrod_outer,
        &mut c.pushrod_inner,
        &mut c.rocker_pivot,
        &mut c.damper_outer,
        &mut c.damper_inner,
        &mut c.tie_inboard,
        &mut c.tie_outboard,
        &mut c.halfshaft_inboard,
    ] {
        p.x *= s;
    }
    for p in c.lower_inboard.iter_mut().chain(c.upper_inboard.iter_mut()) {
        p.x *= s;
    }
    c
}

/// A hinge: rotate by `angle_deg * openness` about `axis` through `pivot` (right-hand rule).
#[derive(Clone, Copy, Debug)]
pub struct Hinge {
    pub pivot: Vec3,
    pub axis: Vec3,
    pub angle_deg: f32,
}

/// Scissor door, left. A +X axis raises the rear edge; the cant swings the door outward as it rises.
/// The right door mirrors: pivot.x and the axis' y and z flip sign.
/// Solved from `refs/engineering/photos/door_open_side_yellow.jpg`, where both doors stand open: the
/// photo gives y .688 z 1.027 at x .88 (±.013), axis (1, -.455, .033) (±.045), 60.5° (±.9). Close to
/// that, this pivot lets both the door and a real gooseneck arm pass the fender.
pub const DOOR_L: Hinge = Hinge {
    pivot: v(0.860, 0.716, 1.024),
    axis: v(0.905, -0.425, 0.009),
    angle_deg: 60.5,
};
/// The engine cover has no hinge: it unclips and lifts off, as on the real car.
/// How far the clips let it jump, and where it is when it leaves the picture: up and to the rear.
pub const COVER_JUMP: f32 = 0.010;
pub const COVER_AWAY: Vec3 = v(0.0, 5.5, -1.6);
/// Rear edge it tips about while only the front clips are free.
const COVER_REAR: Vec3 = v(0.0, 0.900, -1.950);
const COVER_LENGTH: f32 = 1.400;
/// Taken off, it is shrunk to a speck in the middle of the engine block: no ray and no pixel finds it.
pub const COVER_GONE: Vec3 = v(0.0, 0.330, -0.950);

/// Engine cover at `open` 0..1. Up to 0.07 the front clips let go, up to 0.14 the rear ones; from
/// 0.17 it rises, straight up for the first 0.35 m, which clears roof and wing. At 1 it is gone.
pub fn cover_pose(open: f32) -> Mat4 {
    if open > 0.9995 {
        return Mat4::from_translation(COVER_GONE) * Mat4::from_scale(Vec3::splat(1e-4));
    }
    let ease = |from: f32, to: f32| {
        let t = ((open - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let (front, rear) = (ease(0.0, 0.07), ease(0.06, 0.14));
    let rise = COVER_AWAY.y * ((open - 0.17) / 0.83).max(0.0).powf(2.4);
    let back = COVER_AWAY.z * ((rise - 0.35) / (COVER_AWAY.y - 0.35)).max(0.0).powi(2);
    let tip = Mat4::from_translation(COVER_REAR) * Mat4::from_rotation_x((rear - front) * COVER_JUMP / COVER_LENGTH) * Mat4::from_translation(-COVER_REAR);
    Mat4::from_translation(v(0.0, COVER_JUMP * rear + rise, back)) * tip
}
/// Front lid: a four-link hinge on each side at the windscreen end; the nose edge rises and the lid ends
/// up standing on its rear edge. Open pose and link positions are measured in three photographs whose
/// cameras were fitted to the body (LP 700-4 twice, S; 86 degrees +-1, about 8 mm); the proportions of the
/// links are those of the real part.
pub struct HoodHinge {
    /// Middle of the hinge, left; the right one mirrors.
    pub x: f32,
    /// (y, z) of the pivots on the car, front and rear link.
    pub base: [Vec2; 2],
    /// (y, z) of the pivots on the lid, lid shut.
    pub lid: [Vec2; 2],
    pub angle_deg: f32,
}
pub const HOOD: HoodHinge = HoodHinge {
    x: 0.507,
    base: [Vec2::new(0.6671, 1.7579), Vec2::new(0.6573, 1.6766)],
    lid: [Vec2::new(0.7379, 1.5706), Vec2::new(0.7269, 1.5219)],
    angle_deg: 86.2,
};
/// Gas strut of the lid, left side only: ball on the car, ball on the lid (lid shut).
pub const HOOD_STRUT: [Vec3; 2] = [v(0.554, 0.623, 1.894), v(0.551, 0.6996, 1.671)];

/// Lid and its links at `open` 0..1: the lid, the front links, the rear links. The lid turns evenly.
pub fn hood_pose(open: f32) -> [Mat4; 3] {
    if open <= 0.0 {
        return [Mat4::IDENTITY; 3];
    }
    let phi = (HOOD.angle_deg * open).to_radians();
    // Nose up, in (y, z).
    let (s, c) = phi.sin_cos();
    let turn = |p: Vec2| Vec2::new(c * p.x + s * p.y, c * p.y - s * p.x);
    let ([a, b], [c0, d0]) = (HOOD.base, HOOD.lid);
    // The front pivot of the lid lies on a circle about its own base, and, taken back by the bar between the
    // lid's pivots, on one about the rear base.
    let to = b - turn(d0 - c0) - a;
    let along = (to.length_squared() + c0.distance_squared(a) - d0.distance_squared(b)) / (2.0 * to.length());
    let across = (c0.distance_squared(a) - along * along).max(0.0).sqrt();
    let front = a + to.normalize() * along + to.normalize().perp() * across;
    let rear = front + turn(d0 - c0);
    let lid = Mat4::from_translation(v(0.0, front.x, front.y)) * Mat4::from_rotation_x(-phi) * Mat4::from_translation(v(0.0, -c0.x, -c0.y));
    let link = |base: Vec2, rest: Vec2, now: Vec2| {
        let angle = (rest - base).angle_to(now - base);
        Mat4::from_translation(v(0.0, base.x, base.y)) * Mat4::from_rotation_x(angle) * Mat4::from_translation(v(0.0, -base.x, -base.y))
    };
    [lid, link(a, c0, front), link(b, d0, rear)]
}
/// ALA flaps hinge on their leading edges, the rear ones in the channel under the foot of the fin.
pub const ALA_FRONT_L: Hinge = Hinge { pivot: v(0.560, 0.200, 2.200), axis: v(1.0, 0.0, 0.0), angle_deg: 38.0 };
pub const ALA_REAR_L: Hinge = Hinge { pivot: v(0.060, 0.8720, -1.7860), axis: v(1.0, 0.0, 0.0), angle_deg: -42.0 };
/// Side intake scoop on the rear haunch, hinged along its outer edge.
pub const SIDE_INTAKE_L: Hinge = Hinge { pivot: v(0.811, 0.9135, -1.350), axis: v(0.137, 0.014, 0.990), angle_deg: -14.0 };

/// Gas strut of the door: chassis ball joint, then the ball joint on the moving panel (rest pose).
/// The door's strut stands on the sill behind the fender edge and pushes the hinge arm.
pub const DOOR_STRUT_L: [Vec3; 2] = [v(0.878, 0.312, 0.880), v(0.8806, 0.621, 0.9883)];

/// Red start cover hinges at its forward edge on the centre console.
pub const START_COVER: Hinge = Hinge { pivot: v(0.0, 0.5766, 0.4283), axis: v(1.0, 0.0, 0.0), angle_deg: 78.0 };
pub const START_BUTTON: Vec3 = v(0.0, 0.5675, 0.4022);
/// Steering wheel centre and column axis (pointing at the driver, 17 degrees). Solved from photographs of four cars.
pub const STEERING_WHEEL: Vec3 = v(0.380, 0.750, 0.472);
pub const STEERING_AXIS: Vec3 = v(0.0, 0.2924, -0.9563);
pub const STEERING_RATIO: f32 = 11.0;
/// Middles of the two universal joints between column and rack, and the axis of the rack's pinion, pointing at the
/// column. NO PHOTOGRAPH shows this shaft: the route is a guess, the straight way through the free room between the
/// tub's upper tube and the driveshaft.
pub const STEERING_JOINTS: [Vec3; 2] = [v(0.380, 0.5604, 1.0920), v(0.1630, 0.3300, 1.4370)];
pub const PINION_AXIS: Vec3 = v(0.3124, 0.7054, -0.6349);
pub const DRIVER_EYE: Vec3 = v(0.379, 0.945, -0.040);

/// ISR gearbox: shafts parallel to Z, forward of the V12, inside the tunnel.
pub const CLUTCH_Z: f32 = -0.540;
pub const GEARBOX_FRONT_Z: f32 = 0.080;
pub const INPUT_SHAFT: [f32; 2] = [0.0, 0.300];
/// Output shaft under the input shaft; also the prop-shaft line to the front differential. As low as the wheel of first gear
/// and the casing round it can stand over the closed floor (y 0.1254) with 5 mm of air while the engine rolls.
pub const OUTPUT_SHAFT: [f32; 2] = [0.0, 0.2105];
pub const FRONT_DIFF: Vec3 = v(0.0, 0.290, 1.350);
/// Front axle drive: coupling and differential in one case (parts diagrams 409 01, 409 02 and 521 01). Its axis is the
/// pinion line of the differential: the prop shaft climbs 80 mm to it. Z is the middle of its rear flange.
pub const HALDEX: Vec3 = v(FRONT_DIFF.x, FRONT_DIFF.y, 0.900);
/// Axis of the rear crown wheel, across the car under the crank; drop gears lead up to the driveshafts.
pub const REAR_FINAL_DRIVE: Vec3 = v(0.0, REAR_PINION[1], -1.265);
/// Open shaft along the engine's right side to the rear differential (parts diagram 521 02), parallel to Z: x, y. It passes
/// between the starter ring and the tub's tunnel, which stands 160 mm from the middle: further out there is no way through.
pub const REAR_SHAFT: [f32; 2] = [-0.112, 0.189];
/// Its ends inside the bell housing and inside the snout of the differential.
pub const REAR_SHAFT_Z: [f32; 2] = [-0.505, -1.170];
/// Wheel between the gearbox output and that shaft, half way.
pub const REAR_STEP_IDLER: [f32; 2] = [0.5 * (OUTPUT_SHAFT[0] + REAR_SHAFT[0]), 0.5 * (OUTPUT_SHAFT[1] + REAR_SHAFT[1])];
/// Bevel pinion of the rear axle, beside the shaft that drives it.
pub const REAR_PINION: [f32; 2] = [-0.060, 0.205];
/// Coolant pump on the engine's left flank at the clutch end: axis of its long shaft (x, y), and Z of the pump's tail face
/// and of the boss on the engine's tail that drives the shaft (parts diagram 121 01).
pub const COOLANT_PUMP: [f32; 2] = [0.150, 0.345];
pub const COOLANT_PUMP_Z: [f32; 2] = [-0.790, -1.135];
/// Flexible pieces of hose between the rolling engine and what is fixed to the car: end on the engine, end on the car.
/// Oil: suction of the pump, scavenge left, scavenge right.
pub const OIL_HOSES: [[Vec3; 2]; 3] = [
    [v(0.125, 0.365, -1.500), v(0.125, 0.365, -1.642)],
    [v(0.168, 0.402, -1.500), v(0.130, 0.410, -1.642)],
    [v(-0.130, 0.385, -1.500), v(-0.120, 0.385, -1.642)],
];
/// Lower coolant hoses of the side radiators, left and right.
pub const COOLANT_HOSES: [[Vec3; 2]; 2] = [
    [v(0.205, 0.300, -0.745), v(0.330, 0.285, -0.790)],
    [v(-0.156, 0.300, -0.828), v(-0.300, 0.285, -0.829)],
];
/// Ends of the left exhaust flex joint: the first moves with the engine, the second is fixed.
pub const EXHAUST_FLEX_L: [Vec3; 2] = [v(0.274, 0.459, -1.385), v(0.262, 0.459, -1.461)];
/// Twin titanium tailpipe tips, left.
/// Triangulated from five photographs of the car.
pub const TAILPIPE_L: Vec3 = v(0.285, 0.620, -2.271);

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    fn swing(h: Hinge, p: Vec3) -> Vec3 {
        h.pivot + Quat::from_axis_angle(h.axis.normalize(), h.angle_deg.to_radians()) * (p - h.pivot)
    }

    #[test]
    fn hinges_open_the_right_way() {
        let door_tail = swing(DOOR_L, v(0.95, 0.55, -0.30));
        assert!(door_tail.y > 1.4, "door rear edge rises: {door_tail}");
        assert!(door_tail.x > 0.95, "and leans outward: {door_tail}");
        assert!(swing(START_COVER, v(0.0, 0.557, 0.381)).y > 0.60);
    }

    #[test]
    fn the_front_lid_hangs_on_its_links() {
        assert_eq!(hood_pose(0.0)[0], Mat4::IDENTITY);
        let mut last = hood_pose(1e-4);
        assert!(last.iter().all(|m| m.abs_diff_eq(Mat4::IDENTITY, 2e-3)), "starts shut");
        for i in 1..=100 {
            let now = hood_pose(i as f32 / 100.0);
            for k in 0..2 {
                let p = v(HOOD.x, HOOD.lid[k].x, HOOD.lid[k].y);
                let (lid, link) = (now[0].transform_point3(p), now[1 + k].transform_point3(p));
                assert!(lid.distance(link) < 2e-5, "joint {k} opens at {i} %: {}", lid.distance(link));
                assert!(lid.distance(last[0].transform_point3(p)) < 0.008, "no jump at {i} %");
            }
            last = now;
        }
        // Nose edge and rear edge, open: measured y 1.52 z 1.95 and y .86 z 1.69.
        assert!(last[0].transform_point3(v(0.0, 0.559, 2.266)).distance(v(0.0, 1.54, 1.94)) < 0.03);
        assert!(last[0].transform_point3(v(0.0, 0.769, 1.590)).distance(v(0.0, 0.875, 1.70)) < 0.03);
    }

    #[test]
    fn the_engine_cover_lifts_off() {
        let corners = [v(0.5, 1.04, -1.05), v(-0.29, 1.115, -0.56), v(0.7, 0.875, -1.889)];
        assert_eq!(cover_pose(0.0), Mat4::IDENTITY);
        for p in corners {
            let path: Vec<Vec3> = (0..=999).map(|k| cover_pose(k as f32 / 1000.0).transform_point3(p)).collect();
            assert!(path.windows(2).all(|w| w[1].y >= w[0].y - 1e-6), "it never sinks");
            for q in path.iter().filter(|q| q.y < p.y + 0.35) {
                assert!((q.z - p.z).abs() < 0.0020, "straight up: {q}");
            }
            assert!(path[999].y > p.y + 5.4);
            assert!(cover_pose(1.0).transform_point3(p).distance(COVER_GONE) < 0.0005);
        }
    }

    #[test]
    fn dampers_are_horizontal_and_transverse() {
        for c in [FRONT, REAR] {
            let d = (c.damper_outer - c.damper_inner).normalize();
            // The rear pair falls outwards by 8 degrees.
            assert!(d.x.abs() > 0.985, "{d}");
        }
    }
}

/// Middle plane of the brake discs, front and rear, outboard of the hub's centre.
pub const ROTOR_PLANE: [f32; 2] = [-0.005, 0.008];
/// Air between a pad and its disc while the brake is off.
pub const PAD_AIR: f32 = 0.0004;
/// Spindles of the throttle plates run along the car: middle of the foremost plate of bank A and of bank B, and how far
/// back the second plate stands.
pub const THROTTLE_SPINDLE: [Vec3; 2] = [v(0.258, 0.807, -0.675), v(-0.200, 0.807, -0.675)];
pub const THROTTLE_PITCH: f32 = 0.335;
/// Exhaust valve in the left side pipe of the silencer, after photographs of the loose SVJ part: its middle, the way the
/// gas runs, and half the length of the piece of pipe it replaces.
pub const EXHAUST_VALVE: Vec3 = v(0.2696, 0.5196, -1.8073);
pub const EXHAUST_VALVE_WAY: Vec3 = v(0.0853, 0.4456, -0.8912);
pub const EXHAUST_VALVE_HALF: f32 = 0.0240;
