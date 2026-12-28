//! A part is the unit of rigid motion, visibility and raycast picking.

/// How the X-ray / cutaway mode treats a part.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XrayRole {
    /// Fades into emerald Fresnel glass.
    GlassShell = 0,
    /// Castings: fade to faint clear glass so the internals read.
    GlassCasing = 1,
    /// Always opaque.
    Opaque = 2,
    /// Drawn only when x-ray > 0.
    XrayOnly = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PartId(pub u16);
pub const PART_COUNT: usize = 284;

macro_rules! parts {
    ($($id:literal * $n:literal $name:ident $role:ident),* $(,)?) => {
        #[allow(non_upper_case_globals)]
        impl PartId {
            $(pub const $name: PartId = PartId($id);)*
            /// (first id, count, name, role). Array parts are indexed from their first id.
            pub const TABLE: &'static [(u16, u16, &'static str, XrayRole)] =
                &[$(($id, $n, stringify!($name), XrayRole::$role)),*];
        }
    };
}

parts! {
    // Static groups
    0 * 1 ShellStatic GlassShell,
    1 * 1 GlazingStatic GlassShell,
    2 * 1 UnderbodyStatic GlassShell,
    3 * 1 MonocoqueStatic GlassCasing,
    4 * 1 InteriorStatic Opaque,
    5 * 1 EngineExternal GlassCasing,     // plenums, X-brace, hoses, ancillaries
    6 * 1 EngineCasing GlassCasing,       // block, heads, covers
    7 * 1 EngineInternalStatic XrayOnly,  // liners, bearing caps, guides
    8 * 1 GearboxCasing GlassCasing,
    9 * 1 ExhaustStatic Opaque,           // headers, cats, silencer, tips
    10 * 1 SuspensionStatic Opaque,       // subframes, damper brackets
    11 * 1 LampStatic Opaque,
    12 * 1 RearWingStatic Opaque,
    13 * 1 DrivelineStatic GlassCasing,        // diff housings
    14 * 1 TestRig Opaque,
    15 * 1 EngineBayTrim GlassShell,      // bay liners and shrouds
    // Hinged and driven body parts
    16 * 1 DoorL GlassShell,
    17 * 1 DoorR GlassShell,
    18 * 1 EngineDeck GlassShell,
    19 * 1 FrontHood GlassShell,
    20 * 1 AlaFrontL Opaque,
    21 * 1 AlaFrontR Opaque,
    22 * 1 AlaRearL Opaque,
    23 * 1 AlaRearR Opaque,
    24 * 1 SideIntakeL GlassShell,
    25 * 1 SideIntakeR GlassShell,
    26 * 2 DoorStrutBody Opaque,          // L, R
    28 * 2 DoorStrutRod Opaque,
    // ABI 7: the front lid has one gas strut, on the car's left; the links of both hinges move alike
    30 * 1 HoodStrutBody Opaque,
    31 * 1 HoodStrutRod Opaque,
    32 * 1 HoodLinkFront Opaque,
    33 * 1 HoodLinkRear Opaque,
    34 * 1 StartCover Opaque,
    35 * 1 StartButton Opaque,
    36 * 1 SteeringWheel Opaque,
    37 * 1 PaddleDown Opaque,
    38 * 1 PaddleUp Opaque,
    39 * 1 ThrottlePedal Opaque,
    // Corners, always FL, FR, RL, RR
    40 * 4 WheelSpin Opaque,              // rim, tyre, rotor, hat, centre lock
    44 * 4 Upright Opaque,                // steers and travels: upright, caliper, hub carrier
    48 * 4 LowerWishbone Opaque,
    52 * 4 UpperWishbone Opaque,
    56 * 4 Pushrod Opaque,
    60 * 4 Rocker Opaque,
    64 * 4 DamperBody Opaque,             // pivots at the inboard mount
    68 * 4 DamperRod Opaque,              // follows the rocker
    72 * 4 Spring Opaque,                 // scales along the damper axis
    76 * 4 Halfshaft Opaque,
    80 * 4 TieRod Opaque,
    // Crank train
    84 * 1 Crankshaft XrayOnly,
    85 * 4 Camshaft XrayOnly,             // A intake, A exhaust, B intake, B exhaust
    89 * 12 Piston XrayOnly,
    101 * 12 Conrod XrayOnly,
    113 * 12 IntakeValves XrayOnly,       // both valves of a cylinder move together
    125 * 12 ExhaustValves XrayOnly,
    // Gearbox and driveline
    137 * 1 ClutchFlywheel XrayOnly,
    138 * 1 GearInputShaft XrayOnly,
    139 * 1 GearOutputShaft XrayOnly,
    140 * 8 GearIdler XrayOnly,           // R, 1..7 on the output shaft
    148 * 4 ShiftRod XrayOnly,
    152 * 1 PropShaft Opaque,
    153 * 1 FrontDiffInternals XrayOnly,
    154 * 1 SteeringRack Opaque,
    155 * 1 HaldexClutch XrayOnly,
    156 * 1 TunnelTrim GlassCasing,       // ABI 5: cabin lining and armrest over the gearbox
    // ABI 16: the studio's lift, all four rams of it alike. It belongs to the floor and not to the car.
    157 * 1 LiftRing Opaque,
    158 * 1 LiftRam Opaque,               // stretched to what stands out of the floor
    159 * 1 LiftPad Opaque,
    // ABI 3
    160 * 1 ReverseIdler XrayOnly,        // third gear of reverse
    161 * 1 HaldexCasing GlassCasing,     // rear half of the front axle's case
    162 * 1 FrontInputShaft XrayOnly,     // Haldex output with the front bevel pinion
    163 * 5 RearFinalDrive XrayOnly,      // crown wheel, side shafts L R, axle gears L R
    168 * 5 AccessoryDrive Opaque,        // pump, crank, alternator, compressor pulley, belt
    173 * 12 TimingChain XrayOnly,        // per bank three wraps (crank first), then the three runs
    185 * 12 IntakeFollowers XrayOnly,    // both fingers of a cylinder pivot together
    197 * 12 ExhaustFollowers XrayOnly,
    209 * 1 ExhaustHeaders Opaque,        // headers and catalysts: roll with the engine
    210 * 2 ExhaustFlex Opaque,           // L, R: braided joint between engine and silencer
    // ABI 11: what leaves the car in pieces when the body goes. All of them stand still on the body.
    212 * 1 NoseSkin GlassShell,          // bumper, splitter, front trunk
    213 * 2 FenderSkin GlassShell,        // L, R
    215 * 2 FlankSkin GlassShell,         // L, R: sill and rear quarter in one
    217 * 1 RoofSkin GlassShell,          // with the pillars and the wall behind the seats
    218 * 1 TailSkin GlassShell,          // panel, mesh, bumper, diffuser
    219 * 1 TailLamps Opaque,
    220 * 1 BayLiner GlassShell,          // side rails, foil, tray and brace of the engine bay
    221 * 1 Tub GlassCasing,              // the carbon of the monocoque; its frames are MonocoqueStatic
    222 * 1 TubTunnel GlassCasing,
    // ABI 12: what used to stand still. Corners FL, FR, RL, RR
    223 * 4 AntiRollBar Opaque,           // each half turns with its own arm; the bar is round, so the twist shows nowhere
    227 * 4 DropLink Opaque,
    231 * 1 SteeringShaft Opaque,         // between the two universal joints
    232 * 1 SteeringPinion Opaque,
    233 * 1 SteeringJointUpper Opaque,    // crosses of the joints
    234 * 1 SteeringJointLower Opaque,
    235 * 1 ThrottlePlateA XrayOnly,      // both plates of a bank turn about one line; shut in between lobe and elbow
    236 * 1 ThrottlePlateB XrayOnly,
    237 * 2 ExhaustFlap Opaque,           // L, R: plate, spindle, lever
    239 * 2 ExhaustRod Opaque,
    241 * 1 BrakePedal Opaque,
    242 * 4 BrakePads Opaque,
    246 * 1 ClutchDiscs XrayOnly,         // turn with the gearbox input
    247 * 1 ClutchPlate XrayOnly,         // pressure plate: turns with the crank and lifts off
    248 * 1 DriveFlangeRear Opaque,       // gearbox output to propeller shaft
    249 * 1 DriveFlangeFront Opaque,      // propeller shaft to front axle
    250 * 2 FrontAxleFlange Opaque,       // L, R: outputs of the front differential with the inner driveshaft joints
    252 * 1 ExhaustValve GlassCasing,     // bodies of both exhaust valves, between two ends of pipe
    // ABI 14: what of the bare chassis no opening of the closed car shows. Drawn once the body starts to leave.
    253 * 1 TubShell GlassCasing,         // roof, side panels and pillars of the tub
    254 * 1 TubFrame GlassCasing,         // frames bolted to it
    // ABI 15: the synchronisers turn with the output shaft, one sleeve per shift rod, a ring ahead of it and one behind
    255 * 4 GearSleeve XrayOnly,
    259 * 8 BlockerRing XrayOnly,
    // ABI 17: rear drive on the engine's right side, clutch release, belt rollers, pump shaft, hoses to the rolling engine
    267 * 1 RearShaft Opaque,             // open shaft from the bell housing to the rear differential
    268 * 1 RearShaftGears XrayOnly,      // its gears inside both housings, turning with it
    269 * 1 RearStepIdler XrayOnly,       // between the gearbox output and the shaft
    270 * 1 RearPinion XrayOnly,          // bevel pinion with the driven gear of the step
    271 * 2 RearAxleFlange Opaque,        // L, R: outputs of the rear differential with the inner driveshaft joints
    273 * 1 ClutchRelease XrayOnly,       // bearing on the release cylinder: only slides
    274 * 1 ClutchFingers XrayOnly,       // turn with the cover and slide with the bearing
    275 * 3 BeltRoller Opaque,            // guide right, guide left, tensioner
    278 * 1 CoolantPumpShaft Opaque,
    279 * 3 OilHose Opaque,               // flexible piece between engine and tank, one end on either
    282 * 2 CoolantHose Opaque,           // L, R: flexible piece between engine and the fixed lower hose
}

