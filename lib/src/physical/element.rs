use crate::app::layer::{LayerKind, TileKind};
use crate::app::rail::RailKind;
use crate::app::wall::WallKind;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use snafu::Snafu;
use ts_rs::TS;

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Failed to deserialize course"))]
    UnknownElement,
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, JsonSchema, PartialEq, Serialize, TS)]
#[ts(export)]
pub enum Element {
    // Layer
    BaseLayer,
    SmallClearLayer,
    LargeClearLayer,
    MiniBaseLayer,
    HalfMiniBaseLayer,
    MicroBaseLayer,

    // Marbles
    MarbleRed,
    MarbleGreen,
    MarbleBlue,
    MarbleSilver,
    MarbleGold,

    // Stacker
    Stacker,
    StackerSmall,
    StackerAngled,
    StackerTowerClosed,
    StackerTowerOpened,

    // Walls & Baconies
    WallSmall,
    WallMedium,
    WallLarge,
    Balcony,
    DoubleBalcony,

    // Rails
    Bernoulli,
    BernoulliSmallLeft,
    BernoulliSmallRight,
    BernoulliSmallStraight,
    Catcher,
    DropHill,
    DropValley,
    FlexTube,
    Narrow,
    Slow,
    StraightLarge,
    StraightMedium,
    StraightSmall,
    UTurn,

    // Standard Tiles
    Bridge,
    Cannon,
    Cascade, // Scoop in GraviSheet
    Catapult,
    ColorSwap,
    Cross,
    Curve,
    CurveCrossing,
    Dipper,
    DoubleBigCurve,
    DoubleSmallCurve,
    FlexibleTwoInOneA,
    FlexibleTwoInOneB,
    Flip,
    GoalRail,
    Hammer,
    Jumper,
    LiftEntrance,
    LiftHeightTube,
    LiftExit,
    Loop,
    MultiJunction,
    RibbonCurve,
    Spinner,
    // Called Screw internally
    SpiralBase,
    SpiralCurve,
    SpiralEntrance,
    Starter,
    StraightCurveCrossing,
    SwitchInsert,
    ThreeEntranceFunnel,
    ThreeWay,
    TipTube,
    Trampoline,
    Transfer,
    TripleSmallCurve,
    // Called Spiral internally
    TwoEntranceFunnel,
    TwoInOneSmallCurveA,
    TwoInOneSmallCurveB,
    TwoWay,
    Volcano,
    Zipline,

    // Basic tiles
    BasicClosed,
    BasicOpen,
    BasicStraight,

    // Inserts
    GoalBasin,
    Catch,
    Drop,
    Splash,
    StraightTunnel,
    CurveTunnel,
    SwitchTunnel,

    // Pro
    Carousel,
    Helix,
    Mixer,
    Splitter,
    Turntable,

    // Power
    Controller,
    DomeStarter,
    Elevator,
    Lever,
    DropdownSwitch,
    FinishTrigger,
    FinishArena,
    Trigger,
    Queue,

    // Light 2023
    LightStacker,
    LightStackerSmall,
    LightBase,
    Releaser,

    // Autumn 2024
    VerticalCannon,
    SpaceTube,

    // Advent-calendar slopes
    K2In1Slope,
    K3In1Slope,
    K120DoubleCurveSlope,
    KBoomerangSlope,
    KCrossingSlope,
    KCurveSlope1,
    KCurveSlope2,
    KJumpCrossingSlope,

    // Electric cannon
    ElectricCannon,

    // SkyTrax (save format 7). Left/right variants are distinct physical pieces.
    Kst2In1L,
    Kst2In1R,
    Kst120CatchDrop60L,
    Kst120CatchDrop60R,
    Kst180Catch6060,
    KstCrossingCatchDrop,
    KstCurveCatch,
    KstCurveDrop,
    KstFinish,
    KstGtDrop,
    KstHs5,
    KstHs20,
    KstMultiCatchDrop,
    KstMultiCatcher,
    KstSpiral120CatchDropCatchL,
    KstSpiral120CatchDropCatchR,
    KstSpiral180CatchDropL,
    KstSpiral180CatchDropR,
    KstSpiral240CatchL,
    KstSpiral240CatchR,
    KstSpiral300L,
    KstSpiral300R,
    KstStarter,
    Kst3In1,
    KstBernoulliL,
    KstBernoulliR,
    KstSlide60L,
    KstSlide60R,
    KstSlide120L,
    KstSlide120R,
    Connector,

    // Accessory pieces that appear only in set inventories (no course tile yet)
    TurboLift,
    Dynamo,
    Connect,
    Sound,
}

