//! A discrete marble-flow model: a marble moves from tile to tile along the
//! tiles' paths, through straight rails and between neighbouring tiles. Speed
//! is one number, the height the marble could still climb, so the model
//! knows a marble cannot roll back up the way it came down, but nothing about
//! timing or flight.

use std::collections::{HashMap, HashSet};

use crate::app::course::Course;
use crate::app::layer::TileKind;
use crate::app::placement::SIDE_OFFSETS;
use crate::app::scene::{CELL_RADIUS, EXIT_DISTANCE, SMALL_STACKER_HEIGHT, Scene, SceneRailEnd};
use crate::generate::catalogue::{Catalogue, Port, Transition};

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

/// How far below the exit a marble leaves through the neighbour's entry may
/// be, in small stackers.
pub const MAX_STEP_DOWN: i32 = 4;

/// How far a rail end may sit from a lift's release height and still be the
/// way the lifted marble leaves, in world units.
const LIFT_RAIL_TOLERANCE: f32 = 0.6;

/// Slack for comparing exit heights, in world units.
const STEP_TOLERANCE: f32 = 0.1;

/// Where a falling marble ends up.
enum Landing {
    /// In a tile it leaves again through the port.
    Through(usize, Port),
    /// In a tile that keeps it and lets out its waiting marbles.
    Release(usize),
}

/// The tile a marble falling through `from` lands in: the highest one below it
/// in the same cell that takes marbles from above.
fn fall(
    board: &Board,
    cat: &Catalogue,
    from: usize,
    states: &mut HashMap<usize, i32>,
) -> Option<Landing> {
    let tile = &board.tiles[from];
    let (idx, _) = board
        .tiles_at(tile.cell)
        .filter(|(_, n)| n.height < tile.height)
        .filter(|(_, n)| {
            cat.get(&n.kind).is_some_and(|s| {
                !s.releases.is_empty() || s.transitions.iter().any(|t| t.from == Port::Middle)
            })
        })
        .max_by_key(|(_, n)| n.height)?;
    let spec = cat.get(&board.tiles[idx].kind)?;
    if !spec.releases.is_empty() {
        return Some(Landing::Release(idx));
    }
    let state = states
        .get(&idx)
        .copied()
        .unwrap_or_else(|| start_state(cat, &board.tiles[idx].kind));
    let chosen = spec.next(Port::Middle, state).into_iter().next()?;
    if let Some((_, new_state)) = chosen.switch {
        states.insert(idx, new_state);
    }
    Some(Landing::Through(idx, chosen.to))
}

/// A neighbour that catches a marble dropping in through `in_side` from an
/// exit at height `out`.
fn caught<'a>(
    board: &'a Board,
    cat: &Catalogue,
    cell: Cell,
    in_side: u8,
    out: f32,
) -> Option<(usize, &'a PlacedTile, Option<Port>)> {
    board.tiles_at(cell).find_map(|(i, n)| {
        let local = local_side(in_side, n.rotation);
        let above = out - n.height as f32 * SMALL_STACKER_HEIGHT;
        cat.get(&n.kind)?
            .catches
            .iter()
            .find(|c| c.side == local && (c.low..=c.high).contains(&above))
            .map(|c| (i, n, Some(Port::Side(c.to))))
    })
}

/// Switch position a tile starts in before any marble passes it.
fn start_state(cat: &Catalogue, kind: &TileKind) -> i32 {
    cat.get(kind).map_or(0, |s| s.start_state)
}

/// World heights of a tile's exits on a world side.
fn exit_heights(cat: &Catalogue, tile: &PlacedTile, world: u8) -> Vec<f32> {
    let local = local_side(world, tile.rotation);
    cat.get(&tile.kind)
        .map(|s| {
            s.exits
                .iter()
                .filter(|e| e.side == local)
                .map(|e| tile.height as f32 * SMALL_STACKER_HEIGHT + e.height)
                .collect()
        })
        .unwrap_or_default()
}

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
    /// Rolled into a piece through a side it keeps marbles at, such as the
    /// exit of a catch: the marble stops there.
    Rest,
    /// Was caught by or fell into a piece that keeps it and lets out the
    /// marbles waiting in it, such as a Splash. The released marbles are runs
    /// of their own.
    Released,
}

/// Why a marble stops short of a finish, as far as the model can tell.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "reason")]
pub enum Stop {
    /// The piece has no known path for the way the marble came in, or no
    /// path data at all.
    NotModelled {
        kind: TileKind,
    },
    /// Left through `side` (world) with no rail and no neighbour facing it.
    NothingAttached {
        side: u8,
    },
    /// A neighbour faces `side` (world), but none of its entries is at a
    /// height the marble can roll or drop into.
    HeightMismatch {
        side: u8,
    },
    /// The marble runs out of speed before it reaches the piece beyond
    /// `side` (world): the way there climbs more than its speed allows.
    TooSlow {
        side: u8,
    },
    /// A rail leads to a cell without a piece to take the marble.
    RailEnd,
    /// Fell through a piece with nothing below to catch it.
    Fall,
    Loop,
    /// Came to rest in `kind` although the course has a finish no other
    /// marble reaches.
    RestBeforeFinish {
        kind: TileKind,
    },
}

