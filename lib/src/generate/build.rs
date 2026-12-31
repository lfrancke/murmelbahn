//! Lays out courses from an inventory: a [`Builder`] that puts tiles, rails and
//! clear layers on the plates and reserves their parts, and the step from its
//! layout to a course the app can store.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde::Serialize;

use crate::app::course::{
    CourseElementGeneration, CourseKind, CourseMetaData, CourseSaveDataVersion, HexVector,
    ObjectiveKind, SaveDataHeader,
};
use crate::app::layer::{
    CellConstructionData, LayerKind, TileKind, TileTowerConstructionData, TileTowerTreeNodeData,
};
use crate::app::pillar::PillarConstructionData;
use crate::app::placement::{SIDE_OFFSETS, StraightRailLength};
use crate::app::rail::{RailConstructionData, RailConstructionExitIdentifier, RailKind};
use crate::app::scene::SMALL_STACKER_HEIGHT;
use crate::app::skytrax;
use crate::generate::catalogue::{Catalogue, Port, TileSpec};
use crate::generate::flow::{Cell, local_side, neighbour, world_side};
use crate::physical::Element;

/// Where base plates go, in the order they are used. Plates tile the floor on
/// a lattice spanned by (0, 5) and (-6, 3).
pub(crate) const PLATE_POSITIONS: [Cell; 8] = [
    (0, 0),
    (0, 5),
    (-6, 3),
    (-6, 8),
    (0, -5),
    (-6, -2),
    (6, 2),
    (6, -3),
];

/// More plate positions on the same lattice, ringing [`PLATE_POSITIONS`],
/// for searches that lay out bigger floors.
pub(crate) const MORE_PLATE_POSITIONS: [Cell; 10] = [
    (0, 10),
    (-6, 13),
    (6, 7),
    (-12, 6),
    (-12, 11),
    (-12, 1),
    (0, -10),
    (6, -8),
    (-6, -7),
    (12, 4),
];

/// The 27 full slots of a base plate, by slot index, as offsets from the
/// plate's position.
pub(crate) const PLATE_SLOTS: [Cell; 27] = [
    (0, 0),
    (0, -1),
    (0, -2),
    (0, -3),
    (0, -4),
    (1, -1),
    (1, -2),
    (1, -3),
    (1, -4),
    (2, -1),
    (2, -2),
    (2, -3),
    (2, -4),
    (2, -5),
    (3, -2),
    (3, -3),
    (3, -4),
    (3, -5),
    (4, -2),
    (4, -3),
    (4, -4),
    (4, -5),
    (4, -6),
    (5, -3),
    (5, -4),
    (5, -5),
    (5, -6),
];

/// Half slots on a plate's top edge, by slot index from 27. A half slot is a
/// full cell only where another plate sits directly above (at +(0, 5)) and
/// supplies the other half.
const HALF_SLOTS: [Cell; 3] = [(1, 0), (3, -1), (5, -2)];

/// Layer id of the first base plate. The app numbers base plates from here.
const FIRST_PLATE_ID: i32 = 129;

/// Tiles the builder places between start and finish: pieces whose paths
/// connect sides directly, with all exits at groove height.
pub(crate) const PATH_TILES: [TileKind; 17] = [
    TileKind::Curve,
    TileKind::Cross,
    TileKind::Threeway,
    TileKind::TwoWay,
    TileKind::SwitchLeft,
    TileKind::SwitchRight,
    TileKind::DoubleBigCurve,
    TileKind::TripleSmallCurve,
    TileKind::CurveCrossing,
    TileKind::StraightCurveCrossing,
    TileKind::DoubleSmallCurve,
    TileKind::TwoInOneSmallCurveA,
    TileKind::TwoInOneSmallCurveB,
    TileKind::StraightTunnel,
    TileKind::CurveTunnel,
    TileKind::SwitchTunnel,
    TileKind::MultiJunction,
];

/// Action pieces the builder places with their own rules: the cascade lifts
/// the marble, the cannon shoots a waiting marble on, the splash releases
/// three marbles. See [`Builder::place_action`].
pub(crate) const ACTION_TILES: [TileKind; 4] = [
    TileKind::Cascade,
    TileKind::Cannon,
    TileKind::Splash,
    TileKind::Drop,
];

/// More pieces laid between start and finish, besides [`PATH_TILES`]: pieces a marble rolls through with both ends at groove
/// height. A jumper entered at local 3 launches the first marble up to 2.8
/// into the next piece, which the flow check accepts or refuses.
pub(crate) const EXTRA_PATH_TILES: [TileKind; 19] = [
    TileKind::Hammer,
    TileKind::Loop,
    TileKind::Jumper,
    TileKind::RibbonCurve,
    TileKind::Trigger,
    TileKind::FinishTrigger,
    TileKind::FlexibleTwoInOneA,
    TileKind::FlexibleTwoInOneB,
    TileKind::ColorSwapEmpty,
    TileKind::ColorSwapPreloaded,
    TileKind::Kst2In1L,
    TileKind::Kst2In1R,
    TileKind::Kst3In1,
    TileKind::KstCrossingCatchDrop,
    TileKind::KstCurveCatch,
    TileKind::KstCurveDrop,
    TileKind::Kst120CatchDrop60L,
    TileKind::Kst120CatchDrop60R,
    TileKind::Kst180Catch6060,
];

/// SkyTrax pieces that drop the marble through a hole onto the piece they
/// stand on, see [`Builder::place_column`].
pub(crate) const COLUMN_TILES: [TileKind; 10] = [
    TileKind::KstGtDrop,
    TileKind::KstMultiCatchDrop,
    TileKind::KstSpiral120CatchDropCatchL,
    TileKind::KstSpiral120CatchDropCatchR,
    TileKind::KstSpiral180CatchDropL,
    TileKind::KstSpiral180CatchDropR,
    TileKind::KstSpiral240CatchL,
    TileKind::KstSpiral240CatchR,
    TileKind::KstSpiral300L,
    TileKind::KstSpiral300R,
];

/// SkyTrax pieces that take a marble dropping in from above and roll it out
/// of one side.
pub(crate) const COLUMN_CATCHERS: [TileKind; 13] = [
    TileKind::KstMultiCatcher,
    TileKind::KstCurveCatch,
    TileKind::Kst180Catch6060,
    TileKind::Kst120CatchDrop60L,
    TileKind::Kst120CatchDrop60R,
    TileKind::KstCrossingCatchDrop,
    TileKind::KstMultiCatchDrop,
    TileKind::KstSpiral120CatchDropCatchL,
    TileKind::KstSpiral120CatchDropCatchR,
    TileKind::KstSpiral180CatchDropL,
    TileKind::KstSpiral180CatchDropR,
    TileKind::KstSpiral240CatchL,
    TileKind::KstSpiral240CatchR,
];

/// SkyTrax rails that lead a marble down one SkyTrax piece's height.
pub(crate) const SLIDES: [Slide; 6] = [
    Slide::around(RailKind::KstSlide60L, 1),
    Slide::around(RailKind::KstSlide60R, 5),
    Slide::around(RailKind::KstSlide120L, 2),
    Slide::around(RailKind::KstSlide120R, 4),
    Slide::beside(RailKind::KstBernoulliL, 1),
    Slide::beside(RailKind::KstBernoulliR, 5),
];

/// Where a SkyTrax rail leads, as every saved course has it: a slide winds
/// down around the column from an exit of one piece to an exit of the piece
/// under it, and a Bernoulli rail turns back towards the cell beside the one
/// it left. Both end [`KST_HEIGHT`] small stackers lower.
pub(crate) struct Slide {
    pub kind: RailKind,
    /// Sides from the upper exit to the lower one.
    turn: u8,
    /// Sides from the upper exit to the cell the rail ends in, `None` for the
    /// cell it starts in.
    beside: Option<u8>,
}

impl Slide {
    const fn around(kind: RailKind, turn: u8) -> Slide {
        Slide {
            kind,
            turn,
            beside: None,
        }
    }

    const fn beside(kind: RailKind, beside: u8) -> Slide {
        Slide {
            kind,
            turn: 6 - beside,
            beside: Some(beside),
        }
    }

    pub(crate) fn element(&self) -> Element {
        Element::try_from(&self.kind).expect("a SkyTrax rail is an element of its own")
    }

    /// Cell and world side the rail ends at, coming from `side` of `cell`.
    pub(crate) fn end(&self, cell: Cell, side: u8) -> (Cell, u8) {
        let target = match self.beside {
            Some(turn) => neighbour(cell, (side + turn) % 6),
            None => cell,
        };
        (target, (side + self.turn) % 6)
    }
}

/// Cells beside `cell` a SkyTrax rail of `kind` between sides `from` and `to`
/// swings out into: those a slide passes on its way around the column, or the
/// one cell both ends of a Bernoulli rail face. Empty for other rails.
pub(crate) fn swept(kind: &RailKind, cell: Cell, from: u8, to: u8) -> Vec<Cell> {
    let around = match kind {
        RailKind::KstBernoulliL | RailKind::KstBernoulliR => vec![from],
        RailKind::KstSlide60L
        | RailKind::KstSlide60R
        | RailKind::KstSlide120L
        | RailKind::KstSlide120R => {
            let turn = (to + 6 - from) % 6;
            if turn <= 3 {
                (0..=turn).map(|i| (from + i) % 6).collect()
            } else {
                (0..=6 - turn).map(|i| (from + 6 - i) % 6).collect()
            }
        }
        _ => Vec::new(),
    };
    around.into_iter().map(|s| neighbour(cell, s)).collect()
}

/// Small stackers a SkyTrax piece or tall pillar holds what stands on it
/// above its own underside.
pub const KST_HEIGHT: i32 = 4;

/// Whether `kind` is a SkyTrax piece: it stands on a tall SkyTrax pillar and
/// on other SkyTrax pieces, which other tiles do not.
pub(crate) fn is_skytrax(kind: &TileKind) -> bool {
    COLUMN_TILES.contains(kind)
        || COLUMN_CATCHERS.contains(kind)
        || matches!(
            kind,
            TileKind::KstStarter
                | TileKind::KstFinish
                | TileKind::Kst2In1L
                | TileKind::Kst2In1R
                | TileKind::Kst3In1
                | TileKind::KstCurveDrop
        )
}

/// Small stackers a zipline's end stands below its start. In 34 of 35 saved
/// ziplines it is 3 to 7, mostly 7.
pub(crate) const ROPE_DROP: std::ops::RangeInclusive<i32> = 4..=7;

/// Small stackers below a zipline's rope, taken between the undersides of its
/// two ends, that stay empty for the weight running along it. In saved
/// courses no tile comes closer than 3.8.
pub(crate) const ROPE_ROOM: f32 = 4.0;

/// Finishes an open end may close with. The finish arena takes
/// the marble through local side 3.
pub(crate) const FINISH_TILES: [TileKind; 4] = [
    TileKind::KstFinish,
    TileKind::GoalBasin,
    TileKind::GoalRail,
    TileKind::FinishArena,
];

/// Starts a course may have. A spinner lets one
/// marble out of every gate with something attached, like a starter.
pub(crate) const START_TILES: [TileKind; 4] = [
    TileKind::Starter,
    TileKind::KstStarter,
    TileKind::DomeStarter,
    TileKind::Spinner,
];

