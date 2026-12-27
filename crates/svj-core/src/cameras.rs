//! The 13 fixed Gauntlet cameras (docs/GAUNTLET.md §8), 16:9, matched to refs/lookdev framing.
//! Coordinator-tuned until `best-g6` was tagged, fixed afterwards. Changed once since, before round 2: `cam_cockpit`
//! showed more haunch than cabin, and `cam_driver` was added. Both builds of a round are pictured with the same list.
use glam::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub name: &'static str,
    pub eye: Vec3,
    pub target: Vec3,
    pub fov_y_deg: f32,
    /// Openings the shot needs, applied by the capture harness.
    pub doors: f32,
    pub deck: f32,
    pub xray: f32,
}

const fn cam(name: &'static str, eye: [f32; 3], target: [f32; 3], fov_y_deg: f32) -> Camera {
    Camera {
        name,
        eye: Vec3::from_array(eye),
        target: Vec3::from_array(target),
        fov_y_deg,
        doors: 0.0,
        deck: 0.0,
        xray: 0.0,
    }
}

/// Up is +Y except `cam_top`, whose view direction is −Y: there up is −X (nose points image-left).
pub const CAMERAS: [Camera; 13] = [
    cam("cam_front_34", [5.60, 1.45, 6.10], [0.00, 0.34, 0.05], 22.0),
    cam("cam_rear_34", [-5.30, 1.50, -6.30], [0.00, 0.38, -0.10], 22.0),
    cam("cam_side", [13.50, 0.95, 0.03], [0.00, 0.42, 0.03], 14.3),
    cam("cam_front", [0.00, 0.95, 10.50], [0.00, 0.62, 0.00], 15.6),
    cam("cam_rear", [0.00, 1.10, -10.30], [0.00, 0.67, 0.00], 14.4),
    cam("cam_top", [0.00, 11.50, 0.03], [0.00, 0.00, 0.03], 18.6),
    Camera { doors: 1.0, ..cam("cam_doors_open", [5.60, 1.55, 6.10], [0.00, 0.60, 0.05], 24.0) },
    cam("cam_macro_paint", [1.42, 0.98, 2.62], [0.74, 0.52, 1.95], 22.0),
    cam("cam_wheel", [-3.60, 0.62, -1.90], [-0.90, 0.42, -1.33], 20.0),
    Camera { deck: 1.0, ..cam("cam_engine", [-2.60, 2.20, -4.30], [-0.05, 0.72, -1.25], 24.0) },
    Camera { doors: 1.0, ..cam("cam_cockpit", [1.75, 1.28, -0.26], [0.50, 0.60, 0.29], 47.0) },
    Camera { doors: 1.0, ..cam("cam_driver", [0.370, 0.955, -0.170], [0.300, 0.735, 0.550], 58.0) },
    Camera { xray: 1.0, ..cam("cam_xray", [5.60, 1.90, 5.60], [0.00, 0.38, -0.05], 22.0) },
];

pub fn by_name(name: &str) -> Option<&'static Camera> {
    CAMERAS.iter().find(|c| c.name == name)
}