/// Tile kinds where a course is meant to end.
pub fn is_finish(kind: &TileKind) -> bool {
    matches!(
        kind,
        TileKind::GoalBasin
            | TileKind::GoalRail
            | TileKind::FinishArena
            | TileKind::KstFinish
            | TileKind::FinishTrigger
    )
}

/// One step of a marble's way: the tile it is on and the world sides it used.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Step {
    pub tile: usize,
    pub entered: Option<u8>,
    pub left: Option<u8>,
    /// The marble leaves through `left` into the air and lands on the next
    /// step's tile.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flight: bool,
}

#[derive(Debug, serde::Serialize)]
pub struct Run {
    pub outcome: Outcome,
    pub steps: Vec<Step>,
    /// Set for every run that does not finish, except a rest that ends the
    /// course on purpose and a release.
    pub stop: Option<Stop>,
    /// For a marble let out by a release: the position, in the list
    /// [`routes`] returns, of the run whose marble set it free.
    pub released_by: Option<usize>,
    /// Number of the marble among those its start releases one after
    /// another, from 0. Released marbles have 0.
    pub sequence: usize,
    /// The marble came to rest in a one-shot piece an earlier marble used
    /// up, which ends its way on purpose.
    #[serde(skip)]
    pub spent: bool,
}

impl Run {
    fn ended(outcome: Outcome, steps: Vec<Step>, stop: Option<Stop>) -> Run {
        Run {
            outcome,
            steps,
            stop,
            released_by: None,
            sequence: 0,
            spent: false,
        }
    }
}

/// Tile, side entered through and all switch positions at one point of a run.
type Visit = (usize, Option<u8>, Vec<(usize, i32)>);

/// Rolls one marble out of `start` through its start transition `choice`.
/// `states` keeps switch positions between marbles.
pub fn roll(
    board: &Board,
    cat: &Catalogue,
    start: usize,
    choice: usize,
    states: &mut HashMap<usize, i32>,
) -> Run {
    let steps = Vec::new();
    let tile = &board.tiles[start];
    let not_modelled = || {
        Some(Stop::NotModelled {
            kind: tile.kind.clone(),
        })
    };
    let Some(spec) = cat.get(&tile.kind) else {
        return Run::ended(Outcome::Unmodelled, steps, not_modelled());
    };
    let starts: Vec<_> = spec.next(Port::Outside, 0);
    let Some(first) = starts.get(choice) else {
        return Run::ended(Outcome::Unmodelled, steps, not_modelled());
    };
    roll_from(board, cat, start, first.to, cat.physics.start, states)
}

