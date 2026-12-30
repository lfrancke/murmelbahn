//! A discrete marble-flow model: a marble moves from tile to tile along the
//! tiles' paths, through straight rails and between neighbouring tiles. Speed
//! is one number, the height the marble could still climb, so the model
//! knows a marble cannot roll back up the way it came down, but nothing about
//! timing or flight.

use std::collections::{HashMap, HashSet};

use crate::app::course::Course;
use crate::app::layer::TileKind;
use crate::app::placement::{PlacedTile as ScenePiece, SIDE_OFFSETS};
use crate::app::scene::{
    CELL_RADIUS, EXIT_DISTANCE, SMALL_STACKER_HEIGHT, Scene, SceneRail, SceneRailEnd, SceneRope,
    SceneSpan, ropes, spans,
};
use crate::generate::catalogue::{Catalogue, Hold, Port, Throw, TileSpec, Transition};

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
    /// Both directions of every rail, by the (cell, world side) it starts
    /// at. A side can hold several rail ends at different heights, as
    /// SkyTrax pieces stacked in one cell do with the slides between them.
    pub rails: HashMap<(Cell, u8), Vec<RailLink>>,
    /// Zipline start to the end piece its rope runs to, by tile index.
    pub ropes: HashMap<usize, usize>,
}

/// One direction of a rail.
#[derive(Clone, Copy, Debug)]
pub struct RailLink {
    /// World height of the end the marble enters the rail at, where known.
    pub from_height: Option<f32>,
    /// Cell and world side of the far end.
    pub to: (Cell, u8),
    /// World height of the far end, where known.
    pub to_height: Option<f32>,
}

impl Board {
    /// Adds a rail in both directions.
    pub fn add_rail(
        &mut self,
        a: (Cell, u8),
        a_height: Option<f32>,
        b: (Cell, u8),
        b_height: Option<f32>,
    ) {
        self.rails.entry(a).or_default().push(RailLink {
            from_height: a_height,
            to: b,
            to_height: b_height,
        });
        self.rails.entry(b).or_default().push(RailLink {
            from_height: b_height,
            to: a,
            to_height: a_height,
        });
    }

    /// The rail leaving `cell` through `side` whose end is nearest `height`.
    /// With `within`, only a rail end at most that far from `height` counts.
    fn rail_from(
        &self,
        cell: Cell,
        side: u8,
        height: Option<f32>,
        within: Option<f32>,
    ) -> Option<RailLink> {
        let links = self.rails.get(&(cell, side))?;
        let distance = |l: &RailLink| match (l.from_height, height) {
            (Some(a), Some(b)) => (a - b).abs(),
            _ => 0.0,
        };
        links
            .iter()
            .filter(|l| within.is_none_or(|w| distance(l) <= w))
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .copied()
    }
}

/// How far below the exit a marble leaves through the neighbour's entry may
/// be, in small stackers.
pub const MAX_STEP_DOWN: i32 = 4;

/// How far a rail end may sit from a lift's release height and still be the
/// way the lifted marble leaves, in world units.
const LIFT_RAIL_TOLERANCE: f32 = 0.6;

/// How far a rail end may sit from the exit a marble leaves through and
/// still be the rail it takes, in world units. Rail ends sit exactly at
/// their exit's height; one much higher or lower on the same side belongs to
/// another piece in the cell.
const RAIL_END_TOLERANCE: f32 = 0.3;

/// Slack for comparing exit heights, in world units.
const STEP_TOLERANCE: f32 = 0.1;

/// Where a falling marble ends up.
enum Landing {
    /// In a tile it leaves again through the port.
    Through(usize, Port),
    /// In a tile that keeps it and lets out its waiting marbles.
    Release(usize),
}

