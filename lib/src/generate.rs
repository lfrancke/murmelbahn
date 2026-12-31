//! Course generation: a tile catalogue, a marble-flow model to check courses,
//! and a search that lays out new courses from a given inventory.
//!
//! [`generate`] and [`generate_with`] are the only ways to get a generated
//! course. Both write every candidate in the app's save format, read it back,
//! and keep it only if the parts it needs are in stock, every required piece
//! is in it, no rail runs through a piece or another rail, every marble
//! reaches a finish with the speed model and with worse ones, and none rolls
//! far without losing height. Checks added later belong in
//! [`verify`], so no caller can skip them. The same stock, required pieces
//! and seed always give the same courses.

pub mod build;
pub mod catalogue;
pub mod demo;
pub mod flow;
mod search;
pub mod swap;
pub mod verdict;

pub use search::{Settings, generate, generate_with};

use crate::app::BillOfMaterials as AppBillOfMaterials;
use crate::app::course::SavedCourse;
use crate::app::layer::TileKind;
use crate::app::rail::RailKind;
use crate::app::scene::{CELL_RADIUS, SMALL_STACKER_HEIGHT, Scene};
use crate::app::write::skytrax_course_bytes;
use crate::generate::build::{Plan, ROPE_ROOM, can_place, swept, to_course};
use crate::generate::catalogue::{Catalogue, TileSpec};
use crate::generate::flow::{
    Board, Cell, Outcome, PlacedTile, Run, Stop, neighbour, routes, world_side,
};
use crate::physical::{BillOfMaterials, Element};
use serde::Serialize;
use snafu::Snafu;
use std::collections::{BTreeMap, HashSet};

/// A course that passed every check.
pub struct GeneratedCourse {
    pub plan: Plan,
    /// The course in the app's save format.
    pub bytes: Vec<u8>,
    pub course: SavedCourse,
    /// The way of one marble per switch state, in order.
    pub marbles: Vec<Vec<MarbleStep>>,
    /// Seed of the search that found the course; the same seed, stock and
    /// settings find it again.
    pub seed: u64,
}

/// One step of a marble through a generated course.
#[derive(Clone, Debug, Serialize)]
pub struct MarbleStep {
    pub cell: Cell,
    pub entered: Option<u8>,
    pub left: Option<u8>,
}

/// Why a complete layout was thrown away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum Rejection {
    /// The course could not be written in the save format.
    Write,
    /// The written course did not parse again.
    Reparse,
    /// A part has no physical element.
    UnmappedElement,
    /// The course needs parts that are not in stock.
    PartsNotOwned,
    NoStarter,
    /// A required piece is not in the layout.
    RequiredMissing,
    /// A rail runs through a piece, a stack or another rail.
    Collision,
    /// A marble runs out of speed before a finish.
    TooSlow,
    /// A marble stops anywhere but in a finish, coming to rest included.
    MarbleDoesNotFinish,
    /// More than one marble reaches a piece that works only once per run.
    OneShotReused,
    /// A marble passes more than [`MAX_LEVEL_PIECES`] pieces on one level.
    TooFlat,
    /// A marble gets stuck or lost once the pieces run a little worse.
    NoMargin,
}

/// Most pieces a marble may pass in a row without losing height, level rails
/// counted as pieces. Saved courses rarely go past ten tiles on one level. A
/// guess until a table test shows where a marble stops.
pub const MAX_LEVEL_PIECES: u32 = 8;

/// The longest stretch of pieces on one level a marble passes, level rails
/// counted as pieces.
pub(crate) fn level_pieces(board: &Board, run: &Run) -> u32 {
    let mut longest = 0;
    let mut level = 0;
    let mut previous: Option<&PlacedTile> = None;
    for step in &run.steps {
        let tile = &board.tiles[step.tile];
        level = match previous {
            Some(p) if p.height == tile.height => {
                level + 1 + u32::from(cells_apart(p.cell, tile.cell) > 1)
            }
            _ => 1,
        };
        longest = longest.max(level);
        previous = Some(tile);
    }
    longest
}

fn cells_apart(a: Cell, b: Cell) -> i32 {
    let (dq, dr) = (a.0 - b.0, a.1 - b.1);
    (dq.abs() + dr.abs() + (dq + dr).abs()) / 2
}

/// Small stackers above a catapult a piece under the throw may stand. The arc
/// passes about 15 above the catapult over both cells and is down to 7 at the
/// far edge of the second; saved throws pass over pieces up to 6 higher.
const THROW_ROOM: f32 = 5.0;