impl PartId {
    /// `PartId::Piston.nth(3)` is cylinder 4's piston.
    pub const fn nth(self, i: usize) -> PartId {
        PartId(self.0 + i as u16)
    }
    /// (name, index within its array, role)
    pub fn info(self) -> (&'static str, usize, XrayRole) {
        for &(first, n, name, role) in Self::TABLE {
            if self.0 >= first && self.0 < first + n {
                return (name, (self.0 - first) as usize, role);
            }
        }
        panic!("part id {} out of range", self.0)
    }
    /// The part whose matrix this one always shares, itself if there is none. Such parts can share one ray tree.
    /// `parts_that_move_together` in svj-sim holds this against the real poses.
    pub fn moves_with(self) -> PartId {
        const BODY: &[PartId] = &[
            PartId::GlazingStatic,
            PartId::UnderbodyStatic,
            PartId::MonocoqueStatic,
            PartId::TubShell,
            PartId::TubFrame,
            PartId::InteriorStatic,
            PartId::ExhaustStatic,
            PartId::SuspensionStatic,
            PartId::LampStatic,
            PartId::RearWingStatic,
            PartId::DrivelineStatic,
            PartId::EngineBayTrim,
            PartId::TunnelTrim,
            PartId::HaldexCasing,
            PartId::ExhaustValve,
            PartId::NoseSkin,
            PartId::FenderSkin.nth(0),
            PartId::FenderSkin.nth(1),
            PartId::FlankSkin.nth(0),
            PartId::FlankSkin.nth(1),
            PartId::RoofSkin,
            PartId::TailSkin,
            PartId::TailLamps,
            PartId::BayLiner,
            PartId::Tub,
            PartId::TubTunnel,
        ];
        const ENGINE: &[PartId] = &[PartId::EngineCasing, PartId::GearboxCasing, PartId::AccessoryDrive.nth(4), PartId::ExhaustHeaders];
        if BODY.contains(&self) {
            PartId::ShellStatic
        } else if ENGINE.contains(&self) {
            PartId::EngineExternal
        } else {
            self
        }
    }
}

#[cfg(test)]
#[test]
fn table_is_dense() {
    let mut next = 0;
    for &(first, n, name, _) in PartId::TABLE {
        assert_eq!(first, next, "{name}");
        next += n;
    }
    assert_eq!(next as usize, PART_COUNT);
}