impl Element {
    pub fn elements_for_tilekind(tile_kind: &TileKind) -> Vec<Element> {
        match tile_kind {
            TileKind::Starter => vec![Element::Starter],
            TileKind::Curve => vec![Element::Curve],
            TileKind::Hammer => vec![Element::Hammer],
            TileKind::Catapult => vec![Element::Catapult],
            TileKind::Cross => vec![Element::Cross],
            TileKind::Threeway => vec![Element::ThreeWay],
            TileKind::Spiral => vec![Element::TwoEntranceFunnel],
            TileKind::Loop => vec![Element::Loop],
            TileKind::Cannon => vec![Element::Cannon],
            TileKind::GoalRail => vec![Element::GoalRail],
            TileKind::Cascade => vec![Element::Cascade],
            TileKind::Flip => vec![Element::Flip],
            TileKind::TipTube => vec![Element::TipTube],
            TileKind::Volcano => vec![Element::Volcano],
            TileKind::Jumper => vec![Element::Jumper],
            TileKind::Transfer => vec![Element::Transfer],
            TileKind::Bridge => vec![Element::Bridge],
            TileKind::Splitter => vec![Element::Splitter],
            TileKind::DoubleBalcony => vec![Element::DoubleBalcony],
            TileKind::Helix => vec![Element::Helix],
            TileKind::Turntable => vec![Element::Turntable],
            TileKind::Spinner => vec![Element::Spinner],
            TileKind::TwoInOneSmallCurveA => vec![Element::TwoInOneSmallCurveA],
            TileKind::TwoInOneSmallCurveB => vec![Element::TwoInOneSmallCurveB],
            TileKind::FlexibleTwoInOneB => vec![Element::FlexibleTwoInOneB],
            TileKind::RibbonCurve => vec![Element::RibbonCurve],
            TileKind::ThreeEntranceFunnel => vec![Element::ThreeEntranceFunnel],
            TileKind::CurveCrossing => vec![Element::CurveCrossing],
            TileKind::DoubleBigCurve => vec![Element::DoubleBigCurve],
            TileKind::DoubleSmallCurve => vec![Element::DoubleSmallCurve],
            TileKind::MultiJunction => vec![Element::MultiJunction],
            TileKind::StraightCurveCrossing => vec![Element::StraightCurveCrossing],
            TileKind::TripleSmallCurve => vec![Element::TripleSmallCurve],
            TileKind::FlexibleTwoInOneA => vec![Element::FlexibleTwoInOneA],
            TileKind::DomeStarter => vec![Element::DomeStarter],
            TileKind::FinishTrigger => vec![Element::FinishTrigger],
            TileKind::FinishArena => vec![Element::FinishArena],
            TileKind::Trigger => vec![Element::Trigger],
            TileKind::Queue => vec![Element::Queue],
            TileKind::Lever => vec![Element::Lever],
            TileKind::Elevator => vec![Element::Elevator],
            TileKind::Catch => vec![Element::Catch, Element::BasicOpen],
            TileKind::GoalBasin => {
                vec![Element::GoalBasin, Element::BasicClosed]
            }
            TileKind::Drop => vec![Element::Drop, Element::BasicOpen],
            TileKind::TwoWay => vec![Element::TwoWay],
            TileKind::Splash => vec![Element::Splash, Element::BasicOpen],
            TileKind::Stacker => vec![Element::Stacker],
            TileKind::StackerSmall => vec![Element::StackerSmall],
            TileKind::SwitchLeft => {
                vec![Element::TwoWay, Element::SwitchInsert]
            }
            TileKind::SwitchRight => {
                vec![Element::TwoWay, Element::SwitchInsert]
            }
            TileKind::StackerBatch => vec![],
            TileKind::StraightTunnel => vec![Element::StraightTunnel, Element::BasicStraight],
            TileKind::CurveTunnel => vec![Element::CurveTunnel, Element::BasicOpen],
            TileKind::SwitchTunnel => vec![Element::SwitchTunnel, Element::BasicOpen],
            TileKind::Trampolin0 => vec![Element::Trampoline],
            TileKind::Trampolin1 => vec![Element::Trampoline, Element::StackerAngled],
            TileKind::Trampolin2 => vec![
                Element::Trampoline,
                Element::StackerAngled,
                Element::StackerAngled,
            ],
            TileKind::LiftSmall => vec![
                Element::LiftEntrance,
                Element::LiftExit,
                Element::LiftHeightTube,
            ],
            TileKind::LiftLarge => vec![
                Element::LiftEntrance,
                Element::LiftExit,
                Element::LiftHeightTube,
                Element::LiftHeightTube,
            ],
            TileKind::ZiplineStart => vec![Element::Zipline],
            TileKind::ZiplineEnd => vec![],
            TileKind::ScrewSmall => vec![Element::SpiralBase, Element::SpiralEntrance],
            TileKind::ScrewMedium => {
                let mut vec = vec![Element::SpiralBase, Element::SpiralEntrance];
                for _ in 0..5 {
                    vec.push(Element::SpiralCurve);
                }
                vec
            }
            TileKind::ScrewLarge => {
                let mut vec = vec![Element::SpiralBase, Element::SpiralEntrance];
                for _ in 0..12 {
                    vec.push(Element::SpiralCurve);
                }
                vec
            }
            TileKind::MixerOffsetExits => vec![Element::Mixer, Element::ThreeEntranceFunnel],
            TileKind::StackerTowerClosed => vec![Element::StackerTowerClosed],
            TileKind::StackerTowerOpened => vec![Element::StackerTowerOpened],
            TileKind::MixerSameExits => vec![Element::Mixer, Element::ThreeEntranceFunnel],
            TileKind::DipperLeft => vec![Element::Dipper],
            TileKind::DipperRight => vec![Element::Dipper],
            TileKind::ColorSwapEmpty => vec![Element::ColorSwap],
            TileKind::ColorSwapPreloaded => vec![Element::ColorSwap],
            TileKind::CarouselSameExits => vec![Element::Carousel],
            TileKind::CarouselOffsetExits => vec![Element::Carousel],
            TileKind::DropdownSwitchLeft => vec![Element::DropdownSwitch],
            TileKind::DropdownSwitchRight => vec![Element::DropdownSwitch],
            TileKind::None => Vec::new(),
            TileKind::LightBase => vec![Element::LightBase],
            TileKind::LightStacker => vec![Element::LightStacker],
            TileKind::LightStackerSmall => vec![Element::LightStackerSmall],
            TileKind::LightStackerBatch => Vec::new(),
            TileKind::Releaser1 => vec![Element::Releaser],
            TileKind::Releaser2 => vec![Element::Releaser],
            TileKind::Releaser3 => vec![Element::Releaser],
            TileKind::Releaser4 => vec![Element::Releaser],
            TileKind::VerticalCannon0 => vec![Element::VerticalCannon],
            TileKind::VerticalCannon60 => vec![Element::VerticalCannon],
            TileKind::VerticalCannon120 => vec![Element::VerticalCannon],
            TileKind::VerticalCannon180 => vec![Element::VerticalCannon],
            TileKind::VerticalCannon240 => vec![Element::VerticalCannon],
            TileKind::VerticalCannon300 => vec![Element::VerticalCannon],
            TileKind::SpaceTubeAligned => vec![Element::SpaceTube],
            TileKind::SpaceTubeUnaligned => vec![Element::SpaceTube],
            // Advent-calendar slopes, the electric cannon, and the SkyTrax
            // tiles each map to one physical element of the same name.
            TileKind::K2In1Slope => vec![Element::K2In1Slope],
            TileKind::K3In1Slope => vec![Element::K3In1Slope],
            TileKind::K120DoubleCurveSlope => vec![Element::K120DoubleCurveSlope],
            TileKind::KBoomerangSlope => vec![Element::KBoomerangSlope],
            TileKind::KCrossingSlope => vec![Element::KCrossingSlope],
            TileKind::KCurveSlope1 => vec![Element::KCurveSlope1],
            TileKind::KCurveSlope2 => vec![Element::KCurveSlope2],
            TileKind::KJumpCrossingSlope => vec![Element::KJumpCrossingSlope],
            TileKind::ElectricCannon => vec![Element::ElectricCannon],
            TileKind::Kst2In1L => vec![Element::Kst2In1L],
            TileKind::Kst2In1R => vec![Element::Kst2In1R],
            TileKind::Kst120CatchDrop60L => vec![Element::Kst120CatchDrop60L],
            TileKind::Kst120CatchDrop60R => vec![Element::Kst120CatchDrop60R],
            TileKind::Kst180Catch6060 => vec![Element::Kst180Catch6060],
            TileKind::KstCrossingCatchDrop => vec![Element::KstCrossingCatchDrop],
            TileKind::KstCurveCatch => vec![Element::KstCurveCatch],
            TileKind::KstCurveDrop => vec![Element::KstCurveDrop],
            TileKind::KstFinish => vec![Element::KstFinish],
            TileKind::KstGtDrop => vec![Element::KstGtDrop],
            TileKind::KstHs5 => vec![Element::KstHs5],
            TileKind::KstHs20 => vec![Element::KstHs20],
            TileKind::KstMultiCatchDrop => vec![Element::KstMultiCatchDrop],
            TileKind::KstMultiCatcher => vec![Element::KstMultiCatcher],
            TileKind::KstSpiral120CatchDropCatchL => vec![Element::KstSpiral120CatchDropCatchL],
            TileKind::KstSpiral120CatchDropCatchR => vec![Element::KstSpiral120CatchDropCatchR],
            TileKind::KstSpiral180CatchDropL => vec![Element::KstSpiral180CatchDropL],
            TileKind::KstSpiral180CatchDropR => vec![Element::KstSpiral180CatchDropR],
            TileKind::KstSpiral240CatchL => vec![Element::KstSpiral240CatchL],
            TileKind::KstSpiral240CatchR => vec![Element::KstSpiral240CatchR],
            TileKind::KstSpiral300L => vec![Element::KstSpiral300L],
            TileKind::KstSpiral300R => vec![Element::KstSpiral300R],
            TileKind::KstStarter => vec![Element::KstStarter],
            TileKind::Kst3In1 => vec![Element::Kst3In1],
            // A tile kind with no known physical element, so it adds nothing
            // to the bill of materials.
            TileKind::Unknown(_) => Vec::new(),
        }
    }
}