/// Whether a tile or rail stands in the way of a zipline's weight or of the
/// marble a catapult throws onto a catch.
pub(crate) fn way_blocked(board: &Board) -> bool {
    let straight = |from: usize, cells: u8, limit: &dyn Fn(f32) -> f32| {
        let origin = &board.tiles[from];
        let away = world_side(3, origin.rotation);
        let mut cell = origin.cell;
        (1..cells).any(|k| {
            cell = neighbour(cell, away);
            let limit = limit(f32::from(k) / f32::from(cells));
            board.tiles_at(cell).any(|(_, t)| t.height as f32 > limit)
                || board.rails.iter().any(|((start, side), links)| {
                    links.iter().any(|link| {
                        let apart = cells_apart(*start, link.to.0);
                        let crosses =
                            std::iter::successors(Some(*start), |c| Some(neighbour(*c, *side)))
                                .take(apart as usize)
                                .skip(1)
                                .any(|c| c == cell);
                        crosses
                            && link
                                .from_height
                                .is_some_and(|h| h / SMALL_STACKER_HEIGHT > limit)
                    })
                })
        })
    };
    board.ropes.iter().any(|(start, end)| {
        let top = board.tiles[*start].height as f32;
        let drop = top - board.tiles[*end].height as f32;
        straight(*start, 4, &|share| top - drop * share - ROPE_ROOM)
    }) || (0..board.tiles.len()).any(|i| {
        let tile = &board.tiles[i];
        tile.kind == TileKind::Catapult && straight(i, 3, &|_| tile.height as f32 + THROW_ROOM)
    })
}

/// Whether every marble finishes or sets others free, one at least finishes,
/// and no one-shot piece is needed twice.
fn every_marble_arrives(board: &Board, cat: &Catalogue) -> bool {
    let runs = routes(board, cat);
    runs.iter().any(|(_, r)| r.outcome == Outcome::Finished)
        && runs
            .iter()
            .all(|(_, r)| matches!(r.outcome, Outcome::Finished | Outcome::Released))
        && !one_shot_reused(board, cat, runs.iter().map(|(_, r)| r))
}

/// What one search produced.
pub struct Generation {
    /// Distinct courses that passed every check, highest score first.
    pub courses: Vec<GeneratedCourse>,
    /// Complete layouts the search checked.
    pub complete: usize,
    pub rejected: BTreeMap<Rejection, usize>,
    /// The wall-clock safety net or a cancellation stopped the search before
    /// its step budget ran out, so the same parameters may give other courses
    /// on another run. Such a result must not be cached as the permalink's.
    pub truncated: bool,
}

#[derive(Debug, Snafu)]
pub enum GenerateError {
    #[snafu(display("the generator cannot place a required {kind:?} yet"))]
    CannotPlace { kind: TileKind },

    #[snafu(display("a required {kind:?} is not in stock"))]
    NotInStock { kind: TileKind },

    #[snafu(display(
        "no course passed the checks in {attempts} steps ({complete} complete layouts, rejected: {rejected:?})"
    ))]
    NoCourse {
        attempts: u64,
        complete: usize,
        rejected: BTreeMap<Rejection, usize>,
    },
}

/// Checks that every required piece can be placed and is in stock, counting
/// each entry of `required` as one piece.
pub(crate) fn check_required(
    stock: &BillOfMaterials,
    required: &[TileKind],
) -> Result<(), GenerateError> {
    let mut needed: std::collections::HashMap<Element, i32> = std::collections::HashMap::new();
    for kind in required {
        if !can_place(kind) {
            return Err(GenerateError::CannotPlace { kind: kind.clone() });
        }
        for element in Element::elements_for_tilekind(kind) {
            *needed.entry(element).or_default() += 1;
        }
    }
    for kind in required {
        for element in Element::elements_for_tilekind(kind) {
            if stock.elements.get(&element).copied().unwrap_or(0) < needed[&element] {
                return Err(GenerateError::NotInStock { kind: kind.clone() });
            }
        }
    }
    Ok(())
}