/// Rolls one marble that leaves tile `start` through `out` with speed
/// `energy` (see [`crate::generate::catalogue::Physics`]).
fn roll_from(
    board: &Board,
    cat: &Catalogue,
    start: usize,
    out: Port,
    energy: f32,
    states: &mut HashMap<usize, i32>,
) -> Run {
    let physics = cat.physics;
    let mut energy = energy;
    // Height the marble is at inside the current piece, where it came in.
    // Unknown for start pieces and after falls; the marble then leaves with
    // the speed it has.
    let mut inside: Option<f32> = None;
    let mut steps = Vec::new();
    let mut current = start;
    let mut out = out;
    let mut entered = None;
    // Height a lift lets the marble out at, for the side it leaves through.
    let mut lifted: Option<f32> = None;
    // A marble that bounces back can run the same stretch again with the same
    // switch positions, which would repeat forever.
    let mut seen: HashSet<Visit> = HashSet::new();

    for _ in 0..400 {
        let mut snapshot: Vec<(usize, i32)> = states.iter().map(|(k, v)| (*k, *v)).collect();
        snapshot.sort_unstable();
        if !seen.insert((current, entered, snapshot)) {
            return Run::ended(Outcome::Looped, steps, Some(Stop::Loop));
        }
        let t = &board.tiles[current];
        let side = match out {
            Port::Side(s) => world_side(s, t.rotation),
            Port::Outside => {
                steps.push(Step {
                    tile: current,
                    entered,
                    left: None,
                    flight: false,
                });
                return Run::ended(Outcome::Finished, steps, None);
            }
            Port::Middle => {
                let Some(landing) = fall(board, cat, current, states) else {
                    return Run::ended(Outcome::Dropped, steps, Some(Stop::Fall));
                };
                steps.push(Step {
                    tile: current,
                    entered,
                    left: None,
                    flight: false,
                });
                match landing {
                    Landing::Through(idx, to) => {
                        current = idx;
                        entered = None;
                        out = to;
                        lifted = None;
                        inside = None;
                        energy = physics.caught;
                        continue;
                    }
                    Landing::Release(idx) => {
                        steps.push(Step {
                            tile: idx,
                            entered: None,
                            left: None,
                            flight: false,
                        });
                        return Run::ended(Outcome::Released, steps, None);
                    }
                }
            }
            Port::Other => {
                let kind = t.kind.clone();
                return Run::ended(Outcome::Unmodelled, steps, Some(Stop::NotModelled { kind }));
            }
        };
        steps.push(Step {
            tile: current,
            entered,
            left: Some(side),
            flight: false,
        });

        // A lifted marble leaves high up; a rail on the same side lower down
        // is the way it came in, not the way out.
        let via_rail = board.rails.get(&(t.cell, side)).copied().filter(|_| {
            lifted.is_none_or(|h| {
                board
                    .rail_heights
                    .get(&(t.cell, side))
                    .is_none_or(|r| (r - h).abs() <= LIFT_RAIL_TOLERANCE)
            })
        });
        let (cell, in_side) = via_rail.unwrap_or((neighbour(t.cell, side), (side + 3) % 6));
        let leave = match (via_rail, lifted) {
            (_, Some(h)) => Some(h),
            (Some(_), None) => board
                .rail_heights
                .get(&(t.cell, side))
                .copied()
                .or_else(|| exit_heights(cat, t, side).into_iter().reduce(f32::min)),
            (None, None) => exit_heights(cat, t, side).into_iter().reduce(f32::min),
        };
        if lifted.is_some() {
            energy = physics.lift;
        } else if let (Some(h), Some(l)) = (inside, leave) {
            energy += h - l;
        }
        if let Some(boost) = cat.get(&t.kind).and_then(|s| s.boost) {
            energy = energy.max(boost);
        }
        energy -= physics.tile_friction;
        let facing = board
            .tiles_at(cell)
            .any(|(_, n)| !exit_heights(cat, n, in_side).is_empty());
        let candidates = board.tiles_at(cell).filter_map(|(i, n)| {
            let entries = exit_heights(cat, n, in_side);
            (!entries.is_empty()).then_some((i, n, entries))
        });
        let next = match via_rail {
            Some(_) => {
                let rail_height = board.rail_heights.get(&(cell, in_side)).copied();
                let all: Vec<_> = candidates.collect();
                all.iter()
                    .find(|(_, _, ys)| {
                        rail_height
                            .is_some_and(|r| ys.iter().any(|y| (y - r).abs() < STEP_TOLERANCE))
                    })
                    .or_else(|| all.first())
                    .map(|(i, n, ys)| {
                        let y = rail_height
                            .unwrap_or_else(|| ys.iter().copied().fold(f32::MAX, f32::min));
                        (*i, *n, None, Some(y))
                    })
                    // A rail can end above a piece that catches what drops off it.
                    .or_else(|| {
                        rail_height
                            .and_then(|r| caught(board, cat, cell, in_side, r))
                            .map(|(i, n, f)| (i, n, f, None))
                    })
            }
            None => leave.and_then(|out| {
                // A marble rolls into a neighbour whose entry is level with
                // or a little below the exit it leaves through, or is
                // thrown up into a higher one by a launching exit. Tiles
                // with several exits on one side are left through the
                // lowest.
                let max_drop = MAX_STEP_DOWN as f32 * SMALL_STACKER_HEIGHT + STEP_TOLERANCE;
                let local_out = local_side(side, t.rotation);
                let rise = cat
                    .get(&t.kind)
                    .and_then(|s| s.launches.iter().find(|l| l.side == local_out))
                    .map_or(STEP_TOLERANCE, |l| l.rise);
                let rolled = candidates
                    .filter_map(|(i, n, ys)| {
                        ys.into_iter()
                            .map(|y| out - y)
                            .filter(|drop| (-rise..=max_drop).contains(drop))
                            .reduce(|a, b| if a.abs() < b.abs() { a } else { b })
                            .map(|drop| (drop.abs(), i, n, out - drop))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, i, n, y)| {
                        // A launcher throws the marble up the height it climbs.
                        if y > out && rise > STEP_TOLERANCE {
                            energy += y - out;
                        }
                        (i, n, None, Some(y))
                    });
                rolled.or_else(|| {
                    caught(board, cat, cell, in_side, out).map(|(i, n, f)| (i, n, f, None))
                })
            }),
        };
        let Some((idx, n, forced, arrive)) = next else {
            if let (None, Some(l)) = (via_rail, leave) {
                if let Some((land, y, to, state)) = fly(board, cat, t.cell, side, l, energy, states)
                {
                    if let Some(step) = steps.last_mut() {
                        step.flight = true;
                    }
                    if let Some((target, next_state)) = state {
                        states.insert(target, next_state);
                    }
                    energy = (energy + l - y) * physics.landing_keep;
                    inside = Some(y);
                    lifted = None;
                    current = land;
                    entered = Some((side + 3) % 6);
                    out = to;
                    continue;
                }
            }
            let stop = match (via_rail, facing) {
                (Some(_), _) => Stop::RailEnd,
                (None, true) => Stop::HeightMismatch { side },
                (None, false) => Stop::NothingAttached { side },
            };
            return Run::ended(Outcome::Lost, steps, Some(stop));
        };
        match (arrive, leave) {
            (Some(y), Some(l)) => {
                energy += l - y;
                if via_rail.is_some() {
                    energy -= physics.rail_friction * rail_length(t.cell, cell, l - y);
                }
                if energy < 0.0 {
                    return Run::ended(Outcome::Lost, steps, Some(Stop::TooSlow { side }));
                }
                inside = Some(y);
            }
            // Caught from above: the piece's slope sets the marble going.
            _ => {
                energy = physics.caught;
                inside = None;
            }
        }
        let spec = cat.get(&n.kind).unwrap();
        if forced.is_some() && !spec.releases.is_empty() {
            steps.push(Step {
                tile: idx,
                entered: Some(in_side),
                left: None,
                flight: false,
            });
            return Run::ended(Outcome::Released, steps, None);
        }
        let state = states
            .get(&idx)
            .copied()
            .unwrap_or_else(|| start_state(cat, &board.tiles[idx].kind));
        let options: Vec<Transition> = match forced {
            Some(to) => vec![Transition {
                from: Port::Side(local_side(in_side, n.rotation)),
                to,
                switch: None,
            }],
            None => spec
                .next(Port::Side(local_side(in_side, n.rotation)), state)
                .into_iter()
                .cloned()
                .collect(),
        };
        let local_in = local_side(in_side, n.rotation);
        if options.is_empty() && spec.bounces.contains(&local_in) {
            energy *= physics.bounce_keep;
            current = idx;
            entered = Some(in_side);
            out = Port::Side(local_in);
            lifted = None;
            continue;
        }
        let Some(chosen) = options.first() else {
            steps.push(Step {
                tile: idx,
                entered: Some(in_side),
                left: None,
                flight: false,
            });
            if spec.rests.contains(&local_in) {
                let mut run = Run::ended(Outcome::Rest, steps, None);
                run.spent = spec.lifts.iter().any(|l| l.once && l.from == local_in);
                return run;
            }
            let kind = n.kind.clone();
            return Run::ended(Outcome::Blocked, steps, Some(Stop::NotModelled { kind }));
        };
        if let Some((_, new_state)) = chosen.switch {
            states.insert(idx, new_state);
        }
        lifted = spec
            .lifts
            .iter()
            .find(|l| l.from == local_in && chosen.to == Port::Side(l.to))
            .map(|l| n.height as f32 * SMALL_STACKER_HEIGHT + l.height);
        current = idx;
        entered = Some(in_side);
        out = chosen.to;
    }
    Run::ended(Outcome::Looped, steps, Some(Stop::Loop))
}

