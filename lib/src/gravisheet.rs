//! Model used to output a course's piece counts in the column order of the
//! GraviSheet "Tracks to Build" tab, so the result can be pasted into the sheet.
//! Field order must match that tab's columns exactly (the value row is what gets
//! pasted). A few columns the app cannot fill are emitted empty as spacers.
use crate::app::BillOfMaterials;
use crate::physical::{BillOfMaterials as PhysicalBom, Element};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct GraviSheetOutput {
    // Leading columns for the backend paste sheet: the course title, one spacer,
    // the app code, then two spacers before the platforms.
    pub title: String,
    pub empty_video: Option<i32>,
    pub course_code: String,
    pub empty_spacer_1: Option<i32>,
    pub empty_spacer_2: Option<i32>,

    // Platforms
    pub layer_base: Option<i32>,
    pub layer_base_mini: Option<i32>,
    pub layer_base_mini_half: Option<i32>,
    pub layer_base_micro: Option<i32>,
    pub layer_large: Option<i32>,
    pub layer_small: Option<i32>,

    pub marbles: Option<i32>,

    pub stacker_small: Option<i32>,
    pub stacker_large: Option<i32>,
    pub lightstacker_small: Option<i32>,
    pub lightstacker_large: Option<i32>,
    pub stacker_angled: Option<i32>,
    pub stacker_tower_closed: Option<i32>,
    pub stacker_tower_opened: Option<i32>,

    pub wall_short: Option<i32>,
    pub wall_medium: Option<i32>,
    pub wall_long: Option<i32>,

    pub balcony: Option<i32>,
    pub balcony_double: Option<i32>,

    pub rail_small: Option<i32>,
    pub rail_medium: Option<i32>,
    pub rail_large: Option<i32>,
    pub rail_narrow: Option<i32>,
    pub rail_slow: Option<i32>,
    pub rail_goal: Option<i32>,
    pub rail_bernoulli_small_straight: Option<i32>,
    pub rail_bernoulli_small_left: Option<i32>,
    pub rail_bernoulli_small_right: Option<i32>,
    pub rail_bernoulli: Option<i32>,
    pub rail_drop_hill: Option<i32>,
    pub rail_drop_valley: Option<i32>,
    pub catcher: Option<i32>,

    pub tile_starter: Option<i32>,
    pub tile_curve: Option<i32>,
    pub tile_multi_junction: Option<i32>,
    pub tile_curve_crossing: Option<i32>,
    pub tile_curve_crossing_straight: Option<i32>,
    pub tile_curve_big_double: Option<i32>,
    pub tile_curve_small_triple: Option<i32>,
    pub tile_curve_small_double: Option<i32>,
    pub tile_curve_ribbon: Option<i32>,
    pub tile_flexible_two_in_one_a: Option<i32>,
    pub tile_flexible_two_in_one_b: Option<i32>,
    pub tile_curve_small_two_in_one_a: Option<i32>,
    pub tile_curve_small_two_in_one_b: Option<i32>,

    // Advent slope tiles (BE..BL in the sheet).
    pub slope_2in1: Option<i32>,
    pub slope_3in1: Option<i32>,
    pub slope_curve_1: Option<i32>,
    pub slope_curve_2: Option<i32>,
    pub slope_double_curve: Option<i32>,
    pub slope_triple_curve: Option<i32>,
    pub slope_crossing: Option<i32>,
    pub slope_jump_crossing: Option<i32>,

    pub tile_basic_closed: Option<i32>,
    pub tile_goal_basin: Option<i32>,
    pub tile_cross: Option<i32>,
    pub tile_three_way: Option<i32>,
    pub tile_two_way: Option<i32>,
    pub tile_switch_insert: Option<i32>,
    /// Called "Spiral" in the app
    pub tile_two_entrance_funnel: Option<i32>,
    pub tile_three_entrance_funnel: Option<i32>,
    pub tile_space_tube: Option<i32>,
    pub tile_basic: Option<i32>,
    pub tile_drop: Option<i32>,
    pub tile_catch: Option<i32>,
    pub tile_splash: Option<i32>,
    pub tile_basic_straight: Option<i32>,
    pub tile_tunnel_straight: Option<i32>,
    pub tile_tunnel_curve: Option<i32>,
    pub tile_tunnel_switch: Option<i32>,
    pub rail_uturn: Option<i32>,
    pub tile_bridge: Option<i32>,
    pub tile_lift: Option<i32>,
    pub tile_catapult: Option<i32>,
    pub tile_color_swap: Option<i32>,
    pub tile_dipper: Option<i32>,
    pub rail_flextube: Option<i32>,
    pub tile_flip: Option<i32>,
    pub tile_hammer: Option<i32>,
    pub tile_jumper: Option<i32>,
    pub tile_loop: Option<i32>,
    pub tile_cannon: Option<i32>,
    pub tile_vertical_cannon: Option<i32>,
    /// Kaskade / Cascade
    pub tile_scoop: Option<i32>,
    pub tile_spinner: Option<i32>,
    pub tile_spiral_base: Option<i32>,
    pub tile_spiral_entrance: Option<i32>,
    pub tile_spiral_curve: Option<i32>,
    pub tile_tip_tube: Option<i32>,
    pub tile_trampoline: Option<i32>,
    pub tile_transfer: Option<i32>,
    /// Spacer for the Turbo Lift, which the app cannot count yet.
    pub empty_turbo_lift: Option<i32>,
    pub tile_volcano: Option<i32>,
    pub tile_zipline: Option<i32>,

    pub tile_carousel: Option<i32>,
    pub tile_helix: Option<i32>,
    pub tile_mixer: Option<i32>,
    pub releaser: Option<i32>,
    pub tile_splitter: Option<i32>,
    pub tile_turntable: Option<i32>,

    pub empty_connect: Option<i32>,
    pub tile_controller: Option<i32>,
    pub tile_dome_starter: Option<i32>,
    pub tile_dropdown_switch: Option<i32>,
    /// Spacer for the Dynamo, which the app cannot count yet.
    pub empty_dynamo: Option<i32>,
    pub tile_electric_cannon: Option<i32>,
    pub tile_elevator: Option<i32>,
    pub tile_finish_arena: Option<i32>,
    pub tile_finish_trigger: Option<i32>,
    pub tile_lever: Option<i32>,
    pub lightbase: Option<i32>,
    pub tile_queue: Option<i32>,
    pub empty_sound: Option<i32>,
    pub tile_trigger: Option<i32>,

    // SkyTrax tiles, then the 6 SkyTrax slide rails, then the connector, in the
    // sheet's column order. The slides sit between the 3-in-1 and the connector.
    pub skytrax_2in1_left: Option<i32>,
    pub skytrax_2in1_right: Option<i32>,
    pub skytrax_120_catch_drop_60_left: Option<i32>,
    pub skytrax_120_catch_drop_60_right: Option<i32>,
    pub skytrax_180_catch_60_60: Option<i32>,
    pub skytrax_crossing_catch_drop: Option<i32>,
    pub skytrax_curve_catch: Option<i32>,
    pub skytrax_curve_drop: Option<i32>,
    pub skytrax_finish: Option<i32>,
    pub skytrax_gt_drop: Option<i32>,
    pub skytrax_hs5: Option<i32>,
    pub skytrax_hs20: Option<i32>,
    pub skytrax_multi_catch_drop: Option<i32>,
    pub skytrax_multi_catcher: Option<i32>,
    pub skytrax_spiral_120_catch_left: Option<i32>,
    pub skytrax_spiral_120_catch_right: Option<i32>,
    pub skytrax_spiral_180_catch_left: Option<i32>,
    pub skytrax_spiral_180_catch_right: Option<i32>,
    pub skytrax_spiral_240_catch_left: Option<i32>,
    pub skytrax_spiral_240_catch_right: Option<i32>,
    pub skytrax_spiral_300_left: Option<i32>,
    pub skytrax_spiral_300_right: Option<i32>,
    pub skytrax_starter: Option<i32>,
    pub skytrax_3in1: Option<i32>,

    // SkyTrax slide rails (ET..EY in the sheet). The app stores them as rails
    // hung onto placed tiles, so they come from the rail counts, not the tiles.
    pub skytrax_bernoulli_left: Option<i32>,
    pub skytrax_bernoulli_right: Option<i32>,
    pub skytrax_slide_60_left: Option<i32>,
    pub skytrax_slide_60_right: Option<i32>,
    pub skytrax_slide_120_left: Option<i32>,
    pub skytrax_slide_120_right: Option<i32>,

    pub skytrax_connector: Option<i32>,
}