/// Writes the plan in the save format, reads it back and checks parts and
/// marble paths.
pub(crate) fn verify(
    plan: Plan,
    cat: &Catalogue,
    stock: &BillOfMaterials,
    seed: u64,
) -> Result<GeneratedCourse, Rejection> {
    if !plan.missing_required.is_empty() {
        return Err(Rejection::RequiredMissing);
    }
    let (header, course) = to_course(&plan, cat);
    let bytes = skytrax_course_bytes(&header, &course).map_err(|_| Rejection::Write)?;
    let parsed = SavedCourse::from_bytes(&bytes).map_err(|_| Rejection::Reparse)?;

    let app_bom = AppBillOfMaterials::from(&parsed.course);
    let needed = BillOfMaterials::try_from(app_bom).map_err(|_| Rejection::UnmappedElement)?;
    if stock.subtract(&needed).any_missing() {
        return Err(Rejection::PartsNotOwned);
    }

    if collides(&Scene::from_course(&parsed.course)) {
        return Err(Rejection::Collision);
    }

    let board = Board::from_course(&parsed.course);
    if way_blocked(&board) {
        return Err(Rejection::Collision);
    }
    if !board
        .tiles
        .iter()
        .any(|t| cat.get(&t.kind).is_some_and(|s| s.is_start()))
    {
        return Err(Rejection::NoStarter);
    }
    // Every marble of the run: one per attached gate of a starter, or one
    // after another out of a dome starter until the switch positions repeat,
    // plus the marbles a splash or cannon sets free. Each has to finish,
    // except a marble that sets others free and stays in the piece.
    let runs: Vec<_> = routes(&board, cat)
        .into_iter()
        .map(|(_, run)| run)
        .collect();
    if one_shot_reused(&board, cat, &runs) {
        return Err(Rejection::OneShotReused);
    }
    let finished = |r: &&Run| r.outcome == Outcome::Finished;
    if runs.iter().any(|r| finished(&r))
        && runs
            .iter()
            .all(|r| r.outcome == Outcome::Finished || r.outcome == Outcome::Released)
    {
        if runs
            .iter()
            .any(|r| level_pieces(&board, r) > MAX_LEVEL_PIECES)
        {
            return Err(Rejection::TooFlat);
        }
        if Catalogue::worse()
            .iter()
            .any(|worse| !every_marble_arrives(&board, worse))
        {
            return Err(Rejection::NoMargin);
        }
        let marbles = runs
            .iter()
            .map(|r| {
                r.steps
                    .iter()
                    .map(|s| MarbleStep {
                        cell: board.tiles[s.tile].cell,
                        entered: s.entered,
                        left: s.left,
                    })
                    .collect()
            })
            .collect();
        return Ok(GeneratedCourse {
            plan,
            bytes,
            course: parsed,
            marbles,
            seed,
        });
    }
    if runs
        .iter()
        .any(|r| matches!(r.stop, Some(Stop::TooSlow { .. })))
    {
        return Err(Rejection::TooSlow);
    }
    Err(Rejection::MarbleDoesNotFinish)
}

/// Whether a piece works only once per run: a lift or launch that stays
/// spent, a cannon that fires its waiting marble, a catapult, or a piece that
/// lets out its waiting marbles. A bridge is left out: once unfolded it stays
/// a rail every later marble may cross.
pub fn is_one_shot(spec: &TileSpec) -> bool {
    spec.lifts.iter().any(|l| l.once)
        || spec.launches.iter().any(|l| l.once)
        || !spec.fires.is_empty()
        || spec.throw.is_some()
        || !spec.releases.is_empty()
}

/// Whether more than one marble arrives at a one-shot piece. A marble that a
/// piece lets out starts in that piece and does not count as arriving there.
fn one_shot_reused<'r>(
    board: &Board,
    cat: &Catalogue,
    runs: impl IntoIterator<Item = &'r Run>,
) -> bool {
    let mut arrivals: BTreeMap<usize, usize> = BTreeMap::new();
    for run in runs {
        let mut seen = HashSet::new();
        for (i, step) in run.steps.iter().enumerate() {
            let origin = i == 0 && (run.released_by.is_some() || step.entered.is_none());
            if !origin && seen.insert(step.tile) {
                *arrivals.entry(step.tile).or_default() += 1;
            }
        }
    }
    arrivals
        .into_iter()
        .any(|(tile, count)| count > 1 && cat.get(&board.tiles[tile].kind).is_some_and(is_one_shot))
}

/// Cell a point on the ground plane lies in, inverting the scene's
/// `(1.5 R x, sqrt(3) R (y + x / 2))` cell centres.
fn cell_at(x: f32, z: f32) -> [i32; 2] {
    let q = x / (1.5 * CELL_RADIUS);
    let r = z / (3f32.sqrt() * CELL_RADIUS) - q / 2.0;
    let s = -q - r;
    let (mut rq, mut rr, rs) = (q.round(), r.round(), s.round());
    let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs - s).abs());
    if dq > dr && dq > ds {
        rq = -rr - rs;
    } else if dr > ds {
        rr = -rq - rs;
    }
    [rq as i32, rr as i32]
}

/// A rail's two end points and the cells they are in.
type RailSegment = ([f32; 3], [f32; 3], [i32; 2], [i32; 2]);

/// Room a marble and its rail need above a piece, in world units.
const RAIL_CLEARANCE: f32 = 0.6;