/// Where a marble lands that leaves `cell` through world side `side` at
/// height `from` with speed `energy` and nothing to roll into: the highest
/// piece below it, up to three cells on in the direction it flies, that its
/// arc reaches. The marble flies `2 * sqrt(energy * drop)` world units before
/// it has fallen `drop`, the range of a horizontal throw. It lands entering
/// through the side facing back and goes on along that piece's path from
/// there, or along a path out of the side it flies towards. Returns the
/// piece, its groove height, the port the marble leaves it through and a
/// switch position to set.
#[allow(clippy::type_complexity)]
fn fly(
    board: &Board,
    cat: &Catalogue,
    cell: Cell,
    side: u8,
    from: f32,
    energy: f32,
    states: &HashMap<usize, i32>,
) -> Option<(usize, f32, Port, Option<(usize, i32)>)> {
    let pitch = CELL_RADIUS * 3f32.sqrt();
    let mut target = cell;
    for k in 1..=3 {
        target = neighbour(target, side);
        // A slow marble drops just past the edge, into the next cell.
        let near = if k == 1 {
            0.0
        } else {
            k as f32 * pitch - EXIT_DISTANCE - pitch / 2.0
        };
        let far = k as f32 * pitch - EXIT_DISTANCE + pitch / 2.0;
        let back = (side + 3) % 6;
        let landing = board
            .tiles_at(target)
            .filter_map(|(i, n)| {
                let lowest = cat
                    .get(&n.kind)?
                    .exits
                    .iter()
                    .map(|e| e.height)
                    .reduce(f32::min)?;
                let groove = n.height as f32 * SMALL_STACKER_HEIGHT + lowest;
                let drop = from - groove;
                (drop > STEP_TOLERANCE).then_some((i, n, groove, drop))
            })
            .max_by(|a, b| a.2.total_cmp(&b.2));
        let Some((i, n, groove, drop)) = landing else {
            continue;
        };
        let range = 2.0 * (energy.max(0.0) * drop).sqrt();
        if range < near || range > far {
            continue;
        }
        let spec = cat.get(&n.kind)?;
        let local_in = local_side(back, n.rotation);
        let state = states
            .get(&i)
            .copied()
            .unwrap_or_else(|| start_state(cat, &n.kind));
        if let Some(t) = spec.next(Port::Side(local_in), state).first() {
            return Some((i, groove, t.to, t.switch.map(|(_, s)| (i, s))));
        }
        let ahead = local_side(side, n.rotation);
        return spec
            .transitions
            .iter()
            .find(|t| t.to == Port::Side(ahead))
            .map(|t| (i, groove, t.to, None));
    }
    None
}

