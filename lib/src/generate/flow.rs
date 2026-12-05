//! A discrete marble-flow model: a marble moves from tile to tile along the
//! tiles' paths, through straight rails and between neighbouring tiles. There
//! is no speed, so it answers "where can a marble go", not "does it make it".

use std::collections::HashMap;

use crate::app::course::{Course, HexVector};
use crate::app::layer::{CellConstructionData, LayerKind, TileKind};
use crate::app::rail::{RailConstructionData, RailKind};
use crate::app::rail_geometry::SIDE_OFFSETS;
use crate::generate::catalogue::{Catalogue, Port};

pub type Cell = (i32, i32);

#[derive(Clone, Debug)]
pub struct PlacedTile {
    pub cell: Cell,
    pub kind: TileKind,
    pub rotation: i32,
    /// Underside of the tile, in small stackers above the floor.
    pub height: i32,
}

#[derive(Debug, Default)]
pub struct Board {
    pub tiles: Vec<PlacedTile>,
    /// Both directions of every straight rail: (cell, world side) to the other end.
    pub rails: HashMap<(Cell, u8), (Cell, u8)>,
    /// Tiles or rails this model cannot place (stacked retainers, walls, ...).
    pub unsupported: usize,
}

/// How far a marble may drop when rolling from one tile into its lower
/// neighbour, in small stackers.
pub const MAX_STEP_DOWN: i32 = 4;

/// Tile rotation turns sides the opposite way to their numbering: a local
/// side ends up at `local - rotation`. Every straight rail end in the corpus
/// lands on a tile exit under this rule.
pub fn world_side(local: u8, rotation: i32) -> u8 {
    (i32::from(local) - rotation).rem_euclid(6) as u8
}

pub fn local_side(world: u8, rotation: i32) -> u8 {
    (i32::from(world) + rotation).rem_euclid(6) as u8
}

pub fn neighbour(cell: Cell, side: u8) -> Cell {
    let (dx, dy) = SIDE_OFFSETS[side as usize];
    (cell.0 + dx, cell.1 + dy)
}

impl Board {
    pub fn from_course(course: &Course) -> Board {
        let mut board = Board::default();
        let mut layers: HashMap<i32, (HexVector, i32)> = HashMap::new();
        match course {
            Course::Power2022(c) | Course::Pro2020(c) | Course::LightStones2023(c) => {
                for layer in &c.layer_construction_data {
                    let lower = (layer.layer_height / 0.36).round() as i32;
                    layers.insert(
                        layer.layer_id,
                        (layer.world_hex_position.clone(), lower + 1),
                    );
                }
                for layer in &c.layer_construction_data {
                    let (pos, surface) = layers[&layer.layer_id].clone();
                    for cell in &layer.cell_construction_datas {
                        board.add_cell(&pos, surface, cell);
                    }
                }
                board.add_rails(&c.rail_construction_data, &layers);
                board.unsupported += c.wall_construction_data.len();
            }
            Course::SkyTrax(c) => {
                for layer in &c.layers {
                    let stored = layer.small_stacker_height;
                    let surface = if layer.layer_kind == LayerKind::BaseLayerPiece {
                        stored
                    } else {
                        stored + 1
                    };
                    layers.insert(layer.layer_id, (layer.position.clone(), surface));
                }
                for layer in &c.layers {
                    let (pos, surface) = layers[&layer.layer_id].clone();
                    for cell in &layer.cells {
                        board.add_cell(&pos, surface, cell);
                    }
                }
                board.add_rails(&c.rails, &layers);
                board.unsupported += c.walls.len() + c.connectors.len();
            }
            Course::ZiplineAdded2019(_) => board.unsupported += 1,
        }
        board
    }

    fn add_cell(&mut self, layer: &HexVector, surface: i32, cell: &CellConstructionData) {
        let node = &cell.tree_node_data;
        let tile = &node.construction_data;
        if tile.retainer_id.is_some() || !node.children.is_empty() {
            self.unsupported += 1;
            return;
        }
        self.tiles.push(PlacedTile {
            cell: (
                layer.x + cell.local_hex_position.x,
                layer.y + cell.local_hex_position.y,
            ),
            kind: tile.kind.clone(),
            rotation: tile.hex_rotation,
            height: surface + tile.height_in_small_stacker,
        });
    }

    fn add_rails(
        &mut self,
        rails: &[RailConstructionData],
        layers: &HashMap<i32, (HexVector, i32)>,
    ) {
        for rail in rails {
            if matches!(rail.materialized, Some(false)) {
                continue;
            }
            let (e1, e2) = (&rail.exit_1_identifier, &rail.exit_2_identifier);
            let (Some((p1, _)), Some((p2, _))) =
                (layers.get(&e1.retainer_id), layers.get(&e2.retainer_id))
            else {
                self.unsupported += 1;
                continue;
            };
            if rail.rail_kind != RailKind::Straight {
                self.unsupported += 1;
                continue;
            }
            let a = (
                (
                    p1.x + e1.cell_local_hex_pos.x,
                    p1.y + e1.cell_local_hex_pos.y,
                ),
                e1.side_hex_rot as u8,
            );
            let b = (
                (
                    p2.x + e2.cell_local_hex_pos.x,
                    p2.y + e2.cell_local_hex_pos.y,
                ),
                e2.side_hex_rot as u8,
            );
            self.rails.insert(a, b);
            self.rails.insert(b, a);
        }
    }