/// Whether a rail runs through a cell whose stack or piece reaches up to it,
/// or crosses another rail at about the same height.
pub(crate) fn collides(scene: &Scene) -> bool {
    // Top of the highest piece in each cell. A tile stands on its stack, so
    // its cell is blocked from the floor up to its top.
    let mut tops: BTreeMap<[i32; 2], f32> = BTreeMap::new();
    for t in &scene.tiles {
        let height = if matches!(
            t.kind,
            TileKind::StackerTowerOpened | TileKind::StackerTowerClosed
        ) {
            14.0
        } else {
            1.5
        };
        let top = (t.level as f32 + height) * SMALL_STACKER_HEIGHT;
        let entry = tops.entry(t.cell).or_insert(top);
        *entry = entry.max(top);
    }
    let segments: Vec<RailSegment> = scene
        .rails
        .iter()
        .filter_map(|r| {
            Some((
                r.ends[0].point?,
                r.ends[1].point?,
                r.ends[0].cell,
                r.ends[1].cell,
            ))
        })
        .collect();
    // A SkyTrax rail swings out into the cells beside its column: no piece
    // there may reach up to its lower end, and no other rail pass at its
    // height.
    for (n, rail) in scene.rails.iter().enumerate() {
        let [a, b] = &rail.ends;
        let (Some(pa), Some(pb)) = (a.point, b.point) else {
            continue;
        };
        let (upper, lower) = if pa[1] >= pb[1] { (a, b) } else { (b, a) };
        let (high, low) = (pa[1].max(pb[1]), pa[1].min(pb[1]));
        let from = (upper.cell[0], upper.cell[1]);
        let cells = swept(&rail.kind, from, upper.side as u8, lower.side as u8);
        for (q, r) in cells {
            if tops
                .get(&[q, r])
                .is_some_and(|top| *top > low - RAIL_CLEARANCE)
            {
                return true;
            }
            let passes = |a: &[f32; 3], b: &[f32; 3]| {
                (0..=20).any(|i| {
                    let t = i as f32 / 20.0;
                    let y = a[1] + (b[1] - a[1]) * t;
                    cell_at(a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t) == [q, r]
                        && (low - RAIL_CLEARANCE..=high + RAIL_CLEARANCE).contains(&y)
                })
            };
            if scene.rails.iter().enumerate().any(|(m, other)| {
                m != n
                    && other.kind == RailKind::Straight
                    && matches!((other.ends[0].point, other.ends[1].point), (Some(a), Some(b)) if passes(&a, &b))
            }) {
                return true;
            }
        }
    }
    for (a, b, ca, cb) in &segments {
        for i in 1..20 {
            let t = i as f32 / 20.0;
            let p = [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ];
            let cell = cell_at(p[0], p[2]);
            if cell == *ca || cell == *cb {
                continue;
            }
            if tops
                .get(&cell)
                .is_some_and(|top| *top > p[1] - RAIL_CLEARANCE)
            {
                return true;
            }
        }
    }
    for (i, (a1, b1, ..)) in segments.iter().enumerate() {
        for (a2, b2, ..) in &segments[i + 1..] {
            let (d1x, d1z) = (b1[0] - a1[0], b1[2] - a1[2]);
            let (d2x, d2z) = (b2[0] - a2[0], b2[2] - a2[2]);
            let denom = d1x * d2z - d1z * d2x;
            if denom.abs() < 1e-6 {
                continue;
            }
            let (ox, oz) = (a2[0] - a1[0], a2[2] - a1[2]);
            let t = (ox * d2z - oz * d2x) / denom;
            let u = (ox * d1z - oz * d1x) / denom;
            if (0.02..0.98).contains(&t) && (0.02..0.98).contains(&u) {
                let y1 = a1[1] + (b1[1] - a1[1]) * t;
                let y2 = a2[1] + (b2[1] - a2[1]) * u;
                if (y1 - y2).abs() < 2.0 * RAIL_CLEARANCE {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::placement::PlacedTile as ScenePiece;
    use crate::app::scene::SceneRail;
    use crate::generate::build::{
        KST_HEIGHT, PlannedTile, ROPE_DROP, SLIDES, Support, is_skytrax, placeable_kinds,
    };
    use crate::generate::flow::Step;

    fn run(steps: &[(usize, Option<u8>)], released_by: Option<usize>) -> Run {
        Run {
            outcome: Outcome::Finished,
            steps: steps
                .iter()
                .map(|&(tile, entered)| Step {
                    tile,
                    entered,
                    left: None,
                    flight: false,
                    hole: None,
                    time: 0.0,
                    waits: None,
                })
                .collect(),
            stop: None,
            released_by,
            sequence: 0,
            spent: false,
        }
    }

    fn cannon_board() -> Board {
        let tile = |kind, cell| PlacedTile {
            cell,
            kind,
            rotation: 0,
            height: 0,
        };
        Board {
            tiles: vec![
                tile(TileKind::Starter, (0, 0)),
                tile(TileKind::Cannon, (0, -1)),
                tile(TileKind::GoalBasin, (0, -2)),
            ],
            ..Board::default()
        }
    }

    /// A starter and `count` crossings in a straight line, all on one level,
    /// into a finish.
    fn level_line(count: i32) -> Board {
        let tile = |kind, n: i32, rotation| PlacedTile {
            cell: (0, -n),
            kind,
            rotation,
            height: 0,
        };
        let mut tiles = vec![tile(TileKind::Starter, 0, 0)];
        tiles.extend((1..=count).map(|n| tile(TileKind::Cross, n, 0)));
        tiles.push(tile(TileKind::GoalBasin, count + 1, 3));
        Board {
            tiles,
            ..Board::default()
        }
    }

    #[test]
    fn a_long_level_line_arrives_only_with_the_apps_pieces() {
        let board = level_line(15);
        assert!(every_marble_arrives(&board, Catalogue::shared()));
        assert!(
            Catalogue::worse()
                .iter()
                .any(|cat| !every_marble_arrives(&board, cat))
        );
        let (_, run) = &routes(&board, Catalogue::shared())[0];
        assert_eq!(level_pieces(&board, run), 17);
        let short = level_line(4);
        assert!(
            Catalogue::worse()
                .iter()
                .all(|cat| every_marble_arrives(&short, cat))
        );
    }

    #[test]
    fn two_marbles_through_one_cannon_are_rejected() {
        let runs = vec![
            run(&[(0, None), (1, Some(3))], None),
            run(&[(0, None), (1, Some(3))], None),
        ];
        assert!(one_shot_reused(&cannon_board(), Catalogue::shared(), &runs));
    }

    #[test]
    fn a_cannon_shot_does_not_count_as_a_second_marble() {
        let runs = vec![
            run(&[(0, None), (1, Some(3))], None),
            run(&[(1, None), (2, Some(3))], Some(0)),
        ];
        assert!(!one_shot_reused(
            &cannon_board(),
            Catalogue::shared(),
            &runs
        ));
    }
    use crate::physical::{Inventory, SetRepo};
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn stock_of(sets: &[&str]) -> BillOfMaterials {
        let mut repo = SetRepo::new();
        repo.read_directory(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/sets"))
            .expect("sets load");
        let inventory = Inventory {
            sets: sets.iter().map(|s| (s.to_string(), 1)).collect(),
            extra_elements: HashMap::new(),
        };
        BillOfMaterials::from_inventory(&inventory, &repo).expect("known set")
    }

    /// Every rail end of a generated course sits on an exit of a tile in its
    /// cell, at that exit's height, and no two tiles with exits share a cell
    /// and level, the same invariants the corpus test checks for saved
    /// courses.
    fn assert_scene_consistent(course: &GeneratedCourse) {
        let scene = Scene::from_course(&course.course.course);
        let cat = Catalogue::shared();
        let mut seen = HashSet::new();
        for t in &scene.tiles {
            if cat.get(&t.kind).is_some_and(|s| !s.exits.is_empty()) {
                assert!(
                    seen.insert((t.cell, t.level)),
                    "two tiles at {:?} {}",
                    t.cell,
                    t.level
                );
            }
        }
        for rail in &scene.rails {
            for end in &rail.ends {
                let point = end.point.expect("rail end has a position");
                let fits = scene.tiles.iter().filter(|t| t.cell == end.cell).any(|t| {
                    let local = (end.side + t.rotation).rem_euclid(6) as u8;
                    cat.get(&t.kind).is_some_and(|s| {
                        s.exits.iter().filter(|e| e.side == local).any(|e| {
                            let y = t.level as f32 * SMALL_STACKER_HEIGHT + e.height;
                            (y - point[1]).abs() < 0.05
                        })
                    })
                });
                assert!(
                    fits,
                    "rail end at {:?} side {} off a tile exit",
                    end.cell, end.side
                );
            }
        }
    }

    /// With towers in stock, high tiles stand on them; the course writes,
    /// reads back with the tower holding the tile, and keeps its rails on the
    /// tiles' exits.
    #[test]
    fn high_tiles_stand_on_towers() {
        let stock = stock_of(&["pro_starter_vertical", "starter_xxl"]);
        let course = (1..12)
            .filter_map(|seed| generate(&stock, &[], seed, Settings::for_target(60), None).ok())
            .flat_map(|g| g.courses)
            .find(|c| {
                c.plan
                    .tiles
                    .iter()
                    .any(|t| matches!(t.support, Support::Tower { .. }))
            })
            .expect("a course with a tower");
        let scene = Scene::from_course(&course.course.course);
        let on_tower = course
            .plan
            .tiles
            .iter()
            .find(|t| matches!(t.support, Support::Tower { .. }))
            .unwrap();
        let placed = scene
            .tiles
            .iter()
            .find(|t| t.cell == [on_tower.cell.0, on_tower.cell.1] && t.kind == on_tower.kind)
            .expect("tile on the tower is placed");
        assert_eq!(placed.level, on_tower.height);
        assert_scene_consistent(&course);
    }

    /// A double balcony lies on a tower and holds the tile over the tower and
    /// the one beside it, at their planned heights, with nothing under the
    /// second one.
    #[test]
    fn double_balconies_read_back_as_planned() {
        let stock = stock_of(&["pro_starter_giant"]);
        let courses: Vec<_> = (1..12)
            .filter_map(|seed| generate(&stock, &[], seed, Settings::for_target(35), None).ok())
            .flat_map(|g| g.courses)
            .filter(|c| c.plan.elements.contains_key(&Element::DoubleBalcony))
            .take(20)
            .collect();
        assert!(!courses.is_empty(), "no course with a double balcony");
        for course in &courses {
            assert_scene_consistent(course);
            let scene = Scene::from_course(&course.course.course);
            let tiles = &course.plan.tiles;
            let find = |t: &PlannedTile| {
                scene
                    .tiles
                    .iter()
                    .find(|s| {
                        s.cell == [t.cell.0, t.cell.1] && s.kind == t.kind && s.level == t.height
                    })
                    .expect("tile is where it was planned")
            };
            let mut balconies = 0;
            for (i, tile) in tiles.iter().enumerate() {
                let Support::Beside(on) = tile.support else {
                    continue;
                };
                balconies += 1;
                let main = &tiles[on];
                assert!(matches!(main.support, Support::Balcony { .. }));
                assert_eq!(cells_apart(main.cell, tile.cell), 1);
                let (first, second) = (find(main), find(tile));
                assert_eq!(first.holder, second.holder);
                let balcony = scene
                    .tiles
                    .iter()
                    .find(|t| t.retainer == Some(first.holder))
                    .expect("a holder");
                assert_eq!(balcony.kind, TileKind::DoubleBalcony);
                assert_eq!(balcony.cell, [main.cell.0, main.cell.1]);
                assert_eq!(balcony.level + 1 + first.stackers, first.level);
                assert_eq!(balcony.level + 1 + second.stackers, second.level);
                let below = scene
                    .tiles
                    .iter()
                    .filter(|t| t.cell == second.cell && t.level < second.level)
                    .count();
                assert_eq!(below, 0, "something stands under tile {i}");
            }
            let on_towers = tiles
                .iter()
                .filter(|t| matches!(t.support, Support::Balcony { .. }))
                .count();
            assert_eq!(on_towers, balconies);
            assert_eq!(
                course.plan.elements[&Element::DoubleBalcony],
                balconies as i32
            );
        }
    }

    /// Clear layers and their pillars read back as planned, with every tile
    /// on a layer at its height.
    #[test]
    fn clear_layers_read_back_as_planned() {
        let stock = stock_of(&["starter_xxl"]);
        let course = generate(&stock, &[], 7, Settings::for_target(35), None)
            .expect("generates")
            .courses
            .into_iter()
            .find(|c| !c.plan.layers.is_empty())
            .expect("a course with a clear layer");
        let scene = Scene::from_course(&course.course.course);
        for layer in &course.plan.layers {
            assert!(
                scene
                    .layers
                    .iter()
                    .any(|l| l.kind == crate::app::layer::LayerKind::LargeLayer
                        && l.cell == [layer.center.0, layer.center.1]
                        && l.upper == layer.height + 1)
            );
        }
        assert_eq!(scene.pillars.len(), 3 * course.plan.layers.len());
        for tile in course.plan.tiles.iter().filter(|t| t.layer.is_some()) {
            assert!(
                scene
                    .tiles
                    .iter()
                    .any(|t| t.cell == [tile.cell.0, tile.cell.1]
                        && t.kind == tile.kind
                        && t.level == tile.height)
            );
        }
        assert_scene_consistent(&course);
    }

    /// A required drop stands on a clear layer over a catch on the plate;
    /// the marble falls through the layer into the catch and goes on.
    #[test]
    fn a_drop_hands_the_marble_to_a_catch_below() {
        let stock = stock_of(&["starter_xxl"]);
        let course = generate(&stock, &[TileKind::Drop], 3, Settings::for_target(25), None)
            .expect("a course with a drop")
            .courses
            .remove(0);
        let board = Board::from_course(&course.course.course);
        let through = routes(&board, Catalogue::shared()).iter().any(|(_, r)| {
            r.steps.windows(2).any(|w| {
                board.tiles[w[0].tile].kind == TileKind::Drop
                    && board.tiles[w[1].tile].kind == TileKind::Catch
            })
        });
        assert!(through, "a marble falls from the drop into the catch");
        assert_scene_consistent(&course);
    }

    fn skytrax_boxes() -> BillOfMaterials {
        stock_of(&["starter_xxl", "action_xxl_skytrax", "ext_skytrax"])
    }

    /// Kinds of the tiles marbles pass.
    fn passed(course: &GeneratedCourse) -> HashSet<TileKind> {
        let board = Board::from_course(&course.course.course);
        routes(&board, Catalogue::shared())
            .iter()
            .flat_map(|(_, r)| r.steps.iter())
            .map(|s| board.tiles[s.tile].kind.clone())
            .collect()
    }

    #[test]
    fn a_marble_passes_every_required_skytrax_piece() {
        let stock = skytrax_boxes();
        let kinds: Vec<_> = placeable_kinds().into_iter().filter(is_skytrax).collect();
        assert_eq!(kinds.len(), 22);
        for kind in kinds {
            let required = std::slice::from_ref(&kind);
            let made = generate(&stock, required, 3, Settings::for_target(20), None)
                .unwrap_or_else(|e| panic!("{kind:?}: {e}"));
            for course in &made.courses {
                assert!(passed(course).contains(&kind), "no marble in {kind:?}");
                assert_scene_consistent(course);
            }
        }
    }

    /// SkyTrax pieces read back at their planned heights, on pillars and on
    /// each other, every kind of SkyTrax rail gets used, and a marble rolls
    /// down it.
    #[test]
    fn skytrax_columns_and_slides_read_back_as_planned() {
        let stock = skytrax_boxes();
        let mut slides = HashSet::new();
        let (mut pillars, mut stacked) = (false, false);
        for seed in 1..40 {
            let Ok(made) = generate(&stock, &[], seed, Settings::for_target(35), None) else {
                continue;
            };
            for course in &made.courses {
                assert_scene_consistent(course);
                let board = Board::from_course(&course.course.course);
                for t in &course.plan.tiles {
                    assert!(
                        board
                            .tiles
                            .iter()
                            .any(|b| (b.cell, &b.kind, b.height) == (t.cell, &t.kind, t.height)),
                        "{t:?} reads back elsewhere"
                    );
                    match t.support {
                        Support::Pillar { low, .. } => {
                            pillars = true;
                            assert!(low > 0 || is_skytrax(&t.kind), "{t:?}");
                        }
                        Support::Piece(below) => {
                            stacked = true;
                            let below = &course.plan.tiles[below];
                            assert!(is_skytrax(&t.kind) && is_skytrax(&below.kind));
                            assert_eq!(t.height - below.height, KST_HEIGHT);
                        }
                        _ => {}
                    }
                }
                let runs = routes(&board, Catalogue::shared());
                for rail in &course.plan.rails {
                    if rail.kind == RailKind::Straight {
                        continue;
                    }
                    let end = |i: usize| (course.plan.tiles[i].cell, course.plan.tiles[i].height);
                    let at = |i: usize| (board.tiles[i].cell, board.tiles[i].height);
                    assert!(
                        runs.iter().any(|(_, r)| r.steps.windows(2).any(|w| {
                            at(w[0].tile) == end(rail.from_tile)
                                && at(w[1].tile) == end(rail.to_tile)
                        })),
                        "no marble on {rail:?}"
                    );
                    assert!(
                        runs.iter()
                            .flat_map(|(_, r)| r.steps.windows(2))
                            .filter(|w| at(w[1].tile) == end(rail.from_tile))
                            .all(|w| w[1].entered.is_some()),
                        "a marble falls right before {rail:?}"
                    );
                    slides.insert(rail.kind.clone());
                }
            }
            if slides.len() == SLIDES.len() && pillars && stacked {
                return;
            }
        }
        panic!("pillars {pillars}, stacked {stacked}, only {slides:?}");
    }

    /// A pair of pieces at `heights` along side 0, the second one `cells`
    /// cells on, and a curve at `height` in the cell after the first.
    fn pair_over_curve(kinds: [TileKind; 2], heights: [i32; 2], cells: i32, height: i32) -> Board {
        let tile = |kind: TileKind, distance: i32, height| PlacedTile {
            cell: (0, -distance),
            kind,
            rotation: 3,
            height,
        };
        let [first, second] = kinds;
        let ropes = match first {
            TileKind::ZiplineStart => HashMap::from([(0, 1)]),
            _ => HashMap::new(),
        };
        Board {
            tiles: vec![
                tile(first, 0, heights[0]),
                tile(second, cells, heights[1]),
                tile(TileKind::Curve, 1, height),
            ],
            ropes,
            ..Board::default()
        }
    }

    #[test]
    fn a_zipline_needs_room_under_its_rope() {
        let kinds = [TileKind::ZiplineStart, TileKind::ZiplineEnd];
        let over = |height| pair_over_curve(kinds.clone(), [11, 7], 4, height);
        assert!(!way_blocked(&over(6)));
        assert!(way_blocked(&over(7)));
        assert!(way_blocked(&over(14)));
        let mut rail = over(0);
        rail.add_rail(((-1, -2), 2), Some(3.0), ((1, -2), 5), Some(3.0));
        assert!(way_blocked(&rail));
    }

    #[test]
    fn a_throw_needs_room_under_its_arc() {
        let kinds = [TileKind::Catapult, TileKind::Catch];
        let over = |height| pair_over_curve(kinds.clone(), [6, 4], 3, height);
        assert!(!way_blocked(&over(11)));
        assert!(way_blocked(&over(12)));
    }

    /// Every rope in a generated course goes down and hangs over empty cells,
    /// also once later pieces are placed and stacks are lowered.
    #[test]
    fn generated_ziplines_slope_down_over_empty_cells() {
        let stock = stock_of(&["starter_xxl", "action_zipline"]);
        let mut ropes = 0;
        for seed in 1..6 {
            let required = [TileKind::ZiplineStart];
            let made = generate(&stock, &required, seed, Settings::for_target(35), None)
                .expect("a course with a zipline");
            for course in made.courses.iter().take(3) {
                let board = Board::from_course(&course.course.course);
                assert!(!way_blocked(&board));
                for (start, end) in &board.ropes {
                    ropes += 1;
                    let (start, end) = (&board.tiles[*start], &board.tiles[*end]);
                    assert!(ROPE_DROP.contains(&(start.height - end.height)));
                    let away = world_side(3, start.rotation);
                    let mut cell = start.cell;
                    for _ in 1..4 {
                        cell = neighbour(cell, away);
                        let surface = course
                            .plan
                            .layers
                            .iter()
                            .filter(|l| cells_apart(l.center, cell) <= 2)
                            .map(|l| l.height + 1)
                            .max()
                            .unwrap_or(0);
                        assert!(
                            board.tiles_at(cell).all(|(_, t)| t.height < surface),
                            "a tile under the rope at {cell:?}"
                        );
                    }
                }
            }
        }
        assert!(ropes > 0);
    }

    /// Height goes on rails, as in saved courses, where a rail is left.
    #[test]
    fn courses_go_down_on_rails_rather_than_on_ledges() {
        for sets in [&["starter"][..], &["starter_xxl"]] {
            let stock = stock_of(sets);
            let (mut ledges, mut slopes) = (0, 0);
            for seed in 1..6 {
                let made =
                    generate(&stock, &[], seed, Settings::for_target(35), None).expect("generates");
                let plan = &made.courses[0].plan;
                let board = Board::from_course(&made.courses[0].course.course);
                let mut steps = HashSet::new();
                for (_, run) in routes(&board, Catalogue::shared()) {
                    steps.extend(run.steps.windows(2).map(|w| (w[0].tile, w[1].tile)));
                }
                ledges += steps
                    .iter()
                    .map(|(a, b)| (&board.tiles[*a], &board.tiles[*b]))
                    .filter(|(a, b)| {
                        cells_apart(a.cell, b.cell) == 1 && (1..=2).contains(&(a.height - b.height))
                    })
                    .count();
                slopes += plan
                    .rails
                    .iter()
                    .filter(|r| plan.tiles[r.from_tile].height > plan.tiles[r.to_tile].height)
                    .count();
            }
            assert!(
                3 * ledges < slopes,
                "{sets:?}: {ledges} ledges, {slopes} sloped rails"
            );
        }
    }

    /// The action box has eight stackers and no other start or finish.
    #[test]
    fn a_skytrax_action_box_alone_gives_courses() {
        let stock = stock_of(&["action_m_skytrax"]);
        let made = generate(&stock, &[], 1, Settings::for_target(15), None).expect("generates");
        let kinds = passed(&made.courses[0]);
        assert!(kinds.contains(&TileKind::KstStarter) && kinds.contains(&TileKind::KstFinish));
    }

    /// A slide from side 0 to side 1 of the cell at the origin, over a piece
    /// `level` small stackers up in one of the cells it swings out into.
    fn slide_past(level: i32) -> Scene {
        let tile = |kind, cell, level| ScenePiece {
            kind,
            cell,
            level,
            stackers: 0,
            rotation: 0,
            retainer: None,
            holder: 0,
        };
        let y = |height: i32| height as f32 * SMALL_STACKER_HEIGHT + 0.27;
        Scene::from_pieces(
            Vec::new(),
            vec![
                tile(TileKind::KstMultiCatchDrop, [0, 0], 12),
                tile(TileKind::KstMultiCatchDrop, [0, 0], 8),
                tile(TileKind::Curve, [1, -1], level),
            ],
            vec![SceneRail::between(
                RailKind::KstSlide60L,
                None,
                ([0, 0], 0, y(12)),
                ([0, 0], 1, y(8)),
            )],
        )
    }

    #[test]
    fn a_slide_needs_room_beside_its_column() {
        assert!(!collides(&slide_past(4)));
        assert!(collides(&slide_past(8)));
        assert!(collides(&slide_past(20)));
    }

    #[test]
    fn unplaceable_or_missing_required_pieces_are_refused() {
        let stock = stock_of(&["starter"]);
        let refused = |required: &[TileKind]| {
            generate(&stock, required, 1, Settings::for_target(12), None).err()
        };
        assert!(matches!(
            refused(&[TileKind::Helix]),
            Some(GenerateError::CannotPlace { .. })
        ));
        assert!(matches!(
            refused(&vec![TileKind::Cross; 50]),
            Some(GenerateError::NotInStock { .. })
        ));
    }

    #[test]
    fn points_map_back_to_their_cells() {
        for cell in [[0, 0], [3, -2], [-4, 5], [7, 1]] {
            let x = 1.5 * CELL_RADIUS * cell[0] as f32;
            let z = 3f32.sqrt() * CELL_RADIUS * (cell[1] as f32 + cell[0] as f32 / 2.0);
            assert_eq!(cell_at(x + 0.3, z - 0.4), cell);
        }
    }
}