/// More action pieces, besides [`ACTION_TILES`]: the
/// lever and the elevator lift the marble, the funnel (`Spiral`) drops it
/// through a clear layer into a catch like a drop, the volcano lets three
/// marbles out, the transfer hands the marble on a little lower, and the
/// screws and the queue take it in above groove height. The tip tube is not
/// here: it lets no marble out before it holds three.
pub(crate) const EXTRA_ACTION_TILES: [TileKind; 31] = [
    TileKind::Lever,
    TileKind::Elevator,
    TileKind::Spiral,
    TileKind::Volcano,
    TileKind::Transfer,
    TileKind::Catapult,
    TileKind::ZiplineStart,
    TileKind::Trampolin0,
    TileKind::ScrewSmall,
    TileKind::ScrewMedium,
    TileKind::ScrewLarge,
    TileKind::Queue,
    TileKind::Flip,
    TileKind::Bridge,
    TileKind::MixerOffsetExits,
    TileKind::MixerSameExits,
    TileKind::Turntable,
    TileKind::Trampolin1,
    TileKind::Trampolin2,
    TileKind::DropdownSwitchLeft,
    TileKind::DropdownSwitchRight,
    TileKind::LiftSmall,
    TileKind::LiftLarge,
    TileKind::ThreeEntranceFunnel,
    TileKind::K2In1Slope,
    TileKind::K3In1Slope,
    TileKind::KCurveSlope1,
    TileKind::KCurveSlope2,
    TileKind::K120DoubleCurveSlope,
    TileKind::KCrossingSlope,
    TileKind::KBoomerangSlope,
];

/// Small stackers a flip lifts its marble: it leaves 2.9 higher, onto the
/// clear layer over the piece that fed it.
const FLIP_LIFT: i32 = 8;

/// Small stackers the large lift raises a marble: it leaves 7.83 above its
/// underside.
const LIFT_LARGE: i32 = 21;

/// Height of a piece's groove above its underside, where most exits sit.
const GROOVE: f32 = 0.27;

/// Small stackers above a transfer the piece feeding it stands: its entry
/// sits 3.87 above the transfer's underside.
const TRANSFER_FEED: i32 = 10;

/// Small stackers above a transfer the piece it hands the marble to stands.
/// The flow model takes the marble over from 3 below to 8 above.
const TRANSFER_OUT: i32 = 7;

/// Small stackers the elevator lifts a marble: it leaves 5.31 above its
/// underside, the groove of a neighbour 14 small stackers higher.
const ELEVATOR_LIFT: i32 = 14;

/// Small stackers a catch stands below the drop above it, as most saved
/// courses build it.
const DROP_TO_CATCH: i32 = 7;

/// Small stackers a cascade lifts the marble: it releases it 3.55 above its
/// underside, and a neighbour 9 small stackers higher takes it at groove
/// height (0.27 + 9 * 0.36 = 3.51).
const CASCADE_LIFT: i32 = 9;

/// Small stackers the tile feeding a splash stands above it: its exit then
/// sits 0.27 + 8 * 0.36 = 3.15 above the splash, inside the window the splash
/// catches marbles in (2.2 to 4.4).
const SPLASH_DROP: i32 = 8;

/// Whether the generator knows where to put `kind`, so it can be required.
pub fn can_place(kind: &TileKind) -> bool {
    placeable_kinds().contains(kind)
}

/// Every kind the generator can place, so callers can offer them as required.
/// A catch goes in under a drop, a funnel, after a catapult's throw or a
/// trampoline's bounce, a SkyTrax catcher under a SkyTrax drop.
pub fn placeable_kinds() -> Vec<TileKind> {
    PATH_TILES
        .iter()
        .chain(&ACTION_TILES)
        .chain(&FINISH_TILES)
        .chain(&START_TILES)
        .chain(&EXTRA_PATH_TILES)
        .chain(&EXTRA_ACTION_TILES)
        .chain(&COLUMN_TILES)
        .chain([&TileKind::Catch, &TileKind::KstMultiCatcher])
        .cloned()
        .collect()
}

#[derive(Clone, Debug, Serialize)]
pub struct PlannedTile {
    pub cell: Cell,
    pub kind: TileKind,
    pub rotation: i32,
    /// Height of the tile's underside above the plate, in small stackers,
    /// counting a tower under it as [`TOWER_HEIGHT`] and a SkyTrax piece or
    /// pillar as what it holds the tile up by.
    pub height: i32,
    pub support: Support,
    /// Clear layer (index into [`Plan::layers`]) the tile stands on instead
    /// of a plate; its height then counts from the plate as well.
    pub layer: Option<usize>,
}

/// What holds a tile above the plate or clear layer of its cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Support {
    Stackers,
    /// A stacker tower, with `height - TOWER_HEIGHT` small stackers between
    /// the tower and the tile.
    Tower {
        closed: bool,
    },
    /// A stacker tower with a double balcony on it, the tile on the tower's
    /// side, `height - BALCONY_HEIGHT` small stackers above it.
    Balcony {
        closed: bool,
    },
    /// The free side of the double balcony that holds the tile (index into
    /// [`Plan::tiles`]) in the cell beside it. Nothing stands under it.
    Beside(usize),
    /// SkyTrax pillars, the tall ones at the bottom.
    Pillar {
        tall: i32,
        low: i32,
    },
    /// The SkyTrax piece (index into [`Plan::tiles`]) right under it.
    Piece(usize),
}

/// A stacker tower is fourteen small stackers tall.
pub const TOWER_HEIGHT: i32 = 14;

/// Small stackers what stands on a double balcony starts at: the balcony lies
/// on a tower, as in every saved course, and is one small stacker thick.
pub const BALCONY_HEIGHT: i32 = TOWER_HEIGHT + 1;

/// Most small stackers between a double balcony and a tile on it. Saved
/// courses rarely go further.
const BALCONY_STACK: i32 = 8;

/// Whether the builder puts `kind` on a double balcony: flat pieces without a
/// mechanism that a push could knock off its edge.
fn suits_balcony(kind: &TileKind) -> bool {
    *kind == TileKind::Starter || PATH_TILES.contains(kind)
}

fn tower_kind(closed: bool) -> TileKind {
    if closed {
        TileKind::StackerTowerClosed
    } else {
        TileKind::StackerTowerOpened
    }
}

/// Retainer ids of towers in generated courses start here; ids below it
/// belong to plates and clear layers.
const FIRST_TOWER_ID: i32 = 1000;

/// Retainer ids of double balconies start here, after the tile on their
/// tower's side.
const FIRST_BALCONY_ID: i32 = 5000;

/// Retainer ids of SkyTrax pieces start here, one per tile.
const FIRST_SKYTRAX_ID: i32 = 2000;

/// Retainer ids of SkyTrax pillars start here, [`PILLAR_IDS`] per tile.
const FIRST_PILLAR_ID: i32 = 10_000;
const PILLAR_IDS: i32 = 100;

/// Layer ids of clear layers in generated courses start here, after the
/// plates' ids.
const FIRST_CLEAR_LAYER_ID: i32 = 300;

/// Cells of a large clear layer around its centre, in the order the app
/// numbers them.
const LARGE_LAYER_CELLS: [Cell; 19] = [
    (0, 0),
    (-1, 0),
    (-1, 1),
    (0, 1),
    (1, 0),
    (1, -1),
    (0, -1),
    (0, -2),
    (-1, -1),
    (-2, 0),
    (-2, 1),
    (-2, 2),
    (-1, 2),
    (0, 2),
    (1, 1),
    (2, 0),
    (2, -1),
    (2, -2),
    (1, -2),
];

/// The two ways the app props up a large clear layer: three pillars under
/// alternating corners.
const LARGE_LAYER_PILLARS: [[Cell; 3]; 2] =
    [[(-2, 0), (0, 2), (2, -2)], [(-2, 2), (0, -2), (2, 0)]];

/// Small stackers at least between a tile on the plate and the lower edge of
/// a clear layer above it, the gap builders leave in saved courses (about one
/// course in twenty goes lower).
pub(crate) const UNDER_GAP: i32 = 4;

/// A large clear layer on three pillars, each standing on the plates or on
/// a lower clear layer.
#[derive(Clone, Debug, Serialize)]
pub struct PlannedLayer {
    pub center: Cell,
    /// Lower edge, in small stackers; tiles stand on it one higher.
    pub height: i32,
    /// Cells the pillars stand in.
    pub pillars: Vec<Cell>,
    /// Per pillar, the lower clear layer it stands on, `None` for the plate.
    pub pillar_on: Vec<Option<usize>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlannedRail {
    pub from: (Cell, u8),
    pub to: (Cell, u8),
    /// Tiles at the two ends, as indices into [`Plan::tiles`]; a cell can
    /// hold two tiles (a drop over a catch).
    pub from_tile: usize,
    pub to_tile: usize,
    pub kind: RailKind,
    pub length: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Plan {
    /// Required pieces the builder could not place.
    pub missing_required: Vec<TileKind>,
    pub plates: Vec<Cell>,
    pub layers: Vec<PlannedLayer>,
    pub tiles: Vec<PlannedTile>,
    pub rails: Vec<PlannedRail>,
    /// Elements the course uses.
    pub elements: HashMap<Element, i32>,
    pub score: i32,
}

/// Small deterministic PRNG (xorshift64*), so courses can be regenerated from
/// their seed.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n.max(1) as u64) as usize
    }

    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Open {
    /// Index of the tile the marble leaves.
    pub tile: usize,
    pub cell: Cell,
    pub side: u8,
    pub height: i32,
    /// Pieces the marble passed since it last lost height, the tile it leaves
    /// and level rails included.
    pub level_run: u32,
    /// Tiles from the start to here, the start not counted.
    pub depth: u32,
    /// The marble leaves at a height no tile exit describes (a cascade's
    /// lift), so only a direct neighbour can take it, not a rail.
    pub adjacent_only: bool,
}

/// Where a marble leaving an open end goes for one extension: the cell of the
/// next tile, the cells a rail crosses, the rail, and the next tile's height.
pub(crate) struct Reach {
    pub target: Cell,
    pub between: Vec<Cell>,
    /// Cells of `between` the rail crosses under a clear layer.
    pub below: Vec<Cell>,
    pub rail: Option<StraightRailLength>,
    pub height: i32,
    pub entry: u8,
    pub drop: i32,
}

/// Why a piece did not go onto a [`Reach`].
pub(crate) enum Refusal {
    /// The rail is not in stock, so no other piece fits this reach either.
    NoRail,
    Piece,
}

#[derive(Clone)]
pub(crate) struct Builder<'a> {
    pub cat: &'a Catalogue,
    pub rng: Rng,
    pub stock: HashMap<Element, i32>,
    pub used: HashMap<Element, i32>,
    /// Cells of the plates. Shared, since a search copies the builder for
    /// every piece it tries and the plates never change.
    pub board: Rc<HashMap<Cell, (usize, usize)>>,
    pub taken: HashSet<Cell>,
    pub tiles: Vec<PlannedTile>,
    pub rails: Vec<PlannedRail>,
    pub plates: Vec<Cell>,
    pub layers: Vec<PlannedLayer>,
    /// Cells covered by a clear layer: the layer and the height tiles stand
    /// on there. Nothing stands under a layer.
    pub layer_cells: HashMap<Cell, (usize, i32)>,
    /// Required pieces not placed yet, one entry per piece.
    pub required: Vec<TileKind>,
    /// Tile a marble entered in the last action placement (the drop of a
    /// drop over a catch, otherwise the placed piece).
    pub entered_tile: usize,
    /// World side the next path tile placed must have among its exits.
    pub want_exit: Option<u8>,
    /// Plate cells under a clear layer holding a tile or a rail.
    pub taken_under: HashSet<Cell>,
    /// Cells a rail crosses under a clear layer: nothing goes on the layer
    /// above, since the final collision check treats a tile as a column
    /// reaching down to the plate.
    pub rail_under: HashSet<Cell>,
    /// Cells a clear layer's pillar stands in.
    pub pillar_cells: HashSet<Cell>,
    /// Cells where a clear layer covers a lower one: the lower layer and the
    /// height tiles stand on there, the floor of the cell's slot under the
    /// upper layer.
    pub lower_cells: HashMap<Cell, (usize, i32)>,
    /// Steps down onto a neighbouring tile without a rail.
    pub ledges: u32,
}

