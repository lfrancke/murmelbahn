//! Where every tile and rail end sits in the world, and the straight rail
//! lengths that follow from it.
//!
//! A save file stores a straight rail as two exit references, without its
//! length. The length follows from the distance between the exits: each exit
//! sits on the edge of a hex cell, at the height of the tile it belongs to.
//! The grid distance between the two cells alone picks the wrong length when
//! the exits differ in height or when one of them is on a balcony or a SkyTrax
//! piece.

use std::collections::HashMap;

use crate::app::course::HexVector;
use crate::app::layer::{TileKind, TileTowerConstructionData};
use crate::app::rail::RailConstructionExitIdentifier;

/// Radius of a board cell, in world units.
const CELL_RADIUS: f32 = 2.5;

/// Distance from a cell centre to an exit on its edge, in world units.
const EXIT_DISTANCE: f32 = 2.1;

/// Height of a small stacker, in world units.
const SMALL_STACKER_HEIGHT: f32 = 0.36;

/// Distance between the two exits that each straight rail length spans, in
/// world units. A distance outside all three windows fits no straight rail.
const SHORT_WINDOW: (f32, f32) = (3.9, 4.9);
const MEDIUM_WINDOW: (f32, f32) = (8.6, 9.2);
const LONG_WINDOW: (f32, f32) = (13.0, 13.5);

