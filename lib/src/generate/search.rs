//! A beam search that grows a course piece by piece.
//!
//! Building whole random layouts and throwing away every one that fails the
//! final check would make the pass rate fall exponentially with length, so
//! the search keeps a beam of partial courses. After every extension the marbles roll
//! through the partial course with the flow model, and a partial course
//! whose marble stops anywhere but at an open end is dropped right away.
//! Partial courses that run into a dead end fall out of the beam while
//! their siblings carry on, which replaces restarting from scratch.
//!
//! The stock is reserved piece by piece in the builder, so no partial course
//! ever uses more than the inventory, and every open end keeps a finish in
//! reserve. Finished layouts pass the [`verify`] gate. The search
//! is bounded by a count of extensions, not by time, so the same parameters
//! give the same courses on any machine. A wall-clock deadline is only a
//! safety net: hitting it returns the best courses found so far.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

mod compact;
mod motifs;

use crate::app::course::Course;
use crate::app::layer::TileKind;
use crate::app::rail::RailKind;
use crate::generate::build::{
    ACTION_TILES, BALCONY_HEIGHT, Builder, COLUMN_TILES, EXTRA_ACTION_TILES, EXTRA_PATH_TILES,
    FINISH_TILES, KST_HEIGHT, MORE_PLATE_POSITIONS, Open, PATH_TILES, PLATE_POSITIONS, Plan,
    PlannedTile, ROPE_DROP, Refusal, SLIDES, START_TILES, Slide, Support, into_plan, is_skytrax,
    new_builder, to_course,
};
use crate::generate::catalogue::{Catalogue, Port};
use crate::generate::flow::{Board, Outcome, Stop, local_side, neighbour, routes, world_side};
use crate::generate::{
    GenerateError, GeneratedCourse, Generation, MAX_LEVEL_PIECES, Rejection, check_required,
    level_pieces, verify, way_blocked,
};
use crate::physical::{BillOfMaterials, Element};

/// How far the search goes for one request.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// Tiles a course should have before the search closes it.
    pub target_tiles: usize,
    /// Partial courses kept per step.
    pub beam: usize,
    /// Children tried per partial course and step.
    pub children: usize,
    /// Extensions tried in all; the search stops after this many.
    pub expansions: u64,
}

impl Settings {
    pub fn for_target(target_tiles: usize) -> Settings {
        Settings {
            target_tiles,
            beam: 8,
            children: 10,
            // About two seconds for xl on one core here, a little over a second
            // for large; a shared server CPU may take twice that.
            expansions: 3 * (4_000 + 200 * target_tiles.min(BUDGET_TILES) as u64),
        }
    }
}

/// Target beyond which the step budget stops growing: xxl on a big stock
/// would otherwise take about 4 s on one desktop core, past the server's
/// safety net on a slower one.
const BUDGET_TILES: usize = 170;

/// Small stackers a course starts at least above its surface. Longer
/// courses start higher, see [`start`].
const MIN_START_RISE: i32 = 3;

/// Tiles a course gets per square root of the stock's small stackers at most,
/// measured on the bench, and the least any stock is trusted with.
const TILES_BY_HEIGHT: f64 = 5.0;
const MIN_CARRIED: usize = 15;

/// Longest drop a rail may take, in small stackers.
const MAX_RAIL_DROP: i32 = 8;

/// Rail extensions tried per open end and step, besides every neighbour.
const RAIL_OPTIONS: usize = 6;

/// SkyTrax rails tried per open end and step, and how many may become
/// children.
const SLIDE_TRIES: usize = 6;
const SLIDE_CHILDREN: usize = 2;

/// Courses of at least this many tiles may start with several gates open.
const MULTI_GATE_TILES: usize = 40;

/// Tiles per base plate a course aims at, see [`generate`].
const TILES_PER_PLATE: usize = 14;

/// Plates a course gets at least, so a small one still has room to turn.
const MIN_PLATES: usize = 2;

/// Steps between attempts to close the best partial courses early.
const CLOSE_EVERY: usize = 6;

/// Steps between height compactions of the beam's leaders, and how many
/// leaders get one.
const COMPACT_EVERY: usize = 8;
const COMPACT_LEADERS: usize = 2;

#[derive(Clone)]
struct Node<'a> {
    b: Builder<'a>,
    open: Vec<Open>,
    /// Free paths through placed tiles that another branch can use.
    ports: Vec<Joint>,
    /// Branches joined into a placed tile so far.
    joined: usize,
    /// How often each motif of [`motifs::MOTIFS`] went in, and the last one.
    motif_uses: Vec<u8>,
    last_motif: Option<usize>,
    /// Tiles missing on ways that ended in a finish early, see [`stub`].
    stubs: u32,
    /// Kinds of the last tiles placed, newest last, for the beam's variety
    /// penalty.
    recent: Vec<TileKind>,
    score: f64,
}

/// A path through a placed tile that no marble uses yet: a branch arriving
/// through `entry` either joins the marbles already leaving through the
/// tile's used exit (`out` is `None`, a merge) or crosses the tile and leaves
/// through `out`.
#[derive(Clone, Debug)]
struct Joint {
    tile: usize,
    cell: (i32, i32),
    entry: u8,
    out: Option<u8>,
    height: i32,
}

/// The free paths of the path tile `tile` that a marble entered through
/// world side `entry` and left through `exits`.
fn joints(b: &Builder, tile: usize, entry: u8, exits: &[u8]) -> Vec<Joint> {
    let t = &b.tiles[tile];
    let Some(spec) = b.cat.get(&t.kind) else {
        return Vec::new();
    };
    let local = |w: u8| local_side(w, t.rotation);
    let used: Vec<u8> = std::iter::once(local(entry))
        .chain(exits.iter().map(|w| local(*w)))
        .collect();
    let outs: Vec<u8> = exits.iter().map(|w| local(*w)).collect();
    let mut found = Vec::new();
    for side in 0..6u8 {
        if used.contains(&side) {
            continue;
        }
        for tr in spec.next(Port::Side(side), 0) {
            if tr.switch.is_some() {
                continue;
            }
            let Port::Side(to) = tr.to else {
                continue;
            };
            let out = if outs.contains(&to) {
                None
            } else if !used.contains(&to) && to != side {
                Some(world_side(to, t.rotation))
            } else {
                continue;
            };
            found.push(Joint {
                tile,
                cell: t.cell,
                entry: world_side(side, t.rotation),
                out,
                height: t.height,
            });
        }
    }
    found
}

/// Joints the marble leaving `open` rolls straight into: in the neighbour
/// cell, entered through the facing side, at most two small stackers lower.
fn joints_for<'j>(open: &Open, ports: &'j [Joint]) -> Vec<(usize, &'j Joint)> {
    let next = neighbour(open.cell, open.side);
    let facing = (open.side + 3) % 6;
    ports
        .iter()
        .enumerate()
        .filter(|(_, j)| {
            j.cell == next && j.entry == facing && (0..=2).contains(&(open.height - j.height))
        })
        .collect()
}

/// The open end behind `joint`, for a marble that comes from `open`, crosses
/// the joint's tile and leaves it through world side `side`.
fn through(joint: &Joint, side: u8, open: &Open) -> Open {
    Open {
        tile: joint.tile,
        cell: joint.cell,
        side,
        height: joint.height,
        level_run: if joint.height == open.height {
            open.level_run + 1
        } else {
            1
        },
        depth: open.depth + 1,
        adjacent_only: false,
    }
}

/// Whether a marble leaving `open` can still go anywhere.
fn alive(b: &Builder, open: &Open, ports: &[Joint]) -> bool {
    !reach_options(b, open).is_empty() || !joints_for(open, ports).is_empty()
}

/// Tiles offering a merge, each good for one branch.
fn merges(ports: &[Joint]) -> i32 {
    ports
        .iter()
        .filter(|j| j.out.is_none())
        .map(|j| j.tile)
        .collect::<HashSet<_>>()
        .len() as i32
}

impl<'a> Node<'a> {
    /// A child after one move: the builder and open ends it leaves, the motif
    /// it laid if any, and the kinds it placed. Scored by the caller.
    fn child(
        &self,
        b: Builder<'a>,
        open: Vec<Open>,
        ports: Vec<Joint>,
        joined: usize,
        motif: Option<usize>,
        placed: impl IntoIterator<Item = TileKind>,
    ) -> Node<'a> {
        let mut recent = self.recent.clone();
        recent.extend(placed);
        let mut motif_uses = self.motif_uses.clone();
        if let Some(m) = motif {
            motif_uses[m] += 1;
        }
        Node {
            b,
            open,
            ports,
            joined,
            motif_uses,
            last_motif: motif.or(self.last_motif),
            stubs: self.stubs,
            recent,
            score: 0.0,
        }
    }

    fn signature(&self) -> String {
        let tail: Vec<_> = self.recent.iter().rev().take(3).collect();
        let ends: Vec<_> = self.open.iter().map(|o| (o.cell, o.side)).collect();
        format!("{tail:?}{ends:?}")
    }
}

/// Tiles a way of `depth` tiles is short of what a marble should get to roll
/// in a course of `target` tiles.
fn stub(depth: u32, target: usize) -> u32 {
    (target as u32 / 5).min(12).saturating_sub(depth)
}

fn is_action(kind: &TileKind) -> bool {
    ACTION_TILES.contains(kind) || EXTRA_ACTION_TILES.contains(kind) || COLUMN_TILES.contains(kind)
}

/// Whether placing `kind` puts a catch in the course with it.
fn brings_catch(kind: &TileKind) -> bool {
    matches!(
        kind,
        TileKind::Drop
            | TileKind::Spiral
            | TileKind::ThreeEntranceFunnel
            | TileKind::Catapult
            | TileKind::Trampolin0
            | TileKind::Trampolin1
            | TileKind::Trampolin2
    )
}