/// The tile a marble falling through `from` by its port `out` lands in: the
/// highest one below it in the same cell that takes marbles from above. A
/// marble that comes down there beside every hole and landing spot is lost.
/// Over the saved courses a hole and the landing spot below it are on the
/// same side, up to twelve small stackers apart.
fn fall(
    board: &Board,
    cat: &Catalogue,
    from: usize,
    out: Port,
    states: &mut HashMap<usize, i32>,
) -> Option<Landing> {
    let tile = &board.tiles[from];
    let (idx, _) = board
        .tiles_at(tile.cell)
        .filter(|(_, n)| n.height < tile.height)
        .filter(|(_, n)| {
            cat.get(&n.kind).is_some_and(|s| {
                !s.releases.is_empty()
                    || s.transitions
                        .iter()
                        .any(|t| matches!(t.from, Port::Middle | Port::Hole(_)))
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
    // Pieces without holes or landing spots on their sides have one basin
    // that is wide enough for a marble falling beside the middle.
    let sided = spec
        .transitions
        .iter()
        .any(|t| matches!(t.from, Port::Hole(_)));
    let arrive = match out {
        Port::Hole(s) if sided => Port::Hole(local_side(
            world_side(s, tile.rotation),
            board.tiles[idx].rotation,
        )),
        _ => Port::Middle,
    };
    let chosen = spec.next(arrive, state).into_iter().next()?;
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
        Board::joined(&scene.tiles, &scene.rails, &scene.spans, &scene.ropes)
    }

    /// The board of loose pieces, with bridges and ropes where they come down.
    pub(crate) fn from_pieces<'a>(
        tiles: &[ScenePiece],
        rails: impl IntoIterator<Item = &'a SceneRail>,
        cat: &Catalogue,
    ) -> Board {
        Board::joined(tiles, rails, &spans(tiles, cat), &ropes(tiles, cat))
    }

    fn joined<'a>(
        tiles: &[ScenePiece],
        rails: impl IntoIterator<Item = &'a SceneRail>,
        spans: &[SceneSpan],
        ropes: &[SceneRope],
    ) -> Board {
        let mut board = Board {
            tiles: tiles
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
        let key = |e: &SceneRailEnd| ((e.cell[0], e.cell[1]), e.side.rem_euclid(6) as u8);
        let height = |e: &SceneRailEnd| e.point.map(|p| p[1]);
        for rail in rails {
            let [a, b] = &rail.ends;
            board.add_rail(key(a), height(a), key(b), height(b));
        }
        // An unfolded bridge joins its tile to the piece it comes down on
        // like a straight rail.
        for span in spans {
            let [a, b] = &span.ends;
            board.add_rail(key(a), height(a), key(b), height(b));
        }
        board.ropes = ropes.iter().map(|r| (r.start, r.end)).collect();
        board
    }

    pub(crate) fn tiles_at(&self, cell: Cell) -> impl Iterator<Item = (usize, &PlacedTile)> {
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
    /// Came back to where it was before. Without a stop, a battery driven
    /// lift keeps it going round on purpose.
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
    /// Rolled back too slowly onto the mat of a trampoline it had bounced off
    /// and stays there.
    StuckOnTrampoline {
        kind: TileKind,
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
    /// Waits in `kind`, which holds marbles until more of them arrive. The
    /// marble is not lost.
    Waiting {
        kind: TileKind,
    },
    /// Ran into marble `with` (its position in the list [`routes`]
    /// returns) and stopped. Two marbles meeting head on both stop, as in the
    /// app.
    Collision {
        with: usize,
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
    /// World side of the hole the marble falls through onto the next step's
    /// tile, for a hole beside the middle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hole: Option<u8>,
    /// Rough seconds since the first starter was pressed, when the marble is
    /// on this step's tile.
    pub time: f32,
    /// The marble waits on this step's tile before it goes on, or for good.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waits: Option<Wait>,
}

/// A marble's stay in a piece that holds marbles, see
/// [`Hold`](crate::generate::catalogue::Hold).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Wait {
    /// How many marbles wait in the piece ahead of this one.
    pub place: usize,
    /// Position, in the list [`routes`] returns, of the marble whose arrival
    /// sends this one on, which can be the marble itself. `None` for a marble
    /// that is still waiting at the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<usize>,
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
    /// The marble reaches a finish, comes to rest where the course means it
    /// to, or goes round a battery driven loop for good.
    pub fn ends_on_purpose(&self) -> bool {
        self.outcome == Outcome::Finished
            || (matches!(self.outcome, Outcome::Rest | Outcome::Looped) && self.stop.is_none())
    }

    /// The marble waits in a piece for others that never come.
    pub fn waits(&self) -> bool {
        matches!(self.stop, Some(Stop::Waiting { .. }))
    }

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
    let mut marble = Marble::new(start, out, energy, 0.0);
    loop {
        match marble.step(board, cat, states) {
            Advance::Moved => {}
            Advance::Held => return marble.rest(board),
            Advance::Done(run) => return run,
        }
    }
}

/// Rough time a marble needs for `len` world units at speed `energy`: a world
/// unit taken as a centimetre, the speed as that of a fall of `energy`, and
/// never slower than a crawl so a stalled marble still moves on in time.
fn travel_time(len: f32, energy: f32) -> f32 {
    const G: f32 = 981.0;
    const MIN_SPEED: f32 = 10.0;
    len / (2.0 * G * energy.max(0.0)).sqrt().max(MIN_SPEED)
}

fn rounded(time: f32) -> f32 {
    (time * 100.0).round() / 100.0
}

/// Path a marble covers crossing one tile, in world units.
const TILE_PATH: f32 = CELL_RADIUS * 1.7;

/// What one [`Marble::step`] did.
enum Advance {
    Moved,
    /// Into a piece that holds marbles. The marble is set to leave it again.
    Held,
    Done(Run),
}

/// A marble on its way, advanced one piece at a time by [`Marble::step`] so
/// several marbles can share a course in the order they arrive at pieces.
struct Marble {
    energy: f32,
    /// Height the marble is at inside the current piece, where it came in.
    /// Unknown for start pieces and after falls; the marble then leaves with
    /// the speed it has.
    inside: Option<f32>,
    steps: Vec<Step>,
    current: usize,
    out: Port,
    entered: Option<u8>,
    /// Height a lift lets the marble out at, for the side it leaves through.
    lifted: Option<f32>,
    /// On a trampoline: how far the marble dropped onto its mat, in world
    /// units.
    bounce: Option<f32>,
    /// A marble that bounces back can run the same stretch again with the
    /// same switch positions, which would repeat forever.
    seen: HashSet<Visit>,
    moves: usize,
    /// Seconds since the course started, when the marble is at `current`.
    time: f32,
    /// When the marble came to the piece it waits or waited in, and its stay
    /// there.
    held: Option<(f32, Wait)>,
}

impl Marble {
    fn new(start: usize, out: Port, energy: f32, time: f32) -> Marble {
        Marble {
            energy,
            inside: None,
            steps: Vec::new(),
            current: start,
            out,
            entered: None,
            lifted: None,
            bounce: None,
            seen: HashSet::new(),
            moves: 0,
            time,
            held: None,
        }
    }

    /// Ends the way of a marble that waits in the piece it is at.
    fn rest(mut self, board: &Board) -> Run {
        let (time, wait) = self
            .held
            .map_or((self.time, None), |(at, wait)| (at, Some(wait)));
        self.steps.push(Step {
            tile: self.current,
            entered: self.entered,
            left: None,
            flight: false,
            hole: None,
            time: rounded(time),
            waits: wait,
        });
        let kind = board.tiles[self.current].kind.clone();
        Run::ended(Outcome::Rest, self.steps, Some(Stop::Waiting { kind }))
    }

    /// Moves the marble out of its current piece into the next one.
    fn step(
        &mut self,
        board: &Board,
        cat: &Catalogue,
        states: &mut HashMap<usize, i32>,
    ) -> Advance {
        let physics = cat.physics;
        let mut energy = self.energy;
        let mut inside = self.inside;
        let mut steps = std::mem::take(&mut self.steps);
        let mut current = self.current;
        let mut out = self.out;
        let mut entered = self.entered;
        let mut lifted = self.lifted;
        let mut bounce = self.bounce;
        let time = self.time;
        let mut len = TILE_PATH;
        let seen = &mut self.seen;
        macro_rules! moved {
            ($len:expr) => {
                moved!($len, Advance::Moved)
            };
            ($len:expr, $advance:expr) => {{
                let dt = travel_time($len, energy);
                self.energy = energy;
                self.inside = inside;
                self.steps = steps;
                self.current = current;
                self.out = out;
                self.entered = entered;
                self.lifted = lifted;
                self.bounce = bounce;
                self.time = time + dt;
                return $advance;
            }};
        }
        self.moves += 1;
        if self.moves > 400 {
            let from = steps.len().saturating_sub(100);
            let stop = loop_stop(board, &steps[from..]);
            return Advance::Done(Run::ended(Outcome::Looped, steps, stop));
        }
        let mut snapshot: Vec<(usize, i32)> = states.iter().map(|(k, v)| (*k, *v)).collect();
        snapshot.sort_unstable();
        if !seen.insert((current, entered, snapshot)) {
            let from = steps
                .iter()
                .rposition(|s| s.tile == current && s.entered == entered)
                .unwrap_or(0);
            let stop = loop_stop(board, &steps[from..]);
            return Advance::Done(Run::ended(Outcome::Looped, steps, stop));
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
                    hole: None,
                    time: rounded(time),
                    waits: None,
                });
                return Advance::Done(Run::ended(Outcome::Finished, steps, None));
            }
            Port::Middle | Port::Hole(_) => {
                let Some(landing) = fall(board, cat, current, out, states) else {
                    return Advance::Done(Run::ended(Outcome::Dropped, steps, Some(Stop::Fall)));
                };
                steps.push(Step {
                    tile: current,
                    entered,
                    left: None,
                    flight: false,
                    hole: match out {
                        Port::Hole(s) => Some(world_side(s, t.rotation)),
                        _ => None,
                    },
                    time: rounded(time),
                    waits: None,
                });
                match landing {
                    Landing::Through(idx, to) => {
                        current = idx;
                        entered = None;
                        out = to;
                        lifted = None;
                        inside = None;
                        energy = physics.caught;
                        moved!(len);
                    }
                    Landing::Release(idx) => {
                        steps.push(Step {
                            tile: idx,
                            entered: None,
                            left: None,
                            flight: false,
                            hole: None,
                            time: rounded(time),
                            waits: None,
                        });
                        return Advance::Done(Run::ended(Outcome::Released, steps, None));
                    }
                }
            }
            Port::Other => {
                let kind = t.kind.clone();
                return Advance::Done(Run::ended(
                    Outcome::Unmodelled,
                    steps,
                    Some(Stop::NotModelled { kind }),
                ));
            }
        };
        if let Some(drop) = bounce {
            // The mat sends the marble back up a share of the height it fell,
            // and it keeps the speed it flies on with.
            steps.push(Step {
                tile: current,
                entered,
                left: Some(side),
                flight: true,
                hole: None,
                time: rounded(time),
                waits: None,
            });
            let mat = cat
                .get(&t.kind)
                .and_then(|s| s.trampoline.as_ref())
                .map_or(0.0, |m| m.mat);
            let rise = physics.trampoline_keep * drop.max(0.0);
            let apex = t.height as f32 * SMALL_STACKER_HEIGHT + mat + rise;
            let speed = energy.max(0.0).sqrt();
            let range = move |groove: f32| {
                (groove < apex - STEP_TOLERANCE)
                    .then(|| 2.0 * speed * (rise.sqrt() + (apex - groove).sqrt()))
            };
            let Some((land, y, to, state)) = fly(board, cat, t.cell, side, 0.0, 4, &range, states)
            else {
                return Advance::Done(Run::ended(
                    Outcome::Lost,
                    steps,
                    Some(Stop::NothingAttached { side }),
                ));
            };
            if let Some((target, next_state)) = state {
                states.insert(target, next_state);
            }
            len += rail_length(t.cell, board.tiles[land].cell, 0.0) + 2.0 * EXIT_DISTANCE;
            if is_trampoline(cat, land, board) {
                bounce = Some(apex - y);
                inside = None;
            } else {
                bounce = None;
                energy = (energy + apex - y) * physics.landing_keep;
                inside = Some(y);
            }
            lifted = None;
            current = land;
            entered = Some((side + 3) % 6);
            out = to;
            moved!(len);
        }
        let (arrived, waits) = match self.held.take() {
            Some((at, wait)) => (at, Some(wait)),
            None => (time, None),
        };
        steps.push(Step {
            tile: current,
            entered,
            left: Some(side),
            flight: false,
            hole: None,
            time: rounded(arrived),
            waits,
        });

        // A lifted marble leaves high up; a rail on the same side lower down
        // is the way it came in, not the way out.
        let exit_height =
            lifted.or_else(|| exit_heights(cat, t, side).into_iter().reduce(f32::min));
        let link = board.rail_from(
            t.cell,
            side,
            exit_height,
            Some(if lifted.is_some() {
                LIFT_RAIL_TOLERANCE
            } else {
                RAIL_END_TOLERANCE
            }),
        );
        let via_rail = link.map(|l| l.to);
        let (cell, in_side) = via_rail.unwrap_or((neighbour(t.cell, side), (side + 3) % 6));
        let mut leave = match (link, lifted) {
            (_, Some(h)) => Some(h),
            (Some(l), None) => l.from_height.or(exit_height),
            (None, None) => exit_height,
        };
        let on_deck = cat
            .get(&t.kind)
            .is_some_and(|s| s.upper.is_some() || !s.decks.is_empty() || s.hatch.is_some());
        if lifted.is_some() && !on_deck {
            energy = physics.lift;
        } else if let (Some(h), Some(l)) = (inside, leave) {
            energy += h - l;
        }
        if let Some(boost) = cat.get(&t.kind).and_then(|s| s.boost) {
            energy = energy.max(boost);
        }
        energy = energy * physics.tile_keep - physics.tile_friction;
        let facing = board
            .tiles_at(cell)
            .any(|(_, n)| !exit_heights(cat, n, in_side).is_empty());
        let candidates = board.tiles_at(cell).filter_map(|(i, n)| {
            let entries = exit_heights(cat, n, in_side);
            (!entries.is_empty()).then_some((i, n, entries))
        });
        // A launching exit throws the marble up into a higher neighbour; a
        // spring that works once is spent after its first marble.
        let local_out = local_side(side, t.rotation);
        let launch = cat
            .get(&t.kind)
            .and_then(|s| s.launches.iter().find(|l| l.side == local_out))
            .filter(|l| !(l.once && states.get(&current) == Some(&SPRUNG)));
        if launch.is_some_and(|l| l.once) {
            states.insert(current, SPRUNG);
        }
        let rise = launch.map_or(STEP_TOLERANCE, |l| l.rise);
        let mut next = match via_rail {
            Some(_) => {
                let rail_height = link.and_then(|l| l.to_height);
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
        // A lifting arm with nothing to hand the marble to at the top throws
        // it on along the ground.
        let ground = cat
            .get(&t.kind)
            .and_then(|s| s.lifts.iter().find(|l| l.to == local_out))
            .and_then(|l| l.ground)
            .filter(|_| next.is_none() && via_rail.is_none() && lifted.is_some());
        if let Some(ground) = ground {
            let low = t.height as f32 * SMALL_STACKER_HEIGHT + ground;
            let max_drop = MAX_STEP_DOWN as f32 * SMALL_STACKER_HEIGHT + STEP_TOLERANCE;
            leave = Some(low);
            next = board
                .tiles_at(cell)
                .filter_map(|(i, n)| {
                    exit_heights(cat, n, in_side)
                        .into_iter()
                        .filter(|y| (-STEP_TOLERANCE..=max_drop).contains(&(low - y)))
                        .reduce(f32::max)
                        .map(|y| (low - y, i, n, y))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, i, n, y)| (i, n, None, Some(y)));
        }
        let Some((idx, n, forced, arrive)) = next else {
            if let (None, Some(l)) = (via_rail, leave) {
                let range = throw_range(l, energy);
                if let Some((land, y, to, state)) =
                    fly(board, cat, t.cell, side, EXIT_DISTANCE, 3, &range, states)
                {
                    len += CELL_RADIUS * 3f32.sqrt();
                    if let Some(step) = steps.last_mut() {
                        step.flight = true;
                    }
                    if let Some((target, next_state)) = state {
                        states.insert(target, next_state);
                    }
                    if is_trampoline(cat, land, board) {
                        bounce = Some(l - y);
                        inside = None;
                        energy *= physics.landing_keep;
                    } else {
                        energy = (energy + l - y) * physics.landing_keep;
                        inside = Some(y);
                    }
                    lifted = None;
                    current = land;
                    entered = Some((side + 3) % 6);
                    out = to;
                    moved!(len);
                }
            }
            let stop = match (via_rail, facing) {
                (Some(_), _) => Stop::RailEnd,
                (None, true) => Stop::HeightMismatch { side },
                (None, false) => Stop::NothingAttached { side },
            };
            return Advance::Done(Run::ended(Outcome::Lost, steps, Some(stop)));
        };
        match (arrive, leave) {
            (Some(y), Some(l)) => {
                energy += l - y;
                if via_rail.is_some() {
                    let rail = rail_length(t.cell, cell, l - y);
                    len += rail;
                    energy -= physics.rail_friction * rail;
                }
                if energy < 0.0 {
                    // Too slow to climb on, it rolls back. Onto the mat of a
                    // trampoline it bounced off it rolls too slowly to be
                    // thrown again, and stays there.
                    let back = steps
                        .len()
                        .checked_sub(2)
                        .map(|i| (steps[i].tile, steps[i].left));
                    if let Some((mat, over)) = back.filter(|&(b, _)| is_trampoline(cat, b, board)) {
                        steps.push(Step {
                            tile: mat,
                            entered: over,
                            left: None,
                            flight: false,
                            hole: None,
                            time: rounded(time),
                            waits: None,
                        });
                        return Advance::Done(Run::ended(
                            Outcome::Lost,
                            steps,
                            Some(Stop::StuckOnTrampoline {
                                kind: board.tiles[mat].kind.clone(),
                            }),
                        ));
                    }
                    return Advance::Done(Run::ended(
                        Outcome::Lost,
                        steps,
                        Some(Stop::TooSlow { side }),
                    ));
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
        if let Some(throw) = spec
            .throw
            .as_ref()
            .filter(|t| forced.is_none() && t.from == local_side(in_side, n.rotation))
        {
            let side = world_side(throw.to, n.rotation);
            steps.push(Step {
                tile: idx,
                entered: Some(in_side),
                left: Some(side),
                flight: true,
                hole: None,
                time: rounded(time),
                waits: None,
            });
            // A catapult throws once per run; a later marble stays in it.
            if states.get(&idx) == Some(&THROWN) {
                if let Some(step) = steps.last_mut() {
                    step.left = None;
                    step.flight = false;
                }
                let mut run = Run::ended(Outcome::Rest, steps, None);
                run.spent = true;
                return Advance::Done(run);
            }
            states.insert(idx, THROWN);
            let Some((landing, cells, mat)) = thrown(board, cat, idx, side, throw, states) else {
                return Advance::Done(Run::ended(
                    Outcome::Lost,
                    steps,
                    Some(Stop::NothingAttached { side }),
                ));
            };
            match landing {
                Landing::Release(target) => {
                    steps.push(Step {
                        tile: target,
                        entered: None,
                        left: None,
                        flight: false,
                        hole: None,
                        time: rounded(time),
                        waits: None,
                    });
                    return Advance::Done(Run::ended(Outcome::Released, steps, None));
                }
                Landing::Through(target, to) => {
                    current = target;
                    out = to;
                    lifted = None;
                    inside = None;
                    match mat {
                        Some((drop, along)) => {
                            entered = Some((side + 3) % 6);
                            bounce = Some(drop);
                            energy = along;
                        }
                        None => {
                            entered = None;
                            energy = physics.caught;
                        }
                    }
                    moved!(len + cells as f32 * CELL_RADIUS * 3f32.sqrt());
                }
            }
        }
        let fires = forced.is_none()
            && (spec.fires.contains(&local_side(in_side, n.rotation))
                || spec.triggers.contains(&local_side(in_side, n.rotation)));
        let zips = forced.is_none()
            && board.ropes.contains_key(&idx)
            && spec
                .rope
                .as_ref()
                .is_some_and(|r| r.from == local_side(in_side, n.rotation));
        if fires || zips || (forced.is_some() && !spec.releases.is_empty()) {
            // A marble that came in from above entered through no side.
            steps.push(Step {
                tile: idx,
                entered: forced.is_none().then_some(in_side),
                left: None,
                flight: false,
                hole: None,
                time: rounded(time),
                waits: None,
            });
            return Advance::Done(Run::ended(Outcome::Released, steps, None));
        }
        let state = states
            .get(&idx)
            .copied()
            .unwrap_or_else(|| start_state(cat, &board.tiles[idx].kind));
        let base = n.height as f32 * SMALL_STACKER_HEIGHT;
        let local_in = local_side(in_side, n.rotation);
        // A fast marble rolls over a hatch, and on a piece with two levels
        // the height it comes in at decides where it goes.
        let over_hatch = spec.hatch.as_ref().filter(|h| {
            forced.is_none()
                && h.sides.contains(&local_in)
                && energy >= h.speed * h.speed / (2.0 * GRAVITY)
        });
        let deck = arrive.filter(|_| forced.is_none()).and_then(|y| {
            spec.decks
                .iter()
                .find(|d| d.from == local_in && (y - base - d.enter).abs() < SMALL_STACKER_HEIGHT)
        });
        let across = Port::Side((local_in + 3) % 6);
        let options: Vec<Transition> = match forced {
            None if over_hatch.is_some() || arrive.is_some() && !spec.decks.is_empty() => {
                over_hatch
                    .map(|_| across)
                    .or(deck.map(|d| Port::Side(d.to)))
                    .into_iter()
                    .map(|to| Transition {
                        from: Port::Side(local_in),
                        to,
                        switch: None,
                    })
                    .collect()
            }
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
        if options.is_empty() && spec.bounces.contains(&local_in) {
            energy *= physics.bounce_keep;
            current = idx;
            entered = Some(in_side);
            out = Port::Side(local_in);
            lifted = None;
            moved!(len);
        }
        let Some(chosen) = options.first() else {
            steps.push(Step {
                tile: idx,
                entered: Some(in_side),
                left: None,
                flight: false,
                hole: None,
                time: rounded(time),
                waits: None,
            });
            if spec.rests.contains(&local_in) {
                // A folded bridge unfolds under the marble that stays at its end.
                if spec.bridge.as_ref().is_some_and(|b| b.from == local_in) {
                    states.insert(idx, 1);
                }
                let mut run = Run::ended(Outcome::Rest, steps, None);
                run.spent = spec.lifts.iter().any(|l| l.once && l.from == local_in)
                    || spec.bridge.as_ref().is_some_and(|b| b.from == local_in);
                return Advance::Done(run);
            }
            let kind = n.kind.clone();
            return Advance::Done(Run::ended(
                Outcome::Blocked,
                steps,
                Some(Stop::NotModelled { kind }),
            ));
        };
        if let Some((_, new_state)) = chosen.switch {
            states.insert(idx, new_state);
        }
        lifted = spec
            .lifts
            .iter()
            .find(|l| l.from == local_in && chosen.to == Port::Side(l.to))
            .map(|l| base + l.height)
            .or_else(|| spec.upper.filter(|_| chosen.to == across).map(|u| base + u))
            .or_else(|| over_hatch.map(|h| base + h.height))
            .or_else(|| deck.map(|d| base + d.leave));
        current = idx;
        entered = Some(in_side);
        out = chosen.to;
        if spec.hold.is_some() {
            moved!(len, Advance::Held)
        }
        moved!(len)
    }
}

/// Where a marble lands that flies off `cell` towards world side `side`,
/// starting `origin` world units from the cell centre, with nothing to roll
/// into: the highest piece below it, up to `cells` cells on in the direction
/// it flies, that its arc reaches. `range` gives how far the marble flies
/// before it is down at a groove height, or `None` where the arc stays
/// below that height. It lands entering through the side facing back and
/// goes on along that piece's path from there, or along a path out of the
/// side it flies towards. A trampoline takes it on its mat. Returns the
/// piece, its groove or mat height, the port the marble leaves it through
/// and a switch position to set.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn fly(
    board: &Board,
    cat: &Catalogue,
    cell: Cell,
    side: u8,
    origin: f32,
    cells: u32,
    range: &dyn Fn(f32) -> Option<f32>,
    states: &HashMap<usize, i32>,
) -> Option<(usize, f32, Port, Option<(usize, i32)>)> {
    let pitch = CELL_RADIUS * 3f32.sqrt();
    let mut target = cell;
    for k in 1..=cells {
        target = neighbour(target, side);
        // A slow marble drops just past the edge, into the next cell.
        let near = if k == 1 {
            0.0
        } else {
            k as f32 * pitch - origin - pitch / 2.0
        };
        let far = k as f32 * pitch - origin + pitch / 2.0;
        let back = (side + 3) % 6;
        let landing = board
            .tiles_at(target)
            .filter_map(|(i, n)| {
                let spec = cat.get(&n.kind)?;
                let lowest = match &spec.trampoline {
                    Some(t) => t.mat,
                    None => spec.exits.iter().map(|e| e.height).reduce(f32::min)?,
                };
                let groove = n.height as f32 * SMALL_STACKER_HEIGHT + lowest;
                range(groove).map(|r| (i, n, groove, r))
            })
            .max_by(|a, b| a.2.total_cmp(&b.2));
        let clears = range;
        let Some((i, n, groove, range)) = landing else {
            continue;
        };
        if range < near || range > far {
            continue;
        }
        let spec = cat.get(&n.kind)?;
        if spec.trampoline.is_some() {
            return Some((i, groove, trampoline_out(spec, n, side), None));
        }
        // A finish basin keeps whatever comes down in it.
        if spec
            .transitions
            .iter()
            .any(|t| matches!(t.from, Port::Side(_)) && t.to == Port::Outside)
        {
            return Some((i, groove, Port::Outside, None));
        }
        // A catch takes what clears its rim and lets it out through its exit.
        if let Some(c) = spec.catches.first().filter(|_| spec.releases.is_empty()) {
            let rim = n.height as f32 * SMALL_STACKER_HEIGHT + CATCH_RIM;
            return clears(rim)
                .is_some_and(|r| r >= CATCH_RIM_DISTANCE)
                .then_some((i, groove, Port::Side(c.to), None));
        }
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

/// Height of a catch's rim a marble has to clear, above the catch's underside
/// and measured like an exit height, and how far beyond the exit it flies off
/// the rim is. Both come from rolling a ball over the piece's shape.
const CATCH_RIM: f32 = 1.0;
const CATCH_RIM_DISTANCE: f32 = 0.8;

/// The side a trampoline throws a marble on over that arrives flying towards
/// world side `side`: the same way on a flat mat, local side 0 on a tilted
/// one.
fn trampoline_out(spec: &TileSpec, tile: &PlacedTile, side: u8) -> Port {
    match &spec.trampoline {
        Some(t) if t.tilt > 0.0 => Port::Side(0),
        _ => Port::Side(local_side(side, tile.rotation)),
    }
}

fn is_trampoline(cat: &Catalogue, tile: usize, board: &Board) -> bool {
    cat.get(&board.tiles[tile].kind)
        .is_some_and(|s| s.trampoline.is_some())
}

/// Range of a horizontal throw from height `from` with speed `energy` down
/// to `groove`: `2 * sqrt(energy * drop)` world units.
fn throw_range(from: f32, energy: f32) -> impl Fn(f32) -> Option<f32> {
    move |groove| {
        let drop = from - groove;
        (drop > STEP_TOLERANCE).then(|| 2.0 * (energy.max(0.0) * drop).sqrt())
    }
}

/// State a catapult keeps once it has thrown its marble.
const THROWN: i32 = 1;

/// State a one-shot launcher, such as a jumper's spring, keeps once spent.
const SPRUNG: i32 = 1;

/// Gravity in world units per second squared. Speeds in the catalogue are
/// in world units per second, and a speed `v` is worth `v * v / (2 *
/// GRAVITY)` of energy, which is measured as a height.
const GRAVITY: f32 = 9.81;

/// Most cells a thrown marble is followed before it counts as lost.
const MAX_THROW_CELLS: u32 = 16;

/// The way of a thrown marble: the energy of its speed along the ground and
/// upwards, and the world height it turns at.
struct Arc {
    along: f32,
    up: f32,
    apex: f32,
}

impl Arc {
    fn of(origin: &PlacedTile, throw: &Throw, speed: f32) -> Arc {
        let angle = throw.angle.to_radians();
        let energy = |v: f32| v * v / (2.0 * GRAVITY);
        let up = energy(speed * angle.sin());
        Arc {
            along: energy(speed * angle.cos()),
            up,
            apex: origin.height as f32 * SMALL_STACKER_HEIGHT + throw.height + up,
        }
    }

    /// How far the marble flies before it is down at height `groove`, or
    /// `None` where it stays below that.
    fn range(&self, groove: f32) -> Option<f32> {
        (groove < self.apex - STEP_TOLERANCE)
            .then(|| 2.0 * self.along.sqrt() * (self.up.sqrt() + (self.apex - groove).sqrt()))
    }
}

/// Where a catapult at `from` throwing towards world `side` lands its marble:
/// the first cell along the throw where the arc comes down on a piece that
/// takes marbles from above, or on a trampoline. Returns the landing, the
/// number of cells flown and, on a trampoline, how far the marble dropped
/// onto the mat together with the energy of its speed along the ground.
#[allow(clippy::type_complexity)]
fn thrown(
    board: &Board,
    cat: &Catalogue,
    from: usize,
    side: u8,
    throw: &Throw,
    states: &mut HashMap<usize, i32>,
) -> Option<(Landing, u32, Option<(f32, f32)>)> {
    let origin = &board.tiles[from];
    let back = (side + 3) % 6;
    let arc = Arc::of(origin, throw, throw.speed);
    let (along, apex) = (arc.along, arc.apex);
    let pitch = CELL_RADIUS * 3f32.sqrt();
    let mut cell = origin.cell;
    for k in 1..=MAX_THROW_CELLS {
        cell = neighbour(cell, side);
        let (near, far) = (
            k as f32 * pitch - pitch / 2.0,
            k as f32 * pitch + pitch / 2.0,
        );
        let target = board
            .tiles_at(cell)
            .filter_map(|(i, n)| {
                let spec = cat.get(&n.kind)?;
                let takes = spec.trampoline.is_some()
                    || !spec.catches.is_empty()
                    || !spec.releases.is_empty()
                    || spec.transitions.iter().any(|t| t.from == Port::Middle);
                if !takes {
                    return None;
                }
                let lowest = match &spec.trampoline {
                    Some(t) => t.mat,
                    None => spec
                        .exits
                        .iter()
                        .map(|e| e.height)
                        .reduce(f32::min)
                        .unwrap_or(0.0),
                };
                let groove = n.height as f32 * SMALL_STACKER_HEIGHT + lowest;
                let range = arc.range(groove)?;
                (near..=far).contains(&range).then_some((i, n, groove))
            })
            .max_by(|a, b| a.2.total_cmp(&b.2));
        let Some((i, n, groove)) = target else {
            continue;
        };
        let spec = cat.get(&n.kind)?;
        if spec.trampoline.is_some() {
            let to = trampoline_out(spec, n, side);
            return Some((Landing::Through(i, to), k, Some((apex - groove, along))));
        }
        if !spec.releases.is_empty() {
            return Some((Landing::Release(i), k, None));
        }
        let state = states
            .get(&i)
            .copied()
            .unwrap_or_else(|| start_state(cat, &n.kind));
        if let Some(t) = spec.next(Port::Middle, state).first() {
            if let Some((_, next)) = t.switch {
                states.insert(i, next);
            }
            return Some((Landing::Through(i, t.to), k, None));
        }
        let local = local_side(back, n.rotation);
        let catch = spec
            .catches
            .iter()
            .find(|c| c.side == local)
            .or_else(|| spec.catches.first())?;
        return Some((Landing::Through(i, Port::Side(catch.to)), k, None));
    }
    None
}

/// Shares of its speed a catapult's throw may really have, for judging a
/// miss. The app has shown marbles coming down up to a third of a cell beyond
/// where [`thrown`] puts them and none short of it, so this leans to the long
/// side.
const THROW_SHARES: [f32; 4] = [0.975, 1.0, 1.05, 1.1];

/// Pieces a marble from a catapult does not stay on: it hops out of their
/// grooves, or they have none.
fn sheds_thrown(kind: &TileKind) -> bool {
    matches!(
        kind,
        TileKind::Curve
            | TileKind::Cross
            | TileKind::TwoInOneSmallCurveA
            | TileKind::TwoInOneSmallCurveB
            | TileKind::StraightTunnel
            | TileKind::CurveTunnel
            | TileKind::StackerTowerClosed
            | TileKind::StackerTowerOpened
    )
}

/// Whether the catapult `from` clearly throws its marble past everything that
/// could take it: no throw a little shorter or longer comes down on a piece
/// other than those a marble hops off.
pub(crate) fn throw_misses(board: &Board, cat: &Catalogue, from: usize, side: u8) -> bool {
    let origin = &board.tiles[from];
    let Some(throw) = cat.get(&origin.kind).and_then(|s| s.throw.as_ref()) else {
        return false;
    };
    let pitch = CELL_RADIUS * 3f32.sqrt();
    THROW_SHARES.iter().all(|share| {
        let arc = Arc::of(origin, throw, share * throw.speed);
        let mut cell = origin.cell;
        (1..=MAX_THROW_CELLS).all(|k| {
            cell = neighbour(cell, side);
            board.tiles_at(cell).all(|(_, n)| {
                let lowest = cat
                    .get(&n.kind)
                    .and_then(|s| match &s.trampoline {
                        Some(t) => Some(t.mat),
                        None => s.exits.iter().map(|e| e.height).reduce(f32::min),
                    })
                    .unwrap_or(0.0);
                let groove = n.height as f32 * SMALL_STACKER_HEIGHT + lowest;
                let hit = arc
                    .range(groove)
                    .is_some_and(|r| (r - k as f32 * pitch).abs() <= pitch / 2.0);
                !hit || sheds_thrown(&n.kind)
            })
        })
    })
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

/// Why a marble that goes round in circles stops: not at all when a battery
/// driven lift on the circle carries it back up, which runs on the table as
/// long as the batteries last.
fn loop_stop(board: &Board, cycle: &[Step]) -> Option<Stop> {
    let powered = cycle.iter().any(|s| {
        matches!(
            board.tiles[s.tile].kind,
            TileKind::Lever | TileKind::Elevator | TileKind::LiftSmall | TileKind::LiftLarge
        )
    });
    (!powered).then_some(Stop::Loop)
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

/// Whether something is attached to the outlet of start transition `choice`.
/// A builder leaves a gate with nothing attached empty.
fn outlet_attached(
    board: &Board,
    cat: &Catalogue,
    start: usize,
    choice: usize,
    states: &HashMap<usize, i32>,
) -> bool {
    let run = roll(board, cat, start, choice, &mut states.clone());
    let lost_at_once = run.outcome == Outcome::Lost
        && run.steps.len() <= 1
        && matches!(run.stop, Some(Stop::NothingAttached { .. }));
    // A gate whose marble would fly off an open side has nothing attached, so
    // the builder leaves it empty, even when something lies further below.
    let flies_off = run.steps.first().is_some_and(|s| s.flight);
    !(lost_at_once || flies_off)
}

/// Outlets of a starter or spinner that get a marble: those with something
/// attached, in outlet order.
fn attached_outlets(
    board: &Board,
    cat: &Catalogue,
    start: usize,
    states: &HashMap<usize, i32>,
) -> Vec<usize> {
    let Some(spec) = cat.get(&board.tiles[start].kind) else {
        return Vec::new();
    };
    (0..spec.next(Port::Outside, 0).len())
        .filter(|&choice| outlet_attached(board, cat, start, choice, states))
        .collect()
}

/// A marble of the shared simulation with what [`routes`] reports about it.
struct Running {
    marble: Marble,
    /// Switch positions right after this marble's last move.
    after: Option<Vec<(usize, i32)>>,
    start: usize,
    sequence: usize,
    /// Simulation id of the marble whose release set this one free.
    parent: Option<usize>,
}

impl Running {
    /// The end of marble `id`, which waits in a piece for others.
    fn waiting(self, id: usize, board: &Board) -> Ended {
        Ended {
            id,
            start: self.start,
            sequence: self.sequence,
            parent: self.parent,
            time: self.marble.time,
            run: self.marble.rest(board),
        }
    }

    /// The end of marble `id`, which keeps coming back to the piece it is at.
    fn circling(self, id: usize, board: &Board) -> Ended {
        let steps = self.marble.steps;
        let from = steps.iter().rposition(|s| s.tile == self.marble.current);
        let stop = loop_stop(board, &steps[from.unwrap_or(0)..]);
        Ended {
            id,
            start: self.start,
            sequence: self.sequence,
            parent: self.parent,
            time: self.marble.time,
            run: Run::ended(Outcome::Looped, steps, stop),
        }
    }
}

fn sorted_states(states: &HashMap<usize, i32>) -> Vec<(usize, i32)> {
    let mut v: Vec<(usize, i32)> = states.iter().map(|(k, v)| (*k, *v)).collect();
    v.sort_unstable();
    v
}

/// A marble that has stopped, with its simulation id.
struct Ended {
    id: usize,
    start: usize,
    sequence: usize,
    parent: Option<usize>,
    run: Run,
    time: f32,
}

/// What the marbles of one start leave behind for those of the next, besides
/// switch positions.
#[derive(Default)]
struct Kept {
    /// Tiles whose waiting marbles a release has let out.
    released: HashSet<usize>,
    /// Marbles waiting in each tile that holds them, in the order they came.
    held: HashMap<usize, Vec<(usize, Running)>>,
}

impl Kept {
    /// When the last marble that still waits arrived.
    fn last_arrival(&self) -> f32 {
        self.held
            .values()
            .flatten()
            .map(|(_, m)| m.marble.time)
            .fold(0.0, f32::max)
    }

    /// Takes marble `id` into the tile it is at. Returns the marbles that
    /// roll on because of it.
    fn hold(
        &mut self,
        id: usize,
        mut m: Running,
        hold: Hold,
        energy: f32,
    ) -> Vec<(usize, Running)> {
        let now = m.marble.time;
        let waiting = self.held.entry(m.marble.current).or_default();
        let place = waiting.len();
        m.marble.held = Some((now, Wait { place, until: None }));
        waiting.push((id, m));
        if waiting.len() < hold.count {
            return Vec::new();
        }
        let stay = waiting.split_off(waiting.len() - usize::from(hold.keeps_last));
        let mut leaving = std::mem::replace(waiting, stay);
        for (place, (_, m)) in waiting.iter_mut().enumerate() {
            m.marble.held = Some((now, Wait { place, until: None }));
        }
        for (n, (_, m)) in leaving.iter_mut().enumerate() {
            if let Some((_, wait)) = &mut m.marble.held {
                wait.until = Some(id);
            }
            m.marble.time = now + n as f32 * HOLD_GAP;
            m.marble.energy = energy;
            m.marble.seen.clear();
            m.after = None;
        }
        leaving
    }
}

/// How often a marble waits in one piece before it counts as going round in
/// circles. Every marble that comes to the piece changes how many it holds, so
/// positions on the board do not repeat for a single marble.
const HOLD_VISITS: usize = 3;

/// Seconds between marbles that leave a piece together, which roll out in a
/// row.
const HOLD_GAP: f32 = 0.05;

/// Runs `marbles` together on one course. The marble furthest behind in time
/// always moves next, so pieces with state (switches, flips, releases) see
/// marbles in the order they arrive. With `kept` given, a marble that sets
/// off a release lets that release's marbles join the run at the time it
/// arrives; each release lets its marbles out once. A piece that holds
/// marbles keeps them there for marbles of later calls. Without it a marble
/// ends in the first such piece.
fn simulate(
    board: &Board,
    cat: &Catalogue,
    states: &mut HashMap<usize, i32>,
    marbles: Vec<Running>,
    mut kept: Option<&mut Kept>,
    next_id: &mut usize,
) -> Vec<Ended> {
    let mut active: Vec<(usize, Running)> = marbles
        .into_iter()
        .map(|m| {
            *next_id += 1;
            (*next_id - 1, m)
        })
        .collect();
    let mut ended = Vec::new();
    let mut resting: Vec<Resting> = Vec::new();
    let mut revivals = 0;
    while let Some(pos) = (0..active.len())
        .min_by(|&a, &b| active[a].1.marble.time.total_cmp(&active[b].1.marble.time))
    {
        // Another marble may have flipped a switch since this one last
        // moved; positions it saw before then say nothing about a loop.
        let now = sorted_states(states);
        let running = &mut active[pos].1;
        if running.after.as_ref().is_some_and(|a| *a != now) {
            running.marble.seen.clear();
        }
        let from = running.marble.current;
        let advance = running.marble.step(board, cat, states);
        running.after = Some(sorted_states(states));
        let mut run = match advance {
            Advance::Moved => {
                collide(
                    board,
                    &mut active,
                    pos,
                    from,
                    &mut ended,
                    &mut resting,
                    &mut revivals,
                );
                continue;
            }
            Advance::Held => {
                let (id, m) = active.swap_remove(pos);
                let tile = m.marble.current;
                let hold = cat.get(&board.tiles[tile].kind).and_then(|s| s.hold);
                let visits = m.marble.steps.iter().filter(|s| s.tile == tile).count();
                if visits >= HOLD_VISITS {
                    ended.push(m.circling(id, board));
                } else if let (Some(kept), Some(hold)) = (kept.as_deref_mut(), hold) {
                    active.extend(kept.hold(id, m, hold, cat.physics.release));
                    states.insert(tile, kept.held[&tile].len() as i32);
                } else {
                    ended.push(m.waiting(id, board));
                }
                continue;
            }
            Advance::Done(run) => run,
        };
        let (id, m) = active.swap_remove(pos);
        let time = m.marble.time;
        if let (Outcome::Released, Some(kept)) = (run.outcome, kept.as_deref_mut()) {
            let tile = run.steps.last().map(|s| s.tile);
            match tile.filter(|t| kept.released.insert(*t)) {
                Some(tile) => {
                    let placed = &board.tiles[tile];
                    let spec = cat.get(&placed.kind);
                    // A cannon shoots one marble out of the end opposite the
                    // one the arriving marble came in at.
                    let fired = spec.filter(|s| !s.fires.is_empty()).and_then(|s| {
                        let entered = run.steps.last()?.entered?;
                        let local = local_side(entered, placed.rotation);
                        Some((vec![(local + 3) % 6], s.shot.unwrap_or(cat.physics.release)))
                    });
                    let (sides, energy) = fired.unwrap_or_else(|| {
                        (
                            // A marble rolling in keeps the one waiting at
                            // that side from getting out.
                            spec.map(|s| {
                                let blocked = run
                                    .steps
                                    .last()
                                    .and_then(|s| s.entered)
                                    .map(|e| local_side(e, placed.rotation));
                                s.releases
                                    .iter()
                                    .copied()
                                    .filter(|r| Some(*r) != blocked)
                                    .collect()
                            })
                            .unwrap_or_default(),
                            cat.physics.release,
                        )
                    });
                    let mut out: Vec<(usize, u8, f32)> =
                        sides.into_iter().map(|side| (tile, side, time)).collect();
                    // A zipline's weight knocks the marble waiting at the far
                    // end out once it gets there.
                    if let (Some(rope), Some(&end)) =
                        (spec.and_then(|s| s.rope.as_ref()), board.ropes.get(&tile))
                    {
                        out.push((end, rope.out, time + rope.seconds));
                    }
                    for (from, side, at) in out {
                        let marble = Marble::new(from, Port::Side(side), energy, at);
                        active.push((
                            *next_id,
                            Running {
                                marble,
                                after: None,
                                start: from,
                                sequence: 0,
                                parent: Some(id),
                            },
                        ));
                        *next_id += 1;
                    }
                }
                // The release already let its marbles out: this marble only
                // comes to rest in it.
                None if tile.is_some() => run.outcome = Outcome::Rest,
                None => {}
            }
        }
        if let Some(r) = resting_marble(board, cat, states, id, m.marble, &run) {
            resting.push(r);
        }
        ended.push(Ended {
            id,
            start: m.start,
            sequence: m.sequence,
            parent: m.parent,
            run,
            time,
        });
    }
    ended
}

/// Slack when comparing the rough times of two marbles, in seconds.
const MEET_TOLERANCE: f32 = 0.01;

/// Most marbles one course may push back into motion, so marbles pushing
/// each other back and forth cannot go on forever.
const MAX_REVIVALS: usize = 64;

/// A stopped marble that a later marble can push on.
struct Resting {
    id: usize,
    tile: usize,
    /// World side it came into `tile` through.
    entered: Option<u8>,
    /// It lies in a cup, such as a catch, that any arriving marble reaches;
    /// otherwise only a marble coming the same way along its groove hits it.
    cup: bool,
    /// Its state in `tile`, ready to move on through `marble.out`.
    marble: Marble,
}

/// The [`Resting`] form of a marble that stopped with `run`, when another
/// marble could set it going again: one too slow to climb on, which still
/// has its way out, or one resting in a cup that lets marbles out, such as a
/// catch.
fn resting_marble(
    board: &Board,
    cat: &Catalogue,
    states: &HashMap<usize, i32>,
    id: usize,
    mut marble: Marble,
    run: &Run,
) -> Option<Resting> {
    let last = run.steps.last()?;
    match (&run.stop, run.outcome) {
        (Some(Stop::TooSlow { .. }), _) => Some(Resting {
            id,
            tile: marble.current,
            entered: marble.entered,
            cup: false,
            marble,
        }),
        (None, Outcome::Rest) if !run.spent => {
            let tile = last.tile;
            let kind = &board.tiles[tile].kind;
            let state = states
                .get(&tile)
                .copied()
                .unwrap_or_else(|| start_state(cat, kind));
            let to = cat.get(kind)?.next(Port::Middle, state).first()?.to;
            marble.current = tile;
            marble.entered = last.entered;
            marble.out = to;
            marble.lifted = None;
            marble.inside = None;
            Some(Resting {
                id,
                tile,
                entered: last.entered,
                cup: true,
                marble,
            })
        }
        _ => None,
    }
}

/// Ends marble `id` where it stands with a collision with `with`.
fn stop_in_collision(id: usize, m: Running, with: usize, time: f32, ended: &mut Vec<Ended>) {
    let mut steps = m.marble.steps;
    if let Some(last) = steps.last_mut()
        && last.tile == m.marble.current
    {
        last.left = None;
        last.flight = false;
    }
    if steps.last().is_none_or(|s| s.tile != m.marble.current) {
        steps.push(Step {
            tile: m.marble.current,
            entered: m.marble.entered,
            left: None,
            flight: false,
            hole: None,
            time: rounded(m.marble.time),
            waits: None,
        });
    }
    ended.push(Ended {
        id,
        start: m.start,
        sequence: m.sequence,
        parent: m.parent,
        run: Run::ended(Outcome::Lost, steps, Some(Stop::Collision { with })),
        time,
    });
}

/// Checks the marble at `active[pos]`, which just moved from tile `from` into
/// its current tile, against the other marbles on the course.
///
/// Two marbles on one tile or rail at the same time going opposite ways
/// collide and both stop, as in the app. The two other rules are
/// assumptions the app has not confirmed: a marble catching up with a slower
/// one on the same groove hands it its speed and stops, and a marble running
/// into a stopped one that can move on (see [`resting_marble`]) sets it going
/// with its speed and stops in its place.
fn collide(
    board: &Board,
    active: &mut Vec<(usize, Running)>,
    pos: usize,
    from: usize,
    ended: &mut Vec<Ended>,
    resting: &mut Vec<Resting>,
    revivals: &mut usize,
) {
    let x_id = active[pos].0;
    let x = &active[pos].1.marble;
    let (b, t1, into_b, energy) = (x.current, x.time, x.entered, x.energy);
    let left_from = x
        .steps
        .last()
        .filter(|s| s.tile == from && !s.flight)
        .and_then(|s| s.left);
    let out_side = |m: &Marble| match m.out {
        Port::Side(s) => Some(world_side(s, board.tiles[m.current].rotation)),
        _ => None,
    };

    // Head on: the other marble is on the tile this one just crossed, coming
    // in from where this one left, or on the tile this one entered, about to
    // leave towards where this one came from.
    let head_on = active
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != pos)
        .filter(|(_, (_, y))| y.marble.time <= t1 + MEET_TOLERANCE)
        .filter(|(_, (_, y))| {
            let y = &y.marble;
            (left_from.is_some() && y.current == from && y.entered == left_from)
                || (into_b.is_some() && y.current == b && out_side(y) == into_b)
        })
        .min_by_key(|(_, (id, _))| *id)
        .map(|(i, (id, _))| (i, *id));
    if let Some((y_pos, y_id)) = head_on {
        let y_time = active[y_pos].1.marble.time;
        let met_on_from = active[y_pos].1.marble.current == from;
        let (first, second) = if y_pos > pos {
            (y_pos, pos)
        } else {
            (pos, y_pos)
        };
        let a = active.swap_remove(first);
        let b_ = active.swap_remove(second);
        let ((_, mut xm), (_, ym)) = if a.0 == x_id { (a, b_) } else { (b_, a) };
        if met_on_from {
            // This marble stops on the tile it was leaving.
            xm.marble.current = from;
            if let Some(last) = xm.marble.steps.last() {
                xm.marble.entered = last.entered;
            }
        }
        stop_in_collision(x_id, xm, y_id, t1, ended);
        stop_in_collision(y_id, ym, x_id, y_time, ended);
        return;
    }

    // A stopped marble in the way is pushed on.
    if *revivals < MAX_REVIVALS {
        let pushed = resting
            .iter()
            .enumerate()
            .filter(|(_, r)| r.tile == b && (r.cup || (into_b.is_some() && r.entered == into_b)))
            .filter(|(_, r)| {
                ended
                    .iter()
                    .any(|e| e.id == r.id && e.time <= t1 + MEET_TOLERANCE)
            })
            .min_by_key(|(_, r)| r.id)
            .map(|(i, _)| i);
        if let Some(i) = pushed {
            *revivals += 1;
            let r = resting.swap_remove(i);
            let k = ended
                .iter()
                .position(|e| e.id == r.id)
                .expect("a resting marble has ended");
            let e = ended.remove(k);
            let mut marble = r.marble;
            let mut steps = e.run.steps;
            steps.pop();
            marble.steps = steps;
            marble.energy = energy;
            marble.time = t1;
            marble.seen.clear();
            active.push((
                r.id,
                Running {
                    marble,
                    after: None,
                    start: e.start,
                    sequence: e.sequence,
                    parent: e.parent,
                },
            ));
            let (_, xm) = active.swap_remove(pos);
            park(x_id, xm, r.id, t1, ended, resting);
            return;
        }
    }

    // Catching up with a slower marble on the same groove.
    let ahead = active
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != pos)
        .filter(|(_, (_, y))| {
            let y = &y.marble;
            into_b.is_some()
                && y.current == b
                && y.entered == into_b
                && y.time <= t1 + MEET_TOLERANCE
                && y.energy < energy
        })
        .min_by_key(|(_, (id, _))| *id)
        .map(|(i, (id, _))| (i, *id));
    if let Some((y_pos, y_id)) = ahead {
        active[y_pos].1.marble.energy = energy;
        let (_, xm) = active.swap_remove(pos);
        park(x_id, xm, y_id, t1, ended, resting);
    }
}

/// Stops marble `id` after it handed its speed to `with`, keeping it ready to
/// be pushed on itself.
fn park(
    id: usize,
    m: Running,
    with: usize,
    time: f32,
    ended: &mut Vec<Ended>,
    resting: &mut Vec<Resting>,
) {
    let marble = Marble {
        energy: m.marble.energy,
        inside: m.marble.inside,
        steps: Vec::new(),
        current: m.marble.current,
        out: m.marble.out,
        entered: m.marble.entered,
        lifted: m.marble.lifted,
        bounce: m.marble.bounce,
        seen: HashSet::new(),
        moves: m.marble.moves,
        time: m.marble.time,
        held: None,
    };
    resting.push(Resting {
        id,
        tile: marble.current,
        entered: marble.entered,
        cup: false,
        marble,
    });
    stop_in_collision(id, m, with, time, ended);
}

/// The marbles one start sends off, sharing the switch positions in
/// `states`. A starter or spinner lets one marble out of each outlet that has
/// something attached, all at the same moment. Other starts release marbles
/// one after another through the outlet whose first marble gets furthest, as
/// in [`marble_sequence`]. Releases are not followed.
pub fn start_marbles(
    board: &Board,
    cat: &Catalogue,
    start: usize,
    states: &mut HashMap<usize, i32>,
) -> Vec<Run> {
    let Some(spec) = cat.get(&board.tiles[start].kind) else {
        return Vec::new();
    };
    if one_marble_per_outlet(&board.tiles[start].kind) {
        let marbles = starter_marbles(board, cat, start, states, 0.0);
        let mut ended = simulate(board, cat, states, marbles, None, &mut 0);
        ended.sort_by_key(|e| e.sequence);
        return ended.into_iter().map(|e| e.run).collect();
    }
    let choices = spec.next(Port::Outside, 0).len();
    match best_choice(board, cat, start, choices) {
        Some(choice) => marble_sequence(board, cat, start, choice, states),
        None => Vec::new(),
    }
}

/// One marble per attached outlet of a starter or spinner, all leaving at
/// `time`.
fn starter_marbles(
    board: &Board,
    cat: &Catalogue,
    start: usize,
    states: &HashMap<usize, i32>,
    time: f32,
) -> Vec<Running> {
    let starts = cat
        .get(&board.tiles[start].kind)
        .map(|s| {
            s.next(Port::Outside, 0)
                .into_iter()
                .map(|t| t.to)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    attached_outlets(board, cat, start, states)
        .into_iter()
        .enumerate()
        .map(|(sequence, choice)| Running {
            marble: Marble::new(start, starts[choice], cat.physics.start, time),
            after: None,
            start,
            sequence,
            parent: None,
        })
        .collect()
}

/// The marbles of every start, as they run. Starts are pressed one after
/// another in tile order, each once the marbles of the one before have all
/// stopped. A starter or spinner lets all its marbles go at once and they
/// share the course in the order they arrive at pieces; other starts release
/// marbles one after another as in [`marble_sequence`]. Switch positions carry
/// over throughout. Marbles a release lets out join when the marble that sets
/// it off arrives, and are listed right after it. Tile indices refer to
/// `board.tiles`.
pub fn routes(board: &Board, cat: &Catalogue) -> Vec<(usize, Run)> {
    let mut kept = Kept::default();
    let mut states: HashMap<usize, i32> = HashMap::new();
    let mut ended: Vec<Ended> = Vec::new();
    let mut next_id = 0;
    let mut clock = 0.0f32;
    let starts: Vec<usize> = (0..board.tiles.len())
        .filter(|&i| cat.get(&board.tiles[i].kind).is_some_and(|s| s.is_start()))
        .collect();
    for start in starts {
        let kind = &board.tiles[start].kind;
        let batch = if one_marble_per_outlet(kind) {
            let marbles = starter_marbles(board, cat, start, &states, clock);
            simulate(
                board,
                cat,
                &mut states,
                marbles,
                Some(&mut kept),
                &mut next_id,
            )
        } else {
            let choices = cat.get(kind).map_or(0, |s| s.next(Port::Outside, 0).len());
            let Some(choice) = best_choice(board, cat, start, choices) else {
                continue;
            };
            let to = cat.get(kind).unwrap().next(Port::Outside, 0)[choice].to;
            let mut seen = HashSet::new();
            let mut batch = Vec::new();
            let mut sequence = 0;
            while sequence < MAX_MARBLES_PER_START
                && seen.insert(switch_snapshot(board, cat, &states))
            {
                let marble = Running {
                    marble: Marble::new(start, to, cat.physics.start, clock),
                    after: None,
                    start,
                    sequence,
                    parent: None,
                };
                let part = simulate(
                    board,
                    cat,
                    &mut states,
                    vec![marble],
                    Some(&mut kept),
                    &mut next_id,
                );
                clock = part.iter().map(|e| e.time).fold(clock, f32::max);
                clock = clock.max(kept.last_arrival());
                batch.extend(part);
                sequence += 1;
            }
            batch
        };
        clock = batch.iter().map(|e| e.time).fold(clock, f32::max);
        clock = clock.max(kept.last_arrival());
        ended.extend(batch);
    }
    let waiting = kept.held.into_values().flatten();
    ended.extend(waiting.map(|(id, m)| m.waiting(id, board)));
    let mut runs = order_runs(ended);
    classify_rests(board, &mut runs);
    runs
}

/// Lists marbles in the order they were set off, each release's marbles right
/// after the marble that freed them, and points `released_by` at positions in
/// that list.
fn order_runs(mut ended: Vec<Ended>) -> Vec<(usize, Run)> {
    ended.sort_by_key(|e| e.id);
    let mut children: HashMap<usize, Vec<usize>> = HashMap::new();
    for (i, e) in ended.iter().enumerate() {
        if let Some(p) = e.parent {
            children.entry(p).or_default().push(i);
        }
    }
    let mut order = Vec::new();
    let mut stack: Vec<usize> = (0..ended.len())
        .filter(|&i| ended[i].parent.is_none())
        .rev()
        .collect();
    while let Some(i) = stack.pop() {
        order.push(i);
        if let Some(kids) = children.get(&ended[i].id) {
            stack.extend(kids.iter().rev());
        }
    }
    let position: HashMap<usize, usize> = order
        .iter()
        .enumerate()
        .map(|(pos, &i)| (ended[i].id, pos))
        .collect();
    let mut slots: Vec<Option<Ended>> = ended.into_iter().map(Some).collect();
    order
        .into_iter()
        .map(|i| {
            let e = slots[i].take().expect("each marble listed once");
            let mut run = e.run;
            run.sequence = e.sequence;
            run.released_by = e.parent.map(|p| position[&p]);
            if let Some(Stop::Collision { with }) = &mut run.stop
                && let Some(p) = position.get(with)
            {
                *with = *p;
            }
            for wait in run.steps.iter_mut().filter_map(|s| s.waits.as_mut()) {
                wait.until = wait.until.map(|id| position[&id]);
            }
            (e.start, run)
        })
        .collect()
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
        // Marbles left over in a piece that holds some are no fault once the
        // others have reached every finish there is.
        if run.waits() {
            if all_reached && !finishes.is_empty() {
                run.stop = None;
            }
            continue;
        }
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

    fn first_way(kind: TileKind) -> Port {
        let spec = Catalogue::shared().get(&kind).expect("switch in catalogue");
        spec.next(Port::Side(0), spec.start_state)[0].to
    }

    #[test]
    fn a_left_switch_first_sends_a_marble_out_of_local_side_4() {
        assert_eq!(first_way(TileKind::SwitchLeft), Port::Side(4));
    }

    #[test]
    fn a_right_switch_first_sends_a_marble_out_of_local_side_2() {
        assert_eq!(first_way(TileKind::SwitchRight), Port::Side(2));
    }

    #[test]
    fn a_tunnel_switch_starts_like_a_left_switch() {
        assert_eq!(first_way(TileKind::SwitchTunnel), Port::Side(4));
    }

    #[test]
    fn a_spinner_lets_marbles_out_only_where_something_is_attached() {
        // A goal basin sits beside one of the spinner's six sides; the other
        // five open onto nothing, or the air above the table.
        let b = board(vec![
            tile(TileKind::Spinner, (0, 0), 0, 4),
            tile(TileKind::GoalBasin, (0, -1), 3, 4),
        ]);
        let runs = routes(&b, Catalogue::shared());
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].1.outcome, Outcome::Finished);
    }

    #[test]
    fn a_marble_drops_through_stacked_skytrax_catch_drops_into_a_catch() {
        // A starter feeds a SkyTrax multi catch drop; the marble falls
        // through a second one below into a classic catch, which sends it
        // to a goal basin.
        let b = board(vec![
            tile(TileKind::Starter, (0, -1), 1, 10),
            tile(TileKind::KstMultiCatchDrop, (0, 0), 1, 10),
            tile(TileKind::KstMultiCatchDrop, (0, 0), 3, 6),
            tile(TileKind::Catch, (0, 0), 0, 0),
            tile(TileKind::GoalBasin, (0, -1), 1, 0),
        ]);
        let runs = routes(&b, Catalogue::shared());
        let (_, run) = runs
            .iter()
            .find(|(_, r)| r.steps.iter().any(|s| s.tile == 1))
            .expect("a marble reaches the catch drop");
        let tiles: Vec<usize> = run.steps.iter().map(|s| s.tile).collect();
        assert!(tiles.windows(3).any(|w| w == [1, 2, 3]), "{tiles:?}");
        assert_eq!(run.outcome, Outcome::Finished);
    }

    /// Side a marble leaves `kind` by, unrotated, after coming in at `from`.
    fn way(kind: &TileKind, from: Port) -> Option<Port> {
        let spec = Catalogue::shared().get(kind)?;
        spec.next(from, 0).first().map(|t| t.to)
    }

    #[test]
    fn spirals_lead_a_marble_round_to_their_hole() {
        use Port::{Hole, Side};
        use TileKind::*;
        type Ways = [(Port, Port)];
        let left: [(TileKind, TileKind, &Ways, &[u8]); 4] = [
            (
                KstSpiral120CatchDropCatchL,
                KstSpiral120CatchDropCatchR,
                &[
                    (Side(1), Hole(1)),
                    (Side(3), Hole(5)),
                    (Hole(0), Side(0)),
                    (Hole(2), Side(2)),
                ],
                &[0, 2, 4, 5],
            ),
            (
                KstSpiral180CatchDropL,
                KstSpiral180CatchDropR,
                &[(Side(2), Hole(2)), (Side(3), Hole(0)), (Hole(1), Side(1))],
                &[0, 1, 4, 5],
            ),
            (
                KstSpiral240CatchL,
                KstSpiral240CatchR,
                &[(Side(3), Hole(1)), (Hole(2), Side(2))],
                &[0, 1, 2, 4, 5],
            ),
            (
                KstSpiral300L,
                KstSpiral300R,
                &[(Side(3), Hole(2))],
                &[0, 1, 2, 4, 5],
            ),
        ];
        let mirrored = |p: Port| match p {
            Side(s) => Side((6 - s) % 6),
            Hole(s) => Hole((6 - s) % 6),
            p => p,
        };
        for (l, r, ways, closed) in left {
            for (from, to) in ways {
                assert_eq!(way(&l, *from), Some(*to), "{l:?}");
                assert_eq!(way(&r, mirrored(*from)), Some(mirrored(*to)), "{r:?}");
            }
            for s in closed {
                assert!(way(&l, Side(*s)).is_none(), "{l:?} {s}");
                assert!(way(&r, mirrored(Side(*s))).is_none(), "{r:?} {s}");
            }
        }
    }

    /// A marble in a spiral over `below`, turned by `rotation`: the steps of
    /// its way and how it ends.
    fn spiral_over(below: TileKind, rotation: i32) -> Run {
        let b = board(vec![
            tile(TileKind::KstSpiral240CatchL, (0, 0), 0, 8),
            tile(below, (0, 0), rotation, 4),
            tile(TileKind::KstMultiCatcher, (0, 0), 0, 0),
        ]);
        let mut states = HashMap::new();
        roll_from(&b, Catalogue::shared(), 0, Port::Hole(1), 1.0, &mut states)
    }

    #[test]
    fn a_hole_has_to_be_over_a_landing_spot() {
        // The hole is at world side 1, and so is the landing spot of a curve
        // catch turned by five.
        let run = spiral_over(TileKind::KstCurveCatch, 5);
        assert_eq!(run.steps[0].hole, Some(1));
        assert_eq!((run.steps[1].tile, run.steps[1].left), (1, Some(1)));
        let run = spiral_over(TileKind::KstCurveCatch, 4);
        assert_eq!(run.outcome, Outcome::Dropped);
        // Hole over hole: on into the piece below.
        let run = spiral_over(TileKind::KstMultiCatchDrop, 0);
        let tiles: Vec<usize> = run.steps.iter().map(|s| s.tile).collect();
        assert_eq!(tiles, [0, 1, 2]);
        assert_eq!(run.steps[2].left, Some(3));
        // One turn on, the marble hits a landing spot.
        let run = spiral_over(TileKind::KstMultiCatchDrop, 1);
        assert_eq!((run.steps[1].tile, run.steps[1].left), (1, Some(1)));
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

    /// Rolls a marble into `kind` at the origin, unrotated, through world side
    /// `side` from a cross `height` small stackers up, and returns the side
    /// it leaves the piece through and its height there.
    fn roll_into(
        kind: TileKind,
        side: u8,
        height: i32,
        energy: f32,
        states: &mut HashMap<usize, i32>,
    ) -> (Run, Option<u8>) {
        let out = (side + 3) % 6;
        let b = board(vec![
            tile(
                TileKind::Cross,
                neighbour((0, 0), side),
                i32::from(6 - out) % 6,
                height,
            ),
            tile(kind, (0, 0), 0, 0),
        ]);
        let run = roll_from(&b, Catalogue::shared(), 0, Port::Side(0), energy, states);
        let left = run.steps.iter().find(|s| s.tile == 1).and_then(|s| s.left);
        (run, left)
    }

    #[test]
    fn a_splitter_drops_slow_marbles_to_alternating_sides() {
        let mut states = HashMap::new();
        for (side, expected) in [(1, 0), (4, 3), (2, 0), (5, 3)] {
            let (_, left) = roll_into(TileKind::Splitter, side, 7, 1.2, &mut states);
            assert_eq!(left, Some(expected), "in at {side}");
        }
    }

    #[test]
    fn a_fast_marble_rolls_over_a_splitters_hatch() {
        // It leaves the hatch as it was for the next marble.
        let mut states = HashMap::new();
        for (side, energy, expected) in [(1, 8.0, 4), (1, 1.2, 0), (2, 8.0, 5), (2, 1.2, 3)] {
            let (_, left) = roll_into(TileKind::Splitter, side, 7, energy, &mut states);
            assert_eq!(left, Some(expected), "in at {side} with {energy}");
        }
        // Level with the upper lane a neighbour takes it.
        let b = board(vec![
            tile(TileKind::Cross, (0, -1), 3, 7),
            tile(TileKind::Splitter, (0, 0), 1, 0),
            tile(TileKind::GoalBasin, (0, 1), 0, 7),
        ]);
        let run = roll_from(
            &b,
            Catalogue::shared(),
            0,
            Port::Side(0),
            8.0,
            &mut HashMap::new(),
        );
        assert_eq!(run.outcome, Outcome::Finished);
    }

    #[test]
    fn a_helix_leads_a_marble_down_and_straight_on() {
        for side in 0..6 {
            let (_, left) = roll_into(TileKind::Helix, side, 7, 1.2, &mut HashMap::new());
            assert_eq!(left, Some((side + 3) % 6), "in at {side} above");
            let (_, left) = roll_into(TileKind::Helix, side, 0, 1.2, &mut HashMap::new());
            assert_eq!(left, Some(side), "in at {side} below rolls back out");
        }
    }

    /// Three marbles, each from its own starter beside `kind`, through the
    /// given world sides and heights: where each one is let out, if it is.
    fn three_into(kind: TileKind, ways: [(u8, i32); 3]) -> Vec<(Run, Option<u8>)> {
        let mut tiles = vec![tile(kind, (0, 0), 0, 0)];
        for (side, height) in ways {
            let rotation = i32::from(6 - (side + 3) % 6) % 6;
            tiles.push(tile(
                TileKind::Starter,
                neighbour((0, 0), side),
                rotation,
                height,
            ));
        }
        routes(&board(tiles), Catalogue::shared())
            .into_iter()
            .map(|(_, r)| {
                let left = r.steps.iter().find(|s| s.tile == 0).and_then(|s| s.left);
                (r, left)
            })
            .collect()
    }

    #[test]
    fn a_marble_waits_in_a_carousel_until_the_next_turns_it() {
        // The second marble is on the other level.
        let runs = three_into(TileKind::CarouselSameExits, [(0, 1), (2, 8), (4, 1)]);
        let left: Vec<_> = runs.iter().map(|(_, left)| *left).collect();
        assert_eq!(left, [Some(5), Some(1), None]);
        let until = |n: usize| runs[n].0.steps[1].waits.and_then(|w| w.until);
        assert_eq!((until(0), until(1), until(2)), (Some(1), Some(2), None));
        assert_eq!(runs[2].0.outcome, Outcome::Rest);
        assert!(runs[2].0.waits());
        // It came to the carousel before the marble that pushes it on.
        assert!(runs[0].0.steps[1].time < runs[1].0.steps[1].time);
    }

    /// Marbles of a dome starter that rolls them into a tip tube beside it,
    /// over a finish.
    fn into_tip_tube(marbles: &mut Kept, times: usize) -> Vec<Ended> {
        let b = board(vec![
            tile(TileKind::Cross, neighbour((0, 0), 1), 2, 2),
            tile(TileKind::TipTube, (0, 0), 0, 0),
            tile(TileKind::GoalBasin, neighbour((0, 0), 0), 3, 0),
        ]);
        let mut next_id = marbles.held.values().map(Vec::len).sum();
        let mut ended = Vec::new();
        for n in 0..times {
            let marble = Running {
                marble: Marble::new(0, Port::Side(0), 1.2, n as f32),
                after: None,
                start: 0,
                sequence: n,
                parent: None,
            };
            ended.extend(simulate(
                &b,
                Catalogue::shared(),
                &mut HashMap::new(),
                vec![marble],
                Some(marbles),
                &mut next_id,
            ));
        }
        ended
    }

    #[test]
    fn a_tip_tube_lets_three_marbles_out_together_and_starts_again() {
        let mut kept = Kept::default();
        assert!(into_tip_tube(&mut kept, 2).is_empty(), "two wait in it");
        let ended = into_tip_tube(&mut kept, 1);
        assert_eq!(ended.len(), 3);
        assert!(ended.iter().all(|e| e.run.outcome == Outcome::Finished));
        assert!(into_tip_tube(&mut kept, 2).is_empty(), "it is empty again");
    }

    #[test]
    fn a_carousel_turns_a_marble_one_side_on_the_deck_it_came_in_on() {
        // The entries are one small stacker higher than the exits.
        let way = |kind: TileKind, side: u8, height: i32| {
            let other = (side + 2) % 6;
            three_into(kind, [(side, height), (other, height), (side, height)])
        };
        for (side, expected) in [(0, 5), (2, 1), (4, 3)] {
            for height in [1, 8] {
                let left = way(TileKind::CarouselSameExits, side, height)[0].1;
                assert_eq!(left, Some(expected), "in at {side}, {height} up");
            }
        }
        assert_eq!(way(TileKind::CarouselOffsetExits, 1, 8)[0].1, Some(0));
        assert_eq!(way(TileKind::CarouselOffsetExits, 2, 1)[0].1, Some(1));
        let (run, _) = roll_into(
            TileKind::CarouselOffsetExits,
            1,
            0,
            1.2,
            &mut HashMap::new(),
        );
        assert_eq!(run.outcome, Outcome::Blocked, "an exit takes no marble in");
    }

    #[test]
    fn a_dipper_scoops_a_marble_down_to_the_side_it_is_named_for() {
        for (kind, expected) in [(TileKind::DipperLeft, 2), (TileKind::DipperRight, 0)] {
            let (_, left) = roll_into(kind, 1, 7, 1.2, &mut HashMap::new());
            assert_eq!(left, Some(expected));
        }
    }

    #[test]
    fn a_marble_rolling_into_a_splash_frees_the_two_marbles_at_the_other_sides() {
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 0),
            tile(TileKind::Splash, (0, -1), 1, 0),
        ]);
        // World side 3 of the splash is its local side 4.
        let runs = routes(&b, Catalogue::shared());
        assert_eq!(runs[0].1.outcome, Outcome::Released);
        let mut freed: Vec<u8> = runs
            .iter()
            .filter(|(_, r)| r.released_by == Some(0))
            .filter_map(|(_, r)| r.steps[0].left)
            .collect();
        freed.sort_unstable();
        assert_eq!(freed, vec![1, 5]);
    }

    #[test]
    fn a_marble_falling_into_a_finish_basin_finishes_from_any_side() {
        for rotation in 0..6 {
            let b = board(vec![
                tile(TileKind::Cross, (0, 0), 0, 6),
                tile(TileKind::GoalBasin, (0, -1), rotation, 0),
            ]);
            let mut states = HashMap::new();
            let run = roll_from(&b, Catalogue::shared(), 0, Port::Side(0), 1.2, &mut states);
            assert_eq!(run.outcome, Outcome::Finished, "rotation {rotation}");
        }
    }

    #[test]
    fn a_catch_takes_what_clears_its_rim() {
        let caught = |height, energy| {
            let b = board(vec![
                tile(TileKind::Cross, (0, 0), 0, height),
                tile(TileKind::Catch, (0, -1), 0, 0),
            ]);
            let mut states = HashMap::new();
            let run = roll_from(
                &b,
                Catalogue::shared(),
                0,
                Port::Side(0),
                energy,
                &mut states,
            );
            run.steps.iter().any(|s| s.tile == 1)
        };
        assert!(caught(4, 1.2));
        assert!(caught(5, 0.4));
        assert!(!caught(4, 0.1), "a slow marble drops onto the rim");
        assert!(!caught(2, 1.2), "too low to clear the rim");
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

    #[test]
    fn a_lever_lifts_a_marble_to_the_piece_at_its_top() {
        // The starter rolls into the lever (local 3), and the goal waits at
        // the top of its arm (local 0), eight small stackers up.
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 1),
            tile(TileKind::Lever, (0, -1), 0, 0),
            tile(TileKind::GoalRail, (0, -2), 3, 8),
        ]);
        let run = roll(&b, Catalogue::shared(), 0, 0, &mut HashMap::new());
        assert_eq!(run.outcome, Outcome::Finished);
        let tiles: Vec<usize> = run.steps.iter().map(|s| s.tile).collect();
        assert_eq!(tiles, vec![0, 1, 2]);
    }

    #[test]
    fn a_lever_with_nothing_at_its_top_throws_the_marble_on_along_the_ground() {
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 1),
            tile(TileKind::Lever, (0, -1), 0, 0),
            tile(TileKind::GoalRail, (0, -2), 3, 0),
        ]);
        let run = roll(&b, Catalogue::shared(), 0, 0, &mut HashMap::new());
        assert_eq!(run.outcome, Outcome::Finished);
        let tiles: Vec<usize> = run.steps.iter().map(|s| s.tile).collect();
        assert_eq!(tiles, vec![0, 1, 2]);
    }

    #[test]
    fn a_marble_hitting_a_zipline_start_frees_the_marble_at_its_end() {
        use crate::app::placement::PlacedTile as Placed;
        use std::collections::BTreeMap;
        // The starter rolls into the zipline start (local 0). Its rope runs
        // four cells the other way to the end, whose exit faces a goal basin.
        let placed = |kind, cell: [i32; 2], rotation, level| Placed {
            kind,
            cell,
            level,
            stackers: 0,
            rotation,
            retainer: None,
            holder: 0,
        };
        let tiles = vec![
            placed(TileKind::Starter, [0, 0], 0, 1),
            placed(TileKind::ZiplineStart, [0, -1], 3, 0),
            placed(TileKind::ZiplineEnd, [0, -5], 0, 0),
            placed(TileKind::GoalBasin, [0, -6], 1, 0),
        ];
        let ropes = crate::app::scene::ropes(&tiles, Catalogue::shared());
        assert_eq!(ropes.len(), 1);
        assert_eq!((ropes[0].start, ropes[0].end), (1, 2));
        let scene = Scene {
            version: crate::app::scene::SCENE_VERSION,
            layers: Vec::new(),
            tiles,
            pillars: Vec::new(),
            walls: Vec::new(),
            rails: Vec::new(),
            connectors: Vec::new(),
            exits: BTreeMap::new(),
            grooves: BTreeMap::new(),
            spans: Vec::new(),
            ropes,
        };
        let runs = routes(&Board::from_scene(&scene), Catalogue::shared());
        let (_, trigger) = &runs[0];
        assert_eq!(trigger.outcome, Outcome::Released);
        assert_eq!(trigger.steps.last().map(|s| s.tile), Some(1));
        let (start, freed) = &runs[1];
        assert_eq!(*start, 2);
        assert_eq!(freed.released_by, Some(0));
        assert_eq!(freed.outcome, Outcome::Finished);
        let hit = trigger.steps.last().unwrap().time;
        assert!(freed.steps[0].time >= hit + 1.0, "{:?}", freed.steps);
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
    fn a_cannon_keeps_its_marble_and_shoots_a_fast_one_out_the_far_end() {
        // A rail climbs from the cannon's far end to a goal five small
        // stackers up, a climb no rolling marble makes but a shot one does.
        let mut b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 1),
            tile(TileKind::Cannon, (0, -1), 3, 0),
            tile(TileKind::GoalRail, (0, -3), 3, 5),
        ]);
        let (low, high) = (((0, -1), 0), ((0, -3), 3));
        b.add_rail(
            low,
            Some(0.27),
            high,
            Some(5.0 * SMALL_STACKER_HEIGHT + 0.27),
        );
        let runs = routes(&b, Catalogue::shared());
        let (_, trigger) = &runs[0];
        assert_eq!(trigger.outcome, Outcome::Released);
        assert_eq!(trigger.steps.last().map(|s| s.tile), Some(1));
        let shot = runs
            .iter()
            .map(|(_, r)| r)
            .find(|r| r.released_by == Some(0))
            .expect("the cannon shoots a marble");
        assert_eq!(shot.outcome, Outcome::Finished);
    }

    #[test]
    fn a_marble_rolling_into_a_volcano_lets_three_marbles_out() {
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 1),
            tile(TileKind::Volcano, (0, -1), 3, 0),
        ]);
        let runs = routes(&b, Catalogue::shared());
        let (_, trigger) = &runs[0];
        assert_eq!(trigger.outcome, Outcome::Released);
        assert_eq!(trigger.steps.last().map(|s| s.tile), Some(1));
        let freed = runs
            .iter()
            .filter(|(_, r)| r.released_by == Some(0))
            .count();
        assert_eq!(freed, 3);
    }

    #[test]
    fn a_turntable_lets_a_marble_straight_across_its_top_lane_and_stays_put() {
        let mut states = HashMap::new();
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 4),
            tile(TileKind::Turntable, (0, -1), 3, 0),
        ]);
        let cat = Catalogue::shared();
        let run = roll(&b, cat, 0, 0, &mut states);
        let crossed = run.steps.iter().find(|s| s.tile == 1).expect("reaches it");
        assert_eq!((crossed.entered, crossed.left), (Some(3), Some(0)));
        assert_eq!(states.get(&1).copied().unwrap_or(0), 0);
    }

    #[test]
    fn a_turntable_drops_a_marble_one_side_on_and_turns_its_top_lane() {
        let cat = Catalogue::shared();
        let spec = cat.get(&TileKind::Turntable).expect("turntable");
        let out = |from: u8, state: i32| {
            let t = spec.next(Port::Side(from), state)[0];
            (t.to, t.switch.map(|(_, next)| next))
        };
        assert_eq!(out(0, 0), (Port::Side(3), Some(0)));
        assert_eq!(out(1, 0), (Port::Side(2), Some(1)));
        // Straight from 5 to 2 before a drop through 0, from 0 to 3 after.
        assert_eq!(out(5, 2), (Port::Side(2), Some(2)));
        assert_eq!(out(0, 2), (Port::Side(1), Some(0)));
        assert_eq!(out(0, 0).0, Port::Side(3));
    }

    #[test]
    fn a_fired_cannon_keeps_the_next_marble() {
        // A second starter rolls a marble into the far end after the first
        // marble has fired the cannon.
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 1),
            tile(TileKind::Cannon, (0, -1), 3, 0),
            tile(TileKind::Starter, (0, -2), 3, 1),
        ]);
        let runs = routes(&b, Catalogue::shared());
        let second = runs
            .iter()
            .find(|(start, r)| *start == 2 && r.released_by.is_none())
            .map(|(_, r)| r)
            .expect("the second starter sends a marble");
        assert_eq!(second.outcome, Outcome::Rest);
        assert_eq!(second.steps.last().map(|s| s.tile), Some(1));
    }

    #[test]
    fn trampolines_throw_a_marble_on_from_one_to_the_next() {
        // A marble rolls off a raised starter onto a row of trampolines, each
        // a cell on and a little lower, and the last one throws it into a
        // goal basin.
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 12),
            tile(TileKind::Trampolin0, (0, -1), 0, 4),
            tile(TileKind::Trampolin0, (0, -2), 0, 3),
            tile(TileKind::Trampolin0, (0, -3), 0, 1),
            tile(TileKind::GoalBasin, (0, -4), 3, 0),
        ]);
        let run = roll(&b, Catalogue::shared(), 0, 0, &mut HashMap::new());
        let tiles: Vec<usize> = run.steps.iter().map(|s| s.tile).collect();
        assert_eq!(tiles, vec![0, 1, 2, 3, 4]);
        assert_eq!(run.outcome, Outcome::Finished);
        assert!(run.steps[1..4].iter().all(|s| s.flight));
    }

    #[test]
    fn a_tilted_trampoline_throws_over_its_low_side() {
        // The marble arrives flying towards world side 0, and the tilted mat,
        // turned to face world side 2, sends it that way instead.
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 12),
            tile(TileKind::Trampolin1, (0, -1), 4, 4),
            tile(TileKind::GoalBasin, neighbour((0, -1), 2), 1, 0),
        ]);
        let run = roll(&b, Catalogue::shared(), 0, 0, &mut HashMap::new());
        let tiles: Vec<usize> = run.steps.iter().map(|s| s.tile).collect();
        assert_eq!(tiles, vec![0, 1, 2]);
        assert_eq!(run.steps[1].left, Some(2));
    }

    fn catapult_board() -> Board {
        // The catapult throws over its back, three cells on, into a catch four
        // small stackers up that lets the marble out towards a goal.
        board(vec![
            tile(TileKind::Starter, (0, 0), 0, 1),
            tile(TileKind::Catapult, (0, -1), 3, 0),
            tile(TileKind::Catch, (0, -4), 0, 4),
            tile(TileKind::GoalRail, (0, -5), 3, 4),
        ])
    }

    #[test]
    fn a_catapult_throws_its_marble_into_a_catch() {
        let run = roll(
            &catapult_board(),
            Catalogue::shared(),
            0,
            0,
            &mut HashMap::new(),
        );
        assert_eq!(run.outcome, Outcome::Finished);
        let tiles: Vec<usize> = run.steps.iter().map(|s| s.tile).collect();
        assert_eq!(tiles, vec![0, 1, 2, 3]);
        assert!(run.steps[1].flight);
    }

    #[test]
    fn a_catapult_throws_once() {
        let b = catapult_board();
        let mut states = HashMap::new();
        roll(&b, Catalogue::shared(), 0, 0, &mut states);
        let second = roll(&b, Catalogue::shared(), 0, 0, &mut states);
        assert_eq!(second.outcome, Outcome::Rest);
        assert!(second.spent);
        assert_eq!(second.steps.last().map(|s| s.tile), Some(1));
    }

    #[test]
    fn a_jumper_springs_for_its_first_marble_only() {
        // The goal sits seven small stackers above the jumper's far side.
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 1),
            tile(TileKind::Jumper, (0, -1), 0, 0),
            tile(TileKind::GoalRail, (0, -2), 3, 7),
        ]);
        let mut states = HashMap::new();
        let first = roll(&b, Catalogue::shared(), 0, 0, &mut states);
        assert_eq!(first.outcome, Outcome::Finished);
        let second = roll(&b, Catalogue::shared(), 0, 0, &mut states);
        assert_ne!(second.outcome, Outcome::Finished);
        assert_eq!(second.steps.get(1).map(|s| s.tile), Some(1));
    }

    fn transfer_board() -> Board {
        board(vec![
            tile(TileKind::Starter, (0, 0), 0, 10),
            tile(TileKind::Transfer, (0, -1), 3, 0),
            tile(TileKind::GoalRail, (0, -2), 3, 8),
        ])
    }

    #[test]
    fn a_transfer_hands_its_first_marble_over_to_the_far_side() {
        let run = roll(
            &transfer_board(),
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
    fn a_spent_transfer_keeps_the_next_marble() {
        let b = transfer_board();
        let mut states = HashMap::new();
        roll(&b, Catalogue::shared(), 0, 0, &mut states);
        let second = roll(&b, Catalogue::shared(), 0, 0, &mut states);
        assert_eq!(second.outcome, Outcome::Rest);
        assert_eq!(second.steps.last().map(|s| s.tile), Some(1));
    }

    /// A starter feeds a bridge's side 3; the bridge unfolds three cells
    /// along its side 0 onto a goal rail one stacker lower.
    #[test]
    fn a_marble_crosses_an_unfolded_bridge() {
        use crate::app::placement::PlacedTile as Placed;
        use std::collections::BTreeMap;
        let placed = |kind, cell: [i32; 2], rotation, level| Placed {
            kind,
            cell,
            level,
            stackers: 0,
            rotation,
            retainer: None,
            holder: 0,
        };
        let tiles = vec![
            placed(TileKind::Starter, [0, 1], 0, 8),
            placed(TileKind::Bridge, [0, 0], 0, 7),
            placed(TileKind::GoalRail, [0, -3], 3, 6),
        ];
        let spans = crate::app::scene::spans(&tiles, Catalogue::shared());
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].target, 2);
        let scene = Scene {
            version: crate::app::scene::SCENE_VERSION,
            layers: Vec::new(),
            tiles,
            pillars: Vec::new(),
            walls: Vec::new(),
            rails: Vec::new(),
            connectors: Vec::new(),
            exits: BTreeMap::new(),
            grooves: BTreeMap::new(),
            spans,
            ropes: Vec::new(),
        };
        let runs = routes(&Board::from_scene(&scene), Catalogue::shared());
        assert_eq!(
            runs.len(),
            1,
            "only the starter outlet facing the bridge has a marble"
        );
        let run = &runs[0].1;
        assert_eq!(run.outcome, Outcome::Finished);
        assert!(run.steps.iter().any(|s| s.tile == 1));
    }

    #[test]
    fn a_marble_rides_through_a_loop_either_way() {
        for rotation in [0, 3] {
            let b = board(vec![
                tile(TileKind::Starter, (0, 0), 0, 4),
                tile(TileKind::Loop, (0, -1), rotation, 3),
                tile(TileKind::GoalRail, (0, -2), 3, 2),
            ]);
            let run = roll(&b, Catalogue::shared(), 0, 0, &mut HashMap::new());
            assert_eq!(run.outcome, Outcome::Finished, "rotation {rotation}");
        }
    }

    /// A starter whose first outlet takes the long way round and whose last
    /// takes the short way, both into a 3 Way that feeds a flip. The flip
    /// lifts only the first marble to arrive to the goal rail above.
    #[test]
    fn the_marble_arriving_first_takes_the_shared_piece() {
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 4, 10),
            tile(TileKind::Curve, (1, 0), 5, 9),
            tile(TileKind::Curve, (1, -1), 3, 8),
            tile(TileKind::Threeway, (0, -1), 3, 7),
            tile(TileKind::Flip, (0, -2), 3, 6),
            tile(TileKind::GoalRail, (0, -1), 0, 13),
        ]);
        let runs = routes(&b, Catalogue::shared());
        assert_eq!(runs.len(), 2);
        let long = runs
            .iter()
            .find(|(_, r)| r.steps.iter().any(|s| s.tile == 1));
        let short = runs
            .iter()
            .find(|(_, r)| r.steps.iter().all(|s| s.tile != 1));
        let (long, short) = (&long.unwrap().1, &short.unwrap().1);
        assert_eq!(long.sequence, 0, "the long way is the first outlet");
        assert_eq!(short.outcome, Outcome::Finished);
        assert_eq!(long.outcome, Outcome::Rest);
        assert!(long.spent);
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
            tile(TileKind::SwitchRight, (0, 0), 0, 10),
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
            tile(TileKind::SwitchRight, (0, 0), 0, 10),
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
    fn a_mixer_sends_successive_marbles_out_of_its_low_exits_in_turn() {
        // A dome starter feeds the top entrance on side 0 of an offset mixer;
        // goal basins sit at its low exits on world sides 1, 3 and 5.
        let b = board(vec![
            tile(TileKind::DomeStarter, (0, -1), 3, 7),
            tile(TileKind::MixerOffsetExits, (0, 0), 0, 0),
            tile(TileKind::GoalBasin, (1, -1), 0, 0),
            tile(TileKind::GoalBasin, (0, 1), 0, 0),
            tile(TileKind::GoalBasin, (-1, 0), 0, 0),
        ]);
        let runs = routes(&b, Catalogue::shared());
        let ends: Vec<Option<usize>> = runs
            .iter()
            .map(|(_, r)| r.steps.last().map(|s| s.tile))
            .collect();
        assert_eq!(ends, vec![Some(2), Some(4), Some(3)]);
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
        b.add_rail(
            ((0, 0), 0),
            Some(start_level as f32 * SMALL_STACKER_HEIGHT + 0.27),
            ((0, -3), 3),
            Some(far),
        );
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

    /// A starter sends two marbles round a ring of curves in opposite
    /// directions; they meet head on in the curve at the far end.
    #[test]
    fn marbles_meeting_head_on_both_stop() {
        let b = board(vec![
            tile(TileKind::Starter, (0, 0), 0, 10),
            tile(TileKind::Curve, (0, -1), 2, 10),
            tile(TileKind::Curve, (1, 0), 5, 10),
            tile(TileKind::Curve, (1, -1), 3, 10),
        ]);
        let runs = routes(&b, Catalogue::shared());
        assert_eq!(runs.len(), 2);
        for (i, (_, run)) in runs.iter().enumerate() {
            assert_eq!(
                run.stop,
                Some(Stop::Collision { with: 1 - i }),
                "marble {i}: {:?}",
                run.steps
            );
            assert_eq!(run.steps.last().map(|s| s.tile), Some(3));
            assert_eq!(run.steps.last().and_then(|s| s.left), None);
        }
    }

    fn running(id_tile: usize, entered: Option<u8>, energy: f32, time: f32) -> Running {
        let mut marble = Marble::new(id_tile, Port::Side(0), energy, time);
        marble.entered = entered;
        Running {
            marble,
            after: None,
            start: 0,
            sequence: 0,
            parent: None,
        }
    }

    #[test]
    fn a_faster_marble_hands_its_speed_to_the_slower_one_ahead() {
        let b = board(vec![
            tile(TileKind::Curve, (0, 0), 0, 0),
            tile(TileKind::Curve, (1, 0), 0, 0),
        ]);
        let mut ahead = running(1, Some(5), 0.2, 0.9);
        ahead.marble.steps.push(Step {
            tile: 0,
            entered: None,
            left: Some(2),
            flight: false,
            hole: None,
            time: 0.5,
            waits: None,
        });
        let mut behind = running(1, Some(5), 1.5, 1.0);
        behind.marble.steps.push(Step {
            tile: 0,
            entered: None,
            left: Some(2),
            flight: false,
            hole: None,
            time: 0.8,
            waits: None,
        });
        let mut active = vec![(0, ahead), (1, behind)];
        let (mut ended, mut resting, mut revivals) = (Vec::new(), Vec::new(), 0);
        collide(
            &b,
            &mut active,
            1,
            0,
            &mut ended,
            &mut resting,
            &mut revivals,
        );
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].0, 0);
        assert_eq!(active[0].1.marble.energy, 1.5);
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0].run.stop, Some(Stop::Collision { with: 0 }));
        assert_eq!(
            resting.len(),
            1,
            "the stopped marble can be pushed on itself"
        );
    }

    #[test]
    fn a_marble_pushes_a_stopped_one_on() {
        let b = board(vec![
            tile(TileKind::Curve, (0, 0), 0, 0),
            tile(TileKind::Curve, (1, 0), 0, 0),
        ]);
        // Marble 0 stopped in tile 1, too slow to climb on.
        let stuck = Marble::new(1, Port::Side(0), 0.0, 0.5);
        let steps = vec![Step {
            tile: 1,
            entered: Some(5),
            left: Some(0),
            flight: false,
            hole: None,
            time: 0.5,
            waits: None,
        }];
        let mut resting = vec![Resting {
            id: 0,
            tile: 1,
            entered: Some(5),
            cup: false,
            marble: Marble {
                entered: Some(5),
                ..stuck
            },
        }];
        let mut ended = vec![Ended {
            id: 0,
            start: 0,
            sequence: 0,
            parent: None,
            run: Run::ended(Outcome::Lost, steps, Some(Stop::TooSlow { side: 0 })),
            time: 0.5,
        }];
        let mut arriving = running(1, Some(5), 1.0, 1.0);
        arriving.marble.steps.push(Step {
            tile: 0,
            entered: None,
            left: Some(2),
            flight: false,
            hole: None,
            time: 0.7,
            waits: None,
        });
        let mut active = vec![(1, arriving)];
        let mut revivals = 0;
        collide(
            &b,
            &mut active,
            0,
            0,
            &mut ended,
            &mut resting,
            &mut revivals,
        );
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].0, 0, "the stopped marble moves again");
        assert_eq!(active[0].1.marble.energy, 1.0);
        assert!(active[0].1.marble.steps.is_empty());
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0].id, 1);
        assert_eq!(ended[0].run.stop, Some(Stop::Collision { with: 0 }));
        assert_eq!(revivals, 1);
    }
}
