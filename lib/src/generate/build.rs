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
use crate::app::placement::{SIDE_OFFSETS, StraightRailLength};
use crate::app::rail::{RailConstructionData, RailConstructionExitIdentifier, RailKind};
use crate::app::skytrax;
use crate::generate::catalogue::{Catalogue, Port, TileSpec};
use crate::generate::flow::{Cell, local_side, world_side};
use crate::physical::Element;

/// Where base plates go, in the order they are used. Plates tile the floor on
/// a lattice spanned by (0, 5) and (-6, 3).
const PLATE_POSITIONS: [Cell; 8] = [
    (0, 0),
    (0, 5),
    (-6, 3),
    (-6, 8),
    (0, -5),
    (-6, -2),
    (6, 2),
    (6, -3),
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
const PATH_TILES: [TileKind; 17] = [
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

const FINISH_TILES: [TileKind; 2] = [TileKind::GoalBasin, TileKind::GoalRail];

const START_TILES: [TileKind; 2] = [TileKind::Starter, TileKind::DomeStarter];

/// Action pieces the builder places with their own rules: the cascade lifts
/// the marble, the cannon shoots a waiting marble on, the splash releases
/// three marbles. See [`Builder::place_action`].
const ACTION_TILES: [TileKind; 3] = [TileKind::Cascade, TileKind::Cannon, TileKind::Splash];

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
}

/// A stacker tower is fourteen small stackers tall.
pub const TOWER_HEIGHT: i32 = 14;

/// Towers a tile can stand on, the closed one first since the open one lets
/// marbles drop through it.
const TOWERS: [TileKind; 2] = [TileKind::StackerTowerClosed, TileKind::StackerTowerOpened];

/// Retainer ids of towers in generated courses start here; ids below it
/// belong to plates.
const FIRST_TOWER_ID: i32 = 1000;

#[derive(Clone, Debug, Serialize)]
pub struct PlannedRail {
    pub from: (Cell, u8),
    pub to: (Cell, u8),
    pub length: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Plan {
    /// Required pieces the builder could not place.
    pub missing_required: Vec<TileKind>,
    pub plates: Vec<Cell>,
    pub tiles: Vec<PlannedTile>,
    pub rails: Vec<PlannedRail>,
    /// Elements the course uses.
    pub elements: HashMap<Element, i32>,
    pub score: i32,
}

/// Small deterministic PRNG (xorshift64*), so courses can be regenerated from
/// their seed.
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

    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

struct Open {
    cell: Cell,
    side: u8,
    height: i32,
    level_run: u32,
    /// The marble leaves at a height no tile exit describes (a cascade's
    /// lift), so only a direct neighbour can take it, not a rail.
    adjacent_only: bool,
}

struct Builder<'a> {
    cat: &'a Catalogue,
    rng: Rng,
    stock: HashMap<Element, i32>,
    used: HashMap<Element, i32>,
    board: HashMap<Cell, (usize, usize)>,
    taken: HashSet<Cell>,
    tiles: Vec<PlannedTile>,
    rails: Vec<PlannedRail>,
    plates: Vec<Cell>,
    target_tiles: usize,
    /// Required pieces not placed yet, one entry per piece.
    required: Vec<TileKind>,
}

impl Builder<'_> {
    /// Puts required kinds first, keeping the shuffled order otherwise.
    fn required_first(&self, pool: &mut [TileKind]) {
        pool.sort_by_key(|k| !self.required.contains(k));
    }

    fn placed(&mut self, kind: &TileKind) {
        if let Some(i) = self.required.iter().position(|k| k == kind) {
            self.required.remove(i);
        }
    }

    fn take(&mut self, element: &Element, n: i32) -> bool {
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

    fn give_back(&mut self, element: &Element, n: i32) {
        *self.stock.entry(element.clone()).or_insert(0) += n;
        *self.used.entry(element.clone()).or_insert(0) -= n;
    }

    /// A tower to put under a tile `height` small stackers up, when the stock
    /// has one and the tile is high enough to stand on it.
    fn tower_for(&self, height: i32) -> Option<TileKind> {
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
    fn take_tile(&mut self, kind: &TileKind, height: i32, tower: Option<&TileKind>) -> bool {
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

    fn free(&self, cell: Cell) -> bool {
        self.board.contains_key(&cell) && !self.taken.contains(&cell)
    }

    fn available(&self, kinds: &[TileKind]) -> Vec<TileKind> {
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
            if let Some(t) = spec.next(Port::Side(local), 0).first() {
                if let Some((_, state)) = t.switch {
                    outs.extend(spec.next(Port::Side(local), state).iter().map(|t| t.to));
                }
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
            let tower = self.tower_for(height);
            if !self.take_tile(kind, height, tower.as_ref()) {
                return None;
            }
            self.taken.insert(cell);
            self.tiles.push(PlannedTile {
                cell,
                kind: kind.clone(),
                rotation,
                height,
                tower,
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
            _ => return None,
        };
        let tower = self.tower_for(height);
        if !self.take_tile(kind, height, tower.as_ref()) {
            return None;
        }
        self.taken.insert(cell);
        self.tiles.push(PlannedTile {
            cell,
            kind: kind.clone(),
            rotation,
            height,
            tower,
        });
        self.placed(kind);
        Some(
            outs.into_iter()
                .map(|(side, height)| Open {
                    cell,
                    side,
                    height,
                    level_run: 0,
                    adjacent_only,
                })
                .collect(),
        )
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
            let steps = length as i32 + 1;
            let (dx, dy) = SIDE_OFFSETS[open.side as usize];
            let target = (open.cell.0 + dx * steps, open.cell.1 + dy * steps);
            let between: Vec<Cell> = (1..steps)
                .map(|i| (open.cell.0 + dx * i, open.cell.1 + dy * i))
                .collect();
            if !self.free(target)
                || between
                    .iter()
                    .any(|c| self.taken.contains(c) || !self.board.contains_key(c))
            {
                continue;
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
                    continue;
                }
                Some(wanted)
            };
            let height = open.height - drop;
            let entry = (open.side + 3) % 6;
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
                if let Some(rail) = rail {
                    if !self.take(&rail_element(rail), 1) {
                        break;
                    }
                }
                if ACTION_TILES.contains(&kind) {
                    let placed = if kind == TileKind::Splash && (rail.is_some() || drop != 0) {
                        None
                    } else {
                        self.place_action(target, &kind, entry, height, open.height, rail.is_some())
                    };
                    match placed {
                        Some(opens) => {
                            if let Some(rail) = rail {
                                for c in &between {
                                    self.taken.insert(*c);
                                }
                                self.rails.push(PlannedRail {
                                    from: (open.cell, open.side),
                                    to: (target, entry),
                                    length: format!("{rail:?}"),
                                });
                            }
                            return Some(opens);
                        }
                        None => {
                            if let Some(rail) = rail {
                                self.give_back(&rail_element(rail), 1);
                            }
                            continue;
                        }
                    }
                }
                match self.place(target, &kind, entry, height) {
                    Some(sides) => {
                        if let Some(rail) = rail {
                            for c in &between {
                                self.taken.insert(*c);
                            }
                            self.rails.push(PlannedRail {
                                from: (open.cell, open.side),
                                to: (target, entry),
                                length: format!("{rail:?}"),
                            });
                        }
                        let level_run = if drop == 0 { open.level_run + 1 } else { 0 };
                        return Some(
                            sides
                                .into_iter()
                                .map(|side| Open {
                                    cell: target,
                                    side,
                                    height,
                                    level_run,
                                    adjacent_only: false,
                                })
                                .collect(),
                        );
                    }
                    None => {
                        if let Some(rail) = rail {
                            self.give_back(&rail_element(rail), 1);
                        }
                    }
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

/// Builds one course from `stock`, trying to place every kind in `required`
/// (one entry per piece), or `None` if this attempt ran into a dead end.
pub(crate) fn build_one(
    cat: &Catalogue,
    stock: &HashMap<Element, i32>,
    required: &[TileKind],
    seed: u64,
    target_tiles: usize,
) -> Option<Plan> {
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
        target_tiles,
        required: required.to_vec(),
    };
    let plates = stock
        .get(&Element::BaseLayer)
        .copied()
        .unwrap_or(0)
        .clamp(0, PLATE_POSITIONS.len() as i32);
    for (p, pos) in PLATE_POSITIONS.iter().take(plates as usize).enumerate() {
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
    let mut cells: Vec<Cell> = b.board.keys().copied().collect();
    cells.sort_unstable();
    let start_cell = cells[b.rng.below(cells.len())];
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
    let tower = b.tower_for(start_height);
    if !b.take_tile(&starter, start_height, tower.as_ref()) {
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
    });

    let mut open = vec![Open {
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
    Some(Plan {
        missing_required: b.required,
        plates: b.plates,
        tiles: b.tiles,
        rails: b.rails,
        elements: b.used.into_iter().filter(|(_, n)| *n > 0).collect(),
        score,
    })
}

/// The plan as a SkyTrax course the app can store.
pub(crate) fn to_course(plan: &Plan, cat: &Catalogue) -> (SaveDataHeader, skytrax::Course) {
    let plate_of = |cell: Cell| -> (usize, usize, HexVector) {
        for (p, pos) in plan.plates.iter().enumerate() {
            let local = (cell.0 - pos.0, cell.1 - pos.1);
            if let Some(slot) = PLATE_SLOTS.iter().position(|s| *s == local) {
                return (p, slot, HexVector::new(local.0, local.1));
            }
            if let Some(i) = HALF_SLOTS.iter().position(|s| *s == local) {
                if plan.plates.contains(&(pos.0, pos.1 + 5)) {
                    return (p, PLATE_SLOTS.len() + i, HexVector::new(local.0, local.1));
                }
            }
        }
        panic!("tile outside every plate");
    };
    let mut cells: Vec<Vec<CellConstructionData>> =
        (0..plan.plates.len()).map(|_| Vec::new()).collect();
    let mut by_cell: HashMap<Cell, (usize, &PlannedTile)> = HashMap::new();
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
        let (p, slot, local) = plate_of(tile.cell);
        by_cell.insert(tile.cell, (i, tile));
        let tree_node_data = match &tile.tower {
            // The tower holds the tile in its top cell (child index 0).
            Some(tower) => TileTowerTreeNodeData {
                index: slot as i32,
                construction_data: node(tower, 0, 0, Some(FIRST_TOWER_ID + i as i32)),
                children: vec![TileTowerTreeNodeData {
                    index: 0,
                    construction_data: node(
                        &tile.kind,
                        tile.height - TOWER_HEIGHT,
                        tile.rotation,
                        None,
                    ),
                    children: Vec::new(),
                }],
            },
            None => TileTowerTreeNodeData {
                index: slot as i32,
                construction_data: node(&tile.kind, tile.height, tile.rotation, None),
                children: Vec::new(),
            },
        };
        cells[p].push(CellConstructionData {
            local_hex_position: local,
            tree_node_data,
        });
    }
    let layers = plan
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
    let exit = |(cell, side): (Cell, u8)| {
        let (p, _, local) = plate_of(cell);
        let (i, tile) = by_cell[&cell];
        let height = cat
            .get(&tile.kind)
            .and_then(|s| s.exit(local_side(side, tile.rotation)).map(|e| e.height))
            .unwrap_or(0.27);
        // A rail end on a tile that stands on a tower refers to the tower,
        // at its own cell.
        let (retainer_id, local) = match tile.tower {
            Some(_) => (FIRST_TOWER_ID + i as i32, HexVector::new(0, 0)),
            None => (FIRST_PLATE_ID + p as i32, local),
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
            exit_1_identifier: exit(r.from),
            exit_2_identifier: exit(r.to),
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
        pillars: Vec::new(),
        walls: Vec::new(),
        connectors: Vec::new(),
    };
    (header, course)
}
