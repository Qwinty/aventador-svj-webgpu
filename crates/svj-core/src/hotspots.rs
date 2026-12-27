//! The seven curated facts of docs/INSPECT_FACTS.md, anchored in car space.
use glam::Vec3;

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectHotspotId {
    Monocoque = 0,
    PushrodSuspension = 1,
    L539V12 = 2,
    AlaWing = 3,
    IsrGearbox = 4,
    StartButton = 5,
    CcbBrakes = 6,
}

/// (id, key used in docs/INSPECT_FACTS.md, pin anchor)
pub const HOTSPOTS: [(InspectHotspotId, &str, Vec3); 7] = [
    (InspectHotspotId::Monocoque, "monocoque", Vec3::new(0.62, 0.42, 0.35)),
    (InspectHotspotId::PushrodSuspension, "pushrod_suspension", Vec3::new(0.24, 0.64, 1.35)),
    (InspectHotspotId::L539V12, "l539_v12", Vec3::new(0.03, 0.86, -0.92)),
    (InspectHotspotId::AlaWing, "ala_wing", Vec3::new(0.0, 1.10, -2.20)),
    (InspectHotspotId::IsrGearbox, "isr_gearbox", Vec3::new(0.0, 0.42, -0.25)),
    (InspectHotspotId::StartButton, "start_button", crate::hardpoints::START_BUTTON),
    (InspectHotspotId::CcbBrakes, "ccb_brakes", Vec3::new(0.95, 0.322, 1.35)),
];
