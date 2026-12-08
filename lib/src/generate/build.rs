//! Lays out new courses from an inventory: a starter high up, then tiles and
//! straight rails that keep descending until every marble path ends in a
//! finish. Each candidate is checked with the flow model before it counts.

use std::collections::{HashMap, HashSet};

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
use crate::generate::flow::{Cell, local_side, world_side};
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
const PLATE_SLOTS: [Cell; 27] = [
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

pub(crate) const FINISH_TILES: [TileKind; 2] = [TileKind::GoalBasin, TileKind::GoalRail];

pub(crate) const START_TILES: [TileKind; 2] = [TileKind::Starter, TileKind::DomeStarter];

/// Action pieces the builder places with their own rules: the cascade lifts
/// the marble, the cannon shoots a waiting marble on, the splash releases
/// three marbles. See [`Builder::place_action`].
pub(crate) const ACTION_TILES: [TileKind; 4] = [
    TileKind::Cascade,
    TileKind::Cannon,
    TileKind::Splash,
    TileKind::Drop,
];

/// Pieces only generator v6 lays between start and finish, besides
/// [`PATH_TILES`]: pieces a marble rolls through with both ends at groove
/// height. A jumper entered at local 3 launches the first marble up to 2.8
/// into the next piece, which the flow check accepts or refuses.
pub(crate) const V6_PATH_TILES: [TileKind; 10] = [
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
];

/// Finishes generator v6 may close an open end with. The finish arena takes
/// the marble through local side 3.
pub(crate) const V6_FINISH_TILES: [TileKind; 3] = [
    TileKind::GoalBasin,
    TileKind::GoalRail,
    TileKind::FinishArena,
];

/// Starts generator v6 may use, besides [`START_TILES`]. A spinner lets one
/// marble out of every gate with something attached, like a starter.
pub(crate) const V6_START_TILES: [TileKind; 3] =
    [TileKind::Starter, TileKind::DomeStarter, TileKind::Spinner];

/// Action pieces only generator v6 places, besides [`ACTION_TILES`]: the
/// lever and the elevator lift the marble, the funnel (`Spiral`) drops it
/// through a clear layer into a catch like a drop, the volcano lets three
/// marbles out, the transfer hands the marble on a little lower, and the
/// screws, the tip tube and the queue take it in above groove height.
pub(crate) const V6_ACTION_TILES: [TileKind; 32] = [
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
    TileKind::TipTube,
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

/// Whether the builder knows where to put `kind`, so it can be required.
pub fn can_place(kind: &TileKind) -> bool {
    PATH_TILES.contains(kind)
        || FINISH_TILES.contains(kind)
        || START_TILES.contains(kind)
        || ACTION_TILES.contains(kind)
}

/// Whether generator v6 knows where to put `kind`, so it can be required.
pub fn can_place_v6(kind: &TileKind) -> bool {
    can_place(kind)
        || V6_PATH_TILES.contains(kind)
        || V6_ACTION_TILES.contains(kind)
        || V6_START_TILES.contains(kind)
        || V6_FINISH_TILES.contains(kind)
        || *kind == TileKind::Catch
}

/// Every kind generator v6 can place, so callers can offer them as required.
pub fn placeable_kinds_v6() -> Vec<TileKind> {
    let mut kinds = placeable_kinds();
    kinds.extend(V6_PATH_TILES.iter().chain(V6_ACTION_TILES.iter()).cloned());
    kinds.extend(
        V6_FINISH_TILES
            .iter()
            .filter(|k| !FINISH_TILES.contains(k))
            .cloned(),
    );
    // A catch goes in under a drop, a funnel, after a catapult's throw or a
    // trampoline's bounce.
    if !kinds.contains(&TileKind::Catch) {
        kinds.push(TileKind::Catch);
    }
    kinds.extend(
        V6_START_TILES
            .iter()
            .filter(|k| !START_TILES.contains(k))
            .cloned(),
    );
    kinds
}

/// Every kind the builder can place, so callers can offer them as required.
pub fn placeable_kinds() -> Vec<TileKind> {
    PATH_TILES
        .iter()
        .chain(ACTION_TILES.iter())
        .chain(FINISH_TILES.iter())
        .chain(START_TILES.iter())
        .cloned()
        .collect()
}

/// Highest stack the builder starts a course on, in small stackers.
const MAX_START_HEIGHT: i32 = 24;

/// Tiles in a row at the same height before the builder forces a drop, so the
/// marble keeps some speed.
const MAX_LEVEL_RUN: u32 = 2;

#[derive(Clone, Debug, Serialize)]
pub struct PlannedTile {
    pub cell: Cell,
    pub kind: TileKind,
    pub rotation: i32,
    /// Height of the tile's underside above the plate, in small stackers,
    /// counting a tower under it as [`TOWER_HEIGHT`].
    pub height: i32,
    /// Stacker tower the tile stands on, with `height - TOWER_HEIGHT` small
    /// stackers between the tower and the tile.
    pub tower: Option<TileKind>,
    /// Clear layer (index into [`Plan::layers`]) the tile stands on instead
    /// of a plate; its height then counts from the plate as well.
    pub layer: Option<usize>,
}

/// A stacker tower is fourteen small stackers tall.
pub const TOWER_HEIGHT: i32 = 14;

/// Towers a tile can stand on, the closed one first since the open one lets
/// marbles drop through it.
const TOWERS: [TileKind; 2] = [TileKind::StackerTowerClosed, TileKind::StackerTowerOpened];

/// Retainer ids of towers in generated courses start here; ids below it
/// belong to plates and clear layers.
const FIRST_TOWER_ID: i32 = 1000;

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

/// Lowest and highest lower edge of a generated clear layer, in small
/// stackers.
const LAYER_HEIGHTS: (i32, i32) = (6, 12);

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
    pub level_run: u32,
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
    pub board: HashMap<Cell, (usize, usize)>,
    pub taken: HashSet<Cell>,
    pub tiles: Vec<PlannedTile>,
    pub rails: Vec<PlannedRail>,
    pub plates: Vec<Cell>,
    pub layers: Vec<PlannedLayer>,
    /// Cells covered by a clear layer: the layer and the height tiles stand
    /// on there. Nothing stands under a layer.
    pub layer_cells: HashMap<Cell, (usize, i32)>,
    pub target_tiles: usize,
    /// Required pieces not placed yet, one entry per piece.
    pub required: Vec<TileKind>,
    /// Tile a marble entered in the last action placement (the drop of a
    /// drop over a catch, otherwise the placed piece).
    pub entered_tile: usize,
    /// World side the next path tile placed must have among its exits.
    pub want_exit: Option<u8>,
    /// Lets tiles and rails go on the plates under clear layers, see
    /// [`Builder::under_slot`]. Off, the builder places exactly as it always
    /// has, which v5's reproducible courses depend on.
    pub under: bool,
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
}

impl Builder<'_> {
    /// Puts required kinds first, keeping the shuffled order otherwise.
    fn required_first(&self, pool: &mut [TileKind]) {
        pool.sort_by_key(|k| !self.required.contains(k));
    }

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

    /// A tower to put under a tile `height` small stackers up, when the stock
    /// has one and the tile is high enough to stand on it.
    pub(crate) fn tower_for(&self, height: i32) -> Option<TileKind> {
        if height < TOWER_HEIGHT {
            return None;
        }
        TOWERS
            .iter()
            .find(|t| {
                Element::elements_for_tilekind(t)
                    .iter()
                    .all(|e| self.stock.get(e).copied().unwrap_or(0) > 0)
            })
            .cloned()
    }

    /// Takes the elements for a tile `height` small stackers up, standing on
    /// `tower` if given and on stackers otherwise.
    pub(crate) fn take_tile(
        &mut self,
        kind: &TileKind,
        height: i32,
        tower: Option<&TileKind>,
    ) -> bool {
        let mut needed: Vec<(Element, i32)> = Element::elements_for_tilekind(kind)
            .into_iter()
            .map(|e| (e, 1))
            .collect();
        let stack = match tower {
            Some(t) => {
                needed.extend(
                    Element::elements_for_tilekind(t)
                        .into_iter()
                        .map(|e| (e, 1)),
                );
                height - TOWER_HEIGHT
            }
            None => height,
        };
        needed.push((Element::Stacker, stack / 2));
        needed.push((Element::StackerSmall, stack % 2));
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

    /// Height tiles in `cell` stand on: a clear layer's top or the plate.
    pub(crate) fn surface(&self, cell: Cell) -> i32 {
        self.layer_cells.get(&cell).map_or(0, |(_, s)| *s)
    }

    pub(crate) fn layer_of(&self, cell: Cell) -> Option<usize> {
        self.layer_cells.get(&cell).map(|(l, _)| *l)
    }

    /// Whether a tile `height` small stackers up in `cell` goes on the plate
    /// under the clear layer there: with [`Builder::under`] on, at least
    /// [`UNDER_GAP`] below the layer's lower edge and not on a pillar's cell.
    pub(crate) fn under_slot(&self, cell: Cell, height: i32) -> bool {
        self.under
            && self.board.contains_key(&cell)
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
        if !self.under {
            return self.free(cell);
        }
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
            || (self.under
                && self.board.contains_key(&cell)
                && self.layer_cells.contains_key(&cell)
                && !self.pillar_cells.contains(&cell)
                && !self.taken_under.contains(&cell))
    }

    /// Puts a large clear layer on three pillars over the plates, if the
    /// stock has one and it fits over free cells. Tiles in its cells stand on
    /// it from then on.
    pub(crate) fn add_layer(&mut self) {
        let stackers = self.stock.get(&Element::Stacker).copied().unwrap_or(0) * 2;
        let (low, high) = LAYER_HEIGHTS;
        let height = low + self.rng.below((high - low + 1) as usize) as i32;
        // Three pillars of `height` small stackers each, and some left for
        // the tiles.
        if stackers < 3 * height + 2 * TOWER_HEIGHT
            || self
                .stock
                .get(&Element::LargeClearLayer)
                .copied()
                .unwrap_or(0)
                < 1
        {
            return;
        }
        let mut centres: Vec<Cell> = self.board.keys().copied().collect();
        centres.sort_unstable();
        self.rng.shuffle(&mut centres);
        let pillars = LARGE_LAYER_PILLARS[self.rng.below(2)];
        let Some(center) = centres.into_iter().find(|c| {
            LARGE_LAYER_CELLS
                .iter()
                .all(|o| self.free((c.0 + o.0, c.1 + o.1)))
        }) else {
            return;
        };
        // Each pillar with an odd height needs one small stacker.
        let smalls = self.stock.get(&Element::StackerSmall).copied().unwrap_or(0);
        if smalls < 3 * (height % 2) {
            return;
        }
        // The stock was checked above, so all three takes succeed.
        let taken = self.take(&Element::LargeClearLayer, 1)
            && self.take(&Element::Stacker, 3 * (height / 2))
            && self.take(&Element::StackerSmall, 3 * (height % 2));
        debug_assert!(taken, "stock was checked above");
        let index = self.layers.len();
        for o in LARGE_LAYER_CELLS {
            self.layer_cells
                .insert((center.0 + o.0, center.1 + o.1), (index, height + 1));
        }
        self.layers.push(PlannedLayer {
            center,
            height,
            pillars: pillars
                .iter()
                .map(|o| (center.0 + o.0, center.1 + o.1))
                .collect(),
            pillar_on: vec![None; 3],
        });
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
        if self.under {
            self.pillar_cells.extend(pillars.iter().copied());
        }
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
    /// `max_units` small stackers. Needs [`Builder::under`].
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
        if !self.under || height < lower_top + UNDER_GAP + 2 {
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
        if self.under {
            self.pillar_cells = self.layers.iter().flat_map(|l| l.pillars.clone()).collect();
        }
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
            let tower = self.tower_for(stack);
            if !self.take_tile(kind, stack, tower.as_ref()) {
                return None;
            }
            let layer = self.layer_at(cell, height);
            self.occupy(cell, height);
            self.tiles.push(PlannedTile {
                cell,
                kind: kind.clone(),
                rotation,
                height,
                tower,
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
        if *kind == TileKind::Bridge {
            return self.place_bridge(cell, entry, height);
        }
        if matches!(kind, TileKind::Catapult | TileKind::ZiplineStart) {
            return self.place_pair(cell, kind, entry, height, from_height, through_rail);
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
                if through_rail || !self.under || self.layer_cells.contains_key(&cell) {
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
            | TileKind::TipTube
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
        let tower = self.tower_for(stack);
        if !self.take_tile(kind, stack, tower.as_ref()) {
            return None;
        }
        let layer = self.layer_at(cell, height);
        self.occupy(cell, height);
        self.tiles.push(PlannedTile {
            cell,
            kind: kind.clone(),
            rotation,
            height,
            tower,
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
                    adjacent_only,
                })
                .collect(),
        )
    }

    /// Places a piece that sends the marble on through the air together with
    /// the piece that takes it there: a catapult throws it onto a catch three
    /// cells on, as saved courses build it, and a zipline's weight runs four
    /// cells along the rope to the end piece, which lets its waiting marble
    /// out away from the start. The marble rolls in through local side 0
    /// from a piece at least one small stacker higher, so it enters with
    /// some speed.
    fn place_pair(
        &mut self,
        cell: Cell,
        kind: &TileKind,
        entry: u8,
        height: i32,
        from_height: i32,
        through_rail: bool,
    ) -> Option<Vec<Open>> {
        if through_rail || from_height <= height {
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
        let mut far = cell;
        for _ in 0..cells {
            far = crate::generate::flow::neighbour(far, away);
        }
        let mut heights: Vec<i32> = if *kind == TileKind::Catapult {
            vec![height - 2, height - 4, height, height - 6]
        } else {
            vec![height, height - 2, height - 4]
        };
        heights.retain(|h| *h >= self.surface_at(far, *h) && self.free_at(far, *h));
        let far_height = *heights.first()?;
        let mut rotations: Vec<i32> = (0..6).collect();
        self.rng.shuffle(&mut rotations);
        let far_rotation = if partner == TileKind::ZiplineEnd {
            rotations.into_iter().find(|r| world_side(0, *r) == away)?
        } else {
            rotations.into_iter().find(|r| {
                let out = world_side(0, *r);
                out != (away + 3) % 6 && self.free(crate::generate::flow::neighbour(far, out))
            })?
        };
        let stack = height - self.surface_at(cell, height);
        let far_stack = far_height - self.surface_at(far, far_height);
        if stack < 0 || far_stack < 0 {
            return None;
        }
        let tower = self.tower_for(stack);
        if !self.take_tile(kind, stack, tower.as_ref()) {
            return None;
        }
        let far_tower = self.tower_for(far_stack);
        if !self.take_tile(&partner, far_stack, far_tower.as_ref()) {
            return None;
        }
        for (c, k, r, h, t) in [
            (cell, kind.clone(), rotation, height, tower),
            (far, partner.clone(), far_rotation, far_height, far_tower),
        ] {
            let layer = self.layer_at(c, h);
            self.occupy(c, h);
            self.tiles.push(PlannedTile {
                cell: c,
                kind: k.clone(),
                rotation: r,
                height: h,
                tower: t,
                layer,
            });
            self.placed(&k);
        }
        let tile = self.tiles.len() - 1;
        self.entered_tile = tile - 1;
        Some(vec![Open {
            tile,
            cell: far,
            side: world_side(0, far_rotation),
            height: far_height,
            level_run: 0,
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
        let first = crate::generate::flow::neighbour(cell, out);
        let second = crate::generate::flow::neighbour(first, out);
        let far = crate::generate::flow::neighbour(second, out);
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
        let tower = self.tower_for(stack);
        if !self.take_tile(&kind, stack, tower.as_ref()) {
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
            tower,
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
                let c = crate::generate::flow::neighbour(last, on);
                let drop = self.rng.below(3) as i32;
                let h = last_height - drop;
                if !(self.free(c) && h >= self.surface_at(c, h) && self.free_at(c, h)) {
                    break;
                }
                mats.push((c, h));
            }
        }
        let (last, last_height) = *mats.last().expect("one mat");
        let next = crate::generate::flow::neighbour(last, on);
        let catch_height = [2, 0, 4]
            .into_iter()
            .map(|d| last_height - d)
            .find(|h| *h >= self.surface_at(next, *h) && self.free_at(next, *h))?;
        let mut rotations: Vec<i32> = (0..6).collect();
        self.rng.shuffle(&mut rotations);
        let catch_rotation = rotations.into_iter().find(|r| {
            let out = world_side(0, *r);
            out != (on + 3) % 6 && self.free(crate::generate::flow::neighbour(next, out))
        })?;
        let mut pieces = Vec::new();
        for (c, h) in &mats {
            let stack = h - self.surface_at(*c, *h);
            let tower = self.tower_for(stack);
            if !self.take_tile(&kind, stack, tower.as_ref()) {
                return None;
            }
            pieces.push((*c, kind.clone(), rotation, *h, tower));
        }
        let catch_stack = catch_height - self.surface_at(next, catch_height);
        let catch_tower = self.tower_for(catch_stack);
        if !self.take_tile(&TileKind::Catch, catch_stack, catch_tower.as_ref()) {
            return None;
        }
        pieces.push((
            next,
            TileKind::Catch,
            catch_rotation,
            catch_height,
            catch_tower,
        ));
        for (c, k, r, h, t) in pieces {
            let layer = self.layer_at(c, h);
            self.occupy(c, h);
            self.tiles.push(PlannedTile {
                cell: c,
                kind: k.clone(),
                rotation: r,
                height: h,
                tower: t,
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
        if catch_height < 0 || (self.under && self.taken_under.contains(&cell)) {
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
            side != entry
                && if self.under {
                    self.free_at(next, catch_height)
                } else {
                    self.free(next) && self.layer_of(next).is_none()
                }
        })?;
        if !self.take_tile(kind, 0, None) {
            return None;
        }
        if !self.take_tile(&TileKind::Catch, catch_height, None) {
            for e in Element::elements_for_tilekind(kind) {
                self.give_back(&e, 1);
            }
            return None;
        }
        self.taken.insert(cell);
        if self.under {
            self.taken_under.insert(cell);
        }
        self.tiles.push(PlannedTile {
            cell,
            kind: kind.clone(),
            rotation: drop_rotation,
            height,
            tower: None,
            layer: self.layer_of(cell),
        });
        self.entered_tile = self.tiles.len() - 1;
        self.tiles.push(PlannedTile {
            cell,
            kind: TileKind::Catch,
            rotation: catch_rotation,
            height: catch_height,
            tower: None,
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
            adjacent_only: false,
        }])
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
        let mut below = Vec::new();
        if self.under {
            if !self.free_at(target, open.height - drop) || !self.rail_fits(open, &between) {
                return None;
            }
            below = between
                .iter()
                .copied()
                .filter(|c| self.layer_cells.contains_key(c) && !self.on_top(open))
                .collect();
        } else {
            if !self.free(target)
                || between
                    .iter()
                    .any(|c| self.taken.contains(c) || !self.board.contains_key(c))
            {
                return None;
            }
            // A rail may only cross a clear layer between two tiles on it;
            // anything else would cut through the layer.
            let on_layer = |c: &Cell| self.layer_of(*c);
            if between.iter().any(|c| on_layer(c).is_some())
                && !(on_layer(&open.cell).is_some()
                    && between
                        .iter()
                        .chain([&target])
                        .all(|c| on_layer(c) == on_layer(&open.cell)))
            {
                return None;
            }
        }
        let rail = if length == 0 {
            None
        } else {
            let fits = StraightRailLength::for_level_exits(steps, drop as f32 * 0.36);
            let wanted = [
                StraightRailLength::Short,
                StraightRailLength::Medium,
                StraightRailLength::Long,
            ][length - 1];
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
                    length: format!("{rail:?}"),
                });
            }
        };
        if ACTION_TILES.contains(kind) || V6_ACTION_TILES.contains(kind) {
            let placed = if *kind == TileKind::Splash && (rail.is_some() || drop != 0) {
                None
            } else {
                self.place_action(target, kind, entry, height, open.height, rail.is_some())
            };
            return match placed {
                Some(opens) => {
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
                let level_run = if drop == 0 { open.level_run + 1 } else { 0 };
                Ok(sides
                    .into_iter()
                    .map(|side| Open {
                        tile,
                        cell: target,
                        side,
                        height,
                        level_run,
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

    fn try_extend(&mut self, open: &Open) -> Option<Vec<Open>> {
        // Required pieces keep the course going until they are placed, unless
        // only finishes are left to place.
        let only_finishes_left = self.required.iter().all(|k| FINISH_TILES.contains(k));
        let finishing =
            (self.tiles.len() >= self.target_tiles && only_finishes_left) || open.height <= 2;
        let mut options: Vec<(usize, i32)> = Vec::new();
        for drop in 0..=2.min(open.height) {
            if drop > 0 || open.level_run < MAX_LEVEL_RUN {
                options.push((0, drop));
            }
        }
        if !open.adjacent_only {
            for length in 1..=3 {
                for drop in 1..=open.height {
                    options.push((length, drop));
                }
            }
        }
        self.rng.shuffle(&mut options);
        options.sort_by_key(|(length, _)| if open.height > 6 { *length == 0 } else { false });
        // A splash only takes a marble from a direct neighbour, so a required
        // one gets the neighbour options first.
        if self.required.contains(&TileKind::Splash) && open.height >= SPLASH_DROP {
            options.sort_by_key(|(length, _)| *length != 0);
        }

        for (length, drop) in options {
            let Some(reach) = self.reach(open, length, drop) else {
                continue;
            };
            let mut pool = if finishing {
                self.available(&FINISH_TILES)
            } else {
                let mut pool = self.available(&PATH_TILES);
                // Action pieces join the pool now and then, so courses stay
                // mostly track with an occasional mechanism.
                if self.rng.below(3) == 0 || ACTION_TILES.iter().any(|k| self.required.contains(k))
                {
                    pool.extend(self.available(&ACTION_TILES));
                }
                pool
            };
            self.rng.shuffle(&mut pool);
            self.required_first(&mut pool);
            for kind in pool {
                match self.put_on(open, &reach, &kind) {
                    Ok(opens) => return Some(opens),
                    Err(Refusal::NoRail) => break,
                    Err(Refusal::Piece) => {}
                }
            }
        }
        None
    }
}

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
    target_tiles: usize,
    positions: &[Cell],
) -> Option<Builder<'a>> {
    let mut b = Builder {
        cat,
        rng: Rng::new(seed),
        stock: stock.clone(),
        used: HashMap::new(),
        board: HashMap::new(),
        taken: HashSet::new(),
        tiles: Vec::new(),
        rails: Vec::new(),
        plates: Vec::new(),
        layers: Vec::new(),
        layer_cells: HashMap::new(),
        target_tiles,
        required: required.to_vec(),
        entered_tile: 0,
        want_exit: None,
        under: false,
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
    for (p, pos) in positions.iter().take(plates as usize).enumerate() {
        if !b.take(&Element::BaseLayer, 1) {
            break;
        }
        b.plates.push(*pos);
        for (slot, offset) in PLATE_SLOTS.iter().enumerate() {
            b.board
                .insert((pos.0 + offset.0, pos.1 + offset.1), (p, slot));
        }
    }
    if b.plates.is_empty() {
        return None;
    }
    for (p, pos) in b.plates.clone().iter().enumerate() {
        if b.plates.contains(&(pos.0, pos.1 + 5)) {
            for (i, offset) in HALF_SLOTS.iter().enumerate() {
                b.board.insert(
                    (pos.0 + offset.0, pos.1 + offset.1),
                    (p, PLATE_SLOTS.len() + i),
                );
            }
        }
    }
    Some(b)
}

/// Builds one course from `stock`, trying to place every kind in `required`
/// (one entry per piece), or `None` if this attempt ran into a dead end.
pub(crate) fn build_one(
    cat: &Catalogue,
    stock: &HashMap<Element, i32>,
    required: &[TileKind],
    seed: u64,
    target_tiles: usize,
) -> Option<Plan> {
    let mut b = new_builder(cat, stock, required, seed, target_tiles, &PLATE_POSITIONS)?;
    // Every other course with a clear layer in stock gets one, and starts on
    // it.
    if b.rng.below(2) == 0 {
        b.add_layer();
    }
    let stackers = b.stock.get(&Element::Stacker).copied().unwrap_or(0) * 2;
    // A tower lets the start sit higher than the stackers alone allow.
    let tower_bonus = if b.tower_for(TOWER_HEIGHT).is_some() {
        TOWER_HEIGHT
    } else {
        0
    };
    let start_height = (6 + b.rng.below((MAX_START_HEIGHT + tower_bonus) as usize - 5) as i32)
        .min(stackers / 2 + tower_bonus);
    // Sorted, so the same seed picks the same cell whatever the map's order.
    let mut cells: Vec<Cell> = match b.layers.first() {
        Some(_) => b.layer_cells.keys().copied().collect(),
        None => b.board.keys().copied().collect(),
    };
    cells.sort_unstable();
    let start_cell = cells[b.rng.below(cells.len())];
    // On a layer the start stands on it; the layer already gives the
    // height, so only a short stack goes on top.
    let start_height = if b.layers.is_empty() {
        start_height
    } else {
        b.surface(start_cell) + b.rng.below(7) as i32
    };
    let mut starters = b.available(&START_TILES);
    let pick = b
        .rng
        .below(starters.len())
        .min(starters.len().saturating_sub(1));
    starters.rotate_left(pick);
    b.required_first(&mut starters);
    let starter = starters.first()?.clone();
    let spec = cat.get(&starter)?;
    let start = spec.next(Port::Outside, 0);
    let Port::Side(local_out) = start[b.rng.below(start.len())].to else {
        return None;
    };
    let rotation = b.rng.below(6) as i32;
    let start_stack = start_height - b.surface(start_cell);
    let tower = b.tower_for(start_stack);
    if !b.take_tile(&starter, start_stack, tower.as_ref()) {
        return None;
    }
    b.taken.insert(start_cell);
    b.placed(&starter);
    b.tiles.push(PlannedTile {
        cell: start_cell,
        kind: starter,
        rotation,
        height: start_height,
        tower,
        layer: b.layer_of(start_cell),
    });

    let mut open = vec![Open {
        tile: 0,
        cell: start_cell,
        side: world_side(local_out, rotation),
        height: start_height,
        level_run: 0,
        adjacent_only: false,
    }];
    while let Some(o) = open.pop() {
        if b.tiles.len() > 80 {
            return None;
        }
        open.extend(b.try_extend(&o)?);
    }

    Some(into_plan(b))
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
    for (i, tile) in plan.tiles.iter().enumerate() {
        let Holder {
            layer,
            slot,
            local,
            surface,
        } = holder_of(tile);
        let stack = tile.height - surface;
        let tree_node_data = match &tile.tower {
            // The tower holds the tile in its top cell (child index 0).
            Some(tower) => TileTowerTreeNodeData {
                index: slot as i32,
                construction_data: node(tower, 0, 0, Some(FIRST_TOWER_ID + i as i32)),
                children: vec![TileTowerTreeNodeData {
                    index: 0,
                    construction_data: node(&tile.kind, stack - TOWER_HEIGHT, tile.rotation, None),
                    children: Vec::new(),
                }],
            },
            None => TileTowerTreeNodeData {
                index: slot as i32,
                construction_data: node(&tile.kind, stack, tile.rotation, None),
                children: Vec::new(),
            },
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
        // A rail end on a tile that stands on a tower refers to the tower,
        // at its own cell.
        let (retainer_id, local) = match tile.tower {
            Some(_) => (FIRST_TOWER_ID + i as i32, HexVector::new(0, 0)),
            None => (holder_id, local),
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
            rail_kind: RailKind::Straight,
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