    fn tiles_at(&self, cell: Cell) -> impl Iterator<Item = (usize, &PlacedTile)> {
        self.tiles
            .iter()
            .enumerate()
            .filter(move |(_, t)| t.cell == cell)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Finished,
    /// Left a tile through a side with nothing attached.
    Lost,
    /// Entered a tile through a side it has no path from.
    Blocked,
    /// Fell through a tile (drop, funnel); the model does not follow falls.
    Dropped,
    /// Reached a port the model does not follow.
    Unmodelled,
    Looped,
}

/// One step of a marble's way: the tile it is on and the world sides it used.
#[derive(Clone, Debug)]
pub struct Step {
    pub tile: usize,
    pub entered: Option<u8>,
    pub left: Option<u8>,
}

pub struct Run {
    pub outcome: Outcome,
    pub steps: Vec<Step>,
}

/// Rolls one marble out of `start` through its start transition `choice`.
/// `states` keeps switch positions between marbles.
pub fn roll(
    board: &Board,
    cat: &Catalogue,
    start: usize,
    choice: usize,
    states: &mut HashMap<usize, i32>,
) -> Run {
    let mut steps = Vec::new();
    let tile = &board.tiles[start];
    let Some(spec) = cat.get(&tile.kind) else {
        return Run {
            outcome: Outcome::Unmodelled,
            steps,
        };
    };
    let starts: Vec<_> = spec.next(Port::Outside, 0);
    let Some(first) = starts.get(choice) else {
        return Run {
            outcome: Outcome::Unmodelled,
            steps,
        };
    };
    let mut current = start;
    let mut out = first.to;
    let mut entered = None;

    for _ in 0..400 {
        let t = &board.tiles[current];
        let side = match out {
            Port::Side(s) => world_side(s, t.rotation),
            Port::Outside => {
                steps.push(Step {
                    tile: current,
                    entered,
                    left: None,
                });
                return Run {
                    outcome: Outcome::Finished,
                    steps,
                };
            }
            Port::Middle => {
                return Run {
                    outcome: Outcome::Dropped,
                    steps,
                };
            }
            Port::Other => {
                return Run {
                    outcome: Outcome::Unmodelled,
                    steps,
                };
            }
        };
        steps.push(Step {
            tile: current,
            entered,
            left: Some(side),
        });

        let target = match board.rails.get(&(t.cell, side)) {
            Some(&(cell, other)) => Some((cell, other, None)),
            None => Some((neighbour(t.cell, side), (side + 3) % 6, Some(t.height))),
        };
        let Some((cell, in_side, same_height)) = target else {
            return Run {
                outcome: Outcome::Lost,
                steps,
            };
        };
        let next = board.tiles_at(cell).find(|(_, n)| {
            same_height.is_none_or(|h| (h - n.height) >= -1 && (h - n.height) <= MAX_STEP_DOWN)
                && cat
                    .get(&n.kind)
                    .is_some_and(|s| s.exit(local_side(in_side, n.rotation)).is_some())
        });
        let Some((idx, n)) = next else {
            return Run {
                outcome: Outcome::Lost,
                steps,
            };
        };
        let spec = cat.get(&n.kind).unwrap();
        let state = states.get(&idx).copied().unwrap_or(0);
        let options = spec.next(Port::Side(local_side(in_side, n.rotation)), state);
        let Some(chosen) = options.first() else {
            steps.push(Step {
                tile: idx,
                entered: Some(in_side),
                left: None,
            });
            return Run {
                outcome: Outcome::Blocked,
                steps,
            };
        };
        if let Some((_, new_state)) = chosen.switch {
            states.insert(idx, new_state);
        }
        current = idx;
        entered = Some(in_side);
        out = chosen.to;
    }
    Run {
        outcome: Outcome::Looped,
        steps,
    }
}

/// For each starter, whether any of its outputs leads a marble to a finish.
pub fn starters_finishing(board: &Board, cat: &Catalogue) -> Vec<bool> {
    board
        .tiles
        .iter()
        .enumerate()
        .filter(|(_, t)| cat.get(&t.kind).is_some_and(|s| s.is_start()))
        .map(|(i, t)| {
            let n = cat.get(&t.kind).unwrap().next(Port::Outside, 0).len();
            (0..n).any(|choice| {
                roll(board, cat, i, choice, &mut HashMap::new()).outcome == Outcome::Finished
            })
        })
        .collect()
}