/// Length of a rail between the exits of two cells, in world units, with
/// `drop` the height it falls.
fn rail_length(from: Cell, to: Cell, drop: f32) -> f32 {
    let centre = |(q, r): Cell| {
        let (q, r) = (q as f32, r as f32);
        (
            1.5 * CELL_RADIUS * q,
            CELL_RADIUS * 3f32.sqrt() * (r + q / 2.0),
        )
    };
    let (a, b) = (centre(from), centre(to));
    let flat = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt() - 2.0 * EXIT_DISTANCE;
    (flat.max(0.0).powi(2) + drop.powi(2)).sqrt()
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

/// Most marbles followed out of one start.
pub const MAX_MARBLES_PER_START: usize = 8;

/// Switch positions that differ from where each switch starts, so a switch
/// flipped back counts the same as one never touched.
fn switch_snapshot(
    board: &Board,
    cat: &Catalogue,
    states: &HashMap<usize, i32>,
) -> Vec<(usize, i32)> {
    let mut snapshot: Vec<(usize, i32)> = states
        .iter()
        .filter(|(k, v)| **v != start_state(cat, &board.tiles[**k].kind))
        .map(|(k, v)| (*k, *v))
        .collect();
    snapshot.sort_unstable();
    snapshot
}

/// Marbles a start releases one after another through start transition
/// `choice`, sharing the switch positions in `states`. Each marble flips the
/// switches it passes, so the next one can take another way. The sequence
/// ends before a marble would set off with switch positions an earlier one
/// set off with, since it would only repeat that marble's way, and after
/// [`MAX_MARBLES_PER_START`] marbles.
pub fn marble_sequence(
    board: &Board,
    cat: &Catalogue,
    start: usize,
    choice: usize,
    states: &mut HashMap<usize, i32>,
) -> Vec<Run> {
    let mut seen = HashSet::new();
    let mut runs = Vec::new();
    while runs.len() < MAX_MARBLES_PER_START && seen.insert(switch_snapshot(board, cat, states)) {
        let mut run = roll(board, cat, start, choice, states);
        run.sequence = runs.len();
        runs.push(run);
    }
    runs
}

/// Starts that hold one marble per outlet and let all of them go: a starter
/// has a marble behind each of its three gates, a spinner throws one out of
/// each side. The other starts (dome starter, zipline) release marbles one
/// after another through a single outlet.
fn one_marble_per_outlet(kind: &TileKind) -> bool {
    matches!(
        kind,
        TileKind::Starter | TileKind::KstStarter | TileKind::Spinner
    )
}

/// Whether the marble of start transition `choice` has anywhere to go: an
/// outlet with nothing attached loses its marble on the first step, and a
/// builder leaves such a gate empty.
fn outlet_attached(
    board: &Board,
    cat: &Catalogue,
    start: usize,
    choice: usize,
    states: &HashMap<usize, i32>,
) -> bool {
    let run = roll(board, cat, start, choice, &mut states.clone());
    !(run.outcome == Outcome::Lost
        && run.steps.len() <= 1
        && matches!(run.stop, Some(Stop::NothingAttached { .. })))
}

/// The marbles one start sends off, sharing the switch positions in
/// `states`. A starter or spinner sends one marble out of each outlet that
/// has something attached, in outlet order. Other starts release marbles one
/// after another through the outlet whose first marble gets furthest, as in
/// [`marble_sequence`].
pub fn start_marbles(
    board: &Board,
    cat: &Catalogue,
    start: usize,
    states: &mut HashMap<usize, i32>,
) -> Vec<Run> {
    let Some(spec) = cat.get(&board.tiles[start].kind) else {
        return Vec::new();
    };
    let choices = spec.next(Port::Outside, 0).len();
    if one_marble_per_outlet(&board.tiles[start].kind) {
        let mut runs = Vec::new();
        for choice in 0..choices {
            if !outlet_attached(board, cat, start, choice, states) {
                continue;
            }
            let mut run = roll(board, cat, start, choice, states);
            run.sequence = runs.len();
            runs.push(run);
        }
        return runs;
    }
    match best_choice(board, cat, start, choices) {
        Some(choice) => marble_sequence(board, cat, start, choice, states),
        None => Vec::new(),
    }
}

/// The marbles of every start, in start order, as [`start_marbles`] sends
/// them off. Switch positions carry over from marble to marble and from start
/// to start. Marbles a release lets out follow right after the run that set
/// them free; a release lets its marbles out once. Tile indices refer to
/// `board.tiles`.
pub fn routes(board: &Board, cat: &Catalogue) -> Vec<(usize, Run)> {
    let mut runs: Vec<(usize, Run)> = Vec::new();
    let mut released: HashSet<usize> = HashSet::new();
    let mut states: HashMap<usize, i32> = HashMap::new();
    let starts: Vec<usize> = (0..board.tiles.len())
        .filter(|&i| cat.get(&board.tiles[i].kind).is_some_and(|s| s.is_start()))
        .collect();
    for start in starts {
        for run in start_marbles(board, cat, start, &mut states) {
            push_with_releases(
                board,
                cat,
                start,
                run,
                &mut states,
                &mut released,
                &mut runs,
            );
        }
    }
    classify_rests(board, &mut runs);
    runs
}

/// Adds `run`, then the marbles its release lets out, depth first.
fn push_with_releases(
    board: &Board,
    cat: &Catalogue,
    start: usize,
    run: Run,
    states: &mut HashMap<usize, i32>,
    released: &mut HashSet<usize>,
    runs: &mut Vec<(usize, Run)>,
) {
    let mut pending = vec![(start, run)];
    while let Some((start, mut run)) = pending.pop() {
        let position = runs.len();
        let trigger = (run.outcome == Outcome::Released)
            .then(|| run.steps.last().map(|s| s.tile))
            .flatten();
        let fresh = trigger.filter(|t| released.insert(*t));
        if trigger.is_some() && fresh.is_none() {
            // The release already let its marbles out: this marble only comes
            // to rest in it.
            run.outcome = Outcome::Rest;
        }
        runs.push((start, run));
        let Some(tile) = fresh else { continue };
        let Some(spec) = cat.get(&board.tiles[tile].kind) else {
            continue;
        };
        let mut freed = Vec::new();
        for &side in &spec.releases {
            let mut run = roll_from(
                board,
                cat,
                tile,
                Port::Side(side),
                cat.physics.release,
                states,
            );
            run.released_by = Some(position);
            freed.push((tile, run));
        }
        freed.reverse();
        pending.extend(freed);
    }
}

fn classify_rests(board: &Board, runs: &mut [(usize, Run)]) {
    let finishes: Vec<usize> = (0..board.tiles.len())
        .filter(|&i| is_finish(&board.tiles[i].kind))
        .collect();
    let reached: Vec<usize> = runs
        .iter()
        .filter(|(_, r)| r.outcome == Outcome::Finished)
        .filter_map(|(_, r)| r.steps.last().map(|s| s.tile))
        .collect();
    let all_reached = finishes.iter().all(|f| reached.contains(f));
    for (_, run) in runs.iter_mut() {
        if run.outcome != Outcome::Rest || run.spent || all_reached {
            continue;
        }
        if let Some(last) = run.steps.last() {
            run.stop = Some(Stop::RestBeforeFinish {
                kind: board.tiles[last.tile].kind.clone(),
            });
        }
    }
}

/// The start transition whose first marble, on fresh switch positions, gets
/// furthest.
fn best_choice(board: &Board, cat: &Catalogue, start: usize, choices: usize) -> Option<usize> {
    (0..choices)
        .map(|c| (c, roll(board, cat, start, c, &mut HashMap::new())))
        .max_by_key(|(_, r)| {
            (
                r.outcome == Outcome::Finished || r.outcome == Outcome::Released,
                r.outcome == Outcome::Rest,
                r.steps.len(),
            )
        })
        .map(|(c, _)| c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(kind: TileKind, cell: Cell, rotation: i32, height: i32) -> PlacedTile {
        PlacedTile {
            cell,
            kind,
            rotation,
            height,
        }
    }

    fn board(tiles: Vec<PlacedTile>) -> Board {
        Board {
            tiles,
            ..Board::default()
        }
    }

    #[test]
    fn a_marble_dropping_into_a_splash_lets_three_marbles_out() {
        // Starter above a goal basin feeds a drop that sits over a splash.
        // The splash's side 0 faces the goal basin, sides 2 and 4 face nothing.
        let b = board(vec![
            tile(TileKind::Starter, (0, -1), 1, 10),
            tile(TileKind::Drop, (0, 0), 0, 10),
            tile(TileKind::Splash, (0, 0), 0, 0),
            tile(TileKind::GoalBasin, (0, -1), 1, 0),
        ]);
        let runs = routes(&b, Catalogue::shared());
        let (_, trigger) = &runs[0];
        assert_eq!(trigger.outcome, Outcome::Released);
        assert_eq!(trigger.steps.last().map(|s| s.tile), Some(2));
        let freed: Vec<&Run> = runs
            .iter()
            .map(|(_, r)| r)
            .filter(|r| r.released_by == Some(0))
            .collect();
        assert_eq!(freed.len(), 3);
        let finished = freed
            .iter()
            .filter(|r| r.outcome == Outcome::Finished)
            .count();
        assert_eq!(finished, 1);
    }

    #[test]
    fn a_cascade_lifts_a_marble_from_its_bottom_to_its_top() {
        // The starter rolls into the cascade's bottom (local 0), and the goal
        // waits beside its top (local 3), eight small stackers up.
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 1),
            tile(TileKind::Cascade, (0, -1), 3, 0),
            tile(TileKind::GoalRail, (0, -2), 3, 8),
        ]);
        let run = roll(&b, Catalogue::shared(), 0, 0, &mut HashMap::new());
        assert_eq!(run.outcome, Outcome::Finished);
        let tiles: Vec<usize> = run.steps.iter().map(|s| s.tile).collect();
        assert_eq!(tiles, vec![0, 1, 2]);
    }

    /// The starter rolls into the flip's side 0 at table level, and a goal
    /// rail stacked above the starter waits for the flipped marble.
    fn flip_board() -> Board {
        board(vec![
            tile(TileKind::Starter, (0, 0), 0, 1),
            tile(TileKind::Flip, (0, -1), 3, 0),
            tile(TileKind::GoalRail, (0, 0), 0, 7),
        ])
    }

    #[test]
    fn a_flip_lifts_its_first_marble_back_out_higher_up() {
        let run = roll(
            &flip_board(),
            Catalogue::shared(),
            0,
            0,
            &mut HashMap::new(),
        );
        assert_eq!(run.outcome, Outcome::Finished);
        let tiles: Vec<usize> = run.steps.iter().map(|s| s.tile).collect();
        assert_eq!(tiles, vec![0, 1, 2]);
    }

    #[test]
    fn a_spent_flip_keeps_the_next_marble() {
        let b = flip_board();
        let mut states = HashMap::new();
        roll(&b, Catalogue::shared(), 0, 0, &mut states);
        let second = roll(&b, Catalogue::shared(), 0, 0, &mut states);
        assert_eq!(second.outcome, Outcome::Rest);
        assert!(second.spent);
        assert_eq!(second.steps.last().map(|s| s.tile), Some(1));
    }

    #[test]
    fn a_piece_without_paths_is_not_modelled() {
        let b = board(vec![tile(TileKind::Transfer, (0, 0), 0, 10)]);
        let run = roll(&b, Catalogue::shared(), 0, 0, &mut HashMap::new());
        assert_eq!(
            run.stop,
            Some(Stop::NotModelled {
                kind: TileKind::Transfer
            })
        );
    }

    #[test]
    fn a_marble_leaving_into_an_empty_cell_has_nothing_attached() {
        let b = board(vec![tile(TileKind::Starter, (0, 0), 0, 10)]);
        let run = roll(&b, Catalogue::shared(), 0, 0, &mut HashMap::new());
        assert_eq!(run.outcome, Outcome::Lost);
        assert_eq!(run.stop, Some(Stop::NothingAttached { side: 0 }));
    }

    #[test]
    fn a_neighbour_far_below_is_a_height_mismatch() {
        // The curve's local side 4 faces back towards the starter.
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 20),
            tile(TileKind::Curve, (0, -1), 1, 0),
        ]);
        let run = roll(&b, Catalogue::shared(), 0, 0, &mut HashMap::new());
        assert_eq!(run.stop, Some(Stop::HeightMismatch { side: 0 }));
    }

    /// Starter into side 4 of a switch, out of side 0 into the exit side of a
    /// catch, with a goal basin on the switch's side 2.
    fn switch_catch_goal() -> Board {
        board(vec![
            tile(TileKind::Starter, (-1, 1), 5, 10),
            tile(TileKind::SwitchLeft, (0, 0), 0, 10),
            tile(TileKind::Catch, (0, -1), 3, 10),
            tile(TileKind::GoalBasin, (1, 0), 1, 10),
        ])
    }

    #[test]
    fn a_bouncing_marble_runs_back_through_the_switch_to_the_finish() {
        let mut cat = Catalogue::load();
        cat.set_bounces(&TileKind::Catch, vec![0]);
        let run = roll(&switch_catch_goal(), &cat, 0, 0, &mut HashMap::new());
        assert_eq!(run.outcome, Outcome::Finished);
        let tiles: Vec<usize> = run.steps.iter().map(|s| s.tile).collect();
        assert_eq!(tiles, vec![0, 1, 2, 1, 3]);
    }

    #[test]
    fn without_bounce_back_the_marble_rests_in_the_catch() {
        let mut cat = Catalogue::load();
        cat.set_bounces(&TileKind::Catch, Vec::new());
        let run = roll(&switch_catch_goal(), &cat, 0, 0, &mut HashMap::new());
        assert_eq!(run.outcome, Outcome::Rest);
    }

    /// Starter into side 0 of a switch whose outputs, sides 2 and 4, each lead
    /// into a goal basin.
    fn switch_between_two_goals() -> Board {
        board(vec![
            tile(TileKind::DomeStarter, (0, -1), 3, 12),
            tile(TileKind::SwitchLeft, (0, 0), 0, 10),
            tile(TileKind::GoalBasin, (1, 0), 1, 10),
            tile(TileKind::GoalBasin, (-1, 1), 5, 10),
        ])
    }

    #[test]
    fn successive_marbles_take_both_ways_through_a_switch() {
        let runs = routes(&switch_between_two_goals(), Catalogue::shared());
        let goals: Vec<(usize, Option<usize>)> = runs
            .iter()
            .map(|(_, r)| (r.sequence, r.steps.last().map(|s| s.tile)))
            .collect();
        assert_eq!(goals, vec![(0, Some(2)), (1, Some(3))]);
        assert!(runs.iter().all(|(_, r)| r.outcome == Outcome::Finished));
    }

    #[test]
    fn a_starter_sends_one_marble_out_of_each_attached_gate() {
        // Gates face world sides 0, 4 and 2. Goals sit at sides 0 and 2;
        // side 4 has nothing attached, so that gate stays empty.
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 10),
            tile(TileKind::GoalBasin, (0, -1), 3, 9),
            tile(TileKind::GoalBasin, (1, 0), 1, 9),
        ]);
        let runs = routes(&b, Catalogue::shared());
        let ends: Vec<(usize, Option<usize>)> = runs
            .iter()
            .map(|(_, r)| (r.sequence, r.steps.last().map(|s| s.tile)))
            .collect();
        assert_eq!(ends, vec![(0, Some(1)), (1, Some(2))]);
        assert!(runs.iter().all(|(_, r)| r.outcome == Outcome::Finished));
    }

    /// A catalogue in which a catch keeps a marble rolling into its exit.
    fn catch_without_bounce() -> Catalogue {
        let mut cat = Catalogue::load();
        cat.set_bounces(&TileKind::Catch, Vec::new());
        cat
    }

    /// A starter feeding straight into the exit side of a catch.
    fn starter_into_catch() -> Vec<PlacedTile> {
        vec![
            tile(TileKind::Starter, (0, 0), 0, 10),
            tile(TileKind::Catch, (0, -1), 3, 10),
        ]
    }

    #[test]
    fn a_rest_in_a_course_without_finish_is_deliberate() {
        let b = board(starter_into_catch());
        let runs = routes(&b, &catch_without_bounce());
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].1.outcome, Outcome::Rest);
        assert_eq!(runs[0].1.stop, None);
    }

    #[test]
    fn a_rest_with_an_unreached_finish_is_a_failure() {
        let mut tiles = starter_into_catch();
        tiles.push(tile(TileKind::GoalBasin, (5, 5), 0, 0));
        let runs = routes(&board(tiles), &catch_without_bounce());
        assert_eq!(runs[0].1.outcome, Outcome::Rest);
        assert_eq!(
            runs[0].1.stop,
            Some(Stop::RestBeforeFinish {
                kind: TileKind::Catch
            })
        );
    }

    /// A starter whose gate towards world side 0 has a rail to a piece three
    /// cells on, with the rail end there at `far` world units.
    fn starter_rail_to(
        kind: TileKind,
        rotation: i32,
        start_level: i32,
        far_level: i32,
        far: f32,
    ) -> Board {
        let mut b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, start_level),
            tile(kind, (0, -3), rotation, far_level),
        ]);
        b.rails.insert(((0, 0), 0), ((0, -3), 3));
        b.rails.insert(((0, -3), 3), ((0, 0), 0));
        b.rail_heights.insert(
            ((0, 0), 0),
            start_level as f32 * SMALL_STACKER_HEIGHT + 0.27,
        );
        b.rail_heights.insert(((0, -3), 3), far);
        b
    }

    #[test]
    fn a_marble_too_slow_for_an_uphill_rail_stops() {
        let up = starter_rail_to(
            TileKind::GoalBasin,
            3,
            0,
            20,
            20.0 * SMALL_STACKER_HEIGHT + 0.27,
        );
        let run = roll(&up, Catalogue::shared(), 0, 0, &mut HashMap::new());
        assert_eq!(run.stop, Some(Stop::TooSlow { side: 0 }));
        let level = starter_rail_to(TileKind::GoalBasin, 3, 0, 0, 0.27);
        let run = roll(&level, Catalogue::shared(), 0, 0, &mut HashMap::new());
        assert_eq!(run.outcome, Outcome::Finished);
    }

    #[test]
    fn a_marble_bouncing_out_of_a_catch_cannot_climb_back_up_its_descent() {
        // Down a rail from 30 small stackers into the exit side of a catch on
        // the table: the bounce keeps too little speed to climb back.
        let b = starter_rail_to(TileKind::Catch, 3, 30, 0, 0.27);
        let run = roll(&b, Catalogue::shared(), 0, 0, &mut HashMap::new());
        assert_eq!(run.stop, Some(Stop::TooSlow { side: 3 }));
        let tiles: Vec<usize> = run.steps.iter().map(|s| s.tile).collect();
        assert_eq!(tiles, vec![0, 1]);
    }

    #[test]
    fn a_marble_flies_off_an_open_side_onto_a_piece_below() {
        // The starter's gate faces an empty edge; a goal basin sits ten small
        // stackers lower in the next cell, too far down to roll into.
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 10),
            tile(TileKind::GoalBasin, (0, -1), 3, 0),
        ]);
        let run = roll(&b, Catalogue::shared(), 0, 0, &mut HashMap::new());
        assert_eq!(run.outcome, Outcome::Finished);
        assert!(run.steps[0].flight);
        assert_eq!(run.steps.last().map(|s| s.tile), Some(1));
    }
}