/// Finishes the stock still makes, taking each one's parts in turn: a goal
/// basin and other pieces can share a part, which counting each finish kind
/// against the whole stock would count twice.
fn finishes_left(b: &Builder) -> i32 {
    let parts: Vec<Vec<Element>> = FINISH_TILES
        .iter()
        .map(Element::elements_for_tilekind)
        .collect();
    let mut left: HashMap<&Element, i32> = parts
        .iter()
        .flatten()
        .map(|e| (e, b.stock.get(e).copied().unwrap_or(0)))
        .collect();
    let mut made = 0;
    loop {
        let mut any = false;
        for needs in &parts {
            if needs.is_empty() {
                continue;
            }
            let mut after = left.clone();
            let fits = needs.iter().all(|e| {
                let n = after.get_mut(e).expect("counted above");
                *n -= 1;
                *n >= 0
            });
            if fits {
                left = after;
                made += 1;
                any = true;
            }
        }
        if !any {
            return made;
        }
    }
}

/// Small-stacker units in `stock`, a tower counted as its height.
fn height_units(stock: &HashMap<Element, i32>) -> i32 {
    let s = |e: Element| stock.get(&e).copied().unwrap_or(0);
    2 * s(Element::Stacker)
        + s(Element::StackerSmall)
        + 14 * (s(Element::StackerTowerClosed) + s(Element::StackerTowerOpened))
        + KST_HEIGHT * s(Element::KstHs20)
        + s(Element::KstHs5)
}

/// Small-stacker units still in stock.
fn height_left(b: &Builder) -> i32 {
    height_units(&b.stock)
}

/// Tiles in stock the search can lay between start and finish.
fn path_tiles_in_stock(stock: &HashMap<Element, i32>) -> usize {
    PATH_TILES
        .iter()
        .chain(ACTION_TILES.iter())
        .chain(EXTRA_PATH_TILES.iter())
        .chain(EXTRA_ACTION_TILES.iter())
        .chain(COLUMN_TILES.iter())
        .map(|k| {
            Element::elements_for_tilekind(k)
                .iter()
                .map(|e| stock.get(e).copied().unwrap_or(0))
                .min()
                .unwrap_or(0)
                .max(0) as usize
        })
        .sum()
}

/// Every way to reach on from `open`: (rail pieces, drop).
fn reach_options(b: &Builder, open: &Open) -> Vec<(usize, i32)> {
    let mut options = Vec::new();
    for drop in 0..=2.min(open.height) {
        options.push((0, drop));
    }
    if !open.adjacent_only {
        for length in 1..=3 {
            for drop in 0..=MAX_RAIL_DROP.min(open.height) {
                options.push((length, drop));
            }
        }
    }
    options.retain(|(l, d)| {
        let level = open.level_run + 1 + u32::from(*l > 0);
        (*d > 0 || level <= MAX_LEVEL_PIECES) && b.reach(open, *l, *d).is_some()
    });
    options
}

/// Whether an extension steps down onto a neighbour without a rail.
fn is_ledge((length, drop): (usize, i32)) -> bool {
    length == 0 && drop > 0
}

/// Whether `kind` goes behind a sloped rail as well as behind a neighbour.
/// Most mechanisms ask for a certain neighbour.
fn takes_rails(kind: &TileKind) -> bool {
    PATH_TILES.contains(kind)
        || EXTRA_PATH_TILES.contains(kind)
        || FINISH_TILES.contains(kind)
        || matches!(kind, TileKind::Catapult | TileKind::ZiplineStart)
}

/// Free cells reachable from the cell in front of each open end, up to `cap`.
/// A path that walls itself into a small pocket runs out of room long before
/// the course is done.
fn free_areas(b: &Builder, open: &[Open], cap: usize) -> Vec<usize> {
    // Open ends in front of the same pocket share its count: a cell seen
    // from an earlier end belongs to that end's pocket.
    let mut pockets: Vec<HashSet<(i32, i32)>> = Vec::new();
    open.iter()
        .map(|o| {
            let first = neighbour(o.cell, o.side);
            if let Some(p) = pockets.iter().find(|p| p.contains(&first)) {
                return p.len().min(cap);
            }
            if !b.roomy(first) {
                return 0;
            }
            let mut seen: HashSet<(i32, i32)> = HashSet::from([first]);
            let mut queue = std::collections::VecDeque::from([first]);
            while let Some(c) = queue.pop_front() {
                if seen.len() >= cap {
                    break;
                }
                for side in 0..6 {
                    let next = neighbour(c, side);
                    if !seen.contains(&next) && b.roomy(next) {
                        seen.insert(next);
                        queue.push_back(next);
                    }
                }
            }
            let area = seen.len().min(cap);
            pockets.push(seen);
            area
        })
        .collect()
}

/// Rolls the marbles through the partial course. Returns the open ends a
/// marble arrives at, or `None` when a marble stops anywhere else.
fn roll(b: &Builder, open: &[Open], cat: &Catalogue) -> Option<Vec<Open>> {
    let plan = into_plan(b.clone());
    let (_, course) = to_course(&plan, cat);
    let board = Board::from_course(&Course::SkyTrax(course));
    if way_blocked(&board) {
        return None;
    }
    let runs = routes(&board, cat);
    // A second marble at a one-shot piece fails the final check, so the
    // branch is dropped as soon as it happens.
    if super::one_shot_reused(&board, cat, runs.iter().map(|(_, r)| r)) {
        return None;
    }
    if runs
        .iter()
        .any(|(_, r)| level_pieces(&board, r) > MAX_LEVEL_PIECES)
    {
        return None;
    }
    let at = |o: &Open| {
        let t = &plan.tiles[o.tile];
        (t.cell, t.height)
    };
    // Pieces no marble passes stand there for nothing: a trampoline a marble
    // flies over, or what follows the exit a switch never uses.
    let touched: HashSet<_> = runs
        .iter()
        .flat_map(|(_, r)| r.steps.iter())
        .map(|s| (board.tiles[s.tile].cell, board.tiles[s.tile].height))
        .collect();
    if plan
        .tiles
        .iter()
        .any(|t| !START_TILES.contains(&t.kind) && !touched.contains(&(t.cell, t.height)))
    {
        return None;
    }
    // Open ends a marble arrives at: a tile and the side it leaves by, or any
    // side for a marble resting in a lift.
    let mut reached: HashSet<(_, Option<u8>)> = HashSet::new();
    let ends: HashSet<_> = open.iter().map(at).collect();
    for (_, run) in &runs {
        let last = run.steps.last()?;
        let tile = &board.tiles[last.tile];
        let key = (tile.cell, tile.height);
        // A lift with nothing at the top of its arm yet holds the marble.
        if run.outcome == Outcome::Rest && run.stop.is_none() && ends.contains(&key) {
            reached.insert((key, None));
            continue;
        }
        if run.ends_on_purpose() || run.outcome == Outcome::Released {
            continue;
        }
        match run.stop {
            Some(Stop::NothingAttached { side }) if ends.contains(&key) => {
                reached.insert((key, Some(side)));
            }
            _ => return None,
        }
    }
    // A start's gate with nothing attached lets no marble out yet, so no
    // marble arrives there, but the gate stays open.
    Some(
        open.iter()
            .filter(|o| {
                reached.contains(&(at(o), None))
                    || reached.contains(&(at(o), Some(o.side)))
                    || START_TILES.contains(&plan.tiles[o.tile].kind)
            })
            .cloned()
            .collect(),
    )
}

struct Search<'a> {
    cat: &'a Catalogue,
    stock: &'a BillOfMaterials,
    settings: Settings,
    expansions: u64,
    seen: HashSet<String>,
    found: Vec<GeneratedCourse>,
    complete: usize,
    rejected: BTreeMap<Rejection, usize>,
    deadline: Option<std::time::Instant>,
    cancel: Option<&'a AtomicBool>,
    /// The deadline or the cancellation stopped the search, not its budget.
    truncated: bool,
}

impl<'a> Search<'a> {
    fn out_of_budget(&mut self) -> bool {
        if self.expansions >= self.settings.expansions {
            return true;
        }
        // Checking the clock on every extension would cost more than the
        // extension itself.
        if self.expansions.is_multiple_of(64)
            && (self
                .deadline
                .is_some_and(|d| std::time::Instant::now() >= d)
                || self.cancel.is_some_and(|c| c.load(Ordering::Relaxed)))
        {
            self.truncated = true;
        }
        self.truncated
    }

    /// Score lost for the stackers under the tiles. The stackers left after
    /// the terraces' pillars are a budget the course spends as it grows:
    /// spending ahead of its length costs a lot, so a course neither climbs
    /// high early nor dives to the plates and runs out of ways down.
    fn stacker_cost(&self, b: &Builder, spent: i32) -> f64 {
        let units = height_units(&self.stock.elements);
        let pillars: i32 = (0..b.layers.len()).map(|i| b.pillar_units(i)).sum();
        let budget = (units - pillars).max(1) as f64;
        let progress = (b.tiles.len() as f64 / self.settings.target_tiles as f64).min(1.0);
        let ahead = (spent as f64 - budget * progress * 1.1).max(0.0);
        let weight = 10.0 * self.settings.target_tiles as f64 / budget;
        STACKER_RATE * weight * spent as f64 + weight * ahead
    }