/// Neighbour offset in the direction an exit faces, indexed by `side_hex_rot`.
/// Rotating an offset by one step moves it to the next entry.
pub(crate) const SIDE_OFFSETS: [(i32, i32); 6] =
    [(0, -1), (1, -1), (1, 0), (0, 1), (-1, 1), (-1, 0)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum StraightRailLength {
    Short,
    Medium,
    Long,
}

impl StraightRailLength {
    fn from_exit_distance(distance: f32) -> Option<Self> {
        let within = |(low, high): (f32, f32)| (low..=high).contains(&distance);
        if within(SHORT_WINDOW) {
            Some(Self::Short)
        } else if within(MEDIUM_WINDOW) {
            Some(Self::Medium)
        } else if within(LONG_WINDOW) {
            Some(Self::Long)
        } else {
            None
        }
    }

    /// Length of a straight rail between two exits that face each other
    /// across `hex_distance` cells, when the second exit sits `drop` world
    /// units below the first.
    pub fn for_level_exits(hex_distance: i32, drop: f32) -> Option<Self> {
        let horizontal = hex_distance as f32 * CELL_RADIUS * 3f32.sqrt() - 2.0 * EXIT_DISTANCE;
        Self::from_exit_distance((horizontal * horizontal + drop * drop).sqrt())
    }

    /// Length from the grid distance between the two exit cells, ignoring
    /// height. Adjacent cells (distance 1) connect without a rail piece.
    pub fn from_grid_distance(hex_distance: i32) -> Option<Self> {
        match hex_distance {
            2 => Some(Self::Short),
            3 => Some(Self::Medium),
            4 => Some(Self::Long),
            _ => None,
        }
    }
}

/// A retainer that is itself a tile in a cell's stack, such as a stacker
/// tower, a double balcony or a SkyTrax piece.
struct StackedRetainer {
    holder: i32,
    /// The retainer stands directly in a layer or wall balcony cell. Its world
    /// position is then the cell's position, recorded with the retainer.
    in_holder_cell: bool,
    /// Which cell of the holder the retainer stands on. See [`child_offset`].
    index: i32,
    rotation: i32,
    kind: TileKind,
}

struct WallBalcony {
    row: i32,
    /// Build surface below the wall, in small stackers.
    wall_base: i32,
}

struct CellTile {
    holder: i32,
    /// Tree index of the tile below its holder. See [`child_offset`].
    index: i32,
    rotation: i32,
    /// Small stackers directly below the tile, in its own stack.
    stackers: i32,
    retainer: Option<i32>,
    /// Local position of the cell in a layer or wall balcony. `None` for tiles
    /// on a stacked retainer, where the cell is not stored.
    cell: Option<HexVector>,
    /// Height of the tile's underside, in small stackers, without the
    /// thickness of stacked retainers or the height of a wall balcony below it.
    base: i32,
    kind: TileKind,
}

/// Where tiles and retainers stand, collected while the course is walked.
#[derive(Default)]
pub struct Placement {
    stacked: HashMap<i32, StackedRetainer>,
    balconies: HashMap<i32, WallBalcony>,
    tiles: Vec<CellTile>,
}

/// A tile resolved to the world grid.
#[derive(Clone, Debug, serde::Serialize)]
pub struct PlacedTile {
    pub kind: TileKind,
    /// World hex cell, `[x, y]` in the format's axial coordinates.
    pub cell: [i32; 2],
    /// Height of the tile's underside, in small stackers.
    pub level: i32,
    /// Small stackers directly below the tile, ending at `level`.
    pub stackers: i32,
    /// Rotation in 60 degree steps. A tile exit on local side `s` faces world
    /// side `s - rotation`.
    pub rotation: i32,
    /// Id under which other pieces refer to this tile when it holds them.
    pub retainer: Option<i32>,
    /// Id of the layer, wall balcony or tile the tile stands on.
    pub holder: i32,
}

impl Placement {
    pub fn add_tile(
        &mut self,
        holder: i32,
        cell: Option<&HexVector>,
        index: i32,
        tile: &TileTowerConstructionData,
        base: i32,
    ) {
        self.tiles.push(CellTile {
            holder,
            index,
            rotation: tile.hex_rotation,
            stackers: tile.height_in_small_stacker,
            retainer: tile.retainer_id,
            cell: cell.cloned(),
            base,
            kind: tile.kind.clone(),
        });
    }

    /// All tiles in walk order, resolved to world cells and heights. Tiles on
    /// unknown retainers are left out.
    pub fn tiles(&self, positions: &HashMap<i32, HexVector>) -> Vec<PlacedTile> {
        self.tiles
            .iter()
            .filter_map(|tile| {
                let (q, r) = self.retainer_cell(tile.holder, positions)?;
                let (dq, dr) = match (&tile.cell, self.stacked.get(&tile.holder)) {
                    (Some(cell), _) => (cell.x, cell.y),
                    (None, Some(holder)) => {
                        rotate(child_offset(&holder.kind, tile.index), -holder.rotation)
                    }
                    (None, None) => (0, 0),
                };
                Some(PlacedTile {
                    kind: tile.kind.clone(),
                    cell: [q + dq, r + dr],
                    level: tile.base
                        + self.extra_height(tile.holder, (dq, dr) == (0, 0) || tile.cell.is_some()),
                    stackers: tile.stackers,
                    rotation: tile.rotation,
                    retainer: tile.retainer,
                    holder: tile.holder,
                })
            })
            .collect()
    }

    /// World position of an exit. Formats that store no exit height place it
    /// `fallback_height` above the tile's underside.
    pub fn exit_point(
        &self,
        exit: &RailConstructionExitIdentifier,
        positions: &HashMap<i32, HexVector>,
        fallback_height: f32,
    ) -> Option<[f32; 3]> {
        self.exit_position(
            exit,
            positions,
            exit.exit_local_pos_y.unwrap_or(fallback_height),
        )
    }

    pub fn add_stacked_retainer(
        &mut self,
        retainer_id: i32,
        holder: i32,
        in_holder_cell: bool,
        index: i32,
        rotation: i32,
        kind: &TileKind,
    ) {
        self.stacked.insert(
            retainer_id,
            StackedRetainer {
                holder,
                in_holder_cell,
                index,
                rotation,
                kind: kind.clone(),
            },
        );
    }

    pub fn add_wall_balcony(&mut self, retainer_id: i32, row: i32, wall_base: i32) {
        self.balconies
            .insert(retainer_id, WallBalcony { row, wall_base });
    }

    /// Length of the straight rail between two exits.
    ///
    /// Returns `None` when an exit cannot be placed in 3D (formats that store
    /// no exit height, or an unknown retainer) or when the distance fits no
    /// rail length. Callers fall back to the grid distance then.
    /// `positions` maps layer, wall balcony and stacked retainer ids to the
    /// world position of the cell they stand in.
    pub fn straight_rail_length(
        &self,
        exit_1: &RailConstructionExitIdentifier,
        exit_2: &RailConstructionExitIdentifier,
        positions: &HashMap<i32, HexVector>,
    ) -> Option<StraightRailLength> {
        let a = self.exit_position(exit_1, positions, exit_1.exit_local_pos_y?)?;
        let b = self.exit_position(exit_2, positions, exit_2.exit_local_pos_y?)?;
        let distance =
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        StraightRailLength::from_exit_distance(distance)
    }

    fn exit_position(
        &self,
        exit: &RailConstructionExitIdentifier,
        positions: &HashMap<i32, HexVector>,
        local_height: f32,
    ) -> Option<[f32; 3]> {
        let (q, r) = self.retainer_cell(exit.retainer_id, positions)?;
        let q = q + exit.cell_local_hex_pos.x;
        let r = r + exit.cell_local_hex_pos.y;
        let (dq, dr) = *SIDE_OFFSETS.get(usize::try_from(exit.side_hex_rot).ok()?)?;

        let (centre_x, centre_z) = to_world(q, r);
        let (neighbour_x, neighbour_z) = to_world(q + dq, r + dr);
        let along = EXIT_DISTANCE / (CELL_RADIUS * 3f32.sqrt());

        let on_top = exit.cell_local_hex_pos.x == 0 && exit.cell_local_hex_pos.y == 0;
        let height = self.exit_tile_base(exit) + self.extra_height(exit.retainer_id, on_top);
        Some([
            centre_x + (neighbour_x - centre_x) * along,
            height as f32 * SMALL_STACKER_HEIGHT + local_height,
            centre_z + (neighbour_z - centre_z) * along,
        ])
    }

    /// World hex position of the retainer's own cell.
    pub fn retainer_cell(
        &self,
        retainer_id: i32,
        positions: &HashMap<i32, HexVector>,
    ) -> Option<(i32, i32)> {
        if let Some(retainer) = self.stacked.get(&retainer_id)
            && let (false, Some(holder)) =
                (retainer.in_holder_cell, self.stacked.get(&retainer.holder))
        {
            let (dq, dr) = rotate(child_offset(&holder.kind, retainer.index), -holder.rotation);
            let (q, r) = self.retainer_cell(retainer.holder, positions)?;
            return Some((q + dq, r + dr));
        }
        positions.get(&retainer_id).map(|p| (p.x, p.y))
    }

    /// Base of the tile that has the exit. A cell can hold several tiles, but
    /// only one of them has exits.
    fn exit_tile_base(&self, exit: &RailConstructionExitIdentifier) -> i32 {
        let wanted = (exit.cell_local_hex_pos.x, exit.cell_local_hex_pos.y);
        let on_holder = |t: &&CellTile| {
            t.holder == exit.retainer_id
                && has_exits(&t.kind)
                && t.cell.as_ref().is_none_or(|c| (c.x, c.y) == wanted)
        };
        // A stacked retainer with several cells holds a tile in each, which
        // tells its cell by the tree index only.
        let in_cell = |t: &&CellTile| {
            self.stacked
                .get(&t.holder)
                .is_some_and(|h| rotate(child_offset(&h.kind, t.index), -h.rotation) == wanted)
        };
        let tiles = || self.tiles.iter().filter(on_holder);
        tiles()
            .find(in_cell)
            .or_else(|| tiles().next())
            .map_or(0, |t| t.base)
    }

    /// Height in small stackers that the recorded tile bases leave out for a
    /// piece standing on `retainer_id`: the top cells of stacked non-tower
    /// retainers and the height of a wall balcony at the bottom of the stack.
    /// `on_top` is false for a piece on a connector cell beside the retainer.
    fn extra_height(&self, retainer_id: i32, on_top: bool) -> i32 {
        let mut height = 0;
        let mut id = retainer_id;

        if let Some(retainer) = self.stacked.get(&id)
            && (on_top || !is_connectable(&retainer.kind))
        {
            height += top_cell_height(&retainer.kind);
        }
        while let Some(retainer) = self.stacked.get(&id) {
            if let Some(holder) = self.stacked.get(&retainer.holder)
                && (retainer.index == 0 || !is_connectable(&holder.kind))
            {
                height += top_cell_height(&holder.kind);
            }
            id = retainer.holder;
        }
        if let Some(balcony) = self.balconies.get(&id) {
            height += 2 * balcony.row + 2 + balcony.wall_base;
        }
        height
    }
}

fn to_world(q: i32, r: i32) -> (f32, f32) {
    let (q, r) = (q as f32, r as f32);
    (
        1.5 * CELL_RADIUS * q,
        CELL_RADIUS * 3f32.sqrt() * (r + q / 2.0),
    )
}

fn rotate((mut q, mut r): (i32, i32), steps: i32) -> (i32, i32) {
    for _ in 0..steps.rem_euclid(6) {
        (q, r) = (-r, q + r);
    }
    (q, r)
}

/// Local offset of the cell that a child with tree index `index` stands on,
/// before the holder's rotation. Index 0 is the holder's own cell. On SkyTrax
/// pieces the other indices are connector cells beside the piece, at its base
/// height. The courses checked so far use connector cells 1 and 2, the order
/// of the remaining ones follows the same 60 degree steps.
fn child_offset(holder: &TileKind, index: i32) -> (i32, i32) {
    match (holder, index) {
        (_, 0) => (0, 0),
        (TileKind::DoubleBalcony, 1) => (0, -1),
        (kind, index) if is_connectable(kind) => SIDE_OFFSETS[(4 - index).rem_euclid(6) as usize],
        _ => (0, 0),
    }
}

/// Height of a stacked retainer's top cell above its base, in small stackers.
/// Stacker towers and light bases are left out because the tile walk adds
/// their height already.
fn top_cell_height(kind: &TileKind) -> i32 {
    match kind {
        TileKind::KstHs5 => 1,
        kind if is_connectable(kind) => 4,
        _ => 0,
    }
}

fn is_connectable(kind: &TileKind) -> bool {
    matches!(
        kind,
        TileKind::Kst2In1L
            | TileKind::Kst2In1R
            | TileKind::Kst120CatchDrop60L
            | TileKind::Kst120CatchDrop60R
            | TileKind::Kst180Catch6060
            | TileKind::KstCrossingCatchDrop
            | TileKind::KstCurveCatch
            | TileKind::KstCurveDrop
            | TileKind::KstFinish
            | TileKind::KstGtDrop
            | TileKind::KstHs5
            | TileKind::KstHs20
            | TileKind::KstMultiCatchDrop
            | TileKind::KstMultiCatcher
            | TileKind::KstSpiral120CatchDropCatchL
            | TileKind::KstSpiral120CatchDropCatchR
            | TileKind::KstSpiral180CatchDropL
            | TileKind::KstSpiral180CatchDropR
            | TileKind::KstSpiral240CatchL
            | TileKind::KstSpiral240CatchR
            | TileKind::KstSpiral300L
            | TileKind::KstSpiral300R
            | TileKind::KstStarter
            | TileKind::Kst3In1
    )
}

fn has_exits(kind: &TileKind) -> bool {
    !matches!(
        kind,
        TileKind::StackerTowerOpened
            | TileKind::StackerTowerClosed
            | TileKind::KstHs20
            | TileKind::KstHs5
            | TileKind::LightBase
            | TileKind::DoubleBalcony
            | TileKind::Stacker
            | TileKind::StackerSmall
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::course::SavedCourse;
    use std::path::PathBuf;

    const LAYER: i32 = 1;

    fn exit(cell: (i32, i32), side: i32) -> RailConstructionExitIdentifier {
        RailConstructionExitIdentifier {
            retainer_id: LAYER,
            cell_local_hex_pos: HexVector::new(cell.0, cell.1),
            side_hex_rot: side,
            exit_local_pos_y: Some(0.27),
        }
    }

    fn flat_board() -> (Placement, HashMap<i32, HexVector>) {
        let positions = HashMap::from([(LAYER, HexVector::new(0, 0))]);
        (Placement::default(), positions)
    }

    #[test]
    fn level_rails_match_the_grid_distance() {
        let (geometry, positions) = flat_board();
        for (cells, expected) in [
            (2, StraightRailLength::Short),
            (3, StraightRailLength::Medium),
            (4, StraightRailLength::Long),
        ] {
            let length =
                geometry.straight_rail_length(&exit((0, 0), 2), &exit((cells, 0), 5), &positions);
            assert_eq!(length, Some(expected), "{cells} cells apart");
        }
    }

    #[test]
    fn a_steep_rail_needs_the_next_length() {
        let (mut geometry, positions) = flat_board();
        let curve = TileTowerConstructionData {
            kind: TileKind::Curve,
            height_in_small_stacker: 22,
            hex_rotation: 0,
            retainer_id: None,
            power_signal_mode: None,
            light_stone_color_mode: None,
        };
        geometry.add_tile(LAYER, Some(&HexVector::new(2, 0)), 0, &curve, 22);
        let length = geometry.straight_rail_length(&exit((0, 0), 2), &exit((2, 0), 5), &positions);
        assert_eq!(length, Some(StraightRailLength::Medium));
    }

    #[test]
    fn rotation_steps_through_the_sides_in_order() {
        for (i, offset) in SIDE_OFFSETS.iter().enumerate() {
            assert_eq!(rotate(*offset, 1), SIDE_OFFSETS[(i + 1) % 6]);
            assert_eq!(rotate(*offset, -1), SIDE_OFFSETS[(i + 5) % 6]);
        }
    }

    /// Rail counts of courses whose straight rails were counted in the app.
    /// The fixtures are local-only, so the test skips when they are absent.
    #[test]
    fn courses_counted_in_the_app() {
        for (code, expected) in [("PYABGOH4QJ", (1, 3, 1)), ("Q6WRN7X9OU", (9, 22, 7))] {
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join(format!("tests/test-data/{code}.course"));
            let Ok(bytes) = std::fs::read(&path) else {
                eprintln!("{code} fixture absent, skipping");
                continue;
            };
            let course = SavedCourse::from_bytes(&bytes).expect("parses");
            let bom = crate::app::BillOfMaterials::from(course.course);
            assert_eq!(
                (bom.rails_small, bom.rails_medium, bom.rails_large),
                expected,
                "{code}"
            );
            // Q6WRN7X9OU has a tower on a double balcony, which is one small
            // stacker thick.
            if code == "Q6WRN7X9OU" {
                assert_eq!(bom.tile_kind(TileKind::Stacker), Some(244));
                assert_eq!(bom.tile_kind(TileKind::StackerSmall), Some(16));
            }
        }
    }

    /// Builders put pieces on wall balconies level with the pieces beside
    /// them, so an off-by-one in the balcony height shows up here.
    #[test]
    fn pieces_on_wall_balconies_are_level_with_their_neighbours() {
        use crate::app::scene::Scene;
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/test-data");
        let Ok(files) = std::fs::read_dir(dir) else {
            eprintln!("{dir} not present, skipping");
            return;
        };
        let (mut level, mut off_by_one) = (0, 0);
        for path in files.flatten().map(|f| f.path()) {
            if path.extension().is_none_or(|e| e != "course") {
                continue;
            }
            let Ok(course) = SavedCourse::from_path(&path) else {
                continue;
            };
            let scene = Scene::from_course(&course.course);
            let balconies: Vec<i32> = scene
                .walls
                .iter()
                .flat_map(|w| w.balconies.iter().map(|b| b.id))
                .collect();
            if balconies.is_empty() {
                continue;
            }
            for a in scene.tiles.iter().filter(|t| balconies.contains(&t.holder)) {
                for b in scene
                    .tiles
                    .iter()
                    .filter(|t| !balconies.contains(&t.holder))
                {
                    let step = (b.cell[0] - a.cell[0], b.cell[1] - a.cell[1]);
                    if has_exits(&a.kind) && has_exits(&b.kind) && SIDE_OFFSETS.contains(&step) {
                        level += usize::from(a.level == b.level);
                        off_by_one += usize::from((a.level - b.level).abs() == 1);
                    }
                }
            }
        }
        assert!(
            level > 3 * off_by_one,
            "{level} level, {off_by_one} off by one"
        );
    }
}
