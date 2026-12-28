//! Double-wishbone, pushrod and rocker kinematics. Every joint is "a point on a circle at a fixed
//! distance from another point", which has a closed form, so rods keep their length exactly.
//! Only the lower wishbone angle is searched for, until the hub sits at the wanted height.
use crate::rotate_about;
use svj_core::glam::{Affine3A, Mat4, Quat, Vec3};
use svj_core::hardpoints::{self as hp, CornerHardpoints};

/// Inboard spring seat (front, rear), from the chassis damper eye, and outboard seat, from the
/// rocker eye. The damper geometry is built to the same numbers.
pub const SPRING_SEAT_BODY: [f32; 2] = [0.165, 0.230];
pub const SPRING_SEAT_ROD: f32 = 0.062;

/// Distance of the outer driveshaft joint from the hub centre, front and rear.
pub const OUTER_JOINT: [f32; 2] = [0.135, 0.100];

/// Centre of the outer driveshaft joint at rest, on the wheel's own axis. At the front it lies next
/// to the steering axis, so the shaft hardly moves when the wheel steers.
pub fn outer_joint(corner: usize) -> Vec3 {
    hp::corner(corner).hub - Vec3::X * hp::corner_side(corner) * OUTER_JOINT[corner / 2]
}

/// Rotation, taken nearest to rest, that swings `p` about the axis until it is `distance` from
/// `target`. Clamps to the closest reachable position.
fn swing_to_distance(pivot: Vec3, axis: Vec3, p: Vec3, target: Vec3, distance: f32) -> f32 {
    let axis = axis.normalize();
    let centre = pivot + axis * (p - pivot).dot(axis);
    let r1 = p - centre;
    let r2 = axis.cross(r1);
    let off = centre - target;
    let (a, b) = (2.0 * off.dot(r1), 2.0 * off.dot(r2));
    let c = distance * distance - off.length_squared() - r1.length_squared();
    let mid = b.atan2(a);
    let half = (c / a.hypot(b)).clamp(-1.0, 1.0).acos();
    let wrap = |x: f32| (x + core::f32::consts::PI).rem_euclid(core::f32::consts::TAU) - core::f32::consts::PI;
    let (lo, hi) = (wrap(mid - half), wrap(mid + half));
    let mut angle = if lo.abs() < hi.abs() { lo } else { hi };
    // acos loses digits in f32; two Newton steps put them back.
    for _ in 0..2 {
        let (sin, cos) = angle.sin_cos();
        let way = off + r1 * cos + r2 * sin;
        let slope = 2.0 * way.dot(r2 * cos - r1 * sin);
        if slope.abs() > 1e-4 {
            angle -= ((way.length_squared() - distance * distance) / slope).clamp(-1e-2, 1e-2);
        }
    }
    angle
}

/// Rigid motion that carries `from` onto `to` and turns the rod direction with it, without roll.
pub fn carry(from: Vec3, from_far: Vec3, to: Vec3, to_far: Vec3) -> Mat4 {
    let (a, b) = ((from_far - from).normalize(), (to_far - to).normalize());
    // glam's from_rotation_arc snaps to identity below about 0.7 mrad, which opens joints by 0.2 mm.
    let turn = Quat::from_vec4(a.cross(b).extend(1.0 + a.dot(b))).normalize();
    Mat4::from_translation(to) * Mat4::from_quat(turn) * Mat4::from_translation(-from)
}

/// A telescope between two joints: the part fixed to `a` and the part fixed to `b`.
pub fn telescope(rest: [Vec3; 2], now: [Vec3; 2]) -> [Mat4; 2] {
    [carry(rest[0], rest[1], now[0], now[1]), carry(rest[1], rest[0], now[1], now[0])]
}

/// Transforms of one corner in body space.
pub struct Corner {
    pub upright: Mat4,
    pub lower: Mat4,
    pub upper: Mat4,
    pub pushrod: Mat4,
    pub rocker: Mat4,
    pub damper: [Mat4; 2],
    pub spring: Mat4,
    pub tie: Mat4,
    /// Drop link and this side's half of the anti-roll bar.
    pub link: Mat4,
    pub bar: Mat4,
    /// Halfshaft before it spins; the inboard joint plunges.
    pub halfshaft: Mat4,
}

struct Knuckle {
    lower: Mat4,
    upper: Mat4,
    upright: Affine3A,
}

fn knuckle(h: &CornerHardpoints, angle: f32, rack: f32) -> Knuckle {
    let lower = rotate_about(h.lower_inboard[0], h.lower_inboard[1] - h.lower_inboard[0], angle);
    let ball = lower.transform_point3(h.lower_ball);
    let upper_axis = h.upper_inboard[1] - h.upper_inboard[0];
    let swing = swing_to_distance(h.upper_inboard[0], upper_axis, h.upper_ball, ball, h.upper_ball.distance(h.lower_ball));
    let upper = rotate_about(h.upper_inboard[0], upper_axis, swing);
    let kingpin = upper.transform_point3(h.upper_ball) - ball;
    let tilt = carry(h.lower_ball, h.upper_ball, ball, ball + kingpin);
    let inboard = h.tie_inboard + Vec3::X * rack;
    let steer = swing_to_distance(
        ball,
        kingpin,
        tilt.transform_point3(h.tie_outboard),
        inboard,
        h.tie_inboard.distance(h.tie_outboard),
    );
    Knuckle { lower, upper, upright: Affine3A::from_mat4(rotate_about(ball, kingpin, steer) * tilt) }
}