    fn score(&self, n: &Node) -> f64 {
        let b = &n.b;
        let tiles = b.tiles.len() as f64;
        // Kinds in the order the course uses them first, so the float sum below
        // adds up the same way on every run.
        let mut counts: Vec<(&TileKind, i32)> = Vec::new();
        for t in &b.tiles {
            match counts.iter_mut().find(|(k, _)| *k == &t.kind) {
                Some((_, n)) => *n += 1,
                None => counts.push((&t.kind, 1)),
            }
        }
        let actions = b.tiles.iter().filter(|t| is_action(&t.kind)).count() as f64;
        // Stackers under the tiles, not their height: a tile on a terrace
        // stands on the layer for free.
        let height_sum: i32 = b
            .tiles
            .iter()
            .map(|t| match t.layer {
                _ if matches!(t.support, Support::Piece(_)) => 0,
                l if matches!(t.support, Support::Beside(_)) => {
                    t.height - BALCONY_HEIGHT - l.map_or(0, |l| b.layers[l].height + 1)
                }
                Some(l) => t.height - (b.layers[l].height + 1),
                None => t.height,
            })
            .sum();
        let mobility: usize = n
            .open
            .iter()
            .map(|o| reach_options(b, o).len().min(4))
            .sum();
        let target = self.settings.target_tiles as f64;
        let cap = (2 * self.settings.target_tiles)
            .clamp(40, 200)
            .min(2 * (self.settings.target_tiles.saturating_sub(b.tiles.len())) + 10);
        let room = free_areas(b, &n.open, cap).into_iter().min().unwrap_or(cap);
        let closed_early = if n.open.is_empty() && tiles < target {
            1000.0
        } else {
            0.0
        };
        // What the open ends still have to go down has to last for their
        // share of the tiles to come, at a small stacker every few pieces.
        let ahead = (target - tiles).max(0.0) / n.open.len().max(1) as f64;
        let too_low: f64 = n
            .open
            .iter()
            .map(|o| (ahead / PIECES_PER_DROP - o.height as f64).max(0.0))
            .sum();
        let level: f64 = n
            .open
            .iter()
            .map(|o| (o.level_run as f64 - LEVEL_FREE).max(0.0).powi(2))
            .sum();
        let level_rails = b
            .rails
            .iter()
            .filter(|r| b.tiles[r.from_tile].height == b.tiles[r.to_tile].height)
            .count() as f64;
        // Terraces are there to be used: a course visits each of them, and
        // runs on underneath them as well.
        let terraces: HashSet<usize> = b.tiles.iter().filter_map(|t| t.layer).collect();
        let stacked = b.taken_under.intersection(&b.taken).count() as f64;
        // Special pieces spread over the course instead of all going into
        // its first stretch.
        let progress = (tiles / target).min(1.0);
        let early: f64 = counts
            .iter()
            .filter(|(k, _)| **k != TileKind::Curve)
            .map(|(k, used)| {
                let left = Element::elements_for_tilekind(k)
                    .iter()
                    .map(|e| b.stock.get(e).copied().unwrap_or(0))
                    .min()
                    .unwrap_or(0)
                    .max(0);
                let pace = (used + left) as f64 * progress + 1.0;
                (*used as f64 - pace).max(0.0)
            })
            .sum();
        // The macro route: plates in the order a path from the start visits
        // them; the course moves along it as it grows instead of filling the
        // board at random.
        let behind: f64 = n
            .open
            .first()
            .and_then(|o| {
                let route = plate_route(b);
                let at = nearest_plate(b, o.cell)?;
                let index = route.iter().position(|p| *p == at)? as f64;
                let used = (route.len() as f64).min((target / 10.0).ceil()).max(1.0);
                Some((index - progress * (used - 1.0)).abs())
            })
            .unwrap_or(0.0);
        TILE_WEIGHT * tiles.min(target * 1.3) + ROOM_WEIGHT * room as f64
            - closed_early
            - TOO_LOW_WEIGHT * too_low
            - LEVEL_WEIGHT * level
            - LEVEL_RAIL_WEIGHT * level_rails
            - STUB_WEIGHT * n.stubs as f64
            - ROUTE_WEIGHT * behind
            + TERRACE_WEIGHT * terraces.len() as f64
            + STACKED_WEIGHT * stacked
            + JOIN_WEIGHT * n.joined as f64
            + n.motif_uses
                .iter()
                .map(|&u| match u {
                    0 => 0.0,
                    1 => MOTIF_FIRST_USE,
                    _ => MOTIF_MORE_USES,
                })
                .sum::<f64>()
            + JOINABLE_WEIGHT
                * n.open
                    .iter()
                    .filter(|o| !joints_for(o, &n.ports).is_empty())
                    .count() as f64
            - EARLY_WEIGHT * early
            + KIND_WEIGHT * counts.len() as f64
            + ACTION_WEIGHT * actions
            + RAIL_WEIGHT * b.rails.len() as f64
            - LEDGE_WEIGHT * b.ledges as f64
            + ROPE_WEIGHT
                * b.tiles
                    .iter()
                    .filter(|t| t.kind == TileKind::ZiplineEnd)
                    .count() as f64
            + SLIDE_WEIGHT
                * b.rails
                    .iter()
                    .filter(|r| r.kind != RailKind::Straight)
                    .count() as f64
            - CURVE_WEIGHT
                * (b.tiles.iter().filter(|t| t.kind == TileKind::Curve).count() as f64
                    - CURVE_SHARE * b.tiles.len() as f64)
                    .max(0.0)
            - MISSING_REQUIRED_WEIGHT * b.required.len() as f64
            - self.stacker_cost(b, height_sum)
            + MOBILITY_WEIGHT * mobility as f64
    }

    fn scored(&self, mut n: Node<'a>) -> Node<'a> {
        n.score = self.score(&n);
        n
    }

    /// The node's open ends closed with finishes, if every one takes one.
    fn close(&self, n: &Node) -> Option<Plan> {
        if !n.b.required.iter().all(|k| FINISH_TILES.contains(k)) {
            return None;
        }
        let mut b = n.b.clone();
        b.drop_unused_layers();
        let mut open = n.open.clone();
        let mut ports = n.ports.clone();
        while let Some(o) = open.pop() {
            if let Some(tile) = joints_for(&o, &ports)
                .into_iter()
                .find(|(_, j)| j.out.is_none())
                .map(|(_, j)| j.tile)
            {
                ports.retain(|j| j.tile != tile);
                continue;
            }
            let mut done = false;
            let mut options = reach_options(&b, &o);
            options.sort_by_key(|o| is_ledge(*o));
            'reach: for (length, drop) in options {
                let Some(reach) = b.reach(&o, length, drop) else {
                    continue;
                };
                let mut finishes = b.available(&FINISH_TILES);
                finishes.sort_by_key(|k| !b.required.contains(k));
                for kind in finishes {
                    match b.put_on(&o, &reach, &kind) {
                        Ok(more) => {
                            open.extend(more);
                            done = true;
                            break 'reach;
                        }
                        Err(Refusal::NoRail) => break,
                        Err(Refusal::Piece) => {}
                    }
                }
            }
            if !done {
                return None;
            }
        }
        Some(into_plan(b))
    }

    fn keep(&mut self, plan: Plan, seed: u64) {
        let key: Vec<_> = plan
            .tiles
            .iter()
            .map(|t| (t.cell, format!("{:?}", t.kind), t.rotation, t.height))
            .collect();
        let key = format!("{key:?}");
        if self.seen.contains(&key) {
            return;
        }
        self.complete += 1;
        match verify(plan, self.cat, self.stock, seed) {
            Ok(course) => {
                self.seen.insert(key);
                self.found.push(course);
            }
            Err(why) => *self.rejected.entry(why).or_default() += 1,
        }
    }