impl From<BillOfMaterials> for GraviSheetOutput {
    fn from(bom: BillOfMaterials) -> Self {
        // One place says which parts a tile consists of, so the sheet and the
        // check against a builder's boxes agree.
        let marbles = i32_to_option(bom.marbles());
        let parts = PhysicalBom::known_parts(&bom);
        let part = |element: Element| i32_to_option(parts.get(&element).copied().unwrap_or(0));

        GraviSheetOutput {
            title: "PLACEHOLDER".to_string(),
            course_code: "PLACEHOLDER".to_string(),
            empty_video: None,
            empty_spacer_1: None,
            empty_spacer_2: None,

            layer_base: part(Element::BaseLayer),
            layer_base_mini: None,
            layer_base_mini_half: None,
            layer_base_micro: None,
            layer_large: part(Element::LargeClearLayer),
            layer_small: part(Element::SmallClearLayer),
            marbles,
            stacker_small: part(Element::StackerSmall),
            stacker_large: part(Element::Stacker),
            lightstacker_small: part(Element::LightStackerSmall),
            lightstacker_large: part(Element::LightStacker),
            stacker_angled: part(Element::StackerAngled),
            stacker_tower_closed: part(Element::StackerTowerClosed),
            stacker_tower_opened: part(Element::StackerTowerOpened),
            wall_short: part(Element::WallSmall),
            wall_medium: part(Element::WallMedium),
            wall_long: part(Element::WallLarge),
            balcony: part(Element::Balcony),
            balcony_double: part(Element::DoubleBalcony),
            rail_small: part(Element::StraightSmall),
            rail_medium: part(Element::StraightMedium),
            rail_large: part(Element::StraightLarge),
            rail_narrow: part(Element::Narrow),
            rail_slow: part(Element::Slow),
            rail_goal: part(Element::GoalRail),
            rail_bernoulli_small_straight: part(Element::BernoulliSmallStraight),
            rail_bernoulli_small_left: part(Element::BernoulliSmallLeft),
            rail_bernoulli_small_right: part(Element::BernoulliSmallRight),
            rail_bernoulli: part(Element::Bernoulli),
            rail_drop_hill: part(Element::DropHill),
            rail_drop_valley: part(Element::DropValley),
            catcher: None, // Not available in the app

            tile_starter: part(Element::Starter),
            tile_curve: part(Element::Curve),
            tile_multi_junction: part(Element::MultiJunction),
            tile_curve_crossing: part(Element::CurveCrossing),
            tile_curve_crossing_straight: part(Element::StraightCurveCrossing),
            tile_curve_big_double: part(Element::DoubleBigCurve),
            tile_curve_small_triple: part(Element::TripleSmallCurve),
            tile_curve_small_double: part(Element::DoubleSmallCurve),
            tile_curve_ribbon: part(Element::RibbonCurve),
            tile_flexible_two_in_one_a: part(Element::FlexibleTwoInOneA),
            tile_flexible_two_in_one_b: part(Element::FlexibleTwoInOneB),
            tile_curve_small_two_in_one_a: part(Element::TwoInOneSmallCurveA),
            tile_curve_small_two_in_one_b: part(Element::TwoInOneSmallCurveB),

            slope_2in1: part(Element::K2In1Slope),
            slope_3in1: part(Element::K3In1Slope),
            slope_curve_1: part(Element::KCurveSlope1),
            slope_curve_2: part(Element::KCurveSlope2),
            slope_double_curve: part(Element::K120DoubleCurveSlope),
            slope_triple_curve: part(Element::KBoomerangSlope),
            slope_crossing: part(Element::KCrossingSlope),
            slope_jump_crossing: part(Element::KJumpCrossingSlope),

            tile_basic_closed: part(Element::BasicClosed),
            tile_goal_basin: part(Element::GoalBasin),
            tile_cross: part(Element::Cross),
            tile_three_way: part(Element::ThreeWay),
            tile_two_way: part(Element::TwoWay),
            tile_switch_insert: part(Element::SwitchInsert),
            tile_two_entrance_funnel: part(Element::TwoEntranceFunnel),
            tile_three_entrance_funnel: part(Element::ThreeEntranceFunnel),
            tile_space_tube: part(Element::SpaceTube),
            tile_basic: part(Element::BasicOpen),
            tile_drop: part(Element::Drop),
            tile_catch: part(Element::Catch),
            tile_splash: part(Element::Splash),
            tile_basic_straight: part(Element::BasicStraight),
            tile_tunnel_straight: part(Element::StraightTunnel),
            tile_tunnel_curve: part(Element::CurveTunnel),
            tile_tunnel_switch: part(Element::SwitchTunnel),
            rail_uturn: part(Element::UTurn),
            tile_bridge: part(Element::Bridge),
            tile_lift: part(Element::LiftEntrance),
            tile_catapult: part(Element::Catapult),
            tile_color_swap: part(Element::ColorSwap),
            tile_dipper: part(Element::Dipper),
            rail_flextube: part(Element::FlexTube),
            tile_flip: part(Element::Flip),
            tile_hammer: part(Element::Hammer),
            tile_jumper: part(Element::Jumper),
            tile_loop: part(Element::Loop),
            tile_cannon: part(Element::Cannon),
            tile_vertical_cannon: part(Element::VerticalCannon),
            tile_scoop: part(Element::Cascade),
            tile_spinner: part(Element::Spinner),
            tile_spiral_base: part(Element::SpiralBase),
            tile_spiral_entrance: part(Element::SpiralEntrance),
            tile_spiral_curve: part(Element::SpiralCurve),
            tile_tip_tube: part(Element::TipTube),
            tile_trampoline: part(Element::Trampoline),
            tile_transfer: part(Element::Transfer),
            empty_turbo_lift: None,
            tile_volcano: part(Element::Volcano),
            tile_zipline: part(Element::Zipline),
            tile_carousel: part(Element::Carousel),
            tile_helix: part(Element::Helix),
            tile_mixer: part(Element::Mixer),
            releaser: part(Element::Releaser),
            tile_splitter: part(Element::Splitter),
            tile_turntable: part(Element::Turntable),
            empty_connect: None,
            tile_controller: None, // Leaving out for now, hard to give a good number
            tile_dome_starter: part(Element::DomeStarter),
            tile_dropdown_switch: part(Element::DropdownSwitch),
            empty_dynamo: None,
            tile_electric_cannon: part(Element::ElectricCannon),
            tile_elevator: part(Element::Elevator),
            tile_finish_arena: part(Element::FinishArena),
            tile_finish_trigger: part(Element::FinishTrigger),
            tile_lever: part(Element::Lever),
            lightbase: part(Element::LightBase),
            tile_queue: part(Element::Queue),
            empty_sound: None,
            tile_trigger: part(Element::Trigger),

            skytrax_2in1_left: part(Element::Kst2In1L),
            skytrax_2in1_right: part(Element::Kst2In1R),
            skytrax_120_catch_drop_60_left: part(Element::Kst120CatchDrop60L),
            skytrax_120_catch_drop_60_right: part(Element::Kst120CatchDrop60R),
            skytrax_180_catch_60_60: part(Element::Kst180Catch6060),
            skytrax_crossing_catch_drop: part(Element::KstCrossingCatchDrop),
            skytrax_curve_catch: part(Element::KstCurveCatch),
            skytrax_curve_drop: part(Element::KstCurveDrop),
            skytrax_finish: part(Element::KstFinish),
            skytrax_gt_drop: part(Element::KstGtDrop),
            skytrax_hs5: part(Element::KstHs5),
            skytrax_hs20: part(Element::KstHs20),
            skytrax_multi_catch_drop: part(Element::KstMultiCatchDrop),
            skytrax_multi_catcher: part(Element::KstMultiCatcher),
            skytrax_spiral_120_catch_left: part(Element::KstSpiral120CatchDropCatchL),
            skytrax_spiral_120_catch_right: part(Element::KstSpiral120CatchDropCatchR),
            skytrax_spiral_180_catch_left: part(Element::KstSpiral180CatchDropL),
            skytrax_spiral_180_catch_right: part(Element::KstSpiral180CatchDropR),
            skytrax_spiral_240_catch_left: part(Element::KstSpiral240CatchL),
            skytrax_spiral_240_catch_right: part(Element::KstSpiral240CatchR),
            skytrax_spiral_300_left: part(Element::KstSpiral300L),
            skytrax_spiral_300_right: part(Element::KstSpiral300R),
            skytrax_starter: part(Element::KstStarter),
            skytrax_3in1: part(Element::Kst3In1),
            skytrax_bernoulli_left: part(Element::KstBernoulliL),
            skytrax_bernoulli_right: part(Element::KstBernoulliR),
            skytrax_slide_60_left: part(Element::KstSlide60L),
            skytrax_slide_60_right: part(Element::KstSlide60R),
            skytrax_slide_120_left: part(Element::KstSlide120L),
            skytrax_slide_120_right: part(Element::KstSlide120R),
            skytrax_connector: part(Element::Connector),
        }
    }
}

fn i32_to_option(value: i32) -> Option<i32> {
    if value == 0 { None } else { Some(value) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::rail::RailKind;

    /// The SkyTrax slide rails come from the rail counts and land in their own
    /// columns between the 3-in-1 and the connector. Mirrors the bill of
    /// materials reported for course 3SHTTIDZQ5.
    #[test]
    fn skytrax_slide_rails_populate_their_columns() {
        let mut bom = BillOfMaterials::default();
        bom.rails.insert(RailKind::KstBernoulliL, 1);
        bom.rails.insert(RailKind::KstSlide60L, 1);
        bom.rails.insert(RailKind::KstSlide120L, 3);
        bom.connectors = 2;

        let out = GraviSheetOutput::from(bom);

        assert_eq!(out.skytrax_bernoulli_left, Some(1));
        assert_eq!(out.skytrax_bernoulli_right, None);
        assert_eq!(out.skytrax_slide_60_left, Some(1));
        assert_eq!(out.skytrax_slide_60_right, None);
        assert_eq!(out.skytrax_slide_120_left, Some(3));
        assert_eq!(out.skytrax_slide_120_right, None);
        assert_eq!(out.skytrax_connector, Some(2));
    }
}