impl Builder<'_> {
    pub(crate) fn placed(&mut self, kind: &TileKind) {
        if let Some(i) = self.required.iter().position(|k| k == kind) {
            self.required.remove(i);
        }
    }

    pub(crate) fn take(&mut self, element: &Element, n: i32) -> bool {
        if n == 0 {
            return true;
        }
        let left = self.stock.get(element).copied().unwrap_or(0);
        if left < n {
            return false;
        }
        self.stock.insert(element.clone(), left - n);
        *self.used.entry(element.clone()).or_insert(0) += n;
        true
    }

    pub(crate) fn give_back(&mut self, element: &Element, n: i32) {
        *self.stock.entry(element.clone()).or_insert(0) += n;
        *self.used.entry(element.clone()).or_insert(0) -= n;
    }

    /// What to put under `kind` for it to stand `height` small stackers up,
    /// going by the stock: SkyTrax pillars for a SkyTrax piece, a tower for
    /// a tile high enough to stand on one, else stackers. Other tiles stand
    /// on SkyTrax pillars, a low one on top, where the stackers run out.
    pub(crate) fn support_for(&self, kind: &TileKind, height: i32) -> Support {
        if height == 0 {
            return Support::Stackers;
        }
        let s = |e: Element| self.stock.get(&e).copied().unwrap_or(0);
        let pillar = |least_low: i32| {
            let tall = ((height - least_low).max(0) / KST_HEIGHT).min(s(Element::KstHs20));
            let low = height - tall * KST_HEIGHT;
            (low <= s(Element::KstHs5)).then_some(Support::Pillar { tall, low })
        };
        if is_skytrax(kind)
            && let Some(support) = pillar(0)
        {
            return support;
        }
        if height >= TOWER_HEIGHT {
            // The closed tower first, since the open one lets marbles drop
            // through it.
            for closed in [true, false] {
                if Element::elements_for_tilekind(&tower_kind(closed))
                    .into_iter()
                    .all(|e| s(e) > 0)
                {
                    return Support::Tower { closed };
                }
            }
        }
        if s(Element::Stacker) < height / 2 || s(Element::StackerSmall) < height % 2 {
            return pillar(1).unwrap_or(Support::Stackers);
        }
        Support::Stackers
    }

    /// Whether the stock has a double balcony and a tower to put it on.
    pub(crate) fn has_balcony(&self) -> bool {
        let has = |e: Element| self.stock.get(&e).is_some_and(|n| *n > 0);
        has(Element::DoubleBalcony)
            && [true, false].into_iter().any(|closed| {
                Element::elements_for_tilekind(&tower_kind(closed))
                    .into_iter()
                    .all(has)
            })
    }

    /// What to put under `kind` in `cell`, like [`Builder::support_for`], but
    /// the free side of a double balcony where a tile next to `cell` stands on
    /// a tower: that tile's support changes to the balcony then.
    fn support_beside(&mut self, cell: Cell, kind: &TileKind, height: i32) -> Support {
        let fits = |h: i32| (BALCONY_HEIGHT..=BALCONY_HEIGHT + BALCONY_STACK).contains(&h);
        if fits(height)
            && suits_balcony(kind)
            && self
                .stock
                .get(&Element::DoubleBalcony)
                .is_some_and(|n| *n > 0)
        {
            let layer = self.layer_of(cell);
            let surface = self.surface(cell);
            let on_tower = self.tiles.iter().enumerate().find_map(|(i, t)| {
                let Support::Tower { closed } = t.support else {
                    return None;
                };
                ((0..6).any(|s| neighbour(t.cell, s) == cell)
                    && t.layer == layer
                    && fits(t.height - surface)
                    && suits_balcony(&t.kind))
                .then_some((i, closed, t.height - surface))
            });
            if let Some((i, closed, stack)) = on_tower {
                let old = self.tiles[i].support;
                let new = Support::Balcony { closed };
                self.give_support_back(stack, old);
                if self.take_support(stack, new) {
                    self.tiles[i].support = new;
                    return Support::Beside(i);
                }
                let restored = self.take_support(stack, old);
                debug_assert!(restored, "what was just given back is there");
            }
        }
        self.support_for(kind, height)
    }

    /// Elements of `support` under a tile `height` small stackers up.
    fn support_elements(height: i32, support: Support) -> Vec<(Element, i32)> {
        let mut needed = Vec::new();
        let stack = match support {
            Support::Stackers => height,
            Support::Tower { closed } => {
                needed.extend(
                    Element::elements_for_tilekind(&tower_kind(closed))
                        .into_iter()
                        .map(|e| (e, 1)),
                );
                height - TOWER_HEIGHT
            }
            Support::Balcony { closed } => {
                needed.extend(
                    Element::elements_for_tilekind(&tower_kind(closed))
                        .into_iter()
                        .map(|e| (e, 1)),
                );
                needed.push((Element::DoubleBalcony, 1));
                height - BALCONY_HEIGHT
            }
            Support::Beside(_) => height - BALCONY_HEIGHT,
            Support::Pillar { tall, low } => {
                return vec![(Element::KstHs20, tall), (Element::KstHs5, low)];
            }
            Support::Piece(_) => return Vec::new(),
        };
        needed.push((Element::Stacker, stack / 2));
        needed.push((Element::StackerSmall, stack % 2));
        needed
    }

    fn take_all(&mut self, needed: Vec<(Element, i32)>) -> bool {
        let mut taken = Vec::new();
        for (element, n) in &needed {
            if !self.take(element, *n) {
                for (e, n) in taken {
                    self.give_back(&e, n);
                }
                return false;
            }
            taken.push((element.clone(), *n));
        }
        true
    }

    pub(crate) fn take_support(&mut self, height: i32, support: Support) -> bool {
        self.take_all(Self::support_elements(height, support))
    }

    pub(crate) fn give_support_back(&mut self, height: i32, support: Support) {
        for (element, n) in Self::support_elements(height, support) {
            self.give_back(&element, n);
        }
    }

    /// Takes the elements for a tile `height` small stackers above what its
    /// cell offers, held by `support`.
    pub(crate) fn take_tile(&mut self, kind: &TileKind, height: i32, support: Support) -> bool {
        let mut needed: Vec<(Element, i32)> = Element::elements_for_tilekind(kind)
            .into_iter()
            .map(|e| (e, 1))
            .collect();
        needed.extend(Self::support_elements(height, support));
        self.take_all(needed)
    }

    /// Height tiles in `cell` stand on: a clear layer's top or the plate.
    pub(crate) fn surface(&self, cell: Cell) -> i32 {
        self.layer_cells.get(&cell).map_or(0, |(_, s)| *s)
    }

    pub(crate) fn layer_of(&self, cell: Cell) -> Option<usize> {
        self.layer_cells.get(&cell).map(|(l, _)| *l)
    }

    /// Whether a tile `height` small stackers up in `cell` goes on the plate
    /// under the clear layer there: at least
    /// [`UNDER_GAP`] below the layer's lower edge and not on a pillar's cell.
    pub(crate) fn under_slot(&self, cell: Cell, height: i32) -> bool {
        self.board.contains_key(&cell)
            && !self.pillar_cells.contains(&cell)
            && height >= self.under_floor(cell)
            && self
                .layer_cells
                .get(&cell)
                // The layer's lower edge is one below its surface.
                .is_some_and(|(_, surface)| height + UNDER_GAP < *surface)
    }

    /// Whether a tile `height` small stackers up fits into `cell`.
    pub(crate) fn free_at(&self, cell: Cell, height: i32) -> bool {
        if self.under_slot(cell, height) {
            return !self.taken_under.contains(&cell);
        }
        if self
            .layer_cells
            .get(&cell)
            .is_some_and(|(_, s)| height < *s)
        {
            return false;
        }
        self.free(cell) && !self.rail_under.contains(&cell)
    }

    /// Height a tile `height` small stackers up in `cell` stands on.
    /// Height the slot under a clear layer starts at: a lower layer's
    /// surface where one covers the cell, otherwise the plate.
    pub(crate) fn under_floor(&self, cell: Cell) -> i32 {
        self.lower_cells.get(&cell).map_or(0, |(_, s)| *s)
    }

    pub(crate) fn surface_at(&self, cell: Cell, height: i32) -> i32 {
        if self.under_slot(cell, height) {
            self.under_floor(cell)
        } else {
            self.surface(cell)
        }
    }

    /// Clear layer a tile `height` small stackers up in `cell` stands on.
    pub(crate) fn layer_at(&self, cell: Cell, height: i32) -> Option<usize> {
        if self.under_slot(cell, height) {
            self.lower_cells.get(&cell).map(|(l, _)| *l)
        } else {
            self.layer_of(cell)
        }
    }

    /// Marks `cell` taken at the slot a tile `height` small stackers up uses.
    pub(crate) fn occupy(&mut self, cell: Cell, height: i32) {
        if self.under_slot(cell, height) {
            self.taken_under.insert(cell);
        } else {
            self.taken.insert(cell);
        }
    }

    /// Whether `cell` still has room for a tile at some height.
    pub(crate) fn roomy(&self, cell: Cell) -> bool {
        self.free(cell)
            || (self.board.contains_key(&cell)
                && self.layer_cells.contains_key(&cell)
                && !self.pillar_cells.contains(&cell)
                && !self.taken_under.contains(&cell))
    }

    /// Puts a large clear layer with its lower edge `height` small stackers
    /// up around `center`, on the pillars of `LARGE_LAYER_PILLARS[pillars]`,
    /// if the stock and the free cells allow it.
    pub(crate) fn add_layer_at(&mut self, center: Cell, height: i32, pillars: usize) -> bool {
        let cells: Vec<Cell> = LARGE_LAYER_CELLS
            .iter()
            .map(|o| (center.0 + o.0, center.1 + o.1))
            .collect();
        if height < 1
            || cells
                .iter()
                .any(|c| !self.free(*c) || self.layer_cells.contains_key(c))
        {
            return false;
        }
        let s = |e: Element| self.stock.get(&e).copied().unwrap_or(0);
        if s(Element::LargeClearLayer) < 1
            || s(Element::Stacker) < 3 * (height / 2)
            || s(Element::StackerSmall) < 3 * (height % 2)
        {
            return false;
        }
        let taken = self.take(&Element::LargeClearLayer, 1)
            && self.take(&Element::Stacker, 3 * (height / 2))
            && self.take(&Element::StackerSmall, 3 * (height % 2));
        debug_assert!(taken, "stock was checked above");
        let index = self.layers.len();
        for c in &cells {
            self.layer_cells.insert(*c, (index, height + 1));
        }
        let pillars: Vec<Cell> = LARGE_LAYER_PILLARS[pillars % 2]
            .iter()
            .map(|o| (center.0 + o.0, center.1 + o.1))
            .collect();
        self.pillar_cells.extend(pillars.iter().copied());
        self.layers.push(PlannedLayer {
            center,
            height,
            pillars,
            pillar_on: vec![None; 3],
        });
        true
    }

    /// Small stackers in the pillars of layer `i`: each fills the gap from
    /// what it stands on to the layer's lower edge.
    pub(crate) fn pillar_units(&self, i: usize) -> i32 {
        let layer = &self.layers[i];
        layer
            .pillar_on
            .iter()
            .map(|on| layer.height - on.map_or(0, |l| self.layers[l].height + 1))
            .sum()
    }

    /// Puts a large clear layer with its lower edge `height` small stackers
    /// up around `center` partly over the clear layer `lower`, on the pillars
    /// of `LARGE_LAYER_PILLARS[pillars]`: those in `lower`'s cells stand on
    /// it, the others on free plate cells. Tiles on `lower` can then stand
    /// under it like tiles on the plate under a terrace, see
    /// [`Builder::under_slot`]. Refused when the pillars need more than
    /// `max_units` small stackers.
    pub(crate) fn add_layer_on(
        &mut self,
        lower: usize,
        center: Cell,
        height: i32,
        pillars: usize,
        max_units: i32,
    ) -> bool {
        let lower_top = self.layers[lower].height + 1;
        // Room for a tile and its gap between the two layers.
        if height < lower_top + UNDER_GAP + 2 {
            return false;
        }
        let cells: Vec<Cell> = LARGE_LAYER_CELLS
            .iter()
            .map(|o| (center.0 + o.0, center.1 + o.1))
            .collect();
        let mut over = 0;
        for c in &cells {
            if !self.free(*c) || self.taken_under.contains(c) || self.lower_cells.contains_key(c) {
                return false;
            }
            match self.layer_of(*c) {
                None => {}
                Some(l) if l == lower => over += 1,
                Some(_) => return false,
            }
        }
        if over == 0 {
            return false;
        }
        let spots: Vec<Cell> = LARGE_LAYER_PILLARS[pillars % 2]
            .iter()
            .map(|o| (center.0 + o.0, center.1 + o.1))
            .collect();
        let mut pillar_on = Vec::new();
        let mut units = Vec::new();
        for c in &spots {
            if self.layer_of(*c) == Some(lower) {
                pillar_on.push(Some(lower));
                units.push(height - lower_top);
            } else if self.pillar_cells.contains(c) {
                return false;
            } else {
                pillar_on.push(None);
                units.push(height);
            }
        }
        if units.iter().sum::<i32>() > max_units {
            return false;
        }
        let s = |e: Element| self.stock.get(&e).copied().unwrap_or(0);
        let large: i32 = units.iter().map(|n| n / 2).sum();
        let small: i32 = units.iter().map(|n| n % 2).sum();
        if s(Element::LargeClearLayer) < 1
            || s(Element::Stacker) < large
            || s(Element::StackerSmall) < small
        {
            return false;
        }
        let taken = self.take(&Element::LargeClearLayer, 1)
            && self.take(&Element::Stacker, large)
            && self.take(&Element::StackerSmall, small);
        debug_assert!(taken, "stock was checked above");
        let index = self.layers.len();
        for c in &cells {
            if let Some(below) = self.layer_cells.insert(*c, (index, height + 1)) {
                self.lower_cells.insert(*c, below);
            }
        }
        self.pillar_cells.extend(spots.iter().copied());
        self.layers.push(PlannedLayer {
            center,
            height,
            pillars: spots,
            pillar_on,
        });
        true
    }

    /// Takes away the clear layers no tile stands on and gives their
    /// elements back. A layer carrying a used layer's pillar stays.
    pub(crate) fn drop_unused_layers(&mut self) {
        let mut used: HashSet<usize> = self.tiles.iter().filter_map(|t| t.layer).collect();
        loop {
            let carried: Vec<usize> = used
                .iter()
                .flat_map(|&l| self.layers[l].pillar_on.iter().flatten().copied())
                .filter(|l| !used.contains(l))
                .collect();
            if carried.is_empty() {
                break;
            }
            used.extend(carried);
        }
        let mut remap: HashMap<usize, usize> = HashMap::new();
        let mut kept = Vec::new();
        for i in 0..self.layers.len() {
            if used.contains(&i) {
                remap.insert(i, kept.len());
                kept.push(self.layers[i].clone());
            } else {
                let units: Vec<i32> = {
                    let layer = &self.layers[i];
                    layer
                        .pillar_on
                        .iter()
                        .map(|on| layer.height - on.map_or(0, |l| self.layers[l].height + 1))
                        .collect()
                };
                self.give_back(&Element::LargeClearLayer, 1);
                self.give_back(&Element::Stacker, units.iter().map(|n| n / 2).sum());
                self.give_back(&Element::StackerSmall, units.iter().map(|n| n % 2).sum());
            }
        }
        for layer in &mut kept {
            for on in &mut layer.pillar_on {
                *on = on.and_then(|l| remap.get(&l).copied());
            }
        }
        self.layers = kept;
        // Lower layers come first, so a later layer's cells cover theirs.
        self.layer_cells.clear();
        self.lower_cells.clear();
        for (i, layer) in self.layers.iter().enumerate() {
            for o in LARGE_LAYER_CELLS {
                let c = (layer.center.0 + o.0, layer.center.1 + o.1);
                if let Some(below) = self.layer_cells.insert(c, (i, layer.height + 1)) {
                    self.lower_cells.insert(c, below);
                }
            }
        }
        for t in &mut self.tiles {
            t.layer = t.layer.and_then(|l| remap.get(&l).copied());
        }
        self.pillar_cells = self.layers.iter().flat_map(|l| l.pillars.clone()).collect();
    }

    pub(crate) fn free(&self, cell: Cell) -> bool {
        self.board.contains_key(&cell) && !self.taken.contains(&cell)
    }

    pub(crate) fn available(&self, kinds: &[TileKind]) -> Vec<TileKind> {
        kinds
            .iter()
            .filter(|k| self.cat.get(k).is_some())
            .filter(|k| {
                Element::elements_for_tilekind(k)
                    .iter()
                    .all(|e| self.stock.get(e).copied().unwrap_or(0) > 0)
            })
            .cloned()
            .collect()
    }

    /// Places `kind` at `cell` so that it accepts a marble entering through
    /// world side `entry`. Returns the world sides the marble can leave by.
    fn place(&mut self, cell: Cell, kind: &TileKind, entry: u8, height: i32) -> Option<Vec<u8>> {
        let spec: &TileSpec = self.cat.get(kind)?;
        let mut rotations: Vec<i32> = (0..6).collect();
        self.rng.shuffle(&mut rotations);
        for rotation in rotations {
            let local = local_side(entry, rotation);
            let mut outs: Vec<Port> = spec
                .next(Port::Side(local), 0)
                .iter()
                .map(|t| t.to)
                .collect();
            if let Some(t) = spec.next(Port::Side(local), 0).first()
                && let Some((_, state)) = t.switch
            {
                outs.extend(spec.next(Port::Side(local), state).iter().map(|t| t.to));
            }
            outs.dedup();
            if outs.is_empty() {
                continue;
            }
            let finishes = outs.iter().all(|p| *p == Port::Outside);
            let sides: Vec<u8> = outs
                .iter()
                .filter_map(|p| match p {
                    Port::Side(s) => Some(world_side(*s, rotation)),
                    _ => None,
                })
                .collect();
            if !finishes && sides.len() != outs.len() {
                continue;
            }
            if self.want_exit.is_some_and(|w| !sides.contains(&w)) {
                continue;
            }
            let stack = height - self.surface_at(cell, height);
            if stack < 0 {
                return None;
            }
            let support = if self.under_slot(cell, height) {
                self.support_for(kind, stack)
            } else {
                self.support_beside(cell, kind, stack)
            };
            if !self.take_tile(kind, stack, support) {
                return None;
            }
            let layer = self.layer_at(cell, height);
            self.occupy(cell, height);
            self.tiles.push(PlannedTile {
                cell,
                kind: kind.clone(),
                rotation,
                height,
                support,
                layer,
            });
            self.placed(kind);
            return Some(sides);
        }
        None
    }

    /// Places an action piece at `cell` for a marble arriving through world
    /// side `entry` from a tile standing `from_height` small stackers high,
    /// and returns where marbles go on. `height` is the stack the piece would
    /// stand on when the marble rolls in at groove height.
    fn place_action(
        &mut self,
        cell: Cell,
        kind: &TileKind,
        entry: u8,
        height: i32,
        from_height: i32,
        through_rail: bool,
    ) -> Option<Vec<Open>> {
        let mut rotations: Vec<i32> = (0..6).collect();
        self.rng.shuffle(&mut rotations);
        if matches!(
            kind,
            TileKind::Drop | TileKind::Spiral | TileKind::ThreeEntranceFunnel
        ) {
            return self.place_drop(cell, kind, entry, height, through_rail);
        }
        if COLUMN_TILES.contains(kind) {
            return self.place_fall(cell, kind, entry, height);
        }
        if *kind == TileKind::Bridge {
            return self.place_bridge(cell, entry, height);
        }
        if matches!(kind, TileKind::Catapult | TileKind::ZiplineStart) {
            return self.place_pair(cell, kind, entry, height, from_height);
        }
        if matches!(
            kind,
            TileKind::Trampolin0 | TileKind::Trampolin1 | TileKind::Trampolin2
        ) {
            if through_rail || height != from_height {
                return None;
            }
            return self.place_trampoline(cell, kind, entry, from_height);
        }
        let (rotation, height, outs, adjacent_only): (i32, i32, Vec<(u8, i32)>, bool) = match kind {
            // In through local side 0 at groove height, out through side 3
            // after the lift.
            TileKind::Cascade => {
                let rotation = (0..6).find(|r| local_side(entry, *r) == 0)?;
                (
                    rotation,
                    height,
                    vec![(world_side(3, rotation), height + CASCADE_LIFT)],
                    true,
                )
            }
            // In through local side 3 at groove height, lifted out through
            // side 0 to the neighbour as high as a cascade's.
            TileKind::Lever => {
                let rotation = (0..6).find(|r| local_side(entry, *r) == 3)?;
                (
                    rotation,
                    height,
                    vec![(world_side(0, rotation), height + CASCADE_LIFT)],
                    true,
                )
            }
            // In through local side 3, up the shaft and out through side 2.
            TileKind::Elevator => {
                let rotation = (0..6).find(|r| local_side(entry, *r) == 3)?;
                (
                    rotation,
                    height,
                    vec![(world_side(2, rotation), height + ELEVATOR_LIFT)],
                    false,
                )
            }
            // In through local side 0, up and out through side 3.
            TileKind::LiftSmall | TileKind::LiftLarge => {
                let rotation = (0..6).find(|r| local_side(entry, *r) == 0)?;
                let lift = if *kind == TileKind::LiftSmall {
                    ELEVATOR_LIFT
                } else {
                    LIFT_LARGE
                };
                (
                    rotation,
                    height,
                    vec![(world_side(3, rotation), height + lift)],
                    false,
                )
            }
            // In through local side 0 and lifted back out of the same side,
            // onto a tile on the clear layer over the piece that fed it, as
            // saved courses build it. A rail on that side would take the
            // lifted marble back down, and a layer over the flip would stop
            // its arm.
            TileKind::Flip => {
                if through_rail || self.layer_cells.contains_key(&cell) {
                    return None;
                }
                let rotation = (0..6).find(|r| local_side(entry, *r) == 0)?;
                (rotation, height, vec![(entry, height + FLIP_LIFT)], true)
            }
            // In through one end, a waiting marble shoots out of the other.
            TileKind::Cannon => {
                let rotation = *rotations
                    .iter()
                    .find(|r| matches!(local_side(entry, **r), 0 | 3))?;
                let out = (local_side(entry, rotation) + 3) % 6;
                (
                    rotation,
                    height,
                    vec![(world_side(out, rotation), height)],
                    false,
                )
            }
            // The marble drops in over an edge without an exit and three
            // marbles leave through local sides 0, 2 and 4.
            TileKind::Splash => {
                if through_rail || from_height < SPLASH_DROP {
                    return None;
                }
                let rotation = *rotations.iter().find(|r| local_side(entry, **r) % 2 == 1)?;
                let height = from_height - SPLASH_DROP;
                (
                    rotation,
                    height,
                    [0, 2, 4]
                        .iter()
                        .map(|s| (world_side(*s, rotation), height))
                        .collect(),
                    false,
                )
            }
            // A rolling marble in through local side 0 stays and lets the
            // three waiting marbles out of 1, 3 and 5.
            TileKind::Volcano => {
                let rotation = (0..6).find(|r| local_side(entry, *r) == 0)?;
                (
                    rotation,
                    height,
                    [1, 3, 5]
                        .iter()
                        .map(|s| (world_side(*s, rotation), height))
                        .collect(),
                    false,
                )
            }
            // In high through local side 0, handed out of side 3 a little
            // lower than it came in.
            TileKind::Transfer => {
                if through_rail {
                    return None;
                }
                let rotation = (0..6).find(|r| local_side(entry, *r) == 0)?;
                let height = from_height - TRANSFER_FEED;
                (
                    rotation,
                    height,
                    vec![(world_side(3, rotation), height + TRANSFER_OUT)],
                    true,
                )
            }
            // In through the highest exit from a neighbour that much higher,
            // out at groove height.
            // The mixers take the marble in at the top and send it out of a
            // lower side, the turntable drops it through a hole (not its
            // straight top lane through 0 and 3), the dropdown switch and the
            // slopes let it roll down from their raised side.
            TileKind::ScrewSmall
            | TileKind::ScrewMedium
            | TileKind::ScrewLarge
            | TileKind::Queue
            | TileKind::MixerOffsetExits
            | TileKind::MixerSameExits
            | TileKind::Turntable
            | TileKind::DropdownSwitchLeft
            | TileKind::DropdownSwitchRight
            | TileKind::K2In1Slope
            | TileKind::K3In1Slope
            | TileKind::KCurveSlope1
            | TileKind::KCurveSlope2
            | TileKind::K120DoubleCurveSlope
            | TileKind::KCrossingSlope
            | TileKind::KBoomerangSlope => {
                if through_rail {
                    return None;
                }
                let spec = self.cat.get(kind)?;
                let highest = spec.exits.iter().map(|e| e.height).fold(f32::MIN, f32::max);
                let ins: Vec<(u8, f32, u8)> = spec
                    .exits
                    .iter()
                    .filter(|e| e.height > highest - 0.01)
                    .filter(|e| !(*kind == TileKind::Turntable && e.side % 3 == 0))
                    .filter_map(|e| match spec.next(Port::Side(e.side), 0).first()?.to {
                        Port::Side(out) if out != e.side => Some((e.side, e.height, out)),
                        _ => None,
                    })
                    .collect();
                let pick = if ins.len() > 1 {
                    self.rng.below(ins.len())
                } else {
                    ins.len().checked_sub(1)?
                };
                let (top_side, top_height, out) = ins[pick];
                let feed = ((top_height - GROOVE) / SMALL_STACKER_HEIGHT).round() as i32;
                let rotation = (0..6).find(|r| local_side(entry, *r) == top_side)?;
                let height = from_height - feed;
                (
                    rotation,
                    height,
                    vec![(world_side(out, rotation), height)],
                    false,
                )
            }
            _ => return None,
        };
        if height < 0 {
            return None;
        }
        let stack = height - self.surface_at(cell, height);
        if stack < 0 {
            return None;
        }
        let support = self.support_for(kind, stack);
        if !self.take_tile(kind, stack, support) {
            return None;
        }
        let layer = self.layer_at(cell, height);
        self.occupy(cell, height);
        self.tiles.push(PlannedTile {
            cell,
            kind: kind.clone(),
            rotation,
            height,
            support,
            layer,
        });
        self.placed(kind);
        let tile = self.tiles.len() - 1;
        self.entered_tile = tile;
        Some(
            outs.into_iter()
                .map(|(side, height)| Open {
                    tile,
                    cell,
                    side,
                    height,
                    level_run: 0,
                    depth: 0,
                    adjacent_only,
                })
                .collect(),
        )
    }

    /// Places a piece that sends the marble on through the air together with
    /// the piece that takes it there: a catapult throws it onto a catch three
    /// cells on, as saved courses build it, and a zipline's weight runs four
    /// cells along the rope to the end piece, which lets its waiting marble
    /// out away from the start. The weight hangs low under the rope, so the
    /// cells below it stay empty. The marble rolls in through local side 0
    /// from a piece at least one small stacker higher, so it enters with
    /// some speed.
    fn place_pair(
        &mut self,
        cell: Cell,
        kind: &TileKind,
        entry: u8,
        height: i32,
        from_height: i32,
    ) -> Option<Vec<Open>> {
        if from_height <= height {
            return None;
        }
        let (partner, cells) = match kind {
            TileKind::Catapult => (TileKind::Catch, 3),
            _ => (TileKind::ZiplineEnd, 4),
        };
        if !self
            .available(std::slice::from_ref(&partner))
            .contains(&partner)
        {
            return None;
        }
        let rotation = (0..6).find(|r| local_side(entry, *r) == 0)?;
        let away = world_side(3, rotation);
        let between: Vec<Cell> =
            std::iter::successors(Some(neighbour(cell, away)), |c| Some(neighbour(*c, away)))
                .take(cells - 1)
                .collect();
        let far = neighbour(*between.last()?, away);
        let mut heights: Vec<i32> = if *kind == TileKind::Catapult {
            vec![height - 2, height - 4, height, height - 6]
        } else {
            ROPE_DROP.map(|drop| height - drop).collect()
        };
        heights.retain(|h| *h >= self.surface_at(far, *h) && self.free_at(far, *h));
        if *kind == TileKind::ZiplineStart {
            heights.retain(|h| {
                (1..).zip(&between).all(|(k, c)| {
                    let rope = height as f32 - (height - h) as f32 * k as f32 / cells as f32;
                    self.free(*c) && self.surface(*c) as f32 <= rope - ROPE_ROOM
                })
            });
        }
        let far_height = *heights.first()?;
        let mut rotations: Vec<i32> = (0..6).collect();
        self.rng.shuffle(&mut rotations);
        let far_rotation = if partner == TileKind::ZiplineEnd {
            rotations.into_iter().find(|r| world_side(0, *r) == away)?
        } else {
            rotations.into_iter().find(|r| {
                let out = world_side(0, *r);
                out != (away + 3) % 6 && self.free(neighbour(far, out))
            })?
        };
        let stack = height - self.surface_at(cell, height);
        let far_stack = far_height - self.surface_at(far, far_height);
        if stack < 0 || far_stack < 0 {
            return None;
        }
        let support = self.support_for(kind, stack);
        if !self.take_tile(kind, stack, support) {
            return None;
        }
        let far_support = self.support_for(&partner, far_stack);
        if !self.take_tile(&partner, far_stack, far_support) {
            return None;
        }
        for (c, k, r, h, t) in [
            (cell, kind.clone(), rotation, height, support),
            (far, partner.clone(), far_rotation, far_height, far_support),
        ] {
            let layer = self.layer_at(c, h);
            self.occupy(c, h);
            self.tiles.push(PlannedTile {
                cell: c,
                kind: k.clone(),
                rotation: r,
                height: h,
                support: t,
                layer,
            });
            self.placed(&k);
        }
        if *kind == TileKind::ZiplineStart {
            self.taken.extend(between);
        }
        let tile = self.tiles.len() - 1;
        self.entered_tile = tile - 1;
        Some(vec![Open {
            tile,
            cell: far,
            side: world_side(0, far_rotation),
            height: far_height,
            level_run: 0,
            depth: 0,
            adjacent_only: false,
        }])
    }

    /// Places a folded bridge at `cell` for a marble arriving through world
    /// side `entry` into its local side 3. The marble unfolds it across the
    /// two cells along its side 0 and rolls onto the piece in the third,
    /// which the next extension puts there at most a few small stackers
    /// lower. The two cells it spans stay free.
    fn place_bridge(&mut self, cell: Cell, entry: u8, height: i32) -> Option<Vec<Open>> {
        let kind = TileKind::Bridge;
        let rotation = (0..6).find(|r| local_side(entry, *r) == 3)?;
        let out = world_side(0, rotation);
        let first = neighbour(cell, out);
        let second = neighbour(first, out);
        let far = neighbour(second, out);
        if [first, second, far]
            .iter()
            .any(|c| !self.free(*c) || self.layer_of(*c).is_some())
        {
            return None;
        }
        let stack = height - self.surface_at(cell, height);
        if height < 0 || stack < 0 {
            return None;
        }
        let support = self.support_for(&kind, stack);
        if !self.take_tile(&kind, stack, support) {
            return None;
        }
        let layer = self.layer_at(cell, height);
        self.occupy(cell, height);
        self.taken.insert(first);
        self.taken.insert(second);
        self.tiles.push(PlannedTile {
            cell,
            kind: kind.clone(),
            rotation,
            height,
            support,
            layer,
        });
        self.placed(&kind);
        let tile = self.tiles.len() - 1;
        self.entered_tile = tile;
        Some(vec![Open {
            tile,
            cell: second,
            side: out,
            height,
            level_run: 0,
            depth: 0,
            adjacent_only: true,
        }])
    }

    /// Places a flat trampoline at `cell`, a few small stackers below the
    /// open end the marble rolls off, and a catch in the next cell on that
    /// the bounce carries the marble into. The marble arrives through world
    /// side `entry`.
    fn place_trampoline(
        &mut self,
        cell: Cell,
        kind: &TileKind,
        entry: u8,
        from_height: i32,
    ) -> Option<Vec<Open>> {
        let kind = kind.clone();
        if !self
            .available(std::slice::from_ref(&TileKind::Catch))
            .contains(&TileKind::Catch)
        {
            return None;
        }
        // A flat mat throws the marble on the way it came, a tilted one over
        // its low side 0, which may turn it. Tilted mats stand higher on the
        // piece, so the piece stands lower.
        let (rotation, on, drops) = if kind == TileKind::Trampolin0 {
            (0, (entry + 3) % 6, [6, 4, 8])
        } else {
            let mut rotations: Vec<i32> = (0..6).collect();
            self.rng.shuffle(&mut rotations);
            let r = rotations.into_iter().find(|r| world_side(0, *r) != entry)?;
            let drops = if kind == TileKind::Trampolin1 {
                [8, 6, 10]
            } else {
                [9, 7, 11]
            };
            (r, world_side(0, r), drops)
        };
        let height = drops
            .into_iter()
            .map(|d| from_height - d)
            .find(|h| *h >= self.surface_at(cell, *h) && self.free_at(cell, *h))?;
        // Flat mats in a row throw the marble from one to the next, each a
        // cell on and at most two small stackers lower, as saved courses do.
        let mut mats = vec![(cell, height)];
        let owned = Element::elements_for_tilekind(&kind)
            .first()
            .map_or(0, |e| self.stock.get(e).copied().unwrap_or(0));
        if kind == TileKind::Trampolin0 && owned > 1 && self.rng.below(2) == 0 {
            let more = 1 + self.rng.below(owned.min(4) as usize - 1);
            for _ in 0..more {
                let (last, last_height) = *mats.last().expect("one mat");
                let c = neighbour(last, on);
                let drop = self.rng.below(3) as i32;
                let h = last_height - drop;
                if !(self.free(c) && h >= self.surface_at(c, h) && self.free_at(c, h)) {
                    break;
                }
                mats.push((c, h));
            }
        }
        let (last, last_height) = *mats.last().expect("one mat");
        let next = neighbour(last, on);
        let catch_height = [2, 0, 4]
            .into_iter()
            .map(|d| last_height - d)
            .find(|h| *h >= self.surface_at(next, *h) && self.free_at(next, *h))?;
        let mut rotations: Vec<i32> = (0..6).collect();
        self.rng.shuffle(&mut rotations);
        let catch_rotation = rotations.into_iter().find(|r| {
            let out = world_side(0, *r);
            out != (on + 3) % 6 && self.free(neighbour(next, out))
        })?;
        let mut pieces = Vec::new();
        for (c, h) in &mats {
            let stack = h - self.surface_at(*c, *h);
            let support = self.support_for(&kind, stack);
            if !self.take_tile(&kind, stack, support) {
                return None;
            }
            pieces.push((*c, kind.clone(), rotation, *h, support));
        }
        let catch_stack = catch_height - self.surface_at(next, catch_height);
        let catch_support = self.support_for(&TileKind::Catch, catch_stack);
        if !self.take_tile(&TileKind::Catch, catch_stack, catch_support) {
            return None;
        }
        pieces.push((
            next,
            TileKind::Catch,
            catch_rotation,
            catch_height,
            catch_support,
        ));
        for (c, k, r, h, t) in pieces {
            let layer = self.layer_at(c, h);
            self.occupy(c, h);
            self.tiles.push(PlannedTile {
                cell: c,
                kind: k.clone(),
                rotation: r,
                height: h,
                support: t,
                layer,
            });
            self.placed(&k);
        }
        let tile = self.tiles.len() - 1;
        self.entered_tile = tile - mats.len();
        Some(vec![Open {
            tile,
            cell: next,
            side: world_side(0, catch_rotation),
            height: catch_height,
            level_run: 0,
            depth: 0,
            adjacent_only: false,
        }])
    }

    /// Places a drop straight on a clear layer at `cell` and a catch on the
    /// plate below it, so the marble falls through the layer into the catch
    /// and leaves it through local side 0 to a cell outside the layer.
    fn place_drop(
        &mut self,
        cell: Cell,
        kind: &TileKind,
        entry: u8,
        height: i32,
        through_rail: bool,
    ) -> Option<Vec<Open>> {
        // Clear layers let a marble fall through; stackers under the drop
        // would not, so it stands right on the layer.
        // Over a lower layer the catch would land on it, not on the plate.
        if self.layer_of(cell).is_none()
            || height != self.surface(cell)
            || through_rail
            || self.lower_cells.contains_key(&cell)
        {
            return None;
        }
        let catch_height = height - DROP_TO_CATCH;
        if catch_height < 0 || self.taken_under.contains(&cell) {
            return None;
        }
        // A drop takes the marble in through local side 0, a funnel through
        // side 0 or 3.
        let drop_rotation = (0..6).find(|r| {
            let local = local_side(entry, *r);
            local == 0
                || (*kind == TileKind::Spiral && local == 3)
                || (*kind == TileKind::ThreeEntranceFunnel && local.is_multiple_of(2))
        })?;
        let mut outs: Vec<i32> = (0..6).collect();
        self.rng.shuffle(&mut outs);
        // The catch hands the marble to a free cell outside the layer, not
        // through the side the marble came in by.
        let catch_rotation = outs.into_iter().find(|r| {
            let side = world_side(0, *r);
            let (dx, dy) = SIDE_OFFSETS[side as usize];
            let next = (cell.0 + dx, cell.1 + dy);
            side != entry && self.free_at(next, catch_height)
        })?;
        if !self.take_tile(kind, 0, Support::Stackers) {
            return None;
        }
        if !self.take_tile(&TileKind::Catch, catch_height, Support::Stackers) {
            for e in Element::elements_for_tilekind(kind) {
                self.give_back(&e, 1);
            }
            return None;
        }
        self.taken.insert(cell);
        self.taken_under.insert(cell);
        self.tiles.push(PlannedTile {
            cell,
            kind: kind.clone(),
            rotation: drop_rotation,
            height,
            support: Support::Stackers,
            layer: self.layer_of(cell),
        });
        self.entered_tile = self.tiles.len() - 1;
        self.tiles.push(PlannedTile {
            cell,
            kind: TileKind::Catch,
            rotation: catch_rotation,
            height: catch_height,
            support: Support::Stackers,
            layer: None,
        });
        self.placed(kind);
        self.placed(&TileKind::Catch);
        Some(vec![Open {
            tile: self.tiles.len() - 1,
            cell,
            side: world_side(0, catch_rotation),
            height: catch_height,
            level_run: 0,
            depth: 0,
            adjacent_only: false,
        }])
    }

    /// Puts SkyTrax `pieces` (kind and rotation, top down) into `cell`, each
    /// standing on the next, the first one `height` small stackers up.
    /// Returns the index of the first one's tile.
    fn place_column(
        &mut self,
        cell: Cell,
        height: i32,
        pieces: &[(TileKind, i32)],
    ) -> Option<usize> {
        let bottom = height - KST_HEIGHT * (pieces.len() as i32 - 1);
        let surface = self.surface_at(cell, height);
        if bottom < surface {
            return None;
        }
        let (last, _) = pieces.last()?;
        let support = self.support_for(last, bottom - surface);
        let mut needed = Self::support_elements(bottom - surface, support);
        for (kind, _) in pieces {
            needed.extend(
                Element::elements_for_tilekind(kind)
                    .into_iter()
                    .map(|e| (e, 1)),
            );
        }
        if !self.take_all(needed) {
            return None;
        }
        let layer = self.layer_at(cell, height);
        self.occupy(cell, height);
        let first = self.tiles.len();
        for (i, (kind, rotation)) in pieces.iter().enumerate() {
            self.tiles.push(PlannedTile {
                cell,
                kind: kind.clone(),
                rotation: *rotation,
                height: height - KST_HEIGHT * i as i32,
                support: if i + 1 < pieces.len() {
                    Support::Piece(first + i + 1)
                } else {
                    support
                },
                layer,
            });
            self.placed(kind);
        }
        Some(first)
    }

    /// Whether the stock has a `kind` besides those already in `pieces`.
    fn has_spare(&self, kind: &TileKind, pieces: &[(TileKind, i32)]) -> bool {
        let used = pieces.iter().filter(|(k, _)| k == kind).count() as i32;
        Element::elements_for_tilekind(kind)
            .iter()
            .all(|e| self.stock.get(e).copied().unwrap_or(0) > used)
    }

    /// SkyTrax pieces for a marble entering `kind` through world side `entry`
    /// and falling through its hole: `kind`, now and then another drop with a
    /// hole under that one, and a catcher turned so that the marble hits its
    /// landing spot and rolls out to a free cell none of `blocked`.
    /// Returns them top down with the side the marble leaves by.
    fn fall_pieces(
        &mut self,
        cell: Cell,
        kind: &TileKind,
        entry: u8,
        height: i32,
        blocked: &[Cell],
    ) -> Option<(Vec<(TileKind, i32)>, u8)> {
        let mut rotations: Vec<i32> = (0..6).collect();
        self.rng.shuffle(&mut rotations);
        let spec = self.cat.get(kind)?;
        let (rotation, hole) = rotations.iter().find_map(|r| {
            match spec.next(Port::Side(local_side(entry, *r)), 0).first()?.to {
                Port::Middle => Some((*r, None)),
                Port::Hole(s) => Some((*r, Some(world_side(s, *r)))),
                _ => None,
            }
        })?;
        let arrive = |r: i32| hole.map_or(Port::Middle, |h| Port::Hole(local_side(h, r)));
        let mut pieces = vec![(kind.clone(), rotation)];
        let more = TileKind::KstMultiCatchDrop;
        let room = height - self.surface_at(cell, height);
        if room >= 2 * KST_HEIGHT
            && self.rng.below(3) == 0
            && self.has_spare(&more, &pieces)
            && let Some(r) = (0..6).find(|r| {
                let port = arrive(*r);
                self.cat
                    .get(&more)
                    .is_some_and(|s| s.next(port, 0).iter().any(|t| t.to == port))
            })
        {
            pieces.push((more, r));
        }
        let low = height - KST_HEIGHT * pieces.len() as i32;
        let mut catchers = COLUMN_CATCHERS.to_vec();
        catchers.retain(|k| self.has_spare(k, &pieces));
        self.rng.shuffle(&mut catchers);
        catchers.sort_by_key(|k| !self.required.contains(k));
        self.rng.shuffle(&mut rotations);
        let (catcher, turned, side) = catchers.iter().find_map(|k| {
            let spec = self.cat.get(k)?;
            rotations.iter().find_map(|r| {
                let Port::Side(out) = spec.next(arrive(*r), 0).first()?.to else {
                    return None;
                };
                let side = world_side(out, *r);
                let next = neighbour(cell, side);
                (side != entry && !blocked.contains(&next) && self.free_at(next, low))
                    .then(|| (k.clone(), *r, side))
            })
        })?;
        pieces.push((catcher, turned));
        Some((pieces, side))
    }

    /// Places a SkyTrax drop at `cell` on a catcher the marble falls into.
    fn place_fall(
        &mut self,
        cell: Cell,
        kind: &TileKind,
        entry: u8,
        height: i32,
    ) -> Option<Vec<Open>> {
        let (pieces, side) = self.fall_pieces(cell, kind, entry, height, &[])?;
        self.entered_tile = self.place_column(cell, height, &pieces)?;
        Some(vec![self.leaving(self.tiles.len() - 1, side, 0)])
    }

    /// The open end of a marble leaving tile `tile` through world side `side`
    /// after a drop.
    fn leaving(&self, tile: usize, side: u8, depth: u32) -> Open {
        let t = &self.tiles[tile];
        Open {
            tile,
            cell: t.cell,
            side,
            height: t.height,
            level_run: 1,
            depth,
            adjacent_only: false,
        }
    }

    /// Whether the marble falls onto `tile` out of the SkyTrax piece above
    /// it, as opposed to rolling in from the side or down a slide.
    fn falls_onto(&self, tile: usize) -> bool {
        self.tiles
            .iter()
            .position(|t| t.support == Support::Piece(tile))
            .is_some_and(|above| {
                !self
                    .rails
                    .iter()
                    .any(|r| r.from_tile == above && r.to_tile == tile)
            })
    }

    /// Leads the marble leaving `open`'s SkyTrax piece down `slide` into a
    /// SkyTrax piece of `kind`: under the piece it leaves for a slide around
    /// the column, in the cell beside it for a Bernoulli rail. A marble that
    /// just fell is too fast for a slide. On `None` the builder may be left
    /// changed.
    pub(crate) fn put_slide(
        &mut self,
        open: &Open,
        slide: &Slide,
        kind: &TileKind,
    ) -> Option<Vec<Open>> {
        let from = self.tiles[open.tile].clone();
        if !is_skytrax(&from.kind)
            || !is_skytrax(kind)
            || open.adjacent_only
            || self.falls_onto(open.tile)
        {
            return None;
        }
        let (cell, entry) = slide.end(open.cell, open.side);
        let height = open.height - KST_HEIGHT;
        let swept = swept(&slide.kind, open.cell, open.side, entry);
        let clear = |c: &Cell| {
            !self.taken.contains(c)
                && !self.taken_under.contains(c)
                && self.layer_cells.get(c).is_none_or(|(_, s)| height >= *s)
        };
        if !swept.iter().all(clear) || !self.take(&slide.element(), 1) {
            return None;
        }
        let under = cell == open.cell;
        if under {
            let surface = self.surface_at(cell, open.height);
            if height < surface || matches!(from.support, Support::Piece(_)) {
                return None;
            }
            self.give_support_back(open.height - surface, from.support);
        } else if !self.free_at(cell, height) {
            return None;
        }
        let (pieces, sides) = if COLUMN_TILES.contains(kind) {
            let (pieces, side) = self.fall_pieces(cell, kind, entry, height, &swept)?;
            (pieces, vec![side])
        } else {
            let mut rotations: Vec<i32> = (0..6).collect();
            self.rng.shuffle(&mut rotations);
            let spec = self.cat.get(kind)?;
            let (rotation, side) = rotations.into_iter().find_map(|r| {
                match spec.next(Port::Side(local_side(entry, r)), 0).first()?.to {
                    Port::Side(out) => Some((r, world_side(out, r))),
                    _ => None,
                }
                .filter(|(_, side)| !swept.contains(&neighbour(cell, *side)))
            })?;
            (vec![(kind.clone(), rotation)], vec![side])
        };
        let first = self.place_column(cell, height, &pieces)?;
        if under {
            self.tiles[open.tile].support = Support::Piece(first);
        }
        self.taken.extend(swept);
        self.rails.push(PlannedRail {
            from: (open.cell, open.side),
            to: (cell, entry),
            from_tile: open.tile,
            to_tile: first,
            kind: slide.kind.clone(),
            length: format!("{:?}", slide.kind),
        });
        let last = self.tiles.len() - 1;
        Some(
            sides
                .into_iter()
                .map(|side| self.leaving(last, side, open.depth + 1))
                .collect(),
        )
    }

    /// Whether the tile `open` leaves stands on the clear layer of its cell.
    fn on_top(&self, open: &Open) -> bool {
        self.layer_cells
            .get(&open.cell)
            .is_some_and(|(_, s)| open.height >= *s)
    }

    /// Whether a rail from `open` may cross `between` with [`Builder::under`]
    /// on: over a clear layer only between tiles on that same layer, under
    /// one only low enough below it, away from its pillars and where nothing
    /// stands on the layer above.
    fn rail_fits(&self, open: &Open, between: &[Cell]) -> bool {
        let top = self
            .on_top(open)
            .then(|| self.layer_of(open.cell))
            .flatten();
        between.iter().all(|c| {
            if !self.board.contains_key(c) || self.taken.contains(c) {
                return false;
            }
            match (self.layer_of(*c), top) {
                (None, _) => true,
                (Some(l), Some(t)) => l == t,
                (Some(_), None) => {
                    !self.pillar_cells.contains(c)
                        && !self.taken_under.contains(c)
                        && open.height >= self.under_floor(*c)
                        && self
                            .layer_cells
                            .get(c)
                            .is_some_and(|(_, s)| open.height + UNDER_GAP < *s)
                }
            }
        })
    }

    /// Whether the stock has a straight rail `length` pieces long left.
    pub(crate) fn has_rail(&self, length: usize) -> bool {
        let rail = rail_element(RAIL_LENGTHS[length - 1]);
        self.stock.get(&rail).is_some_and(|n| *n > 0)
    }

    /// Where an extension `length` rail pieces long (0: the direct
    /// neighbour) dropping `drop` small stackers from `open` leads, or `None`
    /// when the cells are not free or no rail fits.
    pub(crate) fn reach(&self, open: &Open, length: usize, drop: i32) -> Option<Reach> {
        let steps = length as i32 + 1;
        let (dx, dy) = SIDE_OFFSETS[open.side as usize];
        let target = (open.cell.0 + dx * steps, open.cell.1 + dy * steps);
        let between: Vec<Cell> = (1..steps)
            .map(|i| (open.cell.0 + dx * i, open.cell.1 + dy * i))
            .collect();
        if !self.free_at(target, open.height - drop) || !self.rail_fits(open, &between) {
            return None;
        }
        let below = between
            .iter()
            .copied()
            .filter(|c| self.layer_cells.contains_key(c) && !self.on_top(open))
            .collect();
        let rail = if length == 0 {
            None
        } else {
            let fits = StraightRailLength::for_level_exits(steps, drop as f32 * 0.36);
            let wanted = RAIL_LENGTHS[length - 1];
            if fits != Some(wanted) {
                return None;
            }
            Some(wanted)
        };
        Some(Reach {
            target,
            between,
            below,
            rail,
            height: open.height - drop,
            entry: (open.side + 3) % 6,
            drop,
        })
    }

    /// Puts `kind` where `reach` leads from `open`, with its rail, and
    /// returns the open ends it leaves.
    pub(crate) fn put_on(
        &mut self,
        open: &Open,
        reach: &Reach,
        kind: &TileKind,
    ) -> Result<Vec<Open>, Refusal> {
        let Reach {
            target,
            between,
            below,
            rail,
            height,
            entry,
            drop,
        } = reach;
        let (target, rail, height, entry, drop) = (*target, *rail, *height, *entry, *drop);
        // A start lets a marble out of a gate only towards a piece with an
        // exit there; a trampoline or splash catches it from above instead.
        if matches!(
            kind,
            TileKind::Trampolin0 | TileKind::Trampolin1 | TileKind::Trampolin2 | TileKind::Splash
        ) && self
            .cat
            .get(&self.tiles[open.tile].kind)
            .is_some_and(|s| s.is_start())
        {
            return Err(Refusal::Piece);
        }
        if let Some(rail) = rail
            && !self.take(&rail_element(rail), 1)
        {
            return Err(Refusal::NoRail);
        }
        self.ledges += u32::from(rail.is_none() && drop > 0);
        let level_run = open.level_run + 1 + u32::from(rail.is_some());
        let rail_back = |b: &mut Self| {
            if let Some(rail) = rail {
                b.give_back(&rail_element(rail), 1);
            }
        };
        let lay_rail = |b: &mut Self, to_tile: usize| {
            if let Some(rail) = rail {
                for c in between {
                    if below.contains(c) {
                        b.taken_under.insert(*c);
                        b.rail_under.insert(*c);
                    } else {
                        b.taken.insert(*c);
                    }
                }
                b.rails.push(PlannedRail {
                    from: (open.cell, open.side),
                    to: (target, entry),
                    from_tile: open.tile,
                    to_tile,
                    kind: RailKind::Straight,
                    length: format!("{rail:?}"),
                });
            }
        };
        if ACTION_TILES.contains(kind)
            || EXTRA_ACTION_TILES.contains(kind)
            || COLUMN_TILES.contains(kind)
        {
            let placed = if *kind == TileKind::Splash && (rail.is_some() || drop != 0) {
                None
            } else {
                self.place_action(target, kind, entry, height, open.height, rail.is_some())
            };
            return match placed {
                Some(mut opens) => {
                    for o in &mut opens {
                        o.level_run = if o.height == open.height {
                            level_run
                        } else {
                            1
                        };
                        o.depth = open.depth + 1;
                    }
                    let to = self.entered_tile;
                    lay_rail(self, to);
                    Ok(opens)
                }
                None => {
                    rail_back(self);
                    Err(Refusal::Piece)
                }
            };
        }
        match self.place(target, kind, entry, height) {
            Some(sides) => {
                let tile = self.tiles.len() - 1;
                lay_rail(self, tile);
                Ok(sides
                    .into_iter()
                    .map(|side| Open {
                        tile,
                        cell: target,
                        side,
                        height,
                        level_run: if drop == 0 { level_run } else { 1 },
                        depth: open.depth + 1,
                        adjacent_only: false,
                    })
                    .collect())
            }
            None => {
                rail_back(self);
                Err(Refusal::Piece)
            }
        }
    }
}

