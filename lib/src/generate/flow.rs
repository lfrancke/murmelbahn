//! A discrete marble-flow model: a marble moves from tile to tile along the
//! tiles' paths, through straight rails and between neighbouring tiles. There
//! is no speed, so it answers "where can a marble go", not "does it make it".

use std::collections::HashMap;

use crate::app::course::Course;
use crate::app::layer::TileKind;
use crate::app::placement::SIDE_OFFSETS;
use crate::app::scene::{SMALL_STACKER_HEIGHT, Scene, SceneRailEnd};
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
    /// World height of each rail end, where known.
    pub rail_heights: HashMap<(Cell, u8), f32>,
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
        Board::from_scene(&Scene::from_course(course))
    }

    pub fn from_scene(scene: &Scene) -> Board {
        let mut board = Board {
            tiles: scene
                .tiles
                .iter()
                .map(|t| PlacedTile {
                    cell: (t.cell[0], t.cell[1]),
                    kind: t.kind.clone(),
                    rotation: t.rotation,
                    height: t.level,
                })
                .collect(),
            ..Board::default()
        };
        for rail in &scene.rails {
            let [a, b] = &rail.ends;
            let key = |e: &SceneRailEnd| ((e.cell[0], e.cell[1]), e.side.rem_euclid(6) as u8);
            board.rails.insert(key(a), key(b));
            board.rails.insert(key(b), key(a));
            for end in [a, b] {
                if let Some(point) = end.point {
                    board.rail_heights.insert(key(end), point[1]);
                }
            }
        }
        board
    }

    fn tiles_at(&self, cell: Cell) -> impl Iterator<Item = (usize, &PlacedTile)> {
        self.tiles
            .iter()
            .enumerate()
            .filter(move |(_, t)| t.cell == cell)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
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
#[derive(Clone, Debug, serde::Serialize)]
pub struct Step {
    pub tile: usize,
    pub entered: Option<u8>,
    pub left: Option<u8>,
}

#[derive(Debug, serde::Serialize)]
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

        let (cell, in_side, same_height, rail_height) = match board.rails.get(&(t.cell, side)) {
            Some(&(cell, other)) => (cell, other, None, board.rail_heights.get(&(cell, other))),
            None => (
                neighbour(t.cell, side),
                (side + 3) % 6,
                Some(t.height),
                None,
            ),
        };
        let exits_at = |n: &PlacedTile, height: Option<f32>| {
            cat.get(&n.kind).is_some_and(|s| {
                let local = local_side(in_side, n.rotation);
                s.exits.iter().filter(|e| e.side == local).any(|e| {
                    height.is_none_or(|y| {
                        (n.height as f32 * SMALL_STACKER_HEIGHT + e.height - y).abs() < 0.1
                    })
                })
            })
        };
        let reachable = |n: &PlacedTile| {
            same_height.is_none_or(|h| (h - n.height) >= -1 && (h - n.height) <= MAX_STEP_DOWN)
        };
        let next = board
            .tiles_at(cell)
            .find(|(_, n)| reachable(n) && exits_at(n, rail_height.copied()))
            .or_else(|| {
                board
                    .tiles_at(cell)
                    .find(|(_, n)| reachable(n) && exits_at(n, None))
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

/// The way of one marble out of every start: the run that reaches a finish if
/// any choice does, the longest one otherwise. Tile indices refer to
/// `board.tiles`.
pub fn routes(board: &Board, cat: &Catalogue) -> Vec<(usize, Run)> {
    board
        .tiles
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let spec = cat.get(&t.kind)?;
            let choices = spec.next(Port::Outside, 0).len();
            (0..choices)
                .map(|c| roll(board, cat, i, c, &mut HashMap::new()))
                .max_by_key(|r| (r.outcome == Outcome::Finished, r.steps.len()))
                .map(|run| (i, run))
        })
        .collect()
}