    /// `n` with the parts its marbles drop through more steeply than needed
    /// lowered, and the stackers that frees back in stock.
    fn compacted(&self, n: &Node<'a>) -> Option<Node<'a>> {
        let (b, open, down) = compact::compact(&n.b, &n.open, self.cat, |b, o| {
            roll(b, o, self.cat).is_some_and(|r| r.len() == o.len())
        })?;
        let mut ports = n.ports.clone();
        for j in &mut ports {
            j.height -= down.get(&j.tile).copied().unwrap_or(0);
        }
        Some(self.scored(Node {
            b,
            open,
            ports,
            ..n.clone()
        }))
    }

    /// Children of `n`, extending its newest open end.
    fn children(&mut self, n: &Node<'a>) -> Vec<Node<'a>> {
        // The most cramped open end goes first, before the others wall it in,
        // then the one with the shortest way so far, so all marbles get
        // something to do.
        let areas = free_areas(&n.b, &n.open, 30);
        let Some(at) = (0..n.open.len()).min_by_key(|&i| (areas[i], n.open[i].depth, i)) else {
            return Vec::new();
        };
        let open = n.open[at].clone();
        let mut b0 = n.b.clone();
        let mut rest = n.open.clone();
        rest.remove(at);
        let closing = b0.tiles.len() >= self.settings.target_tiles
            && b0.required.iter().all(|k| FINISH_TILES.contains(k));
        // All direct neighbours, but only a few rails: rails take the cells
        // they cross, and a course of mostly rails runs out of room early.
        let mut options = reach_options(&b0, &open);
        b0.rng.shuffle(&mut options);
        options.retain(|(length, _)| *length == 0 || b0.has_rail(*length));
        let slopes = options
            .iter()
            .any(|(length, drop)| *length > 0 && *drop > 0);
        let (mut options, rails): (Vec<_>, Vec<_>) =
            options.into_iter().partition(|(l, _)| *l == 0);
        options.extend(rails.into_iter().take(RAIL_OPTIONS));
        let mut kinds = if closing {
            b0.available(&FINISH_TILES)
        } else {
            let mut k = b0.available(&PATH_TILES);
            k.extend(b0.available(&EXTRA_PATH_TILES));
            k.extend(b0.available(&ACTION_TILES));
            k.extend(b0.available(&EXTRA_ACTION_TILES));
            k.extend(b0.available(&COLUMN_TILES));
            // Any branch may end in a finish. The score keeps the last open
            // end going until the course is long enough, but a cramped
            // branch can always close instead of dying.
            if b0.tiles.len() >= 10.min(self.settings.target_tiles) || n.open.len() > 1 {
                k.extend(b0.available(&FINISH_TILES));
            }
            k
        };
        b0.rng.shuffle(&mut kinds);
        let wanted = |b: &Builder, k: &TileKind| {
            b.required.contains(k)
                || (b.required.contains(&TileKind::Catch) && brings_catch(k))
                || (b.required.contains(&TileKind::KstMultiCatcher) && COLUMN_TILES.contains(k))
        };
        kinds.sort_by_key(|k| !wanted(&b0, k));
        let mut pairs: Vec<((usize, i32), TileKind)> = Vec::new();
        for o in &options {
            for k in &kinds {
                pairs.push((*o, k.clone()));
            }
        }
        b0.rng.shuffle(&mut pairs);
        // Required pieces and changes of height first, so they are not
        // crowded out by the many flat curves.
        let mut keyed: Vec<_> = pairs
            .into_iter()
            .map(|p| {
                let flat_late = (p.0).1 == 0 && b0.rng.below(2) == 0;
                ((!wanted(&b0, &p.1), flat_late), p)
            })
            .collect();
        keyed.sort_by_key(|(k, _)| *k);
        let mut pairs: Vec<_> = keyed.into_iter().map(|(_, p)| p).collect();
        // A zipline fits in few places, so one is tried at every step.
        if let Some(i) = pairs.iter().position(|((_, drop), kind)| {
            *kind == TileKind::ZiplineStart && *drop > 0 && open.height - drop >= *ROPE_DROP.start()
        }) {
            let zipline = pairs.remove(i);
            pairs.insert(0, zipline);
        }
        let mut out = Vec::new();
        // Joining a branch into a free path of a placed tile first: it saves
        // a finish and crosses or merges tracks the way builders do.
        for (_, joint) in joints_for(&open, &n.ports) {
            if self.out_of_budget() {
                break;
            }
            self.expansions += 1;
            let mut child_open = rest.clone();
            if let Some(side) = joint.out {
                child_open.push(through(joint, side, &open));
            }
            let ports: Vec<Joint> = n
                .ports
                .iter()
                .filter(|j| j.tile != joint.tile)
                .cloned()
                .collect();
            if child_open.iter().any(|o| !alive(&b0, o, &ports)) {
                continue;
            }
            out.push(self.scored(n.child(b0.clone(), child_open, ports, n.joined + 1, None, [])));
        }
        // Steering a branch towards a joint: a path tile in the cell in front
        // of the joint, turned to face it.
        let mut steer: Vec<((usize, i32), TileKind, u8)> = Vec::new();
        for j in &n.ports {
            let front = neighbour(j.cell, j.entry);
            for &(length, drop) in &options {
                if slopes && is_ledge((length, drop)) {
                    continue;
                }
                let Some(r) = b0.reach(&open, length, drop) else {
                    continue;
                };
                if r.target != front || !(0..=2).contains(&(r.height - j.height)) {
                    continue;
                }
                for k in kinds.iter().filter(|k| PATH_TILES.contains(k)) {
                    steer.push(((length, drop), k.clone(), (j.entry + 3) % 6));
                }
            }
        }
        for ((length, drop), kind, face) in steer {
            if self.out_of_budget() {
                break;
            }
            self.expansions += 1;
            let Some(reach) = b0.reach(&open, length, drop) else {
                continue;
            };
            let mut b = b0.clone();
            b.want_exit = Some(face);
            let placed = b.put_on(&open, &reach, &kind);
            b.want_exit = None;
            let Ok(more) = placed else {
                continue;
            };
            let mut ports = n.ports.clone();
            let exits: Vec<u8> = more.iter().map(|o| o.side).collect();
            let fresh = joints(&b, b.tiles.len() - 1, reach.entry, &exits);
            // The exit facing the joint already rolls into it: that branch
            // is joined, and a crossing goes on out of the joint's tile.
            let mut child_open = rest.clone();
            let mut joined = n.joined;
            for o in more {
                let Some(j) = joints_for(&o, &ports).first().map(|(_, j)| (*j).clone()) else {
                    child_open.push(o);
                    continue;
                };
                ports.retain(|p| p.tile != j.tile);
                joined += 1;
                if let Some(side) = j.out {
                    child_open.push(through(&j, side, &o));
                }
            }
            ports.extend(fresh);
            if joined == n.joined || child_open.iter().any(|o| !alive(&b, o, &ports)) {
                continue;
            }
            out.push(self.scored(n.child(b, child_open, ports, joined, None, [kind])));
            break;
        }
        // Motifs, least used first: each use makes a motif less likely, none
        // goes in more than three times or twice in a row. A mechanism motif
        // goes in once at most and is tried one at a time: together they use
        // up the pieces and finishes a long course needs.
        if !closing {
            let mut order: Vec<(f64, usize, bool)> = (0..motifs::MOTIFS.len())
                .filter(|&m| {
                    let most = if motifs::MOTIFS[m].mechanism() { 1 } else { 3 };
                    n.motif_uses[m] < most && n.last_motif != Some(m)
                })
                .flat_map(|m| [false, true].map(|mirror| (m, mirror)))
                .map(|(m, mirror)| {
                    let weight = 0.4f64.powi(n.motif_uses[m] as i32);
                    let jitter = b0.rng.below(1000) as f64 / 1000.0;
                    (weight * (0.5 + jitter), m, mirror)
                })
                .collect();
            order.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut made = 0;
            let mut mechanism_tried = false;
            for (_, m, mirror) in order {
                if made >= 3 || self.out_of_budget() {
                    break;
                }
                let motif = &motifs::MOTIFS[m];
                if motif.mechanism() {
                    if mechanism_tried {
                        continue;
                    }
                    mechanism_tried = true;
                }
                self.expansions += motif.steps.len() as u64;
                let mut b = b0.clone();
                let before = b.tiles.len();
                let Some(ends) = motifs::lay(&mut b, &open, motif, mirror) else {
                    continue;
                };
                let mut child_open = rest.clone();
                child_open.extend(ends);
                if child_open.len() as i32 > finishes_left(&b) + merges(&n.ports)
                    || child_open.iter().any(|o| !alive(&b, o, &n.ports))
                {
                    continue;
                }
                let placed: Vec<TileKind> =
                    b.tiles[before..].iter().map(|t| t.kind.clone()).collect();
                out.push(self.scored(n.child(
                    b,
                    child_open,
                    n.ports.clone(),
                    n.joined,
                    Some(m),
                    placed,
                )));
                made += 1;
            }
        }
        // SkyTrax rails, from a SkyTrax piece down to one.
        if !closing && is_skytrax(&b0.tiles[open.tile].kind) {
            let mut ways: Vec<(&Slide, TileKind)> = SLIDES
                .iter()
                .filter(|s| b0.stock.get(&s.element()).is_some_and(|n| *n > 0))
                .flat_map(|s| {
                    kinds
                        .iter()
                        .filter(|k| is_skytrax(k) && !FINISH_TILES.contains(k))
                        .map(move |k| (s, k.clone()))
                })
                .collect();
            b0.rng.shuffle(&mut ways);
            ways.sort_by_key(|(_, k)| !wanted(&b0, k));
            let mut made = 0;
            for (slide, kind) in ways.into_iter().take(SLIDE_TRIES) {
                if made >= SLIDE_CHILDREN || self.out_of_budget() {
                    break;
                }
                self.expansions += 1;
                let mut b = b0.clone();
                let Some(ends) = b.put_slide(&open, slide, &kind) else {
                    continue;
                };
                let mut child_open = rest.clone();
                child_open.extend(ends);
                if child_open.iter().any(|o| !alive(&b, o, &n.ports)) {
                    continue;
                }
                let ports = n.ports.clone();
                out.push(self.scored(n.child(b, child_open, ports, n.joined, None, [kind])));
                made += 1;
            }
        }
        for ((length, drop), kind) in pairs {
            if slopes && is_ledge((length, drop)) && takes_rails(&kind) {
                continue;
            }
            if out.len() >= self.settings.children || self.out_of_budget() {
                break;
            }
            self.expansions += 1;
            let Some(reach) = b0.reach(&open, length, drop) else {
                continue;
            };
            let mut b = b0.clone();
            let Ok(more) = b.put_on(&open, &reach, &kind) else {
                continue;
            };
            let mut ports = n.ports.clone();
            if PATH_TILES.contains(&kind) || EXTRA_PATH_TILES.contains(&kind) {
                let exits: Vec<u8> = more.iter().map(|o| o.side).collect();
                ports.extend(joints(&b, b.tiles.len() - 1, reach.entry, &exits));
            }
            let mut child_open = rest.clone();
            child_open.extend(more);
            if child_open.len() as i32 > finishes_left(&b) + merges(&ports) {
                continue;
            }
            if child_open.iter().any(|o| !alive(&b, o, &ports)) {
                continue;
            }
            let mut child = n.child(b, child_open, ports, n.joined, None, [kind.clone()]);
            if FINISH_TILES.contains(&kind) {
                child.stubs += stub(open.depth + 1, self.settings.target_tiles);
            }
            out.push(self.scored(child));
        }
        out
    }

    /// Picks up to `beam` children, best first, skipping near copies and
    /// those whose marbles do not reach their open ends.
    fn select(&self, mut pool: Vec<Node<'a>>) -> Vec<Node<'a>> {
        pool.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut seen: HashMap<String, usize> = HashMap::new();
        // Near copies wait behind distinct ones.
        let mut ranked: Vec<(f64, Node<'a>)> = pool
            .into_iter()
            .map(|n| {
                let count = seen.entry(n.signature()).or_insert(0);
                *count += 1;
                (n.score - 25.0 * (*count - 1) as f64, n)
            })
            .collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut beam = Vec::new();
        for (_, mut n) in ranked {
            if beam.len() >= self.settings.beam {
                break;
            }
            let Some(open) = roll(&n.b, &n.open, self.cat) else {
                continue;
            };
            n.open = open;
            beam.push(n);
        }
        beam
    }
}

// Score weights of a partial course, per unit of each term in
// `Search::score`. Tuned on the bench against the corpus, not derived.
const TILE_WEIGHT: f64 = 10.0;
const ROOM_WEIGHT: f64 = 0.8;
/// Per small stacker an open end lacks to keep going down for its share of
/// the tiles to come.
const TOO_LOW_WEIGHT: f64 = 10.0;
/// Pieces a course aims to pass per small stacker it goes down.
const PIECES_PER_DROP: f64 = 4.0;
/// Level pieces in a row that cost nothing; more cost [`LEVEL_WEIGHT`] times
/// their number squared, per open end.
const LEVEL_FREE: f64 = 3.0;
const LEVEL_WEIGHT: f64 = 4.0;
/// Per rail between two tiles on one level.
const LEVEL_RAIL_WEIGHT: f64 = 3.0;
/// Level pieces in a row a finished course may have before it ranks lower, and
/// the tiles and rails each further one counts for.
const LEVEL_AIM: u32 = 5;
const LEVEL_RANK: i64 = 4;
/// Per tile a way that ended early is short, see [`stub`].
const STUB_WEIGHT: f64 = 8.0;
const TERRACE_WEIGHT: f64 = 12.0;
const JOIN_WEIGHT: f64 = 25.0;
/// Bonus for a motif's first use and for any use after that, in all.
const MOTIF_FIRST_USE: f64 = 6.0;
const MOTIF_MORE_USES: f64 = 8.0;
/// Per open end that could join a placed tile's free path.
const JOINABLE_WEIGHT: f64 = 10.0;
/// Per special piece used ahead of its pace over the course.
const EARLY_WEIGHT: f64 = 8.0;
const KIND_WEIGHT: f64 = 3.0;
const ACTION_WEIGHT: f64 = 6.0;
const RAIL_WEIGHT: f64 = 8.0;
/// Per step down onto a neighbour without a rail. Saved courses lose 77% of
/// their height on rails and 4% on such ledges, which slow a marble down.
const LEDGE_WEIGHT: f64 = 8.0;
/// Per zipline: its rope keeps three cells empty and goes down by at least
/// four small stackers.
const ROPE_WEIGHT: f64 = 30.0;
/// Per SkyTrax rail, besides [`RAIL_WEIGHT`]: it takes a drop of four small
/// stackers and up to three cells beside the column, which cost a course more
/// than a straight rail does.
const SLIDE_WEIGHT: f64 = 15.0;
/// Curves past this share of the tiles cost [`CURVE_WEIGHT`] each: saved
/// courses of 60 tiles and more are 46% curves, a search left alone fills
/// two thirds of a course with them.
const CURVE_SHARE: f64 = 0.5;
const CURVE_WEIGHT: f64 = 4.0;
const MISSING_REQUIRED_WEIGHT: f64 = 300.0;
/// Per way on from the open ends, at most four each.
const MOBILITY_WEIGHT: f64 = 1.5;

/// Score lost per small stacker under the tiles, before spending ahead of
/// the course's length costs more, see [`Search::stacker_cost`].
const STACKER_RATE: f64 = 0.15;

/// Score won per cell with a tile on its terrace and one underneath.
const STACKED_WEIGHT: f64 = 8.0;

/// Score lost per plate an open end is off the macro route.
const ROUTE_WEIGHT: f64 = 4.0;

/// The first `n` plate positions in a compact block: nearest first to the
/// middle of the first four, which lie two by two.
fn compact_plates(n: usize) -> Vec<(i32, i32)> {
    let mut all: Vec<(i32, i32)> = PLATE_POSITIONS
        .iter()
        .chain(MORE_PLATE_POSITIONS.iter())
        .copied()
        .collect();
    let middle = (-3, 4);
    all.sort_by_key(|p| (hex_distance(plate_centre(*p), plate_centre(middle)), *p));
    all.truncate(n);
    all
}

/// Plate (by position) whose centre is nearest to `cell`.
fn nearest_plate(b: &Builder, cell: (i32, i32)) -> Option<(i32, i32)> {
    b.plates
        .iter()
        .copied()
        .min_by_key(|p| (hex_distance(plate_centre(*p), cell), *p))
}

/// A base plate's middle cell, from the mean of its slots.
fn plate_centre(p: (i32, i32)) -> (i32, i32) {
    (p.0 + 2, p.1 - 3)
}

/// The plates in the order a path from the start's plate visits them, each
/// time going on to the nearest plate not visited yet.
fn plate_route(b: &Builder) -> Vec<(i32, i32)> {
    let Some(first) = b.tiles.first().and_then(|t| nearest_plate(b, t.cell)) else {
        return Vec::new();
    };
    let mut route = vec![first];
    let mut left: Vec<(i32, i32)> = b.plates.iter().copied().filter(|p| *p != first).collect();
    while !left.is_empty() {
        let here = plate_centre(*route.last().expect("route has a plate"));
        let (i, _) = left
            .iter()
            .enumerate()
            .min_by_key(|(_, p)| (hex_distance(plate_centre(**p), here), **p))
            .expect("plates left");
        route.push(left.remove(i));
    }
    route
}

fn hex_distance(a: (i32, i32), b: (i32, i32)) -> i32 {
    let (dq, dr) = (a.0 - b.0, a.1 - b.1);
    (dq.abs() + dr.abs() + (dq + dr).abs()) / 2
}

/// Small stackers between two terraces: small steps, as in saved courses,
/// leave stackers for more terraces, and tiles on a terrace stand on
/// stackers of their own to climb above it.
const TERRACE_STEP: (i32, i32) = (2, 6);

/// Lowest terrace, in small stackers: a rail from its surface reaches tiles
/// a few small stackers above the plates.
const LOWEST_TERRACE: (i32, i32) = (6, 9);

/// Puts clear layers on pillars as terraces, highest first, each a few cells
/// from the one before and a few small stackers lower, the lowest one a rail's
/// drop above the plates. Tiles on a terrace need stackers only above it, so
/// terraces give a course its levels without spending a column of stackers
/// under every tile. The three pillars of each terrace take at most
/// half of the stackers in all.
fn terraces(b: &mut Builder, target: usize) {
    let layers = b.stock.get(&Element::LargeClearLayer).copied().unwrap_or(0);
    let wanted = (layers as usize).min(1 + target / 20).min(8);
    if wanted == 0 {
        return;
    }
    // Pillars are stackers, never towers.
    let s = |e: Element| b.stock.get(&e).copied().unwrap_or(0);
    let budget = (2 * s(Element::Stacker) + s(Element::StackerSmall)) / 2;
    let (low, high) = LOWEST_TERRACE;
    let mut heights = vec![low + b.rng.below((high - low + 1) as usize) as i32];
    while heights.len() < wanted {
        let (low, high) = TERRACE_STEP;
        let next = heights.last().copied().unwrap_or(0)
            + low
            + b.rng.below((high - low + 1) as usize) as i32;
        if 3 * (heights.iter().sum::<i32>() + next) > budget {
            break;
        }
        heights.push(next);
    }
    if 3 * heights.iter().sum::<i32>() > budget {
        return;
    }
    let mut centres: Vec<(i32, i32)> = b.board.keys().copied().collect();
    centres.sort_unstable();
    let mut previous: Option<(i32, i32)> = None;
    for height in heights.into_iter().rev() {
        let mut candidates: Vec<(i32, i32)> = centres
            .iter()
            .copied()
            .filter(|c| previous.is_none_or(|p| (5..=7).contains(&hex_distance(*c, p))))
            .collect();
        b.rng.shuffle(&mut candidates);
        let pillars = b.rng.below(2);
        let Some(center) = candidates
            .into_iter()
            .find(|c| b.add_layer_at(*c, height, pillars))
        else {
            break;
        };
        previous = Some(center);
    }
    stack_terraces(b, target, budget);
}

/// Small stackers between a terrace and one stacked over it: room for a tile
/// with its gap under the upper one, as saved courses build it.
const STACK_GAP: (i32, i32) = (7, 10);

/// Puts further clear layers partly over the terraces, their pillars standing
/// on the terrace below where they can. A pillar on a terrace only fills the
/// gap above it, so a stacked layer costs a fraction of one on the plates,
/// and the cells under it hold tiles on the terrace below: the stacked look
/// of big saved courses. Pillars of all layers stay within `budget` small
/// stackers.
fn stack_terraces(b: &mut Builder, target: usize, budget: i32) {
    let wanted = (target / 100).saturating_sub(1).min(2);
    let base = b.layers.len();
    let mut offsets: Vec<(i32, i32)> = (-2..=2)
        .flat_map(|q| (-2..=2).map(move |r| (q, r)))
        .filter(|o| (1..=2).contains(&hex_distance(*o, (0, 0))))
        .collect();
    offsets.sort_unstable();
    for _ in 0..wanted {
        let spent: i32 = (0..b.layers.len()).map(|i| b.pillar_units(i)).sum();
        let mut lowers: Vec<usize> = (0..base).collect();
        b.rng.shuffle(&mut lowers);
        let mut placed = false;
        'lower: for lower in lowers {
            let (low, high) = STACK_GAP;
            let height =
                b.layers[lower].height + 1 + low + b.rng.below((high - low + 1) as usize) as i32;
            let mut tries = offsets.clone();
            b.rng.shuffle(&mut tries);
            for o in tries {
                let centre = (
                    b.layers[lower].center.0 + o.0,
                    b.layers[lower].center.1 + o.1,
                );
                for pillars in 0..2 {
                    if b.add_layer_on(lower, centre, height, pillars, budget - spent) {
                        placed = true;
                        break 'lower;
                    }
                }
            }
        }
        if !placed {
            break;
        }
    }
}

/// Places the starter on a free cell of `b`, a few small stackers up: on the
/// highest terrace when there is one.
fn start<'a>(mut b: Builder<'a>, cat: &Catalogue, target: usize) -> Option<Node<'a>> {
    terraces(&mut b, target);
    let mut cells: Vec<_> = match b.layers.first() {
        Some(_) => b
            .layer_cells
            .iter()
            .filter(|(_, (l, _))| *l == 0)
            .map(|(c, _)| *c)
            .collect(),
        None => b.board.keys().copied().collect(),
    };
    cells.sort_unstable();
    let cell = cells[b.rng.below(cells.len())];
    // A drop every few tiles keeps the course from going flat long before
    // it is done; the stock must still cover the stacks under the tiles.
    let budget = height_left(&b) / 6;
    // On a terrace the terraces below provide most of the height; a longer
    // course starts higher above it to have height for its rails.
    let most = if b.layers.is_empty() {
        MIN_START_RISE + 3 + target as i32 / 6
    } else {
        MIN_START_RISE + 4 + (target as i32 / 10).min(10)
    };
    // From the upper half of the range: height spent at the start is the
    // course's whole budget for drops and rails when the stock has no lift.
    let low = (MIN_START_RISE + most) / 2;
    let rise = (low + b.rng.below((most - low + 1) as usize) as i32).min(budget.max(0));
    // A splash takes its marble from a neighbour 8 small stackers higher.
    let rise = if b.required.contains(&TileKind::Splash) {
        rise.max(10)
    } else {
        rise
    };
    let mut starters = b.available(&START_TILES);
    // Courses from a spinner come out about a quarter shorter, so it starts
    // one only when required or when the stock has no other start.
    if starters.len() > 1 && !b.required.contains(&TileKind::Spinner) {
        starters.retain(|k| *k != TileKind::Spinner);
    }
    if starters.contains(&TileKind::KstStarter) {
        b.rng.shuffle(&mut starters);
    }
    starters.sort_by_key(|k| !b.required.contains(k));
    let starter = starters.first()?.clone();
    let spec = cat.get(&starter)?;
    let mut outs: Vec<u8> = spec
        .next(Port::Outside, 0)
        .iter()
        .filter_map(|t| match t.to {
            Port::Side(s) => Some(s),
            _ => None,
        })
        .collect();
    b.rng.shuffle(&mut outs);
    let rotation = b.rng.below(6) as i32;
    // On a tower with a balcony the first two pieces stand high without
    // taking stackers from the rest of the course.
    let rise = if starter == TileKind::Starter
        && rise < BALCONY_HEIGHT
        && budget >= BALCONY_HEIGHT
        && b.has_balcony()
        && b.rng.below(2) == 0
    {
        BALCONY_HEIGHT + b.rng.below(3) as i32
    } else {
        rise
    };
    let height = b.surface(cell) + rise;
    let stack = height - b.surface(cell);
    let support = b.support_for(&starter, stack);
    if !b.take_tile(&starter, stack, support) {
        return None;
    }
    let layer = b.layer_at(cell, height);
    b.occupy(cell, height);
    b.placed(&starter);
    b.tiles.push(PlannedTile {
        cell,
        kind: starter.clone(),
        rotation,
        height,
        support,
        layer,
    });
    // Longer courses let the starter send a marble out of two or three of
    // its gates, so several tracks run side by side and cross, as long as
    // there are finishes for them and one left over.
    let gates = if target >= MULTI_GATE_TILES {
        (1 + b.rng.below(outs.len()))
            .min((finishes_left(&b) - 1).max(1) as usize)
            .max(1)
    } else {
        1
    };
    let open = outs
        .iter()
        .take(gates)
        .map(|local| Open {
            tile: 0,
            cell,
            side: world_side(*local, rotation),
            height,
            level_run: 1,
            depth: 0,
            adjacent_only: false,
        })
        .collect();
    Some(Node {
        b,
        open,
        recent: vec![starter],
        ports: Vec::new(),
        joined: 0,
        motif_uses: vec![0; motifs::MOTIFS.len()],
        last_motif: None,
        stubs: 0,
        score: 0.0,
    })
}

/// Courses of about `settings.target_tiles` tiles from `stock`, each with
/// every piece in `required`, best first. See the module documentation.
pub fn generate(
    stock: &BillOfMaterials,
    required: &[TileKind],
    seed: u64,
    settings: Settings,
    deadline: Option<std::time::Instant>,
) -> Result<Generation, GenerateError> {
    generate_with(stock, required, seed, settings, deadline, None)
}

/// Like [`generate`], stopping early, as if the deadline had passed, once
/// `cancel` is set. The result then says it is truncated.
pub fn generate_with(
    stock: &BillOfMaterials,
    required: &[TileKind],
    seed: u64,
    settings: Settings,
    deadline: Option<std::time::Instant>,
    cancel: Option<&AtomicBool>,
) -> Result<Generation, GenerateError> {
    check_required(stock, required)?;
    let cat = Catalogue::shared();
    let in_stock = path_tiles_in_stock(&stock.elements);
    // Height runs out before tiles do: every way needs a small stacker every
    // few tiles, under all the tiles before it. Aiming past what the stackers
    // carry spreads them too thin and gives shorter courses.
    let carried = TILES_BY_HEIGHT * (height_units(&stock.elements) as f64).sqrt();
    let target_tiles = settings
        .target_tiles
        .min((in_stock * 9 / 10).max(4))
        .min((carried as usize).max(MIN_CARRIED));
    // A stock too small for the requested size gets about the budget of the
    // size it can build, not of the one asked for. Some headroom stays: the
    // extra rounds are what lets a big stock come close to its tile count.
    let settings = Settings {
        target_tiles,
        expansions: settings
            .expansions
            .min(Settings::for_target(target_tiles * 2).expansions),
        ..settings
    };
    let mut search = Search {
        cat,
        stock,
        settings,
        expansions: 0,
        seen: HashSet::new(),
        found: Vec::new(),
        complete: 0,
        rejected: Default::default(),
        deadline,
        cancel,
        truncated: false,
    };
    // As many plates as the course needs, not every plate in stock: saved
    // courses of a hundred pieces and more stand on about one plate per 18
    // tiles and win the rest of their room upwards, on and under terraces.
    let plates = settings.target_tiles.div_ceil(TILES_PER_PLATE).clamp(
        MIN_PLATES,
        PLATE_POSITIONS.len() + MORE_PLATE_POSITIONS.len(),
    );
    let positions = compact_plates(plates);
    // Rails count as pieces: saved courses have about four pieces for every
    // three tiles, and a course that reached its tiles early keeps looking
    // for one with its rails as well.
    let target_pieces = settings.target_tiles * 4 / 3;
    let pieces = |c: &GeneratedCourse| c.plan.tiles.len() + c.plan.rails.len();
    let long_enough = |found: &[GeneratedCourse]| {
        found
            .iter()
            .filter(|c| c.plan.tiles.len() >= settings.target_tiles && pieces(c) >= target_pieces)
            .count()
            >= 3
    };
    // Rounds of beam search from fresh starts until the budget is spent: a
    // beam that settles into a cramped corner early is not worth more
    // extensions, a new start is.
    let mut round = 0u64;
    while !search.out_of_budget() && !long_enough(&search.found) {
        let mut beam: Vec<Node> = Vec::new();
        for i in 0..settings.beam as u64 {
            let s = seed
                .wrapping_mul(0x9E37_79B9)
                .wrapping_add(round * 1009 + i);
            if let Some(b) = new_builder(cat, &stock.elements, required, s, &positions)
                && let Some(n) = start(b, cat, settings.target_tiles)
            {
                beam.push(n);
            }
        }
        round += 1;
        if beam.is_empty() {
            break;
        }
        let mut step = 0usize;
        while !beam.is_empty() && !search.out_of_budget() {
            step += 1;
            let mut pool = Vec::new();
            for n in &beam {
                if n.open.is_empty() {
                    let mut b = n.b.clone();
                    b.drop_unused_layers();
                    let plan = into_plan(b);
                    if plan.missing_required.is_empty() {
                        search.keep(plan, seed);
                    }
                    continue;
                }
                pool.extend(search.children(n));
            }
            let mut next = search.select(pool);
            if step.is_multiple_of(COMPACT_EVERY) {
                for n in next.iter_mut().take(COMPACT_LEADERS) {
                    if let Some(c) = search.compacted(n) {
                        *n = c;
                    }
                }
            }
            // Close the leaders now and then, so a run that ends in a dead end
            // still leaves courses behind.
            let big = |n: &Node| n.b.tiles.len() >= 10.min(settings.target_tiles);
            if step.is_multiple_of(CLOSE_EVERY) || next.is_empty() {
                let leaders: Vec<_> = if next.is_empty() { &beam } else { &next }
                    .iter()
                    .filter(|n| big(n))
                    .take(2)
                    .cloned()
                    .collect();
                for n in leaders {
                    if let Some(plan) = search.close(&n) {
                        search.keep(plan, seed);
                    }
                }
            }
            beam = next;
            if long_enough(&search.found) {
                break;
            }
        }
        for n in &beam {
            if let Some(plan) = search.close(n) {
                search.keep(plan, seed);
            }
        }
    }
    if search.found.is_empty() {
        return Err(GenerateError::NoCourse {
            attempts: search.expansions,
            complete: search.complete,
            rejected: search.rejected,
        });
    }
    // Longest first, courses that roll far on one level or end some of the
    // starter's ways early counting as shorter.
    search.found.sort_by_cached_key(|c| {
        let size = c.plan.tiles.len().min(settings.target_tiles) + pieces(c).min(target_pieces);
        let board = Board::from_course(&c.course.course);
        let runs = routes(&board, cat);
        let level = runs
            .iter()
            .map(|(_, r)| level_pieces(&board, r))
            .max()
            .unwrap_or(0);
        let stubs: u32 = runs
            .iter()
            .filter(|(_, r)| r.released_by.is_none())
            .map(|(_, r)| stub(r.steps.len() as u32, settings.target_tiles))
            .sum();
        (
            std::cmp::Reverse(
                size as i64
                    - LEVEL_RANK * i64::from(level.saturating_sub(LEVEL_AIM))
                    - i64::from(stubs),
            ),
            std::cmp::Reverse(c.plan.score),
        )
    });
    Ok(Generation {
        courses: diverse_first(search.found),
        complete: search.complete,
        rejected: search.rejected,
        truncated: search.truncated,
    })
}

/// What a course looks like at a glance: its tile pairs with their height
/// steps, and the cell of a small grid of descriptors it falls into (height
/// range, share of mechanisms, number of marbles).
fn looks(c: &GeneratedCourse) -> (HashSet<String>, (i32, i32, usize)) {
    let tiles = &c.plan.tiles;
    let pairs = tiles
        .windows(2)
        .map(|w| {
            format!(
                "{:?}>{:?}{}",
                w[0].kind,
                w[1].kind,
                (w[1].height - w[0].height).clamp(-9, 9)
            )
        })
        .collect();
    let top = tiles.iter().map(|t| t.height).max().unwrap_or(0);
    let actions = tiles.iter().filter(|t| is_action(&t.kind)).count();
    let share = (10 * actions / tiles.len().max(1)) as i32;
    (pairs, (top / 8, share, c.marbles.len().min(6)))
}

/// Reorders courses so the first few differ from each other: the best one
/// first, then each time the one among the nearly as long ones that is
/// furthest from those already picked, preferring a new descriptor cell.
fn diverse_first(mut found: Vec<GeneratedCourse>) -> Vec<GeneratedCourse> {
    let Some(best) = found.first().map(|c| c.plan.tiles.len()) else {
        return found;
    };
    let views: Vec<_> = found.iter().map(looks).collect();
    let close = |i: usize| found[i].plan.tiles.len() * 10 >= best * 8;
    let mut picked = vec![0usize];
    while picked.len() < 3 {
        let next = (0..found.len())
            .filter(|i| !picked.contains(i) && close(*i))
            .max_by(|&a, &b| {
                let rate = |i: usize| {
                    let distance = picked
                        .iter()
                        .map(|&p| {
                            let inter = views[i].0.intersection(&views[p].0).count() as f64;
                            let union = views[i].0.union(&views[p].0).count().max(1) as f64;
                            1.0 - inter / union
                        })
                        .fold(f64::INFINITY, f64::min);
                    let new_cell = picked.iter().all(|&p| views[p].1 != views[i].1);
                    distance + if new_cell { 0.5 } else { 0.0 }
                };
                rate(a).total_cmp(&rate(b)).then(b.cmp(&a))
            });
        let Some(next) = next else {
            break;
        };
        picked.push(next);
    }
    let mut rest: Vec<Option<GeneratedCourse>> = found.drain(..).map(Some).collect();
    let mut out: Vec<GeneratedCourse> = picked.iter().filter_map(|&i| rest[i].take()).collect();
    out.extend(rest.into_iter().flatten());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::BillOfMaterials as AppBillOfMaterials;
    use crate::app::course::SavedCourse;
    use crate::generate::build::new_builder;
    use crate::physical::{Inventory, SetRepo};
    use std::path::PathBuf;

    fn stock_of(sets: &[(&str, i32)]) -> BillOfMaterials {
        let mut repo = SetRepo::new();
        repo.read_directory(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/sets"))
            .expect("sets load");
        let inventory = Inventory {
            sets: sets.iter().map(|(s, n)| (s.to_string(), *n)).collect(),
            extra_elements: HashMap::new(),
        };
        BillOfMaterials::from_inventory(&inventory, &repo).expect("known set")
    }

    fn pieces(c: &GeneratedCourse) -> usize {
        c.plan.tiles.len() + c.plan.rails.len()
    }

    fn assert_within_stock(c: &GeneratedCourse, stock: &BillOfMaterials) {
        let saved = SavedCourse::from_bytes(&c.bytes).expect("course reads back");
        let needed = BillOfMaterials::try_from(AppBillOfMaterials::from(saved.course))
            .expect("parts map to elements");
        assert!(
            !stock.subtract(&needed).any_missing(),
            "course needs parts that are not in stock"
        );
    }

    #[test]
    fn courses_never_need_more_than_the_stock() {
        let stocks: [&[(&str, i32)]; 4] = [
            &[("starter", 1)],
            &[("starter_balance", 1)],
            &[
                ("starter", 1),
                ("action_cascade", 1),
                ("pro_ext_vertical", 1),
            ],
            &[("starter_energy", 1), ("ext_tunnel", 1)],
        ];
        for (i, sets) in stocks.iter().enumerate() {
            let stock = stock_of(sets);
            for seed in 0..3 {
                let Ok(g) = generate(
                    &stock,
                    &[],
                    seed + 10 * i as u64,
                    Settings::for_target(20),
                    None,
                ) else {
                    continue;
                };
                for c in &g.courses {
                    assert_within_stock(c, &stock);
                }
            }
        }
    }

    #[test]
    fn a_stopped_search_says_it_is_truncated() {
        let stock = stock_of(&[("starter_xxl", 1)]);
        let full = generate(&stock, &[], 2, Settings::for_target(30), None).expect("generates");
        assert!(!full.truncated);
        let cancel = AtomicBool::new(true);
        // Stopped before its first step: no course, or one marked truncated.
        if let Ok(g) = generate_with(
            &stock,
            &[],
            2,
            Settings::for_target(30),
            None,
            Some(&cancel),
        ) {
            assert!(g.truncated);
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_bytes() {
        let stock = stock_of(&[("starter", 1)]);
        let run = || {
            generate(&stock, &[], 5, Settings::for_target(20), None)
                .expect("generates")
                .courses
                .into_iter()
                .map(|c| c.bytes)
                .collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn required_pieces_end_up_in_the_course() {
        let stock = stock_of(&[("starter_xxl", 1)]);
        for kind in [TileKind::Cross, TileKind::Splash, TileKind::Cannon] {
            let g = generate(
                &stock,
                std::slice::from_ref(&kind),
                3,
                Settings::for_target(25),
                None,
            )
            .unwrap_or_else(|e| panic!("a course with a {kind:?}: {e}"));
            assert!(g.courses[0].plan.tiles.iter().any(|t| t.kind == kind));
        }
    }

    /// Every lift, drop and mechanism the search places makes it into a
    /// course that passes the final check when it is required.
    #[test]
    fn every_action_piece_can_be_required() {
        let stock = stock_of(&[
            ("starter_xxl", 1),
            ("action_cascade", 1),
            ("power_action_lever", 1),
            ("power_action_elevator", 1),
        ]);
        for kind in [
            TileKind::Cascade,
            TileKind::Lever,
            TileKind::Elevator,
            TileKind::Spiral,
            TileKind::Drop,
            TileKind::Splash,
            TileKind::Cannon,
            TileKind::Hammer,
            TileKind::Loop,
        ] {
            let g = generate(
                &stock,
                std::slice::from_ref(&kind),
                7,
                Settings::for_target(25),
                None,
            )
            .unwrap_or_else(|e| panic!("a course with a {kind:?}: {e}"));
            assert!(g.courses[0].plan.tiles.iter().any(|t| t.kind == kind));
        }
    }

    /// Track pieces, starts, screws and release pieces the search places
    /// besides the classic set each make it into a course that passes the
    /// final check when required.
    #[test]
    fn every_further_piece_can_be_required() {
        let stock = stock_of(&[
            ("starter_xxl", 1),
            ("action_jumper", 1),
            ("starter_race", 1),
            ("power_starter_xxl", 1),
            ("action_spinner", 1),
            ("action_volcano", 1),
            ("action_transfer", 1),
            ("action_spiral", 1),
            ("action_catapult", 1),
            ("action_zipline", 1),
            ("action_trampoline", 1),
        ]);
        for kind in [
            TileKind::Jumper,
            TileKind::RibbonCurve,
            TileKind::Trigger,
            TileKind::FinishTrigger,
            TileKind::Spinner,
            TileKind::Volcano,
            TileKind::Transfer,
            TileKind::ScrewSmall,
            TileKind::ScrewMedium,
            TileKind::ScrewLarge,
            TileKind::Queue,
            TileKind::Catapult,
            TileKind::ZiplineStart,
            TileKind::Trampolin0,
        ] {
            let g = generate(
                &stock,
                std::slice::from_ref(&kind),
                7,
                Settings::for_target(25),
                None,
            )
            .unwrap_or_else(|e| panic!("a course with a {kind:?}: {e}"));
            let best = &g.courses[0];
            assert!(best.plan.tiles.iter().any(|t| t.kind == kind), "{kind:?}");
            assert_within_stock(best, &stock);
        }
    }

    /// Lifts, bridges, mixers, the turntable, tilted trampolines, dropdown
    /// switches, funnels, slopes and the finish arena each make it into a
    /// course that passes the final check when required.
    #[test]
    fn every_mechanism_of_the_bigger_boxes_can_be_required() {
        let stock = stock_of(&[
            ("starter_xxl", 1),
            ("pro_starter_giant", 1),
            ("action_flip", 1),
            ("ext_bridges", 1),
            ("action_trampoline", 1),
            ("power_starter_xxl", 1),
            ("starter_energy", 1),
            ("ext_lifter", 1),
            ("advent_2025_slopes", 1),
            ("action_colorswap", 1),
        ]);
        let mut failed = Vec::new();
        for kind in [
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
            TileKind::FlexibleTwoInOneA,
            TileKind::FlexibleTwoInOneB,
            TileKind::FinishArena,
            TileKind::Catch,
            TileKind::ColorSwapEmpty,
            TileKind::ColorSwapPreloaded,
        ] {
            // A flip needs its feeder under a terrace and itself outside it,
            // which not every seed's layout offers.
            let seeds: &[u64] = if kind == TileKind::Flip {
                &[1, 9, 20]
            } else {
                &[7]
            };
            let mut last = None;
            let found = seeds.iter().find_map(|seed| {
                generate(
                    &stock,
                    std::slice::from_ref(&kind),
                    *seed,
                    Settings::for_target(25),
                    None,
                )
                .map_err(|e| last = Some(e))
                .ok()
            });
            match found.ok_or_else(|| last.expect("tried a seed")) {
                Ok(g) => {
                    let best = &g.courses[0];
                    // A marble rolls through the piece, so it does its job
                    // rather than standing at a dead end.
                    let cells: HashSet<_> = best
                        .plan
                        .tiles
                        .iter()
                        .filter(|t| t.kind == kind)
                        .map(|t| t.cell)
                        .collect();
                    assert!(
                        best.marbles
                            .iter()
                            .flatten()
                            .any(|s| cells.contains(&s.cell)),
                        "no marble passes the {kind:?}"
                    );
                    assert_within_stock(best, &stock);
                }
                Err(e) => failed.push(format!("{kind:?}: {e}")),
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }

    /// Three one-shot pieces that each need room around them fit into one
    /// course together.
    #[test]
    fn volcano_trampoline_and_catapult_fit_together() {
        let stock = stock_of(&[
            ("starter_xxl", 1),
            ("action_volcano", 1),
            ("action_trampoline", 1),
            ("action_catapult", 1),
        ]);
        let required = [TileKind::Volcano, TileKind::Trampolin0, TileKind::Catapult];
        // Two goal basins for the volcano's three marbles leave few layouts:
        // about one seed in three finds one.
        let found = [6, 7, 8].into_iter().find_map(|seed| {
            generate(&stock, &required, seed, Settings::for_target(30), None).ok()
        });
        let g = found.expect("a course with all three");
        for kind in &required {
            assert!(g.courses[0].plan.tiles.iter().any(|t| &t.kind == kind));
        }
    }

    /// A starter XXL gives a course of some fifty pieces that keeps going
    /// down, without rails or tracks that run level for long.
    #[test]
    fn a_starter_xxl_gives_a_large_course_with_slope() {
        let stock = stock_of(&[("starter_xxl", 1)]);
        let mut sizes = Vec::new();
        let mut levels = Vec::new();
        for seed in 0..5 {
            let g = generate(&stock, &[], seed, Settings::for_target(70), None).expect("generates");
            let best = &g.courses[0];
            assert_within_stock(best, &stock);
            sizes.push(pieces(best));
            let board = Board::from_course(&best.course.course);
            for (_, run) in routes(&board, Catalogue::shared()) {
                levels.push(level_pieces(&board, &run));
            }
        }
        sizes.sort_unstable();
        assert!(sizes[2] >= 45, "only {sizes:?} pieces");
        levels.sort_unstable();
        assert!(levels[levels.len() - 1] <= MAX_LEVEL_PIECES);
        assert!(levels[levels.len() / 2] <= LEVEL_AIM, "{levels:?}");
    }

    /// Tiles go under terraces as in saved courses: on the plate, far enough
    /// below the layer, never on a pillar's cell, and the course stands on
    /// only as many plates as its size needs.
    #[test]
    fn big_courses_stack_under_terraces_on_few_plates() {
        let stock = stock_of(&[("pro_starter_giant", 1), ("starter_xxl", 1)]);
        let target = 100;
        let g = generate(&stock, &[], 4, Settings::for_target(target), None).expect("generates");
        let mut stacked = 0;
        for c in g.courses.iter().take(3) {
            let plan = &c.plan;
            assert!(plan.plates.len() <= target.div_ceil(TILES_PER_PLATE));
            let mut under = HashSet::new();
            // A drop's catch sits under it on purpose, closer than the gap.
            let drops: HashSet<_> = plan
                .tiles
                .iter()
                .filter(|t| matches!(t.kind, TileKind::Drop | TileKind::Spiral))
                .map(|t| t.cell)
                .collect();
            for t in plan
                .tiles
                .iter()
                .filter(|t| t.layer.is_none() && !drops.contains(&t.cell))
            {
                for layer in &plan.layers {
                    let local = (t.cell.0 - layer.center.0, t.cell.1 - layer.center.1);
                    if hex_distance(local, (0, 0)) > 2 {
                        continue;
                    }
                    assert!(!layer.pillars.contains(&t.cell), "tile on a pillar's cell");
                    assert!(
                        t.height + crate::generate::build::UNDER_GAP <= layer.height,
                        "tile too close under a terrace"
                    );
                    under.insert(t.cell);
                }
            }
            stacked += plan
                .tiles
                .iter()
                .filter(|t| t.layer.is_some() && under.contains(&t.cell))
                .count();
        }
        assert!(
            stacked > 0,
            "no cell with a tile on a terrace and one below"
        );
    }

    /// A terrace stacked partly over a lower one stands on it where it can,
    /// pays only for the gap with those pillars, and the cells under it hold
    /// tiles on the lower terrace.
    #[test]
    fn a_terrace_can_stand_on_a_lower_one() {
        let stock = stock_of(&[("pro_starter_giant", 1), ("starter_xxl", 1)]);
        let cat = Catalogue::shared();
        let mut b = new_builder(cat, &stock.elements, &[], 1, &compact_plates(6)).expect("builder");
        let mut cells: Vec<_> = b.board.keys().copied().collect();
        cells.sort_unstable();
        let lower = cells
            .into_iter()
            .find(|c| b.add_layer_at(*c, 8, 0))
            .expect("a terrace fits");
        let stacked = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)]
            .iter()
            .flat_map(|o| [0, 1].map(|p| (*o, p)))
            .any(|(o, p)| b.add_layer_on(0, (lower.0 + o.0, lower.1 + o.1), 17, p, 1000));
        assert!(stacked, "no stacked terrace fits");
        let upper = &b.layers[1];
        assert!(upper.pillar_on.contains(&Some(0)));
        assert!(b.pillar_units(1) < 3 * upper.height);
        let (&cell, _) = b
            .lower_cells
            .iter()
            .filter(|(c, _)| !b.pillar_cells.contains(*c))
            .min()
            .expect("a cell covered twice");
        assert!(b.under_slot(cell, 10));
        assert_eq!(b.surface_at(cell, 10), 9);
        assert_eq!(b.layer_at(cell, 10), Some(0));
        assert!(!b.under_slot(cell, 3), "nothing under both terraces");
    }

    /// A longer course lets the starter send marbles out of several gates.
    #[test]
    fn long_courses_open_several_starter_gates() {
        let stock = stock_of(&[("pro_starter_giant", 1), ("starter_xxl", 1)]);
        let gates = (0..4)
            .filter_map(|seed| generate(&stock, &[], seed, Settings::for_target(60), None).ok())
            .flat_map(|g| g.courses.into_iter().take(1))
            .map(|c| {
                let start = &c.plan.tiles[0];
                c.plan
                    .tiles
                    .iter()
                    .filter(|t| hex_distance(t.cell, start.cell) == 1)
                    .count()
                    + c.plan.rails.iter().filter(|r| r.from_tile == 0).count()
            })
            .max()
            .unwrap_or(0);
        assert!(gates >= 2, "every starter used one gate");
    }

    /// How often each of these pieces turns up in a course nobody asked for
    /// it in. A measurement, not a check: run it with `--ignored`.
    #[test]
    #[ignore]
    fn probe_unrequested_use() {
        for (set, kind) in [
            ("action_jumper", TileKind::Jumper),
            ("starter_race", TileKind::RibbonCurve),
            ("power_starter_xxl", TileKind::Trigger),
            ("power_starter_xxl", TileKind::FinishTrigger),
            ("action_volcano", TileKind::Volcano),
            ("action_transfer", TileKind::Transfer),
            ("action_spiral", TileKind::ScrewMedium),
            ("action_spiral", TileKind::ScrewSmall),
            ("action_spiral", TileKind::ScrewLarge),
            ("power_action_lever", TileKind::Queue),
            ("action_catapult", TileKind::Catapult),
            ("action_zipline", TileKind::ZiplineStart),
            ("action_trampoline", TileKind::Trampolin0),
            ("action_trampoline", TileKind::Trampolin1),
            ("action_trampoline", TileKind::Trampolin2),
            ("action_flip", TileKind::Flip),
            ("ext_bridges", TileKind::Bridge),
            ("pro_action_mixer", TileKind::MixerOffsetExits),
            ("pro_action_mixer", TileKind::MixerSameExits),
            ("pro_action_mixer", TileKind::ThreeEntranceFunnel),
            ("pro_action_turntable", TileKind::Turntable),
            ("power_action_switchtrigger", TileKind::DropdownSwitchLeft),
            ("power_action_switchtrigger", TileKind::DropdownSwitchRight),
            ("ext_lifter", TileKind::LiftSmall),
            ("ext_lifter", TileKind::LiftLarge),
            ("advent_2025_slopes", TileKind::K2In1Slope),
            ("advent_2025_slopes", TileKind::KCurveSlope1),
            ("starter_energy", TileKind::FlexibleTwoInOneB),
            ("power_action_starterfinish", TileKind::FinishArena),
        ] {
            let stock = stock_of(&[("starter_xxl", 1), (set, 1)]);
            let used = (0..30)
                .filter(|seed| {
                    generate(&stock, &[], *seed, Settings::for_target(70), None)
                        .is_ok_and(|g| g.courses[0].plan.tiles.iter().any(|t| t.kind == kind))
                })
                .count();
            eprintln!("{kind:?}: {used}/30");
        }
        let stock = stock_of(&[("starter_xxl", 1), ("action_trampoline", 1)]);
        let longest = (0..30)
            .filter_map(|seed| generate(&stock, &[], seed, Settings::for_target(70), None).ok())
            .map(|g| {
                g.courses[0]
                    .plan
                    .tiles
                    .iter()
                    .filter(|t| t.kind == TileKind::Trampolin0)
                    .count()
            })
            .max()
            .unwrap_or(0);
        eprintln!("most flat trampolines in one course: {longest}");
        {}
    }

    #[test]
    fn a_big_stock_gives_a_course_of_over_100_pieces() {
        let stock = stock_of(&[("pro_starter_giant", 1), ("starter_xxl", 1)]);
        // Lengths vary between seeds, so one short course says little.
        let lengths: Vec<usize> = (0..4)
            .map(|seed| {
                let g = generate(&stock, &[], seed, Settings::for_target(140), None)
                    .expect("generates");
                assert_within_stock(&g.courses[0], &stock);
                pieces(&g.courses[0])
            })
            .collect();
        assert!(lengths.iter().any(|n| *n >= 100), "only {lengths:?} pieces");
    }
}