/// Straight rails by the pieces of [`Builder::reach`], shortest first.
const RAIL_LENGTHS: [StraightRailLength; 3] = [
    StraightRailLength::Short,
    StraightRailLength::Medium,
    StraightRailLength::Long,
];

fn rail_element(length: StraightRailLength) -> Element {
    match length {
        StraightRailLength::Short => Element::StraightSmall,
        StraightRailLength::Medium => Element::StraightMedium,
        StraightRailLength::Long => Element::StraightLarge,
    }
}

/// A builder over `stock` with its base plates laid out, nothing placed yet,
/// or `None` without plates.
pub(crate) fn new_builder<'a>(
    cat: &'a Catalogue,
    stock: &HashMap<Element, i32>,
    required: &[TileKind],
    seed: u64,
    positions: &[Cell],
) -> Option<Builder<'a>> {
    let mut b = Builder {
        cat,
        rng: Rng::new(seed),
        stock: stock.clone(),
        used: HashMap::new(),
        board: Rc::default(),
        taken: HashSet::new(),
        tiles: Vec::new(),
        rails: Vec::new(),
        plates: Vec::new(),
        layers: Vec::new(),
        layer_cells: HashMap::new(),
        required: required.to_vec(),
        entered_tile: 0,
        want_exit: None,
        ledges: 0,
        taken_under: HashSet::new(),
        rail_under: HashSet::new(),
        pillar_cells: HashSet::new(),
        lower_cells: HashMap::new(),
    };
    let plates = stock
        .get(&Element::BaseLayer)
        .copied()
        .unwrap_or(0)
        .clamp(0, positions.len() as i32);
    let mut board = HashMap::new();
    for (p, pos) in positions.iter().take(plates as usize).enumerate() {
        if !b.take(&Element::BaseLayer, 1) {
            break;
        }
        b.plates.push(*pos);
        for (slot, offset) in PLATE_SLOTS.iter().enumerate() {
            board.insert((pos.0 + offset.0, pos.1 + offset.1), (p, slot));
        }
    }
    if b.plates.is_empty() {
        return None;
    }
    for (p, pos) in b.plates.clone().iter().enumerate() {
        if b.plates.contains(&(pos.0, pos.1 + 5)) {
            for (i, offset) in HALF_SLOTS.iter().enumerate() {
                board.insert(
                    (pos.0 + offset.0, pos.1 + offset.1),
                    (p, PLATE_SLOTS.len() + i),
                );
            }
        }
    }
    b.board = Rc::new(board);
    Some(b)
}