impl TryFrom<&LayerKind> for Element {
    type Error = Error;

    fn try_from(value: &LayerKind) -> Result<Self, Self::Error> {
        Ok(match value {
            LayerKind::BaseLayerPiece => Element::BaseLayer,
            LayerKind::LargeLayer => Element::LargeClearLayer,
            LayerKind::SmallLayer => Element::SmallClearLayer,
            // A layer kind with no physical-element mapping yet. Return an error
            // so the caller can report it, rather than crashing the conversion.
            _ => return Err(Error::UnknownElement),
        })
    }
}

impl From<&WallKind> for Element {
    fn from(value: &WallKind) -> Self {
        match value {
            WallKind::StraightSmall => Element::WallSmall,
            WallKind::StraightMedium => Element::WallMedium,
            WallKind::StraightLarge => Element::WallLarge,
        }
    }
}

impl TryFrom<&RailKind> for Element {
    type Error = Error;

    fn try_from(value: &RailKind) -> Result<Self, Self::Error> {
        Ok(match value {
            // Straight rails are counted by length (small/medium/large) in the
            // bill of materials, not as a rail kind, so a `Straight` here means
            // the caller used the wrong path. Return an error rather than panic.
            RailKind::Straight => return Err(Error::UnknownElement),
            RailKind::Bernoulli => Element::Bernoulli,
            RailKind::DropHill => Element::DropHill,
            RailKind::DropValley => Element::DropValley,
            RailKind::UTurn => Element::UTurn,
            RailKind::Narrow => Element::Narrow,
            RailKind::Slow => Element::Slow,
            RailKind::BernoulliSmallStraight => Element::BernoulliSmallStraight,
            RailKind::BernoulliSmallLeft => Element::BernoulliSmallLeft,
            RailKind::BernoulliSmallRight => Element::BernoulliSmallRight,
            RailKind::FlexTube0 => Element::FlexTube,
            RailKind::FlexTube60 => Element::FlexTube,
            RailKind::FlexTube120 => Element::FlexTube,
            RailKind::FlexTube180 => Element::FlexTube,
            RailKind::FlexTube240 => Element::FlexTube,
            RailKind::FlexTube300 => Element::FlexTube,
            // SkyTrax rails each map to one physical element of the same name.
            RailKind::KstBernoulliL => Element::KstBernoulliL,
            RailKind::KstBernoulliR => Element::KstBernoulliR,
            RailKind::KstSlide60L => Element::KstSlide60L,
            RailKind::KstSlide60R => Element::KstSlide60R,
            RailKind::KstSlide120L => Element::KstSlide120L,
            RailKind::KstSlide120R => Element::KstSlide120R,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An unmapped layer kind returns an error rather than panicking, so the
    /// physical bill-of-materials conversion can surface it instead of crashing.
    #[test]
    fn unmapped_layer_kind_returns_error() {
        assert!(Element::try_from(&LayerKind::BaseLayer).is_err());
        assert!(Element::try_from(&LayerKind::LargeGhostLayer).is_err());
        assert!(Element::try_from(&LayerKind::BaseLayerPiece).is_ok());
    }
}
