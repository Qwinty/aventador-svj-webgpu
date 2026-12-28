macro_rules! materials {
    ($($id:literal $name:ident $key:literal),* $(,)?) => {
        /// Every shaded surface type. `web/src/shaders/bsdf_materials.wgsl` implements all of them.
        #[repr(u16)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum MaterialId { $($name = $id),* }
        impl MaterialId {
            pub const ALL: &'static [(MaterialId, &'static str)] = &[$((MaterialId::$name, $key)),*];
        }
    };
}

materials! {
    // Exterior
    0 BodyPaint "body_paint",                 // colour comes from the active paint preset
    1 CarbonTwillGloss "carbon_twill_gloss",  // 2x2 twill, uv in metres, tangent = warp
    2 CarbonTwillSatin "carbon_twill_satin",
    3 CarbonForged "carbon_forged",
    4 GlossBlack "gloss_black",
    5 SatinBlackPlastic "satin_black_plastic",
    6 MatteBlackCavity "matte_black_cavity",  // shutline depths, ducts
    7 WindowGlass "window_glass",             // windscreen and the corner panes before the doors
    8 WindowGlassTinted "window_glass_tinted", // fixed panes behind the doors
    9 RubberSeal "rubber_seal",
    10 MeshGrille "mesh_grille",
    11 BadgeGold "badge_gold",
    12 BadgeBlackEnamel "badge_black_enamel",
    13 Chrome "chrome",
    14 MirrorGlass "mirror_glass",
    // Lamps
    15 LampLensClear "lamp_lens_clear",       // polycarbonate, IOR 1.58
    16 LampLensRed "lamp_lens_red",
    17 LampReflectorDark "lamp_reflector_dark",
    18 DrlEmitterWhite "drl_emitter_white",   // Y light guides
    19 TailEmitterRed "tail_emitter_red",
    20 IndicatorAmber "indicator_amber",
    21 ProjectorLens "projector_lens",
    // Wheels and brakes
    22 WheelBronzeSatin "wheel_bronze_satin",
    23 WheelBarrelDark "wheel_barrel_dark",
    24 CenterLockAnodized "center_lock_anodized",
    25 TireSidewall "tire_sidewall",
    26 TireTread "tire_tread",
    27 TireLettering "tire_lettering",
    28 CarbonCeramicRotor "carbon_ceramic_rotor",
    29 RotorHatAnodized "rotor_hat_anodized",
    30 CaliperPaint "caliper_paint",
    31 CaliperLogo "caliper_logo",
    32 BrakePad "brake_pad",
    // Mechanical
    33 AluminumCast "aluminum_cast",
    34 AluminumMachined "aluminum_machined",
    35 AluminumForged "aluminum_forged",
    36 SteelPolished "steel_polished",
    37 SteelDark "steel_dark",
    38 TitaniumRaw "titanium_raw",
    39 TitaniumHeatBlued "titanium_heat_blued",
    40 InconelHeader "inconel_header",        // emissive with exhaust temperature
    41 MagnesiumWrinkleBlack "magnesium_wrinkle_black",
    42 GoldHeatFoil "gold_heat_foil",
    43 HardwareZinc "hardware_zinc",
    44 HardwareBlackOxide "hardware_black_oxide",
    45 AnodizedRed "anodized_red",
    46 AnodizedBlue "anodized_blue",
    47 AnodizedGold "anodized_gold",
    48 SpringOhlinsYellow "spring_ohlins_yellow",
    49 HoseRubber "hose_rubber",
    50 HoseBraided "hose_braided",
    51 PlaqueSilver "plaque_silver",
    52 PlaqueInk "plaque_ink",
    // Interior
    53 AlcantaraBlack "alcantara_black",
    54 LeatherBlack "leather_black",
    55 StitchAccent "stitch_accent",
    56 InteriorPlastic "interior_plastic",
    57 CarpetBlack "carpet_black",
    58 SwitchGloss "switch_gloss",
    59 StartCoverRed "start_cover_red",
    60 StartButtonLit "start_button_lit",
    61 TftScreen "tft_screen",                // uv 0..1 across the panel; content drawn in shader
    62 CenterScreen "center_screen",          // uv 0..1
    63 BacklitLegend "backlit_legend",
    // Structure
    64 MonocoqueCarbonMatte "monocoque_carbon_matte",
    // Studio and test objects
    65 Floor "floor",
    66 TestChrome "test_chrome",
    67 TestGrey18 "test_grey18",
    68 TestWhite "test_white",
    // ABI 3
    69 BadgeGreenEnamel "badge_green_enamel",
    // ABI 4
    70 LeatherAccent "leather_accent",        // inlays and piping in the accent colour
    71 SeatbeltWebbing "seatbelt_webbing",    // uv in metres, v along the belt
    72 MagnesiumWrinkleBronze "magnesium_wrinkle_bronze", // intake plenums, as on every SVJ photographed
    // ABI 5
    73 ModeLegend "mode_legend",              // u = drive mode of the word; the active one lights up red
    74 LampCell "lamp_cell",                  // clear faceted cells of the headlamp
    75 SatinGreyPlastic "satin_grey_plastic",
    // ABI 8
    76 BlackChrome "black_chrome",            // script on the dash
    // ABI 9
    77 LegendGreen "legend_green",            // headlamp key in the row of light switches
    // ABI 10
    78 DoorGlass "door_glass",
    79 EngineGlass "engine_glass",
    // ABI 13
    80 GlassEdge "glass_edge",                // ground edge of the door glass, where the green gathers
    81 GlassPrint "glass_print",              // black ceramic border, fused to the pane
    // ABI 18
    82 BrakeDiode "brake_diode",              // third brake light: dark until the car brakes
    83 BrakeStrip "brake_strip",              // what carries its diodes, red from their light
}
pub const MATERIAL_COUNT: usize = 84;

#[cfg(test)]
#[test]
fn ids_are_dense() {
    assert_eq!(MaterialId::ALL.len(), MATERIAL_COUNT);
    for (i, (m, _)) in MaterialId::ALL.iter().enumerate() {
        assert_eq!(*m as usize, i);
    }
}