/// The builder's layout as a plan, scored.
pub(crate) fn into_plan(b: Builder) -> Plan {
    let start_height = b.tiles.first().map_or(0, |t| t.height);
    let kinds: HashSet<_> = b.tiles.iter().map(|t| format!("{:?}", t.kind)).collect();
    let switches = b
        .tiles
        .iter()
        .filter(|t| {
            matches!(
                t.kind,
                TileKind::SwitchLeft | TileKind::SwitchRight | TileKind::SwitchTunnel
            )
        })
        .count();
    let actions = b
        .tiles
        .iter()
        .filter(|t| ACTION_TILES.contains(&t.kind))
        .count();
    let score = b.tiles.len() as i32
        + 2 * kinds.len() as i32
        + 4 * actions as i32
        + b.rails.len() as i32
        + 3 * switches as i32
        + start_height / 2;
    Plan {
        missing_required: b.required,
        plates: b.plates,
        layers: b.layers,
        tiles: b.tiles,
        rails: b.rails,
        elements: b.used.into_iter().filter(|(_, n)| *n > 0).collect(),
        score,
    }
}

/// Retainer id of tile `i`, which only SkyTrax pieces have.
fn skytrax_id(kind: &TileKind, i: usize) -> Option<i32> {
    is_skytrax(kind).then_some(FIRST_SKYTRAX_ID + i as i32)
}