/// Heading change of the wheel, radians, positive to the left.
fn heading(k: &Knuckle) -> f32 {
    let axle = k.upright.transform_vector3(Vec3::X);
    (-axle.z).atan2(axle.x)
}

/// Rack displacement along +X that turns an axle's two wheels by `angle` on average.
pub fn rack_for(axle: usize, angle: f32) -> f32 {
    if angle == 0.0 {
        return 0.0;
    }
    let ends = [hp::corner(axle * 2), hp::corner(axle * 2 + 1)];
    let mean = |rack: f32| 0.5 * (heading(&knuckle(&ends[0], 0.0, rack)) + heading(&knuckle(&ends[1], 0.0, rack)));
    // Offset steering arm times the angle is already close.
    let arm = ends[0].tie_outboard.z - ends[0].lower_ball.z;
    let mut rack = arm * angle.sin();
    for _ in 0..4 {
        let step = 1e-3;
        let slope = (mean(rack + step) - mean(rack - step)) / (2.0 * step);
        rack -= (mean(rack) - angle) / slope;
    }
    rack
}

/// Solve corner `i` so that the hub, seen through `body`, stands at its rest height plus `up`. `inner_joint` is where the inner
/// joint of its driveshaft stands: the rear final drive rolls with the engine.
pub fn solve(i: usize, body: &Mat4, rack: f32, up: f32, inner_joint: Vec3) -> Corner {
    let h = hp::corner(i);
    let height = |k: &Knuckle| body.transform_point3(k.upright.transform_point3(h.hub)).y - h.hub.y - up;
    let mut angle = 0.0;
    let mut k = knuckle(&h, angle, rack);
    let mut miss = height(&k);
    for _ in 0..8 {
        if miss.abs() < 1e-7 {
            break;
        }
        let step = 1e-3;
        let slope = (height(&knuckle(&h, angle + step, rack)) - height(&knuckle(&h, angle - step, rack))) / (2.0 * step);
        angle -= (miss / slope).clamp(-0.1, 0.1);
        k = knuckle(&h, angle, rack);
        miss = height(&k);
    }

    let pushrod_outer = k.lower.transform_point3(h.pushrod_outer);
    let length = h.pushrod_outer.distance(h.pushrod_inner);
    let turn = swing_to_distance(h.rocker_pivot, h.rocker_axis, h.pushrod_inner, pushrod_outer, length);
    let rocker = rotate_about(h.rocker_pivot, h.rocker_axis, turn);
    let pushrod_inner = rocker.transform_point3(h.pushrod_inner);
    let eye = rocker.transform_point3(h.damper_outer);
    let damper = telescope([h.damper_inner, h.damper_outer], [h.damper_inner, eye]);

    let along = h.damper_outer - h.damper_inner;
    let rest_length = along.length();
    let dir = along / rest_length;
    let inboard = SPRING_SEAT_BODY[i / 2];
    let seats = inboard + SPRING_SEAT_ROD;
    let squeeze = (h.damper_inner.distance(eye) - seats) / (rest_length - seats);
    let seat = h.damper_inner + dir * inboard;
    let spring = damper[0] * stretch(seat, dir, squeeze);

    // The rocker's lug takes the drop link along, the link the arm of the bar.
    let r = hp::ROLL_BAR[i / 2];
    let [lug, arm] = [r.rocker, r.arm].map(|p| hp::mirror(p, hp::corner_side(i)));
    let held = rocker.transform_point3(lug);
    let bar = rotate_about(r.axis, Vec3::X, swing_to_distance(r.axis, Vec3::X, arm, held, lug.distance(arm)));

    let upright = Mat4::from(k.upright);
    let joint = outer_joint(i);
    Corner {
        upright,
        lower: k.lower,
        upper: k.upper,
        pushrod: carry(h.pushrod_outer, h.pushrod_inner, pushrod_outer, pushrod_inner),
        rocker,
        link: carry(lug, arm, held, bar.transform_point3(arm)),
        bar,
        damper,
        spring,
        tie: carry(h.tie_inboard, h.tie_outboard, h.tie_inboard + Vec3::X * rack, upright.transform_point3(h.tie_outboard)),
        halfshaft: carry(joint, h.halfshaft_inboard, upright.transform_point3(joint), inner_joint),
    }
}

/// Scale by `k` along the unit vector `dir`, keeping `origin` in place.
fn stretch(origin: Vec3, dir: Vec3, k: f32) -> Mat4 {
    let d = dir * (k - 1.0);
    let m = Mat4::from_cols(
        (Vec3::X + d * dir.x).extend(0.0),
        (Vec3::Y + d * dir.y).extend(0.0),
        (Vec3::Z + d * dir.z).extend(0.0),
        Vec3::ZERO.extend(1.0),
    );
    Mat4::from_translation(origin) * m * Mat4::from_translation(-origin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outer_joint_stays_near_the_steering_axis() {
        for i in 0..4 {
            let h = hp::corner(i);
            let j = outer_joint(i);
            // Close to the steering axis: a steered wheel barely moves the joint.
            let (a, b) = (h.lower_ball, h.upper_ball);
            let axis = a + (b - a) * ((j.y - a.y) / (b.y - a.y));
            assert!(axis.distance(j) < 0.075, "corner {i}: {} m from the steering axis", axis.distance(j));
        }
    }
}