/// Retainer id of the `n`th pillar from the bottom under tile `i`.
fn pillar_id(i: usize, n: i32) -> i32 {
    FIRST_PILLAR_ID + i as i32 * PILLAR_IDS + n
}

/// Rotation of a double balcony on a tower in `cell` whose free side lies over
/// `beside`. Unturned it points along world side 0.
fn balcony_rotation(cell: Cell, beside: Cell) -> i32 {
    (0..6)
        .find(|r| neighbour(cell, world_side(0, *r)) == beside)
        .expect("a balcony reaches the next cell")
}

/// Where a planned tile goes in the save format.
struct Holder {
    layer: HolderLayer,
    /// Slot on the plate or cell number on the clear layer.
    slot: usize,
    local: HexVector,
    /// Height tiles stand on there, in small stackers.
    surface: i32,
}

enum HolderLayer {
    /// Index into the plan's plates.
    Plate(usize),
    /// Index into the plan's clear layers.
    Clear(usize),
}

/// The plan as a SkyTrax course the app can store.
pub(crate) fn to_course(plan: &Plan, cat: &Catalogue) -> (SaveDataHeader, skytrax::Course) {
    let plate_of = |cell: Cell| -> (usize, usize, HexVector) {
        for (p, pos) in plan.plates.iter().enumerate() {
            let local = (cell.0 - pos.0, cell.1 - pos.1);
            if let Some(slot) = PLATE_SLOTS.iter().position(|s| *s == local) {
                return (p, slot, HexVector::new(local.0, local.1));
            }
            if let Some(i) = HALF_SLOTS.iter().position(|s| *s == local)
                && plan.plates.contains(&(pos.0, pos.1 + 5))
            {
                return (p, PLATE_SLOTS.len() + i, HexVector::new(local.0, local.1));
            }
        }
        panic!("tile outside every plate");
    };
    let mut cells: Vec<Vec<CellConstructionData>> =
        (0..plan.plates.len()).map(|_| Vec::new()).collect();
    let mut layer_cells: Vec<Vec<CellConstructionData>> =
        (0..plan.layers.len()).map(|_| Vec::new()).collect();
    // A tile on a clear layer sits at its local cell around the centre, with
    // the layer's cell number; a tile on a plate at its plate slot.
    let holder_of = |tile: &PlannedTile| -> Holder {
        match tile.layer {
            Some(l) => {
                let layer = &plan.layers[l];
                let local = (tile.cell.0 - layer.center.0, tile.cell.1 - layer.center.1);
                let slot = LARGE_LAYER_CELLS
                    .iter()
                    .position(|c| *c == local)
                    .expect("tile inside its layer");
                Holder {
                    layer: HolderLayer::Clear(l),
                    slot,
                    local: HexVector::new(local.0, local.1),
                    surface: layer.height + 1,
                }
            }
            None => {
                let (p, slot, local) = plate_of(tile.cell);
                Holder {
                    layer: HolderLayer::Plate(p),
                    slot,
                    local,
                    surface: 0,
                }
            }
        }
    };
    let node = |kind: &TileKind, height: i32, rotation: i32, retainer_id: Option<i32>| {
        TileTowerConstructionData {
            kind: kind.clone(),
            height_in_small_stacker: height,
            hex_rotation: rotation,
            retainer_id,
            power_signal_mode: None,
            light_stone_color_mode: None,
        }
    };
    // The tile standing on each SkyTrax piece.
    let above: HashMap<usize, usize> = plan
        .tiles
        .iter()
        .enumerate()
        .filter_map(|(i, t)| match t.support {
            Support::Piece(below) => Some((below, i)),
            _ => None,
        })
        .collect();
    let within = |index: usize, construction_data, child: Option<TileTowerTreeNodeData>| {
        TileTowerTreeNodeData {
            index: index as i32,
            construction_data,
            children: child.into_iter().collect(),
        }
    };
    for (i, tile) in plan.tiles.iter().enumerate() {
        if matches!(tile.support, Support::Piece(_) | Support::Beside(_)) {
            continue;
        }
        let Holder {
            layer,
            slot,
            local,
            surface,
        } = holder_of(tile);
        let stack = tile.height - surface;
        // Tiles standing on this one hang under it in its top cell (child
        // index 0), as it does under a tower or pillar.
        let mut column = vec![i];
        while let Some(&next) = above.get(&column[column.len() - 1]) {
            column.push(next);
        }
        let mut held = None;
        for &t in column[1..].iter().rev() {
            let upper = &plan.tiles[t];
            held = Some(within(
                0,
                node(&upper.kind, 0, upper.rotation, skytrax_id(&upper.kind, t)),
                held,
            ));
        }
        let own = |index, stack, held| {
            within(
                index,
                node(&tile.kind, stack, tile.rotation, skytrax_id(&tile.kind, i)),
                held,
            )
        };
        let tree_node_data = match tile.support {
            Support::Tower { closed } => within(
                slot,
                node(&tower_kind(closed), 0, 0, Some(FIRST_TOWER_ID + i as i32)),
                Some(own(0, stack - TOWER_HEIGHT, held)),
            ),
            Support::Balcony { closed } => {
                let beside = plan
                    .tiles
                    .iter()
                    .enumerate()
                    .find(|(_, t)| t.support == Support::Beside(i));
                let rotation = beside.map_or(0, |(_, t)| balcony_rotation(tile.cell, t.cell));
                let mut balcony = within(
                    0,
                    node(
                        &TileKind::DoubleBalcony,
                        0,
                        rotation,
                        Some(FIRST_BALCONY_ID + i as i32),
                    ),
                    Some(own(0, stack - BALCONY_HEIGHT, held)),
                );
                balcony.children.extend(beside.map(|(_, t)| {
                    let stack = t.height - surface - BALCONY_HEIGHT;
                    within(1, node(&t.kind, stack, t.rotation, None), None)
                }));
                within(
                    slot,
                    node(&tower_kind(closed), 0, 0, Some(FIRST_TOWER_ID + i as i32)),
                    Some(balcony),
                )
            }
            Support::Pillar { tall, low } => {
                let mut top = own(0, 0, held);
                for n in (0..tall + low).rev() {
                    let kind = if n < tall {
                        TileKind::KstHs20
                    } else {
                        TileKind::KstHs5
                    };
                    let index = if n == 0 { slot } else { 0 };
                    top = within(index, node(&kind, 0, 0, Some(pillar_id(i, n))), Some(top));
                }
                top
            }
            Support::Stackers | Support::Piece(_) | Support::Beside(_) => own(slot, stack, held),
        };
        let cell = CellConstructionData {
            local_hex_position: local,
            tree_node_data,
        };
        match layer {
            HolderLayer::Clear(l) => layer_cells[l].push(cell),
            HolderLayer::Plate(p) => cells[p].push(cell),
        }
    }
    let mut layers: Vec<skytrax::Layer> = plan
        .plates
        .iter()
        .zip(cells)
        .enumerate()
        .map(|(p, (pos, mut cells))| {
            cells.sort_by_key(|c| c.tree_node_data.index);
            skytrax::Layer {
                layer_id: FIRST_PLATE_ID + p as i32,
                layer_kind: LayerKind::BaseLayerPiece,
                position: HexVector::new(pos.0, pos.1),
                small_stacker_height: 0,
                cells,
            }
        })
        .collect();
    let mut pillars = Vec::new();
    for (l, (layer, mut cells)) in plan.layers.iter().zip(layer_cells).enumerate() {
        cells.sort_by_key(|c| c.tree_node_data.index);
        let layer_id = FIRST_CLEAR_LAYER_ID + l as i32;
        // A clear layer stores its lower edge, where its pillars end.
        layers.push(skytrax::Layer {
            layer_id,
            layer_kind: LayerKind::LargeLayer,
            position: HexVector::new(layer.center.0, layer.center.1),
            small_stacker_height: layer.height,
            cells,
        });
        for (cell, on) in layer.pillars.iter().zip(&layer.pillar_on) {
            let (lower_layer_id, local) = match on {
                Some(lower) => {
                    let below = &plan.layers[*lower];
                    (
                        FIRST_CLEAR_LAYER_ID + *lower as i32,
                        HexVector::new(cell.0 - below.center.0, cell.1 - below.center.1),
                    )
                }
                None => {
                    let (p, _, local) = plate_of(*cell);
                    (FIRST_PLATE_ID + p as i32, local)
                }
            };
            pillars.push(PillarConstructionData {
                lower_layer_id,
                lower_cell_local_position: local,
                upper_layer_id: layer_id,
                upper_cell_local_position: HexVector::new(
                    cell.0 - layer.center.0,
                    cell.1 - layer.center.1,
                ),
            });
        }
    }
    let exit = |i: usize, side: u8| {
        let tile = &plan.tiles[i];
        let Holder { layer, local, .. } = holder_of(tile);
        let holder_id = match layer {
            HolderLayer::Clear(l) => FIRST_CLEAR_LAYER_ID + l as i32,
            HolderLayer::Plate(p) => FIRST_PLATE_ID + p as i32,
        };
        let height = cat
            .get(&tile.kind)
            .and_then(|s| s.exit(local_side(side, tile.rotation)).map(|e| e.height))
            .unwrap_or(0.27);
        // A rail end on a tile that stands on a tower, a pillar or a SkyTrax
        // piece refers to that one, at its own cell.
        let held_by = |id| (id, HexVector::new(0, 0));
        let (retainer_id, local) = match tile.support {
            Support::Tower { .. } => held_by(FIRST_TOWER_ID + i as i32),
            Support::Pillar { tall, low } => held_by(pillar_id(i, tall + low - 1)),
            Support::Piece(below) => held_by(FIRST_SKYTRAX_ID + below as i32),
            Support::Balcony { .. } => held_by(FIRST_BALCONY_ID + i as i32),
            Support::Beside(on) => {
                let cell = plan.tiles[on].cell;
                (
                    FIRST_BALCONY_ID + on as i32,
                    HexVector::new(tile.cell.0 - cell.0, tile.cell.1 - cell.1),
                )
            }
            Support::Stackers => (holder_id, local),
        };
        RailConstructionExitIdentifier {
            retainer_id,
            cell_local_hex_pos: local,
            side_hex_rot: i32::from(side),
            exit_local_pos_y: Some(height),
        }
    };
    let rails = plan
        .rails
        .iter()
        .map(|r| RailConstructionData {
            exit_1_identifier: exit(r.from_tile, r.from.1),
            exit_2_identifier: exit(r.to_tile, r.to.1),
            rail_kind: r.kind.clone(),
            materialized: None,
        })
        .collect();
    let header = SaveDataHeader {
        guid: 0,
        version: CourseSaveDataVersion::SkyTrax,
    };
    let course = skytrax::Course {
        meta_data: CourseMetaData {
            creation_timestamp: 0,
            title: String::new(),
            order_number: 0,
            course_kind: CourseKind::None,
            objective_kind: ObjectiveKind::None,
            difficulty: 0,
            completed: false,
        },
        generation: CourseElementGeneration::SkyTrax,
        layers,
        rails,
        pillars,
        walls: Vec::new(),
        connectors: Vec::new(),
    };
    (header, course)
}
